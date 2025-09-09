//! Comprehensive tests for naming pattern analyzers
//!
//! This module provides extensive test coverage for all naming analyzers
//! including forbidden suffixes, debug prefixes, and naming conventions.

use super::*;
use crate::analyzer_interface::{Analyzer, AnalyzerConfig};
use zeke_ast::{language::Language, parser::{AstNode, SourceLocation}};
use crate::analyzer_interface::AnalyzerContext;
use std::collections::{HashMap, HashSet};

/// Helper function to create test analysis context
fn create_test_context(source_code: &str, language: Language) -> AnalyzerContext {
    let location = SourceLocation::new(1, 1, 0, 0);
    let ast_root = AstNode::new("root".to_string(), "root".to_string(), location);
    AnalyzerContext::new(ast_root, source_code.to_string(), language)
}

/// Helper function to get violation messages from analysis result
fn get_violation_messages(result: &crate::analyzer_interface::AnalysisResult) -> Vec<String> {
    result.violations.iter().map(|v| v.message.clone()).collect()
}

#[cfg(test)]
mod forbidden_suffix_tests {
    use super::*;

    #[test]
    fn test_forbidden_suffix_analyzer_creation() {
        let analyzer = ForbiddenSuffixAnalyzer::new();
        assert_eq!(analyzer.name(), "Forbidden Suffix Analyzer");
        assert_eq!(analyzer.version(), "1.0.0");
    }

    #[test]
    fn test_forbidden_suffix_detection_rust() {
        let mut analyzer = ForbiddenSuffixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let rust_code = r#"
fn my_function_new() {
    let variable_temp = 5;
}

fn helper_fixed(data: i32) -> i32 {
    data + 1
}

struct MyStruct_old {
    field: String,
}
"#;

        let context = create_test_context(rust_code, Language::Rust);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty(), "Should detect forbidden suffixes");
        
        // Check for specific violations
        assert!(messages.iter().any(|m| m.contains("my_function_new")));
        assert!(messages.iter().any(|m| m.contains("variable_temp")));
        assert!(messages.iter().any(|m| m.contains("helper_fixed")));
        assert!(messages.iter().any(|m| m.contains("MyStruct_old")));
    }

    #[test]
    fn test_forbidden_suffix_detection_javascript() {
        let mut analyzer = ForbiddenSuffixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let js_code = r#"
function processData_new() {
    const result_temp = getData();
    return result_temp;
}

const helper_v2 = () => {
    return "updated";
};

class MyClass_copy {
    constructor() {}
}
"#;

        let context = create_test_context(js_code, Language::JavaScript);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty());
        
        assert!(messages.iter().any(|m| m.contains("processData_new")));
        assert!(messages.iter().any(|m| m.contains("result_temp")));
        assert!(messages.iter().any(|m| m.contains("helper_v2")));
        assert!(messages.iter().any(|m| m.contains("MyClass_copy")));
    }

    #[test]
    fn test_forbidden_suffix_detection_python() {
        let mut analyzer = ForbiddenSuffixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let python_code = r#"
def calculate_new():
    data_backup = get_data()
    return data_backup + 1

def process_old(value):
    temp_2 = value * 2
    return temp_2

class Handler_fixed:
    pass
"#;

        let context = create_test_context(python_code, Language::Python);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty());
        
        assert!(messages.iter().any(|m| m.contains("calculate_new")));
        assert!(messages.iter().any(|m| m.contains("data_backup")));
        assert!(messages.iter().any(|m| m.contains("process_old")));
        assert!(messages.iter().any(|m| m.contains("temp_2")));
        assert!(messages.iter().any(|m| m.contains("Handler_fixed")));
    }

    #[test]
    fn test_clean_code_no_violations() {
        let mut analyzer = ForbiddenSuffixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let clean_code = r#"
fn calculate_total() {
    let user_data = fetch_user();
    user_data.amount
}

struct UserProfile {
    name: String,
    email: String,
}
"#;

        let context = create_test_context(clean_code, Language::Rust);
        let result = analyzer.analyze(&context).unwrap();
        
        assert!(result.violations.is_empty(), "Clean code should have no violations");
    }

    #[test]
    fn test_custom_suffix_config() {
        let mut custom_config = ForbiddenSuffixConfig::default();
        custom_config.forbidden_suffixes = vec!["_test".to_string(), "_demo".to_string()];
        
        let mut analyzer = ForbiddenSuffixAnalyzer::with_suffix_config(custom_config);
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let code = r#"
fn my_function_test() {}
fn another_function_demo() {}
fn clean_function() {}
"#;

        let context = create_test_context(code, Language::Rust);
        let result = analyzer.analyze(&context).unwrap();
        
        assert_eq!(result.violations.len(), 2);
        let messages = get_violation_messages(&result);
        assert!(messages.iter().any(|m| m.contains("my_function_test")));
        assert!(messages.iter().any(|m| m.contains("another_function_demo")));
    }

    #[test]
    fn test_language_support() {
        let analyzer = ForbiddenSuffixAnalyzer::new();
        
        assert!(analyzer.supports_language(&Language::Rust));
        assert!(analyzer.supports_language(&Language::JavaScript));
        assert!(analyzer.supports_language(&Language::TypeScript));
        assert!(analyzer.supports_language(&Language::Python));
    }
}

#[cfg(test)]
mod debug_prefix_tests {
    use super::*;

    #[test]
    fn test_debug_prefix_analyzer_creation() {
        let analyzer = DebugPrefixAnalyzer::new();
        assert_eq!(analyzer.name(), "Debug Prefix Analyzer");
        assert_eq!(analyzer.version(), "1.0.0");
    }

    #[test]
    fn test_debug_prefix_detection_rust() {
        let mut analyzer = DebugPrefixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let rust_code = r#"
fn test_helper() {
    let debug_flag = true;
}

fn debug_print(msg: &str) {
    println!("{}", msg);
}

fn tmp_calculation() -> i32 {
    let temp_value = 42;
    temp_value
}

struct experimental_feature {
    data: String,
}
"#;

        let context = create_test_context(rust_code, Language::Rust);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty());
        
        assert!(messages.iter().any(|m| m.contains("test_helper")));
        assert!(messages.iter().any(|m| m.contains("debug_flag")));
        assert!(messages.iter().any(|m| m.contains("debug_print")));
        assert!(messages.iter().any(|m| m.contains("tmp_calculation")));
        assert!(messages.iter().any(|m| m.contains("temp_value")));
        assert!(messages.iter().any(|m| m.contains("experimental_feature")));
    }

    #[test]
    fn test_debug_prefix_detection_javascript() {
        let mut analyzer = DebugPrefixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let js_code = r#"
function test_function() {
    const debug_mode = true;
    let tmp_data = {};
}

const experimental_api = () => {
    return "beta";
};

class demo_handler {
    constructor() {}
}
"#;

        let context = create_test_context(js_code, Language::JavaScript);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty());
        
        assert!(messages.iter().any(|m| m.contains("test_function")));
        assert!(messages.iter().any(|m| m.contains("debug_mode")));
        assert!(messages.iter().any(|m| m.contains("tmp_data")));
        assert!(messages.iter().any(|m| m.contains("experimental_api")));
        assert!(messages.iter().any(|m| m.contains("demo_handler")));
    }

    #[test]
    fn test_debug_prefix_detection_python() {
        let mut analyzer = DebugPrefixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let python_code = r#"
def test_calculation():
    debug_info = "testing"
    return debug_info

def hack_workaround():
    temp_fix = True
    return temp_fix

class sample_class:
    def __init__(self):
        self.quick_value = 1
"#;

        let context = create_test_context(python_code, Language::Python);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty());
        
        assert!(messages.iter().any(|m| m.contains("test_calculation")));
        assert!(messages.iter().any(|m| m.contains("debug_info")));
        assert!(messages.iter().any(|m| m.contains("hack_workaround")));
        assert!(messages.iter().any(|m| m.contains("temp_fix")));
        assert!(messages.iter().any(|m| m.contains("sample_class")));
        assert!(messages.iter().any(|m| m.contains("quick_value")));
    }

    #[test]
    fn test_clean_code_no_debug_prefixes() {
        let mut analyzer = DebugPrefixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let clean_code = r#"
fn calculate_average() {
    let user_score = 85;
    user_score
}

struct UserManager {
    active_users: Vec<String>,
}
"#;

        let context = create_test_context(clean_code, Language::Rust);
        let result = analyzer.analyze(&context).unwrap();
        
        assert!(result.violations.is_empty());
    }

    #[test]
    fn test_custom_prefix_config() {
        let mut custom_config = DebugPrefixConfig::default();
        custom_config.forbidden_prefixes = vec!["old_".to_string(), "legacy_".to_string()];
        
        let mut analyzer = DebugPrefixAnalyzer::with_prefix_config(custom_config);
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let code = r#"
fn old_function() {}
fn legacy_handler() {}
fn modern_function() {}
"#;

        let context = create_test_context(code, Language::Rust);
        let result = analyzer.analyze(&context).unwrap();
        
        assert_eq!(result.violations.len(), 2);
        let messages = get_violation_messages(&result);
        assert!(messages.iter().any(|m| m.contains("old_function")));
        assert!(messages.iter().any(|m| m.contains("legacy_handler")));
    }
}

#[cfg(test)]
mod convention_tests {
    use super::*;

    #[test]
    fn test_convention_analyzer_creation() {
        let analyzer = ConventionAnalyzer::new();
        assert_eq!(analyzer.name(), "Naming Convention Analyzer");
        assert_eq!(analyzer.version(), "1.0.0");
    }

    #[test]
    fn test_naming_convention_matching() {
        // Test snake_case
        let snake_case = NamingConvention::SnakeCase;
        assert!(snake_case.matches("my_function"));
        assert!(snake_case.matches("calculate_total"));
        assert!(!snake_case.matches("myFunction"));
        assert!(!snake_case.matches("MyFunction"));
        assert!(!snake_case.matches("_private"));
        assert!(!snake_case.matches("trailing_"));

        // Test camelCase
        let camel_case = NamingConvention::CamelCase;
        assert!(camel_case.matches("myFunction"));
        assert!(camel_case.matches("calculateTotal"));
        assert!(!camel_case.matches("MyFunction"));
        assert!(!camel_case.matches("my_function"));

        // Test PascalCase
        let pascal_case = NamingConvention::PascalCase;
        assert!(pascal_case.matches("MyFunction"));
        assert!(pascal_case.matches("CalculateTotal"));
        assert!(!pascal_case.matches("myFunction"));
        assert!(!pascal_case.matches("my_function"));

        // Test SCREAMING_SNAKE_CASE
        let screaming_snake = NamingConvention::ScreamingSnakeCase;
        assert!(screaming_snake.matches("MAX_SIZE"));
        assert!(screaming_snake.matches("DEFAULT_PORT"));
        assert!(!screaming_snake.matches("max_size"));
        assert!(!screaming_snake.matches("MaxSize"));
    }

    #[test]
    fn test_rust_naming_conventions() {
        let mut analyzer = ConventionAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let rust_code = r#"
fn myFunction() {}           // Should be snake_case
fn proper_function() {}      // Correct
const maxSize: i32 = 100;   // Should be SCREAMING_SNAKE_CASE
const MAX_SIZE: i32 = 100;  // Correct
struct myStruct {}          // Should be PascalCase
struct MyStruct {}          // Correct
let BadVariable = 1;        // Should be snake_case
let good_variable = 1;      // Correct
"#;

        let context = create_test_context(rust_code, Language::Rust);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty());
        
        // Check for violations
        assert!(messages.iter().any(|m| m.contains("myFunction") && m.contains("snake_case")));
        assert!(messages.iter().any(|m| m.contains("myStruct") && m.contains("PascalCase")));
        assert!(messages.iter().any(|m| m.contains("BadVariable") && m.contains("snake_case")));
        
        // Should not flag correct names
        assert!(!messages.iter().any(|m| m.contains("proper_function")));
        assert!(!messages.iter().any(|m| m.contains("MyStruct")));
        assert!(!messages.iter().any(|m| m.contains("good_variable")));
    }

    #[test]
    fn test_javascript_naming_conventions() {
        let mut analyzer = ConventionAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let js_code = r#"
function my_function() {}        // Should be camelCase
function properFunction() {}     // Correct
const max_size = 100;           // Should be camelCase or SCREAMING_SNAKE_CASE
const MAX_SIZE = 100;           // Correct
class my_class {}               // Should be PascalCase
class MyClass {}                // Correct
let bad_variable = 1;           // Should be camelCase
let goodVariable = 1;           // Correct
"#;

        let context = create_test_context(js_code, Language::JavaScript);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty());
        
        // Check for violations
        assert!(messages.iter().any(|m| m.contains("my_function") && m.contains("camelCase")));
        assert!(messages.iter().any(|m| m.contains("my_class") && m.contains("PascalCase")));
        assert!(messages.iter().any(|m| m.contains("bad_variable") && m.contains("camelCase")));
        
        // Should not flag correct names
        assert!(!messages.iter().any(|m| m.contains("properFunction")));
        assert!(!messages.iter().any(|m| m.contains("MyClass")));
        assert!(!messages.iter().any(|m| m.contains("goodVariable")));
    }

    #[test]
    fn test_python_naming_conventions() {
        let mut analyzer = ConventionAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let python_code = r#"
def myFunction():               # Should be snake_case
    pass

def proper_function():          # Correct
    pass

class my_class:                 # Should be PascalCase
    pass

class MyClass:                  # Correct
    pass

badVariable = 1                 # Should be snake_case
good_variable = 1               # Correct
MAX_SIZE = 100                  # Correct constant
"#;

        let context = create_test_context(python_code, Language::Python);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(!messages.is_empty());
        
        // Check for violations
        assert!(messages.iter().any(|m| m.contains("myFunction") && m.contains("snake_case")));
        assert!(messages.iter().any(|m| m.contains("my_class") && m.contains("PascalCase")));
        assert!(messages.iter().any(|m| m.contains("badVariable") && m.contains("snake_case")));
        
        // Should not flag correct names
        assert!(!messages.iter().any(|m| m.contains("proper_function")));
        assert!(!messages.iter().any(|m| m.contains("MyClass")));
        assert!(!messages.iter().any(|m| m.contains("good_variable")));
    }

    #[test]
    fn test_custom_convention_config() {
        let mut custom_config = ConventionConfig::default();
        // Override Rust functions to use camelCase instead of snake_case
        custom_config.function_conventions.insert(Language::Rust, NamingConvention::CamelCase);
        
        let mut analyzer = ConventionAnalyzer::with_convention_config(custom_config);
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let rust_code = r#"
fn my_function() {}      // Now this should be flagged (expecting camelCase)
fn myFunction() {}       // This should be correct now
"#;

        let context = create_test_context(rust_code, Language::Rust);
        let result = analyzer.analyze(&context).unwrap();
        
        let messages = get_violation_messages(&result);
        assert!(messages.iter().any(|m| m.contains("my_function") && m.contains("camelCase")));
        assert!(!messages.iter().any(|m| m.contains("myFunction")));
    }

    #[test]
    fn test_unsupported_language() {
        let mut analyzer = ConventionAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        // Create context with a language that has no conventions configured
        let context = create_test_context("some code", Language::Rust);
        
        // Create custom config without Rust support
        let empty_config = ConventionConfig {
            function_conventions: HashMap::new(),
            variable_conventions: HashMap::new(), 
            constant_conventions: HashMap::new(),
            type_conventions: HashMap::new(),
            severity: crate::analyzer_interface::ViolationSeverity::Warning,
            enabled_languages: HashSet::new(),
        };
        
        let mut empty_analyzer = ConventionAnalyzer::with_convention_config(empty_config);
        empty_analyzer.initialize(&config).unwrap();
        
        let result = empty_analyzer.analyze(&context).unwrap();
        
        // Should return empty result for unsupported language
        assert!(result.violations.is_empty());
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_analyzer_performance_metrics() {
        let mut analyzer = ForbiddenSuffixAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let code = "fn test_function_new() { let temp_var = 5; }";
        let context = create_test_context(code, Language::Rust);
        
        let result = analyzer.analyze(&context).unwrap();
        
        // Check that metrics are collected
        assert!(result.metrics.analysis_time_ms >= 0.0);
        assert!(result.metrics.nodes_analyzed > 0);
        assert!(result.metrics.memory_bytes >= 0);
    }

    #[test]
    fn test_analyzer_capabilities() {
        let suffix_analyzer = ForbiddenSuffixAnalyzer::new();
        let prefix_analyzer = DebugPrefixAnalyzer::new();
        let convention_analyzer = ConventionAnalyzer::new();

        // Test capabilities
        for analyzer in [&suffix_analyzer as &dyn Analyzer, &prefix_analyzer, &convention_analyzer] {
            let capabilities = analyzer.capabilities();
            
            assert!(!capabilities.supported_languages.is_empty());
            assert!(capabilities.supports_parallel);
            assert!(!capabilities.categories.is_empty());
            assert!(capabilities.performance_cost > 0 && capabilities.performance_cost <= 5);
        }
    }

    #[test]
    fn test_analyzer_shutdown() {
        let mut analyzers: Vec<Box<dyn Analyzer>> = vec![
            Box::new(ForbiddenSuffixAnalyzer::new()),
            Box::new(DebugPrefixAnalyzer::new()),
            Box::new(ConventionAnalyzer::new()),
        ];

        for analyzer in &mut analyzers {
            let config = AnalyzerConfig::default();
            analyzer.initialize(&config).unwrap();
            analyzer.shutdown().unwrap();
        }
    }

    #[test]
    fn test_complex_code_analysis() {
        let mut suffix_analyzer = ForbiddenSuffixAnalyzer::new();
        let mut prefix_analyzer = DebugPrefixAnalyzer::new();
        let mut convention_analyzer = ConventionAnalyzer::new();
        
        let config = AnalyzerConfig::default();
        suffix_analyzer.initialize(&config).unwrap();
        prefix_analyzer.initialize(&config).unwrap();
        convention_analyzer.initialize(&config).unwrap();

        let complex_rust_code = r#"
// This code has multiple naming issues
fn badFunction_new() {          // camelCase + forbidden suffix
    let debug_temp = 5;         // debug prefix + forbidden suffix
    let BadVariable = 10;       // PascalCase variable
    
    struct temp_struct_old {    // forbidden prefix + suffix
        field_new: String,      // forbidden suffix
    }
    
    const max_size = 100;       // should be SCREAMING_SNAKE_CASE
}

fn test_helper_fixed() {        // debug prefix + forbidden suffix
    experimental_feature();     // debug prefix call
}
"#;

        let context = create_test_context(complex_rust_code, Language::Rust);
        
        // Run all analyzers
        let suffix_result = suffix_analyzer.analyze(&context).unwrap();
        let prefix_result = prefix_analyzer.analyze(&context).unwrap();
        let convention_result = convention_analyzer.analyze(&context).unwrap();
        
        // Each analyzer should find violations
        assert!(!suffix_result.violations.is_empty(), "Should find suffix violations");
        assert!(!prefix_result.violations.is_empty(), "Should find prefix violations");
        assert!(!convention_result.violations.is_empty(), "Should find convention violations");
        
        // Total violations should be substantial
        let total_violations = suffix_result.violations.len() + 
                              prefix_result.violations.len() + 
                              convention_result.violations.len();
        assert!(total_violations >= 6, "Should find multiple violations across analyzers");
    }
}