//! Qdrant test container utilities

use once_cell::sync::Lazy;
use qdrant_client::{
    Qdrant as QdrantClient,
    qdrant::{CreateCollectionBuilder, Distance, VectorParamsBuilder},
};
use std::collections::HashMap;
use testcontainers::{
    core::{IntoContainerPort, WaitFor},
    runners::AsyncRunner,
    GenericImage, ImageExt,
};
use tokio::sync::Mutex;
use uuid::Uuid;

/// Shared test container instance for performance optimization
static QDRANT_CONTAINER: Lazy<Mutex<Option<testcontainers::ContainerAsync<GenericImage>>>> =
    Lazy::new(|| Mutex::new(None));

/// Test container wrapper for Qdrant with automatic setup and cleanup
pub struct QdrantTestContainer {
    client: QdrantClient,
    collections: Vec<String>,
    container_host: String,
    container_port: u16,
}

impl QdrantTestContainer {
    /// Create a new Qdrant test container instance
    pub async fn new() -> anyhow::Result<Self> {
        let mut container_guard = QDRANT_CONTAINER.lock().await;
        
        let container = if let Some(ref container) = *container_guard {
            container
        } else {
            let new_container = GenericImage::new("qdrant/qdrant", "latest")
                .with_exposed_port(6333.tcp())
                .with_exposed_port(6334.tcp())
                .with_wait_for(WaitFor::message_on_stdout("Qdrant HTTP listening"))
                .with_wait_for(WaitFor::message_on_stdout("gRPC listening"))
                .start()
                .await?;
            
            *container_guard = Some(new_container);
            container_guard.as_ref().unwrap()
        };

        let host = container.get_host().await?;
        let port = container.get_host_port_ipv4(6333).await?;
        
        // Create client connection
        let client = QdrantClient::from_url(&format!("http://{}:{}", host, port)).build()?;
        
        // Wait for Qdrant to be fully ready
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        
        Ok(Self {
            client,
            collections: Vec::new(),
            container_host: host.to_string(),
            container_port: port,
        })
    }

    /// Create a test collection with specified vector dimensions
    pub async fn create_test_collection(
        &mut self,
        vector_size: usize,
    ) -> anyhow::Result<String> {
        let collection_name = format!("test_{}", Uuid::new_v4().simple());
        
        self.client
            .create_collection(
                CreateCollectionBuilder::new(&collection_name)
                    .vectors_config(VectorParamsBuilder::new(vector_size, Distance::Cosine)),
            )
            .await?;
        
        self.collections.push(collection_name.clone());
        Ok(collection_name)
    }

    /// Create a collection with multiple vector configurations
    pub async fn create_multi_vector_collection(
        &mut self,
        vectors_config: HashMap<String, usize>,
    ) -> anyhow::Result<String> {
        let collection_name = format!("test_{}", Uuid::new_v4().simple());
        
        let mut builder = CreateCollectionBuilder::new(&collection_name);
        
        for (vector_name, size) in vectors_config {
            builder = builder.add_vector_params(
                &vector_name,
                VectorParamsBuilder::new(size, Distance::Cosine),
            );
        }
        
        self.client.create_collection(builder).await?;
        
        self.collections.push(collection_name.clone());
        Ok(collection_name)
    }

    /// Get the Qdrant client for direct operations
    pub fn client(&self) -> &QdrantClient {
        &self.client
    }

    /// Get connection details for client creation in tests
    pub fn connection_info(&self) -> (String, u16) {
        (self.container_host.clone(), self.container_port)
    }

    /// Wait for the container to be ready with health check
    pub async fn wait_for_ready(&self) -> anyhow::Result<()> {
        for _ in 0..30 {
            match self.client.health_check().await {
                Ok(_) => return Ok(()),
                Err(_) => {
                    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                }
            }
        }
        anyhow::bail!("Qdrant container failed to become ready")
    }
}

impl Drop for QdrantTestContainer {
    fn drop(&mut self) {
        // Clean up collections on drop
        let client = self.client.clone();
        let collections = self.collections.clone();
        
        tokio::spawn(async move {
            for collection in collections {
                let _ = client.delete_collection(&collection).await;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_qdrant_container_startup() {
        let mut container = QdrantTestContainer::new().await.expect("Failed to start container");
        
        // Verify container is ready
        container.wait_for_ready().await.expect("Container not ready");
        
        // Create a test collection
        let collection = container.create_test_collection(384).await.expect("Failed to create collection");
        assert!(collection.starts_with("test_"));
        
        // Verify collection exists
        let collections = container.client().list_collections().await.expect("Failed to list collections");
        assert!(collections.collections.iter().any(|c| c.name == collection));
    }

    #[tokio::test] 
    async fn test_multi_vector_collection() {
        let mut container = QdrantTestContainer::new().await.expect("Failed to start container");
        
        let mut vectors_config = HashMap::new();
        vectors_config.insert("code".to_string(), 768);
        vectors_config.insert("docs".to_string(), 384);
        
        let collection = container
            .create_multi_vector_collection(vectors_config)
            .await
            .expect("Failed to create multi-vector collection");
        
        // Verify collection exists
        let collections = container.client().list_collections().await.expect("Failed to list collections");
        assert!(collections.collections.iter().any(|c| c.name == collection));
    }
}