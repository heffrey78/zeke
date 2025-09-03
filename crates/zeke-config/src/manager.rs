use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio::sync::broadcast;
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;

use crate::{
    error::ConfigError,
    loader::{ConfigLoader, LoaderConfig, Environment},
    validation::ConfigValidator,
    watcher::{ConfigUpdate, ConfigWatcherHandle},
    schema::ZekeConfigSchema,
    security::redact_sensitive_config,
};

/// Central configuration manager that coordinates loading, validation, and hot-reloading
pub struct ConfigManager<T> {
    /// Current configuration
    current_config: Arc<RwLock<Option<T>>>,
    /// Configuration loader
    loader: ConfigLoader,
    /// Configuration watcher (optional)
    _watcher_handle: Option<ConfigWatcherHandle>,
    /// Update receiver for hot-reloading
    update_receiver: Option<broadcast::Receiver<ConfigUpdate>>,
    /// Configuration metadata
    metadata: ConfigMetadata,
    /// Health check information
    health_info: Arc<RwLock<HealthInfo>>,
}

/// Configuration metadata
#[derive(Debug, Clone)]
pub struct ConfigMetadata {
    pub config_dir: PathBuf,
    pub environment: Environment,
    pub last_loaded: Option<std::time::Instant>,
    pub load_count: u64,
    pub error_count: u64,
    pub validation_enabled: bool,
    pub hot_reload_enabled: bool,
}

/// Health information for configuration system
#[derive(Debug, Clone)]
pub struct HealthInfo {
    pub is_healthy: bool,
    pub last_successful_load: Option<std::time::Instant>,
    pub last_error: Option<String>,
    pub config_files_found: usize,
    pub validation_errors: Vec<String>,
}

impl<T> ConfigManager<T>
where
    T: DeserializeOwned + Serialize + Clone + Send + Sync + Default + 'static,
{
    /// Create a new configuration manager
    pub async fn new(config_dir: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let config_dir = config_dir.as_ref().to_path_buf();
        let environment = Environment::default();
        
        let loader_config = LoaderConfig::new(&config_dir)
            .environment(environment.clone())
            .env_substitution(true)
            .validation(true);
        
        let loader = ConfigLoader::new(loader_config)?;
        
        let metadata = ConfigMetadata {
            config_dir,
            environment,
            last_loaded: None,
            load_count: 0,
            error_count: 0,
            validation_enabled: true,
            hot_reload_enabled: false,
        };
        
        let health_info = HealthInfo {
            is_healthy: false,
            last_successful_load: None,
            last_error: None,
            config_files_found: 0,
            validation_errors: Vec::new(),
        };
        
        let mut manager = Self {
            current_config: Arc::new(RwLock::new(None)),
            loader,
            _watcher_handle: None,
            update_receiver: None,
            metadata,
            health_info: Arc::new(RwLock::new(health_info)),
        };
        
        // Load initial configuration
        manager.reload_config().await?;
        
        Ok(manager)
    }
    
    /// Create a configuration manager with custom settings
    pub async fn with_config(loader_config: LoaderConfig, enable_hot_reload: bool) -> Result<Self, ConfigError> {
        let loader = ConfigLoader::new(loader_config.clone())?;
        
        let metadata = ConfigMetadata {
            config_dir: loader_config.config_dir.clone(),
            environment: loader_config.environment.clone(),
            last_loaded: None,
            load_count: 0,
            error_count: 0,
            validation_enabled: loader_config.enable_validation,
            hot_reload_enabled: enable_hot_reload,
        };
        
        let health_info = HealthInfo {
            is_healthy: false,
            last_successful_load: None,
            last_error: None,
            config_files_found: 0,
            validation_errors: Vec::new(),
        };
        
        let mut manager = Self {
            current_config: Arc::new(RwLock::new(None)),
            loader,
            _watcher_handle: None,
            update_receiver: None,
            metadata,
            health_info: Arc::new(RwLock::new(health_info)),
        };
        
        // Load initial configuration
        manager.reload_config().await?;
        
        // Enable hot-reloading if requested
        if enable_hot_reload {
            manager.enable_hot_reload().await?;
        }
        
        Ok(manager)
    }
    
    /// Get the current configuration (thread-safe)
    pub fn get_config(&self) -> Option<T> {
        self.current_config.read().unwrap().clone()
    }
    
    /// Get a specific configuration value by path (e.g., "database.host")
    pub fn get_value(&self, path: &str) -> Option<serde_json::Value> {
        let config = self.current_config.read().unwrap();
        if let Some(ref config) = *config {
            if let Ok(config_value) = serde_json::to_value(config) {
                return self.get_nested_value(&config_value, path);
            }
        }
        None
    }
    
    /// Reload configuration from files
    pub async fn reload_config(&mut self) -> Result<(), ConfigError> {
        let _start_time = std::time::Instant::now();
        
        // Update metadata
        self.metadata.load_count += 1;
        
        // Load configuration
        let load_result = {
            let loader = self.loader.clone();
            tokio::task::spawn_blocking(move || {
                loader.load_hierarchical::<T>()
            }).await
        };
        
        match load_result {
            Ok(Ok(config)) => {
                // Update current configuration
                {
                    let mut current = self.current_config.write().unwrap();
                    *current = Some(config);
                }
                
                // Update metadata and health info
                let now = std::time::Instant::now();
                self.metadata.last_loaded = Some(now);
                
                {
                    let mut health = self.health_info.write().unwrap();
                    health.is_healthy = true;
                    health.last_successful_load = Some(now);
                    health.last_error = None;
                    health.validation_errors.clear();
                }
                
                Ok(())
            },
            Ok(Err(config_error)) => {
                self.metadata.error_count += 1;
                
                {
                    let mut health = self.health_info.write().unwrap();
                    health.is_healthy = false;
                    health.last_error = Some(config_error.to_string());
                }
                
                Err(config_error)
            },
            Err(join_error) => {
                self.metadata.error_count += 1;
                let error = ConfigError::FileSystem(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Task join error: {}", join_error)
                ));
                
                {
                    let mut health = self.health_info.write().unwrap();
                    health.is_healthy = false;
                    health.last_error = Some(error.to_string());
                }
                
                Err(error)
            }
        }
    }
    
    /// Enable hot-reloading for configuration files
    pub async fn enable_hot_reload(&mut self) -> Result<(), ConfigError> {
        if self.metadata.hot_reload_enabled {
            return Ok(()); // Already enabled
        }
        
        use crate::watcher::WatcherBuilder;
        
        // Create configuration watcher
        let watcher = WatcherBuilder::<T>::new()
            .watch_file(&self.metadata.config_dir.join("config.base.toml"))
            .watch_file(&self.metadata.config_dir.join(format!("config.{}.toml", self.metadata.environment.as_file_suffix())))
            .watch_file(&self.metadata.config_dir.join("config.local.toml"))
            .loader(self.loader.clone())
            .debounce_ms(500)
            .build()?;
        
        let (handle, mut receiver) = watcher.start();
        self._watcher_handle = Some(handle);
        
        // Spawn task to handle configuration updates
        let _current_config = Arc::clone(&self.current_config);
        tokio::spawn(async move {
            while let Ok(update) = receiver.recv().await {
                if update.reload_success {
                    // Configuration was successfully reloaded by the watcher
                    // The watcher loads the configuration internally, but we need to 
                    // trigger a reload in the manager to update our current_config
                    // This is a simplified approach - a full implementation would
                    // extract the loaded config from the watcher
                    eprintln!("Configuration file {} updated", update.file_path.display());
                } else if let Some(error) = &update.error_message {
                    eprintln!("Failed to reload configuration: {}", error);
                }
            }
        });
        
        self.metadata.hot_reload_enabled = true;
        
        Ok(())
    }
    
    /// Disable hot-reloading
    pub fn disable_hot_reload(&mut self) {
        if let Some(handle) = self._watcher_handle.take() {
            handle.stop();
        }
        self.update_receiver = None;
        self.metadata.hot_reload_enabled = false;
    }
    
    /// Get configuration metadata
    pub fn get_metadata(&self) -> ConfigMetadata {
        self.metadata.clone()
    }
    
    /// Get health information
    pub fn get_health_info(&self) -> HealthInfo {
        self.health_info.read().unwrap().clone()
    }
    
    /// Validate current configuration
    pub fn validate_config(&self) -> Result<(), Vec<String>> {
        let config = self.current_config.read().unwrap();
        
        if let Some(ref config) = *config {
            // Basic validation - can be extended
            if let Ok(_) = serde_json::to_value(config) {
                Ok(())
            } else {
                Err(vec!["Configuration is not serializable".to_string()])
            }
        } else {
            Err(vec!["No configuration loaded".to_string()])
        }
    }
    
    /// Export current configuration for debugging (sensitive values redacted)
    pub fn export_config_safe(&self) -> Option<serde_json::Value> {
        let config = self.current_config.read().unwrap();
        
        if let Some(ref config) = *config {
            Some(redact_sensitive_config(config))
        } else {
            None
        }
    }
    
    /// Update configuration with CLI overrides
    pub async fn apply_cli_overrides(&mut self, overrides: HashMap<String, String>) -> Result<(), ConfigError> {
        let current_config = self.get_config().ok_or_else(|| {
            ConfigError::Merge("No configuration loaded to apply overrides".to_string())
        })?;
        
        let updated_config = self.loader.apply_cli_overrides(current_config, &overrides)?;
        
        {
            let mut current = self.current_config.write().unwrap();
            *current = Some(updated_config);
        }
        
        Ok(())
    }
    
    /// Get configuration schema (if available)
    pub fn get_schema(&self) -> Option<serde_json::Value> {
        // This is a placeholder - in practice, you'd want to store the schema
        // when the ConfigManager is created with a validator
        None
    }
    
    /// Discover configuration files in the config directory
    fn discover_config_files(&self) -> Result<Vec<PathBuf>, ConfigError> {
        let mut files = Vec::new();
        let config_dir = &self.metadata.config_dir;
        
        if !config_dir.exists() || !config_dir.is_dir() {
            return Ok(files);
        }
        
        for entry in std::fs::read_dir(config_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_file() {
                if let Some(extension) = path.extension() {
                    if matches!(extension.to_str(), Some("toml") | Some("yaml") | Some("yml")) {
                        files.push(path);
                    }
                }
            }
        }
        
        Ok(files)
    }
    
    /// Get nested value from JSON using dot notation
    fn get_nested_value(&self, value: &serde_json::Value, path: &str) -> Option<serde_json::Value> {
        let parts: Vec<&str> = path.split('.').collect();
        let mut current = value;
        
        for part in parts {
            current = current.get(part)?;
        }
        
        Some(current.clone())
    }
    
    /// Simplified update handler - would need proper implementation
    async fn spawn_update_handler(&mut self) {
        // Simplified - in a full implementation would handle configuration updates
    }
}

/// Create a standard Zeke configuration manager
pub async fn create_zeke_config_manager(config_dir: impl AsRef<Path>) -> Result<ConfigManager<ZekeConfigSchema>, ConfigError> {
    let config_dir = config_dir.as_ref();
    
    // Create validator for Zeke schema
    let validator = ConfigValidator::from_schema::<ZekeConfigSchema>()?;
    
    let loader_config = LoaderConfig::new(config_dir)
        .environment(Environment::default())
        .env_substitution(true)
        .validation(true)
        .validator(validator);
    
    ConfigManager::with_config(loader_config, true).await
}

/// Configuration manager builder for easier setup
pub struct ManagerBuilder<T> {
    config_dir: Option<PathBuf>,
    environment: Option<Environment>,
    enable_validation: bool,
    enable_env_substitution: bool,
    enable_hot_reload: bool,
    validator: Option<ConfigValidator>,
    _phantom: std::marker::PhantomData<T>,
}

impl<T> ManagerBuilder<T>
where
    T: DeserializeOwned + Serialize + Clone + Send + Sync + Default + 'static,
{
    /// Create a new manager builder
    pub fn new() -> Self {
        Self {
            config_dir: None,
            environment: None,
            enable_validation: true,
            enable_env_substitution: true,
            enable_hot_reload: false,
            validator: None,
            _phantom: std::marker::PhantomData,
        }
    }
    
    /// Set configuration directory
    pub fn config_dir(mut self, dir: impl AsRef<Path>) -> Self {
        self.config_dir = Some(dir.as_ref().to_path_buf());
        self
    }
    
    /// Set environment
    pub fn environment(mut self, env: Environment) -> Self {
        self.environment = Some(env);
        self
    }
    
    /// Enable or disable validation
    pub fn validation(mut self, enable: bool) -> Self {
        self.enable_validation = enable;
        self
    }
    
    /// Enable or disable environment variable substitution
    pub fn env_substitution(mut self, enable: bool) -> Self {
        self.enable_env_substitution = enable;
        self
    }
    
    /// Enable or disable hot-reloading
    pub fn hot_reload(mut self, enable: bool) -> Self {
        self.enable_hot_reload = enable;
        self
    }
    
    /// Set custom validator
    pub fn validator(mut self, validator: ConfigValidator) -> Self {
        self.validator = Some(validator);
        self
    }
    
    /// Build the configuration manager
    pub async fn build(self) -> Result<ConfigManager<T>, ConfigError> {
        let config_dir = self.config_dir.ok_or_else(|| {
            ConfigError::Merge("Configuration directory is required".to_string())
        })?;
        
        let environment = self.environment.unwrap_or_default();
        
        let mut loader_config = LoaderConfig::new(config_dir)
            .environment(environment)
            .env_substitution(self.enable_env_substitution)
            .validation(self.enable_validation);
        
        if let Some(validator) = self.validator {
            loader_config = loader_config.validator(validator);
        }
        
        ConfigManager::with_config(loader_config, self.enable_hot_reload).await
    }
}

impl<T> Default for ManagerBuilder<T>
where
    T: DeserializeOwned + Serialize + Clone + Send + Sync + Default + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;
    // Removed unused imports
    
    #[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Default)]
    struct TestConfig {
        name: String,
        value: i32,
        nested: NestedConfig,
    }
    
    #[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
    struct NestedConfig {
        flag: bool,
        items: Vec<String>,
    }
    
    impl Default for NestedConfig {
        fn default() -> Self {
            Self {
                flag: false,
                items: vec![],
            }
        }
    }
    
    #[tokio::test]
    async fn test_config_manager_creation() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create a basic config file
        let config = TestConfig {
            name: "test".to_string(),
            value: 42,
            nested: NestedConfig {
                flag: true,
                items: vec!["item1".to_string(), "item2".to_string()],
            },
        };
        
        let config_content = toml::to_string_pretty(&config).unwrap();
        fs::write(temp_dir.path().join("config.base.toml"), config_content).unwrap();
        
        let manager = ConfigManager::<TestConfig>::new(temp_dir.path()).await.unwrap();
        
        let loaded_config = manager.get_config().unwrap();
        assert_eq!(loaded_config, config);
    }
    
    #[tokio::test]
    async fn test_config_manager_with_builder() {
        let temp_dir = TempDir::new().unwrap();
        
        let config = TestConfig {
            name: "builder_test".to_string(),
            value: 100,
            ..Default::default()
        };
        
        let config_content = toml::to_string_pretty(&config).unwrap();
        fs::write(temp_dir.path().join("config.base.toml"), config_content).unwrap();
        
        let manager = ManagerBuilder::<TestConfig>::new()
            .config_dir(temp_dir.path())
            .environment(Environment::Development)
            .validation(false)
            .hot_reload(false)
            .build()
            .await
            .unwrap();
        
        let loaded_config = manager.get_config().unwrap();
        assert_eq!(loaded_config.name, "builder_test");
        assert_eq!(loaded_config.value, 100);
    }
    
    #[tokio::test]
    async fn test_get_nested_value() {
        let temp_dir = TempDir::new().unwrap();
        
        let config = TestConfig {
            name: "nested_test".to_string(),
            value: 50,
            nested: NestedConfig {
                flag: true,
                items: vec!["a".to_string(), "b".to_string()],
            },
        };
        
        let config_content = toml::to_string_pretty(&config).unwrap();
        fs::write(temp_dir.path().join("config.base.toml"), config_content).unwrap();
        
        let manager = ConfigManager::<TestConfig>::new(temp_dir.path()).await.unwrap();
        
        // Test getting nested values
        let name_value = manager.get_value("name").unwrap();
        assert_eq!(name_value.as_str().unwrap(), "nested_test");
        
        let flag_value = manager.get_value("nested.flag").unwrap();
        assert_eq!(flag_value.as_bool().unwrap(), true);
        
        let items_value = manager.get_value("nested.items").unwrap();
        assert!(items_value.is_array());
    }
    
    #[tokio::test]
    async fn test_cli_overrides() {
        let temp_dir = TempDir::new().unwrap();
        
        let config = TestConfig {
            name: "original".to_string(),
            value: 1,
            ..Default::default()
        };
        
        let config_content = toml::to_string_pretty(&config).unwrap();
        fs::write(temp_dir.path().join("config.base.toml"), config_content).unwrap();
        
        let mut manager = ConfigManager::<TestConfig>::new(temp_dir.path()).await.unwrap();
        
        let mut overrides = HashMap::new();
        overrides.insert("name".to_string(), "overridden".to_string());
        overrides.insert("value".to_string(), "999".to_string());
        
        manager.apply_cli_overrides(overrides).await.unwrap();
        
        let updated_config = manager.get_config().unwrap();
        assert_eq!(updated_config.name, "overridden");
        assert_eq!(updated_config.value, 999);
    }
    
    #[tokio::test]
    async fn test_config_validation() {
        let temp_dir = TempDir::new().unwrap();
        
        let config = TestConfig {
            name: "valid_config".to_string(),
            value: 42,
            ..Default::default()
        };
        
        let config_content = toml::to_string_pretty(&config).unwrap();
        fs::write(temp_dir.path().join("config.base.toml"), config_content).unwrap();
        
        let manager = ConfigManager::<TestConfig>::new(temp_dir.path()).await.unwrap();
        
        let validation_result = manager.validate_config();
        assert!(validation_result.is_ok());
    }
    
    #[tokio::test]
    async fn test_health_info() {
        let temp_dir = TempDir::new().unwrap();
        
        let config = TestConfig::default();
        let config_content = toml::to_string_pretty(&config).unwrap();
        fs::write(temp_dir.path().join("config.base.toml"), config_content).unwrap();
        
        let manager = ConfigManager::<TestConfig>::new(temp_dir.path()).await.unwrap();
        
        let health = manager.get_health_info();
        assert!(health.is_healthy);
        assert!(health.last_successful_load.is_some());
        assert!(health.last_error.is_none());
    }
    
    #[tokio::test]
    async fn test_safe_export() {
        let temp_dir = TempDir::new().unwrap();
        
        let config = TestConfig {
            name: "export_test".to_string(),
            value: 123,
            ..Default::default()
        };
        
        let config_content = toml::to_string_pretty(&config).unwrap();
        fs::write(temp_dir.path().join("config.base.toml"), config_content).unwrap();
        
        let manager = ConfigManager::<TestConfig>::new(temp_dir.path()).await.unwrap();
        
        let exported = manager.export_config_safe().unwrap();
        assert!(exported.is_object());
        assert_eq!(exported.get("name").unwrap().as_str().unwrap(), "export_test");
    }
}