//! Basic tests for parser types and functionality
//!
//! Tests core parser types without Tree-sitter dependencies

use zeke_ast::*;

#[test]
fn test_parse_config_creation() {
    let config = ParseConfig {
        timeout_ms: 100,
        incremental: true,
        max_depth: 500,
        error_recovery: false,
    };
    
    assert_eq!(config.timeout_ms, 100);
    assert!(config.incremental);
    assert_eq!(config.max_depth, 500);
    assert!(!config.error_recovery);
}

#[test]
fn test_ast_node_basic_operations() {
    let location = SourceLocation::new(5, 10, 50, 15);
    let node = AstNode::new("test_node", "test content", location.clone());
    
    assert_eq!(node.node_type, "test_node");
    assert_eq!(node.text, "test content");
    assert_eq!(node.location.line, 5);
    assert_eq!(node.location.column, 10);
    assert_eq!(node.location.offset, 50);
    assert_eq!(node.location.length, 15);
}

#[test]
fn test_language_parser_extensions() {
    assert_eq!(LanguageParser::Rust.file_extensions(), &["rs"]);
    assert_eq!(LanguageParser::TypeScript.file_extensions(), &["ts", "tsx"]);
    assert_eq!(LanguageParser::JavaScript.file_extensions(), &["js", "jsx", "mjs"]);
    assert_eq!(LanguageParser::Python.file_extensions(), &["py", "pyi"]);
}

#[test]
fn test_parser_factory_detection() {
    assert_eq!(ParserFactory::detect_language("main.rs"), Some(LanguageParser::Rust));
    assert_eq!(ParserFactory::detect_language("index.ts"), Some(LanguageParser::TypeScript));
    assert_eq!(ParserFactory::detect_language("app.js"), Some(LanguageParser::JavaScript));
    assert_eq!(ParserFactory::detect_language("script.py"), Some(LanguageParser::Python));
    assert_eq!(ParserFactory::detect_language("readme.txt"), None);
}