//! # Zeke Core
//!
//! Core types, traits, and utilities for the Zeke documentation-first development system.
//!
//! This crate provides the foundational abstractions that all other Zeke components build upon,
//! including component definitions, requirement types, and common error handling.

pub mod component;
pub mod error;
pub mod health;
pub mod http_server;
pub mod logging;
pub mod logging_config;
pub mod metrics;
pub mod middleware;
pub mod requirement;
pub mod tracing;
pub mod types;
pub mod validation;

pub use error::{Error, Result, ResultExt};

// Re-export validation framework
pub use validation::{validate, ValidationChain, ValidateExt, ZekeValidator};

/// Version information for the Zeke system
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_exists() {
        assert!(!VERSION.is_empty());
    }
}