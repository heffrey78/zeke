//! Test utilities for the Zeke system
//!
//! This crate provides comprehensive testing utilities including:
//! - Property-based test generators (proptest strategies)
//! - Mock implementations for external dependencies
//! - Test isolation utilities
//! - Common test data builders
//! - Assertion helpers

pub mod builders;
pub mod generators;
pub mod mocks;
pub mod isolation;
pub mod assertions;

pub use builders::*;
pub use generators::*;
pub use mocks::*;
pub use isolation::*;
pub use assertions::*;

// Re-export commonly used testing utilities
pub use proptest;
pub use mockall;
pub use tokio_test;
pub use tempfile;
pub use serial_test;