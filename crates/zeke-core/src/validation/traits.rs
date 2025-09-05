//! Core validation traits and interfaces

use crate::error::{Error, Result};
use validator::{ValidationError, ValidationErrors};

/// Extension trait for adding validation context to results
pub trait ValidateExt<T> {
    /// Validate a value and convert validation errors to Zeke errors
    fn validate_with_zeke_errors(self) -> Result<T>;
    
    /// Validate with a specific field context path
    fn validate_with_field_context(self, field_path: &str) -> Result<T>;
}

impl<T> ValidateExt<T> for std::result::Result<T, ValidationErrors> {
    fn validate_with_zeke_errors(self) -> Result<T> {
        self.map_err(|errors| {
            let details = format_validation_errors(&errors);
            Error::Validation {
                details,
                field_path: None,
            }
        })
    }
    
    fn validate_with_field_context(self, field_path: &str) -> Result<T> {
        self.map_err(|errors| {
            let details = format_validation_errors(&errors);
            Error::Validation {
                details,
                field_path: Some(field_path.to_string()),
            }
        })
    }
}

/// Core trait for Zeke validators
pub trait ZekeValidator<T> {
    /// Validate a value and return a Zeke Result
    fn validate(&self, value: &T) -> Result<()>;
    
    /// Get the validator name for error reporting
    fn name(&self) -> &'static str;
}

/// Helper function to format validation errors into a readable string
pub fn format_validation_errors(errors: &ValidationErrors) -> String {
    let mut error_messages = Vec::new();
    
    for (field, field_errors) in errors.field_errors() {
        for error in field_errors {
            let message = match &error.message {
                Some(msg) => msg.to_string(),
                None => format!("Invalid value for field '{}'", field),
            };
            error_messages.push(format!("{}: {}", field, message));
        }
    }
    
    if error_messages.is_empty() {
        "Validation failed".to_string()
    } else {
        error_messages.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use validator::{Validate, ValidationError};
    
    #[derive(Validate)]
    struct TestStruct {
        #[validate(length(min = 1, max = 10))]
        name: String,
        #[validate(range(min = 0, max = 100))]
        age: i32,
    }
    
    #[test]
    fn test_validate_ext_success() {
        let test = TestStruct {
            name: "Alice".to_string(),
            age: 25,
        };
        
        let result = test.validate().validate_with_zeke_errors();
        assert!(result.is_ok());
    }
    
    #[test]
    fn test_validate_ext_with_errors() {
        let test = TestStruct {
            name: "".to_string(), // Invalid: too short
            age: 150, // Invalid: too large
        };
        
        let result = test.validate().validate_with_zeke_errors();
        assert!(result.is_err());
        
        match result.unwrap_err() {
            Error::Validation { details, field_path } => {
                assert!(details.contains("name"));
                assert!(details.contains("age"));
                assert!(field_path.is_none());
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_validate_ext_with_field_context() {
        let test = TestStruct {
            name: "".to_string(),
            age: 25,
        };
        
        let result = test.validate().validate_with_field_context("user.profile");
        assert!(result.is_err());
        
        match result.unwrap_err() {
            Error::Validation { details, field_path } => {
                assert!(details.contains("name"));
                assert_eq!(field_path.as_deref(), Some("user.profile"));
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_format_validation_errors() {
        let mut errors = ValidationErrors::new();
        errors.add("name", ValidationError::new("length"));
        errors.add("age", ValidationError::new("range"));
        
        let formatted = format_validation_errors(&errors);
        assert!(formatted.contains("name"));
        assert!(formatted.contains("age"));
    }
}