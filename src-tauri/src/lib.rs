mod commands;

use std::sync::Arc;

use bitchord_core::artwork::ArtworkPaletteExtractor;
use bitchord_core::audio::AudioEngine;
use bitchord_core::auth::SessionStore;
use bitchord_core::cross_control::CrossControlServer;
use bitchord_core::db::LibraryDb;
use bitchord_core::discord::DiscordRpcManager;
use bitchord_core::downloads::DownloadManager;
use bitchord_core::innertube::{InnerTubeClient, StreamResolver};
use bitchord_core::listen_together::ListenTogetherManager;
use bitchord_core::local_music::LocalMusicManager;
use bitchord_core::lyrics::LyricsService;
use bitchord_core::models::{PlaybackStatus, ThemeMode};
use bitchord_core::modules::JsModuleHost;
use bitchord_core::motion::MotionMediaService;
use bitchord_core::scrobbler::ScrobbleManager;
use bitchord_core::spotify::SpotifyImporter;
use bitchord_core::SettingsStore;
use bitchord_windows::{
    detect_windows_capabilities, MediaControlCommand, SmtcController, SmtcMetadata,
};
use commands::{apply_window_backdrop, AppState};
use parking_lot::Mutex;
use tauri::{Emitter, Manager};
use tracing::{error, info};

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let base = std::env::var_os("APPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join("BitChord");
        let _ = std::fs::create_dir_all(&dir);
        let log_path = dir.join("crash.log");
        let msg = format!(
            "[BitChord Crash] {}\nLocation: {:?}\n\n",
            info,
            info.location()
        );
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
    }));
}

pub fn run() {
    install_panic_hook();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "bitchord_core=info,bitchord_windows=info,bitchord_desktop_lib=info".into()),
        )
        .init();

    let settings = Arc::new(SettingsStore::load_default());
    let initial_cfg = settings.get();
    let db = Arc::new(match LibraryDb::open_default() {
        Ok(db) => db,
        Err(err) => {
            error!(error = %err, "Failed to open on-disk library.db; falling back to in-memory DB");
            LibraryDb::open_in_memory().expect("Failed to open in-memory SQLite fallback")
        }
    });
    let sessions = Arc::new(SessionStore::default_store());

    let innertube = Arc::new(InnerTubeClient::new(
        &initial_cfg.language,
        &initial_cfg.region,
    ));
    if let Some((cookie, source)) = sessions.load() {
        info!(source = %source, "Restored DPAPI-protected YouTube Music session");
        innertube.set_session(Some(cookie), Some(source));
    }

    let resolver = Arc::new(StreamResolver::new());
    let engine = AudioEngine::new(
        Arc::clone(&innertube),
        Arc::clone(&resolver),
        Arc::clone(&settings),
        Arc::clone(&db),
    );
    let downloads = DownloadManager::new(
        Arc::clone(&innertube),
        Arc::clone(&resolver),
        Arc::clone(&settings),
        Arc::clone(&db),
    );
    let local_music = LocalMusicManager::new(Arc::clone(&db));
    let spotify = SpotifyImporter::new(Arc::clone(&innertube), Arc::clone(&db));
    let motion = Arc::new(MotionMediaService::new());
    let lyrics = Arc::new(LyricsService::new());
    let artwork = Arc::new(ArtworkPaletteExtractor::new());
    let discord = Arc::new(DiscordRpcManager::new(initial_cfg.discord_rpc_enabled));
    let js_modules = Arc::new(JsModuleHost::load_default());
    let scrobbler = Arc::new(ScrobbleManager::load_default());
    let cross_control = CrossControlServer::new(Arc::clone(&engine));
    let listen_together = ListenTogetherManager::new(Arc::clone(&engine));

    let app_state = AppState {
        innertube,
        resolver,
        engine: Arc::clone(&engine),
        settings: Arc::clone(&settings),
        db,
        sessions,
        downloads: Arc::clone(&downloads),
        local_music,
        spotify,
        motion,
        lyrics,
        artwork,
        discord: Arc::clone(&discord),
        js_modules,
        scrobbler: Arc::clone(&scrobbler),
        cross_control: Arc::clone(&cross_control),
        listen_together,
        saved_window_size: Mutex::new(None),
    };

    tauri::Builder::default()
        .manage(app_state)
        .setup(move |app| {
            // Start AudioEngine async background loops now that Tauri's Tokio runtime is live
            let engine_for_loops = Arc::clone(&engine);
            tauri::async_runtime::spawn(async move {
                engine_for_loops.start_background_loops();
            });

            let main_window = app.get_webview_window("main");
            let mut smtc_opt: Option<SmtcController> = None;

            if let Some(ref win) = main_window {
                let caps = detect_windows_capabilities();
                let dark = match initial_cfg.theme {
                    ThemeMode::Light => false,
                    ThemeMode::Dark | ThemeMode::PitchBlack => true,
                    ThemeMode::System => caps.system_dark_mode,
                };
                let mica = initial_cfg.mica_enabled && initial_cfg.theme != ThemeMode::PitchBlack;
                apply_window_backdrop(win, dark, mica);

                #[cfg(target_os = "windows")]
                {
                    if let Ok(hwnd) = win.hwnd() {
                        let engine_for_smtc = Arc::clone(&engine);
                        smtc_opt = SmtcController::attach(hwnd.0 as isize, move |cmd| {
                            let eng = Arc::clone(&engine_for_smtc);
                            tauri::async_runtime::spawn(async move {
                                match cmd {
                                    MediaControlCommand::Play => {
                                        eng.resume();
                                    }
                                    MediaControlCommand::Pause | MediaControlCommand::Stop => {
                                        eng.pause();
                                    }
                                    MediaControlCommand::Next => {
                                        let _ = eng.next_track().await;
                                    }
                                    MediaControlCommand::Previous => {
                                        let _ = eng.previous_track().await;
                                    }
                                }
                            });
                        });
                    }
                }
            }

            // 1. Bridge playback snapshots to WebView, Windows SMTC, Discord RPC, and Scrobblers
            let app_handle = app.handle().clone();
            let mut rx = engine.subscribe();
            let smtc = Arc::new(Mutex::new(smtc_opt));
            let discord_bridge = Arc::clone(&discord);
            let scrobbler_bridge = Arc::clone(&scrobbler);

            tauri::async_runtime::spawn(async move {
                while let Ok(snapshot) = rx.recv().await {
                    let _ = app_handle.emit("playback://state", &snapshot);

                    if let Some(ref mut ctrl) = *smtc.lock() {
                        let meta = if let Some(ref song) = snapshot.current_song {
                            SmtcMetadata {
                                title: song.title.clone(),
                                artist: song.display_artist(),
                                album: song.album_name.clone().unwrap_or_default(),
                                thumbnail_url: song.thumbnail_url.clone(),
                                is_playing: snapshot.status == PlaybackStatus::Playing,
                                position_ms: snapshot.position_ms,
                                duration_ms: snapshot.duration_ms,
                            }
                        } else {
                            SmtcMetadata::default()
                        };
                        ctrl.update(&meta);
                    }

                    let rpc = Arc::clone(&discord_bridge);
                    let snap_for_rpc = snapshot.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        rpc.sync_playback(&snap_for_rpc);
                    });

                    let scr = Arc::clone(&scrobbler_bridge);
                    let snap_for_scr = snapshot.clone();
                    tauri::async_runtime::spawn(async move {
                        scr.on_playback_snapshot(&snap_for_scr).await;
                    });
                }
            });

            // 2. Bridge offline download progress events to WebView
            let dl_handle = app.handle().clone();
            let mut dl_rx = downloads.subscribe();
            tauri::async_runtime::spawn(async move {
                while let Ok(progress) = dl_rx.recv().await {
                    let _ = dl_handle.emit("downloads://progress", &progress);
                }
            });

            // 3. Auto-start Cross Control LAN remote server if enabled in settings
            if initial_cfg.cross_control_enabled {
                let cc = Arc::clone(&cross_control);
                let port = initial_cfg.cross_control_port;
                tauri::async_runtime::spawn(async move {
                    let _ = cc.start(port).await;
                });
            }

            info!("BitChord Desktop (Rust + Tauri 2 — v0.5.2) initialized");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::browse_home,
            commands::browse_explore,
            commands::browse_collection,
            commands::browse_artist,
            commands::search_music,
            commands::search_suggestions,
            commands::get_playback_state,
            commands::play_song,
            commands::play_queue,
            commands::play_radio,
            commands::toggle_play_pause,
            commands::next_track,
            commands::previous_track,
            commands::seek_to,
            commands::set_volume,
            commands::toggle_mute,
            commands::toggle_shuffle,
            commands::cycle_repeat,
            commands::queue_play_next,
            commands::queue_add,
            commands::queue_remove,
            commands::queue_clear_upcoming,
            commands::queue_jump_to,
            commands::fetch_lyrics,
            commands::translate_lyrics,
            commands::romanize_lyrics,
            commands::extract_artwork_palette,
            commands::get_discord_status,
            commands::refresh_discord,
            commands::set_mini_player_mode,
            commands::get_recent_songs,
            commands::get_liked_songs,
            commands::toggle_like_song,
            commands::get_replay_stats,
            commands::list_local_playlists,
            commands::create_local_playlist,
            commands::add_to_local_playlist,
            commands::delete_local_playlist,
            commands::import_spotify_playlist,
            commands::start_download,
            commands::list_downloads,
            commands::list_active_downloads,
            commands::delete_download,
            commands::get_download_dir,
            commands::add_local_music_folder,
            commands::remove_local_music_folder,
            commands::list_local_music_folders,
            commands::list_local_music_tracks,
            commands::rescan_local_music,
            commands::list_browser_profiles,
            commands::get_account_profile,
            commands::import_browser_session,
            commands::sign_in_with_cookie,
            commands::sign_out_account,
            commands::export_backup_json,
            commands::import_backup_json,
            commands::resolve_music_video,
            commands::fetch_artist_motion,
            commands::fetch_track_motion,
            commands::set_pip_mode,
            commands::get_eq_presets,
            commands::update_equalizer,
            commands::get_automix_status,
            commands::update_automix,
            commands::list_js_modules,
            commands::save_js_module,
            commands::toggle_js_module,
            commands::delete_js_module,
            commands::run_js_module,
            commands::get_scrobble_status,
            commands::get_scrobble_config,
            commands::update_scrobble_config,
            commands::connect_listenbrainz,
            commands::connect_lastfm,
            commands::get_cross_control_status,
            commands::start_cross_control,
            commands::stop_cross_control,
            commands::get_listen_together_status,
            commands::host_listen_together,
            commands::join_listen_together,
            commands::leave_listen_together,
            commands::get_settings,
            commands::update_settings,
            commands::list_audio_devices,
            commands::get_windows_capabilities,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BitChord Desktop");
}
