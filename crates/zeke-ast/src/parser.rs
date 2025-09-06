//! AST parsing functionality.

use crate::{Result, language::Language};

/// AST parser using Tree-sitter
pub struct Parser {
    #[allow(dead_code)]
    language: Language,
}

impl Parser {
    /// Create a new parser for the specified language
    /// 
    /// Note: This is currently a minimal implementation. Full Tree-sitter
    /// integration will be added as the AST infrastructure develops.
    pub fn new(language: Language) -> Result<Self> {
        Ok(Self { language })
    }

    /// Get the language this parser is configured for
    pub fn language(&self) -> &Language {
        &self.language
    }
}