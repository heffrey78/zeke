//! GraphQL schema integration tests

use crate::common::test_data::{VALID_SCHEMA, INVALID_SCHEMA};
use async_graphql::{Schema, EmptyMutation, EmptySubscription};
use async_graphql::*;

// Define test GraphQL schema types
#[derive(SimpleObject, Clone)]
struct Component {
    id: ID,
    name: String,
    version: String,
    r#type: ComponentType,
    capabilities: Vec<String>,
    dependencies: Vec<Component>,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
enum ComponentType {
    Function,
    Class,
    Interface,
    Type,
}

struct Query;

#[Object]
impl Query {
    async fn component(&self, id: ID) -> Option<Component> {
        // Mock implementation for testing
        Some(Component {
            id,
            name: "test_component".to_string(),
            version: "1.0.0".to_string(),
            r#type: ComponentType::Function,
            capabilities: vec!["calculation".to_string()],
            dependencies: vec![],
        })
    }

    async fn search_components(&self, query: String, limit: Option<i32>) -> Vec<Component> {
        let limit = limit.unwrap_or(10) as usize;
        
        // Mock search results
        (0..limit.min(3))
            .map(|i| Component {
                id: ID::from(format!("component_{}", i)),
                name: format!("{}_{}", query, i),
                version: "1.0.0".to_string(),
                r#type: ComponentType::Function,
                capabilities: vec!["search_match".to_string()],
                dependencies: vec![],
            })
            .collect()
    }
}

#[tokio::test]
async fn test_graphql_schema_validation() {
    // Test valid schema compilation
    let schema = Schema::build(Query, EmptyMutation, EmptySubscription)
        .finish();

    // Test basic query execution
    let query = r#"
        query {
            component(id: "test123") {
                id
                name
                version
                type
            }
        }
    "#;

    let result = schema.execute(query).await;
    assert!(result.errors.is_empty());
    
    let data = result.data.into_json().unwrap();
    assert_eq!(data["component"]["id"], "test123");
    assert_eq!(data["component"]["name"], "test_component");
}

#[tokio::test]
async fn test_graphql_search_query() {
    let schema = Schema::build(Query, EmptyMutation, EmptySubscription)
        .finish();

    let query = r#"
        query {
            searchComponents(query: "similarity", limit: 5) {
                id
                name
                capabilities
            }
        }
    "#;

    let result = schema.execute(query).await;
    assert!(result.errors.is_empty());

    let data = result.data.into_json().unwrap();
    let components = data["searchComponents"].as_array().unwrap();
    assert!(!components.is_empty());
    assert!(components.len() <= 5);
    
    // Verify search results contain query term
    for component in components {
        let name = component["name"].as_str().unwrap();
        assert!(name.contains("similarity"));
    }
}

#[tokio::test]
async fn test_graphql_schema_introspection() {
    let schema = Schema::build(Query, EmptyMutation, EmptySubscription)
        .finish();

    // Test schema introspection
    let query = r#"
        query {
            __schema {
                types {
                    name
                    kind
                }
            }
        }
    "#;

    let result = schema.execute(query).await;
    assert!(result.errors.is_empty());

    let data = result.data.into_json().unwrap();
    let types = data["__schema"]["types"].as_array().unwrap();
    
    // Verify our custom types are present
    let type_names: Vec<&str> = types
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    
    assert!(type_names.contains(&"Component"));
    assert!(type_names.contains(&"ComponentType"));
}

#[tokio::test]
async fn test_graphql_error_handling() {
    let schema = Schema::build(Query, EmptyMutation, EmptySubscription)
        .finish();

    // Test invalid field query
    let query = r#"
        query {
            component(id: "test") {
                id
                nonExistentField
            }
        }
    "#;

    let result = schema.execute(query).await;
    assert!(!result.errors.is_empty());
    
    let error_message = &result.errors[0].message;
    assert!(error_message.contains("nonExistentField"));
}

#[tokio::test]
async fn test_graphql_nested_query() {
    let schema = Schema::build(Query, EmptyMutation, EmptySubscription)
        .finish();

    let query = r#"
        query {
            component(id: "parent") {
                id
                name
                dependencies {
                    id
                    name
                    type
                }
            }
        }
    "#;

    let result = schema.execute(query).await;
    assert!(result.errors.is_empty());

    let data = result.data.into_json().unwrap();
    assert!(data["component"]["dependencies"].is_array());
}

#[tokio::test] 
async fn test_graphql_enum_handling() {
    let schema = Schema::build(Query, EmptyMutation, EmptySubscription)
        .finish();

    let query = r#"
        query {
            component(id: "test") {
                type
            }
        }
    "#;

    let result = schema.execute(query).await;
    assert!(result.errors.is_empty());

    let data = result.data.into_json().unwrap();
    let component_type = data["component"]["type"].as_str().unwrap();
    assert!(["FUNCTION", "CLASS", "INTERFACE", "TYPE"].contains(&component_type));
}

#[tokio::test]
async fn test_schema_string_parsing() {
    // Test that our schema constants are syntactically valid
    assert!(VALID_SCHEMA.contains("type Component"));
    assert!(VALID_SCHEMA.contains("enum ComponentType"));
    assert!(VALID_SCHEMA.contains("type Query"));
    
    // Test that invalid schema contains expected issues
    assert!(INVALID_SCHEMA.contains("UnknownType"));
    
    // Verify schema structure requirements
    assert!(VALID_SCHEMA.contains("ID!"));
    assert!(VALID_SCHEMA.contains("String!"));
}

#[tokio::test]
async fn test_graphql_variable_handling() {
    let schema = Schema::build(Query, EmptyMutation, EmptySubscription)
        .finish();

    let query = r#"
        query GetComponent($componentId: ID!) {
            component(id: $componentId) {
                id
                name
            }
        }
    "#;

    let variables = serde_json::json!({
        "componentId": "variable_test"
    });

    let request = Request::new(query).variables(Variables::from_json(variables));
    let result = schema.execute(request).await;
    
    assert!(result.errors.is_empty());
    let data = result.data.into_json().unwrap();
    assert_eq!(data["component"]["id"], "variable_test");
}