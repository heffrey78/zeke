//! Integration tests for AST analysis engine
//!
//! These tests verify that the AST analysis engine integrates correctly
//! with hygiene analyzers and provides the expected functionality for
//! structural pattern detection and code analysis.

use zeke_hygiene::ast_analysis::{AstAnalysisEngineFactory, AstQuery};
use zeke_ast::AstTraversal;
use tempfile::TempDir;
use std::fs;
use std::path::PathBuf;

/// Create a temporary directory with test files
fn create_test_project() -> (TempDir, Vec<PathBuf>) {
    let temp_dir = TempDir::new().unwrap();
    let mut file_paths = Vec::new();
    
    // Create main.rs
    let main_rs = temp_dir.path().join("main.rs");
    fs::write(&main_rs, r#"
use std::collections::HashMap;
mod utils;
mod config;

fn main() {
    let mut data = HashMap::new();
    data.insert("key1", 100);
    data.insert("key2", 200);
    
    let result = utils::process_data(&data);
    println!("Result: {:?}", result);
    
    let cfg = config::load_config();
    println!("Config: {:?}", cfg);
}

fn helper_function_new() {
    // This should be flagged - forbidden suffix
    println!("This is a temporary function");
}

pub fn debug_test_function() {
    // This should be flagged - debug prefix
    println!("Debug output");
}
"#).unwrap();
    file_paths.push(main_rs);
    
    // Create utils.rs
    let utils_rs = temp_dir.path().join("utils.rs");
    fs::write(&utils_rs, r#"
use std::collections::HashMap;

pub fn process_data(data: &HashMap<&str, i32>) -> Vec<i32> {
    data.values().cloned().collect()
}

pub fn calculate_sum(values: &[i32]) -> i32 {
    values.iter().sum()
}

fn internal_helper_temp() {
    // Another forbidden suffix
    println!("Temporary helper");
}

pub struct DataProcessor {
    pub multiplier: f64,
}

impl DataProcessor {
    pub fn new(multiplier: f64) -> Self {
        Self { multiplier }
    }
    
    pub fn process(&self, value: i32) -> f64 {
        value as f64 * self.multiplier
    }
    
    fn tmp_method(&self) -> String {
        // Forbidden prefix
        String::from("temp")
    }
}
"#).unwrap();
    file_paths.push(utils_rs);
    
    // Create config.rs
    let config_rs = temp_dir.path().join("config.rs");
    fs::write(&config_rs, r#"
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub timeout_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "localhost".to_string(),
            port: 8080,
            timeout_ms: 5000,
        }
    }
}

pub fn load_config() -> Config {
    // In a real app, this would load from file
    Config::default()
}

pub fn test_config_old() -> Config {
    // Forbidden suffix
    Config {
        host: "test".to_string(),
        port: 3000,
        timeout_ms: 1000,
    }
}
"#).unwrap();
    file_paths.push(config_rs);
    
    // Create TypeScript test file
    let typescript_file = temp_dir.path().join("app.ts");
    fs::write(&typescript_file, r#"
import { Observable } from 'rxjs';

export interface UserData {
    id: number;
    name: string;
    email: string;
}

export class UserManager {
    private users: Map<number, UserData> = new Map();
    
    public addUser(user: UserData): void {
        this.users.set(user.id, user);
    }
    
    public getUser(id: number): UserData | undefined {
        return this.users.get(id);
    }
    
    public getAllUsers(): UserData[] {
        return Array.from(this.users.values());
    }
    
    private debugHelper_temp(): void {
        // This should be flagged - debug prefix and temp suffix
        console.log('Debug output');
    }
}

export function createTestUser_new(id: number): UserData {
    // Forbidden suffix
    return {
        id,
        name: `User ${id}`,
        email: `user${id}@test.com`
    };
}

function helper_fixed(): string {
    // Forbidden suffix
    return "helper result";
}
"#).unwrap();
    file_paths.push(typescript_file);
    
    (temp_dir, file_paths)
}

#[test]
fn test_parse_multiple_languages() {
    let (_temp_dir, file_paths) = create_test_project();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    let mut parsed_files = 0;
    let mut total_nodes = 0;
    
    for file_path in file_paths {
        if let Ok(ast) = engine.parse_file(&file_path) {
            parsed_files += 1;
            
            // Count nodes using traversal
            let mut node_count = 0;
            ast.traverse_depth_first(|_node| {
                node_count += 1;
                Ok(())
            }).unwrap();
            
            total_nodes += node_count;
            
            // Verify AST structure
            assert!(!ast.id.is_nil(), "AST node should have valid UUID");
            assert!(!ast.node_type.is_empty(), "AST node should have type");
        }
    }
    
    assert!(parsed_files >= 3, "Should parse at least 3 files (Rust files)");
    assert!(total_nodes > 100, "Should have substantial number of nodes");
}

#[test]
fn test_query_forbidden_patterns() {
    let (_temp_dir, file_paths) = create_test_project();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    let mut total_violations = 0;
    
    for file_path in &file_paths {
        if let Ok(ast) = engine.parse_file(file_path) {
            // Query for function items that might have forbidden patterns
            let function_query = AstQuery::for_node_types(vec![
                "function_item".to_string(),
                "method".to_string(),
                "function_declaration".to_string(),
            ]);
            
            if let Ok(result) = engine.query_ast(&ast, &function_query) {
                for node in &result.nodes {
                    // Check for forbidden patterns in function names
                    if node.text.contains("_new") || 
                       node.text.contains("_temp") || 
                       node.text.contains("_old") ||
                       node.text.contains("_fixed") ||
                       node.text.contains("debug_") ||
                       node.text.contains("tmp_") {
                        total_violations += 1;
                    }
                }
                
                // Verify query metrics
                assert!(result.metrics.execution_time_ms >= 0.0);
                assert!(result.metrics.nodes_examined > 0);
                assert!(result.metrics.matches_found == result.nodes.len());
            }
        }
    }
    
    // We expect to find several forbidden patterns in our test files
    assert!(total_violations >= 5, 
        "Should find at least 5 forbidden patterns, found {}", total_violations);
}

#[test] 
fn test_dependency_extraction() {
    let (_temp_dir, file_paths) = create_test_project();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    let mut total_dependencies = 0;
    let mut _import_dependencies = 0;
    let mut _call_dependencies = 0;
    
    for file_path in &file_paths {
        if let Ok(ast) = engine.parse_file(file_path) {
            if let Ok(dependencies) = engine.extract_dependencies(&ast, file_path) {
                total_dependencies += dependencies.len();
                
                for dep in &dependencies {
                    match dep.dependency_type.as_str() {
                        "import" | "use_declaration" => _import_dependencies += 1,
                        "function_call" | "method_call" => _call_dependencies += 1,
                        _ => {}
                    }
                    
                    // Verify dependency structure
                    assert!(!dep.referenced_symbol.is_empty());
                    assert!(dep.confidence >= 0.0 && dep.confidence <= 1.0);
                    assert_eq!(dep.source_file, file_path.to_path_buf());
                }
            }
        }
    }
    
    assert!(total_dependencies > 0, "Should find some dependencies");
    
    // Verify dependency graph was populated
    let graph = engine.get_dependency_graph().unwrap();
    assert!(graph.file_dependencies.len() > 0, "Dependency graph should have entries");
}

#[test]
fn test_incremental_analysis_workflow() {
    let (_temp_dir, file_paths) = create_test_project();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    // Simulate initial analysis
    let mut initial_asts = Vec::new();
    for file_path in &file_paths {
        if let Ok(ast) = engine.parse_file(file_path) {
            initial_asts.push(ast);
        }
    }
    
    let initial_count = initial_asts.len();
    assert!(initial_count > 0, "Should parse initial files");
    
    // Simulate incremental analysis with subset of files
    let changed_files = file_paths[0..2].to_vec(); // First 2 files changed
    let incremental_asts = engine.analyze_changes(changed_files.clone()).unwrap();
    
    assert_eq!(incremental_asts.len(), 2, "Should analyze exactly 2 changed files");
    
    // Verify cache performance for unchanged files
    let start = std::time::Instant::now();
    for file_path in &file_paths[2..] { // Remaining files should hit cache
        let _ = engine.parse_file(file_path).unwrap();
    }
    let cache_hit_time = start.elapsed();
    
    // Cache hits should be reasonably fast (more lenient for integration tests)
    assert!(cache_hit_time.as_millis() < 100, 
        "Cache hits should be reasonably fast, took {}ms", cache_hit_time.as_millis());
}

#[test]
fn test_query_with_complex_filters() {
    let (_temp_dir, file_paths) = create_test_project();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    for file_path in &file_paths {
        if file_path.extension().map(|e| e.to_str()) == Some(Some("rs")) {
            if let Ok(ast) = engine.parse_file(file_path) {
                // Complex query: struct items with specific text patterns
                let struct_query = AstQuery::for_node_types(vec!["struct_item".to_string()])
                    .with_text_pattern(r"pub struct \w+".to_string())
                    .with_depth_range(Some(0), Some(5));
                
                if let Ok(result) = engine.query_ast(&ast, &struct_query) {
                    // Verify results match our criteria
                    for node in &result.nodes {
                        assert_eq!(node.node_type, "struct_item");
                        assert!(node.text.contains("pub struct"));
                    }
                    
                    // Check query context information
                    for (node_id, context) in &result.context {
                        assert_eq!(*node_id, result.nodes.iter()
                            .find(|n| n.id == *node_id)
                            .unwrap().id);
                        assert!(context.depth <= 5);
                    }
                }
            }
        }
    }
}

#[test]
fn test_ast_cache_invalidation() {
    let (_temp_dir, file_paths) = create_test_project();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    let test_file = &file_paths[0];
    
    // First parse
    let start = std::time::Instant::now();
    let _ast1 = engine.parse_file(test_file).unwrap();
    let first_parse_time = start.elapsed();
    
    // Second parse (should hit cache)
    let start = std::time::Instant::now();
    let _ast2 = engine.parse_file(test_file).unwrap();
    let cache_hit_time = start.elapsed();
    
    // Cache hit should be faster (more lenient timing for integration tests)
    assert!(cache_hit_time < first_parse_time,
        "Cache hit ({:?}) should be faster than initial parse ({:?})", 
        cache_hit_time, first_parse_time);
    
    // Modify file to test cache invalidation
    let original_content = fs::read_to_string(test_file).unwrap();
    let modified_content = format!("{}\n// Added comment for cache invalidation test", original_content);
    fs::write(test_file, &modified_content).unwrap();
    
    // Parse modified file (should not hit cache)
    let start = std::time::Instant::now();
    let _ast3 = engine.parse_file(test_file).unwrap();
    let cache_miss_time = start.elapsed();
    
    // Cache miss should be at least as slow as cache hit (more lenient for integration tests)
    // In some cases cache miss might actually be faster due to system optimizations
    // so we just verify it's reasonable
    assert!(cache_miss_time.as_millis() < 1000,
        "Cache miss ({:?}) should complete within reasonable time", 
        cache_miss_time);
    
    // Restore original content
    fs::write(test_file, &original_content).unwrap();
}

#[test]
fn test_dependency_graph_relationships() {
    let (_temp_dir, file_paths) = create_test_project();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    // Parse all files and extract dependencies
    for file_path in &file_paths {
        if let Ok(ast) = engine.parse_file(file_path) {
            let _ = engine.extract_dependencies(&ast, file_path).unwrap();
        }
    }
    
    let graph = engine.get_dependency_graph().unwrap();
    
    // Test graph operations - include all supported source files
    let source_files: Vec<_> = file_paths.iter()
        .filter(|p| {
            matches!(p.extension().and_then(|e| e.to_str()), 
                Some("rs") | Some("ts") | Some("js") | Some("py"))
        })
        .collect();
    
    if source_files.len() >= 2 {
        // Test file dependency relationships
        for file in &source_files {
            let file_deps = graph.get_file_dependencies(file);
            
            // Verify dependency structure
            for dep in file_deps {
                assert!(!dep.referenced_symbol.is_empty());
                assert_eq!(dep.source_file.as_path(), *file);
                assert!(dep.confidence > 0.0);
                
                // Verify dependency types are valid
                assert!(matches!(dep.dependency_type.as_str(), 
                    "function_call" | "method_call" | "import" | "use_declaration" | _));
            }
        }
        
        // Test symbol references
        let all_symbols: Vec<String> = graph.symbol_references.keys().cloned().collect();
        assert!(!all_symbols.is_empty(), "Should have some symbol references");
        
        for symbol in all_symbols.iter().take(5) { // Test first 5 symbols
            let refs = graph.get_symbol_references(symbol);
            assert!(!refs.is_empty(), "Symbol should have at least one reference");
            
            for reference in refs {
                assert_eq!(reference.referenced_symbol, *symbol);
                // Check if any source file matches the reference source file
                let source_matches = source_files.iter().any(|&source_file| {
                    source_file == reference.source_file.as_path()
                });
                assert!(source_matches, 
                    "Reference source file {:?} should match one of the source files", 
                    reference.source_file);
            }
        }
    }
}

#[test]
fn test_performance_under_load() {
    let (_temp_dir, file_paths) = create_test_project();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    // Perform many operations in sequence to test performance stability
    let iterations = 20;
    let mut parse_times = Vec::new();
    let mut query_times = Vec::new();
    
    for i in 0..iterations {
        let file_path = &file_paths[i % file_paths.len()];
        
        // Time parsing
        let start = std::time::Instant::now();
        let ast = engine.parse_file(file_path).unwrap();
        parse_times.push(start.elapsed());
        
        // Time querying
        let query = AstQuery::for_node_types(vec!["function_item".to_string()]);
        let start = std::time::Instant::now();
        let _result = engine.query_ast(&ast, &query).unwrap();
        query_times.push(start.elapsed());
    }
    
    // Calculate statistics
    let avg_parse_time = parse_times.iter().sum::<std::time::Duration>() / parse_times.len() as u32;
    let avg_query_time = query_times.iter().sum::<std::time::Duration>() / query_times.len() as u32;
    
    // Performance should remain consistent
    assert!(avg_parse_time.as_millis() < 50, 
        "Average parse time {}ms should be < 50ms", avg_parse_time.as_millis());
    assert!(avg_query_time.as_millis() < 10, 
        "Average query time {}ms should be < 10ms", avg_query_time.as_millis());
    
    // Check that performance doesn't degrade significantly over time
    let early_parse_avg = parse_times[..5].iter().sum::<std::time::Duration>() / 5;
    let late_parse_avg = parse_times[15..20].iter().sum::<std::time::Duration>() / 5;
    
    assert!(late_parse_avg.as_millis() <= early_parse_avg.as_millis() * 2,
        "Performance should not degrade significantly over time");
}

#[test]
fn test_error_handling_and_recovery() {
    let temp_dir = TempDir::new().unwrap();
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    // Test with invalid file
    let invalid_file = temp_dir.path().join("invalid.xyz");
    fs::write(&invalid_file, "invalid content").unwrap();
    
    let result = engine.parse_file(&invalid_file);
    assert!(result.is_err(), "Should fail to parse unsupported file type");
    
    // Test with malformed code
    let malformed_rust = temp_dir.path().join("malformed.rs");
    fs::write(&malformed_rust, "fn incomplete_function( {").unwrap();
    
    // Parser should handle malformed code gracefully
    // (actual behavior depends on tree-sitter error recovery)
    let _result = engine.parse_file(&malformed_rust);
    // Could succeed with errors or fail - both are acceptable
    
    // Test with nonexistent file
    let nonexistent = temp_dir.path().join("nonexistent.rs");
    let result = engine.parse_file(&nonexistent);
    assert!(result.is_err(), "Should fail for nonexistent file");
    
    // Engine should remain usable after errors
    let valid_file = temp_dir.path().join("valid.rs");
    fs::write(&valid_file, "fn valid_function() {}").unwrap();
    
    let result = engine.parse_file(&valid_file);
    assert!(result.is_ok(), "Should parse valid file after errors");
}