use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::Mutex;
use reqwest::Client;
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use tokio::sync::broadcast;
use tracing::{debug, error, info, warn};

use crate::audio::decoder::{resample_stereo_linear, DecodedTrack};
use crate::audio::dsp::EqualizerProcessor;
use crate::audio::queue::QueueManager;
use crate::automix::{AutoMixService, TransitionMixer};
use crate::db::LibraryDb;
use crate::error::{CoreError, CoreResult};
use crate::innertube::{InnerTubeClient, StreamResolver};
use crate::models::{
    AudioDeviceInfo, AutoMixSettings, AutoMixStatus, EqualizerSettings, PlaybackSnapshot,
    PlaybackStatus, Song, StreamInfo,
};
use crate::settings::SettingsStore;

enum OutputCmd {
    LoadTrack {
        track: DecodedTrack,
        gain: f32,
        generation: u64,
    },
    CrossfadeTo {
        track: DecodedTrack,
        gain: f32,
        generation: u64,
        duration_secs: f32,
        bass_swap: bool,
    },
    UpdateEq(EqualizerSettings),
    Seek(u64),
    Pause,
    Resume,
    Stop,
    SelectDevice(Option<String>),
}

struct SharedAudioState {
    status: Mutex<PlaybackStatus>,
    stream_info: Mutex<Option<StreamInfo>>,
    error_message: Mutex<Option<String>>,
    position_ms: AtomicU64,
    duration_ms: AtomicU64,
    volume_bits: AtomicU32,
    muted: AtomicBool,
    generation: AtomicU64,
    paused: AtomicBool,
    automix_triggered_gen: AtomicU64,
}

impl SharedAudioState {
    fn new(initial_volume: f32) -> Self {
        Self {
            status: Mutex::new(PlaybackStatus::Idle),
            stream_info: Mutex::new(None),
            error_message: Mutex::new(None),
            position_ms: AtomicU64::new(0),
            duration_ms: AtomicU64::new(0),
            volume_bits: AtomicU32::new(initial_volume.clamp(0.0, 1.0).to_bits()),
            muted: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            automix_triggered_gen: AtomicU64::new(0),
        }
    }

    fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }

    fn set_volume(&self, vol: f32) {
        self.volume_bits
            .store(vol.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
}

pub struct AudioEngine {
    innertube: Arc<InnerTubeClient>,
    resolver: Arc<StreamResolver>,
    settings: Arc<SettingsStore>,
    db: Arc<LibraryDb>,
    automix: Arc<AutoMixService>,
    http: Client,
    queue: Arc<Mutex<QueueManager>>,
    shared: Arc<SharedAudioState>,
    cmd_tx: Sender<OutputCmd>,
    events_tx: broadcast::Sender<PlaybackSnapshot>,
    track_ended_rx: Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<u64>>>,
    loops_started: AtomicBool,
}

impl AudioEngine {
    pub fn new(
        innertube: Arc<InnerTubeClient>,
        resolver: Arc<StreamResolver>,
        settings: Arc<SettingsStore>,
        db: Arc<LibraryDb>,
    ) -> Arc<Self> {
        let init_settings = settings.get();
        let shared = Arc::new(SharedAudioState::new(init_settings.volume));
        let queue = Arc::new(Mutex::new(QueueManager::new()));
        let automix = Arc::new(AutoMixService::new(init_settings.automix.enabled));
        let (cmd_tx, cmd_rx) = unbounded::<OutputCmd>();
        let (events_tx, _) = broadcast::channel::<PlaybackSnapshot>(64);
        let (ended_tx, ended_rx) = tokio::sync::mpsc::unbounded_channel::<u64>();

        let shared_thread = Arc::clone(&shared);
        let automix_thread = Arc::clone(&automix);
        let init_device = init_settings.output_device.clone();
        let init_eq = init_settings.equalizer.clone();
        thread::Builder::new()
            .name("bitchord-audio-worker".into())
            .spawn(move || {
                audio_worker_loop(
                    cmd_rx,
                    shared_thread,
                    automix_thread,
                    ended_tx,
                    init_device,
                    init_eq,
                );
            })
            .expect("Failed to spawn audio worker thread");

        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .expect("Failed to create audio HTTP client");

        let engine = Arc::new(Self {
            innertube,
            resolver,
            settings,
            db,
            automix,
            http,
            queue,
            shared,
            cmd_tx,
            events_tx,
            track_ended_rx: Arc::new(tokio::sync::Mutex::new(ended_rx)),
            loops_started: AtomicBool::new(false),
        });

        // Only spawn async background loops immediately if a Tokio runtime is already active;
        // in Tauri desktop apps, `start_background_loops()` is called from `.setup()` once
        // Tauri's async runtime is initialized.
        if tokio::runtime::Handle::try_current().is_ok() {
            engine.start_background_loops();
        }
        engine
    }

    /// Starts the async playhead ticker, AutoMix trigger, and EOF auto-advance tasks.
    /// Safe to call multiple times; must be invoked inside a Tokio runtime context.
    pub fn start_background_loops(self: &Arc<Self>) {
        if self
            .loops_started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        // 1. Periodic playhead tick (250ms while playing) + AutoMix transition trigger
        let weak_tick = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(250));
            loop {
                interval.tick().await;
                let Some(engine) = weak_tick.upgrade() else {
                    break;
                };
                if *engine.shared.status.lock() == PlaybackStatus::Playing {
                    engine.emit_snapshot();

                    // Check if AutoMix AI should initiate a dual-deck bass-swap transition
                    let cfg = engine.settings.get();
                    if cfg.automix.enabled {
                        let dur = engine.shared.duration_ms.load(Ordering::Relaxed);
                        let pos = engine.shared.position_ms.load(Ordering::Relaxed);
                        let lead_ms = (cfg.automix.transition_secs.clamp(3.0, 12.0) * 1000.0) as u64;
                        let gen = engine.shared.generation.load(Ordering::SeqCst);
                        if dur > lead_ms + 4000
                            && pos >= dur.saturating_sub(lead_ms)
                            && engine.shared.automix_triggered_gen.load(Ordering::SeqCst) != gen
                            && engine.queue.lock().has_next()
                        {
                            engine.shared.automix_triggered_gen.store(gen, Ordering::SeqCst);
                            let eng = Arc::clone(&engine);
                            let mix_cfg = cfg.automix.clone();
                            tokio::spawn(async move {
                                let _ = eng.trigger_automix_transition(mix_cfg).await;
                            });
                        }
                    }
                }
            }
        });

        // 2. Auto-advance when a track naturally reaches EOF
        let weak_end = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                let Some(engine) = weak_end.upgrade() else {
                    break;
                };
                let ended_gen = {
                    let mut rx = engine.track_ended_rx.lock().await;
                    rx.recv().await
                };
                let Some(gen) = ended_gen else {
                    break;
                };
                if engine.shared.generation.load(Ordering::SeqCst) != gen {
                    continue;
                }
                debug!(gen, "Track reached EOF, advancing queue");
                let _ = engine.advance_on_end().await;
            }
        });
    }

    pub fn subscribe(&self) -> broadcast::Receiver<PlaybackSnapshot> {
        self.events_tx.subscribe()
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        let q = self.queue.lock();
        let status = *self.shared.status.lock();
        PlaybackSnapshot {
            status,
            current_song: q.current_song().cloned(),
            position_ms: self.shared.position_ms.load(Ordering::Relaxed),
            duration_ms: self.shared.duration_ms.load(Ordering::Relaxed),
            volume: self.shared.volume(),
            muted: self.shared.muted.load(Ordering::Relaxed),
            shuffle: q.is_shuffle(),
            repeat: q.repeat_mode(),
            has_next: q.has_next(),
            has_previous: q.has_previous(),
            stream_info: self.shared.stream_info.lock().clone(),
            error_message: self.shared.error_message.lock().clone(),
            queue: q.snapshot(),
        }
    }

    fn emit_snapshot(&self) {
        let snap = self.snapshot();
        let _ = self.events_tx.send(snap);
    }

    pub fn list_output_devices() -> Vec<AudioDeviceInfo> {
        let host = cpal::default_host();
        let default_name = host
            .default_output_device()
            .and_then(|d| d.name().ok());
        let mut out = Vec::new();
        if let Ok(devices) = host.output_devices() {
            for dev in devices {
                if let Ok(name) = dev.name() {
                    let is_default = default_name.as_deref() == Some(name.as_str());
                    out.push(AudioDeviceInfo { name, is_default });
                }
            }
        }
        out
    }

    pub fn select_output_device(&self, device_name: Option<String>) -> CoreResult<()> {
        let _ = self.settings.patch(|s| s.output_device = device_name.clone());
        let _ = self.cmd_tx.send(OutputCmd::SelectDevice(device_name));
        Ok(())
    }

    pub fn update_equalizer(&self, eq: EqualizerSettings) -> EqualizerSettings {
        let _ = self.settings.patch(|s| s.equalizer = eq.clone());
        let _ = self.cmd_tx.send(OutputCmd::UpdateEq(eq.clone()));
        eq
    }

    pub fn automix_status(&self) -> AutoMixStatus {
        self.refresh_automix_plan()
    }

    pub fn update_automix(&self, cfg: AutoMixSettings) -> AutoMixStatus {
        self.automix.set_enabled(cfg.enabled);
        let _ = self.settings.patch(|s| s.automix = cfg.clone());
        self.refresh_automix_plan()
    }

    pub fn refresh_automix_plan(&self) -> AutoMixStatus {
        let cfg = self.settings.get().automix;
        let (cur_song, next_song) = {
            let q = self.queue.lock();
            (q.current_song().cloned(), q.peek_next_song().cloned())
        };
        let cur_dur = self.shared.duration_ms.load(Ordering::Relaxed);
        let cur_analysis = cur_song.map(|s| {
            let dur = cur_dur.max(s.duration_secs.unwrap_or(180) * 1000);
            self.automix
                .analyze_or_estimate(&s.video_id, &s.title, dur, None)
        });
        let next_analysis = next_song.map(|s| {
            let dur = s.duration_secs.unwrap_or(180) * 1000;
            self.automix
                .analyze_or_estimate(&s.video_id, &s.title, dur, None)
        });
        self.automix
            .update_deck_plan(&cfg, cur_analysis, next_analysis)
    }

    async fn trigger_automix_transition(
        self: &Arc<Self>,
        mix_cfg: AutoMixSettings,
    ) -> CoreResult<()> {
        let Some(next_song) = self.queue.lock().advance_next(true) else {
            return Ok(());
        };
        let gen = self.shared.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let cfg = self.settings.get();

        // Decode next song (offline/local first, then YouTube stream)
        let local_path = self.db.resolve_local_file_path(&next_song.video_id);

        let (track, gain, stream_info) = if let Some(path) = local_path {
            let fallback_ms = next_song.duration_secs.map(|s| s * 1000);
            let t = tokio::task::spawn_blocking(move || DecodedTrack::from_file(&path, fallback_ms))
                .await
                .map_err(|e| CoreError::Audio(e.to_string()))??;
            let info = StreamInfo {
                codec: "Offline (AutoMix)".into(),
                bitrate_kbps: 256,
                sample_rate: t.sample_rate,
                loudness_db: None,
                client_name: "Offline".into(),
            };
            (t, 1.0_f32, info)
        } else {
            let resolved = self
                .resolver
                .resolve_audio(
                    &next_song.video_id,
                    cfg.audio_quality.max_kbps(),
                    self.innertube.visitor_data().as_deref(),
                    &self.innertube.language(),
                    &self.innertube.region(),
                )
                .await?;
            let t = DecodedTrack::fetch_from_url(
                &self.http,
                &resolved.url,
                &resolved.headers,
                &resolved.mime_type,
                resolved
                    .duration_ms
                    .or_else(|| next_song.duration_secs.map(|s| s * 1000)),
            )
            .await?;
            let g = if cfg.loudness_normalization {
                resolved
                    .info
                    .loudness_db
                    .map(|db| 10.0_f32.powf(((-db).min(0.0).max(-12.0) as f32) / 20.0))
                    .unwrap_or(1.0)
            } else {
                1.0
            };
            (t, g, resolved.info)
        };

        if self.shared.generation.load(Ordering::SeqCst) != gen {
            return Ok(());
        }

        let dur_ms = if track.duration_ms > 0 {
            track.duration_ms
        } else {
            next_song.duration_secs.unwrap_or(0) * 1000
        };
        if dur_ms > 0 {
            self.shared.duration_ms.store(dur_ms, Ordering::Relaxed);
        }
        *self.shared.stream_info.lock() = Some(stream_info);
        *self.shared.status.lock() = PlaybackStatus::Playing;
        let _ = self.db.record_play(&next_song, dur_ms);
        let _ = self.cmd_tx.send(OutputCmd::CrossfadeTo {
            track,
            gain,
            generation: gen,
            duration_secs: mix_cfg.transition_secs,
            bass_swap: mix_cfg.bass_swap_enabled,
        });
        self.emit_snapshot();
        self.prefetch_next_track();
        self.refresh_automix_plan();
        Ok(())
    }

    pub async fn play_song(self: &Arc<Self>, song: Song) -> CoreResult<PlaybackSnapshot> {
        let video_id = song.video_id.clone();
        self.play_queue(vec![song], 0, Some("Single Track".into()), false)
            .await?;

        // Populate AutoPlay radio in the background if enabled
        if self.settings.get().autoplay_enabled {
            let engine = Arc::clone(self);
            tokio::spawn(async move {
                if let Ok(radio_songs) = engine.innertube.next_radio(&video_id).await {
                    let filtered: Vec<Song> = radio_songs
                        .into_iter()
                        .filter(|s| s.video_id != video_id)
                        .collect();
                    if !filtered.is_empty() {
                        engine.queue.lock().append_autoplay(filtered);
                        engine.emit_snapshot();
                        engine.prefetch_next_track();
                    }
                }
            });
        }

        Ok(self.snapshot())
    }

    pub async fn play_queue(
        self: &Arc<Self>,
        songs: Vec<Song>,
        start_index: usize,
        source_title: Option<String>,
        shuffle: bool,
    ) -> CoreResult<PlaybackSnapshot> {
        let next_song = {
            let mut q = self.queue.lock();
            q.set_queue(songs, start_index, source_title, shuffle)
        };
        if let Some(song) = next_song {
            self.load_and_play(song).await?;
        }
        Ok(self.snapshot())
    }

    pub async fn play_radio(
        self: &Arc<Self>,
        playlist_id: Option<String>,
        seed_video_id: Option<String>,
        title: Option<String>,
    ) -> CoreResult<PlaybackSnapshot> {
        let songs = if let Some(pid) = playlist_id {
            self.innertube
                .next_playlist(&pid, seed_video_id.as_deref())
                .await?
        } else if let Some(vid) = seed_video_id {
            self.innertube.next_radio(&vid).await?
        } else {
            return Err(CoreError::NotFound("Missing radio seed".into()));
        };

        if songs.is_empty() {
            return Err(CoreError::NotFound("Radio returned no tracks".into()));
        }

        self.play_queue(songs, 0, title.or_else(|| Some("Radio".into())), false)
            .await
    }

    async fn load_and_play(self: &Arc<Self>, song: Song) -> CoreResult<()> {
        let gen = self.shared.generation.fetch_add(1, Ordering::SeqCst) + 1;
        *self.shared.status.lock() = PlaybackStatus::Loading;
        *self.shared.error_message.lock() = None;
        self.shared.position_ms.store(0, Ordering::Relaxed);
        self.shared
            .duration_ms
            .store(song.duration_secs.unwrap_or(0) * 1000, Ordering::Relaxed);
        self.shared.paused.store(false, Ordering::Relaxed);
        let _ = self.cmd_tx.send(OutputCmd::Stop);
        self.emit_snapshot();

        let cfg = self.settings.get();

        // Fast-path: play offline downloaded files and local music files directly from disk
        if let Some(local_path) = self.db.resolve_local_file_path(&song.video_id) {
            let fallback_ms = song.duration_secs.map(|s| s * 1000);
            let path_clone = local_path.clone();
            let decoded = tokio::task::spawn_blocking(move || {
                DecodedTrack::from_file(&path_clone, fallback_ms)
            })
            .await
            .map_err(|e| CoreError::Audio(e.to_string()))?;

            match decoded {
                Ok(track) => {
                    if self.shared.generation.load(Ordering::SeqCst) != gen {
                        return Ok(());
                    }
                    let dur_ms = if track.duration_ms > 0 {
                        track.duration_ms
                    } else {
                        song.duration_secs.unwrap_or(0) * 1000
                    };
                    if dur_ms > 0 {
                        self.shared.duration_ms.store(dur_ms, Ordering::Relaxed);
                    }
                    let ext = std::path::Path::new(&local_path)
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("AUDIO")
                        .to_uppercase();
                    *self.shared.stream_info.lock() = Some(StreamInfo {
                        client_name: if song.video_id.starts_with("local:") {
                            "LOCAL".into()
                        } else {
                            "OFFLINE".into()
                        },
                        codec: format!("{ext} (Offline)"),
                        bitrate_kbps: 256,
                        sample_rate: track.sample_rate,
                        loudness_db: None,
                    });
                    *self.shared.status.lock() = PlaybackStatus::Playing;
                    let _ = self.db.record_play(&song, dur_ms);
                    let _ = self.cmd_tx.send(OutputCmd::LoadTrack {
                        track,
                        gain: 1.0,
                        generation: gen,
                    });
                    self.emit_snapshot();
                    self.prefetch_next_track();
                    return Ok(());
                }
                Err(err) => {
                    warn!(path = %local_path, error = %err, "Failed to decode local file, falling back to stream if remote");
                    if song.video_id.starts_with("local:") {
                        if self.shared.generation.load(Ordering::SeqCst) == gen {
                            *self.shared.status.lock() = PlaybackStatus::Error;
                            *self.shared.error_message.lock() = Some(err.to_string());
                            self.emit_snapshot();
                        }
                        return Err(err);
                    }
                }
            }
        }

        let resolved = match self
            .resolver
            .resolve_audio(
                &song.video_id,
                cfg.audio_quality.max_kbps(),
                self.innertube.visitor_data().as_deref(),
                &self.innertube.language(),
                &self.innertube.region(),
            )
            .await
        {
            Ok(r) => r,
            Err(err) => {
                if self.shared.generation.load(Ordering::SeqCst) == gen {
                    *self.shared.status.lock() = PlaybackStatus::Error;
                    *self.shared.error_message.lock() = Some(err.to_string());
                    self.emit_snapshot();
                }
                return Err(err);
            }
        };

        if self.shared.generation.load(Ordering::SeqCst) != gen {
            return Ok(());
        }

        let track = match DecodedTrack::fetch_from_url(
            &self.http,
            &resolved.url,
            &resolved.headers,
            &resolved.mime_type,
            resolved
                .duration_ms
                .or_else(|| song.duration_secs.map(|s| s * 1000)),
        )
        .await
        {
            Ok(t) => t,
            Err(err) => {
                if self.shared.generation.load(Ordering::SeqCst) == gen {
                    *self.shared.status.lock() = PlaybackStatus::Error;
                    *self.shared.error_message.lock() = Some(err.to_string());
                    self.emit_snapshot();
                }
                return Err(err);
            }
        };

        if self.shared.generation.load(Ordering::SeqCst) != gen {
            return Ok(());
        }

        let loudness_gain = if cfg.loudness_normalization {
            resolved
                .info
                .loudness_db
                .map(|db| {
                    // Normalize loud masters down smoothly without clipping quiet tracks
                    let atten = (-db).min(0.0).max(-12.0);
                    10.0_f32.powf((atten as f32) / 20.0)
                })
                .unwrap_or(1.0)
        } else {
            1.0
        };

        let dur_ms = if track.duration_ms > 0 {
            track.duration_ms
        } else {
            song.duration_secs.unwrap_or(0) * 1000
        };
        if dur_ms > 0 {
            self.shared.duration_ms.store(dur_ms, Ordering::Relaxed);
        }
        *self.shared.stream_info.lock() = Some(resolved.info);
        *self.shared.status.lock() = PlaybackStatus::Playing;
        let _ = self.db.record_play(&song, dur_ms);
        let _ = self.cmd_tx.send(OutputCmd::LoadTrack {
            track,
            gain: loudness_gain,
            generation: gen,
        });
        self.emit_snapshot();

        // Warm the next track's stream URL cache for gapless transitions
        self.prefetch_next_track();
        Ok(())
    }

    fn prefetch_next_track(self: &Arc<Self>) {
        let next_vid = self
            .queue
            .lock()
            .peek_next_song()
            .map(|s| s.video_id.clone());
        let Some(video_id) = next_vid else {
            return;
        };
        let engine = Arc::clone(self);
        tokio::spawn(async move {
            let max_kbps = engine.settings.get().audio_quality.max_kbps();
            let _ = engine
                .resolver
                .resolve_audio(
                    &video_id,
                    max_kbps,
                    engine.innertube.visitor_data().as_deref(),
                    &engine.innertube.language(),
                    &engine.innertube.region(),
                )
                .await;
        });
    }

    async fn advance_on_end(self: &Arc<Self>) -> CoreResult<()> {
        let next = self.queue.lock().advance_next(true);
        if let Some(song) = next {
            return self.load_and_play(song).await;
        }
        *self.shared.status.lock() = PlaybackStatus::Idle;
        self.shared.position_ms.store(0, Ordering::Relaxed);
        self.emit_snapshot();
        Ok(())
    }

    pub fn toggle_play_pause(&self) -> PlaybackSnapshot {
        let cur = *self.shared.status.lock();
        match cur {
            PlaybackStatus::Playing => {
                self.shared.paused.store(true, Ordering::Relaxed);
                *self.shared.status.lock() = PlaybackStatus::Paused;
                let _ = self.cmd_tx.send(OutputCmd::Pause);
            }
            PlaybackStatus::Paused => {
                self.shared.paused.store(false, Ordering::Relaxed);
                *self.shared.status.lock() = PlaybackStatus::Playing;
                let _ = self.cmd_tx.send(OutputCmd::Resume);
            }
            _ => {}
        }
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn pause(&self) -> PlaybackSnapshot {
        if *self.shared.status.lock() == PlaybackStatus::Playing {
            self.shared.paused.store(true, Ordering::Relaxed);
            *self.shared.status.lock() = PlaybackStatus::Paused;
            let _ = self.cmd_tx.send(OutputCmd::Pause);
            self.emit_snapshot();
        }
        self.snapshot()
    }

    pub fn resume(&self) -> PlaybackSnapshot {
        if *self.shared.status.lock() == PlaybackStatus::Paused {
            self.shared.paused.store(false, Ordering::Relaxed);
            *self.shared.status.lock() = PlaybackStatus::Playing;
            let _ = self.cmd_tx.send(OutputCmd::Resume);
            self.emit_snapshot();
        }
        self.snapshot()
    }

    pub async fn next_track(self: &Arc<Self>) -> CoreResult<PlaybackSnapshot> {
        let next = self.queue.lock().advance_next(false);
        if let Some(song) = next {
            self.load_and_play(song).await?;
        }
        Ok(self.snapshot())
    }

    pub async fn previous_track(self: &Arc<Self>) -> CoreResult<PlaybackSnapshot> {
        let pos = self.shared.position_ms.load(Ordering::Relaxed);
        if pos > 3000 {
            self.seek_to(0);
            return Ok(self.snapshot());
        }
        let prev = self.queue.lock().step_previous();
        if let Some(song) = prev {
            self.load_and_play(song).await?;
        } else {
            self.seek_to(0);
        }
        Ok(self.snapshot())
    }

    pub fn seek_to(&self, position_ms: u64) -> PlaybackSnapshot {
        let dur = self.shared.duration_ms.load(Ordering::Relaxed);
        let clamped = if dur > 0 {
            position_ms.min(dur)
        } else {
            position_ms
        };
        self.shared.position_ms.store(clamped, Ordering::Relaxed);
        let _ = self.cmd_tx.send(OutputCmd::Seek(clamped));
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn set_volume(&self, volume: f32) -> PlaybackSnapshot {
        let clamped = volume.clamp(0.0, 1.0);
        self.shared.set_volume(clamped);
        if clamped > 0.0 && self.shared.muted.load(Ordering::Relaxed) {
            self.shared.muted.store(false, Ordering::Relaxed);
        }
        let _ = self.settings.patch(|s| s.volume = clamped);
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn toggle_mute(&self) -> PlaybackSnapshot {
        let prev = self.shared.muted.load(Ordering::Relaxed);
        self.shared.muted.store(!prev, Ordering::Relaxed);
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn toggle_shuffle(&self) -> PlaybackSnapshot {
        self.queue.lock().toggle_shuffle();
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn cycle_repeat(&self) -> PlaybackSnapshot {
        self.queue.lock().cycle_repeat();
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn queue_play_next(&self, song: Song) -> PlaybackSnapshot {
        self.queue.lock().play_next(song);
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn queue_add(&self, song: Song) -> PlaybackSnapshot {
        self.queue.lock().add_to_queue(song);
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn queue_remove(&self, index: usize) -> PlaybackSnapshot {
        self.queue.lock().remove(index);
        self.emit_snapshot();
        self.snapshot()
    }

    pub fn queue_clear_upcoming(&self) -> PlaybackSnapshot {
        self.queue.lock().clear_upcoming();
        self.emit_snapshot();
        self.snapshot()
    }

    pub async fn queue_jump_to(self: &Arc<Self>, index: usize) -> CoreResult<PlaybackSnapshot> {
        let song = self.queue.lock().jump_to(index);
        if let Some(song) = song {
            self.load_and_play(song).await?;
        }
        Ok(self.snapshot())
    }
}

struct ActiveStream {
    _stream: cpal::Stream,
    sample_rate: u32,
    producer: ringbuf::HeapProd<f32>,
}

fn open_cpal_stream(
    preferred_device: Option<&str>,
    shared: Arc<SharedAudioState>,
) -> Option<ActiveStream> {
    let host = cpal::default_host();
    let device = preferred_device
        .and_then(|wanted| {
            host.output_devices()
                .ok()?
                .find(|d| d.name().ok().as_deref() == Some(wanted))
        })
        .or_else(|| host.default_output_device())?;

    let config = device.default_output_config().ok()?;
    let sample_rate = config.sample_rate().0;
    let channels = config.channels() as usize;
    let dev_name = device.name().unwrap_or_else(|_| "Default".into());
    info!(device = %dev_name, sample_rate, channels, "Opened CPAL audio output stream");

    // ~1.5 seconds stereo ring buffer
    let rb = HeapRb::<f32>::new((sample_rate as usize) * 2 * 2);
    let (producer, mut consumer) = rb.split();

    let err_fn = |err| error!(error = %err, "CPAL output stream error");

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => device
            .build_output_stream(
                &config.into(),
                move |data: &mut [f32], _| {
                    write_output_f32(data, channels, &mut consumer, &shared);
                },
                err_fn,
                None,
            )
            .ok()?,
        cpal::SampleFormat::I16 => device
            .build_output_stream(
                &config.into(),
                move |data: &mut [i16], _| {
                    write_output_i16(data, channels, &mut consumer, &shared);
                },
                err_fn,
                None,
            )
            .ok()?,
        cpal::SampleFormat::U16 => device
            .build_output_stream(
                &config.into(),
                move |data: &mut [u16], _| {
                    write_output_u16(data, channels, &mut consumer, &shared);
                },
                err_fn,
                None,
            )
            .ok()?,
        _ => return None,
    };

    if stream.play().is_err() {
        return None;
    }

    Some(ActiveStream {
        _stream: stream,
        sample_rate,
        producer,
    })
}

fn effective_gain(shared: &SharedAudioState) -> f32 {
    if shared.muted.load(Ordering::Relaxed) || shared.paused.load(Ordering::Relaxed) {
        0.0
    } else {
        // Perceptual cubic-like curve for smooth low-volume control
        let v = shared.volume();
        v * v
    }
}

fn write_output_f32(
    data: &mut [f32],
    channels: usize,
    consumer: &mut ringbuf::HeapCons<f32>,
    shared: &SharedAudioState,
) {
    if shared.paused.load(Ordering::Relaxed) {
        data.fill(0.0);
        return;
    }
    let gain = effective_gain(shared);
    for frame in data.chunks_mut(channels) {
        let l = consumer.try_pop().unwrap_or(0.0) * gain;
        let r = consumer.try_pop().unwrap_or(0.0) * gain;
        if channels == 1 {
            frame[0] = (l + r) * 0.5;
        } else {
            frame[0] = l;
            frame[1] = r;
            for ch in frame.iter_mut().skip(2) {
                *ch = 0.0;
            }
        }
    }
}

fn write_output_i16(
    data: &mut [i16],
    channels: usize,
    consumer: &mut ringbuf::HeapCons<f32>,
    shared: &SharedAudioState,
) {
    if shared.paused.load(Ordering::Relaxed) {
        data.fill(0);
        return;
    }
    let gain = effective_gain(shared);
    for frame in data.chunks_mut(channels) {
        let l = (consumer.try_pop().unwrap_or(0.0) * gain).clamp(-1.0, 1.0);
        let r = (consumer.try_pop().unwrap_or(0.0) * gain).clamp(-1.0, 1.0);
        if channels == 1 {
            frame[0] = (((l + r) * 0.5) * i16::MAX as f32) as i16;
        } else {
            frame[0] = (l * i16::MAX as f32) as i16;
            frame[1] = (r * i16::MAX as f32) as i16;
            for ch in frame.iter_mut().skip(2) {
                *ch = 0;
            }
        }
    }
}

fn write_output_u16(
    data: &mut [u16],
    channels: usize,
    consumer: &mut ringbuf::HeapCons<f32>,
    shared: &SharedAudioState,
) {
    if shared.paused.load(Ordering::Relaxed) {
        data.fill(u16::MAX / 2);
        return;
    }
    let gain = effective_gain(shared);
    for frame in data.chunks_mut(channels) {
        let l = (consumer.try_pop().unwrap_or(0.0) * gain).clamp(-1.0, 1.0);
        let r = (consumer.try_pop().unwrap_or(0.0) * gain).clamp(-1.0, 1.0);
        if channels == 1 {
            frame[0] = ((((l + r) * 0.5) * 0.5 + 0.5) * u16::MAX as f32) as u16;
        } else {
            frame[0] = ((l * 0.5 + 0.5) * u16::MAX as f32) as u16;
            frame[1] = ((r * 0.5 + 0.5) * u16::MAX as f32) as u16;
            for ch in frame.iter_mut().skip(2) {
                *ch = u16::MAX / 2;
            }
        }
    }
}

struct CrossfadeDeck {
    incoming: DecodedTrack,
    incoming_gain: f32,
    incoming_gen: u64,
    mixer: TransitionMixer,
    in_buf: Vec<f32>,
    out_buf: Vec<f32>,
}

fn audio_worker_loop(
    cmd_rx: Receiver<OutputCmd>,
    shared: Arc<SharedAudioState>,
    automix: Arc<AutoMixService>,
    ended_tx: tokio::sync::mpsc::UnboundedSender<u64>,
    mut preferred_device: Option<String>,
    mut eq_settings: EqualizerSettings,
) {
    let mut output = open_cpal_stream(preferred_device.as_deref(), Arc::clone(&shared));
    let init_sr = output.as_ref().map(|o| o.sample_rate).unwrap_or(48_000);
    let mut eq_proc = EqualizerProcessor::new(eq_settings.clone(), init_sr);

    let mut current_track: Option<DecodedTrack> = None;
    let mut crossfade: Option<CrossfadeDeck> = None;
    let mut track_gain: f32 = 1.0;
    let mut track_gen: u64 = 0;
    let mut pending_samples: Vec<f32> = Vec::new();
    let mut pending_offset: usize = 0;
    let mut eof_signaled = false;

    let apply_cmd = |cmd: OutputCmd,
                         output: &mut Option<ActiveStream>,
                         preferred_device: &mut Option<String>,
                         eq_settings: &mut EqualizerSettings,
                         eq_proc: &mut EqualizerProcessor,
                         current_track: &mut Option<DecodedTrack>,
                         crossfade: &mut Option<CrossfadeDeck>,
                         track_gain: &mut f32,
                         track_gen: &mut u64,
                         pending_samples: &mut Vec<f32>,
                         pending_offset: &mut usize,
                         eof_signaled: &mut bool| {
        match cmd {
            OutputCmd::LoadTrack {
                track,
                gain,
                generation,
            } => {
                if output.is_none() {
                    *output = open_cpal_stream(preferred_device.as_deref(), Arc::clone(&shared));
                    if let Some(ref o) = output {
                        eq_proc.update(eq_settings.clone(), o.sample_rate);
                    }
                }
                *current_track = Some(track);
                *crossfade = None;
                automix.set_active_transition(false);
                *track_gain = gain;
                *track_gen = generation;
                pending_samples.clear();
                *pending_offset = 0;
                *eof_signaled = false;
            }
            OutputCmd::CrossfadeTo {
                track,
                gain,
                generation,
                duration_secs,
                bass_swap,
            } => {
                if output.is_none() {
                    *output = open_cpal_stream(preferred_device.as_deref(), Arc::clone(&shared));
                }
                if current_track.is_some() {
                    let sr = output.as_ref().map(|o| o.sample_rate).unwrap_or(48_000);
                    *crossfade = Some(CrossfadeDeck {
                        incoming: track,
                        incoming_gain: gain,
                        incoming_gen: generation,
                        mixer: TransitionMixer::new(sr, duration_secs, bass_swap),
                        in_buf: Vec::new(),
                        out_buf: Vec::new(),
                    });
                    automix.set_active_transition(true);
                } else {
                    *current_track = Some(track);
                    *track_gain = gain;
                    *track_gen = generation;
                    *eof_signaled = false;
                }
            }
            OutputCmd::UpdateEq(new_eq) => {
                *eq_settings = new_eq;
                let sr = output.as_ref().map(|o| o.sample_rate).unwrap_or(48_000);
                eq_proc.update(eq_settings.clone(), sr);
            }
            OutputCmd::Seek(target_ms) => {
                *crossfade = None;
                automix.set_active_transition(false);
                if let Some(ref mut track) = current_track {
                    match track.seek_ms(target_ms) {
                        Ok(actual) => {
                            shared.position_ms.store(actual, Ordering::Relaxed);
                            pending_samples.clear();
                            *pending_offset = 0;
                            *eof_signaled = false;
                        }
                        Err(err) => warn!(error = %err, "Audio seek failed"),
                    }
                }
            }
            OutputCmd::Pause | OutputCmd::Resume => {}
            OutputCmd::Stop => {
                *current_track = None;
                *crossfade = None;
                automix.set_active_transition(false);
                pending_samples.clear();
                *pending_offset = 0;
                *eof_signaled = true;
            }
            OutputCmd::SelectDevice(dev) => {
                *preferred_device = dev;
                *output = open_cpal_stream(preferred_device.as_deref(), Arc::clone(&shared));
                if let Some(ref o) = output {
                    eq_proc.update(eq_settings.clone(), o.sample_rate);
                }
            }
        }
    };

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            apply_cmd(
                cmd,
                &mut output,
                &mut preferred_device,
                &mut eq_settings,
                &mut eq_proc,
                &mut current_track,
                &mut crossfade,
                &mut track_gain,
                &mut track_gen,
                &mut pending_samples,
                &mut pending_offset,
                &mut eof_signaled,
            );
        }

        if shared.paused.load(Ordering::Relaxed) || current_track.is_none() {
            match cmd_rx.recv_timeout(Duration::from_millis(20)) {
                Ok(cmd) => apply_cmd(
                    cmd,
                    &mut output,
                    &mut preferred_device,
                    &mut eq_settings,
                    &mut eq_proc,
                    &mut current_track,
                    &mut crossfade,
                    &mut track_gain,
                    &mut track_gen,
                    &mut pending_samples,
                    &mut pending_offset,
                    &mut eof_signaled,
                ),
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            }
            continue;
        }

        let Some(ref mut out_stream) = output else {
            thread::sleep(Duration::from_millis(25));
            continue;
        };

        if pending_offset < pending_samples.len() {
            let written = out_stream
                .producer
                .push_slice(&pending_samples[pending_offset..]);
            pending_offset += written;
            if pending_offset < pending_samples.len() {
                thread::sleep(Duration::from_millis(6));
                continue;
            }
            pending_samples.clear();
            pending_offset = 0;
        }

        if out_stream.producer.vacant_len() < 4096 {
            thread::sleep(Duration::from_millis(6));
            continue;
        }

        // Dual-deck AutoMix transition rendering when active
        if let Some(ref mut cf) = crossfade {
            let mut promote_incoming = false;

            while cf.out_buf.len() < 2048 {
                if let Some(ref mut out_track) = current_track {
                    match out_track.next_stereo_packet() {
                        Ok(Some((mut stereo, _))) => {
                            if (track_gain - 1.0).abs() > 0.001 {
                                for s in &mut stereo {
                                    *s *= track_gain;
                                }
                            }
                            let res = resample_stereo_linear(
                                &stereo,
                                out_track.sample_rate,
                                out_stream.sample_rate,
                            );
                            cf.out_buf.extend_from_slice(&res);
                        }
                        _ => {
                            promote_incoming = true;
                            break;
                        }
                    }
                } else {
                    promote_incoming = true;
                    break;
                }
            }

            while cf.in_buf.len() < 2048 {
                match cf.incoming.next_stereo_packet() {
                    Ok(Some((mut stereo, in_pts_ms))) => {
                        if (cf.incoming_gain - 1.0).abs() > 0.001 {
                            for s in &mut stereo {
                                *s *= cf.incoming_gain;
                            }
                        }
                        let res = resample_stereo_linear(
                            &stereo,
                            cf.incoming.sample_rate,
                            out_stream.sample_rate,
                        );
                        cf.in_buf.extend_from_slice(&res);
                        shared.position_ms.store(in_pts_ms, Ordering::Relaxed);
                    }
                    _ => break,
                }
            }

            let pair_len = cf.out_buf.len().min(cf.in_buf.len()) & !1;
            if pair_len >= 2 {
                let mut mixed = Vec::with_capacity(pair_len);
                cf.mixer
                    .mix_block(&cf.out_buf[..pair_len], &cf.in_buf[..pair_len], &mut mixed);
                cf.out_buf.drain(..pair_len);
                cf.in_buf.drain(..pair_len);
                eq_proc.process_interleaved(&mut mixed);
                pending_samples = mixed;
                pending_offset = 0;
            }

            if promote_incoming || cf.mixer.is_finished() {
                if let Some(finished_cf) = crossfade.take() {
                    current_track = Some(finished_cf.incoming);
                    track_gain = finished_cf.incoming_gain;
                    track_gen = finished_cf.incoming_gen;
                    eof_signaled = false;
                    automix.set_active_transition(false);
                }
            }
            continue;
        }

        // Standard single-deck decoding + live 10-band Equalizer DSP
        if let Some(ref mut track) = current_track {
            match track.next_stereo_packet() {
                Ok(Some((mut stereo, pts_ms))) => {
                    if (track_gain - 1.0).abs() > 0.001 {
                        for s in &mut stereo {
                            *s *= track_gain;
                        }
                    }
                    let mut resampled =
                        resample_stereo_linear(&stereo, track.sample_rate, out_stream.sample_rate);
                    eq_proc.process_interleaved(&mut resampled);
                    pending_samples = resampled;
                    pending_offset = 0;
                    shared.position_ms.store(pts_ms, Ordering::Relaxed);
                }
                Ok(None) => {
                    if !eof_signaled && out_stream.producer.occupied_len() == 0 {
                        eof_signaled = true;
                        current_track = None;
                        let _ = ended_tx.send(track_gen);
                    } else {
                        thread::sleep(Duration::from_millis(15));
                    }
                }
                Err(err) => {
                    warn!(error = %err, "Decoder packet error");
                    if !eof_signaled {
                        eof_signaled = true;
                        current_track = None;
                        let _ = ended_tx.send(track_gen);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_engine_constructs_without_tokio_runtime() {
        let innertube = Arc::new(InnerTubeClient::new("en", "US"));
        let resolver = Arc::new(StreamResolver::new());
        let settings = Arc::new(SettingsStore::load_default());
        let db = Arc::new(LibraryDb::open_in_memory().expect("in-memory db"));

        // Must NOT panic when constructed outside a Tokio runtime (as in Tauri's main())
        let engine = AudioEngine::new(innertube, resolver, settings, db);
        assert_eq!(engine.snapshot().status, PlaybackStatus::Idle);
    }
}


