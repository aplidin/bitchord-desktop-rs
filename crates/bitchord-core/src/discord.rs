use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde_json::json;
use tracing::{debug, info};

use crate::models::{DiscordStatus, PlaybackSnapshot, PlaybackStatus};

/// Official BitChord Desktop Discord Application ID (from DesktopDiscordRpc.kt).
const DISCORD_APPLICATION_ID: &str = "1411019391843172514";

#[cfg(target_os = "windows")]
type IpcStream = std::fs::File;

#[cfg(not(target_os = "windows"))]
type IpcStream = std::os::unix::net::UnixStream;

struct InnerDiscord {
    stream: Option<IpcStream>,
    enabled: bool,
    last_activity_key: String,
    nonce: u64,
}

pub struct DiscordRpcManager {
    inner: Mutex<InnerDiscord>,
}

impl DiscordRpcManager {
    pub fn new(enabled: bool) -> Self {
        let mgr = Self {
            inner: Mutex::new(InnerDiscord {
                stream: None,
                enabled,
                last_activity_key: String::new(),
                nonce: 1,
            }),
        };
        if enabled {
            mgr.refresh_connection();
        }
        mgr
    }

    pub fn set_enabled(&self, enabled: bool) -> DiscordStatus {
        {
            let mut guard = self.inner.lock();
            guard.enabled = enabled;
            if !enabled {
                let _ = clear_activity_locked(&mut guard);
                guard.stream = None;
                guard.last_activity_key.clear();
            }
        }
        if enabled {
            self.refresh_connection()
        } else {
            self.status()
        }
    }

    pub fn status(&self) -> DiscordStatus {
        let guard = self.inner.lock();
        let connected = guard.stream.is_some();
        let status_text = if !guard.enabled {
            "Disabled".to_string()
        } else if connected {
            "Connected to local Discord client".to_string()
        } else {
            "Waiting for Discord desktop client…".to_string()
        };
        DiscordStatus {
            enabled: guard.enabled,
            connected,
            status_text,
        }
    }

    pub fn refresh_connection(&self) -> DiscordStatus {
        let mut guard = self.inner.lock();
        if !guard.enabled {
            return DiscordStatus {
                enabled: false,
                connected: false,
                status_text: "Disabled".into(),
            };
        }

        if let Some(stream) = connect_and_handshake(DISCORD_APPLICATION_ID) {
            info!("Connected to local Discord Rich Presence IPC");
            guard.stream = Some(stream);
            guard.last_activity_key.clear();
        } else {
            guard.stream = None;
        }

        let connected = guard.stream.is_some();
        DiscordStatus {
            enabled: true,
            connected,
            status_text: if connected {
                "Connected to local Discord client".into()
            } else {
                "Discord desktop client not detected".into()
            },
        }
    }

    pub fn sync_playback(&self, snapshot: &PlaybackSnapshot) {
        let mut guard = self.inner.lock();
        if !guard.enabled {
            return;
        }

        if guard.stream.is_none() {
            guard.stream = connect_and_handshake(DISCORD_APPLICATION_ID);
            if guard.stream.is_none() {
                return;
            }
        }

        let Some(ref song) = snapshot.current_song else {
            if !guard.last_activity_key.is_empty() {
                let _ = clear_activity_locked(&mut guard);
                guard.last_activity_key.clear();
            }
            return;
        };

        let is_playing = snapshot.status == PlaybackStatus::Playing;
        // Bucket playhead position into 3-second steps so seeks update timestamps without spamming IPC
        let pos_bucket = snapshot.position_ms / 3000;
        let key = format!(
            "{}|{}|{}",
            song.video_id,
            if is_playing { "play" } else { "pause" },
            if is_playing { pos_bucket } else { 0 }
        );

        if key == guard.last_activity_key {
            return;
        }

        if !is_playing {
            if clear_activity_locked(&mut guard).is_err() {
                guard.stream = None;
            } else {
                guard.last_activity_key = key;
            }
            return;
        }

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let start_secs = now_secs.saturating_sub(snapshot.position_ms / 1000);
        let end_secs = if snapshot.duration_ms > snapshot.position_ms {
            Some(now_secs + (snapshot.duration_ms - snapshot.position_ms) / 1000)
        } else {
            None
        };

        let mut timestamps = json!({ "start": start_secs });
        if let Some(end) = end_secs {
            timestamps["end"] = json!(end);
        }

        let large_image = song
            .thumbnail_url
            .clone()
            .unwrap_or_else(|| "bitchord_logo".to_string());
        let large_text = song
            .album_name
            .clone()
            .unwrap_or_else(|| "BitChord Desktop".to_string());

        let activity = json!({
            "type": 2,
            "details": truncate_discord(&song.title, 128),
            "state": truncate_discord(&song.display_artist(), 128),
            "timestamps": timestamps,
            "assets": {
                "large_image": large_image,
                "large_text": truncate_discord(&large_text, 128),
            },
            "buttons": [
                {
                    "label": "Listen on YouTube Music",
                    "url": format!("https://music.youtube.com/watch?v={}", song.video_id)
                }
            ]
        });

        guard.nonce += 1;
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": activity,
            },
            "nonce": guard.nonce.to_string(),
        });

        if send_frame_locked(&mut guard, 1, &payload.to_string()).is_err() {
            debug!("Discord IPC pipe disconnected, will retry on next update");
            guard.stream = None;
            guard.last_activity_key.clear();
        } else {
            guard.last_activity_key = key;
        }
    }
}

fn truncate_discord(s: &str, max: usize) -> String {
    let trimmed = s.trim();
    if trimmed.len() < 2 {
        return format!("{trimmed}  ");
    }
    trimmed.chars().take(max).collect()
}

fn clear_activity_locked(guard: &mut InnerDiscord) -> std::io::Result<()> {
    guard.nonce += 1;
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
        },
        "nonce": guard.nonce.to_string(),
    });
    send_frame_locked(guard, 1, &payload.to_string())
}

fn send_frame_locked(guard: &mut InnerDiscord, op: u32, payload: &str) -> std::io::Result<()> {
    let Some(ref mut stream) = guard.stream else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotConnected,
            "No Discord IPC pipe",
        ));
    };
    write_ipc_frame(stream, op, payload.as_bytes())?;
    let _ = read_ipc_frame(stream);
    Ok(())
}

fn write_ipc_frame(stream: &mut IpcStream, op: u32, data: &[u8]) -> std::io::Result<()> {
    let mut header = [0u8; 8];
    header[0..4].copy_from_slice(&op.to_le_bytes());
    header[4..8].copy_from_slice(&(data.len() as u32).to_le_bytes());
    stream.write_all(&header)?;
    stream.write_all(data)?;
    stream.flush()
}

fn read_ipc_frame(stream: &mut IpcStream) -> std::io::Result<(u32, Vec<u8>)> {
    let mut header = [0u8; 8];
    stream.read_exact(&mut header)?;
    let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > 1_048_576 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Discord IPC frame too large",
        ));
    }
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf)?;
    Ok((op, buf))
}

fn connect_and_handshake(app_id: &str) -> Option<IpcStream> {
    let mut stream = open_discord_pipe()?;
    let handshake = json!({
        "v": 1,
        "client_id": app_id,
    })
    .to_string();
    write_ipc_frame(&mut stream, 0, handshake.as_bytes()).ok()?;
    let (op, _) = read_ipc_frame(&mut stream).ok()?;
    if op == 1 {
        Some(stream)
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn open_discord_pipe() -> Option<IpcStream> {
    use std::fs::OpenOptions;
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        if let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) {
            return Some(file);
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
fn open_discord_pipe() -> Option<IpcStream> {
    use std::os::unix::net::UnixStream;
    use std::time::Duration;
    let base = std::env::var("XDG_RUNTIME_DIR")
        .or_else(|_| std::env::var("TMPDIR"))
        .unwrap_or_else(|_| "/tmp".to_string());
    for i in 0..10 {
        let path = format!("{base}/discord-ipc-{i}");
        if let Ok(stream) = UnixStream::connect(&path) {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
            return Some(stream);
        }
    }
    None
}
