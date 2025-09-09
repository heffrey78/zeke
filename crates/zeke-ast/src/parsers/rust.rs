//! Rust language parser using tree-sitter-rust

use crate::{
    Parser, AstNode, ParseResult, ParseError, ParseConfig, LanguageParser,
    ParserCapabilities, parsers::common::TreeSitterParserBase,
    Result,
};
use tree_sitter::Tree;

/// Rust parser implementation using tree-sitter-rust
#[derive(Debug)]
pub struct RustParser {
    base: TreeSitterParserBase,
}

impl RustParser {
    /// Create a new Rust parser
    pub fn new() -> Result<Self> {
        let mut parser = tree_sitter::Parser::new();
        
        // Set the language to Rust
        #[cfg(feature = "rust")]
        {
            extern "C" { 
                fn tree_sitter_rust() -> tree_sitter::Language; 
            }
            
            unsafe {
                parser.set_language(tree_sitter_rust())
                    .map_err(|e| crate::Error::ParserInitialization {
                        language: "Rust".to_string(),
                        reason: format!("Failed to set Tree-sitter language: {}", e),
                    })?;
            }
        }
        
        Ok(Self {
            base: TreeSitterParserBase { parser },
        })
    }
}

impl Parser for RustParser {
    fn parse(&mut self, source: &str, config: &ParseConfig) -> ParseResult<AstNode> {
        self.base.parse_with_timeout(source, None, config)
    }
    
    fn parse_incremental(
        &mut self,
        source: &str,
        old_tree: Option<&Tree>,
        config: &ParseConfig,
    ) -> ParseResult<AstNode> {
        self.base.parse_with_timeout(source, old_tree, config)
    }
    
    fn language(&self) -> LanguageParser {
        LanguageParser::Rust
    }
    
    fn validate_syntax(&mut self, source: &str) -> Vec<ParseError> {
        self.base.validate_syntax_only(source)
    }
    
    fn capabilities(&self) -> ParserCapabilities {
        ParserCapabilities {
            incremental_parsing: true,
            error_recovery: true,
            max_file_size: 50 * 1024 * 1024, // 50MB - Rust files can be large
            query_support: vec![
                "function_item".to_string(),
                "impl_item".to_string(),
                "struct_item".to_string(),
                "enum_item".to_string(),
                "trait_item".to_string(),
                "mod_item".to_string(),
                "const_item".to_string(),
                "static_item".to_string(),
                "type_item".to_string(),
                "macro_definition".to_string(),
            ],
            version: "0.20.0".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rust_parser_creation() {
        let parser = RustParser::new();
        assert!(parser.is_ok());
        
        if let Ok(parser) = parser {
            assert_eq!(parser.language(), LanguageParser::Rust);
        }
    }

    #[test]
    #[cfg(feature = "rust")]
    fn test_rust_parser_simple_function() {
        let mut parser = RustParser::new().unwrap();
        let config = ParseConfig::default();
        
        let source = r#"
fn hello_world() {
    println!("Hello, world!");
}
        "#.trim();
        
        let result = parser.parse(source, &config);
        assert!(result.is_success());
        
        if let Some(ast) = result.result {
            // Should find function items
            let functions = ast.find_nodes_by_type("function_item");
            assert!(!functions.is_empty());
        }
    }

    #[test]
    #[cfg(feature = "rust")]
    fn test_rust_parser_syntax_validation() {
        let mut parser = RustParser::new().unwrap();
        
        // Valid Rust code
        let valid_source = "fn test() {}";
        let errors = parser.validate_syntax(valid_source);
        assert!(errors.is_empty());
        
        // Invalid Rust code
        let invalid_source = "fn test( {"; // Missing closing parenthesis
        let errors = parser.validate_syntax(invalid_source);
        assert!(!errors.is_empty());
    }
}