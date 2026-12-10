use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Network request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("InnerTube API error: {0}")]
    InnerTube(String),

    #[error("Authentication error: {0}")]
    Auth(String),

    #[error("No playable stream found for video '{0}'")]
    StreamUnavailable(String),

    #[error("Audio engine error: {0}")]
    Audio(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("{0}")]
    Other(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
