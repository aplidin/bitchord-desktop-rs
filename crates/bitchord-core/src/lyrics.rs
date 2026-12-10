use std::collections::HashMap;
use std::time::Duration;

use parking_lot::Mutex;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use tracing::{debug, warn};
use url::Url;

use crate::error::CoreResult;
use crate::models::{LyricLine, LyricWord, LyricsData, LyricsSyncKind, LyricsTransformResult};

const LYRICS_AGENT: &str = "BitChord (https://github.com/Bntagaaa/BitChord-Desktop-Revived)";
const LRCLIB_BASE: &str = "https://lrclib.net/api";
const TRANSLATE_URL: &str = "https://translate.googleapis.com/translate_a/single";

const LYRICSPLUS_MIRRORS: &[&str] = &[
    "https://lyricsplus.atomix.one",
    "https://lyricsplus.binimum.org",
    "https://lyricsplus.prjktla.workers.dev",
    "https://lyricsplus-seven.vercel.app",
    "https://lyrics-plus-backend.vercel.app",
];

pub struct LyricsService {
    http: Client,
    lyrics_cache: Mutex<HashMap<String, LyricsData>>,
    transform_cache: Mutex<HashMap<String, LyricsTransformResult>>,
}

impl LyricsService {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(5))
            .user_agent(LYRICS_AGENT)
            .build()
            .expect("Failed to create LyricsService HTTP client");

        Self {
            http,
            lyrics_cache: Mutex::new(HashMap::new()),
            transform_cache: Mutex::new(HashMap::new()),
        }
    }

    pub async fn fetch_lyrics(
        &self,
        video_id: &str,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_ms: u64,
    ) -> CoreResult<Option<LyricsData>> {
        if let Some(hit) = self.lyrics_cache.lock().get(video_id).cloned() {
            return Ok(Some(hit));
        }

        let clean_t = clean_track_title(title);
        let clean_a = clean_artist_name(artist);
        let dur_secs = duration_ms / 1000;

        // 1. Try LyricsPlus first for word/syllable-synced Apple Music style lyrics
        if let Some(mut data) = self
            .fetch_lyricsplus(video_id, &clean_t, &clean_a, album, dur_secs)
            .await
        {
            fill_line_end_times(&mut data.lines, duration_ms);
            self.cache_lyrics(video_id, data.clone());
            return Ok(Some(data));
        }

        // 2. Fallback to LRCLIB (exact match, then duration-scored fuzzy search)
        if let Some(mut data) = self
            .fetch_lrclib(video_id, &clean_t, &clean_a, dur_secs)
            .await
        {
            fill_line_end_times(&mut data.lines, duration_ms);
            self.cache_lyrics(video_id, data.clone());
            return Ok(Some(data));
        }

        Ok(None)
    }

    fn cache_lyrics(&self, video_id: &str, data: LyricsData) {
        let mut cache = self.lyrics_cache.lock();
        if cache.len() >= 48 {
            cache.clear();
        }
        cache.insert(video_id.to_string(), data);
    }

    async fn fetch_lyricsplus(
        &self,
        video_id: &str,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_secs: u64,
    ) -> Option<LyricsData> {
        for mirror in LYRICSPLUS_MIRRORS {
            let mut url = Url::parse(&format!("{mirror}/v2/lyrics/get")).ok()?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("title", title);
                q.append_pair("artist", artist);
                if duration_secs > 0 {
                    q.append_pair("duration", &duration_secs.to_string());
                }
                if let Some(alb) = album.filter(|s| !s.trim().is_empty()) {
                    q.append_pair("album", alb);
                }
            }

            let resp = match self
                .http
                .get(url)
                .timeout(Duration::from_secs(5))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r,
                _ => continue,
            };

            let body = match resp.text().await {
                Ok(t) => t,
                Err(_) => continue,
            };

            if let Some(parsed) = parse_lyricsplus_json(video_id, &body) {
                debug!(mirror, video_id, lines = parsed.lines.len(), "Fetched LyricsPlus lyrics");
                return Some(parsed);
            }
        }
        None
    }

    async fn fetch_lrclib(
        &self,
        video_id: &str,
        title: &str,
        artist: &str,
        duration_secs: u64,
    ) -> Option<LyricsData> {
        // Exact match endpoint
        if let Ok(mut url) = Url::parse(&format!("{LRCLIB_BASE}/get")) {
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("track_name", title);
                q.append_pair("artist_name", artist);
                if duration_secs > 0 {
                    q.append_pair("duration", &duration_secs.to_string());
                }
            }
            if let Ok(resp) = self.http.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(item) = resp.json::<LrcLibItem>().await {
                        if let Some(data) = lrclib_item_to_data(video_id, &item) {
                            debug!(video_id, "Fetched LRCLIB exact match");
                            return Some(data);
                        }
                    }
                }
            }
        }

        // Fuzzy search fallback scored by duration proximity
        let mut search_url = Url::parse(&format!("{LRCLIB_BASE}/search")).ok()?;
        search_url
            .query_pairs_mut()
            .append_pair("q", &format!("{title} {artist}"));

        let resp = self.http.get(search_url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let candidates: Vec<LrcLibItem> = resp.json().await.ok()?;
        let best = candidates
            .into_iter()
            .filter(|c| {
                c.synced_lyrics
                    .as_deref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
                    || c.plain_lyrics
                        .as_deref()
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false)
            })
            .min_by_key(|c| {
                let has_sync_penalty = if c.synced_lyrics.is_some() { 0 } else { 10_000 };
                let dur_diff = if duration_secs > 0 {
                    c.duration
                        .map(|d| (d.round() as i64 - duration_secs as i64).unsigned_abs())
                        .unwrap_or(30)
                } else {
                    0
                };
                has_sync_penalty + dur_diff
            })?;

        lrclib_item_to_data(video_id, &best)
    }

    /// Translates lyric lines into `target_lang` via Google Translate's free gtx endpoint.
    pub async fn translate_lines(
        &self,
        video_id: &str,
        lines: &[String],
        target_lang: &str,
    ) -> CoreResult<LyricsTransformResult> {
        let key = format!("tr:{video_id}:{target_lang}");
        if let Some(hit) = self.transform_cache.lock().get(&key).cloned() {
            return Ok(hit);
        }

        let mut translated = vec![String::new(); lines.len()];
        let mut detected_lang: Option<String> = None;

        // Batch lines in chunks under 2800 chars preserving exact 1-to-1 line count
        let mut start = 0usize;
        while start < lines.len() {
            let mut end = start;
            let mut chars = 0usize;
            while end < lines.len() && (chars + lines[end].len() < 2600 || end == start) {
                chars += lines[end].len() + 1;
                end += 1;
            }

            let joined = lines[start..end]
                .iter()
                .map(|l| if l.trim().is_empty() { "…" } else { l.trim() })
                .collect::<Vec<_>>()
                .join("\n");

            if let Some((out_text, src)) = self.call_google_translate(&joined, target_lang, false).await {
                if detected_lang.is_none() {
                    detected_lang = src;
                }
                let split: Vec<&str> = out_text.split('\n').collect();
                for (i, line_idx) in (start..end).enumerate() {
                    if let Some(t) = split.get(i) {
                        let cleaned = t.trim();
                        if cleaned != "…" && !cleaned.eq_ignore_ascii_case(lines[line_idx].trim()) {
                            translated[line_idx] = cleaned.to_string();
                        }
                    }
                }
            }
            start = end;
        }

        let result = LyricsTransformResult {
            texts: translated,
            source_language: detected_lang,
        };
        self.transform_cache.lock().insert(key, result.clone());
        Ok(result)
    }

    /// Generates romanized transliteration for non-Latin scripts (Japanese, Korean, Chinese,
    /// Cyrillic, Arabic, etc.) via Google Translate's `dt=rm` endpoint.
    pub async fn romanize_lines(
        &self,
        video_id: &str,
        lines: &[String],
    ) -> CoreResult<LyricsTransformResult> {
        let key = format!("rm:{video_id}");
        if let Some(hit) = self.transform_cache.lock().get(&key).cloned() {
            return Ok(hit);
        }

        // Skip romanization completely if lyrics are already Latin script
        let has_non_latin = lines.iter().any(|l| {
            l.chars()
                .any(|c| c.is_alphabetic() && !is_latin_char(c))
        });
        if !has_non_latin {
            return Ok(LyricsTransformResult {
                texts: vec![String::new(); lines.len()],
                source_language: None,
            });
        }

        let mut romanized = vec![String::new(); lines.len()];
        let mut detected_lang: Option<String> = None;

        let mut start = 0usize;
        while start < lines.len() {
            let mut end = start;
            let mut chars = 0usize;
            while end < lines.len() && (chars + lines[end].len() < 2400 || end == start) {
                chars += lines[end].len() + 1;
                end += 1;
            }

            let joined = lines[start..end]
                .iter()
                .map(|l| if l.trim().is_empty() { "…" } else { l.trim() })
                .collect::<Vec<_>>()
                .join("\n");

            if let Some((out_text, src)) = self.call_google_translate(&joined, "en", true).await {
                if detected_lang.is_none() {
                    detected_lang = src;
                }
                let split: Vec<&str> = out_text.split('\n').collect();
                for (i, line_idx) in (start..end).enumerate() {
                    if let Some(r) = split.get(i) {
                        let cleaned = r.trim();
                        if cleaned != "…" && !cleaned.eq_ignore_ascii_case(lines[line_idx].trim()) {
                            romanized[line_idx] = cleaned.to_string();
                        }
                    }
                }
            }
            start = end;
        }

        let result = LyricsTransformResult {
            texts: romanized,
            source_language: detected_lang,
        };
        self.transform_cache.lock().insert(key, result.clone());
        Ok(result)
    }

    async fn call_google_translate(
        &self,
        text: &str,
        target_lang: &str,
        romanize: bool,
    ) -> Option<(String, Option<String>)> {
        let mut url = Url::parse(TRANSLATE_URL).ok()?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("client", "gtx");
            q.append_pair("sl", "auto");
            q.append_pair("tl", target_lang);
            q.append_pair("dt", if romanize { "rm" } else { "t" });
            q.append_pair("q", text);
        }

        let resp = match self.http.get(url).send().await {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                warn!(status = %r.status(), "Google translate endpoint returned non-200");
                return None;
            }
            Err(_) => return None,
        };

        let val: Value = resp.json().await.ok()?;
        let source_lang = val.get(2).and_then(Value::as_str).map(String::from);
        let sentences = val.get(0)?.as_array()?;

        let mut combined = String::new();
        for seg in sentences {
            if romanize {
                // `dt=rm` places source transliteration in index 3 (or 2 for target)
                if let Some(rm) = seg
                    .get(3)
                    .and_then(Value::as_str)
                    .or_else(|| seg.get(2).and_then(Value::as_str))
                {
                    combined.push_str(rm);
                }
            } else if let Some(tr) = seg.get(0).and_then(Value::as_str) {
                combined.push_str(tr);
            }
        }

        if combined.trim().is_empty() {
            return None;
        }
        Some((combined, source_lang))
    }
}

impl Default for LyricsService {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize)]
struct LrcLibItem {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
    duration: Option<f64>,
}

fn lrclib_item_to_data(video_id: &str, item: &LrcLibItem) -> Option<LyricsData> {
    if let Some(ref synced) = item.synced_lyrics {
        let lines = parse_lrc(synced);
        if !lines.is_empty() {
            return Some(LyricsData {
                video_id: video_id.to_string(),
                provider: "LRCLIB".to_string(),
                sync_kind: LyricsSyncKind::LineSynced,
                lines,
            });
        }
    }
    if let Some(ref plain) = item.plain_lyrics {
        let lines: Vec<LyricLine> = plain
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|text| LyricLine {
                start_ms: 0,
                end_ms: 0,
                text: text.to_string(),
                words: vec![],
                is_background: false,
            })
            .collect();
        if !lines.is_empty() {
            return Some(LyricsData {
                video_id: video_id.to_string(),
                provider: "LRCLIB (Plain)".to_string(),
                sync_kind: LyricsSyncKind::Plain,
                lines,
            });
        }
    }
    None
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let mut cursor = trimmed;
        let mut timestamps = Vec::new();
        while cursor.starts_with('[') {
            let Some(close) = cursor.find(']') else {
                break;
            };
            let tag = &cursor[1..close];
            if let Some(ms) = parse_lrc_timestamp(tag) {
                timestamps.push(ms);
            }
            cursor = &cursor[close + 1..];
        }
        let text = cursor.trim();
        if timestamps.is_empty() || text.is_empty() {
            continue;
        }
        for ts in timestamps {
            lines.push(LyricLine {
                start_ms: ts,
                end_ms: 0,
                text: text.to_string(),
                words: vec![],
                is_background: false,
            });
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (mins_s, rest) = tag.split_once(':')?;
    let mins: u64 = mins_s.trim().parse().ok()?;
    let (secs_s, frac_s) = match rest.split_once('.') {
        Some((s, f)) => (s, f),
        None => (rest, "0"),
    };
    let secs: u64 = secs_s.trim().parse().ok()?;
    let frac_val: u64 = frac_s.trim().parse().ok()?;
    let millis = match frac_s.trim().len() {
        0 => 0,
        1 => frac_val * 100,
        2 => frac_val * 10,
        _ => frac_val.min(999),
    };
    Some((mins * 60 + secs) * 1000 + millis)
}

#[derive(Debug, Deserialize)]
struct LyricsPlusResponse {
    #[serde(default)]
    lyrics: Vec<LyricsPlusLine>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LyricsPlusLine {
    time: Option<u64>,
    duration: Option<u64>,
    text: Option<String>,
    #[serde(default)]
    syllabus: Vec<LyricsPlusSyllable>,
    element: Option<LyricsPlusElement>,
}

#[derive(Debug, Deserialize)]
struct LyricsPlusElement {
    #[serde(rename = "isBackground")]
    is_background: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct LyricsPlusSyllable {
    time: Option<u64>,
    duration: Option<u64>,
    text: Option<String>,
}

pub fn parse_lyricsplus_json(video_id: &str, body: &str) -> Option<LyricsData> {
    let resp: LyricsPlusResponse = serde_json::from_str(body).ok()?;
    if resp.lyrics.is_empty() {
        return None;
    }

    let mut has_words = false;
    let mut lines = Vec::new();
    for entry in resp.lyrics {
        let start_ms = entry.time.unwrap_or(0);
        let duration_ms = entry.duration.unwrap_or(0);
        let mut words = Vec::new();
        let mut built_text = String::new();

        for syl in entry.syllabus {
            let Some(t) = syl.text else {
                continue;
            };
            let w_start = syl.time.unwrap_or(start_ms);
            let w_dur = syl.duration.unwrap_or(200);
            built_text.push_str(&t);
            words.push(LyricWord {
                text: t,
                start_ms: w_start,
                end_ms: w_start + w_dur,
            });
        }

        if !words.is_empty() {
            has_words = true;
        }

        let text = entry
            .text
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(built_text)
            .trim()
            .to_string();

        if text.is_empty() {
            continue;
        }

        lines.push(LyricLine {
            start_ms,
            end_ms: if duration_ms > 0 {
                start_ms + duration_ms
            } else {
                0
            },
            text,
            words,
            is_background: entry
                .element
                .and_then(|e| e.is_background)
                .unwrap_or(false),
        });
    }

    if lines.is_empty() {
        return None;
    }

    let sync_kind = if has_words || resp.kind.as_deref() == Some("Word") {
        LyricsSyncKind::WordSynced
    } else {
        LyricsSyncKind::LineSynced
    };

    Some(LyricsData {
        video_id: video_id.to_string(),
        provider: "LyricsPlus".to_string(),
        sync_kind,
        lines,
    })
}

fn fill_line_end_times(lines: &mut [LyricLine], track_duration_ms: u64) {
    let len = lines.len();
    for i in 0..len {
        if lines[i].end_ms == 0 || lines[i].end_ms <= lines[i].start_ms {
            lines[i].end_ms = if i + 1 < len {
                lines[i + 1].start_ms.max(lines[i].start_ms + 400)
            } else if track_duration_ms > lines[i].start_ms {
                track_duration_ms
            } else {
                lines[i].start_ms + 5000
            };
        }
    }
}

pub fn clean_track_title(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for sep in [" | ", " // "] {
        if let Some((head, _)) = s.split_once(sep) {
            s = head.trim().to_string();
        }
    }
    // Strip common noise suffixes in parentheses/brackets like (Official Video), [Lyrics], (Audio)
    let noise_tags = [
        "official video",
        "official music video",
        "official audio",
        "lyric video",
        "lyrics",
        "visualizer",
        "hd",
        "4k",
        "mv",
    ];
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let (Some(o), Some(c)) = (s.rfind(open), s.rfind(close)) {
            if c > o {
                let inner = s[o + 1..c].to_lowercase();
                if noise_tags.iter().any(|tag| inner.contains(tag)) {
                    s = format!("{}{}", s[..o].trim_end(), s[c + 1..].trim_start())
                        .trim()
                        .to_string();
                    continue;
                }
            }
            break;
        }
    }
    s
}

pub fn clean_artist_name(raw: &str) -> String {
    let first = raw
        .split(',')
        .next()
        .unwrap_or(raw)
        .split(" & ")
        .next()
        .unwrap_or(raw)
        .trim();
    first
        .strip_suffix(" - Topic")
        .unwrap_or(first)
        .trim()
        .to_string()
}

fn is_latin_char(c: char) -> bool {
    matches!(c as u32, 0x0041..=0x024F | 0x1E00..=0x1EFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_video_noise_from_titles_and_artists() {
        assert_eq!(
            clean_track_title("Blinding Lights (Official Music Video)"),
            "Blinding Lights"
        );
        assert_eq!(clean_track_title("Starboy [Lyrics] | 4K"), "Starboy");
        assert_eq!(clean_artist_name("The Weeknd - Topic"), "The Weeknd");
        assert_eq!(clean_artist_name("Daft Punk, Pharrell Williams"), "Daft Punk");
    }

    #[test]
    fn parses_lrc_lines_and_multi_timestamps() {
        let lrc = "[00:12.50]I've been tryna call\n[00:15.25][01:05.00]I've been on my own for long enough\n";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].start_ms, 12_500);
        assert_eq!(lines[1].start_ms, 15_250);
        assert_eq!(lines[2].start_ms, 65_000);
    }

    #[test]
    fn parses_word_synced_lyricsplus_payload() {
        let json = r#"{
            "type": "Word",
            "lyrics": [{
                "time": 10000,
                "duration": 2500,
                "text": "Blinding lights",
                "syllabus": [
                    { "time": 10000, "duration": 1100, "text": "Blinding " },
                    { "time": 11100, "duration": 1400, "text": "lights" }
                ]
            }]
        }"#;
        let parsed = parse_lyricsplus_json("vid1", json).unwrap();
        assert_eq!(parsed.sync_kind, LyricsSyncKind::WordSynced);
        assert_eq!(parsed.lines[0].words.len(), 2);
        assert_eq!(parsed.lines[0].words[1].start_ms, 11_100);
    }
}
