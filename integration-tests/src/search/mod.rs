//! End-to-end search workflow integration tests

use crate::common::{QdrantTestContainer, TestFixtures, TEST_CODE_SAMPLES};
use qdrant_client::qdrant::{PointStruct, SearchPointsBuilder};
use serial_test::serial;
use std::collections::HashMap;
use tree_sitter::{Language, Parser};
use uuid::Uuid;

extern "C" {
    fn tree_sitter_rust() -> Language;
}

/// Simulate the complete workflow: code → AST → embedding → storage → search
#[tokio::test]
#[serial]
async fn test_end_to_end_code_search_workflow() {
    // Step 1: Setup Qdrant container
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    let collection = container
        .create_test_collection(384)
        .await
        .expect("Failed to create collection");

    // Step 2: Parse code samples with Tree-sitter
    let language = unsafe { tree_sitter_rust() };
    let mut parser = Parser::new();
    parser.set_language(&language).expect("Failed to set Rust language");

    let code_sample = TEST_CODE_SAMPLES
        .get_rust_sample(0)
        .expect("No Rust sample available");

    let tree = parser.parse(code_sample, None).expect("Failed to parse code");
    let root_node = tree.root_node();

    // Step 3: Extract component information (simulated)
    let component_id = "rust_calculate_similarity";
    let component_info = extract_component_info(root_node, code_sample);
    
    assert!(component_info.contains("calculate_similarity"));
    assert!(component_info.contains("dot_product"));

    // Step 4: Generate embedding (using test fixtures)
    let fixtures = TestFixtures::new();
    let embedding = fixtures
        .get_embedding("rust_function")
        .expect("Test embedding not found")
        .clone();

    // Step 5: Store in vector database with metadata
    let metadata = serde_json::json!({
        "component_id": component_id,
        "language": "rust",
        "type": "function",
        "name": "calculate_similarity",
        "complexity": "medium",
        "capabilities": ["cosine_similarity", "vector_math"],
        "code_info": component_info
    });

    let point = PointStruct::new(
        Uuid::new_v4().to_string(),
        embedding.clone(),
        metadata,
    );

    container
        .client()
        .upsert_points(collection.clone(), None, vec![point], None)
        .await
        .expect("Failed to store component");

    // Step 6: Search for similar components
    let query_embedding = embedding.clone(); // In real scenario, this would be from a new requirement
    let search_result = container
        .client()
        .search_points(SearchPointsBuilder::new(&collection, query_embedding, 5))
        .await
        .expect("Failed to search for similar components");

    // Step 7: Verify search results
    assert!(!search_result.result.is_empty());
    
    let found_component = &search_result.result[0];
    assert!(found_component.score > 0.9); // High similarity for exact match
    
    let payload = &found_component.payload;
    assert_eq!(payload.get("component_id").unwrap().as_str().unwrap(), component_id);
    assert_eq!(payload.get("language").unwrap().as_str().unwrap(), "rust");
    assert_eq!(payload.get("name").unwrap().as_str().unwrap(), "calculate_similarity");
}

#[tokio::test]
#[serial] 
async fn test_capability_based_search() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    let collection = container
        .create_test_collection(384)
        .await
        .expect("Failed to create collection");

    let fixtures = TestFixtures::new();

    // Store multiple components with different capabilities
    let components = vec![
        ("similarity_calc", vec!["cosine_similarity", "vector_math"], "rust_function"),
        ("data_structure", vec!["serialization", "metadata"], "typescript_class"),
    ];

    for (name, capabilities, embedding_key) in components {
        let embedding = fixtures.get_embedding(embedding_key).unwrap().clone();
        let metadata = serde_json::json!({
            "name": name,
            "capabilities": capabilities
        });

        let point = PointStruct::new(Uuid::new_v4().to_string(), embedding, metadata);
        
        container
            .client()
            .upsert_points(collection.clone(), None, vec![point], None)
            .await
            .expect("Failed to store component");
    }

    // Search for components with specific capability
    let filter = qdrant_client::qdrant::Filter {
        must: vec![
            qdrant_client::qdrant::Condition {
                condition_one_of: Some(
                    qdrant_client::qdrant::condition::ConditionOneOf::Field(
                        qdrant_client::qdrant::FieldCondition {
                            key: "capabilities".to_string(),
                            r#match: Some(qdrant_client::qdrant::Match {
                                match_value: Some(
                                    qdrant_client::qdrant::r#match::MatchValue::Keyword("vector_math".to_string())
                                ),
                            }),
                            ..Default::default()
                        },
                    ),
                ),
            },
        ],
        ..Default::default()
    };

    let search_result = container
        .client()
        .search_points(
            SearchPointsBuilder::new(&collection, fixtures.get_embedding("rust_function").unwrap().clone(), 10)
                .filter(filter),
        )
        .await
        .expect("Failed to search with capability filter");

    assert_eq!(search_result.result.len(), 1);
    assert_eq!(search_result.result[0].payload.get("name").unwrap().as_str().unwrap(), "similarity_calc");
}

#[tokio::test]
#[serial]
async fn test_multi_language_component_search() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    let collection = container
        .create_test_collection(384)
        .await
        .expect("Failed to create collection");

    let fixtures = TestFixtures::new();

    // Store components from different languages
    let components = vec![
        ("rust", "calculate_similarity", "rust_function"),
        ("typescript", "VectorStore", "typescript_class"),
    ];

    for (language, name, embedding_key) in components {
        let embedding = fixtures.get_embedding(embedding_key).unwrap().clone();
        let metadata = serde_json::json!({
            "language": language,
            "name": name,
            "type": if language == "rust" { "function" } else { "class" }
        });

        let point = PointStruct::new(Uuid::new_v4().to_string(), embedding, metadata);
        
        container
            .client()
            .upsert_points(collection.clone(), None, vec![point], None)
            .await
            .expect("Failed to store component");
    }

    // Search across all languages
    let search_result = container
        .client()
        .search_points(
            SearchPointsBuilder::new(&collection, fixtures.get_embedding("rust_function").unwrap().clone(), 10)
        )
        .await
        .expect("Failed to search across languages");

    assert_eq!(search_result.result.len(), 2);
    
    let languages: Vec<&str> = search_result
        .result
        .iter()
        .map(|r| r.payload.get("language").unwrap().as_str().unwrap())
        .collect();
    
    assert!(languages.contains(&"rust"));
    assert!(languages.contains(&"typescript"));
}

#[tokio::test]
#[serial]
async fn test_requirement_to_code_workflow() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    let collection = container
        .create_test_collection(384)
        .await
        .expect("Failed to create collection");

    // Step 1: Store existing code components
    let fixtures = TestFixtures::new();
    let components = vec![
        ("similarity_calculator", "Calculates cosine similarity between vectors", "rust_function"),
        ("vector_store", "Manages vector storage and retrieval operations", "typescript_class"),
    ];

    for (name, description, embedding_key) in components {
        let embedding = fixtures.get_embedding(embedding_key).unwrap().clone();
        let metadata = serde_json::json!({
            "name": name,
            "description": description,
            "functionality": extract_functionality_keywords(description)
        });

        let point = PointStruct::new(Uuid::new_v4().to_string(), embedding, metadata);
        
        container
            .client()
            .upsert_points(collection.clone(), None, vec![point], None)
            .await
            .expect("Failed to store component");
    }

    // Step 2: Process new requirement (simulated as embedding)
    let requirement = "I need to calculate similarity between two vectors";
    let requirement_embedding = fixtures.get_embedding("rust_function").unwrap().clone(); // Simulate requirement embedding

    // Step 3: Search for matching components
    let search_result = container
        .client()
        .search_points(
            SearchPointsBuilder::new(&collection, requirement_embedding, 3)
        )
        .await
        .expect("Failed to search for matching components");

    // Step 4: Verify we found relevant components
    assert!(!search_result.result.is_empty());
    
    let best_match = &search_result.result[0];
    assert_eq!(best_match.payload.get("name").unwrap().as_str().unwrap(), "similarity_calculator");
    assert!(best_match.score > 0.7); // Reasonable similarity threshold
}

#[tokio::test]
#[serial]
async fn test_search_performance_with_large_dataset() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    let collection = container
        .create_test_collection(384)
        .await
        .expect("Failed to create collection");

    let fixtures = TestFixtures::new();

    // Insert multiple points to simulate a larger dataset
    let mut points = Vec::new();
    for i in 0..100 {
        let embedding = fixtures.get_embedding("rust_function").unwrap().clone();
        let metadata = serde_json::json!({
            "id": i,
            "name": format!("component_{}", i),
            "type": "function"
        });

        points.push(PointStruct::new(
            Uuid::new_v4().to_string(),
            embedding,
            metadata,
        ));
    }

    // Batch insert for performance
    container
        .client()
        .upsert_points(collection.clone(), None, points, None)
        .await
        .expect("Failed to insert batch points");

    // Measure search performance
    let start = std::time::Instant::now();
    
    let search_result = container
        .client()
        .search_points(
            SearchPointsBuilder::new(&collection, fixtures.get_embedding("rust_function").unwrap().clone(), 10)
        )
        .await
        .expect("Failed to search points");

    let duration = start.elapsed();

    // Verify performance and results
    assert_eq!(search_result.result.len(), 10);
    assert!(
        duration.as_millis() < 100,
        "Search took {}ms, expected <100ms",
        duration.as_millis()
    );
}

/// Extract component information from AST (simplified)
fn extract_component_info(node: tree_sitter::Node, source: &str) -> String {
    let mut info = String::new();
    
    fn traverse(node: tree_sitter::Node, source: &str, info: &mut String) {
        if node.kind() == "function_item" {
            if let Some(name_node) = node.child_by_field_name("name") {
                let name = name_node.utf8_text(source.as_bytes()).unwrap_or("unknown");
                info.push_str(&format!("function:{} ", name));
            }
        }
        
        if node.kind() == "identifier" {
            let text = node.utf8_text(source.as_bytes()).unwrap_or("");
            if !text.is_empty() && text.len() > 2 {
                info.push_str(&format!("{} ", text));
            }
        }
        
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                traverse(child, source, info);
            }
        }
    }
    
    traverse(node, source, &mut info);
    info.trim().to_string()
}

/// Extract functionality keywords from description (simplified NLP)
fn extract_functionality_keywords(description: &str) -> Vec<String> {
    let keywords = vec![
        "calculate", "similarity", "vector", "store", "retrieve", 
        "search", "index", "query", "analyze", "process"
    ];
    
    keywords
        .into_iter()
        .filter(|&keyword| description.to_lowercase().contains(keyword))
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod helper_tests {
    use super::*;

    #[test]
    fn test_functionality_extraction() {
        let description = "Calculates cosine similarity between vectors";
        let keywords = extract_functionality_keywords(description);
        
        assert!(keywords.contains(&"calculate".to_string()));
        assert!(keywords.contains(&"similarity".to_string()));
        assert!(keywords.contains(&"vector".to_string()));
    }
}