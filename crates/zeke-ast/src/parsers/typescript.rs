//! TypeScript language parser using tree-sitter-typescript

use crate::{
    Parser, AstNode, ParseResult, ParseError, ParseConfig, LanguageParser,
    ParserCapabilities, parsers::common::TreeSitterParserBase,
    Result,
};
use tree_sitter::Tree;

/// TypeScript parser implementation using tree-sitter-typescript
#[derive(Debug)]
pub struct TypeScriptParser {
    base: TreeSitterParserBase,
}

impl TypeScriptParser {
    /// Create a new TypeScript parser
    pub fn new() -> Result<Self> {
        let mut parser = tree_sitter::Parser::new();
        
        // Set the language to TypeScript
        #[cfg(feature = "typescript")]
        {
            extern "C" { 
                fn tree_sitter_typescript() -> tree_sitter::Language; 
            }
            
            unsafe {
                parser.set_language(tree_sitter_typescript())
                    .map_err(|e| crate::Error::ParserInitialization {
                        language: "TypeScript".to_string(),
                        reason: format!("Failed to set Tree-sitter language: {}", e),
                    })?;
            }
        }
        
        Ok(Self {
            base: TreeSitterParserBase { parser },
        })
    }
}

impl Parser for TypeScriptParser {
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
        LanguageParser::TypeScript
    }
    
    fn validate_syntax(&mut self, source: &str) -> Vec<ParseError> {
        self.base.validate_syntax_only(source)
    }
    
    fn capabilities(&self) -> ParserCapabilities {
        ParserCapabilities {
            incremental_parsing: true,
            error_recovery: true,
            max_file_size: 20 * 1024 * 1024, // 20MB
            query_support: vec![
                "function_declaration".to_string(),
                "method_definition".to_string(),
                "class_declaration".to_string(),
                "interface_declaration".to_string(),
                "type_alias_declaration".to_string(),
                "enum_declaration".to_string(),
                "module_declaration".to_string(),
                "import_statement".to_string(),
                "export_statement".to_string(),
                "variable_declaration".to_string(),
            ],
            version: "0.20.0".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_typescript_parser_creation() {
        let parser = TypeScriptParser::new();
        assert!(parser.is_ok());
        
        if let Ok(parser) = parser {
            assert_eq!(parser.language(), LanguageParser::TypeScript);
        }
    }

    #[test]
    #[cfg(feature = "typescript")]
    fn test_typescript_parser_simple_function() {
        let mut parser = TypeScriptParser::new().unwrap();
        let config = ParseConfig::default();
        
        let source = r#"
function greet(name: string): string {
    return `Hello, ${name}!`;
}
        "#.trim();
        
        let result = parser.parse(source, &config);
        assert!(result.is_success());
    }
}