pub mod crypto;
pub mod smtc;
pub mod window;

pub use crypto::{dpapi_protect, dpapi_unprotect};
pub use smtc::{MediaControlCommand, SmtcController, SmtcMetadata};
pub use window::{apply_window_appearance, detect_windows_capabilities, WindowsCapabilities};
