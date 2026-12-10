use std::time::Duration;

use parking_lot::RwLock;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::debug;

use crate::auth::{compute_sapisid_hash, extract_sapisid};
use crate::error::{CoreError, CoreResult};
use crate::innertube::parser;
use crate::models::{
    AccountProfile, ArtistPageData, CollectionPageData, HomePageData, SearchResultData,
    SearchSuggestionsData, Song,
};

const MUSIC_BASE: &str = "https://music.youtube.com/youtubei/v1";
const MUSIC_ORIGIN: &str = "https://music.youtube.com";
const WEB_REMIX_CLIENT_ID: &str = "67";
const WEB_REMIX_DEFAULT_VERSION: &str = "1.20260201.01.00";
const WEB_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SearchFilter {
    All,
    Songs,
    Videos,
    Albums,
    Artists,
    Playlists,
}

impl SearchFilter {
    pub fn params(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Songs => Some("EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D"),
            Self::Videos => Some("EgWKAQIQAWoKEAkQChAFEAMQBA%3D%3D"),
            Self::Albums => Some("EgWKAQIYAWoKEAkQChAFEAMQBA%3D%3D"),
            Self::Artists => Some("EgWKAQIgAWoKEAkQChAFEAMQBA%3D%3D"),
            Self::Playlists => Some("EgeKAQQoAEABagoQAxAEEAoQCRAF"),
        }
    }
}

pub struct InnerTubeClient {
    http: Client,
    visitor_data: RwLock<Option<String>>,
    client_version: RwLock<String>,
    language: RwLock<String>,
    region: RwLock<String>,
    cookie: RwLock<Option<String>>,
    auth_source: RwLock<Option<String>>,
}

impl InnerTubeClient {
    pub fn new(language: impl Into<String>, region: impl Into<String>) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(8))
            .gzip(true)
            .brotli(true)
            .build()
            .expect("Failed to construct reqwest HTTP client");

        Self {
            http,
            visitor_data: RwLock::new(None),
            client_version: RwLock::new(WEB_REMIX_DEFAULT_VERSION.to_string()),
            language: RwLock::new(language.into()),
            region: RwLock::new(region.into()),
            cookie: RwLock::new(None),
            auth_source: RwLock::new(None),
        }
    }

    pub fn set_session(&self, cookie: Option<String>, source: Option<String>) {
        *self.cookie.write() = cookie;
        *self.auth_source.write() = source;
        *self.visitor_data.write() = None;
    }

    pub fn is_signed_in(&self) -> bool {
        self.cookie.read().is_some()
    }

    pub fn auth_source(&self) -> Option<String> {
        self.auth_source.read().clone()
    }

    pub async fn fetch_account_profile(&self) -> AccountProfile {
        if !self.is_signed_in() {
            return AccountProfile::default();
        }
        let source = self.auth_source();
        match self.post_music("account/account_menu", json!({})).await {
            Ok(raw) => {
                let header = raw.pointer(
                    "/actions/0/openPopupAction/popup/multiPageMenuRenderer/header/activeAccountHeaderRenderer",
                );
                let name = header
                    .and_then(|h| h.pointer("/accountName/runs/0/text"))
                    .and_then(Value::as_str)
                    .map(String::from);
                let handle = header
                    .and_then(|h| h.pointer("/channelHandle/runs/0/text").or_else(|| h.pointer("/email/runs/0/text")))
                    .and_then(Value::as_str)
                    .map(String::from);
                let avatar_url = header
                    .and_then(|h| h.pointer("/accountPhoto/thumbnails/0/url"))
                    .and_then(Value::as_str)
                    .map(String::from);
                AccountProfile {
                    signed_in: true,
                    name: name.or_else(|| Some("YouTube Music Account".into())),
                    handle,
                    avatar_url,
                    source,
                }
            }
            Err(_) => AccountProfile {
                signed_in: true,
                name: Some("YouTube Music Session".into()),
                handle: None,
                avatar_url: None,
                source,
            },
        }
    }

    pub fn set_locale(&self, language: impl Into<String>, region: impl Into<String>) {
        *self.language.write() = language.into();
        *self.region.write() = region.into();
    }

    pub fn visitor_data(&self) -> Option<String> {
        self.visitor_data.read().clone()
    }

    pub fn language(&self) -> String {
        self.language.read().clone()
    }

    pub fn region(&self) -> String {
        self.region.read().clone()
    }

    fn accept_language(&self) -> String {
        let lang = self.language.read().clone();
        if lang == "en" {
            "en-US,en;q=0.9".to_string()
        } else {
            format!("{lang},en-US;q=0.8,en;q=0.7")
        }
    }

    fn build_context(&self) -> Value {
        let lang = self.language.read().clone();
        let gl = self.region.read().clone();
        let ver = self.client_version.read().clone();
        let visitor = self.visitor_data.read().clone();

        let mut client_obj = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": ver,
            "hl": lang,
            "gl": gl,
        });

        if let Some(vd) = visitor.filter(|s| !s.is_empty()) {
            client_obj["visitorData"] = Value::String(vd);
        }

        json!({
            "client": client_obj,
            "user": { "lockedSafetyMode": false }
        })
    }

    async fn post_music(&self, endpoint: &str, mut body: Value) -> CoreResult<Value> {
        let url = format!("{MUSIC_BASE}/{endpoint}?prettyPrint=false");
        let ver = self.client_version.read().clone();
        body["context"] = self.build_context();

        let mut req = self
            .http
            .post(&url)
            .header("User-Agent", WEB_USER_AGENT)
            .header("Origin", MUSIC_ORIGIN)
            .header("X-Origin", MUSIC_ORIGIN)
            .header("Referer", format!("{MUSIC_ORIGIN}/"))
            .header("X-YouTube-Client-Name", WEB_REMIX_CLIENT_ID)
            .header("X-YouTube-Client-Version", ver)
            .header("Accept-Language", self.accept_language())
            .json(&body);

        if let Some(cookie_str) = self.cookie.read().clone().filter(|s| !s.is_empty()) {
            req = req
                .header("Cookie", &cookie_str)
                .header("X-Goog-AuthUser", "0");
            if let Some(sapisid) = extract_sapisid(&cookie_str) {
                req = req.header("Authorization", compute_sapisid_hash(&sapisid, MUSIC_ORIGIN));
            }
        }

        if let Some(vd) = self.visitor_data.read().clone().filter(|s| !s.is_empty()) {
            req = req.header("X-Goog-Visitor-Id", vd);
        }

        let resp = req.send().await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(CoreError::InnerTube(format!(
                "POST {endpoint} failed with HTTP {status}: {}",
                text.chars().take(240).collect::<String>()
            )));
        }

        let value: Value = serde_json::from_str(&text)?;
        if let Some(vd) = value
            .pointer("/responseContext/visitorData")
            .and_then(|v| v.as_str())
        {
            if !vd.is_empty() && self.visitor_data.read().is_none() {
                debug!("Captured InnerTube visitorData");
                *self.visitor_data.write() = Some(vd.to_string());
            }
        }
        Ok(value)
    }

    pub async fn browse(&self, browse_id: &str, params: Option<&str>) -> CoreResult<Value> {
        let mut body = json!({ "browseId": browse_id });
        if let Some(p) = params {
            body["params"] = Value::String(p.to_string());
        }
        self.post_music("browse", body).await
    }

    pub async fn browse_continuation(&self, token: &str) -> CoreResult<Value> {
        let url = format!(
            "{MUSIC_BASE}/browse?prettyPrint=false&ctoken={token}&continuation={token}&type=next"
        );
        let ver = self.client_version.read().clone();
        let body = json!({
            "context": self.build_context(),
            "continuation": token,
        });
        let resp = self
            .http
            .post(&url)
            .header("User-Agent", WEB_USER_AGENT)
            .header("Origin", MUSIC_ORIGIN)
            .header("Referer", format!("{MUSIC_ORIGIN}/"))
            .header("X-YouTube-Client-Name", WEB_REMIX_CLIENT_ID)
            .header("X-YouTube-Client-Version", ver)
            .header("Accept-Language", self.accept_language())
            .json(&body)
            .send()
            .await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(CoreError::InnerTube(format!(
                "browse continuation HTTP {status}"
            )));
        }
        Ok(serde_json::from_str(&text)?)
    }

    pub async fn home(&self) -> CoreResult<HomePageData> {
        let raw = self.browse("FEmusic_home", None).await?;
        Ok(parser::parse_home(&raw))
    }

    pub async fn explore(&self) -> CoreResult<HomePageData> {
        let raw = self.browse("FEmusic_explore", None).await?;
        Ok(parser::parse_home(&raw))
    }

    pub async fn search(
        &self,
        query: &str,
        filter: SearchFilter,
    ) -> CoreResult<SearchResultData> {
        let mut body = json!({ "query": query });
        if let Some(params) = filter.params() {
            body["params"] = Value::String(params.to_string());
        }
        let raw = self.post_music("search", body).await?;
        Ok(parser::parse_search(query, &raw))
    }

    pub async fn search_suggestions(&self, input: &str) -> CoreResult<SearchSuggestionsData> {
        if input.trim().is_empty() {
            return Ok(SearchSuggestionsData {
                queries: vec![],
                direct_items: vec![],
            });
        }
        let raw = self
            .post_music("music/get_search_suggestions", json!({ "input": input }))
            .await?;
        Ok(parser::parse_search_suggestions(&raw))
    }

    pub async fn collection(
        &self,
        browse_id: &str,
        params: Option<&str>,
    ) -> CoreResult<CollectionPageData> {
        let raw = self.browse(browse_id, params).await?;
        parser::parse_collection(browse_id, &raw)
            .ok_or_else(|| CoreError::NotFound(format!("Collection '{browse_id}'")))
    }

    pub async fn artist(&self, browse_id: &str) -> CoreResult<ArtistPageData> {
        let raw = self.browse(browse_id, None).await?;
        parser::parse_artist(browse_id, &raw)
            .ok_or_else(|| CoreError::NotFound(format!("Artist '{browse_id}'")))
    }

    pub async fn next_radio(&self, video_id: &str) -> CoreResult<Vec<Song>> {
        let raw = self
            .post_music(
                "next",
                json!({
                    "videoId": video_id,
                    "playlistId": format!("RDAMVM{video_id}"),
                    "isAudioOnly": true,
                }),
            )
            .await?;
        Ok(parser::parse_watch_next(&raw))
    }

    pub async fn next_playlist(
        &self,
        playlist_id: &str,
        video_id: Option<&str>,
    ) -> CoreResult<Vec<Song>> {
        let mut body = json!({
            "playlistId": playlist_id,
            "isAudioOnly": true,
        });
        if let Some(vid) = video_id {
            body["videoId"] = Value::String(vid.to_string());
        }
        let raw = self.post_music("next", body).await?;
        Ok(parser::parse_watch_next(&raw))
    }
}
