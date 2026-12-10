#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaControlCommand {
    Play,
    Pause,
    Next,
    Previous,
    Stop,
}

#[derive(Debug, Clone, Default)]
pub struct SmtcMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub thumbnail_url: Option<String>,
    pub is_playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{MediaControlCommand, SmtcMetadata};
    use std::ffi::c_void;
    use tracing::{debug, warn};
    use windows::core::{HSTRING, Interface};
    use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
    use windows::Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
        SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
        SystemMediaTransportControlsTimelineProperties,
    };
    use windows::Storage::Streams::RandomAccessStreamReference;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

    pub struct SmtcController {
        controls: SystemMediaTransportControls,
        last_track_key: String,
    }

    // SAFETY: WinRT agile SMTC interface proxy is safe to send across Tauri main/worker threads
    // when accessed exclusively behind a Mutex.
    unsafe impl Send for SmtcController {}

    impl SmtcController {
        pub fn attach<F>(hwnd_raw: isize, on_command: F) -> Option<Self>
        where
            F: Fn(MediaControlCommand) + Send + Sync + 'static,
        {
            if hwnd_raw == 0 {
                return None;
            }
            let interop: ISystemMediaTransportControlsInterop =
                match windows::core::factory::<
                    SystemMediaTransportControls,
                    ISystemMediaTransportControlsInterop,
                >() {
                    Ok(i) => i,
                    Err(err) => {
                        warn!(error = %err, "Failed to obtain SMTC WinRT interop factory");
                        return None;
                    }
                };

            let hwnd = HWND(hwnd_raw as *mut c_void);
            let controls: SystemMediaTransportControls = unsafe {
                match interop.GetForWindow(hwnd) {
                    Ok(c) => c,
                    Err(err) => {
                        warn!(error = %err, "ISystemMediaTransportControlsInterop::GetForWindow failed");
                        return None;
                    }
                }
            };

            let _ = controls.SetIsEnabled(true);
            let _ = controls.SetIsPlayEnabled(true);
            let _ = controls.SetIsPauseEnabled(true);
            let _ = controls.SetIsNextEnabled(true);
            let _ = controls.SetIsPreviousEnabled(true);
            let _ = controls.SetIsStopEnabled(true);

            let handler = TypedEventHandler::<
                SystemMediaTransportControls,
                SystemMediaTransportControlsButtonPressedEventArgs,
            >::new(move |_sender, args| {
                if let Some(args) = args {
                    if let Ok(btn) = args.Button() {
                        let cmd = match btn {
                            SystemMediaTransportControlsButton::Play => Some(MediaControlCommand::Play),
                            SystemMediaTransportControlsButton::Pause => Some(MediaControlCommand::Pause),
                            SystemMediaTransportControlsButton::Next => Some(MediaControlCommand::Next),
                            SystemMediaTransportControlsButton::Previous => {
                                Some(MediaControlCommand::Previous)
                            }
                            SystemMediaTransportControlsButton::Stop => Some(MediaControlCommand::Stop),
                            _ => None,
                        };
                        if let Some(c) = cmd {
                            on_command(c);
                        }
                    }
                }
                Ok(())
            });

            if let Err(err) = controls.ButtonPressed(&handler) {
                warn!(error = %err, "Failed to register SMTC ButtonPressed handler");
            } else {
                debug!("Attached Windows System Media Transport Controls (SMTC)");
            }

            let _ = SystemMediaTransportControls::IID;
            Some(Self {
                controls,
                last_track_key: String::new(),
            })
        }

        pub fn update(&mut self, meta: &SmtcMetadata) {
            let status = if meta.title.is_empty() {
                MediaPlaybackStatus::Stopped
            } else if meta.is_playing {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            };
            let _ = self.controls.SetPlaybackStatus(status);

            let track_key = format!("{}|{}|{}", meta.title, meta.artist, meta.album);
            if track_key != self.last_track_key {
                self.last_track_key = track_key;
                if let Ok(updater) = self.controls.DisplayUpdater() {
                    let _ = updater.SetType(MediaPlaybackType::Music);
                    if let Ok(music) = updater.MusicProperties() {
                        let _ = music.SetTitle(&HSTRING::from(&meta.title));
                        let _ = music.SetArtist(&HSTRING::from(&meta.artist));
                        let _ = music.SetAlbumTitle(&HSTRING::from(&meta.album));
                    }
                    if let Some(ref url) = meta.thumbnail_url {
                        if let Ok(uri) = Uri::CreateUri(&HSTRING::from(url)) {
                            if let Ok(stream_ref) = RandomAccessStreamReference::CreateFromUri(&uri) {
                                let _ = updater.SetThumbnail(&stream_ref);
                            }
                        }
                    }
                    let _ = updater.Update();
                }
            }

            if meta.duration_ms > 0 {
                if let Ok(timeline) = SystemMediaTransportControlsTimelineProperties::new() {
                    // WinRT TimeSpan uses 100-nanosecond ticks (1 ms = 10_000 ticks)
                    let _ = timeline.SetStartTime(TimeSpan { Duration: 0 });
                    let _ = timeline.SetMinSeekTime(TimeSpan { Duration: 0 });
                    let _ = timeline.SetEndTime(TimeSpan {
                        Duration: (meta.duration_ms as i64) * 10_000,
                    });
                    let _ = timeline.SetMaxSeekTime(TimeSpan {
                        Duration: (meta.duration_ms as i64) * 10_000,
                    });
                    let _ = timeline.SetPosition(TimeSpan {
                        Duration: (meta.position_ms as i64) * 10_000,
                    });
                    let _ = self.controls.UpdateTimelineProperties(&timeline);
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::{MediaControlCommand, SmtcMetadata};

    pub struct SmtcController;

    impl SmtcController {
        pub fn attach<F>(_hwnd_raw: isize, _on_command: F) -> Option<Self>
        where
            F: Fn(MediaControlCommand) + Send + Sync + 'static,
        {
            None
        }

        pub fn update(&mut self, _meta: &SmtcMetadata) {}
    }
}

pub use imp::SmtcController;
