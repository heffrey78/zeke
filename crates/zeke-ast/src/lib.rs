//! # Zeke AST
//!
//! AST parsing and analysis using Tree-sitter for multiple programming languages.
//!
//! This crate provides language-agnostic AST parsing capabilities, anchor token management,
//! and code structure analysis that forms the foundation for Zeke's understanding of codebases.

pub mod anchor;
pub mod anchor_token;
pub mod anchor_token_generator;
pub mod anchor_token_manager;
pub mod anchor_token_validator;
pub mod language;
pub mod parser;

pub use zeke_core::{Error, Result};

#[cfg(test)]
mod tests {
    #[test]
    fn test_placeholder() {
        // Placeholder test to ensure crate compiles
        assert_eq!(2 + 2, 4);
    }
}