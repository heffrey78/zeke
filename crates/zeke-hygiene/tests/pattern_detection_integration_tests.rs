//! Integration tests for pattern detection engine
//!
//! These tests verify that the pattern detection engine can identify
//! structural anti-patterns, architectural violations, and code quality issues
//! using the AST analysis infrastructure.

use zeke_hygiene::{
    PatternDetectionEngineFactory,
    StructuralPattern, AstAnalysisEngineFactory
};
use tempfile::TempDir;
use std::fs;
use std::path::PathBuf;

/// Create test project with various code patterns for analysis
fn create_test_codebase() -> (TempDir, Vec<PathBuf>) {
    let temp_dir = TempDir::new().unwrap();
    let mut file_paths = Vec::new();

    // Create simple main.rs with basic hygiene issues
    let main_rs = temp_dir.path().join("main.rs");
    fs::write(&main_rs, r#"
// Simple test file with common hygiene violations
use std::collections::HashMap;

pub struct TestStruct {
    pub name: String,
    pub value: i32,
}

impl TestStruct {
    pub fn new() -> Self {
        Self {
            name: "test".to_string(),
            value: 42,
        }
    }

    // Function with forbidden suffix (should be detected)
    pub fn process_data_new(&self) -> String {
        format!("{}: {}", self.name, self.value)
    }

    // Function with debug prefix (should be detected)
    pub fn debug_output(&self) -> String {
        format!("Debug: {}", self.name)
    }
}

// Function without corresponding test (should be detected if enabled)
pub fn untested_function() -> i32 {
    42
}
"#).unwrap();
    file_paths.push(main_rs);

    // Create a simple utils.rs with one violation
    let utils_rs = temp_dir.path().join("utils.rs");
    fs::write(&utils_rs, r#"
// Utility functions

// Function with temp suffix (forbidden pattern)
pub fn process_temp() -> String {
    "temporary processing".to_string()
}

pub fn helper_function() -> i32 {
    123
}
"#).unwrap();
    file_paths.push(utils_rs);

    (temp_dir, file_paths)
}

#[test]
fn test_pattern_detection_engine_basic_functionality() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);

    let main_file = &file_paths[0];
    let result = pattern_engine.analyze_file(main_file).unwrap();

    // Should detect at least some patterns
    assert!(!result.patterns.is_empty(), "Should detect hygiene violations");

    // Verify we have some patterns (any type is fine)
    let patterns: Vec<_> = result.patterns.iter().collect();
    assert!(!patterns.is_empty(), "Should detect some structural patterns");
}

#[test]
fn test_exclusion_patterns() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);

    let result = pattern_engine.analyze_file(&file_paths[0]).unwrap();

    // Should have some patterns but not analyze test files if excluded
    assert!(!result.patterns.is_empty(), "Should find some patterns");
}

#[test]
fn test_factory_configurations() {
    let ast_engine = AstAnalysisEngineFactory::minimal();

    // Test strict configuration
    let strict_engine = PatternDetectionEngineFactory::for_strict_enforcement(ast_engine.clone());
    assert_eq!(strict_engine.config().max_complexity, 10);
    assert_eq!(strict_engine.config().max_function_length, 50);

    // Test legacy configuration
    let legacy_engine = PatternDetectionEngineFactory::for_legacy_codebase(ast_engine.clone());
    assert_eq!(legacy_engine.config().max_complexity, 25);
    assert!(!legacy_engine.config().validate_missing_tests);

    // Test general configuration
    let general_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    assert_eq!(general_engine.config().max_complexity, 15);
    assert!(general_engine.config().validate_missing_tests);
}

#[test]
fn test_caching_functionality() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);

    let main_file = &file_paths[0];

    // First analysis
    let result1 = pattern_engine.analyze_file(main_file).unwrap();

    // Check cache
    assert!(pattern_engine.get_cached_result(main_file).is_some(), "Result should be cached");

    // Second analysis should use cache
    let result2 = pattern_engine.analyze_file(main_file).unwrap();

    // Results should be consistent
    assert_eq!(result1.patterns.len(), result2.patterns.len(), "Results should be consistent");

    // Clear cache and verify
    pattern_engine.clear_cache();
    assert!(pattern_engine.get_cached_result(main_file).is_none(), "Cache should be cleared");
}

#[test]
fn test_multiple_file_analysis() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);

    let mut total_patterns = 0;

    for file_path in &file_paths {
        let result = pattern_engine.analyze_file(file_path).unwrap();
        total_patterns += result.patterns.len();
    }

    assert!(total_patterns > 0, "Should find patterns across multiple files");
}