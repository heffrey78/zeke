//! AST parsing functionality.

use crate::language::Language;

/// AST parser using Tree-sitter
pub struct Parser {
    language: Language,
}