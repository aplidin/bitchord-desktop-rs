use std::collections::HashMap;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use reqwest::Client;
use serde_json::{json, Value};
use tracing::{debug, warn};

use crate::error::{CoreError, CoreResult};
use crate::models::{StreamInfo, VideoStreamData};

const PLAYER_URL: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const YOUTUBE_ORIGIN: &str = "https://www.youtube.com";
const CACHE_TTL: Duration = Duration::from_secs(120);

const VISIONOS_UA: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const ANDROID_VR_UA: &str =
    "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";

#[derive(Debug, Clone)]
pub struct ResolvedStream {
    pub video_id: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub mime_type: String,
    pub info: StreamInfo,
    pub duration_ms: Option<u64>,
    pub fetched_at: Instant,
}

#[derive(Debug, Clone)]
struct CandidateFormat {
    itag: u32,
    url: String,
    mime_type: String,
    bitrate: u32,
    sample_rate: u32,
    duration_ms: Option<u64>,
}

#[derive(Debug, Clone)]
struct CandidateVideoFormat {
    url: String,
    mime_type: String,
    width: u32,
    height: u32,
    bitrate: u32,
}

impl CandidateVideoFormat {
    fn is_avc_mp4(&self) -> bool {
        let m = self.mime_type.to_lowercase();
        m.contains("video/mp4") && m.contains("avc1")
    }
}

impl CandidateFormat {
    fn is_m4a(&self) -> bool {
        let m = self.mime_type.to_lowercase();
        m.contains("audio/mp4") || m.contains("mp4a")
    }

    fn is_opus(&self) -> bool {
        let m = self.mime_type.to_lowercase();
        m.contains("opus") || m.contains("audio/webm")
    }

    fn kbps(&self) -> u32 {
        self.bitrate / 1000
    }
}

pub struct StreamResolver {
    http: Client,
    cache: Mutex<HashMap<String, ResolvedStream>>,
    video_cache: Mutex<HashMap<String, (VideoStreamData, Instant)>>,
}

impl StreamResolver {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(6))
            .build()
            .expect("Failed to create StreamResolver HTTP client");
        Self {
            http,
            cache: Mutex::new(HashMap::new()),
            video_cache: Mutex::new(HashMap::new()),
        }
    }

    pub fn clear_cache(&self, video_id: Option<&str>) {
        let mut cache = self.cache.lock();
        let mut vcache = self.video_cache.lock();
        if let Some(id) = video_id {
            cache.remove(id);
            vcache.retain(|k, _| !k.starts_with(id));
        } else {
            cache.clear();
            vcache.clear();
        }
    }

    /// Resolves a video-only adaptive stream (preferring H.264/AVC MP4 for hardware-accelerated
    /// WebView2 playback) synced to our Rust WASAPI audio master clock.
    pub async fn resolve_video(
        &self,
        video_id: &str,
        max_height: u32,
        visitor_data: Option<&str>,
        hl: &str,
        gl: &str,
    ) -> CoreResult<VideoStreamData> {
        let cache_key = format!("{video_id}:{max_height}");
        {
            let vcache = self.video_cache.lock();
            if let Some((hit, ts)) = vcache.get(&cache_key) {
                if ts.elapsed() < CACHE_TTL {
                    return Ok(hit.clone());
                }
            }
        }

        if let Ok(raw) = self
            .fetch_visionos_raw(video_id, visitor_data, hl, gl)
            .await
        {
            if let Ok(stream) = extract_video_stream(video_id, &raw, "VISIONOS", max_height) {
                self.video_cache
                    .lock()
                    .insert(cache_key, (stream.clone(), Instant::now()));
                return Ok(stream);
            }
        }

        if let Ok(raw) = self
            .fetch_android_vr_raw(video_id, visitor_data, hl, gl)
            .await
        {
            if let Ok(stream) = extract_video_stream(video_id, &raw, "ANDROID_VR", max_height) {
                self.video_cache
                    .lock()
                    .insert(cache_key, (stream.clone(), Instant::now()));
                return Ok(stream);
            }
        }

        Err(CoreError::StreamUnavailable(video_id.to_string()))
    }

    /// Resolves a direct audio stream URL using BitChord's zero-BotGuard VISIONOS fast path,
    /// falling back to ANDROID_VR when VISIONOS declines a track.
    pub async fn resolve_audio(
        &self,
        video_id: &str,
        max_kbps: u32,
        visitor_data: Option<&str>,
        hl: &str,
        gl: &str,
    ) -> CoreResult<ResolvedStream> {
        {
            let cache = self.cache.lock();
            if let Some(hit) = cache.get(video_id) {
                if hit.fetched_at.elapsed() < CACHE_TTL {
                    return Ok(hit.clone());
                }
            }
        }

        // 1. VISIONOS fast-path (zero BotGuard / zero cipher JS, directly mirrors BitChord VisionOsClient)
        if let Ok(stream) = self
            .resolve_with_visionos(video_id, max_kbps, visitor_data, hl, gl)
            .await
        {
            self.cache
                .lock()
                .insert(video_id.to_string(), stream.clone());
            return Ok(stream);
        }

        // 2. ANDROID_VR fallback (also returns direct un-ciphered adaptive streams)
        if let Ok(stream) = self
            .resolve_with_android_vr(video_id, max_kbps, visitor_data, hl, gl)
            .await
        {
            self.cache
                .lock()
                .insert(video_id.to_string(), stream.clone());
            return Ok(stream);
        }

        Err(CoreError::StreamUnavailable(video_id.to_string()))
    }

    async fn fetch_visionos_raw(
        &self,
        video_id: &str,
        visitor_data: Option<&str>,
        hl: &str,
        gl: &str,
    ) -> CoreResult<Value> {
        let mut client_ctx = json!({
            "clientName": "VISIONOS",
            "clientVersion": "1.02",
            "deviceMake": "Apple",
            "deviceModel": "RealityDevice17,1",
            "osName": "visionOS",
            "osVersion": "26.5.23O471",
            "hl": hl,
            "gl": gl,
        });
        if let Some(vd) = visitor_data.filter(|s| !s.is_empty()) {
            client_ctx["visitorData"] = Value::String(vd.to_string());
        }

        let body = json!({
            "context": { "client": client_ctx },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });

        let resp = self
            .http
            .post(PLAYER_URL)
            .header("User-Agent", VISIONOS_UA)
            .header("Origin", YOUTUBE_ORIGIN)
            .header("Referer", format!("{YOUTUBE_ORIGIN}/"))
            .header("X-YouTube-Client-Name", "101")
            .header("X-YouTube-Client-Version", "1.02")
            .json(&body)
            .send()
            .await?;

        Ok(resp.json().await?)
    }

    async fn resolve_with_visionos(
        &self,
        video_id: &str,
        max_kbps: u32,
        visitor_data: Option<&str>,
        hl: &str,
        gl: &str,
    ) -> CoreResult<ResolvedStream> {
        let raw = self
            .fetch_visionos_raw(video_id, visitor_data, hl, gl)
            .await?;
        self.extract_stream(
            video_id,
            &raw,
            "VISIONOS",
            max_kbps,
            vec![
                ("User-Agent".into(), VISIONOS_UA.into()),
                ("Origin".into(), YOUTUBE_ORIGIN.into()),
                ("Referer".into(), format!("{YOUTUBE_ORIGIN}/")),
            ],
        )
    }

    async fn fetch_android_vr_raw(
        &self,
        video_id: &str,
        visitor_data: Option<&str>,
        hl: &str,
        gl: &str,
    ) -> CoreResult<Value> {
        let mut client_ctx = json!({
            "clientName": "ANDROID_VR",
            "clientVersion": "1.60.19",
            "deviceMake": "Oculus",
            "deviceModel": "Quest 3",
            "osName": "Android",
            "osVersion": "12L",
            "androidSdkVersion": 32,
            "hl": hl,
            "gl": gl,
        });
        if let Some(vd) = visitor_data.filter(|s| !s.is_empty()) {
            client_ctx["visitorData"] = Value::String(vd.to_string());
        }

        let body = json!({
            "context": { "client": client_ctx },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });

        let resp = self
            .http
            .post(PLAYER_URL)
            .header("User-Agent", ANDROID_VR_UA)
            .header("X-YouTube-Client-Name", "28")
            .header("X-YouTube-Client-Version", "1.60.19")
            .json(&body)
            .send()
            .await?;

        Ok(resp.json().await?)
    }

    async fn resolve_with_android_vr(
        &self,
        video_id: &str,
        max_kbps: u32,
        visitor_data: Option<&str>,
        hl: &str,
        gl: &str,
    ) -> CoreResult<ResolvedStream> {
        let raw = self
            .fetch_android_vr_raw(video_id, visitor_data, hl, gl)
            .await?;
        self.extract_stream(
            video_id,
            &raw,
            "ANDROID_VR",
            max_kbps,
            vec![("User-Agent".into(), ANDROID_VR_UA.into())],
        )
    }

    fn extract_stream(
        &self,
        video_id: &str,
        raw: &Value,
        client_name: &str,
        max_kbps: u32,
        headers: Vec<(String, String)>,
    ) -> CoreResult<ResolvedStream> {
        let playability = raw
            .pointer("/playabilityStatus/status")
            .and_then(Value::as_str)
            .unwrap_or("UNKNOWN");
        if playability != "OK" {
            warn!(video_id, client_name, playability, "Player client declined track");
            return Err(CoreError::StreamUnavailable(video_id.to_string()));
        }

        let loudness_db = raw
            .pointer("/playerConfig/audioConfig/loudnessDb")
            .and_then(Value::as_f64);

        let fallback_duration_ms = raw
            .pointer("/videoDetails/lengthSeconds")
            .and_then(Value::as_str)
            .and_then(|s| s.parse::<u64>().ok())
            .map(|s| s * 1000);

        let formats = raw
            .pointer("/streamingData/adaptiveFormats")
            .and_then(Value::as_array)
            .ok_or_else(|| CoreError::StreamUnavailable(video_id.to_string()))?;

        let mut candidates = Vec::new();
        for f in formats {
            let mime_type = f
                .get("mimeType")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if !mime_type.starts_with("audio/") {
                continue;
            }
            let Some(url) = f.get("url").and_then(Value::as_str) else {
                continue;
            };
            if url.is_empty() {
                continue;
            }
            let itag = f.get("itag").and_then(Value::as_u64).unwrap_or(0) as u32;
            let bitrate = f
                .get("averageBitrate")
                .or_else(|| f.get("bitrate"))
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32;
            let sample_rate = f
                .get("audioSampleRate")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(44_100);
            let duration_ms = f
                .get("approxDurationMs")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<u64>().ok())
                .or(fallback_duration_ms);

            candidates.push(CandidateFormat {
                itag,
                url: url.to_string(),
                mime_type,
                bitrate,
                sample_rate,
                duration_ms,
            });
        }

        let picked = pick_best_audio_format(&candidates, max_kbps)
            .ok_or_else(|| CoreError::StreamUnavailable(video_id.to_string()))?;

        let codec = if picked.is_m4a() {
            "AAC (M4A)".to_string()
        } else if picked.is_opus() {
            "Opus (WebM)".to_string()
        } else {
            picked.mime_type.clone()
        };

        debug!(
            video_id,
            client_name,
            itag = picked.itag,
            kbps = picked.kbps(),
            codec,
            "Resolved audio stream"
        );

        Ok(ResolvedStream {
            video_id: video_id.to_string(),
            url: picked.url.clone(),
            headers,
            mime_type: picked.mime_type.clone(),
            duration_ms: picked.duration_ms,
            info: StreamInfo {
                client_name: client_name.to_string(),
                codec,
                bitrate_kbps: picked.kbps(),
                sample_rate: picked.sample_rate,
                loudness_db,
            },
            fetched_at: Instant::now(),
        })
    }
}

fn extract_video_stream(
    video_id: &str,
    raw: &Value,
    client_name: &str,
    max_height: u32,
) -> CoreResult<VideoStreamData> {
    let playability = raw
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        .unwrap_or("UNKNOWN");
    if playability != "OK" {
        return Err(CoreError::StreamUnavailable(video_id.to_string()));
    }

    let formats = raw
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .ok_or_else(|| CoreError::StreamUnavailable(video_id.to_string()))?;

    let mut candidates = Vec::new();
    for f in formats {
        let mime_type = f
            .get("mimeType")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if !mime_type.starts_with("video/") {
            continue;
        }
        let Some(url) = f.get("url").and_then(Value::as_str) else {
            continue;
        };
        if url.is_empty() {
            continue;
        }
        let width = f.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
        let height = f.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
        if height == 0 {
            continue;
        }
        let bitrate = f
            .get("averageBitrate")
            .or_else(|| f.get("bitrate"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;

        candidates.push(CandidateVideoFormat {
            url: url.to_string(),
            mime_type,
            width,
            height,
            bitrate,
        });
    }

    let mut heights: Vec<u32> = candidates.iter().map(|c| c.height).collect();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();

    let picked = pick_best_video_format(&candidates, max_height)
        .ok_or_else(|| CoreError::StreamUnavailable(video_id.to_string()))?;

    debug!(
        video_id,
        client_name,
        width = picked.width,
        height = picked.height,
        "Resolved music video stream"
    );

    Ok(VideoStreamData {
        video_id: video_id.to_string(),
        url: picked.url.clone(),
        width: picked.width,
        height: picked.height,
        mime_type: picked.mime_type.clone(),
        available_heights: heights,
        client_name: client_name.to_string(),
    })
}

fn pick_best_video_format<'a>(
    candidates: &'a [CandidateVideoFormat],
    max_height: u32,
) -> Option<&'a CandidateVideoFormat> {
    let avc: Vec<&CandidateVideoFormat> = candidates.iter().filter(|c| c.is_avc_mp4()).collect();
    let pool: Vec<&CandidateVideoFormat> = if !avc.is_empty() {
        avc
    } else {
        candidates.iter().collect()
    };

    let within_cap: Vec<&CandidateVideoFormat> = pool
        .iter()
        .copied()
        .filter(|c| c.height <= max_height)
        .collect();
    let target = if !within_cap.is_empty() {
        within_cap
    } else {
        pool
    };

    target
        .into_iter()
        .max_by_key(|c| (c.height, c.bitrate))
}

/// Pure-Rust Symphonia decodes AAC/M4A natively without external native codec DLLs,
/// so M4A streams (itag 141 / 140 / 139) are strongly preferred in Phase 1 while respecting
/// the user's bitrate cap.
fn pick_best_audio_format<'a>(
    candidates: &'a [CandidateFormat],
    max_kbps: u32,
) -> Option<&'a CandidateFormat> {
    let m4a: Vec<&CandidateFormat> = candidates.iter().filter(|c| c.is_m4a()).collect();
    let pool: Vec<&CandidateFormat> = if !m4a.is_empty() {
        m4a
    } else {
        candidates.iter().collect()
    };

    let within_cap: Vec<&CandidateFormat> = pool
        .iter()
        .copied()
        .filter(|c| c.kbps() <= max_kbps)
        .collect();

    let target = if !within_cap.is_empty() {
        within_cap
    } else {
        pool
    };

    target.into_iter().max_by_key(|c| c.bitrate)
}

impl Default for StreamResolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_m4a_within_bitrate_cap() {
        let formats = vec![
            CandidateFormat {
                itag: 251,
                url: "https://example.com/opus".into(),
                mime_type: "audio/webm; codecs=\"opus\"".into(),
                bitrate: 160_000,
                sample_rate: 48_000,
                duration_ms: Some(180_000),
            },
            CandidateFormat {
                itag: 140,
                url: "https://example.com/m4a128".into(),
                mime_type: "audio/mp4; codecs=\"mp4a.40.2\"".into(),
                bitrate: 130_000,
                sample_rate: 44_100,
                duration_ms: Some(180_000),
            },
            CandidateFormat {
                itag: 141,
                url: "https://example.com/m4a256".into(),
                mime_type: "audio/mp4; codecs=\"mp4a.40.2\"".into(),
                bitrate: 256_000,
                sample_rate: 44_100,
                duration_ms: Some(180_000),
            },
        ];

        assert_eq!(pick_best_audio_format(&formats, 256).unwrap().itag, 141);
        assert_eq!(pick_best_audio_format(&formats, 160).unwrap().itag, 140);
    }

    #[test]
    fn prefers_avc_mp4_within_height_cap() {
        let videos = vec![
            CandidateVideoFormat {
                url: "https://example.com/vp9_1080".into(),
                mime_type: "video/webm; codecs=\"vp9\"".into(),
                width: 1920,
                height: 1080,
                bitrate: 3_000_000,
            },
            CandidateVideoFormat {
                url: "https://example.com/avc_720".into(),
                mime_type: "video/mp4; codecs=\"avc1.64001F\"".into(),
                width: 1280,
                height: 720,
                bitrate: 1_500_000,
            },
            CandidateVideoFormat {
                url: "https://example.com/avc_1080".into(),
                mime_type: "video/mp4; codecs=\"avc1.640028\"".into(),
                width: 1920,
                height: 1080,
                bitrate: 2_800_000,
            },
        ];

        assert_eq!(pick_best_video_format(&videos, 720).unwrap().height, 720);
        assert_eq!(pick_best_video_format(&videos, 1080).unwrap().height, 1080);
    }
}
