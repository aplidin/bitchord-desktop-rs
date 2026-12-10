use std::collections::HashMap;
use std::time::Duration;

use parking_lot::Mutex;
use reqwest::Client;
use serde_json::Value;
use tracing::debug;
use url::Url;

use crate::lyrics::{clean_artist_name, clean_track_title};
use crate::models::{AppleArtistMotion, TrackMotionVisual};

const MOTION_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

pub struct MotionMediaService {
    http: Client,
    artist_cache: Mutex<HashMap<String, Option<AppleArtistMotion>>>,
    track_cache: Mutex<HashMap<String, Option<TrackMotionVisual>>>,
}

impl MotionMediaService {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(12))
            .connect_timeout(Duration::from_secs(6))
            .user_agent(MOTION_UA)
            .build()
            .expect("Failed to construct MotionMediaService HTTP client");
        Self {
            http,
            artist_cache: Mutex::new(HashMap::new()),
            track_cache: Mutex::new(HashMap::new()),
        }
    }

    /// Resolves Apple Music Artist Motion (looping 16:9 / 1:1 HLS clip, stylized transparent
    /// wordmark logo, adaptive background color, and editorial bio) mirroring DesktopAppleArtistArt.kt.
    pub async fn fetch_artist_motion(&self, artist_name: &str) -> Option<AppleArtistMotion> {
        let key = normalize_key(artist_name);
        if key.is_empty() {
            return None;
        }
        if let Some(cached) = self.artist_cache.lock().get(&key).cloned() {
            return cached;
        }

        let canonical = canonical_artist_name(artist_name);
        let result = self.lookup_apple_artist(&canonical, &key).await;

        let mut cache = self.artist_cache.lock();
        if cache.len() >= 96 {
            cache.clear();
        }
        cache.insert(key, result.clone());
        result
    }

    async fn lookup_apple_artist(&self, name: &str, key: &str) -> Option<AppleArtistMotion> {
        let mut search_url = Url::parse("https://itunes.apple.com/search").ok()?;
        search_url
            .query_pairs_mut()
            .append_pair("term", name)
            .append_pair("entity", "musicArtist")
            .append_pair("limit", "8")
            .append_pair("country", "us");

        let resp = self.http.get(search_url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let val: Value = resp.json().await.ok()?;
        let results = val.get("results")?.as_array()?;
        let hit = results.iter().find(|r| {
            r.get("artistName")
                .and_then(Value::as_str)
                .map(|n| normalize_key(n) == key)
                .unwrap_or(false)
        })?;

        let page_url = hit
            .get("artistLinkUrl")
            .and_then(Value::as_str)
            .map(|u| u.split('?').next().unwrap_or(u).to_string())
            .or_else(|| {
                hit.get("artistId")
                    .and_then(Value::as_u64)
                    .map(|id| format!("https://music.apple.com/us/artist/{id}"))
            })?;

        let html = self.http.get(&page_url).send().await.ok()?.text().await.ok()?;
        let parsed = parse_apple_artist_html(name, &html);
        if parsed.is_some() {
            debug!(artist = name, "Resolved Apple Music Artist Motion");
        }
        parsed
    }

    /// Resolves animated album artwork (Apple Music editorialVideo square/tall motion loop)
    /// for a track by querying iTunes Search -> Apple Music album hydration JSON.
    pub async fn fetch_track_motion(
        &self,
        video_id: &str,
        title: &str,
        artist: &str,
        album: Option<&str>,
    ) -> Option<TrackMotionVisual> {
        if let Some(cached) = self.track_cache.lock().get(video_id).cloned() {
            return cached;
        }

        let clean_a = clean_artist_name(artist);
        let query_term = match album.filter(|a| !a.trim().is_empty()) {
            Some(alb) => format!("{alb} {clean_a}"),
            None => format!("{} {clean_a}", clean_track_title(title)),
        };

        let result = self
            .lookup_apple_album_motion(video_id, &query_term, &clean_a)
            .await;

        let mut cache = self.track_cache.lock();
        if cache.len() >= 96 {
            cache.clear();
        }
        cache.insert(video_id.to_string(), result.clone());
        result
    }

    async fn lookup_apple_album_motion(
        &self,
        video_id: &str,
        term: &str,
        artist: &str,
    ) -> Option<TrackMotionVisual> {
        let mut search_url = Url::parse("https://itunes.apple.com/search").ok()?;
        search_url
            .query_pairs_mut()
            .append_pair("term", term)
            .append_pair("entity", "album")
            .append_pair("limit", "6")
            .append_pair("country", "us");

        let resp = self.http.get(search_url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let val: Value = resp.json().await.ok()?;
        let results = val.get("results")?.as_array()?;
        let artist_key = normalize_key(artist);

        let hit = results
            .iter()
            .find(|r| {
                r.get("artistName")
                    .and_then(Value::as_str)
                    .map(|n| normalize_key(n).contains(&artist_key) || artist_key.contains(&normalize_key(n)))
                    .unwrap_or(false)
            })
            .or_else(|| results.first())?;

        let album_url = hit
            .get("collectionViewUrl")
            .and_then(Value::as_str)
            .map(|u| u.split('?').next().unwrap_or(u).to_string())?;

        let html = self.http.get(&album_url).send().await.ok()?.text().await.ok()?;
        let parsed = parse_apple_album_motion_html(video_id, &html);
        if parsed.is_some() {
            debug!(video_id, "Resolved Apple Music animated album artwork");
        }
        parsed
    }
}

impl Default for MotionMediaService {
    fn default() -> Self {
        Self::new()
    }
}

fn extract_serialized_server_data(html: &str) -> Option<Value> {
    let marker = html.find("id=\"serialized-server-data\"")?;
    let start = html[marker..].find('>')? + marker + 1;
    let end = html[start..].find("</script>")? + start;
    serde_json::from_str(&html[start..end]).ok()
}

fn find_artist_header(node: &Value) -> Option<&Value> {
    match node {
        Value::Object(map) => {
            if map.contains_key("artistLogo")
                && (map.contains_key("wideVideoArtwork")
                    || map.contains_key("videoArtwork")
                    || map.contains_key("wideArtwork")
                    || map.contains_key("artwork"))
            {
                return Some(node);
            }
            for v in map.values() {
                if let Some(found) = find_artist_header(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for v in arr {
                if let Some(found) = find_artist_header(v) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn format_apple_image(dict: &Value, width: u32, ext: &str, forced_aspect: Option<f32>) -> Option<String> {
    let template = dict.get("url")?.as_str()?;
    if !template.contains("{w}") {
        return Some(template.to_string());
    }
    let w = dict.get("width").and_then(Value::as_u64).unwrap_or(width as u64) as u32;
    let h = dict.get("height").and_then(Value::as_u64).unwrap_or(width as u64) as u32;
    if w == 0 || h == 0 {
        return None;
    }
    let out_w = width.min(w);
    let out_h = match forced_aspect {
        Some(aspect) => (out_w as f32 / aspect).round() as u32,
        None => ((out_w as u64 * h as u64) / w as u64) as u32,
    };
    Some(
        template
            .replace("{w}", &out_w.to_string())
            .replace("{h}", &out_h.max(1).to_string())
            .replace("{c}", "bb")
            .replace("{f}", ext),
    )
}

fn parse_apple_artist_html(artist_name: &str, html: &str) -> Option<AppleArtistMotion> {
    let root = extract_serialized_server_data(html)?;
    let header = find_artist_header(&root)?;

    let wide_clip = header
        .pointer("/wideVideoArtwork/dictionary/motionArtistFullscreen16x9")
        .or_else(|| header.pointer("/wideVideoArtwork/dictionary/motionArtistWide16x9"));
    let square_clip = header.pointer("/videoArtwork/dictionary/motionArtistSquare1x1");

    let wide_video_url = wide_clip
        .and_then(|c| c.get("video"))
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("http"))
        .map(String::from);
    let square_video_url = square_clip
        .and_then(|c| c.get("video"))
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("http"))
        .map(String::from);

    let hero_dict = wide_clip
        .and_then(|c| c.get("previewFrame"))
        .or_else(|| header.pointer("/wideArtwork/dictionary"))
        .or_else(|| header.pointer("/artwork/dictionary"));
    let hero_url = hero_dict.and_then(|d| format_apple_image(d, 1600, "jpg", None));

    let logo_url = header
        .pointer("/artistLogo/dictionary")
        .and_then(|d| format_apple_image(d, 900, "png", Some(3.0)));

    let background_hex = hero_dict
        .and_then(|d| d.get("bgColor"))
        .and_then(Value::as_str)
        .filter(|s| s.len() == 6)
        .map(|s| format!("#{s}"));
    let accent_hex = hero_dict
        .and_then(|d| d.get("textColor1"))
        .and_then(Value::as_str)
        .filter(|s| s.len() == 6)
        .map(|s| format!("#{s}"));
    let bio = header
        .get("bio")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(String::from);

    if wide_video_url.is_none() && square_video_url.is_none() && logo_url.is_none() && hero_url.is_none() {
        return None;
    }

    Some(AppleArtistMotion {
        artist_name: artist_name.to_string(),
        hero_url,
        wide_video_url,
        square_video_url,
        logo_url,
        background_hex,
        accent_hex,
        bio,
    })
}

fn find_editorial_video(node: &Value) -> Option<(String, Option<String>, &'static str)> {
    match node {
        Value::Object(map) => {
            if let Some(ev) = map.get("editorialVideo").or_else(|| map.get("videoArtwork")) {
                let candidates: [(&str, &'static str); 4] = [
                    ("/motionDetailSquare", "square"),
                    ("/motionSquareVideo1x1", "square"),
                    ("/motionDetailTall", "tall"),
                    ("/dictionary/motionDetailSquare", "square"),
                ];
                for (ptr, aspect) in candidates {
                    if let Some(clip) = ev.pointer(ptr) {
                        if let Some(url) = clip
                            .get("video")
                            .and_then(Value::as_str)
                            .filter(|s| s.starts_with("http"))
                        {
                            let preview = clip
                                .get("previewFrame")
                                .and_then(|d| format_apple_image(d, 640, "jpg", None));
                            return Some((url.to_string(), preview, aspect));
                        }
                    }
                }
            }
            for v in map.values() {
                if let Some(found) = find_editorial_video(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for v in arr {
                if let Some(found) = find_editorial_video(v) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn parse_apple_album_motion_html(video_id: &str, html: &str) -> Option<TrackMotionVisual> {
    let root = extract_serialized_server_data(html)?;
    let (video_url, preview_url, aspect) = find_editorial_video(&root)?;
    Some(TrackMotionVisual {
        video_id: video_id.to_string(),
        video_url,
        preview_url,
        source: "Apple Music Motion".to_string(),
        aspect: aspect.to_string(),
    })
}

fn canonical_artist_name(raw: &str) -> String {
    let trimmed = raw.trim();
    for suffix in [" - Topic", " VEVO", "VEVO", " - Official"] {
        if let Some(stripped) = trimmed.strip_suffix(suffix) {
            return stripped.trim().to_string();
        }
    }
    trimmed.to_string()
}

fn normalize_key(s: &str) -> String {
    canonical_artist_name(s)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_apple_artist_motion_and_wordmark() {
        let html = r#"<html><script id="serialized-server-data">[{"data":{"header":{"artistLogo":{"dictionary":{"url":"https://is1-ssl.mzstatic.com/logo/{w}x{h}{c}.{f}","width":1200,"height":400}},"wideVideoArtwork":{"dictionary":{"motionArtistFullscreen16x9":{"video":"https://mvod.itunes.apple.com/artist_wide.m3u8","previewFrame":{"url":"https://is1-ssl.mzstatic.com/hero/{w}x{h}{c}.{f}","width":3840,"height":2160,"bgColor":"120816","textColor1":"FA586A"}}}},"bio":"Iconic artist."}}}]</script></html>"#;
        let parsed = parse_apple_artist_html("The Weeknd", html).unwrap();
        assert_eq!(
            parsed.wide_video_url.as_deref(),
            Some("https://mvod.itunes.apple.com/artist_wide.m3u8")
        );
        assert!(parsed.logo_url.unwrap().ends_with("900x300bb.png"));
        assert_eq!(parsed.background_hex.as_deref(), Some("#120816"));
    }

    #[test]
    fn parses_apple_animated_album_artwork() {
        let html = r#"<html><script id="serialized-server-data">{"album":{"editorialVideo":{"motionDetailSquare":{"video":"https://mvod.itunes.apple.com/album_loop.m3u8","previewFrame":{"url":"https://is1-ssl.mzstatic.com/cover/{w}x{h}{c}.{f}","width":1080,"height":1080}}}}}</script></html>"#;
        let parsed = parse_apple_album_motion_html("vid1", html).unwrap();
        assert_eq!(parsed.video_url, "https://mvod.itunes.apple.com/album_loop.m3u8");
        assert_eq!(parsed.aspect, "square");
    }
}
