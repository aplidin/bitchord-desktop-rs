use std::io::Cursor;

use reqwest::Client;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;
use tracing::debug;

use crate::error::{CoreError, CoreResult};

pub struct DecodedTrack {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    pub sample_rate: u32,
    pub channels: usize,
    pub duration_ms: u64,
    time_base_num: u32,
    time_base_den: u32,
    sample_buf: Option<SampleBuffer<f32>>,
}

impl DecodedTrack {
    pub async fn fetch_from_url(
        http: &Client,
        url: &str,
        headers: &[(String, String)],
        mime_type: &str,
        fallback_duration_ms: Option<u64>,
    ) -> CoreResult<Self> {
        let mut req = http.get(url);
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = req.send().await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(CoreError::Audio(format!(
                "Audio stream HTTP {status} when fetching media bytes"
            )));
        }
        let bytes = resp.bytes().await?.to_vec();
        if bytes.is_empty() {
            return Err(CoreError::Audio("Audio stream returned 0 bytes".into()));
        }
        debug!(bytes = bytes.len(), mime_type, "Downloaded media buffer for Symphonia");
        Self::from_bytes(bytes, mime_type, fallback_duration_ms)
    }

    pub fn from_file(path: &str, fallback_duration_ms: Option<u64>) -> CoreResult<Self> {
        let p = std::path::Path::new(path);
        let bytes = std::fs::read(p)?;
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("m4a")
            .to_lowercase();
        let mime = match ext.as_str() {
            "mp3" => "audio/mpeg",
            "flac" => "audio/flac",
            "ogg" | "opus" => "audio/ogg",
            "wav" => "audio/wav",
            "webm" => "audio/webm",
            _ => "audio/mp4",
        };
        debug!(path, bytes = bytes.len(), mime, "Loaded local/offline audio file for Symphonia");
        Self::from_bytes(bytes, mime, fallback_duration_ms)
    }

    pub fn from_bytes(
        bytes: Vec<u8>,
        mime_type: &str,
        fallback_duration_ms: Option<u64>,
    ) -> CoreResult<Self> {
        let cursor = Cursor::new(bytes);
        let mss = MediaSourceStream::new(Box::new(cursor), Default::default());

        let mut hint = Hint::new();
        let low = mime_type.to_lowercase();
        if low.contains("mp4") || low.contains("m4a") || low.contains("aac") {
            hint.with_extension("m4a");
        } else if low.contains("webm") || low.contains("mkv") {
            hint.with_extension("webm");
        } else if low.contains("ogg") {
            hint.with_extension("ogg");
        } else if low.contains("flac") {
            hint.with_extension("flac");
        } else if low.contains("mpeg") || low.contains("mp3") {
            hint.with_extension("mp3");
        }

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| CoreError::Audio(format!("Format probe failed: {e}")))?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| CoreError::Audio("No supported audio track in container".into()))?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();
        let sample_rate = codec_params.sample_rate.unwrap_or(44_100);
        let channels = codec_params.channels.map(|c| c.count()).unwrap_or(2);
        let (time_base_num, time_base_den) = codec_params
            .time_base
            .map(|tb| (tb.numer, tb.denom))
            .unwrap_or((1, sample_rate));

        let duration_ms = codec_params
            .n_frames
            .map(|frames| (frames as f64 / sample_rate as f64 * 1000.0) as u64)
            .or(fallback_duration_ms)
            .unwrap_or(0);

        let decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| CoreError::Audio(format!("Codec init failed: {e}")))?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            duration_ms,
            time_base_num,
            time_base_den,
            sample_buf: None,
        })
    }

    pub fn seek_ms(&mut self, target_ms: u64) -> CoreResult<u64> {
        let secs = target_ms / 1000;
        let frac = (target_ms % 1000) as f64 / 1000.0;
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::new(secs, frac),
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| CoreError::Audio(format!("Seek failed: {e}")))?;
        self.decoder.reset();
        let actual_ms = if self.time_base_den > 0 {
            ((seeked.actual_ts as f64 * self.time_base_num as f64 / self.time_base_den as f64)
                * 1000.0) as u64
        } else {
            target_ms
        };
        Ok(actual_ms)
    }

    /// Decodes the next packet into stereo interleaved f32 samples (L, R, L, R...).
    /// Returns `Ok(None)` at EOF.
    pub fn next_stereo_packet(&mut self) -> CoreResult<Option<(Vec<f32>, u64)>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => return Err(CoreError::Audio(format!("Demux error: {err}"))),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            let pts_ms = if self.time_base_den > 0 {
                ((packet.ts() as f64 * self.time_base_num as f64 / self.time_base_den as f64)
                    * 1000.0) as u64
            } else {
                0
            };

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let num_channels = spec.channels.count().max(1);
                    let duration = decoded.capacity() as u64;
                    let buf = self
                        .sample_buf
                        .get_or_insert_with(|| SampleBuffer::<f32>::new(duration, spec));
                    if buf.capacity() < decoded.frames() * num_channels {
                        *buf = SampleBuffer::<f32>::new(duration, spec);
                    }
                    buf.copy_interleaved_ref(decoded);
                    let raw = buf.samples();

                    let stereo = if num_channels == 2 {
                        raw.to_vec()
                    } else if num_channels == 1 {
                        let mut out = Vec::with_capacity(raw.len() * 2);
                        for &s in raw {
                            out.push(s);
                            out.push(s);
                        }
                        out
                    } else {
                        let frames = raw.len() / num_channels;
                        let mut out = Vec::with_capacity(frames * 2);
                        for f in 0..frames {
                            out.push(raw[f * num_channels]);
                            out.push(raw[f * num_channels + 1]);
                        }
                        out
                    };

                    return Ok(Some((stereo, pts_ms)));
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(None);
                }
                Err(err) => return Err(CoreError::Audio(format!("Decode error: {err}"))),
            }
        }
    }
}

/// Fast linear stereo resampler when track sample rate differs from WASAPI/CPAL output rate.
pub fn resample_stereo_linear(input: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
    if in_rate == out_rate || input.len() < 4 {
        return input.to_vec();
    }
    let in_frames = input.len() / 2;
    let ratio = in_rate as f64 / out_rate as f64;
    let out_frames = ((in_frames as f64) / ratio).ceil() as usize;
    let mut out = Vec::with_capacity(out_frames * 2);

    for i in 0..out_frames {
        let src_pos = i as f64 * ratio;
        let idx = (src_pos.floor() as usize).min(in_frames - 1);
        let next = (idx + 1).min(in_frames - 1);
        let frac = (src_pos - idx as f64) as f32;

        let l0 = input[idx * 2];
        let r0 = input[idx * 2 + 1];
        let l1 = input[next * 2];
        let r1 = input[next * 2 + 1];

        out.push(l0 + (l1 - l0) * frac);
        out.push(r0 + (r1 - r0) * frac);
    }
    out
}
