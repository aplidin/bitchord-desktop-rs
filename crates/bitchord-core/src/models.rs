use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArtistRef {
    pub name: String,
    pub browse_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    pub video_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub artist_text: String,
    pub album_name: Option<String>,
    pub album_browse_id: Option<String>,
    pub duration_secs: Option<u64>,
    pub duration_text: Option<String>,
    pub thumbnail_url: Option<String>,
    pub is_explicit: bool,
    pub is_video: bool,
}

impl Song {
    pub fn display_artist(&self) -> String {
        if !self.artist_text.is_empty() {
            return self.artist_text.clone();
        }
        self.artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BrowseItemKind {
    Song,
    Video,
    Album,
    Single,
    Artist,
    Playlist,
    Radio,
    MoodGenre,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItem {
    pub kind: BrowseItemKind,
    pub title: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub video_id: Option<String>,
    pub browse_id: Option<String>,
    pub playlist_id: Option<String>,
    pub params: Option<String>,
    pub duration_secs: Option<u64>,
    pub duration_text: Option<String>,
    pub artists: Vec<ArtistRef>,
    pub is_explicit: bool,
    pub accent_color: Option<String>,
}

impl ShelfItem {
    pub fn to_song(&self) -> Option<Song> {
        let video_id = self.video_id.clone()?;
        Some(Song {
            video_id,
            title: self.title.clone(),
            artists: self.artists.clone(),
            artist_text: if self.artists.is_empty() {
                self.subtitle.clone()
            } else {
                self.artists
                    .iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            },
            album_name: None,
            album_browse_id: None,
            duration_secs: self.duration_secs,
            duration_text: self.duration_text.clone(),
            thumbnail_url: self.thumbnail_url.clone(),
            is_explicit: self.is_explicit,
            is_video: self.kind == BrowseItemKind::Video,
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ShelfLayout {
    Carousel,
    QuickPicksList,
    MoodGrid,
    VideoCarousel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeShelf {
    pub title: String,
    pub strapline: Option<String>,
    pub layout: ShelfLayout,
    pub items: Vec<ShelfItem>,
    pub more_browse_id: Option<String>,
    pub more_params: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomePageData {
    pub shelves: Vec<HomeShelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSection {
    pub title: String,
    pub items: Vec<ShelfItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultData {
    pub query: String,
    pub top_result: Option<ShelfItem>,
    pub sections: Vec<SearchSection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSuggestionsData {
    pub queries: Vec<String>,
    pub direct_items: Vec<ShelfItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionPageData {
    pub browse_id: String,
    pub playlist_id: Option<String>,
    pub kind: BrowseItemKind,
    pub title: String,
    pub subtitle: String,
    pub second_subtitle: Option<String>,
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    pub artists: Vec<ArtistRef>,
    pub tracks: Vec<Song>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistPageData {
    pub browse_id: String,
    pub name: String,
    pub description: Option<String>,
    pub subscribers: Option<String>,
    pub thumbnail_url: Option<String>,
    pub banner_url: Option<String>,
    pub shuffle_playlist_id: Option<String>,
    pub radio_playlist_id: Option<String>,
    pub top_songs: Vec<Song>,
    pub shelves: Vec<HomeShelf>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum QueueTier {
    Manual,
    Source,
    AutoPlay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntry {
    pub uid: u64,
    pub song: Song,
    pub tier: QueueTier,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub entries: Vec<QueueEntry>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub source_title: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PlaybackStatus {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub client_name: String,
    pub codec: String,
    pub bitrate_kbps: u32,
    pub sample_rate: u32,
    pub loudness_db: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSnapshot {
    pub status: PlaybackStatus,
    pub current_song: Option<Song>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub has_next: bool,
    pub has_previous: bool,
    pub stream_info: Option<StreamInfo>,
    pub error_message: Option<String>,
    pub queue: QueueSnapshot,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    PitchBlack,
    Light,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PlayerBarStyle {
    #[default]
    Floating,
    TopBar,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum AudioQuality {
    Low,
    Medium,
    #[default]
    High,
    Best,
}

impl AudioQuality {
    pub fn max_kbps(self) -> u32 {
        match self {
            Self::Low => 96,
            Self::Medium => 160,
            Self::High => 256,
            Self::Best => u32::MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum PlayerLayoutMode {
    #[default]
    Classic,
    Centered,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum LyricsSyncKind {
    WordSynced,
    LineSynced,
    #[default]
    Plain,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub words: Vec<LyricWord>,
    pub is_background: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsData {
    pub video_id: String,
    pub provider: String,
    pub sync_kind: LyricsSyncKind,
    pub lines: Vec<LyricLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsTransformResult {
    pub texts: Vec<String>,
    pub source_language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkPalette {
    pub colors: Vec<String>,
    pub accent: String,
    pub is_dark_art: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiscordStatus {
    pub enabled: bool,
    pub connected: bool,
    pub status_text: String,
}

fn default_true() -> bool {
    true
}
fn default_volume() -> f32 {
    0.85
}
fn default_lang() -> String {
    "en".to_string()
}
fn default_region() -> String {
    "US".to_string()
}
fn default_translation_lang() -> String {
    "es".to_string()
}
fn default_lyrics_scale() -> f32 {
    1.0
}
fn default_video_height() -> u32 {
    720
}
fn default_cross_control_port() -> u16 {
    47321
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub player_style: PlayerBarStyle,
    #[serde(default)]
    pub player_layout: PlayerLayoutMode,
    #[serde(default = "default_true")]
    pub blur_enabled: bool,
    #[serde(default = "default_true")]
    pub mica_enabled: bool,
    #[serde(default = "default_true")]
    pub mesh_gradient_enabled: bool,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub audio_quality: AudioQuality,
    #[serde(default = "default_true")]
    pub loudness_normalization: bool,
    #[serde(default = "default_true")]
    pub autoplay_enabled: bool,
    #[serde(default)]
    pub output_device: Option<String>,
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default = "default_region")]
    pub region: String,
    #[serde(default)]
    pub lyrics_translation_enabled: bool,
    #[serde(default = "default_translation_lang")]
    pub lyrics_translation_lang: String,
    #[serde(default)]
    pub lyrics_romanization_enabled: bool,
    #[serde(default = "default_lyrics_scale")]
    pub lyrics_font_scale: f32,
    #[serde(default)]
    pub lyrics_offset_ms: i64,
    #[serde(default)]
    pub discord_rpc_enabled: bool,
    #[serde(default = "default_true")]
    pub music_video_enabled: bool,
    #[serde(default = "default_video_height")]
    pub preferred_video_height: u32,
    #[serde(default = "default_true")]
    pub artist_motion_enabled: bool,
    #[serde(default = "default_true")]
    pub animated_artwork_enabled: bool,
    #[serde(default)]
    pub equalizer: EqualizerSettings,
    #[serde(default)]
    pub automix: AutoMixSettings,
    #[serde(default)]
    pub cross_control_enabled: bool,
    #[serde(default = "default_cross_control_port")]
    pub cross_control_port: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            player_style: PlayerBarStyle::Floating,
            player_layout: PlayerLayoutMode::Classic,
            blur_enabled: true,
            mica_enabled: true,
            mesh_gradient_enabled: true,
            sidebar_collapsed: false,
            volume: 0.85,
            audio_quality: AudioQuality::High,
            loudness_normalization: true,
            autoplay_enabled: true,
            output_device: None,
            language: "en".to_string(),
            region: "US".to_string(),
            lyrics_translation_enabled: false,
            lyrics_translation_lang: "es".to_string(),
            lyrics_romanization_enabled: false,
            lyrics_font_scale: 1.0,
            lyrics_offset_ms: 0,
            discord_rpc_enabled: false,
            music_video_enabled: true,
            preferred_video_height: 720,
            artist_motion_enabled: true,
            animated_artwork_enabled: true,
            equalizer: EqualizerSettings::default(),
            automix: AutoMixSettings::default(),
            cross_control_enabled: false,
            cross_control_port: 47321,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

// ---- Phase 3: Library DB, Auth, Downloads, Local Music, Spotify, Replay ----

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountProfile {
    pub signed_in: bool,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub source: Option<String>,
}

impl Default for AccountProfile {
    fn default() -> Self {
        Self {
            signed_in: false,
            name: None,
            handle: None,
            avatar_url: None,
            source: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProfileInfo {
    pub id: String,
    pub browser: String,
    pub profile: String,
    pub family: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalPlaylist {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub source: String,
    pub cover_url: Option<String>,
    pub created_at: i64,
    pub tracks: Vec<Song>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEntry {
    pub song: Song,
    pub file_path: String,
    pub size_bytes: u64,
    pub codec: String,
    pub bitrate_kbps: u32,
    pub downloaded_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub thumbnail_url: Option<String>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalFolderInfo {
    pub path: String,
    pub track_count: usize,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalTrackEntry {
    pub song: Song,
    pub file_path: String,
    pub folder_path: String,
    pub format: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReplayPeriod {
    Week,
    Month,
    AllTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayTopSong {
    pub song: Song,
    pub play_count: u64,
    pub total_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayTopArtist {
    pub name: String,
    pub browse_id: Option<String>,
    pub thumbnail_url: Option<String>,
    pub play_count: u64,
    pub total_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayTopAlbum {
    pub name: String,
    pub artist: String,
    pub browse_id: Option<String>,
    pub thumbnail_url: Option<String>,
    pub play_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayStats {
    pub period: ReplayPeriod,
    pub total_plays: u64,
    pub total_listen_ms: u64,
    pub unique_tracks: u64,
    pub unique_artists: u64,
    pub liked_count: u64,
    pub top_songs: Vec<ReplayTopSong>,
    pub top_artists: Vec<ReplayTopArtist>,
    pub top_albums: Vec<ReplayTopAlbum>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyImportResult {
    pub playlist: LocalPlaylist,
    pub total_source_tracks: usize,
    pub matched_tracks: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableBackup {
    pub version: u32,
    pub exported_at: i64,
    pub liked_songs: Vec<Song>,
    pub playlists: Vec<LocalPlaylist>,
    pub recent_history: Vec<HistoryBackupRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryBackupRow {
    pub song: Song,
    pub played_ms: u64,
    pub played_at: i64,
}

// ---- Phase 4: Unified Video Engine, Apple Artist Motion, Animated Artwork --

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoStreamData {
    pub video_id: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub mime_type: String,
    pub available_heights: Vec<u32>,
    pub client_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppleArtistMotion {
    pub artist_name: String,
    pub hero_url: Option<String>,
    pub wide_video_url: Option<String>,
    pub square_video_url: Option<String>,
    pub logo_url: Option<String>,
    pub background_hex: Option<String>,
    pub accent_hex: Option<String>,
    pub bio: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMotionVisual {
    pub video_id: String,
    pub video_url: String,
    pub preview_url: Option<String>,
    pub source: String,
    pub aspect: String,
}

// ---- Phase 5: Equalizer, AutoMix AI, JS Modules, Scrobbling, Cross Control, Listen Together

fn default_eq_preset() -> String {
    "Flat".to_string()
}
fn default_stereo_width() -> f32 {
    1.0
}
fn default_transition_secs() -> f32 {
    6.0
}
fn default_scrobble_threshold() -> u8 {
    50
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EqualizerSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_eq_preset")]
    pub preset: String,
    #[serde(default)]
    pub preamp_db: f32,
    #[serde(default)]
    pub bands: [f32; 10],
    #[serde(default)]
    pub bass_boost_db: f32,
    #[serde(default = "default_stereo_width")]
    pub stereo_width: f32,
}

impl Default for EqualizerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: "Flat".to_string(),
            preamp_db: 0.0,
            bands: [0.0; 10],
            bass_boost_db: 0.0,
            stereo_width: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqualizerPreset {
    pub name: String,
    pub bands: [f32; 10],
    pub preamp_db: f32,
    pub bass_boost_db: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AutoMixSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_transition_secs")]
    pub transition_secs: f32,
    #[serde(default = "default_true")]
    pub beatmatch_enabled: bool,
    #[serde(default = "default_true")]
    pub bass_swap_enabled: bool,
    #[serde(default = "default_true")]
    pub harmonic_priority: bool,
}

impl Default for AutoMixSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            transition_secs: 6.0,
            beatmatch_enabled: true,
            bass_swap_enabled: true,
            harmonic_priority: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackAudioAnalysis {
    pub video_id: String,
    pub bpm: f32,
    pub key_name: String,
    pub camelot: String,
    pub energy: f32,
    pub loudness_lufs: f32,
    pub intro_cue_ms: u64,
    pub outro_cue_ms: u64,
    pub beat_grid_ms: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionPlan {
    pub from_video_id: String,
    pub to_video_id: String,
    pub style: String,
    pub harmonic_score: u8,
    pub bpm_delta: f32,
    pub duration_secs: f32,
    pub outro_start_ms: u64,
    pub intro_start_ms: u64,
    pub tempo_ratio: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AutoMixStatus {
    pub enabled: bool,
    pub active_transition: bool,
    pub current_analysis: Option<TrackAudioAnalysis>,
    pub next_analysis: Option<TrackAudioAnalysis>,
    pub planned_transition: Option<TransitionPlan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsModuleInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub enabled: bool,
    pub hooks: Vec<String>,
    pub code: String,
    pub builtin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsModuleRunResult {
    pub module_id: String,
    pub ok: bool,
    pub output: String,
    pub logs: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrobbleConfig {
    #[serde(default)]
    pub lastfm_enabled: bool,
    #[serde(default)]
    pub lastfm_api_key: String,
    #[serde(default)]
    pub lastfm_api_secret: String,
    #[serde(default)]
    pub lastfm_session_key: String,
    #[serde(default)]
    pub lastfm_username: Option<String>,
    #[serde(default)]
    pub listenbrainz_enabled: bool,
    #[serde(default)]
    pub listenbrainz_token: String,
    #[serde(default)]
    pub listenbrainz_username: Option<String>,
    #[serde(default = "default_scrobble_threshold")]
    pub scrobble_threshold_pct: u8,
}

impl Default for ScrobbleConfig {
    fn default() -> Self {
        Self {
            lastfm_enabled: false,
            lastfm_api_key: String::new(),
            lastfm_api_secret: String::new(),
            lastfm_session_key: String::new(),
            lastfm_username: None,
            listenbrainz_enabled: false,
            listenbrainz_token: String::new(),
            listenbrainz_username: None,
            scrobble_threshold_pct: 50,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScrobbleStatus {
    pub lastfm_enabled: bool,
    pub lastfm_connected: bool,
    pub lastfm_username: Option<String>,
    pub listenbrainz_enabled: bool,
    pub listenbrainz_connected: bool,
    pub listenbrainz_username: Option<String>,
    pub scrobble_threshold_pct: u8,
    pub scrobbled_count: u64,
    pub last_scrobble_title: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrossControlStatus {
    pub running: bool,
    pub port: u16,
    pub bind_url: String,
    pub pairing_code: String,
    pub connected_clients: usize,
    pub last_command: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum ListenTogetherRole {
    #[default]
    Idle,
    Host,
    Guest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomParticipant {
    pub id: String,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenTogetherStatus {
    pub role: ListenTogetherRole,
    pub room_code: Option<String>,
    pub ws_url: Option<String>,
    pub display_name: String,
    pub participants: Vec<RoomParticipant>,
    pub synced_track_title: Option<String>,
    pub drift_ms: i64,
    pub last_event: Option<String>,
}

