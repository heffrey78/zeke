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
    
    #[error("Validation failed: {details}")]
    Validation { 
        details: String,
        field_path: Option<String>,
    },
    
    #[error("Invalid ID format: {id} (expected: {expected_format})")]
    InvalidId { 
        id: String, 
        expected_format: String 
    },
    
    #[error("Pagination error: {message}")]
    Pagination { message: String },
    
    #[error("Code hygiene violation: {rule} - {details}")]
    HygieneViolation {
        rule: String,
        details: String,
        severity: String, // Will be enum once hygiene types are defined
        violations: Option<String>, // Will be proper violations once defined
    },
    
    #[error("Parser initialization failed for {language}: {reason}")]
    ParserInitialization {
        language: String,
        reason: String,
    },
    
    #[error("Unsupported language: {language} ({reason})")]
    UnsupportedLanguage {
        language: String,
        reason: String,
    },
    
    #[error("Parse error: {message}")]
    ParseError {
        message: String,
        location: Option<crate::types::SourceLocation>,
    },
    
    #[error("Cache error: {message}")]
    CacheError {
        message: String,
    },
    
    #[error("IO error: {message}")]
    IoError {
        message: String,
        path: Option<std::path::PathBuf>,
    },
    
    #[error("Other error: {0}")]
    Other(#[from] anyhow::Error),
}

/// Result type alias for Zeke operations
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Create a validation error with field path context
    pub fn validation_with_path<S: Into<String>>(details: S, field_path: Option<S>) -> Self {
        Error::Validation {
            details: details.into(),
            field_path: field_path.map(|p| p.into()),
        }
    }
    
    /// Create an invalid ID error
    pub fn invalid_id<S: Into<String>>(id: S, expected_format: S) -> Self {
        Error::InvalidId {
            id: id.into(),
            expected_format: expected_format.into(),
        }
    }
    
    /// Create a pagination error
    pub fn pagination<S: Into<String>>(message: S) -> Self {
        Error::Pagination {
            message: message.into(),
        }
    }
    
    /// Check if this error is a validation error
    pub fn is_validation(&self) -> bool {
        matches!(self, Error::Validation { .. })
    }
    
    /// Check if this error is an invalid ID error
    pub fn is_invalid_id(&self) -> bool {
        matches!(self, Error::InvalidId { .. })
    }
    
    /// Check if this error is a pagination error
    pub fn is_pagination(&self) -> bool {
        matches!(self, Error::Pagination { .. })
    }
    
    /// Get the field path for validation errors
    pub fn validation_field_path(&self) -> Option<&str> {
        match self {
            Error::Validation { field_path, .. } => field_path.as_deref(),
            _ => None,
        }
    }
}

/// Enhanced Result type with additional context methods
pub trait ResultExt<T> {
    /// Add context to an error
    fn with_context<F>(self, f: F) -> Result<T>
    where
        F: FnOnce() -> String;
    
    /// Add validation context with field path
    fn with_validation_context<S: Into<String>>(self, field_path: S) -> Result<T>;
    
    /// Convert to a validation error with details
    fn as_validation_error<S: Into<String>>(self, details: S) -> Result<T>;
}

impl<T> ResultExt<T> for Result<T> {
    fn with_context<F>(self, f: F) -> Result<T>
    where
        F: FnOnce() -> String,
    {
        self.map_err(|e| Error::System { 
            message: format!("{}: {}", f(), e) 
        })
    }
    
    fn with_validation_context<S: Into<String>>(self, field_path: S) -> Result<T> {
        self.map_err(|e| Error::validation_with_path(e.to_string(), Some(field_path.into())))
    }
    
    fn as_validation_error<S: Into<String>>(self, details: S) -> Result<T> {
        self.map_err(|_| Error::validation_with_path(details.into(), None::<String>))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_validation_error_creation() {
        let error = Error::validation_with_path("Email is invalid", Some("user.email"));
        
        match &error {
            Error::Validation { details, field_path } => {
                assert_eq!(details, "Email is invalid");
                assert_eq!(field_path.as_deref(), Some("user.email"));
            }
            _ => panic!("Expected validation error"),
        }
        
        assert!(error.is_validation());
        assert!(!error.is_invalid_id());
        assert!(!error.is_pagination());
        assert_eq!(error.validation_field_path(), Some("user.email"));
    }
    
    #[test]
    fn test_validation_error_without_path() {
        let error = Error::validation_with_path("Invalid data", None::<&str>);
        
        match &error {
            Error::Validation { details, field_path } => {
                assert_eq!(details, "Invalid data");
                assert!(field_path.is_none());
            }
            _ => panic!("Expected validation error"),
        }
        
        assert!(error.is_validation());
        assert_eq!(error.validation_field_path(), None);
    }
    
    #[test]
    fn test_invalid_id_error() {
        let error = Error::invalid_id("abc123", "UUID format");
        
        match &error {
            Error::InvalidId { id, expected_format } => {
                assert_eq!(id, "abc123");
                assert_eq!(expected_format, "UUID format");
            }
            _ => panic!("Expected invalid ID error"),
        }
        
        assert!(error.is_invalid_id());
        assert!(!error.is_validation());
        assert!(!error.is_pagination());
    }
    
    #[test]
    fn test_pagination_error() {
        let error = Error::pagination("Page size too large");
        
        match &error {
            Error::Pagination { message } => {
                assert_eq!(message, "Page size too large");
            }
            _ => panic!("Expected pagination error"),
        }
        
        assert!(error.is_pagination());
        assert!(!error.is_validation());
        assert!(!error.is_invalid_id());
    }
    
    #[test]
    fn test_result_ext_with_context() {
        let result: Result<i32> = Err(Error::Parse { 
            message: "Invalid number".to_string() 
        });
        
        let with_context = result.with_context(|| "Processing user input".to_string());
        
        match with_context.unwrap_err() {
            Error::System { message } => {
                assert!(message.contains("Processing user input"));
                assert!(message.contains("Invalid number"));
            }
            _ => panic!("Expected system error with context"),
        }
    }
    
    #[test]
    fn test_result_ext_with_validation_context() {
        let result: Result<String> = Err(Error::Parse { 
            message: "Bad format".to_string() 
        });
        
        let with_validation = result.with_validation_context("user.profile.name");
        
        match with_validation.unwrap_err() {
            Error::Validation { details, field_path } => {
                assert!(details.contains("Bad format"));
                assert_eq!(field_path.as_deref(), Some("user.profile.name"));
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_result_ext_as_validation_error() {
        let result: Result<bool> = Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound, 
            "File not found"
        )));
        
        let as_validation = result.as_validation_error("Configuration file is required");
        
        match as_validation.unwrap_err() {
            Error::Validation { details, field_path } => {
                assert_eq!(details, "Configuration file is required");
                assert!(field_path.is_none());
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_error_display_formatting() {
        let validation_error = Error::validation_with_path("Email format invalid", Some("email"));
        assert_eq!(validation_error.to_string(), "Validation failed: Email format invalid");
        
        let id_error = Error::invalid_id("abc", "UUID v4");
        assert_eq!(id_error.to_string(), "Invalid ID format: abc (expected: UUID v4)");
        
        let pagination_error = Error::pagination("Limit exceeds maximum");
        assert_eq!(pagination_error.to_string(), "Pagination error: Limit exceeds maximum");
    }
    
    #[test]
    fn test_error_type_checks() {
        let errors = vec![
            Error::validation_with_path("test", None::<&str>),
            Error::invalid_id("test", "format"),
            Error::pagination("test"),
            Error::Parse { message: "test".to_string() },
        ];
        
        assert!(errors[0].is_validation());
        assert!(errors[1].is_invalid_id());
        assert!(errors[2].is_pagination());
        assert!(!errors[3].is_validation());
        assert!(!errors[3].is_invalid_id());
        assert!(!errors[3].is_pagination());
    }
}