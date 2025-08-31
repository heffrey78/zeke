//! Error handling for the Zeke system.

use thiserror::Error;

/// Main error type for Zeke operations
#[derive(Error, Debug)]
pub enum Error {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    
    #[error("Invalid component: {message}")]
    InvalidComponent { message: String },
    
    #[error("Invalid requirement: {message}")]
    InvalidRequirement { message: String },
    
    #[error("Parse error: {message}")]
    Parse { message: String },
    
    #[error("System error: {message}")]
    System { message: String },
}

/// Result type alias for Zeke operations
pub type Result<T> = std::result::Result<T, Error>;