use std::path::{Path, PathBuf};
use std::collections::HashMap;
use serde::{Serialize, de::DeserializeOwned};
use crate::error::ConfigError;
use crate::formats::get_format_parser;
use crate::env_substitution::EnvSubstitution;
use crate::validation::ConfigValidator;

/// Environment types for configuration loading
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Environment {
    Development,
    Staging,
    Production,
    Test,
    Custom(String),
}

impl Environment {
    /// Get the environment from string
    pub fn from_str(env: &str) -> Self {
        match env.to_lowercase().as_str() {
            "dev" | "development" => Self::Development,
            "staging" | "stage" => Self::Staging,
            "prod" | "production" => Self::Production,
            "test" => Self::Test,
            other => Self::Custom(other.to_string()),
        }
    }
    
    /// Get the string representation for file naming
    pub fn as_file_suffix(&self) -> String {
        match self {
            Self::Development => "dev".to_string(),
            Self::Staging => "staging".to_string(),
            Self::Production => "prod".to_string(),
            Self::Test => "test".to_string(),
            Self::Custom(name) => name.clone(),
        }
    }
    
    /// Get the environment from environment variable
    pub fn from_env() -> Self {
        std::env::var("APP_ENV")
            .or_else(|_| std::env::var("ENVIRONMENT"))
            .or_else(|_| std::env::var("NODE_ENV"))
            .map(|env| Self::from_str(&env))
            .unwrap_or(Self::Development)
    }
}

impl Default for Environment {
    fn default() -> Self {
        Self::from_env()
    }
}

/// Configuration loading configuration
#[derive(Debug, Clone)]
pub struct LoaderConfig {
    /// Base configuration directory
    pub config_dir: PathBuf,
    /// Environment to load
    pub environment: Environment,
    /// Enable environment variable substitution
    pub enable_env_substitution: bool,
    /// Enable validation
    pub enable_validation: bool,
    /// Custom configuration file patterns
    pub file_patterns: Vec<String>,
    /// Validation schema
    pub validator: Option<ConfigValidator>,
}

impl LoaderConfig {
    /// Create a new loader configuration
    pub fn new<P: AsRef<Path>>(config_dir: P) -> Self {
        Self {
            config_dir: config_dir.as_ref().to_path_buf(),
            environment: Environment::default(),
            enable_env_substitution: true,
            enable_validation: true,
            file_patterns: vec![
                "config.base.{ext}".to_string(),
                "config.{env}.{ext}".to_string(),
                "config.local.{ext}".to_string(),
            ],
            validator: None,
        }
    }
    
    /// Set the environment
    pub fn environment(mut self, env: Environment) -> Self {
        self.environment = env;
        self
    }
    
    /// Enable or disable environment variable substitution
    pub fn env_substitution(mut self, enable: bool) -> Self {
        self.enable_env_substitution = enable;
        self
    }
    
    /// Enable or disable validation
    pub fn validation(mut self, enable: bool) -> Self {
        self.enable_validation = enable;
        self
    }
    
    /// Set custom file patterns
    pub fn file_patterns(mut self, patterns: Vec<String>) -> Self {
        self.file_patterns = patterns;
        self
    }
    
    /// Set validator
    pub fn validator(mut self, validator: ConfigValidator) -> Self {
        self.validator = Some(validator);
        self
    }
}

/// Hierarchical configuration loader
#[derive(Debug)]
pub struct ConfigLoader {
    config: LoaderConfig,
    env_processor: EnvSubstitution,
}

impl Clone for ConfigLoader {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            env_processor: EnvSubstitution::new().expect("EnvSubstitution should be creatable"),
        }
    }
}

impl ConfigLoader {
    /// Create a new configuration loader
    pub fn new(config: LoaderConfig) -> Result<Self, ConfigError> {
        let env_processor = if config.enable_env_substitution {
            crate::env_substitution::create_standard_processor()?
        } else {
            EnvSubstitution::new()?
        };
        
        Ok(Self {
            config,
            env_processor,
        })
    }
    
    /// Load hierarchical configuration
    pub fn load_hierarchical<T>(&self) -> Result<T, ConfigError>
    where
        T: DeserializeOwned + Serialize + Clone + Default,
    {
        let config_layers = self.discover_config_files()?;
        let merged_config = self.load_and_merge_configs::<T>(&config_layers)?;
        
        // Validate if enabled
        if let Some(validator) = &self.config.validator {
            if self.config.enable_validation {
                validator.validate(&merged_config, "merged_config")?;
            }
        }
        
        Ok(merged_config)
    }
    
    /// Load configuration from specific file
    pub fn load_from_file<T>(&self, file_path: &Path) -> Result<T, ConfigError>
    where
        T: DeserializeOwned + Serialize,
    {
        // Check if file exists
        if !file_path.exists() {
            return Err(ConfigError::FileSystem(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Configuration file not found: {}", file_path.display())
            )));
        }
        
        // Read file content
        let content = std::fs::read_to_string(file_path)?;
        
        // Apply environment variable substitution if enabled
        let processed_content = if self.config.enable_env_substitution {
            self.env_processor.process_config_content(&content, &file_path.display().to_string())?
        } else {
            content
        };
        
        // Parse configuration
        let parser = get_format_parser(file_path)?;
        let config: T = parser.parse_from_str(&processed_content, &file_path.display().to_string())?;
        
        // Validate if enabled
        if let Some(validator) = &self.config.validator {
            if self.config.enable_validation {
                validator.validate(&config, &file_path.display().to_string())?;
            }
        }
        
        Ok(config)
    }
    
    /// Discover configuration files based on patterns
    fn discover_config_files(&self) -> Result<Vec<ConfigFile>, ConfigError> {
        let mut config_files = Vec::new();
        let supported_extensions = ["toml", "yaml", "yml"];
        
        for pattern in &self.config.file_patterns {
            for &ext in &supported_extensions {
                let file_pattern = pattern
                    .replace("{env}", &self.config.environment.as_file_suffix())
                    .replace("{ext}", ext);
                
                let file_path = self.config.config_dir.join(&file_pattern);
                
                if file_path.exists() {
                    config_files.push(ConfigFile {
                        path: file_path,
                        priority: self.get_file_priority(pattern),
                        pattern: pattern.clone(),
                    });
                }
            }
        }
        
        // Sort by priority (lower number = higher priority)
        config_files.sort_by_key(|f| f.priority);
        
        
        Ok(config_files)
    }
    
    /// Get file priority based on pattern
    fn get_file_priority(&self, pattern: &str) -> u32 {
        if pattern.contains("base") {
            100 // Base configuration has lowest priority
        } else if pattern.contains("{env}") {
            50 // Environment-specific config
        } else if pattern.contains("local") {
            10 // Local configuration has highest priority
        } else {
            75 // Default priority
        }
    }
    
    /// Load and merge multiple configuration files
    fn load_and_merge_configs<T>(&self, config_files: &[ConfigFile]) -> Result<T, ConfigError>
    where
        T: DeserializeOwned + Serialize + Clone + Default,
    {
        if config_files.is_empty() {
            return Ok(T::default());
        }
        
        // Load all configuration files
        let mut configs = Vec::new();
        for config_file in config_files {
            match self.load_from_file::<serde_json::Value>(&config_file.path) {
                Ok(config) => configs.push((config, &config_file.path)),
                Err(e) => {
                    eprintln!("Warning: Failed to load {}: {}", config_file.path.display(), e);
                    continue;
                }
            }
        }
        
        if configs.is_empty() {
            return Ok(T::default());
        }
        
        // Start with the last (lowest priority) configuration
        let mut merged = configs.last().unwrap().0.clone();
        
        // Merge each higher priority configuration on top
        for (config, path) in configs.iter().rev().skip(1) {
            merged = self.merge_json_values(&merged, config)
                .map_err(|e| ConfigError::Merge(format!("Failed to merge {}: {}", path.display(), e)))?;
        }
        
        // Convert back to target type
        let result: T = serde_json::from_value(merged)
            .map_err(|e| ConfigError::Merge(format!("JSON conversion error: {}", e)))?;
        
        Ok(result)
    }
    
    /// Merge two JSON values (recursive merge for objects)
    fn merge_json_values(&self, base: &serde_json::Value, override_val: &serde_json::Value) -> Result<serde_json::Value, String> {
        match (base, override_val) {
            (serde_json::Value::Object(base_obj), serde_json::Value::Object(override_obj)) => {
                let mut merged = base_obj.clone();
                
                for (key, value) in override_obj {
                    match merged.get(key) {
                        Some(base_value) => {
                            // Recursively merge if both are objects
                            let merged_value = self.merge_json_values(base_value, value)?;
                            merged.insert(key.clone(), merged_value);
                        },
                        None => {
                            // Key doesn't exist in base, add it
                            merged.insert(key.clone(), value.clone());
                        }
                    }
                }
                
                Ok(serde_json::Value::Object(merged))
            },
            _ => {
                // For non-objects, override completely
                Ok(override_val.clone())
            }
        }
    }
    
    /// Apply CLI argument overrides
    pub fn apply_cli_overrides<T>(&self, config: T, overrides: &HashMap<String, String>) -> Result<T, ConfigError>
    where
        T: Serialize + DeserializeOwned,
    {
        if overrides.is_empty() {
            return Ok(config);
        }
        
        // Convert config to JSON for manipulation
        let mut config_value = serde_json::to_value(&config)?;
        
        // Apply each override
        for (key_path, value) in overrides {
            self.apply_key_path_override(&mut config_value, key_path, value)?;
        }
        
        // Convert back to target type
        let result: T = serde_json::from_value(config_value)
            .map_err(|e| ConfigError::Merge(format!("JSON conversion error: {}", e)))?;
        
        Ok(result)
    }
    
    /// Apply a single key path override
    fn apply_key_path_override(&self, config: &mut serde_json::Value, key_path: &str, value: &str) -> Result<(), ConfigError> {
        let path_parts: Vec<&str> = key_path.split('.').collect();
        
        // Navigate to the parent object
        let mut current = config;
        for part in &path_parts[..path_parts.len().saturating_sub(1)] {
            current = current.get_mut(part)
                .ok_or_else(|| ConfigError::Merge(format!("Path not found: {}", part)))?;
        }
        
        // Set the final value
        if let Some(final_key) = path_parts.last() {
            let parsed_value = self.parse_cli_value(value);
            
            if let serde_json::Value::Object(obj) = current {
                obj.insert(final_key.to_string(), parsed_value);
            } else {
                return Err(ConfigError::Merge("Cannot set value on non-object".to_string()));
            }
        }
        
        Ok(())
    }
    
    /// Parse CLI value to appropriate JSON type
    fn parse_cli_value(&self, value: &str) -> serde_json::Value {
        // Try to parse as different types
        if let Ok(bool_val) = value.parse::<bool>() {
            return serde_json::Value::Bool(bool_val);
        }
        
        if let Ok(int_val) = value.parse::<i64>() {
            return serde_json::Value::Number(serde_json::Number::from(int_val));
        }
        
        if let Ok(float_val) = value.parse::<f64>() {
            if let Some(num) = serde_json::Number::from_f64(float_val) {
                return serde_json::Value::Number(num);
            }
        }
        
        // Default to string
        serde_json::Value::String(value.to_string())
    }
}

/// Configuration file information
#[derive(Debug, Clone)]
struct ConfigFile {
    path: PathBuf,
    priority: u32,
    pattern: String,
}

/// Create a standard configuration loader
pub fn create_standard_loader<P: AsRef<Path>>(config_dir: P, environment: Option<Environment>) -> Result<ConfigLoader, ConfigError> {
    let env = environment.unwrap_or_default();
    
    let config = LoaderConfig::new(config_dir)
        .environment(env)
        .env_substitution(true)
        .validation(true);
    
    ConfigLoader::new(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;
    
    #[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
    struct TestConfig {
        #[serde(default)]
        app_name: String,
        #[serde(default)]
        port: u16,
        #[serde(default)]
        debug: bool,
        #[serde(default)]
        database: DatabaseConfig,
    }
    
    #[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
    struct DatabaseConfig {
        #[serde(default)]
        host: String,
        #[serde(default)]
        port: u16,
        #[serde(default)]
        name: String,
    }
    
    impl merge::Merge for TestConfig {
        fn merge(&mut self, other: Self) {
            if !other.app_name.is_empty() {
                self.app_name = other.app_name;
            }
            if other.port != 0 {
                self.port = other.port;
            }
            // For bool, always take the other value if it's different from default
            if other.debug {
                self.debug = other.debug;
            }
            self.database.merge(other.database);
        }
    }
    
    impl merge::Merge for DatabaseConfig {
        fn merge(&mut self, other: Self) {
            if !other.host.is_empty() {
                self.host = other.host;
            }
            if other.port != 0 {
                self.port = other.port;
            }
            if !other.name.is_empty() {
                self.name = other.name;
            }
        }
    }
    
    impl Default for TestConfig {
        fn default() -> Self {
            Self {
                app_name: "test_app".to_string(),
                port: 8080,
                debug: false,
                database: DatabaseConfig::default(),
            }
        }
    }
    
    impl Default for DatabaseConfig {
        fn default() -> Self {
            Self {
                host: "localhost".to_string(),
                port: 5432,
                name: "test_db".to_string(),
            }
        }
    }
    
    #[test]
    fn test_environment_from_string() {
        assert_eq!(Environment::from_str("dev"), Environment::Development);
        assert_eq!(Environment::from_str("staging"), Environment::Staging);
        assert_eq!(Environment::from_str("production"), Environment::Production);
        assert_eq!(Environment::from_str("custom"), Environment::Custom("custom".to_string()));
    }
    
    #[test]
    fn test_single_file_loading() {
        let temp_dir = TempDir::new().unwrap();
        
        let config = TestConfig {
            app_name: "single_test".to_string(),
            port: 9000,
            debug: true,
            database: DatabaseConfig {
                host: "db.example.com".to_string(),
                port: 3306,
                name: "single_db".to_string(),
            },
        };
        
        // Write test configuration
        let config_content = toml::to_string_pretty(&config).unwrap();
        let config_path = temp_dir.path().join("test.toml");
        fs::write(&config_path, config_content).unwrap();
        
        // Load configuration
        let loader_config = LoaderConfig::new(temp_dir.path())
            .validation(false); // Skip validation for this test
        let loader = ConfigLoader::new(loader_config).unwrap();
        
        let loaded_config: TestConfig = loader.load_from_file(&config_path).unwrap();
        assert_eq!(loaded_config, config);
    }
    
    #[test]
    fn test_hierarchical_loading() {
        let temp_dir = TempDir::new().unwrap();
        
        // Base configuration
        let base_config = r#"
            app_name = "test_app"
            port = 8080
            debug = false
            
            [database]
            host = "localhost"
            port = 5432
            name = "base_db"
        "#;
        fs::write(temp_dir.path().join("config.base.toml"), base_config).unwrap();
        
        // Development override
        let dev_config = r#"
            debug = true
            port = 3000
            
            [database]
            name = "dev_db"
        "#;
        fs::write(temp_dir.path().join("config.dev.toml"), dev_config).unwrap();
        
        // Local override
        let local_config = r#"
            [database]
            host = "local.db"
        "#;
        fs::write(temp_dir.path().join("config.local.toml"), local_config).unwrap();
        
        // Load configuration
        let loader_config = LoaderConfig::new(temp_dir.path())
            .environment(Environment::Development)
            .validation(false);
        let loader = ConfigLoader::new(loader_config).unwrap();
        
        let loaded_config: TestConfig = loader.load_hierarchical().unwrap();
        
        
        // Verify merged configuration
        assert_eq!(loaded_config.app_name, "test_app"); // From base
        assert_eq!(loaded_config.port, 3000); // From dev override
        assert!(loaded_config.debug); // From dev override
        assert_eq!(loaded_config.database.host, "local.db"); // From local override
        assert_eq!(loaded_config.database.port, 5432); // From base
        assert_eq!(loaded_config.database.name, "dev_db"); // From dev override
    }
    
    #[test]
    fn test_environment_variable_substitution() {
        let temp_dir = TempDir::new().unwrap();
        
        std::env::set_var("TEST_APP_NAME", "env_app");
        std::env::set_var("TEST_PORT", "9999");
        
        let config_with_env_vars = r#"
            app_name = "${TEST_APP_NAME}"
            port = ${TEST_PORT}
            debug = ${TEST_DEBUG:-false}
            
            [database]
            host = "${TEST_DB_HOST:-localhost}"
            port = 5432
            name = "test_db"
        "#;
        
        let config_path = temp_dir.path().join("config.toml");
        fs::write(&config_path, config_with_env_vars).unwrap();
        
        let loader_config = LoaderConfig::new(temp_dir.path())
            .env_substitution(true)
            .validation(false);
        let loader = ConfigLoader::new(loader_config).unwrap();
        
        let loaded_config: TestConfig = loader.load_from_file(&config_path).unwrap();
        
        assert_eq!(loaded_config.app_name, "env_app");
        assert_eq!(loaded_config.port, 9999);
        assert!(!loaded_config.debug); // Default value
        assert_eq!(loaded_config.database.host, "localhost"); // Default value
    }
    
    #[test]
    fn test_cli_overrides() {
        let temp_dir = TempDir::new().unwrap();
        
        let base_config = TestConfig::default();
        
        let loader_config = LoaderConfig::new(temp_dir.path());
        let loader = ConfigLoader::new(loader_config).unwrap();
        
        let mut overrides = HashMap::new();
        overrides.insert("port".to_string(), "9090".to_string());
        overrides.insert("debug".to_string(), "true".to_string());
        overrides.insert("database.host".to_string(), "override.db".to_string());
        
        let overridden_config: TestConfig = loader.apply_cli_overrides(base_config, &overrides).unwrap();
        
        assert_eq!(overridden_config.port, 9090);
        assert!(overridden_config.debug);
        assert_eq!(overridden_config.database.host, "override.db");
        // Other values should remain unchanged
        assert_eq!(overridden_config.app_name, "test_app");
        assert_eq!(overridden_config.database.port, 5432);
    }
    
    #[test]
    fn test_missing_file_handling() {
        let temp_dir = TempDir::new().unwrap();
        
        let loader_config = LoaderConfig::new(temp_dir.path())
            .validation(false);
        let loader = ConfigLoader::new(loader_config).unwrap();
        
        // Try to load non-existent file
        let nonexistent_path = temp_dir.path().join("nonexistent.toml");
        let result: Result<TestConfig, ConfigError> = loader.load_from_file(&nonexistent_path);
        
        assert!(result.is_err());
        
        // Hierarchical loading with no files should return default
        let result: TestConfig = loader.load_hierarchical().unwrap();
        assert_eq!(result, TestConfig::default());
    }
}