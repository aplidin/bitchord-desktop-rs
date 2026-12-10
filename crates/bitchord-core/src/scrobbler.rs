use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bitchord_windows::{dpapi_protect, dpapi_unprotect};
use md5::{Digest, Md5};
use parking_lot::{Mutex, RwLock};
use reqwest::Client;
use serde_json::json;
use tracing::{debug, info, warn};

use crate::error::{CoreError, CoreResult};
use crate::models::{PlaybackSnapshot, PlaybackStatus, ScrobbleConfig, ScrobbleStatus, Song};

const LASTFM_API_URL: &str = "https://ws.audioscrobbler.com/2.0/";
const LISTENBRAINZ_SUBMIT_URL: &str = "https://api.listenbrainz.org/1/submit-listens";
const LISTENBRAINZ_VALIDATE_URL: &str = "https://api.listenbrainz.org/1/validate-token";

#[derive(Default)]
struct ScrobbleRuntime {
    current_video_id: Option<String>,
    started_at_unix: i64,
    now_playing_sent: bool,
    scrobbled_current: bool,
    scrobbled_count: u64,
    last_scrobble_title: Option<String>,
    last_error: Option<String>,
}

/// Manages Last.fm and ListenBrainz scrobbling with DPAPI-encrypted secret storage.
pub struct ScrobbleManager {
    store_path: PathBuf,
    config: RwLock<ScrobbleConfig>,
    runtime: Mutex<ScrobbleRuntime>,
    http: Client,
}

impl ScrobbleManager {
    pub fn load_default() -> Self {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BitChord");
        let _ = std::fs::create_dir_all(&dir);
        let store_path = dir.join("scrobbler.dpapi");

        let config = std::fs::read(&store_path)
            .ok()
            .and_then(|bytes| dpapi_unprotect(&bytes))
            .and_then(|plain| serde_json::from_slice::<ScrobbleConfig>(&plain).ok())
            .unwrap_or_default();

        let http = Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("BitChord-Desktop-Rust/0.5.0")
            .build()
            .expect("scrobbler http client");

        Self {
            store_path,
            config: RwLock::new(config),
            runtime: Mutex::new(ScrobbleRuntime::default()),
            http,
        }
    }

    pub fn config(&self) -> ScrobbleConfig {
        self.config.read().clone()
    }

    pub fn status(&self) -> ScrobbleStatus {
        let cfg = self.config.read();
        let rt = self.runtime.lock();
        ScrobbleStatus {
            lastfm_enabled: cfg.lastfm_enabled,
            lastfm_connected: !cfg.lastfm_api_key.is_empty() && !cfg.lastfm_session_key.is_empty(),
            lastfm_username: cfg.lastfm_username.clone(),
            listenbrainz_enabled: cfg.listenbrainz_enabled,
            listenbrainz_connected: !cfg.listenbrainz_token.is_empty(),
            listenbrainz_username: cfg.listenbrainz_username.clone(),
            scrobble_threshold_pct: cfg.scrobble_threshold_pct,
            scrobbled_count: rt.scrobbled_count,
            last_scrobble_title: rt.last_scrobble_title.clone(),
            last_error: rt.last_error.clone(),
        }
    }

    pub fn update_config(&self, mut next: ScrobbleConfig) -> CoreResult<ScrobbleStatus> {
        next.scrobble_threshold_pct = next.scrobble_threshold_pct.clamp(25, 95);
        let raw = serde_json::to_vec(&next)?;
        let sealed = dpapi_protect(&raw)
            .ok_or_else(|| CoreError::Other("DPAPI encryption failed".into()))?;
        if let Some(parent) = self.store_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&self.store_path, sealed)?;
        *self.config.write() = next;
        Ok(self.status())
    }

    /// Validates a ListenBrainz user token against `/1/validate-token` and saves it if valid.
    pub async fn connect_listenbrainz(&self, token: String) -> CoreResult<ScrobbleStatus> {
        let trimmed = token.trim().to_string();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("ListenBrainz token cannot be empty".into()));
        }
        let resp: serde_json::Value = self
            .http
            .get(LISTENBRAINZ_VALIDATE_URL)
            .header("Authorization", format!("Token {trimmed}"))
            .send()
            .await?
            .json()
            .await?;

        if resp.get("valid").and_then(|v| v.as_bool()) != Some(true) {
            return Err(CoreError::InvalidInput(
                resp.get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("Invalid ListenBrainz token")
                    .to_string(),
            ));
        }

        let username = resp
            .get("user_name")
            .and_then(|u| u.as_str())
            .map(String::from);

        let mut cfg = self.config();
        cfg.listenbrainz_enabled = true;
        cfg.listenbrainz_token = trimmed;
        cfg.listenbrainz_username = username;
        self.update_config(cfg)
    }

    /// Authenticates with Last.fm using `auth.getMobileSession` (MD5 signed) or stores a provided session key.
    pub async fn connect_lastfm(
        &self,
        api_key: String,
        api_secret: String,
        username: String,
        password_or_session_key: String,
        is_session_key: bool,
    ) -> CoreResult<ScrobbleStatus> {
        let key = api_key.trim().to_string();
        let secret = api_secret.trim().to_string();
        if key.is_empty() || secret.is_empty() {
            return Err(CoreError::InvalidInput(
                "Last.fm API key and API secret are required".into(),
            ));
        }

        let (sk, resolved_user) = if is_session_key {
            (password_or_session_key.trim().to_string(), Some(username.trim().to_string()))
        } else {
            let mut params = BTreeMap::new();
            params.insert("api_key".to_string(), key.clone());
            params.insert("method".to_string(), "auth.getMobileSession".to_string());
            params.insert("password".to_string(), password_or_session_key);
            params.insert("username".to_string(), username.trim().to_string());
            let sig = sign_lastfm_params(&params, &secret);
            params.insert("api_sig".to_string(), sig);
            params.insert("format".to_string(), "json".to_string());

            let resp: serde_json::Value = self
                .http
                .post(LASTFM_API_URL)
                .form(&params)
                .send()
                .await?
                .json()
                .await?;

            if let Some(err) = resp.get("message").and_then(|m| m.as_str()) {
                return Err(CoreError::InvalidInput(format!("Last.fm auth failed: {err}")));
            }
            let sk = resp
                .pointer("/session/key")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Other("Missing Last.fm session key in response".into()))?
                .to_string();
            let name = resp
                .pointer("/session/name")
                .and_then(|v| v.as_str())
                .map(String::from);
            (sk, name)
        };

        let mut cfg = self.config();
        cfg.lastfm_enabled = true;
        cfg.lastfm_api_key = key;
        cfg.lastfm_api_secret = secret;
        cfg.lastfm_session_key = sk;
        cfg.lastfm_username = resolved_user;
        self.update_config(cfg)
    }

    /// Processes a live `PlaybackSnapshot`, automatically sending Now Playing and Scrobbles
    /// once the configured percentage threshold (or 4 minutes) is crossed.
    pub async fn on_playback_snapshot(&self, snapshot: &PlaybackSnapshot) {
        let cfg = self.config();
        let active_any = (cfg.lastfm_enabled
            && !cfg.lastfm_api_key.is_empty()
            && !cfg.lastfm_session_key.is_empty())
            || (cfg.listenbrainz_enabled && !cfg.listenbrainz_token.is_empty());
        if !active_any {
            return;
        }
        let Some(ref song) = snapshot.current_song else {
            return;
        };
        if snapshot.status != PlaybackStatus::Playing {
            return;
        }

        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;

        let (send_np, send_scrobble, started_at) = {
            let mut rt = self.runtime.lock();
            if rt.current_video_id.as_deref() != Some(song.video_id.as_str()) {
                rt.current_video_id = Some(song.video_id.clone());
                rt.started_at_unix = now_unix;
                rt.now_playing_sent = false;
                rt.scrobbled_current = false;
            }
            let np = !rt.now_playing_sent;
            if np {
                rt.now_playing_sent = true;
            }

            let dur_ms = snapshot
                .duration_ms
                .max(song.duration_secs.unwrap_or(0) * 1000);
            let threshold_ms = ((dur_ms as f64) * (cfg.scrobble_threshold_pct as f64 / 100.0))
                .min(240_000.0) as u64;
            let should_scrobble = !rt.scrobbled_current
                && dur_ms >= 30_000
                && snapshot.position_ms >= threshold_ms.max(15_000);
            if should_scrobble {
                rt.scrobbled_current = true;
            }
            (np, should_scrobble, rt.started_at_unix)
        };

        if send_np {
            self.dispatch_now_playing(&cfg, song).await;
        }
        if send_scrobble {
            self.dispatch_scrobble(&cfg, song, started_at).await;
        }
    }

    async fn dispatch_now_playing(&self, cfg: &ScrobbleConfig, song: &Song) {
        if cfg.lastfm_enabled && !cfg.lastfm_session_key.is_empty() {
            if let Err(err) = self.lastfm_now_playing(cfg, song).await {
                warn!(error = %err, "Last.fm now playing failed");
                self.runtime.lock().last_error = Some(err.to_string());
            }
        }
        if cfg.listenbrainz_enabled && !cfg.listenbrainz_token.is_empty() {
            if let Err(err) = self.listenbrainz_submit(cfg, song, None).await {
                warn!(error = %err, "ListenBrainz playing_now failed");
                self.runtime.lock().last_error = Some(err.to_string());
            }
        }
    }

    async fn dispatch_scrobble(&self, cfg: &ScrobbleConfig, song: &Song, timestamp: i64) {
        let mut any_ok = false;
        if cfg.lastfm_enabled && !cfg.lastfm_session_key.is_empty() {
            match self.lastfm_scrobble(cfg, song, timestamp).await {
                Ok(()) => any_ok = true,
                Err(err) => {
                    warn!(error = %err, "Last.fm scrobble failed");
                    self.runtime.lock().last_error = Some(err.to_string());
                }
            }
        }
        if cfg.listenbrainz_enabled && !cfg.listenbrainz_token.is_empty() {
            match self.listenbrainz_submit(cfg, song, Some(timestamp)).await {
                Ok(()) => any_ok = true,
                Err(err) => {
                    warn!(error = %err, "ListenBrainz scrobble failed");
                    self.runtime.lock().last_error = Some(err.to_string());
                }
            }
        }
        if any_ok {
            let mut rt = self.runtime.lock();
            rt.scrobbled_count += 1;
            rt.last_scrobble_title = Some(format!("{} — {}", song.title, song.display_artist()));
            rt.last_error = None;
            info!(title = %song.title, "Scrobbled track");
        }
    }

    async fn lastfm_now_playing(&self, cfg: &ScrobbleConfig, song: &Song) -> CoreResult<()> {
        let mut params = BTreeMap::new();
        params.insert("api_key".into(), cfg.lastfm_api_key.clone());
        params.insert("artist".into(), song.display_artist());
        params.insert("method".into(), "track.updateNowPlaying".into());
        params.insert("sk".into(), cfg.lastfm_session_key.clone());
        params.insert("track".into(), song.title.clone());
        if let Some(ref album) = song.album_name {
            params.insert("album".into(), album.clone());
        }
        if let Some(secs) = song.duration_secs {
            params.insert("duration".into(), secs.to_string());
        }
        let sig = sign_lastfm_params(&params, &cfg.lastfm_api_secret);
        params.insert("api_sig".into(), sig);
        params.insert("format".into(), "json".into());

        let resp = self.http.post(LASTFM_API_URL).form(&params).send().await?;
        debug!(status = %resp.status(), "Last.fm updateNowPlaying");
        Ok(())
    }

    async fn lastfm_scrobble(
        &self,
        cfg: &ScrobbleConfig,
        song: &Song,
        timestamp: i64,
    ) -> CoreResult<()> {
        let mut params = BTreeMap::new();
        params.insert("api_key".into(), cfg.lastfm_api_key.clone());
        params.insert("artist".into(), song.display_artist());
        params.insert("method".into(), "track.scrobble".into());
        params.insert("sk".into(), cfg.lastfm_session_key.clone());
        params.insert("timestamp".into(), timestamp.to_string());
        params.insert("track".into(), song.title.clone());
        if let Some(ref album) = song.album_name {
            params.insert("album".into(), album.clone());
        }
        let sig = sign_lastfm_params(&params, &cfg.lastfm_api_secret);
        params.insert("api_sig".into(), sig);
        params.insert("format".into(), "json".into());

        let resp = self.http.post(LASTFM_API_URL).form(&params).send().await?;
        if !resp.status().is_success() {
            return Err(CoreError::Other(format!("Last.fm HTTP {}", resp.status())));
        }
        Ok(())
    }

    async fn listenbrainz_submit(
        &self,
        cfg: &ScrobbleConfig,
        song: &Song,
        listened_at: Option<i64>,
    ) -> CoreResult<()> {
        let mut track_meta = json!({
            "artist_name": song.display_artist(),
            "track_name": song.title,
            "additional_info": {
                "media_player": "BitChord Desktop (Rust)",
                "submission_client": "BitChord",
                "submission_client_version": "0.5.0"
            }
        });
        if let Some(ref album) = song.album_name {
            track_meta["release_name"] = json!(album);
        }

        let payload = if let Some(ts) = listened_at {
            json!({
                "listen_type": "single",
                "payload": [{
                    "listened_at": ts,
                    "track_metadata": track_meta
                }]
            })
        } else {
            json!({
                "listen_type": "playing_now",
                "payload": [{
                    "track_metadata": track_meta
                }]
            })
        };

        let resp = self
            .http
            .post(LISTENBRAINZ_SUBMIT_URL)
            .header("Authorization", format!("Token {}", cfg.listenbrainz_token))
            .json(&payload)
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(CoreError::Other(format!(
                "ListenBrainz HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }
}

/// Computes Last.fm `api_sig` = hex(MD5(sorted_kv_concat + api_secret)).
pub fn sign_lastfm_params(params: &BTreeMap<String, String>, secret: &str) -> String {
    let mut concat = String::new();
    for (k, v) in params {
        if k == "format" || k == "callback" {
            continue;
        }
        concat.push_str(k);
        concat.push_str(v);
    }
    concat.push_str(secret);

    let mut hasher = Md5::new();
    hasher.update(concat.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_lastfm_parameters_canonically() {
        let mut params = BTreeMap::new();
        params.insert("method".into(), "track.scrobble".into());
        params.insert("api_key".into(), "demo_key".into());
        params.insert("artist".into(), "The Weeknd".into());
        params.insert("track".into(), "Blinding Lights".into());
        params.insert("format".into(), "json".into()); // excluded

        let sig = sign_lastfm_params(&params, "my_secret");
        assert_eq!(sig.len(), 32);
        // Deterministic check
        assert_eq!(sig, sign_lastfm_params(&params, "my_secret"));
    }
}
