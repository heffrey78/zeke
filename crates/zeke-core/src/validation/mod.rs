//! Comprehensive validation framework for Zeke
//! 
//! Provides composable validators with derive macro support and
//! seamless integration with Zeke's error handling system.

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
pub fn validate<T>(value: T) -> ValidationChain<T> {
    ValidationChain::new(value)
}