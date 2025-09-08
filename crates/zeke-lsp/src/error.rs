//! Error types for the Zeke LSP server

use thiserror::Error;

/// LSP server error types
#[derive(Debug, Error)]
pub enum Error {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Hygiene analysis error: {0}")]
    Hygiene(#[from] zeke_hygiene::Error),

    #[error("URI parsing error: {0}")]
    Uri(#[from] url::ParseError),

    #[error("File system watch error: {0}")]
    Notify(#[from] notify::Error),

    #[error("Workspace error: {0}")]
    Workspace(String),

    #[error("Analysis error: {0}")]
    Analysis(String),

    #[error("LSP protocol error: {0}")]
    Protocol(String),
}

/// Result type alias for LSP operations
pub type Result<T> = std::result::Result<T, Error>;