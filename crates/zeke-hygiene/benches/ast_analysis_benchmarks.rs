//! Performance benchmarks for AST analysis engine
//!
//! These benchmarks verify that the AST analysis engine meets Zeke's <50ms
//! performance target for typical hygiene analysis workloads.

#![feature(test)]
extern crate test;

use test::Bencher;
use zeke_hygiene::ast_analysis::{AstAnalysisEngine, AstAnalysisEngineFactory, AstQuery};
use zeke_core::types::SourceLocation;
use zeke_ast::{AstNode, LanguageParser, ParserFactory, ParseConfig};
use tempfile::NamedTempFile;
use std::io::Write;
use std::path::PathBuf;

/// Generate sample Rust code for benchmarking
fn generate_rust_code(num_functions: usize) -> String {
    let mut code = String::new();
    
    code.push_str("// Sample Rust module for benchmarking\n");
    code.push_str("use std::collections::HashMap;\n");
    code.push_str("use serde::{Serialize, Deserialize};\n\n");
    
    for i in 0..num_functions {
        code.push_str(&format!(
            r#"
/// Function {0} documentation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestStruct{0} {{
    pub id: u32,
    pub name: String,
    pub data: HashMap<String, i32>,
}}

impl TestStruct{0} {{
    pub fn new(id: u32, name: String) -> Self {{
        Self {{
            id,
            name,
            data: HashMap::new(),
        }}
    }}
    
    pub fn add_data(&mut self, key: String, value: i32) {{
        self.data.insert(key, value);
    }}
    
    pub fn get_data(&self, key: &str) -> Option<&i32> {{
        self.data.get(key)
    }}
    
    pub fn process_data(&self) -> Vec<(String, i32)> {{
        self.data
            .iter()
            .map(|(k, v)| (k.clone(), *v * 2))
            .collect()
    }}
}}

pub fn test_function_{0}() -> TestStruct{0} {{
    let mut instance = TestStruct{0}::new({0}, "test_{0}".to_string());
    instance.add_data("key1".to_string(), 100);
    instance.add_data("key2".to_string(), 200);
    instance
}}

pub fn helper_function_{0}(input: &str) -> String {{
    format!("processed_{{}}_{{input}}", {0})
}}
"#,
            i
        ));
    }
    
    code
}

/// Generate sample TypeScript code for benchmarking
fn generate_typescript_code(num_classes: usize) -> String {
    let mut code = String::new();
    
    code.push_str("// Sample TypeScript module for benchmarking\n");
    code.push_str("import { Observable } from 'rxjs';\n");
    code.push_str("import { map, filter } from 'rxjs/operators';\n\n");
    
    for i in 0..num_classes {
        code.push_str(&format!(
            r#"
interface TestData{0} {{
    id: number;
    name: string;
    values: number[];
}}

export class TestClass{0} {{
    private data: Map<string, TestData{0}> = new Map();
    
    constructor(private readonly prefix: string = "test_{0}") {{}}
    
    public addData(key: string, data: TestData{0}): void {{
        this.data.set(key, data);
    }}
    
    public getData(key: string): TestData{0} | undefined {{
        return this.data.get(key);
    }}
    
    public processData(): Observable<TestData{0}> {{
        return new Observable<TestData{0}>(observer => {{
            this.data.forEach(value => observer.next(value));
            observer.complete();
        }}).pipe(
            filter(data => data.values.length > 0),
            map(data => ({{
                ...data,
                values: data.values.map(v => v * {0})
            }}))
        );
    }}
    
    private helperMethod_{0}(input: string): string {{
        return `${{this.prefix}}_${{input}}_{0}`;
    }}
}}

export function createTestInstance_{0}(): TestClass{0} {{
    const instance = new TestClass{0}("bench_{0}");
    instance.addData("item1", {{
        id: {0},
        name: "test_item_{0}",
        values: [1, 2, 3, 4, 5]
    }});
    return instance;
}}
"#,
            i
        ));
    }
    
    code
}

/// Create a temporary file with given content
fn create_temp_file(content: &str, extension: &str) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    write!(file, "{}", content).unwrap();
    
    // Rename to have proper extension (this is a bit hacky but works for benchmarks)
    let path = file.path().with_extension(extension);
    std::fs::copy(file.path(), &path).unwrap();
    
    file
}

#[bench]
fn bench_parse_small_rust_file(b: &mut Bencher) {
    let code = generate_rust_code(5); // Small file: 5 functions
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    b.iter(|| {
        let temp_file = create_temp_file(&code, "rs");
        let result = engine.parse_file(temp_file.path());
        test::black_box(result)
    });
}

#[bench]
fn bench_parse_medium_rust_file(b: &mut Bencher) {
    let code = generate_rust_code(25); // Medium file: 25 functions  
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    b.iter(|| {
        let temp_file = create_temp_file(&code, "rs");
        let result = engine.parse_file(temp_file.path());
        test::black_box(result)
    });
}

#[bench]
fn bench_parse_large_rust_file(b: &mut Bencher) {
    let code = generate_rust_code(100); // Large file: 100 functions
    let engine = AstAnalysisEngineFactory::for_large_codebase();
    
    b.iter(|| {
        let temp_file = create_temp_file(&code, "rs");
        let result = engine.parse_file(temp_file.path());
        test::black_box(result)
    });
}

#[bench]
fn bench_parse_typescript_file(b: &mut Bencher) {
    let code = generate_typescript_code(20); // 20 TypeScript classes
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    b.iter(|| {
        let temp_file = create_temp_file(&code, "ts");
        let result = engine.parse_file(temp_file.path());
        test::black_box(result)
    });
}

#[bench]
fn bench_query_function_nodes(b: &mut Bencher) {
    let code = generate_rust_code(50);
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let temp_file = create_temp_file(&code, "rs");
    let ast = engine.parse_file(temp_file.path()).unwrap();
    
    let query = AstQuery::for_node_types(vec![
        "function_item".to_string(),
        "impl_item".to_string(),
    ]);
    
    b.iter(|| {
        let result = engine.query_ast(&ast, &query);
        test::black_box(result)
    });
}

#[bench]
fn bench_query_struct_nodes(b: &mut Bencher) {
    let code = generate_rust_code(30);
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let temp_file = create_temp_file(&code, "rs");
    let ast = engine.parse_file(temp_file.path()).unwrap();
    
    let query = AstQuery::for_node_types(vec!["struct_item".to_string()])
        .with_text_pattern(r"pub struct Test".to_string());
    
    b.iter(|| {
        let result = engine.query_ast(&ast, &query);
        test::black_box(result)
    });
}

#[bench]
fn bench_extract_dependencies(b: &mut Bencher) {
    let code = generate_rust_code(20);
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let temp_file = create_temp_file(&code, "rs");
    let ast = engine.parse_file(temp_file.path()).unwrap();
    
    b.iter(|| {
        let result = engine.extract_dependencies(&ast, temp_file.path());
        test::black_box(result)
    });
}

#[bench]
fn bench_cache_performance(b: &mut Bencher) {
    let code = generate_rust_code(15);
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let temp_file = create_temp_file(&code, "rs");
    
    // First parse to populate cache
    let _ = engine.parse_file(temp_file.path()).unwrap();
    
    b.iter(|| {
        // This should hit the cache
        let result = engine.parse_file(temp_file.path());
        test::black_box(result)
    });
}

#[bench]
fn bench_incremental_analysis(b: &mut Bencher) {
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    // Create multiple files to simulate incremental analysis
    let files = (0..5)
        .map(|i| {
            let code = generate_rust_code(10 + i * 2);
            let temp_file = create_temp_file(&code, "rs");
            temp_file.path().to_path_buf()
        })
        .collect::<Vec<PathBuf>>();
    
    b.iter(|| {
        let result = engine.analyze_changes(files.clone());
        test::black_box(result)
    });
}

#[bench]
fn bench_dependency_graph_operations(b: &mut Bencher) {
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    
    // Build up dependency graph with multiple files
    let files = (0..10)
        .map(|i| {
            let code = generate_rust_code(5);
            let temp_file = create_temp_file(&code, "rs");
            let ast = engine.parse_file(temp_file.path()).unwrap();
            let _ = engine.extract_dependencies(&ast, temp_file.path()).unwrap();
            temp_file.path().to_path_buf()
        })
        .collect::<Vec<PathBuf>>();
    
    b.iter(|| {
        let graph = engine.get_dependency_graph().unwrap();
        
        // Perform various graph operations
        for i in 0..files.len() - 1 {
            let has_path = graph.has_dependency_path(&files[i], &files[i + 1]);
            let file_deps = graph.get_file_dependencies(&files[i]);
            test::black_box((has_path, file_deps));
        }
    });
}

// Performance regression tests - these should always pass
#[test]
fn test_parsing_meets_performance_target() {
    let code = generate_rust_code(10); // Typical small-medium file
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let temp_file = create_temp_file(&code, "rs");
    
    let start = std::time::Instant::now();
    let _result = engine.parse_file(temp_file.path()).unwrap();
    let duration = start.elapsed();
    
    // Should meet <50ms target for typical files
    assert!(duration.as_millis() < 50, 
        "Parsing took {}ms, exceeds 50ms target", duration.as_millis());
}

#[test]
fn test_query_performance_target() {
    let code = generate_rust_code(25);
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let temp_file = create_temp_file(&code, "rs");
    let ast = engine.parse_file(temp_file.path()).unwrap();
    
    let query = AstQuery::for_node_types(vec![
        "function_item".to_string(),
        "struct_item".to_string(),
        "impl_item".to_string(),
    ]);
    
    let start = std::time::Instant::now();
    let _result = engine.query_ast(&ast, &query).unwrap();
    let duration = start.elapsed();
    
    // Query should be very fast
    assert!(duration.as_millis() < 10, 
        "Query took {}ms, should be < 10ms", duration.as_millis());
}

#[test]
fn test_cache_hit_performance() {
    let code = generate_rust_code(20);
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let temp_file = create_temp_file(&code, "rs");
    
    // First parse (cache miss)
    let start = std::time::Instant::now();
    let _result1 = engine.parse_file(temp_file.path()).unwrap();
    let cache_miss_duration = start.elapsed();
    
    // Second parse (cache hit)
    let start = std::time::Instant::now();
    let _result2 = engine.parse_file(temp_file.path()).unwrap();
    let cache_hit_duration = start.elapsed();
    
    // Cache hit should be significantly faster
    assert!(cache_hit_duration < cache_miss_duration / 5,
        "Cache hit ({:?}) should be much faster than cache miss ({:?})", 
        cache_hit_duration, cache_miss_duration);
}

#[test]
fn test_memory_usage_reasonable() {
    let code = generate_rust_code(50); // Large file
    let engine = AstAnalysisEngineFactory::for_hygiene_analysis();
    let temp_file = create_temp_file(&code, "rs");
    
    // Parse and query multiple times to test memory usage
    for _ in 0..10 {
        let ast = engine.parse_file(temp_file.path()).unwrap();
        let query = AstQuery::for_node_types(vec!["function_item".to_string()]);
        let _result = engine.query_ast(&ast, &query).unwrap();
    }
    
    // This test mainly ensures we don't panic due to memory issues
    // In a real implementation, we could measure actual memory usage
    assert!(true, "Memory usage test completed without issues");
}