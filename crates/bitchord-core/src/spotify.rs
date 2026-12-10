use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use serde_json::Value;
use tokio::sync::Semaphore;
use tracing::{debug, info};

use crate::db::LibraryDb;
use crate::error::{CoreError, CoreResult};
use crate::innertube::{InnerTubeClient, SearchFilter};
use crate::models::{Song, SpotifyImportResult};

const MATCH_PARALLELISM: usize = 4;

#[derive(Debug, Clone)]
struct SpotifyTrackSeed {
    title: String,
    artist: String,
}

#[derive(Debug, Clone)]
struct SpotifyPlaylistSeed {
    name: String,
    cover_url: Option<String>,
    tracks: Vec<SpotifyTrackSeed>,
}

pub struct SpotifyImporter {
    http: Client,
    innertube: Arc<InnerTubeClient>,
    db: Arc<LibraryDb>,
}

impl SpotifyImporter {
    pub fn new(innertube: Arc<InnerTubeClient>, db: Arc<LibraryDb>) -> Arc<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(8))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36")
            .build()
            .expect("Failed to construct SpotifyImporter HTTP client");
        Arc::new(Self {
            http,
            innertube,
            db,
        })
    }

    /// Imports a public Spotify playlist URL by scraping Spotify's embed metadata
    /// and matching each track concurrently on YouTube Music (up to 4 in parallel).
    pub async fn import_playlist_url(&self, url: &str) -> CoreResult<SpotifyImportResult> {
        let playlist_id = extract_spotify_playlist_id(url).ok_or_else(|| {
            CoreError::NotFound(
                "Invalid Spotify playlist URL (expected https://open.spotify.com/playlist/...)"
                    .into(),
            )
        })?;

        let embed_url = format!("https://open.spotify.com/embed/playlist/{playlist_id}");
        let html = self.http.get(&embed_url).send().await?.text().await?;
        let seed = parse_spotify_embed_html(&html).ok_or_else(|| {
            CoreError::NotFound(
                "Could not read tracks from Spotify playlist (ensure the playlist is public)".into(),
            )
        })?;

        let total_source_tracks = seed.tracks.len();
        info!(
            playlist = %seed.name,
            tracks = total_source_tracks,
            "Matching Spotify playlist tracks against YouTube Music"
        );

        let sem = Arc::new(Semaphore::new(MATCH_PARALLELISM));
        let mut handles = Vec::with_capacity(seed.tracks.len());

        for track in seed.tracks {
            let permit_sem = Arc::clone(&sem);
            let yt = Arc::clone(&self.innertube);
            handles.push(tokio::spawn(async move {
                let _permit = permit_sem.acquire().await.ok()?;
                let query = format!("{} {}", track.title, track.artist);
                let res = yt.search(&query, SearchFilter::Songs).await.ok()?;
                if let Some(song) = res.top_result.as_ref().and_then(|i| i.to_song()) {
                    return Some(song);
                }
                for section in &res.sections {
                    for item in &section.items {
                        if let Some(song) = item.to_song() {
                            return Some(song);
                        }
                    }
                }
                None
            }));
        }

        let mut matched: Vec<Song> = Vec::new();
        for h in handles {
            if let Ok(Some(song)) = h.await {
                if !matched.iter().any(|s| s.video_id == song.video_id) {
                    matched.push(song);
                }
            }
        }

        let matched_tracks = matched.len();
        debug!(matched_tracks, total_source_tracks, "Finished Spotify playlist matching");

        let playlist = self.db.create_playlist(
            &seed.name,
            Some(&format!(
                "Imported from Spotify ({matched_tracks}/{total_source_tracks} tracks matched)"
            )),
            "spotify",
            seed.cover_url.as_deref(),
            &matched,
        )?;

        Ok(SpotifyImportResult {
            playlist,
            total_source_tracks,
            matched_tracks,
        })
    }
}

pub fn extract_spotify_playlist_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if let Some(rest) = trimmed.strip_prefix("spotify:playlist:") {
        let id = rest.split(':').next()?.trim();
        return (!id.is_empty()).then(|| id.to_string());
    }
    if let Some((_, rest)) = trimmed.split_once("/playlist/") {
        let id = rest.split(['?', '/', '#']).next()?.trim();
        return (!id.is_empty()).then(|| id.to_string());
    }
    None
}

fn parse_spotify_embed_html(html: &str) -> Option<SpotifyPlaylistSeed> {
    let marker = r#"id="__NEXT_DATA__" type="application/json">"#;
    let start = html.find(marker)? + marker.len();
    let end = html[start..].find("</script>")? + start;
    let json_str = &html[start..end];
    let val: Value = serde_json::from_str(json_str).ok()?;

    let entity = val.pointer("/props/pageProps/state/data/entity")?;
    let name = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("Spotify Playlist")
        .to_string();

    let cover_url = entity
        .pointer("/visualIdentity/image/0/url")
        .or_else(|| entity.pointer("/coverArt/sources/0/url"))
        .and_then(Value::as_str)
        .map(String::from);

    let track_list = entity.get("trackList").and_then(Value::as_array)?;
    let mut tracks = Vec::new();
    for item in track_list {
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let artist = item
            .get("subtitle")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if !title.is_empty() {
            tracks.push(SpotifyTrackSeed {
                title: title.to_string(),
                artist: artist.to_string(),
            });
        }
    }

    if tracks.is_empty() {
        return None;
    }

    Some(SpotifyPlaylistSeed {
        name,
        cover_url,
        tracks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spotify_urls_and_uris() {
        assert_eq!(
            extract_spotify_playlist_id("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=123").as_deref(),
            Some("37i9dQZF1DXcBWIGoYBM5M")
        );
        assert_eq!(
            extract_spotify_playlist_id("spotify:playlist:abc123XYZ").as_deref(),
            Some("abc123XYZ")
        );
        assert_eq!(extract_spotify_playlist_id("https://example.com/nope"), None);
    }

    #[test]
    fn parses_spotify_embed_next_data() {
        let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Night Drive","trackList":[{"title":"Blinding Lights","subtitle":"The Weeknd"},{"title":"Midnight City","subtitle":"M83"}]}}}}}}</script></html>"#;
        let parsed = parse_spotify_embed_html(html).unwrap();
        assert_eq!(parsed.name, "Night Drive");
        assert_eq!(parsed.tracks.len(), 2);
        assert_eq!(parsed.tracks[0].title, "Blinding Lights");
    }
}
