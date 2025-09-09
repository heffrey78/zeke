//! JavaScript language parser using tree-sitter-javascript

use crate::{
    Parser, AstNode, ParseResult, ParseError, ParseConfig, LanguageParser,
    ParserCapabilities, parsers::common::TreeSitterParserBase,
    Result,
};
use tree_sitter::Tree;

/// JavaScript parser implementation using tree-sitter-javascript
#[derive(Debug)]
pub struct JavaScriptParser {
    base: TreeSitterParserBase,
}

impl JavaScriptParser {
    /// Create a new JavaScript parser
    pub fn new() -> Result<Self> {
        let mut parser = tree_sitter::Parser::new();
        
        // Set the language to JavaScript
        #[cfg(feature = "javascript")]
        {
            extern "C" { 
                fn tree_sitter_javascript() -> tree_sitter::Language; 
            }
            
            unsafe {
                parser.set_language(tree_sitter_javascript())
                    .map_err(|e| crate::Error::ParserInitialization {
                        language: "JavaScript".to_string(),
                        reason: format!("Failed to set Tree-sitter language: {}", e),
                    })?;
            }
        }
        
        Ok(Self {
            base: TreeSitterParserBase { parser },
        })
    }
}

impl Parser for JavaScriptParser {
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
        LanguageParser::JavaScript
    }
    
    fn validate_syntax(&mut self, source: &str) -> Vec<ParseError> {
        self.base.validate_syntax_only(source)
    }
    
    fn capabilities(&self) -> ParserCapabilities {
        ParserCapabilities {
            incremental_parsing: true,
            error_recovery: true,
            max_file_size: 15 * 1024 * 1024, // 15MB
            query_support: vec![
                "function_declaration".to_string(),
                "method_definition".to_string(),
                "class_declaration".to_string(),
                "arrow_function".to_string(),
                "function_expression".to_string(),
                "variable_declaration".to_string(),
                "import_statement".to_string(),
                "export_statement".to_string(),
                "object_expression".to_string(),
                "array_expression".to_string(),
            ],
            version: "0.20.0".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_javascript_parser_creation() {
        let parser = JavaScriptParser::new();
        assert!(parser.is_ok());
        
        if let Ok(parser) = parser {
            assert_eq!(parser.language(), LanguageParser::JavaScript);
        }
    }

    #[test]
    #[cfg(feature = "javascript")]
    fn test_javascript_parser_simple_function() {
        let mut parser = JavaScriptParser::new().unwrap();
        let config = ParseConfig::default();
        
        let source = r#"
function greet(name) {
    return `Hello, ${name}!`;
}
        "#.trim();
        
        let result = parser.parse(source, &config);
        assert!(result.is_success());
    }
}