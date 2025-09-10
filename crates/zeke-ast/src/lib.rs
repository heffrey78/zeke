//! # Zeke AST
//!
//! AST parsing and analysis using Tree-sitter for multiple programming languages.
//!
//! This crate provides language-agnostic AST parsing capabilities, anchor token management,
//! and code structure analysis that forms the foundation for Zeke's understanding of codebases.
//!
//! # Quick Start
//!
//! ```rust
//! use zeke_ast::{ParserFactory, LanguageParser, ParseConfig};
//!
//! // Create a Rust parser
//! let mut parser = ParserFactory::create_parser(LanguageParser::Rust)?;
//!
//! // Parse some Rust code
//! let config = ParseConfig::default();
//! let result = parser.parse("fn hello() { println!(\"Hello, world!\"); }", &config);
//!
//! assert!(result.is_success());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Performance
//!
//! All parsers are designed to meet Zeke's <50ms performance target:
//! - Incremental parsing for real-time updates
//! - Memory-efficient Tree-sitter integration
//! - Parallel parsing capabilities where supported
//!
//! # Language Support
//!
//! - **Rust**: Full support via `tree-sitter-rust`
//! - **TypeScript**: Full support via `tree-sitter-typescript` 
//! - **JavaScript**: Full support via `tree-sitter-javascript`
//! - **Python**: Full support via `tree-sitter-python`

// Testing if ALL anchor modules can be re-enabled
pub mod anchor;
pub mod anchor_token;
pub mod anchor_token_generator;
pub mod anchor_token_manager;
pub mod anchor_token_validator;
pub mod cache;
pub mod language;
pub mod parser;
pub mod parsers;

pub use zeke_core::{Error, Result};

// Re-export core parser types and traits
pub use parser::{
    Parser, AstNode, ParseResult, ParseError, ParseConfig, ParseMetrics,
    LanguageParser, ParserFactory, AstTraversal, ParserCapabilities,
    ErrorSeverity,
};

// Re-export anchor token system
pub use anchor_token_manager::AnchorTokenManager;
pub use anchor_token_validator::ValidationSeverity;

// Re-export cache system
pub use cache::{AstCache, CacheConfig, CacheStats, CacheWarmer};

// Re-export core types
pub use zeke_core::types::SourceLocation;

#[cfg(test)]
mod tests {
    #[test]
    fn test_placeholder() {
        // Placeholder test to ensure crate compiles
        assert_eq!(2 + 2, 4);
    }
}