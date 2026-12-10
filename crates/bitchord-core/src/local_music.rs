use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lofty::file::AudioFile;
use lofty::prelude::{Accessor, TaggedFileExt};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use tracing::{debug, info, warn};
use walkdir::WalkDir;

use crate::db::LibraryDb;
use crate::error::{CoreError, CoreResult};
use crate::models::{ArtistRef, LocalFolderInfo, LocalTrackEntry, Song};

const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "m4a", "aac", "ogg", "wav", "opus", "alac"];

pub struct LocalMusicManager {
    db: Arc<LibraryDb>,
    watcher: Mutex<Option<RecommendedWatcher>>,
}

impl LocalMusicManager {
    pub fn new(db: Arc<LibraryDb>) -> Arc<Self> {
        let mgr = Arc::new(Self {
            db,
            watcher: Mutex::new(None),
        });
        mgr.start_watcher();
        mgr
    }

    fn start_watcher(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(ev) = res {
                if matches!(
                    ev.kind,
                    notify::EventKind::Create(_)
                        | notify::EventKind::Modify(_)
                        | notify::EventKind::Remove(_)
                ) {
                    if let Some(mgr) = weak.upgrade() {
                        debug!("Detected filesystem change in local music folder, rescanning");
                        let _ = mgr.scan_all_folders();
                    }
                }
            }
        });

        match watcher {
            Ok(mut w) => {
                if let Ok(folders) = self.db.list_local_folders() {
                    for f in folders {
                        let _ = w.watch(Path::new(&f.path), RecursiveMode::Recursive);
                    }
                }
                *self.watcher.lock() = Some(w);
            }
            Err(err) => warn!(error = %err, "Failed to initialize local music file watcher"),
        }
    }

    pub fn add_folder(&self, folder_path: &str) -> CoreResult<usize> {
        let trimmed = folder_path.trim().trim_matches('"');
        let path = PathBuf::from(trimmed);
        if !path.is_dir() {
            return Err(CoreError::NotFound(format!(
                "Directory does not exist: {trimmed}"
            )));
        }
        let canonical = path
            .canonicalize()
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();
        self.db.add_local_folder(&canonical)?;
        if let Some(ref mut w) = *self.watcher.lock() {
            let _ = w.watch(Path::new(&canonical), RecursiveMode::Recursive);
        }
        self.scan_folder(&canonical)
    }

    pub fn remove_folder(&self, folder_path: &str) -> CoreResult<()> {
        if let Some(ref mut w) = *self.watcher.lock() {
            let _ = w.unwatch(Path::new(folder_path));
        }
        self.db.remove_local_folder(folder_path)?;
        Ok(())
    }

    pub fn list_folders(&self) -> CoreResult<Vec<LocalFolderInfo>> {
        self.db.list_local_folders()
    }

    pub fn list_tracks(&self) -> CoreResult<Vec<LocalTrackEntry>> {
        self.db.list_local_tracks()
    }

    pub fn scan_all_folders(&self) -> CoreResult<usize> {
        let folders = self.db.list_local_folders()?;
        let mut total = 0usize;
        for folder in folders {
            total += self.scan_folder(&folder.path)?;
        }
        Ok(total)
    }

    pub fn scan_folder(&self, folder_path: &str) -> CoreResult<usize> {
        let mut tracks = Vec::new();
        for entry in WalkDir::new(folder_path)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let ext_low = ext.to_lowercase();
            if !AUDIO_EXTENSIONS.contains(&ext_low.as_str()) {
                continue;
            }
            if let Some(track) = read_local_track(path, folder_path, &ext_low) {
                tracks.push(track);
            }
        }
        let count = tracks.len();
        self.db.replace_folder_tracks(folder_path, &tracks)?;
        info!(folder_path, count, "Scanned local music folder");
        Ok(count)
    }
}

fn read_local_track(path: &Path, folder_path: &str, ext: &str) -> Option<LocalTrackEntry> {
    let meta = std::fs::metadata(path).ok()?;
    let size_bytes = meta.len();
    let file_path = path.to_string_lossy().to_string();

    let mut hasher = DefaultHasher::new();
    file_path.hash(&mut hasher);
    let video_id = format!("local:{:016x}", hasher.finish());

    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    let mut title = fallback_title;
    let mut artist = "Local Artist".to_string();
    let mut album: Option<String> = None;
    let mut duration_secs: Option<u64> = None;

    if let Ok(tagged) = lofty::read_from_path(path) {
        let dur = tagged.properties().duration().as_secs();
        if dur > 0 {
            duration_secs = Some(dur);
        }
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                title = t;
            }
            if let Some(a) = tag.artist().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                artist = a;
            }
            album = tag
                .album()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
        }
    }

    let duration_text = duration_secs.map(|d| format!("{}:{:02}", d / 60, d % 60));

    let song = Song {
        video_id,
        title,
        artists: vec![ArtistRef {
            name: artist.clone(),
            browse_id: None,
        }],
        artist_text: artist,
        album_name: album,
        album_browse_id: None,
        duration_secs,
        duration_text,
        thumbnail_url: None,
        is_explicit: false,
        is_video: false,
    };

    Some(LocalTrackEntry {
        song,
        file_path,
        folder_path: folder_path.to_string(),
        format: ext.to_uppercase(),
        size_bytes,
    })
}
