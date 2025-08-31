//! # Zeke Schema
//!
//! GraphQL schema engine for documentation authority and code generation.
//!
//! This crate implements the GraphQL schema registry that serves as the authoritative
//! source of truth for code structure, enabling bidirectional sync between documentation
//! and code implementations.

pub mod registry;
pub mod resolver;
pub mod types;

pub use zeke_core::{Error, Result};

#[cfg(test)]
mod tests {
    #[test]
    fn test_placeholder() {
        // Placeholder test to ensure crate compiles
        assert_eq!(2 + 2, 4);
    }
}