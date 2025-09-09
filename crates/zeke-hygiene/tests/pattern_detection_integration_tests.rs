//! Integration tests for Core Pattern Detection Engine
//!
//! These tests verify that the pattern detection engine correctly identifies
//! structural anti-patterns, architectural violations, and code quality issues
//! using the AST analysis infrastructure.

use zeke_hygiene::{
    PatternDetectionEngine, PatternDetectionEngineFactory, PatternDetectionConfig,
    StructuralPattern, AstAnalysisEngineFactory
};
use tempfile::TempDir;
use std::fs;
use std::path::PathBuf;

/// Create test project with various code patterns for analysis
fn create_test_codebase() -> (TempDir, Vec<PathBuf>) {
    let temp_dir = TempDir::new().unwrap();
    let mut file_paths = Vec::new();
    
    // Create main.rs with various structural issues
    let main_rs = temp_dir.path().join("main.rs");
    fs::write(&main_rs, r#"
use std::collections::HashMap;
use std::io::{Read, Write}; // Unused import
use regex::Regex; // Another potentially unused import

// Large struct that should trigger size warnings
pub struct LargeDataProcessor {
    pub config: HashMap<String, String>,
    pub cache: HashMap<String, Vec<u8>>,
    pub temp_storage: Vec<String>,
    pub error_log: Vec<String>,
    pub debug_info: HashMap<String, String>,
    pub metadata: Vec<HashMap<String, String>>,
    pub counters: HashMap<String, usize>,
    pub flags: HashMap<String, bool>,
    pub timestamps: Vec<u64>,
    pub user_data: HashMap<String, serde_json::Value>,
    pub system_state: SystemState,
    pub performance_metrics: PerformanceMetrics,
    pub validation_rules: Vec<ValidationRule>,
    pub transformation_pipeline: Vec<TransformStep>,
    pub output_formatters: HashMap<String, Box<dyn OutputFormatter>>,
}

#[derive(Debug)]
pub struct SystemState {
    pub is_active: bool,
    pub last_update: u64,
    pub error_count: usize,
}

#[derive(Debug)]
pub struct PerformanceMetrics {
    pub execution_time: f64,
    pub memory_usage: usize,
    pub cache_hits: usize,
}

#[derive(Debug)]
pub struct ValidationRule {
    pub name: String,
    pub pattern: String,
    pub severity: String,
}

#[derive(Debug)]
pub struct TransformStep {
    pub name: String,
    pub function: String,
    pub order: usize,
}

pub trait OutputFormatter {
    fn format(&self, data: &str) -> String;
}

impl LargeDataProcessor {
    pub fn new() -> Self {
        Self {
            config: HashMap::new(),
            cache: HashMap::new(),
            temp_storage: Vec::new(),
            error_log: Vec::new(),
            debug_info: HashMap::new(),
            metadata: Vec::new(),
            counters: HashMap::new(),
            flags: HashMap::new(),
            timestamps: Vec::new(),
            user_data: HashMap::new(),
            system_state: SystemState {
                is_active: false,
                last_update: 0,
                error_count: 0,
            },
            performance_metrics: PerformanceMetrics {
                execution_time: 0.0,
                memory_usage: 0,
                cache_hits: 0,
            },
            validation_rules: Vec::new(),
            transformation_pipeline: Vec::new(),
            output_formatters: HashMap::new(),
        }
    }
    
    // Overly complex function that should trigger complexity warnings
    pub fn process_data_with_high_complexity(&mut self, input: &str) -> Result<String, Box<dyn std::error::Error>> {
        let mut result = String::new();
        
        // High cyclomatic complexity with many branching paths
        if input.is_empty() {
            return Err("Input is empty".into());
        } else if input.len() < 10 {
            if input.starts_with("test") {
                if input.contains("_") {
                    if input.ends_with("data") {
                        result = "test_data_processed".to_string();
                    } else if input.ends_with("info") {
                        result = "test_info_processed".to_string();
                    } else {
                        result = "test_other_processed".to_string();
                    }
                } else {
                    result = "test_simple_processed".to_string();
                }
            } else if input.starts_with("config") {
                if self.config.contains_key("mode") {
                    match self.config.get("mode").unwrap().as_str() {
                        "debug" => result = "config_debug_processed".to_string(),
                        "release" => result = "config_release_processed".to_string(),
                        "test" => result = "config_test_processed".to_string(),
                        _ => result = "config_unknown_processed".to_string(),
                    }
                } else {
                    result = "config_no_mode_processed".to_string();
                }
            } else {
                result = "short_other_processed".to_string();
            }
        } else if input.len() < 50 {
            if input.contains("json") {
                match serde_json::from_str::<serde_json::Value>(input) {
                    Ok(json_value) => {
                        if json_value.is_object() {
                            if json_value.get("type").is_some() {
                                match json_value.get("type").unwrap().as_str() {
                                    Some("user") => result = "json_user_processed".to_string(),
                                    Some("system") => result = "json_system_processed".to_string(),
                                    Some("config") => result = "json_config_processed".to_string(),
                                    _ => result = "json_unknown_type_processed".to_string(),
                                }
                            } else {
                                result = "json_no_type_processed".to_string();
                            }
                        } else if json_value.is_array() {
                            result = "json_array_processed".to_string();
                        } else {
                            result = "json_primitive_processed".to_string();
                        }
                    }
                    Err(_) => result = "json_invalid_processed".to_string(),
                }
            } else if input.contains("xml") {
                // Simulate XML processing complexity
                if input.contains("<?xml") {
                    if input.contains("version=\"1.0\"") {
                        if input.contains("encoding=\"utf-8\"") {
                            result = "xml_utf8_processed".to_string();
                        } else {
                            result = "xml_other_encoding_processed".to_string();
                        }
                    } else {
                        result = "xml_other_version_processed".to_string();
                    }
                } else {
                    result = "xml_fragment_processed".to_string();
                }
            } else {
                result = "medium_text_processed".to_string();
            }
        } else {
            // Long input processing with more complexity
            let words: Vec<&str> = input.split_whitespace().collect();
            if words.len() > 100 {
                if words.iter().any(|w| w.contains("error")) {
                    if words.iter().any(|w| w.contains("critical")) {
                        result = "long_critical_error_processed".to_string();
                    } else if words.iter().any(|w| w.contains("warning")) {
                        result = "long_warning_error_processed".to_string();
                    } else {
                        result = "long_simple_error_processed".to_string();
                    }
                } else if words.iter().any(|w| w.contains("success")) {
                    result = "long_success_processed".to_string();
                } else {
                    result = "long_neutral_processed".to_string();
                }
            } else {
                result = "long_short_words_processed".to_string();
            }
        }
        
        // Additional complexity with validation
        if !result.is_empty() {
            if self.validation_rules.iter().any(|rule| result.contains(&rule.name)) {
                if self.validation_rules.len() > 5 {
                    result = format!("{}_validated_complex", result);
                } else {
                    result = format!("{}_validated_simple", result);
                }
            }
        }
        
        // Update metrics
        self.performance_metrics.execution_time += 1.0;
        self.counters.entry("processed".to_string()).and_modify(|e| *e += 1).or_insert(1);
        
        Ok(result)
    }
    
    // Long function that should trigger length warnings (100+ lines)
    pub fn very_long_function_that_does_too_much(&mut self) -> String {
        let mut output = String::new();
        
        // Line 1
        output.push_str("Starting very long function\n");
        // Line 2
        self.system_state.is_active = true;
        // Line 3
        self.system_state.last_update = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        // Line 4-10: Initialization
        self.config.insert("mode".to_string(), "processing".to_string());
        self.config.insert("version".to_string(), "1.0.0".to_string());
        self.config.insert("debug".to_string(), "true".to_string());
        self.flags.insert("initialized".to_string(), true);
        self.flags.insert("validated".to_string(), false);
        self.counters.insert("operations".to_string(), 0);
        self.temp_storage.clear();
        // Line 11-20: First processing phase
        for i in 0..10 {
            self.temp_storage.push(format!("item_{}", i));
            self.counters.entry("operations".to_string()).and_modify(|e| *e += 1);
            if i % 2 == 0 {
                self.cache.insert(format!("cache_key_{}", i), vec![i as u8; 10]);
            }
            output.push_str(&format!("Processed item {}\n", i));
        }
        // Line 21-30: Validation phase
        for item in &self.temp_storage {
            if item.contains("5") {
                self.validation_rules.push(ValidationRule {
                    name: item.clone(),
                    pattern: "contains_five".to_string(),
                    severity: "low".to_string(),
                });
            }
            if item.len() > 6 {
                self.error_log.push(format!("Item too long: {}", item));
            }
            output.push_str(&format!("Validated: {}\n", item));
        }
        // Line 31-40: Metadata processing
        for (key, value) in &self.config {
            let mut metadata = HashMap::new();
            metadata.insert("config_key".to_string(), key.clone());
            metadata.insert("config_value".to_string(), value.clone());
            metadata.insert("timestamp".to_string(), self.system_state.last_update.to_string());
            self.metadata.push(metadata);
            output.push_str(&format!("Metadata for {}: {}\n", key, value));
        }
        // Line 41-50: Performance tracking
        self.performance_metrics.memory_usage = self.temp_storage.len() * 50;
        self.performance_metrics.cache_hits = self.cache.len();
        for _ in 0..10 {
            self.timestamps.push(std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64);
        }
        // Line 51-60: User data processing
        for i in 0..10 {
            let user_key = format!("user_{}", i);
            let user_value = serde_json::json!({
                "id": i,
                "name": format!("User {}", i),
                "active": i % 3 == 0
            });
            self.user_data.insert(user_key.clone(), user_value);
            output.push_str(&format!("User data: {}\n", user_key));
        }
        // Line 61-70: Debug information
        for (key, value) in &self.user_data {
            self.debug_info.insert(
                format!("debug_{}", key),
                format!("Debug info for {}: {:?}", key, value)
            );
        }
        // Line 71-80: Transform pipeline setup
        for i in 0..10 {
            self.transformation_pipeline.push(TransformStep {
                name: format!("step_{}", i),
                function: format!("transform_{}", i),
                order: i,
            });
        }
        // Line 81-90: Final processing
        self.flags.insert("validated".to_string(), true);
        self.flags.insert("processed".to_string(), true);
        output.push_str("All validation rules applied\n");
        output.push_str("All transforms configured\n");
        output.push_str("All user data processed\n");
        output.push_str("All metadata generated\n");
        output.push_str("All debug info created\n");
        output.push_str("All performance metrics updated\n");
        output.push_str("All cache entries created\n");
        output.push_str("All temporary storage processed\n");
        // Line 91-100: Cleanup and finalization
        self.system_state.is_active = false;
        self.performance_metrics.execution_time = self.timestamps.len() as f64;
        output.push_str("Function execution completed\n");
        output.push_str("System state updated\n");
        output.push_str("Performance metrics finalized\n");
        output.push_str("Ready for next operation\n");
        output.push_str("Very long function finished\n");
        
        output
    }
    
    // Public function with no tests - should be flagged
    pub fn process_user_input(&self, input: &str) -> String {
        format!("Processed: {}", input)
    }
    
    // Another public function with no tests
    pub fn validate_configuration(&self) -> bool {
        !self.config.is_empty()
    }
    
    // Potentially orphaned function - public but may not be used
    pub fn legacy_data_converter(&self, data: &[u8]) -> Vec<String> {
        data.iter().map(|b| format!("{:02x}", b)).collect()
    }
}

fn main() {
    let mut processor = LargeDataProcessor::new();
    println!("Processor created");
    
    let result = processor.process_data_with_high_complexity("test_data").unwrap();
    println!("Result: {}", result);
    
    let long_result = processor.very_long_function_that_does_too_much();
    println!("Long result: {}", long_result);
}
"#).unwrap();
    file_paths.push(main_rs);
    
    // Create utils.rs with circular dependency potential
    let utils_rs = temp_dir.path().join("utils.rs");
    fs::write(&utils_rs, r#"
use crate::main::{LargeDataProcessor}; // Potential circular dependency
use std::collections::HashMap;

pub struct UtilityHelper {
    processor: Option<LargeDataProcessor>,
    cache: HashMap<String, String>,
}

impl UtilityHelper {
    pub fn new() -> Self {
        Self {
            processor: None,
            cache: HashMap::new(),
        }
    }
    
    // Function with moderate complexity
    pub fn process_with_conditions(&mut self, input: &str, mode: &str) -> String {
        if input.is_empty() {
            return "empty".to_string();
        }
        
        match mode {
            "strict" => {
                if input.len() > 100 {
                    if input.contains("error") {
                        "strict_error_long".to_string()
                    } else if input.contains("warning") {
                        "strict_warning_long".to_string()
                    } else {
                        "strict_long".to_string()
                    }
                } else {
                    "strict_short".to_string()
                }
            },
            "lenient" => {
                if input.contains("test") || input.contains("debug") {
                    "lenient_test".to_string()
                } else {
                    "lenient_normal".to_string()
                }
            },
            _ => "unknown_mode".to_string()
        }
    }
    
    // Orphaned function - not referenced elsewhere
    pub fn unused_formatter(&self, data: &str) -> String {
        format!("FORMATTED: {}", data.to_uppercase())
    }
}
"#).unwrap();
    file_paths.push(utils_rs);
    
    // Create config.rs with some issues
    let config_rs = temp_dir.path().join("config.rs");
    fs::write(&config_rs, r#"
use serde::{Serialize, Deserialize};
use std::fs; // Potentially unused
use std::io::{self, BufRead, BufReader}; // Potentially unused

#[derive(Debug, Serialize, Deserialize)]
pub struct AppConfig {
    pub database_url: String,
    pub api_key: String,
    pub debug_mode: bool,
    pub cache_size: usize,
    pub timeout_ms: u64,
}

impl AppConfig {
    pub fn new() -> Self {
        Self {
            database_url: "localhost:5432".to_string(),
            api_key: "default".to_string(),
            debug_mode: false,
            cache_size: 1000,
            timeout_ms: 5000,
        }
    }
    
    // Public function without tests
    pub fn load_from_file(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        let config: Self = serde_json::from_str(&content)?;
        Ok(config)
    }
    
    // Another public function without tests
    pub fn save_to_file(&self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self::new()
    }
}
"#).unwrap();
    file_paths.push(config_rs);
    
    // Create a test file to verify test detection works
    let test_rs = temp_dir.path().join("tests.rs");
    fs::write(&test_rs, r#"
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_app_config_creation() {
        let config = AppConfig::new();
        assert!(!config.debug_mode);
        assert_eq!(config.cache_size, 1000);
    }
    
    // This is in a test file, so functions here shouldn't trigger missing test warnings
    fn helper_function() -> String {
        "test helper".to_string()
    }
}
"#).unwrap();
    file_paths.push(test_rs);
    
    (temp_dir, file_paths)
}

#[test]
fn test_pattern_detection_engine_basic_functionality() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    // Analyze the main file which should have many issues
    let main_file = &file_paths[0]; // main.rs
    let result = pattern_engine.analyze_file(main_file).unwrap();
    
    // Should detect various patterns
    assert!(!result.patterns.is_empty(), "Should detect structural patterns");
    assert!(result.metrics.analysis_time_ms > 0.0, "Should record analysis time");
    assert!(result.metrics.nodes_analyzed > 0, "Should analyze AST nodes");
    
    // Should detect complexity issues
    let complexity_patterns: Vec<_> = result.patterns.iter()
        .filter(|p| matches!(p.pattern_type, StructuralPattern::ExcessiveComplexity))
        .collect();
    assert!(!complexity_patterns.is_empty(), "Should detect high complexity");
    
    // Should detect long functions
    let long_function_patterns: Vec<_> = result.patterns.iter()
        .filter(|p| matches!(p.pattern_type, StructuralPattern::LongFunction))
        .collect();
    assert!(!long_function_patterns.is_empty(), "Should detect long functions");
    
    // Should detect large classes
    let large_class_patterns: Vec<_> = result.patterns.iter()
        .filter(|p| matches!(p.pattern_type, StructuralPattern::LargeClass))
        .collect();
    assert!(!large_class_patterns.is_empty(), "Should detect large structs");
}

#[test]
fn test_missing_tests_detection() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    // Analyze config.rs which has public functions without tests
    let config_file = &file_paths[2]; // config.rs
    let result = pattern_engine.analyze_file(config_file).unwrap();
    
    // Should detect missing tests
    let missing_test_patterns: Vec<_> = result.patterns.iter()
        .filter(|p| matches!(p.pattern_type, StructuralPattern::MissingTests))
        .collect();
    
    // Should find at least one missing test (load_from_file, save_to_file)
    assert!(!missing_test_patterns.is_empty(), "Should detect missing tests for public functions");
    
    for pattern in missing_test_patterns {
        assert!(pattern.details.contains("does not have a corresponding unit test"));
        assert!(pattern.suggestion.is_some());
    }
}

#[test]
fn test_test_file_exclusion() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    // Analyze the test file - should not trigger missing test warnings
    let test_file = &file_paths[3]; // tests.rs
    let result = pattern_engine.analyze_file(test_file).unwrap();
    
    // Should not detect missing tests in test files
    let missing_test_patterns: Vec<_> = result.patterns.iter()
        .filter(|p| matches!(p.pattern_type, StructuralPattern::MissingTests))
        .collect();
    
    // Test files should not trigger missing test violations
    assert!(missing_test_patterns.is_empty(), "Should not require tests for functions in test files");
}

#[test]
fn test_complexity_metrics_calculation() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    let main_file = &file_paths[0]; // main.rs
    let result = pattern_engine.analyze_file(main_file).unwrap();
    
    // Should calculate meaningful complexity metrics
    assert!(result.metrics.complexity_metrics.function_count > 0, "Should count functions");
    assert!(result.metrics.complexity_metrics.class_count > 0, "Should count structs/classes");
    assert!(result.metrics.complexity_metrics.lines_of_code > 100, "Should count lines of code");
    assert!(result.metrics.complexity_metrics.cyclomatic_complexity > 0, "Should calculate complexity");
}

#[test]
fn test_pattern_confidence_levels() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    let main_file = &file_paths[0]; // main.rs
    let result = pattern_engine.analyze_file(main_file).unwrap();
    
    // All patterns should have reasonable confidence levels
    for pattern in &result.patterns {
        assert!(pattern.confidence >= 0.0 && pattern.confidence <= 1.0, 
               "Confidence should be between 0.0 and 1.0, got {}", pattern.confidence);
        assert!(!pattern.details.is_empty(), "Pattern should have description");
    }
}

#[test]
fn test_factory_configurations() {
    let ast_engine = AstAnalysisEngineFactory::minimal();
    
    // Test strict configuration
    let mut strict_engine = PatternDetectionEngineFactory::for_strict_enforcement(ast_engine.clone());
    assert_eq!(strict_engine.config.max_complexity, 10);
    assert_eq!(strict_engine.config.max_function_length, 50);
    
    // Test legacy configuration
    let mut legacy_engine = PatternDetectionEngineFactory::for_legacy_codebase(ast_engine.clone());
    assert_eq!(legacy_engine.config.max_complexity, 25);
    assert!(!legacy_engine.config.validate_missing_tests);
    
    // Test general configuration
    let mut general_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    assert_eq!(general_engine.config.max_complexity, 15);
    assert!(general_engine.config.validate_missing_tests);
}

#[test]
fn test_multiple_file_analysis() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    // Analyze multiple files and get combined report
    let rust_files: Vec<_> = file_paths.into_iter()
        .filter(|p| p.extension().map(|e| e.to_str()) == Some(Some("rs")))
        .collect();
    
    let report = pattern_engine.analyze_files(&rust_files).unwrap();
    
    // Should have violations from multiple files
    assert!(!report.violations.is_empty(), "Should find violations across files");
    assert!(report.error_count + report.warning_count + report.info_count > 0, 
           "Should categorize violations by severity");
    
    // Should have violations from different categories
    let categories: std::collections::HashSet<_> = report.violations.iter()
        .map(|v| v.category.clone())
        .collect();
    
    assert!(categories.contains("structural"), "Should have structural violations");
}

#[test]
fn test_exclusion_patterns() {
    let temp_dir = TempDir::new().unwrap();
    
    // Create file in excluded path
    let excluded_dir = temp_dir.path().join("target").join("debug");
    fs::create_dir_all(&excluded_dir).unwrap();
    let excluded_file = excluded_dir.join("excluded.rs");
    fs::write(&excluded_file, "pub fn should_be_ignored() {}").unwrap();
    
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    let result = pattern_engine.analyze_file(&excluded_file).unwrap();
    
    // Should be excluded from analysis
    assert!(result.patterns.is_empty(), "Excluded files should not be analyzed");
    assert!(!result.warnings.is_empty(), "Should have exclusion warning");
    assert!(result.warnings[0].contains("excluded"), "Should indicate file was excluded");
}

#[test]
fn test_caching_functionality() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    let main_file = &file_paths[0];
    
    // First analysis
    let start = std::time::Instant::now();
    let result1 = pattern_engine.analyze_file(main_file).unwrap();
    let first_duration = start.elapsed();
    
    // Check cache
    assert!(pattern_engine.get_cached_result(main_file).is_some(), "Result should be cached");
    
    // Second analysis should use cache (though our current implementation re-analyzes)
    let start = std::time::Instant::now();
    let result2 = pattern_engine.analyze_file(main_file).unwrap();
    let second_duration = start.elapsed();
    
    // Results should be consistent
    assert_eq!(result1.patterns.len(), result2.patterns.len(), "Results should be consistent");
    
    // Clear cache and verify
    pattern_engine.clear_cache();
    assert!(pattern_engine.get_cached_result(main_file).is_none(), "Cache should be cleared");
}

#[test]
fn test_pattern_context_information() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::minimal();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    let main_file = &file_paths[0];
    let result = pattern_engine.analyze_file(main_file).unwrap();
    
    // Check that patterns have context information
    for pattern in &result.patterns {
        assert!(!pattern.context.is_empty() || matches!(pattern.pattern_type, StructuralPattern::CircularDependency), 
               "Most patterns should have context information");
        
        match pattern.pattern_type {
            StructuralPattern::ExcessiveComplexity => {
                assert!(pattern.context.contains_key("function_name"), "Complexity pattern should have function name");
                assert!(pattern.context.contains_key("complexity"), "Complexity pattern should have complexity value");
            },
            StructuralPattern::LongFunction => {
                assert!(pattern.context.contains_key("function_name"), "Long function pattern should have function name");
                assert!(pattern.context.contains_key("line_count"), "Long function pattern should have line count");
            },
            StructuralPattern::MissingTests => {
                assert!(pattern.context.contains_key("function_name"), "Missing test pattern should have function name");
            },
            _ => {} // Other patterns may have different context requirements
        }
    }
}

#[test]
fn test_structural_pattern_descriptions() {
    use zeke_hygiene::StructuralPattern;
    
    // Verify all patterns have descriptions
    let patterns = [
        StructuralPattern::OrphanedCode,
        StructuralPattern::MissingTests,
        StructuralPattern::ExcessiveComplexity,
        StructuralPattern::LongFunction,
        StructuralPattern::LargeClass,
        StructuralPattern::CircularDependency,
        StructuralPattern::UnusedImports,
        StructuralPattern::DeadCode,
        StructuralPattern::DuplicateLogic,
        StructuralPattern::ArchitecturalViolation,
    ];
    
    for pattern in patterns {
        assert!(!pattern.description().is_empty(), 
               "Pattern {:?} should have description", pattern);
        
        // Verify severity makes sense
        let severity = pattern.default_severity();
        assert!(matches!(severity, 
                        zeke_hygiene::violations::RuleSeverity::Error |
                        zeke_hygiene::violations::RuleSeverity::Warning |
                        zeke_hygiene::violations::RuleSeverity::Info), 
               "Pattern {:?} should have valid severity", pattern);
    }
}

#[test]
fn test_real_time_analysis_performance() {
    let (_temp_dir, file_paths) = create_test_codebase();
    let ast_engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let mut pattern_engine = PatternDetectionEngineFactory::for_general_analysis(ast_engine);
    
    // Test that analysis completes within reasonable time
    let main_file = &file_paths[0];
    let start = std::time::Instant::now();
    let result = pattern_engine.analyze_file(main_file).unwrap();
    let duration = start.elapsed();
    
    // Should complete within 1 second for test files
    assert!(duration.as_millis() < 1000, 
           "Analysis took {}ms, should be < 1000ms for real-time use", duration.as_millis());
    
    // Should report analysis time
    assert!(result.metrics.analysis_time_ms > 0.0, "Should record analysis time");
    assert!(result.metrics.analysis_time_ms < 1000.0, "Analysis time should be reasonable");
}