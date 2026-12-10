use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use rand::Rng;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, oneshot};
use tokio_tungstenite::tungstenite::Message;
use tracing::{info, warn};

use crate::audio::AudioEngine;
use crate::cross_control::detect_lan_ip;
use crate::error::{CoreError, CoreResult};
use crate::models::{
    ListenTogetherRole, ListenTogetherStatus, PlaybackStatus, RoomParticipant, Song,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum RoomPacket {
    Hello {
        name: String,
        room_code: String,
    },
    Sync {
        room_code: String,
        song: Option<Song>,
        is_playing: bool,
        position_ms: u64,
        participants: Vec<RoomParticipant>,
    },
    Participants {
        participants: Vec<RoomParticipant>,
    },
}

struct ActiveRoom {
    role: ListenTogetherRole,
    room_code: String,
    ws_url: String,
    display_name: String,
    participants: Vec<RoomParticipant>,
    synced_track_title: Option<String>,
    drift_ms: i64,
    last_event: Option<String>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

/// Real-time Listen Together engine over WebSocket (`tokio-tungstenite`).
/// - **Host:** Spawns a room WebSocket server and streams playback state/seek sync beacons.
/// - **Guest:** Connects to a host WebSocket URL and keeps local WASAPI playback locked in sync.
pub struct ListenTogetherManager {
    engine: Arc<AudioEngine>,
    state: Arc<Mutex<Option<ActiveRoom>>>,
}

impl ListenTogetherManager {
    pub fn new(engine: Arc<AudioEngine>) -> Arc<Self> {
        Arc::new(Self {
            engine,
            state: Arc::new(Mutex::new(None)),
        })
    }

    pub fn status(&self) -> ListenTogetherStatus {
        let guard = self.state.lock();
        if let Some(ref room) = *guard {
            ListenTogetherStatus {
                role: room.role,
                room_code: Some(room.room_code.clone()),
                ws_url: Some(room.ws_url.clone()),
                display_name: room.display_name.clone(),
                participants: room.participants.clone(),
                synced_track_title: room.synced_track_title.clone(),
                drift_ms: room.drift_ms,
                last_event: room.last_event.clone(),
            }
        } else {
            ListenTogetherStatus {
                role: ListenTogetherRole::Idle,
                room_code: None,
                ws_url: None,
                display_name: "Listener".into(),
                participants: vec![],
                synced_track_title: None,
                drift_ms: 0,
                last_event: None,
            }
        }
    }

    pub async fn host_room(
        self: &Arc<Self>,
        display_name: String,
        port: Option<u16>,
    ) -> CoreResult<ListenTogetherStatus> {
        self.leave();

        let bind_port = port.unwrap_or(47322);
        let listener =
            TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), bind_port))
                .await
                .map_err(|e| {
                    CoreError::Other(format!("Could not bind Listen Together port {bind_port}: {e}"))
                })?;
        let actual_port = listener.local_addr()?.port();
        let lan_ip = detect_lan_ip();
        let ws_url = format!("ws://{lan_ip}:{actual_port}");
        let code = generate_room_code();
        let host_name = if display_name.trim().is_empty() {
            "Host".to_string()
        } else {
            display_name.trim().to_string()
        };

        let host_participant = RoomParticipant {
            id: "host".into(),
            name: host_name.clone(),
            role: "host".into(),
        };

        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();
        let (room_tx, _) = broadcast::channel::<String>(32);

        {
            let mut guard = self.state.lock();
            *guard = Some(ActiveRoom {
                role: ListenTogetherRole::Host,
                room_code: code.clone(),
                ws_url: ws_url.clone(),
                display_name: host_name,
                participants: vec![host_participant],
                synced_track_title: self.engine.snapshot().current_song.map(|s| s.title),
                drift_ms: 0,
                last_event: Some(format!("Hosting room {code}")),
                shutdown_tx: Some(shutdown_tx),
            });
        }

        // Broadcast host playback updates to all connected guests
        let engine_pub = Arc::clone(&self.engine);
        let state_pub = Arc::clone(&self.state);
        let room_tx_pub = room_tx.clone();
        let code_pub = code.clone();

        tokio::spawn(async move {
            let mut pb_rx = engine_pub.subscribe();
            while let Ok(snap) = pb_rx.recv().await {
                let packet = {
                    let mut guard = state_pub.lock();
                    let Some(ref mut room) = *guard else {
                        break;
                    };
                    if room.role != ListenTogetherRole::Host {
                        break;
                    }
                    room.synced_track_title = snap.current_song.as_ref().map(|s| s.title.clone());
                    RoomPacket::Sync {
                        room_code: code_pub.clone(),
                        song: snap.current_song.clone(),
                        is_playing: snap.status == PlaybackStatus::Playing,
                        position_ms: snap.position_ms,
                        participants: room.participants.clone(),
                    }
                };
                if let Ok(json) = serde_json::to_string(&packet) {
                    let _ = room_tx_pub.send(json);
                }
            }
        });

        // Accept guest WebSocket connections
        let state_acc = Arc::clone(&self.state);
        let engine_acc = Arc::clone(&self.engine);
        let code_acc = code.clone();
        tokio::spawn(async move {
            info!(ws_url = %ws_url, code = %code_acc, "Listen Together host room ready");
            let mut next_guest_id = 1u64;
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        info!("Listen Together host room closed");
                        break;
                    }
                    accept = listener.accept() => {
                        if let Ok((stream, _)) = accept {
                            next_guest_id += 1;
                            let guest_id = format!("guest_{next_guest_id}");
                            let st = Arc::clone(&state_acc);
                            let eng = Arc::clone(&engine_acc);
                            let tx = room_tx.clone();
                            let expected_code = code_acc.clone();
                            tokio::spawn(async move {
                                handle_guest_socket(stream, guest_id, expected_code, st, eng, tx).await;
                            });
                        }
                    }
                }
            }
        });

        Ok(self.status())
    }

    pub async fn join_room(
        self: &Arc<Self>,
        ws_url: String,
        room_code: String,
        display_name: String,
    ) -> CoreResult<ListenTogetherStatus> {
        self.leave();

        let url = ws_url.trim().to_string();
        let code = room_code.trim().to_uppercase();
        let guest_name = if display_name.trim().is_empty() {
            "Guest".to_string()
        } else {
            display_name.trim().to_string()
        };

        let (ws_stream, _) = tokio_tungstenite::connect_async(&url)
            .await
            .map_err(|e| CoreError::Other(format!("Could not connect to {url}: {e}")))?;

        let (mut ws_tx, mut ws_rx) = ws_stream.split();
        let hello = RoomPacket::Hello {
            name: guest_name.clone(),
            room_code: code.clone(),
        };
        ws_tx
            .send(Message::Text(serde_json::to_string(&hello)?.into()))
            .await
            .map_err(|e| CoreError::Other(e.to_string()))?;

        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();
        {
            let mut guard = self.state.lock();
            *guard = Some(ActiveRoom {
                role: ListenTogetherRole::Guest,
                room_code: code.clone(),
                ws_url: url.clone(),
                display_name: guest_name.clone(),
                participants: vec![RoomParticipant {
                    id: "self".into(),
                    name: guest_name,
                    role: "guest".into(),
                }],
                synced_track_title: None,
                drift_ms: 0,
                last_event: Some(format!("Joined room {code}")),
                shutdown_tx: Some(shutdown_tx),
            });
        }

        let engine = Arc::clone(&self.engine);
        let state = Arc::clone(&self.state);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        let _ = ws_tx.close().await;
                        break;
                    }
                    incoming = ws_rx.next() => {
                        match incoming {
                            Some(Ok(Message::Text(txt))) => {
                                if let Ok(pkt) = serde_json::from_str::<RoomPacket>(&txt) {
                                    apply_guest_packet(&engine, &state, pkt).await;
                                }
                            }
                            Some(Ok(Message::Close(_))) | None => {
                                if let Some(ref mut room) = *state.lock() {
                                    room.last_event = Some("Host disconnected".into());
                                }
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
        });

        Ok(self.status())
    }

    pub fn leave(&self) -> ListenTogetherStatus {
        let mut guard = self.state.lock();
        if let Some(mut room) = guard.take() {
            if let Some(tx) = room.shutdown_tx.take() {
                let _ = tx.send(());
            }
        }
        drop(guard);
        self.status()
    }
}

async fn handle_guest_socket(
    stream: tokio::net::TcpStream,
    guest_id: String,
    expected_code: String,
    state: Arc<Mutex<Option<ActiveRoom>>>,
    engine: Arc<AudioEngine>,
    room_tx: broadcast::Sender<String>,
) {
    let Ok(ws_stream) = tokio_tungstenite::accept_async(stream).await else {
        return;
    };
    let (mut ws_tx, mut ws_rx) = ws_stream.split();
    let mut sub = room_tx.subscribe();

    // Expect initial Hello packet
    let guest_name = match ws_rx.next().await {
        Some(Ok(Message::Text(txt))) => match serde_json::from_str::<RoomPacket>(&txt) {
            Ok(RoomPacket::Hello { name, room_code })
                if room_code.eq_ignore_ascii_case(&expected_code) =>
            {
                name
            }
            _ => {
                let _ = ws_tx.close().await;
                return;
            }
        },
        _ => return,
    };

    // Register participant & send immediate state sync
    let init_sync = {
        let mut guard = state.lock();
        let Some(ref mut room) = *guard else {
            return;
        };
        room.participants.push(RoomParticipant {
            id: guest_id.clone(),
            name: guest_name.clone(),
            role: "guest".into(),
        });
        room.last_event = Some(format!("{guest_name} joined the room"));
        let snap = engine.snapshot();
        RoomPacket::Sync {
            room_code: expected_code.clone(),
            song: snap.current_song,
            is_playing: snap.status == PlaybackStatus::Playing,
            position_ms: snap.position_ms,
            participants: room.participants.clone(),
        }
    };

    if let Ok(json) = serde_json::to_string(&init_sync) {
        let _ = ws_tx.send(Message::Text(json.clone().into())).await;
        let _ = room_tx.send(json);
    }

    loop {
        tokio::select! {
            Ok(msg) = sub.recv() => {
                if ws_tx.send(Message::Text(msg.into())).await.is_err() {
                    break;
                }
            }
            incoming = ws_rx.next() => {
                if matches!(incoming, None | Some(Ok(Message::Close(_))) | Some(Err(_))) {
                    break;
                }
            }
        }
    }

    // Remove participant on disconnect
    let updated_part = {
        let mut guard = state.lock();
        if let Some(ref mut room) = *guard {
            room.participants.retain(|p| p.id != guest_id);
            room.last_event = Some(format!("{guest_name} left the room"));
            Some(RoomPacket::Participants {
                participants: room.participants.clone(),
            })
        } else {
            None
        }
    };
    if let Some(pkt) = updated_part {
        if let Ok(json) = serde_json::to_string(&pkt) {
            let _ = room_tx.send(json);
        }
    }
}

async fn apply_guest_packet(
    engine: &Arc<AudioEngine>,
    state: &Arc<Mutex<Option<ActiveRoom>>>,
    pkt: RoomPacket,
) {
    match pkt {
        RoomPacket::Sync {
            song,
            is_playing,
            position_ms,
            participants,
            ..
        } => {
            let local = engine.snapshot();
            let drift = position_ms as i64 - local.position_ms as i64;
            {
                if let Some(ref mut room) = *state.lock() {
                    room.participants = participants;
                    room.synced_track_title = song.as_ref().map(|s| s.title.clone());
                    room.drift_ms = drift;
                }
            }

            if let Some(remote_song) = song {
                let same_track = local
                    .current_song
                    .as_ref()
                    .map(|s| s.video_id == remote_song.video_id)
                    .unwrap_or(false);
                if !same_track {
                    if let Err(err) = engine.play_song(remote_song).await {
                        warn!(error = %err, "Listen Together guest failed to load synced track");
                    }
                    if position_ms > 1500 {
                        engine.seek_to(position_ms);
                    }
                } else if drift.abs() > 900 {
                    engine.seek_to(position_ms);
                }

                if is_playing && local.status == PlaybackStatus::Paused {
                    engine.resume();
                } else if !is_playing && local.status == PlaybackStatus::Playing {
                    engine.pause();
                }
            }
        }
        RoomPacket::Participants { participants } => {
            if let Some(ref mut room) = *state.lock() {
                room.participants = participants;
            }
        }
        RoomPacket::Hello { .. } => {}
    }
}

fn generate_room_code() -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    let suffix: String = (0..4)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect();
    format!("BC-{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_well_formed_room_codes() {
        let code = generate_room_code();
        assert!(code.starts_with("BC-"));
        assert_eq!(code.len(), 7);
    }
}
