//! Error collection and reporting for validation

use crate::error::Error;
use validator::ValidationErrors;

/// Converter for ValidationErrors to Zeke Error types
pub struct ValidationErrorConverter;

impl ValidationErrorConverter {
    /// Convert validator::ValidationErrors to zeke_core::Error::Validation
    pub fn convert(errors: ValidationErrors) -> Error {
        let details = super::traits::format_validation_errors(&errors);
        Error::Validation {
            details,
            field_path: None,
        }
    }
    
    /// Convert with a specific field path context
    pub fn convert_with_path(errors: ValidationErrors, field_path: String) -> Error {
        let details = super::traits::format_validation_errors(&errors);
        Error::Validation {
            details,
            field_path: Some(field_path),
        }
    }
}

impl From<ValidationErrors> for Error {
    fn from(errors: ValidationErrors) -> Self {
        ValidationErrorConverter::convert(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use validator::ValidationError;
    
    #[test]
    fn test_validation_error_converter() {
        let mut errors = ValidationErrors::new();
        errors.add("name", ValidationError::new("length"));
        errors.add("email", ValidationError::new("email"));
        
        let zeke_error = ValidationErrorConverter::convert(errors);
        
        match zeke_error {
            Error::Validation { details, field_path } => {
                assert!(details.contains("name"));
                assert!(details.contains("email"));
                assert!(field_path.is_none());
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_validation_error_converter_with_path() {
        let mut errors = ValidationErrors::new();
        errors.add("name", ValidationError::new("length"));
        
        let zeke_error = ValidationErrorConverter::convert_with_path(
            errors, 
            "user.profile".to_string()
        );
        
        match zeke_error {
            Error::Validation { details, field_path } => {
                assert!(details.contains("name"));
                assert_eq!(field_path.as_deref(), Some("user.profile"));
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_validation_errors_from_trait() {
        let mut errors = ValidationErrors::new();
        errors.add("test", ValidationError::new("test_error"));
        
        let zeke_error: Error = errors.into();
        
        match zeke_error {
            Error::Validation { details, field_path } => {
                assert!(details.contains("test"));
                assert!(field_path.is_none());
            }
            _ => panic!("Expected validation error"),
        }
    }
}