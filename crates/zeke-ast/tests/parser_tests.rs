//! Integration tests for AST parser functionality
//!
//! These tests verify the core parser traits and types work correctly
//! without requiring Tree-sitter language bindings.

use zeke_ast::{
    Parser, AstNode, ParseResult, ParseError, ParseConfig, ParseMetrics, 
    LanguageParser, ParserFactory, AstTraversal, ParserCapabilities,
    ErrorSeverity, SourceLocation
};

#[test]
fn test_parse_config_defaults() {
    let config = ParseConfig::default();
    assert_eq!(config.timeout_ms, 50);
    assert!(config.incremental);
    assert_eq!(config.max_depth, 1000);
    assert!(config.error_recovery);
}

#[test]
fn test_source_location_operations() {
    let location = SourceLocation::new(10, 5, 100, 20);
    assert_eq!(location.line, 10);
    assert_eq!(location.column, 5);
    assert_eq!(location.offset, 100);
    assert_eq!(location.length, 20);
    assert_eq!(location.end_offset(), 120);

    let point = SourceLocation::point(5, 10, 50);
    assert_eq!(point.length, 0);
    assert_eq!(point.end_offset(), 50);
}

#[test]
fn test_ast_node_creation_and_manipulation() {
    let location = SourceLocation::point(0, 0, 0);
    let mut node = AstNode::new("function_item", "fn test() {}", location.clone());
    
    assert_eq!(node.node_type, "function_item");
    assert_eq!(node.text, "fn test() {}");
    assert_eq!(node.location, location);
    assert!(node.children.is_empty());
    assert!(node.named_children.is_empty());
    assert!(node.attributes.is_empty());

    // Test attributes
    node.set_attribute("visibility", "public");
    node.set_attribute("async", "false");
    assert_eq!(node.get_attribute("visibility"), Some(&"public".to_string()));
    assert_eq!(node.get_attribute("nonexistent"), None);

    // Test children
    let child = AstNode::new("identifier", "test", location.clone());
    node.add_child(child.clone());
    assert_eq!(node.children.len(), 1);
    assert_eq!(node.children[0].node_type, "identifier");

    // Test named children
    let body = AstNode::new("block", "{}", location.clone());
    node.add_named_child("body", body.clone());
    assert!(node.named_children.contains_key("body"));
    let body_children = node.get_named_child("body").unwrap();
    assert_eq!(body_children.len(), 1);
}

#[test]
fn test_ast_node_traversal() {
    let location = SourceLocation::point(0, 0, 0);
    let mut root = AstNode::new("root", "root", location.clone());
    let mut child1 = AstNode::new("child1", "child1", location.clone());
    let child1_1 = AstNode::new("child1_1", "child1_1", location.clone());
    let child2 = AstNode::new("child2", "child2", location.clone());
    
    child1.add_child(child1_1);
    root.add_child(child1);
    root.add_child(child2);
    
    // Test depth-first traversal
    let mut visited = Vec::new();
    let result = root.traverse_depth_first(|node| {
        visited.push(node.node_type.clone());
        Ok(())
    });
    assert!(result.is_ok());
    assert_eq!(visited, vec!["root", "child1", "child1_1", "child2"]);

    // Test breadth-first traversal
    visited.clear();
    let result = root.traverse_breadth_first(|node| {
        visited.push(node.node_type.clone());
        Ok(())
    });
    assert!(result.is_ok());
    assert_eq!(visited, vec!["root", "child1", "child2", "child1_1"]);

    // Test find nodes
    let functions = root.find_nodes(|node| node.node_type.starts_with("child"));
    assert_eq!(functions.len(), 3); // child1, child1_1, child2
}

#[test]
fn test_parse_results() {
    let location = SourceLocation::point(0, 0, 0);
    let node = AstNode::new("test", "content", location.clone());
    let metrics = ParseMetrics::default();
    
    // Test success result
    let success_result = ParseResult::success(node.clone(), metrics.clone());
    assert!(success_result.is_success());
    assert!(!success_result.has_errors());
    assert!(!success_result.has_warnings());
    assert_eq!(success_result.result, Some(node.clone()));

    // Test failure result
    let error = ParseError {
        message: "Parse failed".to_string(),
        location: Some(location.clone()),
        severity: ErrorSeverity::Error,
        code: "PARSE_FAILURE".to_string(),
    };
    let failure_result = ParseResult::<AstNode>::failure(vec![error.clone()], metrics.clone());
    assert!(!failure_result.is_success());
    assert!(failure_result.has_errors());
    assert!(!failure_result.has_warnings());
    assert_eq!(failure_result.result, None);

    // Test partial result (success with warnings)
    let warning = ParseError {
        message: "Warning message".to_string(),
        location: None,
        severity: ErrorSeverity::Warning,
        code: "WARNING".to_string(),
    };
    let partial_result = ParseResult::partial(node.clone(), vec![warning], metrics);
    assert!(partial_result.is_success());
    assert!(!partial_result.has_errors());
    assert!(partial_result.has_warnings());
}

#[test]
fn test_language_parser_enum() {
    let parsers = vec![
        LanguageParser::Rust,
        LanguageParser::TypeScript,
        LanguageParser::JavaScript,
        LanguageParser::Python,
    ];

    // Test file extensions
    assert_eq!(LanguageParser::Rust.file_extensions(), &["rs"]);
    assert_eq!(LanguageParser::TypeScript.file_extensions(), &["ts", "tsx"]);
    assert_eq!(LanguageParser::JavaScript.file_extensions(), &["js", "jsx", "mjs"]);
    assert_eq!(LanguageParser::Python.file_extensions(), &["py", "pyi"]);

    // Test language detection
    assert_eq!(ParserFactory::detect_language("test.rs"), Some(LanguageParser::Rust));
    assert_eq!(ParserFactory::detect_language("test.ts"), Some(LanguageParser::TypeScript));
    assert_eq!(ParserFactory::detect_language("test.py"), Some(LanguageParser::Python));
    assert_eq!(ParserFactory::detect_language("test.txt"), None);
}

#[test]
fn test_parser_capabilities() {
    let caps = ParserCapabilities::default();
    
    assert!(caps.incremental_parsing);
    assert!(caps.error_recovery);
    assert_eq!(caps.max_file_size, 10 * 1024 * 1024); // 10MB
    assert!(!caps.query_support.is_empty());
    assert!(caps.query_support.contains(&"function_definition".to_string()));
    assert_eq!(caps.version, "0.1.0");
}

#[test]
fn test_error_types() {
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

    // Test severity levels are distinct
    assert_ne!(ErrorSeverity::Error, ErrorSeverity::Warning);
    assert_ne!(ErrorSeverity::Warning, ErrorSeverity::Info);
}

#[test]
fn test_parse_metrics() {
    let mut metrics = ParseMetrics::default();
    assert_eq!(metrics.parse_time_ms, 0.0);
    assert_eq!(metrics.memory_bytes, 0);
    assert_eq!(metrics.node_count, 0);
    assert!(!metrics.incremental_used);

    metrics.parse_time_ms = 15.5;
    metrics.memory_bytes = 1024;
    metrics.node_count = 50;
    metrics.incremental_used = true;

    assert_eq!(metrics.parse_time_ms, 15.5);
    assert_eq!(metrics.memory_bytes, 1024);
    assert_eq!(metrics.node_count, 50);
    assert!(metrics.incremental_used);
}

// Mock parser for testing the Parser trait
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
fn test_mock_parser_functionality() {
    let mut parser = MockParser::new(LanguageParser::Rust);
    let config = ParseConfig::default();
    
    // Test successful parsing
    let result = parser.parse("fn test() {}", &config);
    assert!(result.is_success());
    assert_eq!(result.result.as_ref().unwrap().node_type, "mock_root");
    assert_eq!(result.result.as_ref().unwrap().text, "fn test() {}");
    
    // Test incremental parsing
    let incremental_result = parser.parse_incremental("fn test() {}", None, &config);
    assert!(incremental_result.is_success());
    assert!(incremental_result.metrics.incremental_used);
    
    // Test language support
    assert_eq!(parser.language(), LanguageParser::Rust);
    assert!(parser.supports_extension("rs"));
    assert!(!parser.supports_extension("ts"));
    
    // Test syntax validation
    let errors = parser.validate_syntax("fn test() {}");
    assert!(errors.is_empty());
    
    // Test capabilities
    let caps = parser.capabilities();
    assert_eq!(caps.version, "0.1.0-mock");
    assert!(caps.query_support.contains(&"mock_node".to_string()));
}

#[test]
fn test_mock_parser_failure_modes() {
    let mut parser = MockParser::new(LanguageParser::Rust).with_failure();
    let config = ParseConfig::default();
    
    // Test parse failure
    let result = parser.parse("invalid syntax", &config);
    assert!(!result.is_success());
    assert!(result.has_errors());
    assert_eq!(result.errors[0].message, "Mock parse failure");
    
    // Test syntax validation failure
    let errors = parser.validate_syntax("invalid");
    assert!(!errors.is_empty());
    assert_eq!(errors[0].message, "Mock syntax error");
}

#[test]
fn test_performance_metrics_tracking() {
    let mut parser = MockParser::new(LanguageParser::Rust).with_parse_time(25.5);
    let config = ParseConfig::default();
    let result = parser.parse("test content", &config);
    
    assert!(result.is_success());
    assert_eq!(result.metrics.parse_time_ms, 25.5);
    assert_eq!(result.metrics.memory_bytes, 12); // "test content".len()
    assert_eq!(result.metrics.node_count, 1);
    assert!(!result.metrics.incremental_used);
}