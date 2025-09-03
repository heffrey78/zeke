//! AST parsing functionality.

use crate::language::Language;

/// AST parser using Tree-sitter
pub struct Parser {
    #[allow(dead_code)]
    language: Language,
}