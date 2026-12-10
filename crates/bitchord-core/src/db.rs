use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use tracing::info;

use crate::error::CoreResult;
use crate::models::{
    DownloadEntry, HistoryBackupRow, LocalFolderInfo, LocalPlaylist, LocalTrackEntry,
    PortableBackup, ReplayPeriod, ReplayStats, ReplayTopAlbum, ReplayTopArtist, ReplayTopSong,
    Song,
};

pub struct LibraryDb {
    conn: Mutex<Connection>,
    path: Option<PathBuf>,
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl LibraryDb {
    pub fn open_default() -> CoreResult<Self> {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BitChord");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("library.db");
        let conn = Connection::open(&path)?;
        let db = Self {
            conn: Mutex::new(conn),
            path: Some(path.clone()),
        };
        db.init_schema()?;
        info!(path = %path.display(), "Opened BitChord SQLite library database");
        Ok(db)
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
            path: None,
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn db_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn init_schema(&self) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS play_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL,
                title TEXT NOT NULL,
                artist_text TEXT NOT NULL,
                album_name TEXT,
                album_browse_id TEXT,
                thumbnail_url TEXT,
                song_json TEXT NOT NULL,
                played_ms INTEGER NOT NULL DEFAULT 0,
                played_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_played_at ON play_history(played_at DESC);
            CREATE INDEX IF NOT EXISTS idx_history_video_id ON play_history(video_id);

            CREATE TABLE IF NOT EXISTS liked_songs (
                video_id TEXT PRIMARY KEY,
                song_json TEXT NOT NULL,
                liked_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                source TEXT NOT NULL DEFAULT 'local',
                cover_url TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT NOT NULL,
                position INTEGER NOT NULL,
                video_id TEXT NOT NULL,
                song_json TEXT NOT NULL,
                PRIMARY KEY (playlist_id, position),
                FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS downloads (
                video_id TEXT PRIMARY KEY,
                song_json TEXT NOT NULL,
                file_path TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                codec TEXT NOT NULL,
                bitrate_kbps INTEGER NOT NULL,
                downloaded_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS local_folders (
                path TEXT PRIMARY KEY,
                added_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS local_tracks (
                video_id TEXT PRIMARY KEY,
                folder_path TEXT NOT NULL,
                file_path TEXT NOT NULL UNIQUE,
                format TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                song_json TEXT NOT NULL,
                FOREIGN KEY (folder_path) REFERENCES local_folders(path) ON DELETE CASCADE
            );
            ",
        )?;
        Ok(())
    }

    // ---- Play History & Replay ----------------------------------------------

    pub fn record_play(&self, song: &Song, played_ms: u64) -> CoreResult<()> {
        let conn = self.conn.lock();
        let song_json = serde_json::to_string(song)?;
        conn.execute(
            "INSERT INTO play_history (video_id, title, artist_text, album_name, album_browse_id, thumbnail_url, song_json, played_ms, played_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                song.video_id,
                song.title,
                song.display_artist(),
                song.album_name,
                song.album_browse_id,
                song.thumbnail_url,
                song_json,
                played_ms as i64,
                now_unix_secs(),
            ],
        )?;
        Ok(())
    }

    pub fn recent_songs(&self, limit: usize) -> CoreResult<Vec<Song>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT song_json FROM (
                SELECT video_id, song_json, MAX(played_at) AS last_played
                FROM play_history
                GROUP BY video_id
                ORDER BY last_played DESC
                LIMIT ?1
            )",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |r| r.get::<_, String>(0))?
            .filter_map(|res| res.ok())
            .filter_map(|json| serde_json::from_str::<Song>(&json).ok())
            .collect();
        Ok(rows)
    }

    pub fn replay_stats(&self, period: ReplayPeriod) -> CoreResult<ReplayStats> {
        let conn = self.conn.lock();
        let cutoff = match period {
            ReplayPeriod::Week => now_unix_secs() - 7 * 86_400,
            ReplayPeriod::Month => now_unix_secs() - 30 * 86_400,
            ReplayPeriod::AllTime => 0,
        };

        let mut stmt = conn.prepare(
            "SELECT song_json, played_ms FROM play_history WHERE played_at >= ?1 ORDER BY played_at DESC",
        )?;

        let mut total_plays = 0u64;
        let mut total_listen_ms = 0u64;
        let mut song_map: HashMap<String, (Song, u64, u64)> = HashMap::new();
        let mut artist_map: HashMap<String, (Option<String>, Option<String>, u64, u64)> =
            HashMap::new();
        let mut album_map: HashMap<String, (String, String, Option<String>, Option<String>, u64)> =
            HashMap::new();

        let rows = stmt.query_map(params![cutoff], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;

        for row in rows.flatten() {
            let Ok(song) = serde_json::from_str::<Song>(&row.0) else {
                continue;
            };
            let ms = if row.1 > 0 {
                row.1 as u64
            } else {
                song.duration_secs.unwrap_or(180) * 1000
            };

            total_plays += 1;
            total_listen_ms += ms;

            song_map
                .entry(song.video_id.clone())
                .and_modify(|e| {
                    e.1 += 1;
                    e.2 += ms;
                })
                .or_insert_with(|| (song.clone(), 1, ms));

            let primary_artist = song
                .artists
                .first()
                .map(|a| (a.name.clone(), a.browse_id.clone()))
                .unwrap_or_else(|| (song.display_artist(), None));

            if !primary_artist.0.is_empty() {
                artist_map
                    .entry(primary_artist.0)
                    .and_modify(|e| {
                        e.2 += 1;
                        e.3 += ms;
                        if e.1.is_none() {
                            e.1 = song.thumbnail_url.clone();
                        }
                    })
                    .or_insert((primary_artist.1, song.thumbnail_url.clone(), 1, ms));
            }

            if let Some(ref album) = song.album_name {
                if !album.trim().is_empty() {
                    let key = format!("{}|{}", album, song.display_artist());
                    album_map
                        .entry(key)
                        .and_modify(|e| e.4 += 1)
                        .or_insert((
                            album.clone(),
                            song.display_artist(),
                            song.album_browse_id.clone(),
                            song.thumbnail_url.clone(),
                            1,
                        ));
                }
            }
        }

        let unique_tracks = song_map.len() as u64;
        let unique_artists = artist_map.len() as u64;

        let mut top_songs: Vec<ReplayTopSong> = song_map
            .into_values()
            .map(|(song, play_count, total_ms)| ReplayTopSong {
                song,
                play_count,
                total_ms,
            })
            .collect();
        top_songs.sort_by(|a, b| b.play_count.cmp(&a.play_count).then(b.total_ms.cmp(&a.total_ms)));
        top_songs.truncate(15);

        let mut top_artists: Vec<ReplayTopArtist> = artist_map
            .into_iter()
            .map(|(name, (browse_id, thumbnail_url, play_count, total_ms))| ReplayTopArtist {
                name,
                browse_id,
                thumbnail_url,
                play_count,
                total_ms,
            })
            .collect();
        top_artists.sort_by(|a, b| b.play_count.cmp(&a.play_count).then(b.total_ms.cmp(&a.total_ms)));
        top_artists.truncate(10);

        let mut top_albums: Vec<ReplayTopAlbum> = album_map
            .into_values()
            .map(|(name, artist, browse_id, thumbnail_url, play_count)| ReplayTopAlbum {
                name,
                artist,
                browse_id,
                thumbnail_url,
                play_count,
            })
            .collect();
        top_albums.sort_by(|a, b| b.play_count.cmp(&a.play_count));
        top_albums.truncate(10);

        let liked_count: u64 = conn
            .query_row("SELECT COUNT(*) FROM liked_songs", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as u64;

        Ok(ReplayStats {
            period,
            total_plays,
            total_listen_ms,
            unique_tracks,
            unique_artists,
            liked_count,
            top_songs,
            top_artists,
            top_albums,
        })
    }

    // ---- Liked Songs --------------------------------------------------------

    pub fn toggle_like(&self, song: &Song) -> CoreResult<bool> {
        let conn = self.conn.lock();
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM liked_songs WHERE video_id = ?1",
                params![song.video_id],
                |_| Ok(true),
            )
            .optional()?
            .unwrap_or(false);

        if exists {
            conn.execute("DELETE FROM liked_songs WHERE video_id = ?1", params![song.video_id])?;
            Ok(false)
        } else {
            let json = serde_json::to_string(song)?;
            conn.execute(
                "INSERT OR REPLACE INTO liked_songs (video_id, song_json, liked_at) VALUES (?1, ?2, ?3)",
                params![song.video_id, json, now_unix_secs()],
            )?;
            Ok(true)
        }
    }

    pub fn liked_songs(&self) -> CoreResult<Vec<Song>> {
        let conn = self.conn.lock();
        let mut stmt =
            conn.prepare("SELECT song_json FROM liked_songs ORDER BY liked_at DESC")?;
        let songs = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .filter_map(|r| r.ok())
            .filter_map(|s| serde_json::from_str::<Song>(&s).ok())
            .collect();
        Ok(songs)
    }

    // ---- Local / Imported Playlists -----------------------------------------

    pub fn create_playlist(
        &self,
        name: &str,
        description: Option<&str>,
        source: &str,
        cover_url: Option<&str>,
        tracks: &[Song],
    ) -> CoreResult<LocalPlaylist> {
        let id = format!("pl_{}_{}", now_unix_secs(), rand::random::<u32>());
        let created_at = now_unix_secs();
        let cover = cover_url
            .map(String::from)
            .or_else(|| tracks.first().and_then(|t| t.thumbnail_url.clone()));

        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO playlists (id, name, description, source, cover_url, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, name, description, source, cover, created_at],
        )?;
        for (idx, song) in tracks.iter().enumerate() {
            let song_json = serde_json::to_string(song)?;
            tx.execute(
                "INSERT INTO playlist_tracks (playlist_id, position, video_id, song_json)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, idx as i64, song.video_id, song_json],
            )?;
        }
        tx.commit()?;

        Ok(LocalPlaylist {
            id,
            name: name.to_string(),
            description: description.map(String::from),
            source: source.to_string(),
            cover_url: cover,
            created_at,
            tracks: tracks.to_vec(),
        })
    }

    pub fn add_track_to_playlist(&self, playlist_id: &str, song: &Song) -> CoreResult<()> {
        let conn = self.conn.lock();
        let next_pos: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let song_json = serde_json::to_string(song)?;
        conn.execute(
            "INSERT INTO playlist_tracks (playlist_id, position, video_id, song_json) VALUES (?1, ?2, ?3, ?4)",
            params![playlist_id, next_pos, song.video_id, song_json],
        )?;
        if let Some(ref thumb) = song.thumbnail_url {
            let _ = conn.execute(
                "UPDATE playlists SET cover_url = COALESCE(cover_url, ?1) WHERE id = ?2",
                params![thumb, playlist_id],
            );
        }
        Ok(())
    }

    pub fn delete_playlist(&self, playlist_id: &str) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![playlist_id])?;
        Ok(())
    }

    pub fn list_playlists(&self) -> CoreResult<Vec<LocalPlaylist>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, source, cover_url, created_at FROM playlists ORDER BY created_at DESC",
        )?;
        let meta_rows: Vec<(String, String, Option<String>, String, Option<String>, i64)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .flatten()
            .collect();

        let mut track_stmt = conn.prepare(
            "SELECT song_json FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC",
        )?;

        let mut playlists = Vec::with_capacity(meta_rows.len());
        for (id, name, description, source, cover_url, created_at) in meta_rows {
            let tracks: Vec<Song> = track_stmt
                .query_map(params![id], |r| r.get::<_, String>(0))?
                .flatten()
                .filter_map(|s| serde_json::from_str::<Song>(&s).ok())
                .collect();
            playlists.push(LocalPlaylist {
                id,
                name,
                description,
                source,
                cover_url,
                created_at,
                tracks,
            });
        }
        Ok(playlists)
    }

    // ---- Offline Downloads --------------------------------------------------

    pub fn upsert_download(&self, entry: &DownloadEntry) -> CoreResult<()> {
        let conn = self.conn.lock();
        let song_json = serde_json::to_string(&entry.song)?;
        conn.execute(
            "INSERT OR REPLACE INTO downloads (video_id, song_json, file_path, size_bytes, codec, bitrate_kbps, downloaded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entry.song.video_id,
                song_json,
                entry.file_path,
                entry.size_bytes as i64,
                entry.codec,
                entry.bitrate_kbps as i64,
                entry.downloaded_at,
            ],
        )?;
        Ok(())
    }

    pub fn remove_download(&self, video_id: &str) -> CoreResult<Option<String>> {
        let conn = self.conn.lock();
        let path: Option<String> = conn
            .query_row(
                "SELECT file_path FROM downloads WHERE video_id = ?1",
                params![video_id],
                |r| r.get(0),
            )
            .optional()?;
        conn.execute("DELETE FROM downloads WHERE video_id = ?1", params![video_id])?;
        Ok(path)
    }

    pub fn get_download_path(&self, video_id: &str) -> Option<String> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT file_path FROM downloads WHERE video_id = ?1",
            params![video_id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .filter(|p| Path::new(p).is_file())
    }

    pub fn list_downloads(&self) -> CoreResult<Vec<DownloadEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT song_json, file_path, size_bytes, codec, bitrate_kbps, downloaded_at
             FROM downloads ORDER BY downloaded_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })?
            .flatten()
            .filter_map(|(json, file_path, size_bytes, codec, bitrate_kbps, downloaded_at)| {
                let song = serde_json::from_str::<Song>(&json).ok()?;
                Some(DownloadEntry {
                    song,
                    file_path,
                    size_bytes: size_bytes.max(0) as u64,
                    codec,
                    bitrate_kbps: bitrate_kbps.max(0) as u32,
                    downloaded_at,
                })
            })
            .collect();
        Ok(rows)
    }

    // ---- Local Music Library ------------------------------------------------

    pub fn add_local_folder(&self, folder_path: &str) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR IGNORE INTO local_folders (path, added_at) VALUES (?1, ?2)",
            params![folder_path, now_unix_secs()],
        )?;
        Ok(())
    }

    pub fn remove_local_folder(&self, folder_path: &str) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM local_folders WHERE path = ?1", params![folder_path])?;
        Ok(())
    }

    pub fn list_local_folders(&self) -> CoreResult<Vec<LocalFolderInfo>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT f.path, f.added_at, COUNT(t.video_id)
             FROM local_folders f
             LEFT JOIN local_tracks t ON t.folder_path = f.path
             GROUP BY f.path
             ORDER BY f.added_at DESC",
        )?;
        let folders = stmt
            .query_map([], |r| {
                Ok(LocalFolderInfo {
                    path: r.get(0)?,
                    added_at: r.get(1)?,
                    track_count: r.get::<_, i64>(2)? as usize,
                })
            })?
            .flatten()
            .collect();
        Ok(folders)
    }

    pub fn replace_folder_tracks(
        &self,
        folder_path: &str,
        tracks: &[LocalTrackEntry],
    ) -> CoreResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM local_tracks WHERE folder_path = ?1",
            params![folder_path],
        )?;
        for t in tracks {
            let song_json = serde_json::to_string(&t.song)?;
            tx.execute(
                "INSERT OR REPLACE INTO local_tracks (video_id, folder_path, file_path, format, size_bytes, song_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    t.song.video_id,
                    folder_path,
                    t.file_path,
                    t.format,
                    t.size_bytes as i64,
                    song_json,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_local_tracks(&self) -> CoreResult<Vec<LocalTrackEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT song_json, file_path, folder_path, format, size_bytes FROM local_tracks ORDER BY file_path ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            })?
            .flatten()
            .filter_map(|(json, file_path, folder_path, format, size_bytes)| {
                let song = serde_json::from_str::<Song>(&json).ok()?;
                Some(LocalTrackEntry {
                    song,
                    file_path,
                    folder_path,
                    format,
                    size_bytes: size_bytes.max(0) as u64,
                })
            })
            .collect();
        Ok(rows)
    }

    pub fn resolve_local_file_path(&self, video_id: &str) -> Option<String> {
        if let Some(dl) = self.get_download_path(video_id) {
            return Some(dl);
        }
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT file_path FROM local_tracks WHERE video_id = ?1",
            params![video_id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .filter(|p| Path::new(p).is_file())
    }

    // ---- Portable JSON Backup & Restore -------------------------------------

    pub fn export_backup(&self) -> CoreResult<PortableBackup> {
        let liked_songs = self.liked_songs()?;
        let playlists = self.list_playlists()?;
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT song_json, played_ms, played_at FROM play_history ORDER BY played_at DESC LIMIT 2000",
        )?;
        let recent_history = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?
            .flatten()
            .filter_map(|(json, played_ms, played_at)| {
                let song = serde_json::from_str::<Song>(&json).ok()?;
                Some(HistoryBackupRow {
                    song,
                    played_ms: played_ms.max(0) as u64,
                    played_at,
                })
            })
            .collect();

        Ok(PortableBackup {
            version: 1,
            exported_at: now_unix_secs(),
            liked_songs,
            playlists,
            recent_history,
        })
    }

    pub fn import_backup(&self, backup: &PortableBackup) -> CoreResult<usize> {
        let mut imported = 0usize;
        {
            let conn = self.conn.lock();
            for song in &backup.liked_songs {
                let json = serde_json::to_string(song)?;
                conn.execute(
                    "INSERT OR IGNORE INTO liked_songs (video_id, song_json, liked_at) VALUES (?1, ?2, ?3)",
                    params![song.video_id, json, now_unix_secs()],
                )?;
                imported += 1;
            }
            for row in &backup.recent_history {
                let json = serde_json::to_string(&row.song)?;
                conn.execute(
                    "INSERT INTO play_history (video_id, title, artist_text, album_name, album_browse_id, thumbnail_url, song_json, played_ms, played_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        row.song.video_id,
                        row.song.title,
                        row.song.display_artist(),
                        row.song.album_name,
                        row.song.album_browse_id,
                        row.song.thumbnail_url,
                        json,
                        row.played_ms as i64,
                        row.played_at,
                    ],
                )?;
                imported += 1;
            }
        }
        for pl in &backup.playlists {
            let _ = self.create_playlist(
                &pl.name,
                pl.description.as_deref(),
                &pl.source,
                pl.cover_url.as_deref(),
                &pl.tracks,
            );
            imported += 1;
        }
        Ok(imported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ArtistRef;

    fn sample_song(id: &str, artist: &str, album: &str) -> Song {
        Song {
            video_id: id.into(),
            title: format!("Title {id}"),
            artists: vec![ArtistRef {
                name: artist.into(),
                browse_id: Some("UCtest".into()),
            }],
            artist_text: artist.into(),
            album_name: Some(album.into()),
            album_browse_id: None,
            duration_secs: Some(200),
            duration_text: Some("3:20".into()),
            thumbnail_url: None,
            is_explicit: false,
            is_video: false,
        }
    }

    #[test]
    fn sqlite_likes_playlists_history_replay_and_backup_roundtrip() {
        let db = LibraryDb::open_in_memory().unwrap();
        let s1 = sample_song("vid1", "The Weeknd", "After Hours");
        let s2 = sample_song("vid2", "Daft Punk", "RAM");

        assert!(db.toggle_like(&s1).unwrap());
        assert_eq!(db.liked_songs().unwrap().len(), 1);

        db.record_play(&s1, 200_000).unwrap();
        db.record_play(&s1, 180_000).unwrap();
        db.record_play(&s2, 240_000).unwrap();

        let stats = db.replay_stats(ReplayPeriod::AllTime).unwrap();
        assert_eq!(stats.total_plays, 3);
        assert_eq!(stats.unique_tracks, 2);
        assert_eq!(stats.top_songs[0].song.video_id, "vid1");
        assert_eq!(stats.top_songs[0].play_count, 2);
        assert_eq!(stats.liked_count, 1);

        let pl = db
            .create_playlist("Favorites", Some("Test"), "local", None, &[s1.clone(), s2.clone()])
            .unwrap();
        assert_eq!(pl.tracks.len(), 2);
        assert_eq!(db.list_playlists().unwrap().len(), 1);

        let backup = db.export_backup().unwrap();
        let db2 = LibraryDb::open_in_memory().unwrap();
        assert!(db2.import_backup(&backup).unwrap() >= 4);
        assert_eq!(db2.liked_songs().unwrap().len(), 1);
        assert_eq!(db2.list_playlists().unwrap().len(), 1);
    }
}
