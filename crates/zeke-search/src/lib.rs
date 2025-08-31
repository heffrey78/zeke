//! # Zeke Search
//!
//! Hybrid semantic and structural search using vector embeddings and GraphQL relationships.
//!
//! This crate implements the capability index system that combines semantic similarity search
//! with structural relationship analysis to enable intelligent code reuse and discovery.

pub mod capability;
pub mod embedding;
pub mod index;
pub mod similarity;

pub use zeke_core::{Error, Result};

#[cfg(test)]
mod tests {
    #[test]
    fn test_placeholder() {
        // Placeholder test to ensure crate compiles
        assert_eq!(2 + 2, 4);
    }
}