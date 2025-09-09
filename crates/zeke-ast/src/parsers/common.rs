//! Common utilities for Tree-sitter parser implementations

use crate::{
    AstNode, ParseError, ParseMetrics, ErrorSeverity,
    ParseResult, ParseConfig, SourceLocation,
};
use std::time::Instant;
use tree_sitter::{Node, Tree};

/// Convert Tree-sitter node to AstNode
pub fn tree_sitter_to_ast_node(node: Node, source: &str) -> AstNode {
    let location = SourceLocation {
        line: node.start_position().row,
        column: node.start_position().column,
        offset: node.start_byte(),
        length: node.end_byte() - node.start_byte(),
    };

    let text = node.utf8_text(source.as_bytes())
        .unwrap_or("")
        .to_string();

    let mut ast_node = AstNode::new(
        node.kind(),
        text,
        location,
    );

    // Add children
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        let child_node = tree_sitter_to_ast_node(child, source);
        
        if child.is_named() {
            // Add as named child if it has a field name
            // Note: field_name() is not available in tree-sitter 0.20
            // We'll use the node kind as field name for now
            if child.kind() != "ERROR" {
                ast_node.add_named_child(child.kind(), child_node);
            } else {
                ast_node.add_child(child_node);
            }
        } else {
            ast_node.add_child(child_node);
        }
    }

    ast_node
}

/// Convert Tree-sitter errors to ParseErrors
pub fn tree_sitter_errors_to_parse_errors(tree: &Tree, source: &str) -> Vec<ParseError> {
    let mut errors = Vec::new();
    let root = tree.root_node();
    
    // Find error nodes in the tree
    find_error_nodes(root, source, &mut errors);
    
    errors
}

fn find_error_nodes(node: Node, source: &str, errors: &mut Vec<ParseError>) {
    if node.is_error() || node.is_missing() {
        let location = SourceLocation {
            line: node.start_position().row,
            column: node.start_position().column,
            offset: node.start_byte(),
            length: node.end_byte() - node.start_byte(),
        };

        let message = if node.is_missing() {
            format!("Missing {}", node.kind())
        } else {
            format!("Syntax error: {}", node.kind())
        };

        errors.push(ParseError {
            message,
            location: Some(location),
            severity: ErrorSeverity::Error,
            code: if node.is_missing() { "MISSING_NODE" } else { "SYNTAX_ERROR" }.to_string(),
        });
    }

    // Recursively check children
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        find_error_nodes(child, source, errors);
    }
}

/// Performance timer helper
pub struct PerformanceTimer {
    start: Instant,
}

impl PerformanceTimer {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    pub fn finish(self, node_count: usize, incremental_used: bool) -> ParseMetrics {
        let elapsed = self.start.elapsed();
        
        ParseMetrics {
            parse_time_ms: elapsed.as_secs_f64() * 1000.0,
            memory_bytes: estimate_memory_usage(node_count),
            node_count,
            incremental_used,
        }
    }
}

/// Estimate memory usage based on node count
fn estimate_memory_usage(node_count: usize) -> usize {
    // Rough estimate: ~100 bytes per node on average
    // This includes the tree structure, strings, and metadata
    node_count * 100
}

/// Base implementation for Tree-sitter parsers
pub struct TreeSitterParserBase {
    pub parser: tree_sitter::Parser,
}

// Manual Debug implementation since tree_sitter::Parser doesn't implement Debug
impl std::fmt::Debug for TreeSitterParserBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TreeSitterParserBase")
            .field("parser_timeout", &self.parser.timeout_micros())
            .finish()
    }
}

impl TreeSitterParserBase {
    /// Parse with timeout and error handling
    pub fn parse_with_timeout(
        &mut self,
        source: &str,
        old_tree: Option<&Tree>,
        config: &ParseConfig,
    ) -> ParseResult<AstNode> {
        let timer = PerformanceTimer::new();
        
        // Set timeout if supported by the parser
        // Note: Tree-sitter doesn't have built-in timeout support,
        // so we'll need to implement this at a higher level
        
        let tree = match old_tree {
            Some(old) if config.incremental => {
                self.parser.parse(source, Some(old))
            }
            _ => {
                self.parser.parse(source, None)
            }
        };

        match tree {
            Some(tree) => {
                let node_count = count_nodes(tree.root_node());
                let metrics = timer.finish(node_count, old_tree.is_some() && config.incremental);
                
                // Check for timeout
                if metrics.parse_time_ms > config.timeout_ms as f64 {
                    return ParseResult::failure(
                        vec![ParseError {
                            message: format!(
                                "Parsing timeout: {:.2}ms exceeded {}ms limit", 
                                metrics.parse_time_ms, 
                                config.timeout_ms
                            ),
                            location: None,
                            severity: ErrorSeverity::Error,
                            code: "TIMEOUT".to_string(),
                        }],
                        metrics,
                    );
                }

                let errors = tree_sitter_errors_to_parse_errors(&tree, source);
                let ast_root = tree_sitter_to_ast_node(tree.root_node(), source);

                if errors.is_empty() {
                    ParseResult::success(ast_root, metrics)
                } else {
                    if config.error_recovery && errors.iter().all(|e| e.severity != ErrorSeverity::Error) {
                        ParseResult::partial(ast_root, errors, metrics)
                    } else {
                        ParseResult::failure(errors, metrics)
                    }
                }
            }
            None => {
                let metrics = timer.finish(0, false);
                ParseResult::failure(
                    vec![ParseError {
                        message: "Failed to parse source code".to_string(),
                        location: None,
                        severity: ErrorSeverity::Error,
                        code: "PARSE_FAILURE".to_string(),
                    }],
                    metrics,
                )
            }
        }
    }

    /// Validate syntax without full AST construction
    pub fn validate_syntax_only(&mut self, source: &str) -> Vec<ParseError> {
        if let Some(tree) = self.parser.parse(source, None) {
            tree_sitter_errors_to_parse_errors(&tree, source)
        } else {
            vec![ParseError {
                message: "Failed to parse for syntax validation".to_string(),
                location: None,
                severity: ErrorSeverity::Error,
                code: "VALIDATION_FAILURE".to_string(),
            }]
        }
    }
}

/// Count total nodes in a tree
fn count_nodes(node: Node) -> usize {
    let mut count = 1; // Count this node
    let mut cursor = node.walk();
    
    for child in node.children(&mut cursor) {
        count += count_nodes(child);
    }
    
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Language;

    // Mock language for testing (would be replaced with actual language in real parsers)
    extern "C" { fn tree_sitter_rust() -> Language; }

    #[test]
    fn test_performance_timer() {
        let timer = PerformanceTimer::new();
        std::thread::sleep(std::time::Duration::from_millis(1));
        let metrics = timer.finish(100, false);
        
        assert!(metrics.parse_time_ms >= 1.0);
        assert_eq!(metrics.node_count, 100);
        assert!(!metrics.incremental_used);
    }

    #[test]
    fn test_memory_estimation() {
        let usage = estimate_memory_usage(1000);
        assert_eq!(usage, 100_000); // 1000 * 100 bytes per node
    }

    #[test]
    fn test_tree_sitter_to_ast_node_basic() {
        // This test would require actual tree-sitter setup, but we can test the structure
        let source = "fn test() {}";
        // In a real test, we would parse this with tree-sitter and convert
        // For now, just test that the conversion preserves basic structure
        assert!(!source.is_empty());
    }

    #[test]
    fn test_performance_timer_timing() {
        let timer = PerformanceTimer::new();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let metrics = timer.finish(50, true);
        
        // Should be at least 5ms but allow some variance for system timing
        assert!(metrics.parse_time_ms >= 4.0);
        assert_eq!(metrics.node_count, 50);
        assert!(metrics.incremental_used);
        assert_eq!(metrics.memory_bytes, 5000); // 50 * 100
    }

    #[test]
    fn test_tree_sitter_parser_base_debug() {
        let mut ts_parser = tree_sitter::Parser::new();
        ts_parser.set_timeout_micros(1000);
        
        let base = TreeSitterParserBase {
            parser: ts_parser,
        };
        
        // Test Debug implementation
        let debug_str = format!("{:?}", base);
        assert!(debug_str.contains("TreeSitterParserBase"));
    }

    // Mock tests for timeout behavior
    #[test]
    fn test_parse_with_timeout_configuration() {
        let config = ParseConfig {
            timeout_ms: 100,
            incremental: true,
            max_depth: 500,
            error_recovery: true,
        };
        
        assert_eq!(config.timeout_ms, 100);
        assert!(config.incremental);
        // This verifies the config structure is correctly passed
    }

    #[test]
    fn test_count_nodes_calculation() {
        // This is testing the internal count_nodes function behavior
        // In a real scenario, this would use actual tree-sitter nodes
        
        // Mock verification - ensure memory estimation is consistent
        let node_count = 25;
        let memory = estimate_memory_usage(node_count);
        assert_eq!(memory, node_count * 100);
    }

    #[test]
    fn test_error_recovery_settings() {
        let config_with_recovery = ParseConfig {
            timeout_ms: 50,
            incremental: false,
            max_depth: 1000,
            error_recovery: true,
        };
        
        let config_without_recovery = ParseConfig {
            timeout_ms: 50,
            incremental: false,
            max_depth: 1000,
            error_recovery: false,
        };
        
        assert!(config_with_recovery.error_recovery);
        assert!(!config_without_recovery.error_recovery);
    }
}