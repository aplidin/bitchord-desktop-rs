use std::sync::Arc;

use bitchord_core::artwork::ArtworkPaletteExtractor;
use bitchord_core::audio::dsp::builtin_eq_presets;
use bitchord_core::audio::AudioEngine;
use bitchord_core::auth::{discover_browser_profiles, import_cookie_from_profile, SessionStore};
use bitchord_core::cross_control::CrossControlServer;
use bitchord_core::db::LibraryDb;
use bitchord_core::discord::DiscordRpcManager;
use bitchord_core::downloads::DownloadManager;
use bitchord_core::innertube::{InnerTubeClient, SearchFilter, StreamResolver};
use bitchord_core::listen_together::ListenTogetherManager;
use bitchord_core::local_music::LocalMusicManager;
use bitchord_core::lyrics::LyricsService;
use bitchord_core::models::{
    AccountProfile, AppSettings, AppleArtistMotion, ArtistPageData, ArtworkPalette,
    AudioDeviceInfo, AutoMixSettings, AutoMixStatus, BrowserProfileInfo, CollectionPageData,
    CrossControlStatus, DiscordStatus, DownloadEntry, DownloadProgress, EqualizerPreset,
    EqualizerSettings, HomePageData, JsModuleInfo, JsModuleRunResult, ListenTogetherStatus,
    LocalFolderInfo, LocalPlaylist, LocalTrackEntry, LyricsData, LyricsTransformResult,
    PlaybackSnapshot, PortableBackup, ReplayPeriod, ReplayStats, ScrobbleConfig, ScrobbleStatus,
    SearchResultData, SearchSuggestionsData, Song, SpotifyImportResult, ThemeMode,
    TrackMotionVisual, VideoStreamData,
};
use bitchord_core::modules::JsModuleHost;
use bitchord_core::motion::MotionMediaService;
use bitchord_core::scrobbler::ScrobbleManager;
use bitchord_core::spotify::SpotifyImporter;
use bitchord_core::SettingsStore;
use bitchord_windows::{apply_window_appearance, detect_windows_capabilities, WindowsCapabilities};
use parking_lot::Mutex;
use tauri::{LogicalSize, Manager, PhysicalSize, Size, State};

pub struct AppState {
    pub innertube: Arc<InnerTubeClient>,
    pub resolver: Arc<StreamResolver>,
    pub engine: Arc<AudioEngine>,
    pub settings: Arc<SettingsStore>,
    pub db: Arc<LibraryDb>,
    pub sessions: Arc<SessionStore>,
    pub downloads: Arc<DownloadManager>,
    pub local_music: Arc<LocalMusicManager>,
    pub spotify: Arc<SpotifyImporter>,
    pub motion: Arc<MotionMediaService>,
    pub lyrics: Arc<LyricsService>,
    pub artwork: Arc<ArtworkPaletteExtractor>,
    pub discord: Arc<DiscordRpcManager>,
    pub js_modules: Arc<JsModuleHost>,
    pub scrobbler: Arc<ScrobbleManager>,
    pub cross_control: Arc<CrossControlServer>,
    pub listen_together: Arc<ListenTogetherManager>,
    pub saved_window_size: Mutex<Option<PhysicalSize<u32>>>,
}

// ---- Phase 1: Browse, Search, Playback, Queue -------------------------------

#[tauri::command]
pub async fn browse_home(state: State<'_, AppState>) -> Result<HomePageData, String> {
    state.innertube.home().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn browse_explore(state: State<'_, AppState>) -> Result<HomePageData, String> {
    state.innertube.explore().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn browse_collection(
    state: State<'_, AppState>,
    browse_id: String,
    params: Option<String>,
) -> Result<CollectionPageData, String> {
    state
        .innertube
        .collection(&browse_id, params.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn browse_artist(
    state: State<'_, AppState>,
    browse_id: String,
) -> Result<ArtistPageData, String> {
    state
        .innertube
        .artist(&browse_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_music(
    state: State<'_, AppState>,
    query: String,
    filter: Option<SearchFilter>,
) -> Result<SearchResultData, String> {
    state
        .innertube
        .search(&query, filter.unwrap_or(SearchFilter::All))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_suggestions(
    state: State<'_, AppState>,
    input: String,
) -> Result<SearchSuggestionsData, String> {
    state
        .innertube
        .search_suggestions(&input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_playback_state(state: State<'_, AppState>) -> PlaybackSnapshot {
    state.engine.snapshot()
}

#[tauri::command]
pub async fn play_song(
    state: State<'_, AppState>,
    song: Song,
) -> Result<PlaybackSnapshot, String> {
    state.engine.play_song(song).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn play_queue(
    state: State<'_, AppState>,
    songs: Vec<Song>,
    start_index: usize,
    source_title: Option<String>,
    shuffle: Option<bool>,
) -> Result<PlaybackSnapshot, String> {
    state
        .engine
        .play_queue(songs, start_index, source_title, shuffle.unwrap_or(false))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn play_radio(
    state: State<'_, AppState>,
    playlist_id: Option<String>,
    seed_video_id: Option<String>,
    title: Option<String>,
) -> Result<PlaybackSnapshot, String> {
    state
        .engine
        .play_radio(playlist_id, seed_video_id, title)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_play_pause(state: State<'_, AppState>) -> PlaybackSnapshot {
    state.engine.toggle_play_pause()
}

#[tauri::command]
pub async fn next_track(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    state.engine.next_track().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn previous_track(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    state
        .engine
        .previous_track()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn seek_to(state: State<'_, AppState>, position_ms: u64) -> PlaybackSnapshot {
    state.engine.seek_to(position_ms)
}

#[tauri::command]
pub fn set_volume(state: State<'_, AppState>, volume: f32) -> PlaybackSnapshot {
    state.engine.set_volume(volume)
}

#[tauri::command]
pub fn toggle_mute(state: State<'_, AppState>) -> PlaybackSnapshot {
    state.engine.toggle_mute()
}

#[tauri::command]
pub fn toggle_shuffle(state: State<'_, AppState>) -> PlaybackSnapshot {
    state.engine.toggle_shuffle()
}

#[tauri::command]
pub fn cycle_repeat(state: State<'_, AppState>) -> PlaybackSnapshot {
    state.engine.cycle_repeat()
}

#[tauri::command]
pub fn queue_play_next(state: State<'_, AppState>, song: Song) -> PlaybackSnapshot {
    state.engine.queue_play_next(song)
}

#[tauri::command]
pub fn queue_add(state: State<'_, AppState>, song: Song) -> PlaybackSnapshot {
    state.engine.queue_add(song)
}

#[tauri::command]
pub fn queue_remove(state: State<'_, AppState>, index: usize) -> PlaybackSnapshot {
    state.engine.queue_remove(index)
}

#[tauri::command]
pub fn queue_clear_upcoming(state: State<'_, AppState>) -> PlaybackSnapshot {
    state.engine.queue_clear_upcoming()
}

#[tauri::command]
pub async fn queue_jump_to(
    state: State<'_, AppState>,
    index: usize,
) -> Result<PlaybackSnapshot, String> {
    state
        .engine
        .queue_jump_to(index)
        .await
        .map_err(|e| e.to_string())
}

// ---- Phase 2: Lyrics, Artwork Mesh Palette, Discord RPC, Mini Player --------

#[tauri::command]
pub async fn fetch_lyrics(
    state: State<'_, AppState>,
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: u64,
) -> Result<Option<LyricsData>, String> {
    state
        .lyrics
        .fetch_lyrics(&video_id, &title, &artist, album.as_deref(), duration_ms)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn translate_lyrics(
    state: State<'_, AppState>,
    video_id: String,
    lines: Vec<String>,
    target_lang: String,
) -> Result<LyricsTransformResult, String> {
    state
        .lyrics
        .translate_lines(&video_id, &lines, &target_lang)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn romanize_lyrics(
    state: State<'_, AppState>,
    video_id: String,
    lines: Vec<String>,
) -> Result<LyricsTransformResult, String> {
    state
        .lyrics
        .romanize_lines(&video_id, &lines)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn extract_artwork_palette(
    state: State<'_, AppState>,
    url: String,
) -> Result<ArtworkPalette, String> {
    Ok(state.artwork.extract(&url).await)
}

#[tauri::command]
pub fn get_discord_status(state: State<'_, AppState>) -> DiscordStatus {
    state.discord.status()
}

#[tauri::command]
pub async fn refresh_discord(state: State<'_, AppState>) -> Result<DiscordStatus, String> {
    let discord = Arc::clone(&state.discord);
    let snap = state.engine.snapshot();
    tokio::task::spawn_blocking(move || {
        let status = discord.refresh_connection();
        if status.connected {
            discord.sync_playback(&snap);
        }
        status
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_mini_player_mode(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    if enabled {
        if window.is_maximized().unwrap_or(false) {
            let _ = window.unmaximize();
        }
        if let Ok(cur) = window.inner_size() {
            let mut saved = state.saved_window_size.lock();
            if saved.is_none() {
                *saved = Some(cur);
            }
        }
        let _ = window.set_min_size(Some(Size::Logical(LogicalSize::new(340.0, 148.0))));
        let _ = window.set_size(Size::Logical(LogicalSize::new(388.0, 168.0)));
        let _ = window.set_always_on_top(true);
    } else {
        let _ = window.set_always_on_top(false);
        let _ = window.set_min_size(Some(Size::Logical(LogicalSize::new(860.0, 580.0))));
        let restored = state.saved_window_size.lock().take();
        if let Some(prev) = restored {
            let _ = window.set_size(Size::Physical(prev));
        } else {
            let _ = window.set_size(Size::Logical(LogicalSize::new(1280.0, 820.0)));
        }
    }
    Ok(())
}

// ---- Phase 3: SQLite Library, Replay, Auth/DPAPI, Downloads, Local, Spotify -

#[tauri::command]
pub fn get_recent_songs(state: State<'_, AppState>, limit: Option<usize>) -> Result<Vec<Song>, String> {
    state
        .db
        .recent_songs(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_liked_songs(state: State<'_, AppState>) -> Result<Vec<Song>, String> {
    state.db.liked_songs().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_like_song(state: State<'_, AppState>, song: Song) -> Result<bool, String> {
    state.db.toggle_like(&song).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_replay_stats(
    state: State<'_, AppState>,
    period: ReplayPeriod,
) -> Result<ReplayStats, String> {
    state.db.replay_stats(period).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_local_playlists(state: State<'_, AppState>) -> Result<Vec<LocalPlaylist>, String> {
    state.db.list_playlists().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_local_playlist(
    state: State<'_, AppState>,
    name: String,
    description: Option<String>,
) -> Result<LocalPlaylist, String> {
    state
        .db
        .create_playlist(&name, description.as_deref(), "local", None, &[])
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_to_local_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    song: Song,
) -> Result<(), String> {
    state
        .db
        .add_track_to_playlist(&playlist_id, &song)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_local_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<(), String> {
    state
        .db
        .delete_playlist(&playlist_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_spotify_playlist(
    state: State<'_, AppState>,
    url: String,
) -> Result<SpotifyImportResult, String> {
    state
        .spotify
        .import_playlist_url(&url)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn start_download(state: State<'_, AppState>, song: Song) {
    state.downloads.enqueue(song);
}

#[tauri::command]
pub fn list_downloads(state: State<'_, AppState>) -> Result<Vec<DownloadEntry>, String> {
    state.downloads.list_completed().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_active_downloads(state: State<'_, AppState>) -> Vec<DownloadProgress> {
    state.downloads.list_active()
}

#[tauri::command]
pub fn delete_download(state: State<'_, AppState>, video_id: String) -> Result<(), String> {
    state
        .downloads
        .delete_download(&video_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_download_dir(state: State<'_, AppState>) -> String {
    state.downloads.download_dir()
}

#[tauri::command]
pub fn add_local_music_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<usize, String> {
    state
        .local_music
        .add_folder(&folder_path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_local_music_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<(), String> {
    state
        .local_music
        .remove_folder(&folder_path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_local_music_folders(state: State<'_, AppState>) -> Result<Vec<LocalFolderInfo>, String> {
    state.local_music.list_folders().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_local_music_tracks(state: State<'_, AppState>) -> Result<Vec<LocalTrackEntry>, String> {
    state.local_music.list_tracks().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn rescan_local_music(state: State<'_, AppState>) -> Result<usize, String> {
    state
        .local_music
        .scan_all_folders()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_browser_profiles() -> Vec<BrowserProfileInfo> {
    discover_browser_profiles()
        .into_iter()
        .map(|p| p.info)
        .collect()
}

#[tauri::command]
pub async fn get_account_profile(state: State<'_, AppState>) -> Result<AccountProfile, String> {
    Ok(state.innertube.fetch_account_profile().await)
}

#[tauri::command]
pub async fn import_browser_session(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<AccountProfile, String> {
    let (cookie, label) = tokio::task::spawn_blocking(move || import_cookie_from_profile(&profile_id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

    state
        .sessions
        .save(&cookie, &label)
        .map_err(|e| e.to_string())?;
    state.innertube.set_session(Some(cookie), Some(label));
    Ok(state.innertube.fetch_account_profile().await)
}

#[tauri::command]
pub async fn sign_in_with_cookie(
    state: State<'_, AppState>,
    cookie: String,
) -> Result<AccountProfile, String> {
    state
        .sessions
        .save(&cookie, "Manual Cookie")
        .map_err(|e| e.to_string())?;
    state
        .innertube
        .set_session(Some(cookie), Some("Manual Cookie".into()));
    Ok(state.innertube.fetch_account_profile().await)
}

#[tauri::command]
pub fn sign_out_account(state: State<'_, AppState>) -> Result<(), String> {
    state.sessions.clear().map_err(|e| e.to_string())?;
    state.innertube.set_session(None, None);
    Ok(())
}

#[tauri::command]
pub fn export_backup_json(state: State<'_, AppState>) -> Result<String, String> {
    let backup = state.db.export_backup().map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&backup).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_backup_json(state: State<'_, AppState>, json: String) -> Result<usize, String> {
    let backup: PortableBackup = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    state.db.import_backup(&backup).map_err(|e| e.to_string())
}

// ---- Phase 4: Unified Video Engine, Apple Artist Motion & Picture-in-Picture

#[tauri::command]
pub async fn resolve_music_video(
    state: State<'_, AppState>,
    video_id: String,
    max_height: Option<u32>,
) -> Result<VideoStreamData, String> {
    let cap = max_height.unwrap_or_else(|| state.settings.get().preferred_video_height);
    state
        .resolver
        .resolve_video(
            &video_id,
            cap,
            state.innertube.visitor_data().as_deref(),
            &state.innertube.language(),
            &state.innertube.region(),
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_artist_motion(
    state: State<'_, AppState>,
    artist_name: String,
) -> Result<Option<AppleArtistMotion>, String> {
    Ok(state.motion.fetch_artist_motion(&artist_name).await)
}

#[tauri::command]
pub async fn fetch_track_motion(
    state: State<'_, AppState>,
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
) -> Result<Option<TrackMotionVisual>, String> {
    Ok(state
        .motion
        .fetch_track_motion(&video_id, &title, &artist, album.as_deref())
        .await)
}

#[tauri::command]
pub fn set_pip_mode(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    if enabled {
        if window.is_maximized().unwrap_or(false) {
            let _ = window.unmaximize();
        }
        if let Ok(cur) = window.inner_size() {
            let mut saved = state.saved_window_size.lock();
            if saved.is_none() {
                *saved = Some(cur);
            }
        }
        let _ = window.set_min_size(Some(Size::Logical(LogicalSize::new(320.0, 180.0))));
        let _ = window.set_size(Size::Logical(LogicalSize::new(448.0, 252.0)));
        let _ = window.set_always_on_top(true);
    } else {
        let _ = window.set_always_on_top(false);
        let _ = window.set_min_size(Some(Size::Logical(LogicalSize::new(860.0, 580.0))));
        let restored = state.saved_window_size.lock().take();
        if let Some(prev) = restored {
            let _ = window.set_size(Size::Physical(prev));
        } else {
            let _ = window.set_size(Size::Logical(LogicalSize::new(1280.0, 820.0)));
        }
    }
    Ok(())
}

// ---- Phase 5: Equalizer, AutoMix AI, JS Modules, Scrobbling, Cross Control, Listen Together

#[tauri::command]
pub fn get_eq_presets() -> Vec<EqualizerPreset> {
    builtin_eq_presets()
}

#[tauri::command]
pub fn update_equalizer(
    state: State<'_, AppState>,
    equalizer: EqualizerSettings,
) -> EqualizerSettings {
    state.engine.update_equalizer(equalizer)
}

#[tauri::command]
pub fn get_automix_status(state: State<'_, AppState>) -> AutoMixStatus {
    state.engine.automix_status()
}

#[tauri::command]
pub fn update_automix(
    state: State<'_, AppState>,
    automix: AutoMixSettings,
) -> AutoMixStatus {
    state.engine.update_automix(automix)
}

#[tauri::command]
pub fn list_js_modules(state: State<'_, AppState>) -> Vec<JsModuleInfo> {
    state.js_modules.list()
}

#[tauri::command]
pub fn save_js_module(
    state: State<'_, AppState>,
    module: JsModuleInfo,
) -> Result<JsModuleInfo, String> {
    state.js_modules.upsert(module).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_js_module(
    state: State<'_, AppState>,
    module_id: String,
    enabled: bool,
) -> Result<JsModuleInfo, String> {
    state
        .js_modules
        .toggle(&module_id, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_js_module(
    state: State<'_, AppState>,
    module_id: String,
) -> Result<(), String> {
    state
        .js_modules
        .delete(&module_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_js_module(
    state: State<'_, AppState>,
    module_id: String,
    input_json: String,
) -> Result<JsModuleRunResult, String> {
    let host = Arc::clone(&state.js_modules);
    tauri::async_runtime::spawn_blocking(move || host.run_module(&module_id, &input_json))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_scrobble_status(state: State<'_, AppState>) -> ScrobbleStatus {
    state.scrobbler.status()
}

#[tauri::command]
pub fn get_scrobble_config(state: State<'_, AppState>) -> ScrobbleConfig {
    let mut cfg = state.scrobbler.config();
    // Redact raw secrets when sending back to UI
    if !cfg.lastfm_api_secret.is_empty() {
        cfg.lastfm_api_secret = "••••••••".into();
    }
    if !cfg.lastfm_session_key.is_empty() {
        cfg.lastfm_session_key = "••••••••".into();
    }
    if !cfg.listenbrainz_token.is_empty() {
        cfg.listenbrainz_token = "••••••••".into();
    }
    cfg
}

#[tauri::command]
pub fn update_scrobble_config(
    state: State<'_, AppState>,
    mut config: ScrobbleConfig,
) -> Result<ScrobbleStatus, String> {
    let cur = state.scrobbler.config();
    if config.lastfm_api_secret == "••••••••" {
        config.lastfm_api_secret = cur.lastfm_api_secret;
    }
    if config.lastfm_session_key == "••••••••" {
        config.lastfm_session_key = cur.lastfm_session_key;
    }
    if config.listenbrainz_token == "••••••••" {
        config.listenbrainz_token = cur.listenbrainz_token;
    }
    state
        .scrobbler
        .update_config(config)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn connect_listenbrainz(
    state: State<'_, AppState>,
    token: String,
) -> Result<ScrobbleStatus, String> {
    state
        .scrobbler
        .connect_listenbrainz(token)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn connect_lastfm(
    state: State<'_, AppState>,
    api_key: String,
    api_secret: String,
    username: String,
    password_or_session_key: String,
    is_session_key: bool,
) -> Result<ScrobbleStatus, String> {
    state
        .scrobbler
        .connect_lastfm(
            api_key,
            api_secret,
            username,
            password_or_session_key,
            is_session_key,
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_cross_control_status(state: State<'_, AppState>) -> CrossControlStatus {
    state.cross_control.status()
}

#[tauri::command]
pub async fn start_cross_control(
    state: State<'_, AppState>,
    port: Option<u16>,
) -> Result<CrossControlStatus, String> {
    let p = port.unwrap_or_else(|| state.settings.get().cross_control_port);
    let _ = state.settings.patch(|s| {
        s.cross_control_enabled = true;
        s.cross_control_port = p;
    });
    state
        .cross_control
        .start(p)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn stop_cross_control(state: State<'_, AppState>) -> CrossControlStatus {
    let _ = state.settings.patch(|s| s.cross_control_enabled = false);
    state.cross_control.stop()
}

#[tauri::command]
pub fn get_listen_together_status(state: State<'_, AppState>) -> ListenTogetherStatus {
    state.listen_together.status()
}

#[tauri::command]
pub async fn host_listen_together(
    state: State<'_, AppState>,
    display_name: String,
    port: Option<u16>,
) -> Result<ListenTogetherStatus, String> {
    state
        .listen_together
        .host_room(display_name, port)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn join_listen_together(
    state: State<'_, AppState>,
    ws_url: String,
    room_code: String,
    display_name: String,
) -> Result<ListenTogetherStatus, String> {
    state
        .listen_together
        .join_room(ws_url, room_code, display_name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn leave_listen_together(state: State<'_, AppState>) -> ListenTogetherStatus {
    state.listen_together.leave()
}

// ---- Settings & Platform ----------------------------------------------------

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings.get()
}

#[tauri::command]
pub fn update_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let prev = state.settings.get();
    let saved = state.settings.update(settings).map_err(|e| e.to_string())?;

    if prev.language != saved.language || prev.region != saved.region {
        state.innertube.set_locale(&saved.language, &saved.region);
    }
    if prev.output_device != saved.output_device {
        let _ = state.engine.select_output_device(saved.output_device.clone());
    }
    if prev.equalizer != saved.equalizer {
        state.engine.update_equalizer(saved.equalizer.clone());
    }
    if prev.automix != saved.automix {
        state.engine.update_automix(saved.automix.clone());
    }
    if prev.discord_rpc_enabled != saved.discord_rpc_enabled {
        let discord = Arc::clone(&state.discord);
        let enabled = saved.discord_rpc_enabled;
        let snap = state.engine.snapshot();
        tauri::async_runtime::spawn_blocking(move || {
            let st = discord.set_enabled(enabled);
            if st.connected {
                discord.sync_playback(&snap);
            }
        });
    }

    if let Some(window) = app.get_webview_window("main") {
        let caps = detect_windows_capabilities();
        let dark = match saved.theme {
            ThemeMode::Light => false,
            ThemeMode::Dark | ThemeMode::PitchBlack => true,
            ThemeMode::System => caps.system_dark_mode,
        };
        let mica = saved.mica_enabled && saved.theme != ThemeMode::PitchBlack;
        apply_window_backdrop(&window, dark, mica);
    }

    Ok(saved)
}

#[tauri::command]
pub fn list_audio_devices() -> Vec<AudioDeviceInfo> {
    AudioEngine::list_output_devices()
}

#[tauri::command]
pub fn get_windows_capabilities() -> WindowsCapabilities {
    detect_windows_capabilities()
}

pub fn apply_window_backdrop(window: &tauri::WebviewWindow, dark: bool, mica: bool) {
    #[cfg(target_os = "windows")]
    {
        if let Ok(hwnd) = window.hwnd() {
            apply_window_appearance(hwnd.0 as isize, dark, mica);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, dark, mica);
        apply_window_appearance(0, dark, mica);
    }
}
