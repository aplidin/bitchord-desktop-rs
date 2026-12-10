use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use parking_lot::Mutex;
use reqwest::Client;
use tokio::io::AsyncWriteExt;
use tokio::sync::broadcast;
use tracing::{info, warn};

use crate::db::LibraryDb;
use crate::error::{CoreError, CoreResult};
use crate::innertube::{InnerTubeClient, StreamResolver};
use crate::models::{DownloadEntry, DownloadProgress, Song};
use crate::settings::SettingsStore;

pub struct DownloadManager {
    download_dir: PathBuf,
    http: Client,
    innertube: Arc<InnerTubeClient>,
    resolver: Arc<StreamResolver>,
    settings: Arc<SettingsStore>,
    db: Arc<LibraryDb>,
    active: Mutex<Vec<DownloadProgress>>,
    events_tx: broadcast::Sender<DownloadProgress>,
}

impl DownloadManager {
    pub fn new(
        innertube: Arc<InnerTubeClient>,
        resolver: Arc<StreamResolver>,
        settings: Arc<SettingsStore>,
        db: Arc<LibraryDb>,
    ) -> Arc<Self> {
        let download_dir = dirs::audio_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BitChord")
            .join("Downloads");
        let _ = std::fs::create_dir_all(&download_dir);

        let http = Client::builder()
            .timeout(Duration::from_secs(300))
            .connect_timeout(Duration::from_secs(12))
            .build()
            .expect("Failed to create DownloadManager HTTP client");

        let (events_tx, _) = broadcast::channel(64);

        Arc::new(Self {
            download_dir,
            http,
            innertube,
            resolver,
            settings,
            db,
            active: Mutex::new(Vec::new()),
            events_tx,
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DownloadProgress> {
        self.events_tx.subscribe()
    }

    pub fn download_dir(&self) -> String {
        self.download_dir.to_string_lossy().to_string()
    }

    pub fn list_active(&self) -> Vec<DownloadProgress> {
        self.active.lock().clone()
    }

    pub fn list_completed(&self) -> CoreResult<Vec<DownloadEntry>> {
        self.db.list_downloads()
    }

    pub fn delete_download(&self, video_id: &str) -> CoreResult<()> {
        if let Some(path) = self.db.remove_download(video_id)? {
            let _ = std::fs::remove_file(path);
        }
        Ok(())
    }

    fn update_progress(&self, prog: DownloadProgress) {
        {
            let mut list = self.active.lock();
            if let Some(existing) = list.iter_mut().find(|p| p.video_id == prog.video_id) {
                *existing = prog.clone();
            } else {
                list.push(prog.clone());
            }
            if prog.status == "completed" || prog.status == "error" {
                list.retain(|p| p.video_id != prog.video_id);
            }
        }
        let _ = self.events_tx.send(prog);
    }

    pub fn enqueue(self: &Arc<Self>, song: Song) {
        if song.video_id.starts_with("local:") {
            return;
        }
        if self.db.get_download_path(&song.video_id).is_some() {
            return;
        }

        let mgr = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(err) = mgr.run_download(song.clone()).await {
                warn!(video_id = %song.video_id, error = %err, "Offline download failed");
                mgr.update_progress(DownloadProgress {
                    video_id: song.video_id.clone(),
                    title: song.title.clone(),
                    artist: song.display_artist(),
                    thumbnail_url: song.thumbnail_url.clone(),
                    downloaded_bytes: 0,
                    total_bytes: None,
                    status: "error".into(),
                    error: Some(err.to_string()),
                });
            }
        });
    }

    async fn run_download(&self, song: Song) -> CoreResult<()> {
        self.update_progress(DownloadProgress {
            video_id: song.video_id.clone(),
            title: song.title.clone(),
            artist: song.display_artist(),
            thumbnail_url: song.thumbnail_url.clone(),
            downloaded_bytes: 0,
            total_bytes: None,
            status: "resolving".into(),
            error: None,
        });

        let cfg = self.settings.get();
        let resolved = self
            .resolver
            .resolve_audio(
                &song.video_id,
                cfg.audio_quality.max_kbps(),
                self.innertube.visitor_data().as_deref(),
                &self.innertube.language(),
                &self.innertube.region(),
            )
            .await?;

        let ext = if resolved.mime_type.to_lowercase().contains("webm") {
            "webm"
        } else {
            "m4a"
        };
        let safe_id: String = song
            .video_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let final_path = self.download_dir.join(format!("{safe_id}.{ext}"));
        let part_path = self.download_dir.join(format!("{safe_id}.{ext}.part"));

        let mut req = self.http.get(&resolved.url);
        for (k, v) in &resolved.headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(CoreError::Audio(format!(
                "Download HTTP {}",
                resp.status()
            )));
        }

        let total_bytes = resp.content_length();
        let mut file = tokio::fs::File::create(&part_path).await?;
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        let mut last_emit: u64 = 0;

        while let Some(chunk) = stream.next().await {
            let data = chunk?;
            file.write_all(&data).await?;
            downloaded += data.len() as u64;
            if downloaded - last_emit >= 65_536 || Some(downloaded) == total_bytes {
                last_emit = downloaded;
                self.update_progress(DownloadProgress {
                    video_id: song.video_id.clone(),
                    title: song.title.clone(),
                    artist: song.display_artist(),
                    thumbnail_url: song.thumbnail_url.clone(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    status: "downloading".into(),
                    error: None,
                });
            }
        }
        file.flush().await?;
        drop(file);

        tokio::fs::rename(&part_path, &final_path).await?;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let entry = DownloadEntry {
            song: song.clone(),
            file_path: final_path.to_string_lossy().to_string(),
            size_bytes: downloaded,
            codec: resolved.info.codec.clone(),
            bitrate_kbps: resolved.info.bitrate_kbps,
            downloaded_at: now,
        };
        self.db.upsert_download(&entry)?;

        info!(video_id = %song.video_id, bytes = downloaded, "Completed offline track download");
        self.update_progress(DownloadProgress {
            video_id: song.video_id.clone(),
            title: song.title.clone(),
            artist: song.display_artist(),
            thumbnail_url: song.thumbnail_url.clone(),
            downloaded_bytes: downloaded,
            total_bytes: Some(downloaded),
            status: "completed".into(),
            error: None,
        });
        Ok(())
    }
}
