use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use bitchord_windows::{dpapi_protect, dpapi_unprotect};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use tracing::{debug, info};

use crate::error::{CoreError, CoreResult};
use crate::models::BrowserProfileInfo;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredSession {
    cookie: String,
    source: String,
}

#[derive(Debug, Clone)]
pub struct DiscoveredProfile {
    pub info: BrowserProfileInfo,
    pub cookie_db: PathBuf,
    pub local_state: Option<PathBuf>,
}

pub struct SessionStore {
    path: PathBuf,
}

impl SessionStore {
    pub fn default_store() -> Self {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BitChord");
        Self {
            path: dir.join("session.dpapi"),
        }
    }

    pub fn load(&self) -> Option<(String, String)> {
        let sealed = std::fs::read(&self.path).ok()?;
        let plain = dpapi_unprotect(&sealed)?;
        let parsed: StoredSession = serde_json::from_slice(&plain).ok()?;
        if extract_sapisid(&parsed.cookie).is_none() {
            return None;
        }
        Some((parsed.cookie, parsed.source))
    }

    pub fn save(&self, cookie: &str, source: &str) -> CoreResult<()> {
        if extract_sapisid(cookie).is_none() {
            return Err(CoreError::Auth(
                "Cookie does not contain SAPISID / __Secure-3PAPISID signing token".into(),
            ));
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let payload = serde_json::to_vec(&StoredSession {
            cookie: cookie.trim().to_string(),
            source: source.to_string(),
        })?;
        let sealed = dpapi_protect(&payload)
            .ok_or_else(|| CoreError::Auth("Windows DPAPI protection failed".into()))?;
        std::fs::write(&self.path, sealed)?;
        info!(source, "Saved encrypted YouTube Music session cookie");
        Ok(())
    }

    pub fn clear(&self) -> CoreResult<()> {
        if self.path.exists() {
            std::fs::remove_file(&self.path)?;
        }
        Ok(())
    }
}

/// Extracts Google's SAPISID signing secret from a Cookie header string.
pub fn extract_sapisid(cookie: &str) -> Option<String> {
    let mut fallback = None;
    for part in cookie.split(';') {
        let Some((k, v)) = part.trim().split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if val.is_empty() {
            continue;
        }
        if key == "SAPISID" {
            return Some(val.to_string());
        }
        if key == "__Secure-3PAPISID" || key == "__Secure-1PAPISID" {
            fallback = Some(val.to_string());
        }
    }
    fallback
}

/// Computes Google's `SAPISIDHASH {timestamp}_{sha1_hex}` Authorization header value.
pub fn compute_sapisid_hash(sapisid: &str, origin: &str) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    compute_sapisid_hash_at(sapisid, origin, ts)
}

pub fn compute_sapisid_hash_at(sapisid: &str, origin: &str, ts: u64) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("{ts} {sapisid} {origin}").as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("SAPISIDHASH {ts}_{hex}")
}

/// Discovers installed Chromium (Edge, Chrome, Brave) and Firefox profiles on Windows & Linux.
pub fn discover_browser_profiles() -> Vec<DiscoveredProfile> {
    let mut out = Vec::new();
    let mut idx = 0usize;

    // 1. Chromium-based browsers
    for (browser_name, user_data_dir) in chromium_roots() {
        if !user_data_dir.is_dir() {
            continue;
        }
        let local_state = user_data_dir.join("Local State");
        let local_state_opt = local_state.is_file().then_some(local_state);

        let Ok(entries) = std::fs::read_dir(&user_data_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let prof_name = entry.file_name().to_string_lossy().to_string();
            if matches!(
                prof_name.as_str(),
                "System Profile" | "Guest Profile" | "Crashpad" | "GrShaderCache" | "ShaderCache"
            ) {
                continue;
            }
            let cookie_db = [path.join("Network").join("Cookies"), path.join("Cookies")]
                .into_iter()
                .find(|p| p.is_file());

            if let Some(db) = cookie_db {
                idx += 1;
                out.push(DiscoveredProfile {
                    info: BrowserProfileInfo {
                        id: format!("chromium_{idx}"),
                        browser: browser_name.to_string(),
                        profile: prof_name.clone(),
                        family: "chromium".to_string(),
                        label: format!("{browser_name} · {prof_name}"),
                    },
                    cookie_db: db,
                    local_state: local_state_opt.clone(),
                });
            }
        }
    }

    // 2. Firefox-based browsers
    for (browser_name, profiles_dir) in firefox_roots() {
        if !profiles_dir.is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&profiles_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let db = path.join("cookies.sqlite");
            if db.is_file() {
                idx += 1;
                let prof_name = entry.file_name().to_string_lossy().to_string();
                out.push(DiscoveredProfile {
                    info: BrowserProfileInfo {
                        id: format!("firefox_{idx}"),
                        browser: browser_name.to_string(),
                        profile: prof_name.clone(),
                        family: "firefox".to_string(),
                        label: format!("{browser_name} · {prof_name}"),
                    },
                    cookie_db: db,
                    local_state: None,
                });
            }
        }
    }

    out
}

pub fn import_cookie_from_profile(profile_id: &str) -> CoreResult<(String, String)> {
    let profiles = discover_browser_profiles();
    let profile = profiles
        .into_iter()
        .find(|p| p.info.id == profile_id)
        .ok_or_else(|| CoreError::NotFound(format!("Browser profile '{profile_id}'")))?;

    // Copy cookie SQLite DB to a temp location so open browsers do not block reads
    let temp_db = std::env::temp_dir().join(format!(
        "bitchord_cookie_import_{}_{}.sqlite",
        std::process::id(),
        rand::random::<u32>()
    ));
    std::fs::copy(&profile.cookie_db, &temp_db).map_err(|e| {
        CoreError::Auth(format!(
            "Could not copy browser cookie store (close browser if locked): {e}"
        ))
    })?;

    let result = if profile.info.family == "firefox" {
        read_firefox_youtube_cookies(&temp_db)
    } else {
        read_chromium_youtube_cookies(&temp_db, profile.local_state.as_deref())
    };
    let _ = std::fs::remove_file(&temp_db);

    let cookie = result?;
    if extract_sapisid(&cookie).is_none() {
        return Err(CoreError::Auth(format!(
            "No signed-in YouTube Music session found in {}",
            profile.info.label
        )));
    }
    debug!(profile = %profile.info.label, "Imported YouTube Music browser session");
    Ok((cookie, profile.info.label))
}

fn read_firefox_youtube_cookies(db_path: &Path) -> CoreResult<String> {
    let conn = Connection::open(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT name, value FROM moz_cookies
         WHERE host LIKE '%youtube.com' OR host LIKE '%google.com'",
    )?;
    let mut pairs = Vec::new();
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for (name, val) in rows.flatten() {
        if !val.is_empty() {
            pairs.push(format!("{name}={val}"));
        }
    }
    Ok(pairs.join("; "))
}

fn read_chromium_youtube_cookies(
    db_path: &Path,
    local_state_path: Option<&Path>,
) -> CoreResult<String> {
    let master_key = local_state_path.and_then(unwrap_chromium_windows_key);
    let conn = Connection::open(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT name, value, encrypted_value FROM cookies
         WHERE host_key LIKE '%youtube.com' OR host_key LIKE '%google.com'",
    )?;

    let mut pairs = Vec::new();
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Vec<u8>>(2)?,
        ))
    })?;

    for (name, plain_val, enc_val) in rows.flatten() {
        let value = if !plain_val.is_empty() {
            Some(plain_val)
        } else if !enc_val.is_empty() {
            decrypt_chromium_cookie(&enc_val, master_key.as_deref())
        } else {
            None
        };
        if let Some(v) = value.filter(|s| !s.is_empty()) {
            pairs.push(format!("{name}={v}"));
        }
    }
    Ok(pairs.join("; "))
}

fn unwrap_chromium_windows_key(local_state_path: &Path) -> Option<Vec<u8>> {
    let text = std::fs::read_to_string(local_state_path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let enc_b64 = json.pointer("/os_crypt/encrypted_key")?.as_str()?;
    let raw = BASE64.decode(enc_b64).ok()?;
    // Windows Chromium prefixes the DPAPI blob with ASCII "DPAPI" (5 bytes)
    let dpapi_blob = raw.strip_prefix(b"DPAPI")?;
    dpapi_unprotect(dpapi_blob)
}

fn decrypt_chromium_cookie(encrypted: &[u8], master_key: Option<&[u8]>) -> Option<String> {
    // Chromium v10 / v11 AES-256-GCM: 3-byte prefix + 12-byte nonce + ciphertext+tag
    if encrypted.len() > 15 && (&encrypted[0..3] == b"v10" || &encrypted[0..3] == b"v11") {
        let key = master_key?;
        if key.len() != 32 {
            return None;
        }
        let cipher = Aes256Gcm::new_from_slice(key).ok()?;
        let nonce = Nonce::from_slice(&encrypted[3..15]);
        let plain = cipher.decrypt(nonce, &encrypted[15..]).ok()?;
        // Chromium >= 130 prepends a 32-byte SHA256 domain hash inside the decrypted value
        let utf8_slice = if plain.len() > 32 && std::str::from_utf8(&plain).is_err() {
            &plain[32..]
        } else {
            &plain[..]
        };
        return std::str::from_utf8(utf8_slice).ok().map(String::from);
    }

    // Legacy Windows DPAPI-only cookie
    dpapi_unprotect(encrypted).and_then(|b| String::from_utf8(b).ok())
}

#[cfg(target_os = "windows")]
fn chromium_roots() -> Vec<(&'static str, PathBuf)> {
    let local_app = dirs::data_local_dir().unwrap_or_default();
    vec![
        ("Microsoft Edge", local_app.join("Microsoft").join("Edge").join("User Data")),
        ("Google Chrome", local_app.join("Google").join("Chrome").join("User Data")),
        ("Brave", local_app.join("BraveSoftware").join("Brave-Browser").join("User Data")),
        ("Vivaldi", local_app.join("Vivaldi").join("User Data")),
    ]
}

#[cfg(not(target_os = "windows"))]
fn chromium_roots() -> Vec<(&'static str, PathBuf)> {
    let cfg = dirs::config_dir().unwrap_or_default();
    vec![
        ("Google Chrome", cfg.join("google-chrome")),
        ("Chromium", cfg.join("chromium")),
        ("Brave", cfg.join("BraveSoftware").join("Brave-Browser")),
        ("Microsoft Edge", cfg.join("microsoft-edge")),
    ]
}

#[cfg(target_os = "windows")]
fn firefox_roots() -> Vec<(&'static str, PathBuf)> {
    let roaming = dirs::config_dir().unwrap_or_default();
    vec![
        ("Firefox", roaming.join("Mozilla").join("Firefox").join("Profiles")),
        ("Zen Browser", roaming.join("zen").join("Profiles")),
    ]
}

#[cfg(not(target_os = "windows"))]
fn firefox_roots() -> Vec<(&'static str, PathBuf)> {
    let home = dirs::home_dir().unwrap_or_default();
    vec![("Firefox", home.join(".mozilla").join("firefox"))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_sapisid_and_computes_deterministic_hash() {
        let cookie = "PREF=tz=UTC; SAPISID=abc123/xyz; SID=hello";
        assert_eq!(extract_sapisid(cookie).as_deref(), Some("abc123/xyz"));

        let hash = compute_sapisid_hash_at("abc123/xyz", "https://music.youtube.com", 1_700_000_000);
        assert!(hash.starts_with("SAPISIDHASH 1700000000_"));
        assert_eq!(hash.len(), "SAPISIDHASH 1700000000_".len() + 40);
    }
}
