//! Tree-sitter AST parsing integration tests

use crate::common::TEST_CODE_SAMPLES;
use tree_sitter::{Language, Parser, Query, QueryCursor, Node};

extern "C" {
    fn tree_sitter_rust() -> Language;
    fn tree_sitter_typescript() -> Language;
    fn tree_sitter_javascript() -> Language;
}

/// Get language parser for supported languages
fn get_language(lang: &str) -> Option<Language> {
    unsafe {
        match lang {
            "rust" => Some(tree_sitter_rust()),
            "typescript" => Some(tree_sitter_typescript()),
            "javascript" => Some(tree_sitter_javascript()),
            _ => None,
        }
    }
}

/// Extract anchor tokens from parsed AST
fn extract_anchor_tokens(code: &str) -> Vec<(String, String)> {
    let mut tokens = Vec::new();
    let lines: Vec<&str> = code.lines().collect();
    
    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with("//@@") && trimmed.contains(":") {
            if let Some(content) = trimmed.strip_prefix("//@@").and_then(|s| s.strip_suffix("@@")) {
                let parts: Vec<&str> = content.splitn(2, ':').collect();
                if parts.len() == 2 {
                    tokens.push((parts[0].to_string(), parts[1].to_string()));
                }
            }
        }
    }
    
    tokens
}

/// Extract function definitions from AST
fn extract_functions(node: Node, source: &str) -> Vec<FunctionInfo> {
    let mut functions = Vec::new();
    let mut cursor = node.walk();
    
    fn traverse_node(node: Node, source: &str, functions: &mut Vec<FunctionInfo>) {
        if node.kind() == "function_item" || node.kind() == "function_declaration" {
            if let Some(name_node) = node.child_by_field_name("name") {
                let name = name_node.utf8_text(source.as_bytes()).unwrap_or("unknown");
                let start_pos = node.start_position();
                let end_pos = node.end_position();
                
                functions.push(FunctionInfo {
                    name: name.to_string(),
                    start_line: start_pos.row,
                    end_line: end_pos.row,
                    start_byte: node.start_byte(),
                    end_byte: node.end_byte(),
                    text: node.utf8_text(source.as_bytes()).unwrap_or("").to_string(),
                });
            }
        }
        
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                traverse_node(child, source, functions);
            }
        }
    }
    
    traverse_node(node, source, &mut functions);
    functions
}

/// Extract struct/class definitions from AST
fn extract_structs(node: Node, source: &str) -> Vec<StructInfo> {
    let mut structs = Vec::new();
    let mut cursor = node.walk();
    
    fn traverse_node(node: Node, source: &str, structs: &mut Vec<StructInfo>) {
        match node.kind() {
            "struct_item" | "class_declaration" | "interface_declaration" => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    let name = name_node.utf8_text(source.as_bytes()).unwrap_or("unknown");
                    let start_pos = node.start_position();
                    let end_pos = node.end_position();
                    
                    structs.push(StructInfo {
                        name: name.to_string(),
                        kind: node.kind().to_string(),
                        start_line: start_pos.row,
                        end_line: end_pos.row,
                        start_byte: node.start_byte(),
                        end_byte: node.end_byte(),
                        fields: extract_fields(node, source),
                    });
                }
            }
            _ => {}
        }
        
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                traverse_node(child, source, structs);
            }
        }
    }
    
    traverse_node(node, source, &mut structs);
    structs
}

/// Extract field definitions from struct/class nodes
fn extract_fields(node: Node, source: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cursor = node.walk();
    
    fn traverse_fields(node: Node, source: &str, fields: &mut Vec<String>) {
        match node.kind() {
            "field_declaration" | "property_signature" => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    let name = name_node.utf8_text(source.as_bytes()).unwrap_or("unknown");
                    fields.push(name.to_string());
                }
            }
            _ => {}
        }
        
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                traverse_fields(child, source, fields);
            }
        }
    }
    
    traverse_fields(node, source, &mut fields);
    fields
}

#[derive(Debug, Clone)]
struct FunctionInfo {
    name: String,
    start_line: usize,
    end_line: usize,
    start_byte: usize,
    end_byte: usize,
    text: String,
}

#[derive(Debug, Clone)]
struct StructInfo {
    name: String,
    kind: String,
    start_line: usize,
    end_line: usize,
    start_byte: usize,
    end_byte: usize,
    fields: Vec<String>,
}

#[tokio::test]
async fn test_rust_parsing() {
    let language = get_language("rust").expect("Failed to load Rust language");
    let mut parser = Parser::new();
    parser.set_language(&language).expect("Failed to set language");

    let sample = TEST_CODE_SAMPLES
        .get_rust_sample(0)
        .expect("No Rust sample available");

    let tree = parser.parse(sample, None).expect("Failed to parse Rust code");
    let root_node = tree.root_node();

    // Extract functions
    let functions = extract_functions(root_node, sample);
    assert!(!functions.is_empty());
    
    // Verify we found the expected function
    let calc_sim_fn = functions.iter()
        .find(|f| f.name == "calculate_similarity")
        .expect("calculate_similarity function not found");
    
    assert!(calc_sim_fn.text.contains("dot_product"));
    assert!(calc_sim_fn.text.contains("norm_a"));
}

#[tokio::test]
async fn test_typescript_parsing() {
    let language = get_language("typescript").expect("Failed to load TypeScript language");
    let mut parser = Parser::new();
    parser.set_language(&language).expect("Failed to set language");

    let sample = TEST_CODE_SAMPLES
        .get_typescript_sample(0)
        .expect("No TypeScript sample available");

    let tree = parser.parse(sample, None).expect("Failed to parse TypeScript code");
    let root_node = tree.root_node();

    // Extract classes
    let structs = extract_structs(root_node, sample);
    assert!(!structs.is_empty());

    let vector_store_class = structs.iter()
        .find(|s| s.name == "VectorStore")
        .expect("VectorStore class not found");
    
    assert_eq!(vector_store_class.kind, "class_declaration");
}

#[tokio::test]
async fn test_javascript_parsing() {
    let language = get_language("javascript").expect("Failed to load JavaScript language");
    let mut parser = Parser::new();
    parser.set_language(&language).expect("Failed to set language");

    let sample = TEST_CODE_SAMPLES
        .get_javascript_sample(0)
        .expect("No JavaScript sample available");

    let tree = parser.parse(sample, None).expect("Failed to parse JavaScript code");
    let root_node = tree.root_node();

    // Extract functions
    let functions = extract_functions(root_node, sample);
    assert!(!functions.is_empty());

    let parse_ast_fn = functions.iter()
        .find(|f| f.name == "parseAST")
        .expect("parseAST function not found");
    
    assert!(parse_ast_fn.text.contains("parser.parse"));
}

#[tokio::test]
async fn test_anchor_token_extraction() {
    let sample = TEST_CODE_SAMPLES
        .get_rust_sample(0)
        .expect("No Rust sample available");

    let anchor_tokens = extract_anchor_tokens(sample);
    assert!(!anchor_tokens.is_empty());

    // Verify we found the expected anchor token
    let method_token = anchor_tokens.iter()
        .find(|(key, _)| key == "METHOD")
        .expect("METHOD anchor token not found");

    assert!(method_token.1.contains("calculate_similarity"));
    assert!(method_token.1.contains("v1.0.0"));
}

#[tokio::test]
async fn test_multi_language_parsing() {
    let languages = vec![
        ("rust", 0),
        ("typescript", 0), 
        ("javascript", 0),
    ];

    for (lang_name, sample_idx) in languages {
        let language = get_language(lang_name).expect(&format!("Failed to load {} language", lang_name));
        let mut parser = Parser::new();
        parser.set_language(&language).expect("Failed to set language");

        let sample = match lang_name {
            "rust" => TEST_CODE_SAMPLES.get_rust_sample(sample_idx),
            "typescript" => TEST_CODE_SAMPLES.get_typescript_sample(sample_idx),
            "javascript" => TEST_CODE_SAMPLES.get_javascript_sample(sample_idx),
            _ => None,
        }.expect(&format!("No {} sample available", lang_name));

        let tree = parser.parse(sample, None).expect(&format!("Failed to parse {} code", lang_name));
        let root_node = tree.root_node();

        // Verify basic parsing success
        assert!(!root_node.has_error());
        assert!(root_node.child_count() > 0);

        // Verify we can extract anchor tokens
        let anchor_tokens = extract_anchor_tokens(sample);
        assert!(!anchor_tokens.is_empty(), "No anchor tokens found for {}", lang_name);
    }
}

#[tokio::test]
async fn test_ast_query_execution() {
    let language = get_language("rust").expect("Failed to load Rust language");
    let mut parser = Parser::new();
    parser.set_language(&language).expect("Failed to set language");

    let sample = TEST_CODE_SAMPLES
        .get_rust_sample(0)
        .expect("No Rust sample available");

    let tree = parser.parse(sample, None).expect("Failed to parse Rust code");

    // Create a query to find all function items
    let query_source = r#"
        (function_item
            name: (identifier) @function.name
            parameters: (parameters) @function.params
            body: (block) @function.body)
    "#;

    let query = Query::new(&language, query_source).expect("Failed to create query");
    let mut cursor = QueryCursor::new();
    let matches = cursor.matches(&query, tree.root_node(), sample.as_bytes());

    let mut function_names = Vec::new();
    for m in matches {
        for capture in m.captures {
            if query.capture_names()[capture.index as usize] == "function.name" {
                let text = capture.node.utf8_text(sample.as_bytes()).unwrap();
                function_names.push(text.to_string());
            }
        }
    }

    assert!(!function_names.is_empty());
    assert!(function_names.contains(&"calculate_similarity".to_string()));
}

#[tokio::test]
async fn test_parsing_performance() {
    let language = get_language("rust").expect("Failed to load Rust language");
    let mut parser = Parser::new();
    parser.set_language(&language).expect("Failed to set language");

    // Use all rust samples for performance testing
    let samples: Vec<&str> = (0..TEST_CODE_SAMPLES.rust_samples.len())
        .filter_map(|i| TEST_CODE_SAMPLES.get_rust_sample(i))
        .collect();

    let start = std::time::Instant::now();

    for sample in samples {
        let tree = parser.parse(sample, None).expect("Failed to parse code");
        let root_node = tree.root_node();
        
        // Perform basic analysis
        let _functions = extract_functions(root_node, sample);
        let _structs = extract_structs(root_node, sample);
        let _anchor_tokens = extract_anchor_tokens(sample);
    }

    let duration = start.elapsed();
    
    // Verify parsing performance is acceptable
    assert!(
        duration.as_millis() < 1000,
        "Parsing took {}ms, expected <1000ms",
        duration.as_millis()
    );
}

#[tokio::test]
async fn test_error_handling() {
    let language = get_language("rust").expect("Failed to load Rust language");
    let mut parser = Parser::new();
    parser.set_language(&language).expect("Failed to set language");

    // Test with invalid Rust code
    let invalid_code = r#"
        fn invalid_syntax {
            let x = ;
            missing_semicolon()
        }
    "#;

    let tree = parser.parse(invalid_code, None).expect("Parser should still return a tree");
    let root_node = tree.root_node();

    // Verify parser detected errors
    assert!(root_node.has_error());
    
    // Should still be able to extract some information
    let functions = extract_functions(root_node, invalid_code);
    // May or may not find functions depending on error location
    assert!(functions.len() <= 1);
}