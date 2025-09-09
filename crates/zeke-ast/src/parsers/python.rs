//! Python language parser using tree-sitter-python

use crate::{
    Parser, AstNode, ParseResult, ParseError, ParseConfig, LanguageParser,
    ParserCapabilities, parsers::common::TreeSitterParserBase,
    Result,
};
use tree_sitter::Tree;

/// Python parser implementation using tree-sitter-python
#[derive(Debug)]
pub struct PythonParser {
    base: TreeSitterParserBase,
}

impl PythonParser {
    /// Create a new Python parser
    pub fn new() -> Result<Self> {
        let mut parser = tree_sitter::Parser::new();
        
        // Set the language to Python
        #[cfg(feature = "python")]
        {
            extern "C" { 
                fn tree_sitter_python() -> tree_sitter::Language; 
            }
            
            unsafe {
                parser.set_language(tree_sitter_python())
                    .map_err(|e| crate::Error::ParserInitialization {
                        language: "Python".to_string(),
                        reason: format!("Failed to set Tree-sitter language: {}", e),
                    })?;
            }
        }
        
        Ok(Self {
            base: TreeSitterParserBase { parser },
        })
    }
}

impl Parser for PythonParser {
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
        LanguageParser::Python
    }
    
    fn validate_syntax(&mut self, source: &str) -> Vec<ParseError> {
        self.base.validate_syntax_only(source)
    }
    
    fn capabilities(&self) -> ParserCapabilities {
        ParserCapabilities {
            incremental_parsing: true,
            error_recovery: true,
            max_file_size: 25 * 1024 * 1024, // 25MB - Python files can be large
            query_support: vec![
                "function_definition".to_string(),
                "class_definition".to_string(),
                "method_definition".to_string(),
                "async_function_definition".to_string(),
                "lambda".to_string(),
                "import_statement".to_string(),
                "import_from_statement".to_string(),
                "variable_declaration".to_string(),
                "assignment".to_string(),
                "decorator".to_string(),
            ],
            version: "0.20.0".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_python_parser_creation() {
        let parser = PythonParser::new();
        assert!(parser.is_ok());
        
        if let Ok(parser) = parser {
            assert_eq!(parser.language(), LanguageParser::Python);
        }
    }

    #[test]
    #[cfg(feature = "python")]
    fn test_python_parser_simple_function() {
        let mut parser = PythonParser::new().unwrap();
        let config = ParseConfig::default();
        
        let source = r#"
def greet(name: str) -> str:
    return f"Hello, {name}!"
        "#.trim();
        
        let result = parser.parse(source, &config);
        assert!(result.is_success());
    }

    #[test]
    #[cfg(feature = "python")]
    fn test_python_parser_class_definition() {
        let mut parser = PythonParser::new().unwrap();
        let config = ParseConfig::default();
        
        let source = r#"
class Calculator:
    def add(self, a: int, b: int) -> int:
        return a + b
        "#.trim();
        
        let result = parser.parse(source, &config);
        assert!(result.is_success());
    }
}