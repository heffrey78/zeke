//! Comprehensive validation framework for Zeke
//! 
//! Provides composable validators with derive macro support and
//! seamless integration with Zeke's error handling system.
//! 
//! # Quick Start
//! 
//! ```rust
//! use zeke_core::validation::validate;
//! 
//! // Basic validation chain
//! let result = validate("hello@example.com".to_string())
//!     .email()
//!     .length_range(1, 100)
//!     .validate();
//! 
//! assert!(result.is_ok());
//! ```
//! 
//! # Struct Validation
//! 
//! ```rust
//! use validator::Validate;
//! use zeke_core::validation::ValidateExt;
//! 
//! #[derive(Validate)]
//! struct User {
//!     #[validate(length(min = 1, max = 50))]
//!     name: String,
//!     #[validate(email)]
//!     email: String,
//! }
//! 
//! let user = User {
//!     name: "Alice".to_string(),
//!     email: "alice@example.com".to_string(),
//! };
//! 
//! let result = user.validate().validate_with_zeke_errors();
//! assert!(result.is_ok());
//! ```
//! 
//! # Custom Validators
//! 
//! ```rust
//! use zeke_core::validation::{CustomValidator, Error, Result};
//! 
//! struct MinLengthValidator {
//!     min_length: usize,
//! }
//! 
//! impl CustomValidator<str> for MinLengthValidator {
//!     fn validate(&self, value: &str) -> Result<()> {
//!         if value.len() >= self.min_length {
//!             Ok(())
//!         } else {
//!             Err(Error::Validation {
//!                 details: format!("String too short: {} < {}", 
//!                                value.len(), self.min_length),
//!                 field_path: None,
//!             })
//!         }
//!     }
//!     
//!     fn name(&self) -> &'static str {
//!         "min_length"
//!     }
//! }
//! 
//! let validator = MinLengthValidator { min_length: 5 };
//! let result = validator.validate("hello world");
//! assert!(result.is_ok());
//! ```

pub mod traits;
pub mod builders;
pub mod validators;
pub mod custom;
pub mod errors;

// Re-export key types from validator crate
pub use validator::{Validate, ValidationError, ValidationErrors};

// Re-export Zeke error types for convenience
pub use crate::error::{Error, Result, ResultExt};

// Re-export main types from submodules
pub use builders::{ValidationChain, CompositionMode, convenience};
pub use traits::{ValidateExt, ZekeValidator};
pub use errors::ValidationErrorConverter;
pub use custom::{
    CustomValidator, AsyncValidator, CrossFieldValidator, ValidatorFactory,
    ValidationContext, ConditionalValidator, ValidatorRegistry,
};

// Re-export all validator types
pub use validators::{
    LengthValidator,
    EmailValidator,
    RegexValidator,
    NumericRangeValidator,
    ComponentIdValidator,
    RequirementIdValidator,
    SemanticVersionValidator,
    FilePathValidator,
};

/// Convenience function to start validation chain
/// 
/// Creates a new `ValidationChain` for the given value, allowing you to chain
/// multiple validation rules using a fluent API.
/// 
/// # Examples
/// 
/// ```rust
/// use zeke_core::validation::validate;
/// 
/// // Validate email format and length
/// let result = validate("user@example.com".to_string())
///     .email()
///     .length_range(5, 100)
///     .validate();
/// 
/// assert!(result.is_ok());
/// ```
/// 
/// ```rust
/// use zeke_core::validation::{validate, CompositionMode};
/// 
/// // Use OR composition for alternative validation rules  
/// let result = validate("admin".to_string())
///     .email()  // Will fail
///     .length_range(3, 20)  // Will pass
///     .validate_with_mode(CompositionMode::Or);
/// 
/// assert!(result.is_ok()); // Passes because OR composition allows one success
/// ```
pub fn validate<T>(value: T) -> ValidationChain<T> {
    ValidationChain::new(value)
}