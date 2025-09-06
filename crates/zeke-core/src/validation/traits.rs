//! Core validation traits and interfaces

use crate::error::{Error, Result};
use validator::ValidationErrors;

/// Extension trait for adding validation context to results
/// 
/// This trait provides convenient methods to convert `validator` crate results
/// into Zeke's error system, enabling seamless integration with the framework.
/// 
/// # Examples
/// 
/// ```rust
/// use validator::Validate;
/// use zeke_core::validation::ValidateExt;
/// 
/// #[derive(Validate)]
/// struct User {
///     #[validate(length(min = 1))]
///     name: String,
/// }
/// 
/// let user = User { name: "".to_string() };
/// 
/// // Convert validation errors to Zeke errors
/// let result = user.validate().validate_with_zeke_errors();
/// assert!(result.is_err());
/// ```
pub trait ValidateExt<T> {
    /// Validate a value and convert validation errors to Zeke errors
    /// 
    /// Converts `ValidationErrors` from the `validator` crate into Zeke's
    /// `Error::Validation` type for consistent error handling.
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use validator::Validate;
    /// use zeke_core::validation::ValidateExt;
    /// 
    /// #[derive(Validate)]
    /// struct Data {
    ///     #[validate(length(min = 5))]
    ///     value: String,
    /// }
    /// 
    /// let data = Data { value: "hi".to_string() };
    /// let result = data.validate().validate_with_zeke_errors();
    /// 
    /// match result {
    ///     Err(zeke_core::error::Error::Validation { details, field_path }) => {
    ///         assert!(details.contains("value"));
    ///         assert!(field_path.is_none());
    ///     }
    ///     _ => panic!("Expected validation error"),
    /// }
    /// ```
    fn validate_with_zeke_errors(self) -> Result<T>;
    
    /// Validate with a specific field context path
    /// 
    /// Similar to `validate_with_zeke_errors` but includes a field path context
    /// for nested validation scenarios.
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use validator::Validate;
    /// use zeke_core::validation::ValidateExt;
    /// 
    /// #[derive(Validate)]
    /// struct Profile {
    ///     #[validate(length(min = 1))]
    ///     bio: String,
    /// }
    /// 
    /// let profile = Profile { bio: "".to_string() };
    /// let result = profile.validate().validate_with_field_context("user.profile");
    /// 
    /// match result {
    ///     Err(zeke_core::error::Error::Validation { field_path, .. }) => {
    ///         assert_eq!(field_path.as_deref(), Some("user.profile"));
    ///     }
    ///     _ => panic!("Expected validation error with field path"),
    /// }
    /// ```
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
/// 
/// This trait defines the interface for all Zeke validators, providing a
/// consistent API for validation operations throughout the framework.
/// 
/// # Examples
/// 
/// ```rust
/// use zeke_core::validation::{ZekeValidator, Error, Result};
/// 
/// struct NotEmptyValidator;
/// 
/// impl ZekeValidator<str> for NotEmptyValidator {
///     fn validate(&self, value: &str) -> Result<()> {
///         if value.is_empty() {
///             Err(Error::Validation {
///                 details: "Value cannot be empty".to_string(),
///                 field_path: None,
///             })
///         } else {
///             Ok(())
///         }
///     }
///     
///     fn name(&self) -> &'static str {
///         "not_empty"
///     }
/// }
/// 
/// let validator = NotEmptyValidator;
/// assert!(validator.validate("hello").is_ok());
/// assert!(validator.validate("").is_err());
/// ```
pub trait ZekeValidator<T: ?Sized> {
    /// Validate a value and return a Zeke Result
    /// 
    /// Performs validation on the given value and returns `Ok(())` if valid,
    /// or an appropriate `Error::Validation` if invalid.
    /// 
    /// # Arguments
    /// 
    /// * `value` - The value to validate
    /// 
    /// # Returns
    /// 
    /// * `Ok(())` - Validation passed
    /// * `Err(Error::Validation { .. })` - Validation failed with details
    fn validate(&self, value: &T) -> Result<()>;
    
    /// Get the validator name for error reporting
    /// 
    /// Returns a static string identifier for this validator type,
    /// used in error messages and debugging output.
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