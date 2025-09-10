//! AST parsing functionality with Tree-sitter integration.
//!
//! This module provides the foundational traits and types for language-agnostic
//! AST parsing, designed to support Zeke's <50ms performance target with
//! real-time incremental parsing capabilities.

use crate::{Result, language::Language};
use std::fmt;
use tree_sitter::Tree;
use uuid::Uuid;

/// Configuration for AST parsing operations
#[derive(Debug, Clone)]
pub struct ParseConfig {
    /// Maximum parsing timeout in milliseconds
    pub timeout_ms: u64,
    /// Enable incremental parsing for performance
    pub incremental: bool,
    /// Maximum tree depth to prevent infinite recursion
    pub max_depth: usize,
    /// Enable error recovery during parsing
    pub error_recovery: bool,
}

impl Default for ParseConfig {
    fn default() -> Self {
        Self {
            timeout_ms: 50, // Target <50ms performance
            incremental: true,
            max_depth: 1000,
            error_recovery: true,
        }
    }
}

/// Result type for parsing operations with comprehensive error context
#[derive(Debug, Clone)]
pub struct ParseResult<T> {
    /// The parsed result, if successful
    pub result: Option<T>,
    /// Parsing errors encountered (may be recoverable)
    pub errors: Vec<ParseError>,
    /// Performance metrics
    pub metrics: ParseMetrics,
    /// Parse tree if available
    pub tree: Option<Tree>,
}

/// Parsing error with source location and context
#[derive(Debug, Clone)]
pub struct ParseError {
    /// Error message
    pub message: String,
    /// Source location if available
    pub location: Option<SourceLocation>,
    /// Error severity
    pub severity: ErrorSeverity,
    /// Error code for programmatic handling
    pub code: String,
}

// Re-export SourceLocation from zeke-core
pub use zeke_core::types::SourceLocation;

/// Error severity levels
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorSeverity {
    /// Fatal error preventing parsing
    Error,
    /// Non-fatal issue that may affect results
    Warning,
    /// Informational message
    Info,
}

/// Performance metrics for parsing operations
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ParseMetrics {
    /// Total parsing time in milliseconds
    pub parse_time_ms: f64,
    /// Memory usage in bytes
    pub memory_bytes: usize,
    /// Number of nodes in the parse tree
    pub node_count: usize,
    /// Whether incremental parsing was used
    pub incremental_used: bool,
}

/// Abstract representation of an AST node for unified traversal
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AstNode {
    /// Unique identifier for this node
    pub id: Uuid,
    /// Node type (function, class, variable, etc.)
    pub node_type: String,
    /// Node text content
    pub text: String,
    /// Source location
    pub location: SourceLocation,
    /// Child nodes
    pub children: Vec<AstNode>,
    /// Named children (accessible by field name)
    pub named_children: std::collections::HashMap<String, Vec<AstNode>>,
    /// Node attributes/properties
    pub attributes: std::collections::HashMap<String, String>,
}

impl AstNode {
    /// Create a new AST node
    pub fn new(
        node_type: impl Into<String>,
        text: impl Into<String>,
        location: SourceLocation,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            node_type: node_type.into(),
            text: text.into(),
            location,
            children: Vec::new(),
            named_children: std::collections::HashMap::new(),
            attributes: std::collections::HashMap::new(),
        }
    }

    /// Get all descendant nodes of a specific type
    pub fn find_nodes_by_type(&self, node_type: &str) -> Vec<&AstNode> {
        let mut result = Vec::new();
        if self.node_type == node_type {
            result.push(self);
        }
        for child in &self.children {
            result.extend(child.find_nodes_by_type(node_type));
        }
        result
    }

    /// Get named child by field name
    pub fn get_named_child(&self, name: &str) -> Option<&Vec<AstNode>> {
        self.named_children.get(name)
    }

    /// Add a child node
    pub fn add_child(&mut self, child: AstNode) {
        self.children.push(child);
    }

    /// Add a named child
    pub fn add_named_child(&mut self, name: impl Into<String>, child: AstNode) {
        self.named_children
            .entry(name.into())
            .or_insert_with(Vec::new)
            .push(child);
    }

    /// Set an attribute
    pub fn set_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attributes.insert(key.into(), value.into());
    }

    /// Get an attribute value
    pub fn get_attribute(&self, key: &str) -> Option<&String> {
        self.attributes.get(key)
    }
}

/// Language-specific parser implementations
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguageParser {
    /// Rust parser using tree-sitter-rust
    Rust,
    /// TypeScript parser using tree-sitter-typescript
    TypeScript,
    /// JavaScript parser using tree-sitter-javascript
    JavaScript,
    /// Python parser using tree-sitter-python
    Python,
}

impl LanguageParser {
    /// Create parser from Language enum
    pub fn from_language(language: &Language) -> Self {
        match language {
            Language::Rust => Self::Rust,
            Language::TypeScript => Self::TypeScript,
            Language::JavaScript => Self::JavaScript,
            Language::Python => Self::Python,
        }
    }

    /// Get the associated Language
    pub fn to_language(&self) -> Language {
        match self {
            Self::Rust => Language::Rust,
            Self::TypeScript => Language::TypeScript,
            Self::JavaScript => Language::JavaScript,
            Self::Python => Language::Python,
        }
    }

    /// Get file extensions for this language
    pub fn file_extensions(&self) -> &'static [&'static str] {
        match self {
            Self::Rust => &["rs"],
            Self::TypeScript => &["ts", "tsx"],
            Self::JavaScript => &["js", "jsx", "mjs"],
            Self::Python => &["py", "pyi"],
        }
    }
}

/// Core trait for language-agnostic AST parsing operations
/// 
/// This trait provides a unified interface for parsing source code into
/// AST representations, regardless of the underlying language or parser
/// implementation. All implementations must support the <50ms performance
/// target and provide comprehensive error handling.
pub trait Parser: Send + Sync + fmt::Debug {
    /// Parse source code into an AST representation
    /// 
    /// # Arguments
    /// * `source` - The source code to parse
    /// * `config` - Parsing configuration options
    /// 
    /// # Returns
    /// A `ParseResult` containing the parsed AST, any errors, and metrics
    /// 
    /// # Performance
    /// Implementations must complete parsing within the configured timeout
    /// (default 50ms) and should use incremental parsing when possible.
    fn parse(&mut self, source: &str, config: &ParseConfig) -> ParseResult<AstNode>;
    
    /// Parse source code incrementally, reusing previous parse results
    /// 
    /// # Arguments
    /// * `source` - The updated source code
    /// * `old_tree` - Previous parse tree for incremental parsing
    /// * `config` - Parsing configuration options
    /// 
    /// # Returns
    /// A `ParseResult` with updated AST and performance metrics
    fn parse_incremental(
        &mut self,
        source: &str,
        old_tree: Option<&Tree>,
        config: &ParseConfig,
    ) -> ParseResult<AstNode>;
    
    /// Get the language this parser supports
    fn language(&self) -> LanguageParser;
    
    /// Check if the parser can handle the given file extension
    fn supports_extension(&self, extension: &str) -> bool {
        self.language().file_extensions().contains(&extension)
    }
    
    /// Validate source code syntax without full parsing
    /// 
    /// This is a lightweight operation for quick syntax validation
    fn validate_syntax(&mut self, source: &str) -> Vec<ParseError>;
    
    /// Get parser-specific capabilities and limitations
    fn capabilities(&self) -> ParserCapabilities;
}

/// Parser capabilities and feature support
#[derive(Debug, Clone)]
pub struct ParserCapabilities {
    /// Supports incremental parsing
    pub incremental_parsing: bool,
    /// Supports error recovery
    pub error_recovery: bool,
    /// Maximum recommended file size in bytes
    pub max_file_size: usize,
    /// Supported Tree-sitter queries
    pub query_support: Vec<String>,
    /// Parser version information
    pub version: String,
}

impl Default for ParserCapabilities {
    fn default() -> Self {
        Self {
            incremental_parsing: true,
            error_recovery: true,
            max_file_size: 10 * 1024 * 1024, // 10MB default limit
            query_support: vec![
                "function_definition".to_string(),
                "class_definition".to_string(),
                "variable_declaration".to_string(),
            ],
            version: "0.1.0".to_string(),
        }
    }
}

/// Convenience trait for AST node traversal and pattern matching
pub trait AstTraversal {
    /// Visit all nodes in depth-first order
    fn traverse_depth_first<F>(&self, visitor: F) -> Result<()>
    where
        F: FnMut(&AstNode) -> Result<()>;
    
    /// Visit all nodes in breadth-first order
    fn traverse_breadth_first<F>(&self, visitor: F) -> Result<()>
    where
        F: FnMut(&AstNode) -> Result<()>;
    
    /// Find nodes matching a predicate
    fn find_nodes<F>(&self, predicate: F) -> Vec<&AstNode>
    where
        F: Fn(&AstNode) -> bool;
}

impl AstTraversal for AstNode {
    fn traverse_depth_first<F>(&self, visitor: F) -> Result<()>
    where
        F: FnMut(&AstNode) -> Result<()>,
    {
        self.traverse_depth_first_impl(visitor)
    }
    
    fn traverse_breadth_first<F>(&self, visitor: F) -> Result<()>
    where
        F: FnMut(&AstNode) -> Result<()>,
    {
        self.traverse_breadth_first_impl(visitor)
    }
    
    fn find_nodes<F>(&self, predicate: F) -> Vec<&AstNode>
    where
        F: Fn(&AstNode) -> bool,
    {
        self.find_nodes_impl(predicate)
    }
}

impl AstNode {
    fn traverse_depth_first_impl<F>(&self, mut visitor: F) -> Result<()>
    where
        F: FnMut(&AstNode) -> Result<()>,
    {
        // Use stack-based traversal to avoid recursion limits
        let mut stack = vec![self];
        
        while let Some(node) = stack.pop() {
            visitor(node)?;
            // Add children in reverse order to maintain left-to-right traversal
            for child in node.children.iter().rev() {
                stack.push(child);
            }
        }
        Ok(())
    }
    
    fn traverse_breadth_first_impl<F>(&self, mut visitor: F) -> Result<()>
    where
        F: FnMut(&AstNode) -> Result<()>,
    {
        use std::collections::VecDeque;
        let mut queue = VecDeque::new();
        queue.push_back(self);
        
        while let Some(node) = queue.pop_front() {
            visitor(node)?;
            for child in &node.children {
                queue.push_back(child);
            }
        }
        Ok(())
    }
    
    fn find_nodes_impl<F>(&self, predicate: F) -> Vec<&AstNode>
    where
        F: Fn(&AstNode) -> bool,
    {
        let mut result = Vec::new();
        let mut stack = vec![self];
        
        while let Some(node) = stack.pop() {
            if predicate(node) {
                result.push(node);
            }
            for child in &node.children {
                stack.push(child);
            }
        }
        result
    }
}

/// Factory for creating language-specific parsers
pub struct ParserFactory;

impl ParserFactory {
    /// Create a parser for the specified language
    pub fn create_parser(language: LanguageParser) -> Result<Box<dyn Parser>> {
        match language {
            LanguageParser::Rust => {
                #[cfg(feature = "rust")]
                {
                    Ok(Box::new(crate::parsers::rust::RustParser::new()?))
                }
                #[cfg(not(feature = "rust"))]
                {
                    Err(crate::Error::UnsupportedLanguage {
                        language: "Rust".to_string(),
                        reason: "rust feature not enabled".to_string(),
                    })
                }
            }
            LanguageParser::TypeScript => {
                #[cfg(feature = "typescript")]
                {
                    Ok(Box::new(crate::parsers::typescript::TypeScriptParser::new()?))
                }
                #[cfg(not(feature = "typescript"))]
                {
                    Err(crate::Error::UnsupportedLanguage {
                        language: "TypeScript".to_string(),
                        reason: "typescript feature not enabled".to_string(),
                    })
                }
            }
            LanguageParser::JavaScript => {
                #[cfg(feature = "javascript")]
                {
                    Ok(Box::new(crate::parsers::javascript::JavaScriptParser::new()?))
                }
                #[cfg(not(feature = "javascript"))]
                {
                    Err(crate::Error::UnsupportedLanguage {
                        language: "JavaScript".to_string(),
                        reason: "javascript feature not enabled".to_string(),
                    })
                }
            }
            LanguageParser::Python => {
                #[cfg(feature = "python")]
                {
                    Ok(Box::new(crate::parsers::python::PythonParser::new()?))
                }
                #[cfg(not(feature = "python"))]
                {
                    Err(crate::Error::UnsupportedLanguage {
                        language: "Python".to_string(),
                        reason: "python feature not enabled".to_string(),
                    })
                }
            }
        }
    }
    
    /// Detect language from file extension
    pub fn detect_language(file_path: &str) -> Option<LanguageParser> {
        let extension = std::path::Path::new(file_path)
            .extension()?
            .to_str()?
            .to_lowercase();
            
        match extension.as_str() {
            "rs" => Some(LanguageParser::Rust),
            "ts" | "tsx" => Some(LanguageParser::TypeScript),
            "js" | "jsx" | "mjs" => Some(LanguageParser::JavaScript),
            "py" | "pyi" => Some(LanguageParser::Python),
            _ => None,
        }
    }
}

impl<T> ParseResult<T> {
    /// Create a successful parse result
    pub fn success(result: T, metrics: ParseMetrics) -> Self {
        Self {
            result: Some(result),
            errors: Vec::new(),
            metrics,
            tree: None,
        }
    }
    
    /// Create a failed parse result
    pub fn failure(errors: Vec<ParseError>, metrics: ParseMetrics) -> Self {
        Self {
            result: None,
            errors,
            metrics,
            tree: None,
        }
    }
    
    /// Create a partial result (success with warnings)
    pub fn partial(result: T, errors: Vec<ParseError>, metrics: ParseMetrics) -> Self {
        Self {
            result: Some(result),
            errors,
            metrics,
            tree: None,
        }
    }
    
    /// Check if the parse was successful
    pub fn is_success(&self) -> bool {
        self.result.is_some() && self.errors.iter().all(|e| e.severity != ErrorSeverity::Error)
    }
    
    /// Check if there were any errors
    pub fn has_errors(&self) -> bool {
        self.errors.iter().any(|e| e.severity == ErrorSeverity::Error)
    }
    
    /// Check if there were any warnings
    pub fn has_warnings(&self) -> bool {
        self.errors.iter().any(|e| e.severity == ErrorSeverity::Warning)
    }
    
    /// Get the result, consuming the ParseResult
    pub fn into_result(self) -> Result<T> {
        match self.result {
            Some(result) if !self.has_errors() => Ok(result),
            _ => {
                let error_msg = self.errors
                    .iter()
                    .filter(|e| e.severity == ErrorSeverity::Error)
                    .map(|e| e.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ");
                Err(crate::Error::ParseError {
                    message: if error_msg.is_empty() { 
                        "Parse failed with no specific errors".to_string() 
                    } else { 
                        error_msg 
                    },
                    location: self.errors.first().and_then(|e| e.location.clone()),
                })
            }
        }
    }
}

/// Legacy parser struct for backward compatibility
/// 
/// This will be deprecated once all consumers migrate to the new Parser trait
pub struct LegacyParser {
    language: Language,
}

impl LegacyParser {
    /// Create a new parser for the specified language
    /// 
    /// # Deprecation Notice
    /// This struct is deprecated. Use `ParserFactory::create_parser()` instead.
    #[deprecated(since = "0.2.0", note = "Use ParserFactory::create_parser() instead")]
    pub fn new(language: Language) -> Result<Self> {
        Ok(Self { language })
    }

    /// Get the language this parser is configured for
    #[deprecated(since = "0.2.0", note = "Use Parser trait methods instead")]
    pub fn language(&self) -> &Language {
        &self.language
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_config_default() {
        let config = ParseConfig::default();
        assert_eq!(config.timeout_ms, 50);
        assert!(config.incremental);
        assert_eq!(config.max_depth, 1000);
        assert!(config.error_recovery);
    }

    #[test]
    fn test_parse_config_custom() {
        let config = ParseConfig {
            timeout_ms: 100,
            incremental: false,
            max_depth: 500,
            error_recovery: false,
        };
        assert_eq!(config.timeout_ms, 100);
        assert!(!config.incremental);
        assert_eq!(config.max_depth, 500);
        assert!(!config.error_recovery);
    }

    #[test]
    fn test_source_location_creation() {
        let location = SourceLocation::new(10, 5, 100, 20);
        assert_eq!(location.line, 10);
        assert_eq!(location.column, 5);
        assert_eq!(location.offset, 100);
        assert_eq!(location.length, 20);
        assert_eq!(location.end_offset(), 120);
    }

    #[test]
    fn test_source_location_point() {
        let location = SourceLocation::point(5, 10, 50);
        assert_eq!(location.line, 5);
        assert_eq!(location.column, 10);
        assert_eq!(location.offset, 50);
        assert_eq!(location.length, 0);
        assert_eq!(location.end_offset(), 50);
    }

    #[test]
    fn test_parse_error_creation() {
        let location = SourceLocation::point(1, 2, 10);
        let error = ParseError {
            message: "Syntax error".to_string(),
            location: Some(location.clone()),
            severity: ErrorSeverity::Error,
            code: "SYNTAX_ERROR".to_string(),
        };

        assert_eq!(error.message, "Syntax error");
        assert_eq!(error.location, Some(location));
        assert_eq!(error.severity, ErrorSeverity::Error);
        assert_eq!(error.code, "SYNTAX_ERROR");
    }

    #[test]
    fn test_error_severity_levels() {
        let severities = vec![
            ErrorSeverity::Error,
            ErrorSeverity::Warning,
            ErrorSeverity::Info,
        ];

        assert_eq!(severities.len(), 3);
        assert_ne!(ErrorSeverity::Error, ErrorSeverity::Warning);
        assert_ne!(ErrorSeverity::Warning, ErrorSeverity::Info);
    }

    #[test]
    fn test_parse_metrics_default() {
        let metrics = ParseMetrics::default();
        assert_eq!(metrics.parse_time_ms, 0.0);
        assert_eq!(metrics.memory_bytes, 0);
        assert_eq!(metrics.node_count, 0);
        assert!(!metrics.incremental_used);
    }

    #[test]
    fn test_parse_metrics_custom() {
        let metrics = ParseMetrics {
            parse_time_ms: 15.5,
            memory_bytes: 1024,
            node_count: 50,
            incremental_used: true,
        };

        assert_eq!(metrics.parse_time_ms, 15.5);
        assert_eq!(metrics.memory_bytes, 1024);
        assert_eq!(metrics.node_count, 50);
        assert!(metrics.incremental_used);
    }

    #[test]
    fn test_ast_node_creation() {
        let location = SourceLocation::point(0, 0, 0);
        let node = AstNode::new("function_item", "fn test() {}", location.clone());

        assert_eq!(node.node_type, "function_item");
        assert_eq!(node.text, "fn test() {}");
        assert_eq!(node.location, location);
        assert!(node.children.is_empty());
        assert!(node.named_children.is_empty());
        assert!(node.attributes.is_empty());
    }

    #[test]
    fn test_ast_node_children() {
        let location = SourceLocation::point(0, 0, 0);
        let mut parent = AstNode::new("function_item", "fn test() {}", location.clone());
        let child1 = AstNode::new("identifier", "test", location.clone());
        let child2 = AstNode::new("block", "{}", location.clone());

        parent.add_child(child1.clone());
        parent.add_child(child2.clone());

        assert_eq!(parent.children.len(), 2);
        assert_eq!(parent.children[0].node_type, "identifier");
        assert_eq!(parent.children[1].node_type, "block");
    }

    #[test]
    fn test_ast_node_named_children() {
        let location = SourceLocation::point(0, 0, 0);
        let mut parent = AstNode::new("function_item", "fn test() {}", location.clone());
        let name_child = AstNode::new("identifier", "test", location.clone());
        let body_child = AstNode::new("block", "{}", location.clone());

        parent.add_named_child("name", name_child.clone());
        parent.add_named_child("body", body_child.clone());

        assert_eq!(parent.named_children.len(), 2);
        assert!(parent.named_children.contains_key("name"));
        assert!(parent.named_children.contains_key("body"));
        
        let name_children = parent.get_named_child("name").unwrap();
        assert_eq!(name_children.len(), 1);
        assert_eq!(name_children[0].node_type, "identifier");
    }

    #[test]
    fn test_ast_node_attributes() {
        let location = SourceLocation::point(0, 0, 0);
        let mut node = AstNode::new("function_item", "fn test() {}", location);

        node.set_attribute("visibility", "public");
        node.set_attribute("async", "false");

        assert_eq!(node.attributes.len(), 2);
        assert_eq!(node.get_attribute("visibility"), Some(&"public".to_string()));
        assert_eq!(node.get_attribute("async"), Some(&"false".to_string()));
        assert_eq!(node.get_attribute("nonexistent"), None);
    }

    #[test]
    fn test_ast_node_find_nodes_by_type() {
        let location = SourceLocation::point(0, 0, 0);
        let mut root = AstNode::new("source_file", "content", location.clone());
        
        let func1 = AstNode::new("function_item", "fn test1() {}", location.clone());
        let func2 = AstNode::new("function_item", "fn test2() {}", location.clone());
        let struct1 = AstNode::new("struct_item", "struct Test {}", location.clone());
        
        root.add_child(func1);
        root.add_child(func2);
        root.add_child(struct1);

        let functions = root.find_nodes_by_type("function_item");
        assert_eq!(functions.len(), 2);
        
        let structs = root.find_nodes_by_type("struct_item");
        assert_eq!(structs.len(), 1);
        
        let modules = root.find_nodes_by_type("module_item");
        assert_eq!(modules.len(), 0);
    }

    #[test]
    fn test_language_parser_enum() {
        let parsers = vec![
            LanguageParser::Rust,
            LanguageParser::TypeScript,
            LanguageParser::JavaScript,
            LanguageParser::Python,
        ];

        assert_eq!(parsers.len(), 4);
        assert_ne!(LanguageParser::Rust, LanguageParser::TypeScript);
    }

    #[test]
    fn test_language_parser_from_language() {
        assert_eq!(LanguageParser::from_language(&Language::Rust), LanguageParser::Rust);
        assert_eq!(LanguageParser::from_language(&Language::TypeScript), LanguageParser::TypeScript);
        assert_eq!(LanguageParser::from_language(&Language::JavaScript), LanguageParser::JavaScript);
        assert_eq!(LanguageParser::from_language(&Language::Python), LanguageParser::Python);
    }

    #[test]
    fn test_language_parser_to_language() {
        assert_eq!(LanguageParser::Rust.to_language(), Language::Rust);
        assert_eq!(LanguageParser::TypeScript.to_language(), Language::TypeScript);
        assert_eq!(LanguageParser::JavaScript.to_language(), Language::JavaScript);
        assert_eq!(LanguageParser::Python.to_language(), Language::Python);
    }

    #[test]
    fn test_language_parser_file_extensions() {
        assert_eq!(LanguageParser::Rust.file_extensions(), &["rs"]);
        assert_eq!(LanguageParser::TypeScript.file_extensions(), &["ts", "tsx"]);
        assert_eq!(LanguageParser::JavaScript.file_extensions(), &["js", "jsx", "mjs"]);
        assert_eq!(LanguageParser::Python.file_extensions(), &["py", "pyi"]);
    }

    #[test]
    fn test_parser_factory_detect_language() {
        assert_eq!(ParserFactory::detect_language("test.rs"), Some(LanguageParser::Rust));
        assert_eq!(ParserFactory::detect_language("test.ts"), Some(LanguageParser::TypeScript));
        assert_eq!(ParserFactory::detect_language("test.tsx"), Some(LanguageParser::TypeScript));
        assert_eq!(ParserFactory::detect_language("test.js"), Some(LanguageParser::JavaScript));
        assert_eq!(ParserFactory::detect_language("test.jsx"), Some(LanguageParser::JavaScript));
        assert_eq!(ParserFactory::detect_language("test.mjs"), Some(LanguageParser::JavaScript));
        assert_eq!(ParserFactory::detect_language("test.py"), Some(LanguageParser::Python));
        assert_eq!(ParserFactory::detect_language("test.pyi"), Some(LanguageParser::Python));
        assert_eq!(ParserFactory::detect_language("test.txt"), None);
        assert_eq!(ParserFactory::detect_language("test"), None);
    }

    #[test]
    fn test_parse_result_success() {
        let location = SourceLocation::point(0, 0, 0);
        let node = AstNode::new("test", "content", location);
        let metrics = ParseMetrics::default();
        
        let result = ParseResult::success(node.clone(), metrics.clone());
        
        assert!(result.is_success());
        assert!(!result.has_errors());
        assert!(!result.has_warnings());
        assert_eq!(result.result, Some(node));
        assert!(result.errors.is_empty());
    }

    #[test]
    fn test_parse_result_failure() {
        let error = ParseError {
            message: "Parse failed".to_string(),
            location: None,
            severity: ErrorSeverity::Error,
            code: "PARSE_FAILURE".to_string(),
        };
        let metrics = ParseMetrics::default();
        
        let result = ParseResult::<AstNode>::failure(vec![error.clone()], metrics);
        
        assert!(!result.is_success());
        assert!(result.has_errors());
        assert!(!result.has_warnings());
        assert_eq!(result.result, None);
        assert_eq!(result.errors.len(), 1);
    }

    #[test]
    fn test_parse_result_partial() {
        let location = SourceLocation::point(0, 0, 0);
        let node = AstNode::new("test", "content", location);
        let warning = ParseError {
            message: "Warning message".to_string(),
            location: None,
            severity: ErrorSeverity::Warning,
            code: "WARNING".to_string(),
        };
        let metrics = ParseMetrics::default();
        
        let result = ParseResult::partial(node.clone(), vec![warning], metrics);
        
        assert!(result.is_success());
        assert!(!result.has_errors());
        assert!(result.has_warnings());
        assert_eq!(result.result, Some(node));
        assert_eq!(result.errors.len(), 1);
    }

    #[test]
    fn test_parse_result_into_result_success() {
        let location = SourceLocation::point(0, 0, 0);
        let node = AstNode::new("test", "content", location);
        let metrics = ParseMetrics::default();
        
        let parse_result = ParseResult::success(node.clone(), metrics);
        let result = parse_result.into_result();
        
        assert!(result.is_ok());
        assert_eq!(result.unwrap().node_type, "test");
    }

    #[test]
    fn test_parse_result_into_result_failure() {
        let error = ParseError {
            message: "Parse failed".to_string(),
            location: None,
            severity: ErrorSeverity::Error,
            code: "PARSE_FAILURE".to_string(),
        };
        let metrics = ParseMetrics::default();
        
        let parse_result = ParseResult::<AstNode>::failure(vec![error], metrics);
        let result = parse_result.into_result();
        
        assert!(result.is_err());
    }

    #[test]
    fn test_parser_capabilities_default() {
        let caps = ParserCapabilities::default();
        
        assert!(caps.incremental_parsing);
        assert!(caps.error_recovery);
        assert_eq!(caps.max_file_size, 10 * 1024 * 1024); // 10MB
        assert!(!caps.query_support.is_empty());
        assert_eq!(caps.version, "0.1.0");
    }

    #[test]
    fn test_parser_capabilities_query_support() {
        let caps = ParserCapabilities::default();
        
        assert!(caps.query_support.contains(&"function_definition".to_string()));
        assert!(caps.query_support.contains(&"class_definition".to_string()));
        assert!(caps.query_support.contains(&"variable_declaration".to_string()));
    }

    #[test]
    fn test_ast_traversal_depth_first() {
        let location = SourceLocation::point(0, 0, 0);
        let mut root = AstNode::new("root", "root", location.clone());
        let mut child1 = AstNode::new("child1", "child1", location.clone());
        let child1_1 = AstNode::new("child1_1", "child1_1", location.clone());
        let child2 = AstNode::new("child2", "child2", location.clone());
        
        child1.add_child(child1_1);
        root.add_child(child1);
        root.add_child(child2);
        
        let mut visited = Vec::new();
        let result = root.traverse_depth_first(|node| {
            visited.push(node.node_type.clone());
            Ok(())
        });
        
        assert!(result.is_ok());
        assert_eq!(visited, vec!["root", "child1", "child1_1", "child2"]);
    }

    #[test]
    fn test_ast_traversal_breadth_first() {
        let location = SourceLocation::point(0, 0, 0);
        let mut root = AstNode::new("root", "root", location.clone());
        let mut child1 = AstNode::new("child1", "child1", location.clone());
        let child1_1 = AstNode::new("child1_1", "child1_1", location.clone());
        let child2 = AstNode::new("child2", "child2", location.clone());
        
        child1.add_child(child1_1);
        root.add_child(child1);
        root.add_child(child2);
        
        let mut visited = Vec::new();
        let result = root.traverse_breadth_first(|node| {
            visited.push(node.node_type.clone());
            Ok(())
        });
        
        assert!(result.is_ok());
        assert_eq!(visited, vec!["root", "child1", "child2", "child1_1"]);
    }

    #[test]
    fn test_ast_traversal_find_nodes() {
        let location = SourceLocation::point(0, 0, 0);
        let mut root = AstNode::new("root", "root", location.clone());
        let child1 = AstNode::new("function", "fn test1() {}", location.clone());
        let child2 = AstNode::new("struct", "struct Test {}", location.clone());
        let child3 = AstNode::new("function", "fn test2() {}", location.clone());
        
        root.add_child(child1);
        root.add_child(child2);
        root.add_child(child3);
        
        let functions = root.find_nodes(|node| node.node_type == "function");
        assert_eq!(functions.len(), 2);
        
        let structs = root.find_nodes(|node| node.node_type == "struct");
        assert_eq!(structs.len(), 1);
    }

    #[test] 
    fn test_legacy_parser_deprecated() {
        #[allow(deprecated)]
        let parser = LegacyParser::new(Language::Rust);
        assert!(parser.is_ok());
        
        #[allow(deprecated)]
        let parser = parser.unwrap();
        #[allow(deprecated)]
        assert_eq!(parser.language(), &Language::Rust);
    }

    // Mock parser for testing Parser trait
    #[derive(Debug)]
    struct MockParser {
        language: LanguageParser,
        should_fail: bool,
        parse_time_ms: f64,
    }

    impl MockParser {
        fn new(language: LanguageParser) -> Self {
            Self {
                language,
                should_fail: false,
                parse_time_ms: 10.0,
            }
        }

        fn with_failure(mut self) -> Self {
            self.should_fail = true;
            self
        }

        fn with_parse_time(mut self, time_ms: f64) -> Self {
            self.parse_time_ms = time_ms;
            self
        }
    }

    impl Parser for MockParser {
        fn parse(&mut self, source: &str, _config: &ParseConfig) -> ParseResult<AstNode> {
            if self.should_fail {
                let error = ParseError {
                    message: "Mock parse failure".to_string(),
                    location: Some(SourceLocation::point(0, 0, 0)),
                    severity: ErrorSeverity::Error,
                    code: "MOCK_FAILURE".to_string(),
                };
                let metrics = ParseMetrics {
                    parse_time_ms: self.parse_time_ms,
                    memory_bytes: 0,
                    node_count: 0,
                    incremental_used: false,
                };
                return ParseResult::failure(vec![error], metrics);
            }

            let location = SourceLocation::point(0, 0, 0);
            let node = AstNode::new("mock_root", source, location);
            let metrics = ParseMetrics {
                parse_time_ms: self.parse_time_ms,
                memory_bytes: source.len(),
                node_count: 1,
                incremental_used: false,
            };
            
            ParseResult::success(node, metrics)
        }

        fn parse_incremental(
            &mut self,
            source: &str,
            _old_tree: Option<&tree_sitter::Tree>,
            config: &ParseConfig,
        ) -> ParseResult<AstNode> {
            // For mock, just call regular parse but mark as incremental
            let mut result = self.parse(source, config);
            result.metrics.incremental_used = true;
            result
        }

        fn language(&self) -> LanguageParser {
            self.language.clone()
        }

        fn validate_syntax(&mut self, _source: &str) -> Vec<ParseError> {
            if self.should_fail {
                vec![ParseError {
                    message: "Mock syntax error".to_string(),
                    location: Some(SourceLocation::point(0, 0, 0)),
                    severity: ErrorSeverity::Error,
                    code: "MOCK_SYNTAX_ERROR".to_string(),
                }]
            } else {
                Vec::new()
            }
        }

        fn capabilities(&self) -> ParserCapabilities {
            ParserCapabilities {
                incremental_parsing: true,
                error_recovery: true,
                max_file_size: 1024,
                query_support: vec!["mock_node".to_string()],
                version: "0.1.0-mock".to_string(),
            }
        }
    }

    #[test]
    fn test_mock_parser_success() {
        let mut parser = MockParser::new(LanguageParser::Rust);
        let config = ParseConfig::default();
        let result = parser.parse("fn test() {}", &config);
        
        assert!(result.is_success());
        assert_eq!(result.result.as_ref().unwrap().node_type, "mock_root");
        assert_eq!(result.result.as_ref().unwrap().text, "fn test() {}");
    }

    #[test]
    fn test_mock_parser_failure() {
        let mut parser = MockParser::new(LanguageParser::Rust).with_failure();
        let config = ParseConfig::default();
        let result = parser.parse("invalid syntax", &config);
        
        assert!(!result.is_success());
        assert!(result.has_errors());
        assert_eq!(result.errors[0].message, "Mock parse failure");
    }

    #[test]
    fn test_mock_parser_supports_extension() {
        let parser = MockParser::new(LanguageParser::Rust);
        assert!(parser.supports_extension("rs"));
        assert!(!parser.supports_extension("ts"));
    }

    #[test]
    fn test_mock_parser_validate_syntax() {
        let mut parser = MockParser::new(LanguageParser::Rust);
        let errors = parser.validate_syntax("fn test() {}");
        assert!(errors.is_empty());
        
        let mut failing_parser = MockParser::new(LanguageParser::Rust).with_failure();
        let errors = failing_parser.validate_syntax("invalid");
        assert!(!errors.is_empty());
        assert_eq!(errors[0].message, "Mock syntax error");
    }

    #[test]
    fn test_mock_parser_capabilities() {
        let parser = MockParser::new(LanguageParser::Rust);
        let caps = parser.capabilities();
        
        assert!(caps.incremental_parsing);
        assert!(caps.error_recovery);
        assert_eq!(caps.max_file_size, 1024);
        assert!(caps.query_support.contains(&"mock_node".to_string()));
        assert_eq!(caps.version, "0.1.0-mock");
    }

    #[test]
    fn test_performance_metrics() {
        let mut parser = MockParser::new(LanguageParser::Rust).with_parse_time(25.5);
        let config = ParseConfig::default();
        let result = parser.parse("test content", &config);
        
        assert!(result.is_success());
        assert_eq!(result.metrics.parse_time_ms, 25.5);
        assert_eq!(result.metrics.memory_bytes, 12); // "test content".len()
        assert_eq!(result.metrics.node_count, 1);
        assert!(!result.metrics.incremental_used);
    }
}