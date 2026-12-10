use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use rand::Rng;
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;
use tracing::{info, warn};

use crate::audio::AudioEngine;
use crate::error::{CoreError, CoreResult};
use crate::models::CrossControlStatus;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteCommand {
    pin: Option<String>,
    action: String,
    value: Option<f64>,
}

struct RunningServer {
    port: u16,
    bind_url: String,
    pairing_code: String,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

/// Cross Control: local LAN HTTP + WebSocket remote control server.
/// Allows phones, tablets, or secondary PCs on the same Wi-Fi/LAN to control
/// BitChord Desktop with a 6-digit pairing PIN and zero external cloud relay.
pub struct CrossControlServer {
    engine: Arc<AudioEngine>,
    running: Mutex<Option<RunningServer>>,
    clients: Arc<AtomicUsize>,
    last_command: Arc<Mutex<Option<String>>>,
}

impl CrossControlServer {
    pub fn new(engine: Arc<AudioEngine>) -> Arc<Self> {
        Arc::new(Self {
            engine,
            running: Mutex::new(None),
            clients: Arc::new(AtomicUsize::new(0)),
            last_command: Arc::new(Mutex::new(None)),
        })
    }

    pub fn status(&self) -> CrossControlStatus {
        let guard = self.running.lock();
        if let Some(ref srv) = *guard {
            CrossControlStatus {
                running: true,
                port: srv.port,
                bind_url: srv.bind_url.clone(),
                pairing_code: srv.pairing_code.clone(),
                connected_clients: self.clients.load(Ordering::Relaxed),
                last_command: self.last_command.lock().clone(),
            }
        } else {
            CrossControlStatus {
                running: false,
                port: 47321,
                bind_url: format!("http://{}:47321", detect_lan_ip()),
                pairing_code: "------".into(),
                connected_clients: 0,
                last_command: self.last_command.lock().clone(),
            }
        }
    }

    pub async fn start(self: &Arc<Self>, port: u16) -> CoreResult<CrossControlStatus> {
        self.stop();

        let bind_port = if port == 0 { 47321 } else { port };
        let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), bind_port))
            .await
            .map_err(|e| CoreError::Other(format!("Could not bind Cross Control port {bind_port}: {e}")))?;
        let actual_port = listener.local_addr()?.port();
        let lan_ip = detect_lan_ip();
        let bind_url = format!("http://{lan_ip}:{actual_port}");
        let pin = format!("{:06}", rand::thread_rng().gen_range(100_000..999_999));

        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();
        {
            let mut guard = self.running.lock();
            *guard = Some(RunningServer {
                port: actual_port,
                bind_url: bind_url.clone(),
                pairing_code: pin.clone(),
                shutdown_tx: Some(shutdown_tx),
            });
        }

        let engine = Arc::clone(&self.engine);
        let clients = Arc::clone(&self.clients);
        let last_cmd = Arc::clone(&self.last_command);
        let expected_pin = pin.clone();

        tokio::spawn(async move {
            info!(url = %bind_url, "Cross Control LAN server listening");
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        info!("Cross Control server stopped");
                        break;
                    }
                    accept = listener.accept() => {
                        match accept {
                            Ok((stream, _peer)) => {
                                let eng = Arc::clone(&engine);
                                let cli = Arc::clone(&clients);
                                let lc = Arc::clone(&last_cmd);
                                let p = expected_pin.clone();
                                tokio::spawn(async move {
                                    handle_connection(stream, eng, cli, lc, p).await;
                                });
                            }
                            Err(err) => {
                                warn!(error = %err, "Cross Control accept error");
                            }
                        }
                    }
                }
            }
        });

        Ok(self.status())
    }

    pub fn stop(&self) -> CrossControlStatus {
        let mut guard = self.running.lock();
        if let Some(mut srv) = guard.take() {
            if let Some(tx) = srv.shutdown_tx.take() {
                let _ = tx.send(());
            }
        }
        drop(guard);
        self.clients.store(0, Ordering::Relaxed);
        self.status()
    }
}

async fn handle_connection(
    mut stream: TcpStream,
    engine: Arc<AudioEngine>,
    clients: Arc<AtomicUsize>,
    last_cmd: Arc<Mutex<Option<String>>>,
    expected_pin: String,
) {
    let mut peek_buf = [0u8; 2048];
    let n = match stream.peek(&mut peek_buf).await {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let head = String::from_utf8_lossy(&peek_buf[..n]);

    // WebSocket upgrade path (`/ws`)
    if head.contains("Upgrade: websocket") || head.contains("upgrade: websocket") {
        if let Ok(ws_stream) = tokio_tungstenite::accept_async(stream).await {
            clients.fetch_add(1, Ordering::Relaxed);
            let (mut ws_tx, mut ws_rx) = ws_stream.split();
            let mut pb_rx = engine.subscribe();

            // Send initial snapshot immediately
            if let Ok(json) = serde_json::to_string(&engine.snapshot()) {
                let _ = ws_tx.send(Message::Text(json.into())).await;
            }

            loop {
                tokio::select! {
                    Ok(snap) = pb_rx.recv() => {
                        if let Ok(json) = serde_json::to_string(&snap) {
                            if ws_tx.send(Message::Text(json.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    msg = ws_rx.next() => {
                        match msg {
                            Some(Ok(Message::Text(txt))) => {
                                if let Ok(cmd) = serde_json::from_str::<RemoteCommand>(&txt) {
                                    if cmd.pin.as_deref() == Some(expected_pin.as_str()) {
                                        apply_remote_command(&engine, &last_cmd, &cmd).await;
                                    }
                                }
                            }
                            Some(Ok(Message::Close(_))) | None => break,
                            _ => {}
                        }
                    }
                }
            }
            clients.fetch_sub(1, Ordering::Relaxed);
        }
        return;
    }

    // Standard HTTP request
    let mut req_buf = vec![0u8; 8192];
    let read = match stream.read(&mut req_buf).await {
        Ok(r) if r > 0 => r,
        _ => return,
    };
    let req_str = String::from_utf8_lossy(&req_buf[..read]);
    let first_line = req_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");

    if method == "OPTIONS" {
        let _ = write_http(&mut stream, "204 No Content", "text/plain", "").await;
        return;
    }

    if method == "GET" && path == "/api/state" {
        let body = serde_json::to_string(&engine.snapshot()).unwrap_or_else(|_| "{}".into());
        let _ = write_http(&mut stream, "200 OK", "application/json", &body).await;
        return;
    }

    if method == "POST" && path == "/api/command" {
        let body_part = req_str.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<RemoteCommand>(body_part) {
            Ok(cmd) if cmd.pin.as_deref() == Some(expected_pin.as_str()) => {
                apply_remote_command(&engine, &last_cmd, &cmd).await;
                let snap = serde_json::to_string(&engine.snapshot()).unwrap_or_else(|_| "{}".into());
                let _ = write_http(&mut stream, "200 OK", "application/json", &snap).await;
            }
            Ok(_) => {
                let _ = write_http(
                    &mut stream,
                    "401 Unauthorized",
                    "application/json",
                    r#"{"error":"Invalid pairing PIN"}"#,
                )
                .await;
            }
            Err(_) => {
                let _ = write_http(
                    &mut stream,
                    "400 Bad Request",
                    "application/json",
                    r#"{"error":"Malformed command JSON"}"#,
                )
                .await;
            }
        }
        return;
    }

    // Serve compact embedded mobile remote web UI at `/`
    let _ = write_http(&mut stream, "200 OK", "text/html; charset=utf-8", MOBILE_REMOTE_HTML).await;
}

async fn apply_remote_command(
    engine: &Arc<AudioEngine>,
    last_cmd: &Arc<Mutex<Option<String>>>,
    cmd: &RemoteCommand,
) {
    *last_cmd.lock() = Some(cmd.action.clone());
    match cmd.action.as_str() {
        "toggle" => {
            engine.toggle_play_pause();
        }
        "play" => {
            engine.resume();
        }
        "pause" => {
            engine.pause();
        }
        "next" => {
            let _ = engine.next_track().await;
        }
        "prev" | "previous" => {
            let _ = engine.previous_track().await;
        }
        "shuffle" => {
            engine.toggle_shuffle();
        }
        "repeat" => {
            engine.cycle_repeat();
        }
        "volume" => {
            if let Some(v) = cmd.value {
                engine.set_volume(v as f32);
            }
        }
        "seek" => {
            if let Some(ms) = cmd.value {
                engine.seek_to(ms.max(0.0) as u64);
            }
        }
        _ => {}
    }
}

async fn write_http(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &str,
) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).await
}

pub fn detect_lan_ip() -> String {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return "127.0.0.1".into();
    };
    if sock.connect("8.8.8.8:80").is_ok() {
        if let Ok(addr) = sock.local_addr() {
            return addr.ip().to_string();
        }
    }
    "127.0.0.1".into()
}

const MOBILE_REMOTE_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>BitChord Cross Control</title>
<style>
  body { margin:0; font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif; background:#0d0d0f; color:#fff; display:grid; place-items:center; min-height:100vh; padding:18px; }
  .card { width:100%; max-width:380px; background:rgba(32,32,36,.9); border:1px solid rgba(255,255,255,.12); border-radius:22px; padding:22px; box-shadow:0 24px 60px rgba(0,0,0,.55); }
  h1 { font-size:16px; margin:0 0 12px; color:#FA586A; letter-spacing:-.02em; }
  .title { font-size:20px; font-weight:700; margin:12px 0 4px; }
  .artist { font-size:14px; color:rgba(255,255,255,.65); margin-bottom:16px; }
  .row { display:flex; gap:10px; justify-content:center; margin:14px 0; }
  button { border:none; border-radius:999px; background:rgba(255,255,255,.12); color:#fff; padding:12px 18px; font-size:14px; font-weight:600; cursor:pointer; }
  button.primary { background:#FA586A; }
  input { width:100%; box-sizing:border-box; padding:10px 12px; border-radius:10px; border:1px solid rgba(255,255,255,.16); background:#18181b; color:#fff; margin-bottom:10px; }
</style>
</head>
<body>
  <div class="card">
    <h1>BitChord Cross Control</h1>
    <input id="pin" placeholder="Enter 6-digit Pairing PIN" maxlength="6" />
    <div id="title" class="title">Connecting…</div>
    <div id="artist" class="artist">Waiting for BitChord Desktop</div>
    <div class="row">
      <button onclick="send('prev')">Prev</button>
      <button class="primary" onclick="send('toggle')" id="playBtn">Play / Pause</button>
      <button onclick="send('next')">Next</button>
    </div>
    <input id="vol" type="range" min="0" max="1" step="0.02" value="0.85" onchange="send('volume', Number(this.value))" />
  </div>
  <script>
    const ws = new WebSocket((location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host + '/ws');
    ws.onmessage = (e) => {
      const s = JSON.parse(e.data);
      document.getElementById('title').textContent = s.currentSong ? s.currentSong.title : 'Nothing playing';
      document.getElementById('artist').textContent = s.currentSong ? s.currentSong.artistText : 'BitChord Desktop';
      document.getElementById('playBtn').textContent = s.status === 'playing' ? 'Pause' : 'Play';
      document.getElementById('vol').value = s.volume;
    };
    function send(action, value) {
      ws.send(JSON.stringify({ pin: document.getElementById('pin').value.trim(), action, value }));
    }
  </script>
</body>
</html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_valid_ip_string() {
        let ip = detect_lan_ip();
        assert!(!ip.is_empty());
    }
}
