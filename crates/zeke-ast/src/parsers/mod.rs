//! Language-specific parser implementations
//!
//! This module contains Tree-sitter based parser implementations for each
//! supported language. All parsers implement the `Parser` trait and provide
//! consistent interfaces for AST parsing and analysis.

#[cfg(feature = "rust")]
pub mod rust;

#[cfg(feature = "typescript")]
pub mod typescript;

#[cfg(feature = "javascript")]
pub mod javascript;

#[cfg(feature = "python")]
pub mod python;

/// Common utilities shared across parser implementations
pub mod common;

// Re-export parsers when features are enabled
#[cfg(feature = "rust")]
pub use rust::RustParser;

#[cfg(feature = "typescript")]
pub use typescript::TypeScriptParser;

#[cfg(feature = "javascript")]
pub use javascript::JavaScriptParser;

#[cfg(feature = "python")]
pub use python::PythonParser;