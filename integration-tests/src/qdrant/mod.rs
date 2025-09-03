//! Qdrant vector database integration tests

use crate::common::{QdrantTestContainer, TestFixtures};
use qdrant_client::qdrant::{PointStruct, SearchPointsBuilder};
use serial_test::serial;
use std::collections::HashMap;
use uuid::Uuid;

#[tokio::test]
#[serial]
async fn test_qdrant_basic_operations() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    container
        .wait_for_ready()
        .await
        .expect("Container not ready");

    let collection = container
        .create_test_collection(384)
        .await
        .expect("Failed to create collection");

    let fixtures = TestFixtures::new();
    let embedding = fixtures
        .get_embedding("rust_function")
        .expect("Test embedding not found")
        .clone();

    // Test point insertion
    let point_id = Uuid::new_v4().to_string();
    let point = PointStruct::new(
        point_id.clone(),
        embedding.clone(),
        fixtures.get_metadata("rust_function").unwrap().clone(),
    );

    container
        .client()
        .upsert_points(collection.clone(), None, vec![point], None)
        .await
        .expect("Failed to insert point");

    // Test similarity search
    let search_result = container
        .client()
        .search_points(SearchPointsBuilder::new(&collection, embedding, 10))
        .await
        .expect("Failed to search points");

    assert!(!search_result.result.is_empty());
    assert_eq!(search_result.result[0].id.unwrap().point_id_options.unwrap(), 
               qdrant_client::qdrant::point_id::PointIdOptions::Uuid(point_id));
}

#[tokio::test]
#[serial]
async fn test_qdrant_multi_vector_operations() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    let mut vectors_config = HashMap::new();
    vectors_config.insert("code".to_string(), 384);
    vectors_config.insert("docs".to_string(), 384);

    let collection = container
        .create_multi_vector_collection(vectors_config)
        .await
        .expect("Failed to create multi-vector collection");

    let fixtures = TestFixtures::new();
    let code_embedding = fixtures
        .get_embedding("rust_function")
        .expect("Code embedding not found");
    let docs_embedding = fixtures
        .get_embedding("typescript_class")
        .expect("Docs embedding not found");

    // Create point with multiple vectors
    let point_id = Uuid::new_v4().to_string();
    let mut vectors = HashMap::new();
    vectors.insert("code", code_embedding.clone());
    vectors.insert("docs", docs_embedding.clone());

    let point = PointStruct::new(
        point_id.clone(),
        vectors,
        fixtures.get_metadata("rust_function").unwrap().clone(),
    );

    container
        .client()
        .upsert_points(collection.clone(), None, vec![point], None)
        .await
        .expect("Failed to insert multi-vector point");

    // Test search with specific vector
    let search_result = container
        .client()
        .search_points(
            SearchPointsBuilder::new(&collection, code_embedding.clone(), 5)
                .using_vector("code"),
        )
        .await
        .expect("Failed to search with specific vector");

    assert!(!search_result.result.is_empty());
}

#[tokio::test]
#[serial]
async fn test_qdrant_filtered_search() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    let collection = container
        .create_test_collection(384)
        .await
        .expect("Failed to create collection");

    let fixtures = TestFixtures::new();

    // Insert multiple points with different metadata
    let points = vec![
        PointStruct::new(
            Uuid::new_v4().to_string(),
            fixtures.get_embedding("rust_function").unwrap().clone(),
            serde_json::json!({
                "language": "rust",
                "type": "function"
            }),
        ),
        PointStruct::new(
            Uuid::new_v4().to_string(),
            fixtures.get_embedding("typescript_class").unwrap().clone(),
            serde_json::json!({
                "language": "typescript",
                "type": "class"
            }),
        ),
    ];

    container
        .client()
        .upsert_points(collection.clone(), None, points, None)
        .await
        .expect("Failed to insert points");

    // Test filtered search for Rust functions only
    let filter = qdrant_client::qdrant::Filter {
        must: vec![
            qdrant_client::qdrant::Condition {
                condition_one_of: Some(
                    qdrant_client::qdrant::condition::ConditionOneOf::Field(
                        qdrant_client::qdrant::FieldCondition {
                            key: "language".to_string(),
                            r#match: Some(qdrant_client::qdrant::Match {
                                match_value: Some(
                                    qdrant_client::qdrant::r#match::MatchValue::Keyword("rust".to_string())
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
        .expect("Failed to search with filter");

    assert_eq!(search_result.result.len(), 1);
    let payload = search_result.result[0].payload.get("language").unwrap();
    assert_eq!(payload.as_str().unwrap(), "rust");
}

#[tokio::test]
#[serial]
async fn test_qdrant_collection_management() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    // Create multiple collections
    let collection1 = container
        .create_test_collection(384)
        .await
        .expect("Failed to create first collection");

    let collection2 = container
        .create_test_collection(768)
        .await
        .expect("Failed to create second collection");

    // List collections
    let collections = container
        .client()
        .list_collections()
        .await
        .expect("Failed to list collections");

    let collection_names: Vec<String> = collections
        .collections
        .iter()
        .map(|c| c.name.clone())
        .collect();

    assert!(collection_names.contains(&collection1));
    assert!(collection_names.contains(&collection2));

    // Get collection info
    let info1 = container
        .client()
        .collection_info(&collection1)
        .await
        .expect("Failed to get collection info");

    assert_eq!(info1.result.unwrap().vectors_count, Some(0));
}

#[tokio::test]
#[serial]
async fn test_qdrant_performance_basic() {
    let mut container = QdrantTestContainer::new()
        .await
        .expect("Failed to start Qdrant container");

    let collection = container
        .create_test_collection(384)
        .await
        .expect("Failed to create collection");

    let fixtures = TestFixtures::new();
    let embedding = fixtures.get_embedding("rust_function").unwrap().clone();

    // Insert a point for search testing
    let point = PointStruct::new(
        Uuid::new_v4().to_string(),
        embedding.clone(),
        serde_json::json!({"test": "data"}),
    );

    container
        .client()
        .upsert_points(collection.clone(), None, vec![point], None)
        .await
        .expect("Failed to insert point");

    // Measure search performance
    let start = std::time::Instant::now();
    
    let _result = container
        .client()
        .search_points(SearchPointsBuilder::new(&collection, embedding, 10))
        .await
        .expect("Failed to search points");

    let duration = start.elapsed();
    
    // Verify search completes within performance target (<100ms)
    assert!(
        duration.as_millis() < 100,
        "Search took {}ms, expected <100ms",
        duration.as_millis()
    );
}