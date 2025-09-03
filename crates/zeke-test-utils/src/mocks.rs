//! Mock implementations for external dependencies

use mockall::predicate::*;
use mockall::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Mock LLM API response structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockLlmResponse {
    pub content: String,
    pub model: String,
    pub usage: MockUsageStats,
    pub metadata: HashMap<String, serde_json::Value>,
}

/// Mock usage statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockUsageStats {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// Mock LLM request structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockLlmRequest {
    pub prompt: String,
    pub model: Option<String>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub parameters: HashMap<String, serde_json::Value>,
}

/// Trait for LLM API interactions (to be mocked)
#[automock]
pub trait LlmClient: Send + Sync {
    async fn generate(
        &self,
        request: MockLlmRequest,
    ) -> Result<MockLlmResponse, Box<dyn std::error::Error + Send + Sync>>;
    
    async fn generate_stream(
        &self,
        request: MockLlmRequest,
    ) -> Result<tokio::sync::mpsc::Receiver<String>, Box<dyn std::error::Error + Send + Sync>>;
    
    async fn health_check(&self) -> Result<bool, Box<dyn std::error::Error + Send + Sync>>;
}

/// Mock vector database operations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockEmbedding {
    pub vector: Vec<f32>,
    pub metadata: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockSearchResult {
    pub id: String,
    pub score: f32,
    pub payload: HashMap<String, serde_json::Value>,
}

/// Trait for vector database operations (to be mocked)
#[automock]
pub trait VectorDatabase: Send + Sync {
    async fn insert(
        &self,
        collection: &str,
        id: String,
        embedding: MockEmbedding,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    
    async fn search(
        &self,
        collection: &str,
        query_vector: Vec<f32>,
        limit: usize,
    ) -> Result<Vec<MockSearchResult>, Box<dyn std::error::Error + Send + Sync>>;
    
    async fn delete(
        &self,
        collection: &str,
        id: &str,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    
    async fn create_collection(
        &self,
        name: &str,
        vector_size: usize,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
}

/// Mock file system operations
#[automock]
pub trait FileSystem: Send + Sync {
    async fn read_file(&self, path: &str) -> Result<String, std::io::Error>;
    async fn write_file(&self, path: &str, content: &str) -> Result<(), std::io::Error>;
    async fn exists(&self, path: &str) -> bool;
    async fn list_dir(&self, path: &str) -> Result<Vec<String>, std::io::Error>;
    async fn create_dir(&self, path: &str) -> Result<(), std::io::Error>;
    async fn remove_file(&self, path: &str) -> Result<(), std::io::Error>;
}

/// Mock GraphQL schema operations
#[automock]
pub trait SchemaRepository: Send + Sync {
    async fn save_schema(
        &self,
        schema: &str,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>>; // Returns schema ID
    
    async fn load_schema(
        &self,
        id: &str,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>>;
    
    async fn validate_schema(
        &self,
        schema: &str,
    ) -> Result<bool, Box<dyn std::error::Error + Send + Sync>>;
    
    async fn list_schemas(&self) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>>;
}

/// Prebuilt mock LLM client with common responses
pub struct MockLlmClientBuilder {
    mock: MockLlmClient,
}

impl MockLlmClientBuilder {
    pub fn new() -> Self {
        Self {
            mock: MockLlmClient::new(),
        }
    }

    pub fn with_generate_response(mut self, request_matcher: impl Into<String>, response: MockLlmResponse) -> Self {
        let request_pattern = request_matcher.into();
        self.mock
            .expect_generate()
            .withf(move |req| req.prompt.contains(&request_pattern))
            .returning(move |_| Ok(response.clone()));
        self
    }

    pub fn with_health_check(mut self, healthy: bool) -> Self {
        self.mock
            .expect_health_check()
            .returning(move || {
                if healthy {
                    Ok(true)
                } else {
                    Err("Health check failed".into())
                }
            });
        self
    }

    pub fn build(self) -> MockLlmClient {
        self.mock
    }
}

impl Default for MockLlmClientBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Prebuilt mock responses for common scenarios
pub mod responses {
    use super::*;

    pub fn successful_code_analysis() -> MockLlmResponse {
        MockLlmResponse {
            content: "This code implements a data structure for managing component metadata with proper error handling and serialization support.".to_string(),
            model: "test-model".to_string(),
            usage: MockUsageStats {
                prompt_tokens: 150,
                completion_tokens: 50,
                total_tokens: 200,
            },
            metadata: HashMap::new(),
        }
    }

    pub fn requirement_analysis() -> MockLlmResponse {
        MockLlmResponse {
            content: "Based on the requirement analysis, this is a functional requirement with medium priority that affects the core data management system.".to_string(),
            model: "test-model".to_string(),
            usage: MockUsageStats {
                prompt_tokens: 200,
                completion_tokens: 75,
                total_tokens: 275,
            },
            metadata: HashMap::new(),
        }
    }

    pub fn semantic_similarity() -> Vec<MockSearchResult> {
        vec![
            MockSearchResult {
                id: "component_1".to_string(),
                score: 0.95,
                payload: HashMap::from([
                    ("name".to_string(), serde_json::json!("similar_component")),
                    ("type".to_string(), serde_json::json!("Function")),
                ]),
            },
            MockSearchResult {
                id: "component_2".to_string(),
                score: 0.78,
                payload: HashMap::from([
                    ("name".to_string(), serde_json::json!("related_component")),
                    ("type".to_string(), serde_json::json!("Class")),
                ]),
            },
        ]
    }

    pub fn test_embedding() -> MockEmbedding {
        MockEmbedding {
            vector: (0..384).map(|i| (i as f32) * 0.01).collect(),
            metadata: HashMap::from([
                ("component_type".to_string(), serde_json::json!("Function")),
                ("language".to_string(), serde_json::json!("rust")),
            ]),
        }
    }
}

/// Test utilities for creating consistent mock setups
pub struct MockEnvironment {
    pub llm_client: MockLlmClient,
    pub vector_db: MockVectorDatabase,
    pub file_system: MockFileSystem,
    pub schema_repo: MockSchemaRepository,
}

impl MockEnvironment {
    pub fn new() -> Self {
        Self {
            llm_client: MockLlmClient::new(),
            vector_db: MockVectorDatabase::new(),
            file_system: MockFileSystem::new(),
            schema_repo: MockSchemaRepository::new(),
        }
    }

    pub fn with_standard_responses(mut self) -> Self {
        // Setup standard LLM responses
        self.llm_client
            .expect_generate()
            .returning(|_| Ok(responses::successful_code_analysis()));

        self.llm_client
            .expect_health_check()
            .returning(|| Ok(true));

        // Setup standard vector DB responses
        self.vector_db
            .expect_search()
            .returning(|_, _, _| Ok(responses::semantic_similarity()));

        self.vector_db
            .expect_insert()
            .returning(|_, _, _| Ok(()));

        // Setup standard file system responses
        self.file_system
            .expect_exists()
            .returning(|_| true);

        self.file_system
            .expect_read_file()
            .returning(|_| Ok("mock file content".to_string()));

        // Setup standard schema repository responses
        self.schema_repo
            .expect_validate_schema()
            .returning(|_| Ok(true));

        self
    }
}

impl Default for MockEnvironment {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_llm_client_responds_correctly() {
        let mut mock_client = MockLlmClient::new();
        mock_client
            .expect_generate()
            .times(1)
            .returning(|_| Ok(responses::successful_code_analysis()));

        let request = MockLlmRequest {
            prompt: "Analyze this code".to_string(),
            model: Some("test".to_string()),
            max_tokens: Some(100),
            temperature: Some(0.7),
            parameters: HashMap::new(),
        };

        let response = mock_client.generate(request).await.unwrap();
        assert!(response.content.contains("code implements"));
    }

    #[tokio::test]
    async fn mock_vector_db_returns_search_results() {
        let mut mock_db = MockVectorDatabase::new();
        mock_db
            .expect_search()
            .times(1)
            .returning(|_, _, _| Ok(responses::semantic_similarity()));

        let query_vector = vec![0.1, 0.2, 0.3];
        let results = mock_db.search("test_collection", query_vector, 10).await.unwrap();
        
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].score, 0.95);
    }

    #[test]
    fn mock_environment_creates_all_mocks() {
        let env = MockEnvironment::new().with_standard_responses();
        // Test passes if no panics occur during creation
        drop(env);
    }
}