//! Test isolation utilities to prevent cross-test contamination

use std::sync::{Arc, Mutex, Once};
use std::collections::HashMap;
use tempfile::{TempDir, NamedTempFile};
use tokio::sync::RwLock;

/// Thread-safe test counter for unique test identifiers
static TEST_COUNTER: Mutex<u64> = Mutex::new(0);
static INIT: Once = Once::new();

/// Initialize test environment (call once per test suite)
pub fn init_test_env() {
    INIT.call_once(|| {
        // Initialize tracing for tests
        let _ = tracing_subscriber::fmt()
            .with_test_writer()
            .with_env_filter("zeke=debug")
            .try_init();
    });
}

/// Get a unique test identifier
pub fn unique_test_id() -> u64 {
    let mut counter = TEST_COUNTER.lock().unwrap();
    *counter += 1;
    *counter
}

/// Isolated test environment with temporary directories and cleanup
pub struct TestEnvironment {
    pub test_id: u64,
    pub temp_dir: TempDir,
    pub work_dir: std::path::PathBuf,
    _temp_files: Vec<NamedTempFile>,
}

impl TestEnvironment {
    /// Create a new isolated test environment
    pub fn new() -> Result<Self, std::io::Error> {
        init_test_env();
        
        let test_id = unique_test_id();
        let temp_dir = TempDir::new()?;
        let work_dir = temp_dir.path().join(format!("test_{}", test_id));
        std::fs::create_dir_all(&work_dir)?;

        Ok(Self {
            test_id,
            temp_dir,
            work_dir,
            _temp_files: Vec::new(),
        })
    }

    /// Get a path within the test environment
    pub fn path(&self, relative_path: &str) -> std::path::PathBuf {
        self.work_dir.join(relative_path)
    }

    /// Create a temporary file within the test environment
    pub fn create_temp_file(&mut self, content: &str) -> Result<std::path::PathBuf, std::io::Error> {
        let mut temp_file = NamedTempFile::new_in(&self.work_dir)?;
        std::io::Write::write_all(&mut temp_file, content.as_bytes())?;
        let path = temp_file.path().to_path_buf();
        self._temp_files.push(temp_file);
        Ok(path)
    }

    /// Create a subdirectory within the test environment
    pub fn create_dir(&self, dir_name: &str) -> Result<std::path::PathBuf, std::io::Error> {
        let dir_path = self.work_dir.join(dir_name);
        std::fs::create_dir_all(&dir_path)?;
        Ok(dir_path)
    }

    /// Get the working directory path
    pub fn work_dir(&self) -> &std::path::Path {
        &self.work_dir
    }
}

/// Shared test state that can be safely accessed across async tests
#[derive(Default)]
pub struct SharedTestState {
    data: Arc<RwLock<HashMap<String, serde_json::Value>>>,
}

impl SharedTestState {
    pub fn new() -> Self {
        Self {
            data: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Set a value in the shared state
    pub async fn set<T: serde::Serialize>(&self, key: &str, value: T) -> Result<(), serde_json::Error> {
        let json_value = serde_json::to_value(value)?;
        let mut data = self.data.write().await;
        data.insert(key.to_string(), json_value);
        Ok(())
    }

    /// Get a value from the shared state
    pub async fn get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        let data = self.data.read().await;
        if let Some(value) = data.get(key) {
            serde_json::from_value(value.clone()).ok()
        } else {
            None
        }
    }

    /// Clear all shared state
    pub async fn clear(&self) {
        let mut data = self.data.write().await;
        data.clear();
    }

    /// Check if a key exists
    pub async fn contains_key(&self, key: &str) -> bool {
        let data = self.data.read().await;
        data.contains_key(key)
    }
}

/// Test database isolation using in-memory storage
pub struct IsolatedDatabase<T> {
    storage: Arc<RwLock<HashMap<String, T>>>,
    test_id: u64,
}

impl<T> IsolatedDatabase<T>
where
    T: Clone + Send + Sync + 'static,
{
    pub fn new() -> Self {
        Self {
            storage: Arc::new(RwLock::new(HashMap::new())),
            test_id: unique_test_id(),
        }
    }

    /// Insert an item with test-scoped key
    pub async fn insert(&self, key: &str, value: T) {
        let scoped_key = format!("test_{}_{}", self.test_id, key);
        let mut storage = self.storage.write().await;
        storage.insert(scoped_key, value);
    }

    /// Get an item with test-scoped key
    pub async fn get(&self, key: &str) -> Option<T> {
        let scoped_key = format!("test_{}_{}", self.test_id, key);
        let storage = self.storage.read().await;
        storage.get(&scoped_key).cloned()
    }

    /// Remove an item with test-scoped key
    pub async fn remove(&self, key: &str) -> Option<T> {
        let scoped_key = format!("test_{}_{}", self.test_id, key);
        let mut storage = self.storage.write().await;
        storage.remove(&scoped_key)
    }

    /// Clear all items for this test
    pub async fn clear(&self) {
        let test_prefix = format!("test_{}_", self.test_id);
        let mut storage = self.storage.write().await;
        storage.retain(|key, _| !key.starts_with(&test_prefix));
    }

    /// List all keys for this test
    pub async fn keys(&self) -> Vec<String> {
        let test_prefix = format!("test_{}_", self.test_id);
        let storage = self.storage.read().await;
        storage
            .keys()
            .filter(|key| key.starts_with(&test_prefix))
            .map(|key| key.strip_prefix(&test_prefix).unwrap().to_string())
            .collect()
    }
}

impl<T> Default for IsolatedDatabase<T>
where
    T: Clone + Send + Sync + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

/// Macro for creating isolated test functions that automatically clean up
#[macro_export]
macro_rules! isolated_test {
    ($test_name:ident, $test_body:expr) => {
        #[tokio::test]
        async fn $test_name() {
            let _env = $crate::isolation::TestEnvironment::new()
                .expect("Failed to create test environment");
            
            let result = async { $test_body }.await;
            
            // Cleanup happens automatically when _env goes out of scope
            result
        }
    };
}

/// Utilities for async test timing and timeouts
pub mod timing {
    use tokio::time::{Duration, timeout};
    use std::future::Future;

    /// Run a test with a timeout
    pub async fn with_timeout<F, T>(duration: Duration, future: F) -> Result<T, tokio::time::error::Elapsed>
    where
        F: Future<Output = T>,
    {
        timeout(duration, future).await
    }

    /// Standard test timeout (30 seconds)
    pub fn test_timeout() -> Duration {
        Duration::from_secs(30)
    }

    /// Quick test timeout (5 seconds)
    pub fn quick_timeout() -> Duration {
        Duration::from_secs(5)
    }

    /// Long test timeout (5 minutes)
    pub fn long_timeout() -> Duration {
        Duration::from_secs(300)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn test_environment_creates_unique_directories() {
        let env1 = TestEnvironment::new().unwrap();
        let env2 = TestEnvironment::new().unwrap();

        assert_ne!(env1.test_id, env2.test_id);
        assert_ne!(env1.work_dir, env2.work_dir);
        assert!(env1.work_dir.exists());
        assert!(env2.work_dir.exists());
    }

    #[tokio::test]
    async fn shared_test_state_isolates_data() {
        let state = SharedTestState::new();
        
        state.set("key1", "value1").await.unwrap();
        state.set("key2", 42u32).await.unwrap();

        let retrieved1: String = state.get("key1").await.unwrap();
        let retrieved2: u32 = state.get("key2").await.unwrap();

        assert_eq!(retrieved1, "value1");
        assert_eq!(retrieved2, 42);
    }

    #[tokio::test]
    async fn isolated_database_scopes_keys_by_test() {
        let db1: IsolatedDatabase<String> = IsolatedDatabase::new();
        let db2: IsolatedDatabase<String> = IsolatedDatabase::new();

        db1.insert("shared_key", "value1".to_string()).await;
        db2.insert("shared_key", "value2".to_string()).await;

        let value1 = db1.get("shared_key").await.unwrap();
        let value2 = db2.get("shared_key").await.unwrap();

        assert_eq!(value1, "value1");
        assert_eq!(value2, "value2");
    }

    #[tokio::test]
    async fn timing_utilities_work_correctly() {
        use timing::*;
        
        // Test successful operation within timeout
        let result = with_timeout(quick_timeout(), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            "completed"
        }).await;

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "completed");

        // Test timeout failure
        let result = with_timeout(Duration::from_millis(50), async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            "should_timeout"
        }).await;

        assert!(result.is_err());
    }

    isolated_test!(
        test_isolated_macro_works, {
            // This test runs in isolation with automatic cleanup
            assert!(true);
        }
    );
}