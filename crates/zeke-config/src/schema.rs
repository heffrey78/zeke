use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ZekeConfigSchema {
    #[schemars(description = "Logging configuration")]
    pub logging: LoggingConfig,
    
    #[schemars(description = "Database configuration")]  
    pub database: DatabaseConfig,
    
    #[schemars(description = "Server configuration")]
    pub server: ServerConfig,
    
    #[schemars(description = "Feature flags")]
    pub features: FeatureFlags,
    
    #[serde(default)]
    #[schemars(description = "Custom configuration values")]
    pub custom: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LoggingConfig {
    #[schemars(description = "Log level: trace, debug, info, warn, error")]
    pub level: String,
    
    #[schemars(description = "Log format: json, pretty, compact")]
    pub format: String,
    
    #[schemars(description = "Enable distributed tracing")]
    pub tracing: bool,
    
    #[serde(default = "default_log_file")]
    #[schemars(description = "Log file path (optional)")]
    pub file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DatabaseConfig {
    #[schemars(description = "Database host")]
    pub host: String,
    
    #[schemars(description = "Database port", range(min = 1, max = 65535))]
    pub port: u16,
    
    #[schemars(description = "Database name")]
    pub database: String,
    
    #[schemars(description = "Database username")]
    pub username: String,
    
    #[schemars(description = "Database password")]
    pub password: crate::security::SecretString,
    
    #[serde(default = "default_pool_size")]
    #[schemars(description = "Connection pool size", range(min = 1, max = 100))]
    pub pool_size: u32,
    
    #[serde(default = "default_timeout")]
    #[schemars(description = "Connection timeout in seconds")]
    pub timeout: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ServerConfig {
    #[schemars(description = "Server bind address")]
    pub host: String,
    
    #[schemars(description = "Server port", range(min = 1, max = 65535))]
    pub port: u16,
    
    #[serde(default = "default_workers")]
    #[schemars(description = "Number of worker threads")]
    pub workers: usize,
    
    #[serde(default)]
    #[schemars(description = "Enable TLS")]
    pub tls_enabled: bool,
    
    #[schemars(description = "TLS certificate path (required if TLS enabled)")]
    pub tls_cert_path: Option<String>,
    
    #[schemars(description = "TLS private key path (required if TLS enabled)")]
    pub tls_key_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FeatureFlags {
    #[serde(default)]
    #[schemars(description = "Enable hot configuration reloading")]
    pub hot_reload: bool,
    
    #[serde(default)]
    #[schemars(description = "Enable metrics collection")]
    pub metrics: bool,
    
    #[serde(default)]
    #[schemars(description = "Enable health check endpoints")]
    pub health_checks: bool,
    
    #[serde(default)]
    #[schemars(description = "Enable development mode features")]
    pub dev_mode: bool,
}

// Default value functions
fn default_log_file() -> Option<String> {
    None
}

fn default_pool_size() -> u32 {
    10
}

fn default_timeout() -> u64 {
    30
}

fn default_workers() -> usize {
    num_cpus::get()
}

impl ZekeConfigSchema {
    /// Generate JSON schema for configuration validation
    pub fn generate_json_schema() -> serde_json::Value {
        let schema = schema_for!(ZekeConfigSchema);
        serde_json::to_value(schema).expect("Schema should serialize to JSON")
    }
    
    /// Generate markdown documentation from schema
    pub fn generate_schema_docs() -> String {
        let schema = Self::generate_json_schema();
        format_schema_as_markdown(&schema)
    }
    
    /// Validate the configuration for internal consistency
    pub fn validate_internal(&self) -> Result<(), String> {
        // Validate TLS configuration
        if self.server.tls_enabled {
            if self.server.tls_cert_path.is_none() {
                return Err("TLS certificate path is required when TLS is enabled".to_string());
            }
            if self.server.tls_key_path.is_none() {
                return Err("TLS private key path is required when TLS is enabled".to_string());
            }
        }
        
        // Validate log level
        match self.logging.level.to_lowercase().as_str() {
            "trace" | "debug" | "info" | "warn" | "error" => {},
            _ => return Err(format!("Invalid log level '{}'. Must be one of: trace, debug, info, warn, error", self.logging.level)),
        }
        
        // Validate log format
        match self.logging.format.to_lowercase().as_str() {
            "json" | "pretty" | "compact" => {},
            _ => return Err(format!("Invalid log format '{}'. Must be one of: json, pretty, compact", self.logging.format)),
        }
        
        Ok(())
    }
}

impl Default for ZekeConfigSchema {
    fn default() -> Self {
        Self {
            logging: LoggingConfig {
                level: "info".to_string(),
                format: "pretty".to_string(),
                tracing: false,
                file: None,
            },
            database: DatabaseConfig {
                host: "localhost".to_string(),
                port: 5432,
                database: "zeke".to_string(),
                username: "zeke".to_string(),
                password: crate::security::SecretString::new("password".to_string()),
                pool_size: 10,
                timeout: 30,
            },
            server: ServerConfig {
                host: "127.0.0.1".to_string(),
                port: 8080,
                workers: num_cpus::get(),
                tls_enabled: false,
                tls_cert_path: None,
                tls_key_path: None,
            },
            features: FeatureFlags {
                hot_reload: true,
                metrics: true,
                health_checks: true,
                dev_mode: false,
            },
            custom: HashMap::new(),
        }
    }
}

/// Format JSON schema as markdown documentation
fn format_schema_as_markdown(schema: &serde_json::Value) -> String {
    let mut docs = String::new();
    docs.push_str("# Zeke Configuration Schema\n\n");
    
    if let Some(properties) = schema.get("properties").and_then(|p| p.as_object()) {
        for (key, value) in properties {
            docs.push_str(&format!("## {}\n\n", key));
            
            if let Some(description) = value.get("description").and_then(|d| d.as_str()) {
                docs.push_str(&format!("{}\n\n", description));
            }
            
            if let Some(props) = value.get("properties").and_then(|p| p.as_object()) {
                docs.push_str("### Fields\n\n");
                for (field_key, field_value) in props {
                    docs.push_str(&format!("- **{}**", field_key));
                    
                    if let Some(field_desc) = field_value.get("description").and_then(|d| d.as_str()) {
                        docs.push_str(&format!(": {}", field_desc));
                    }
                    
                    if let Some(field_type) = field_value.get("type").and_then(|t| t.as_str()) {
                        docs.push_str(&format!(" ({})", field_type));
                    }
                    
                    docs.push('\n');
                }
                docs.push('\n');
            }
        }
    }
    
    docs
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_default_config() {
        let config = ZekeConfigSchema::default();
        assert_eq!(config.logging.level, "info");
        assert_eq!(config.database.host, "localhost");
        assert_eq!(config.server.port, 8080);
    }
    
    #[test]
    fn test_schema_generation() {
        let schema = ZekeConfigSchema::generate_json_schema();
        assert!(schema.is_object());
        assert!(schema.get("properties").is_some());
    }
    
    #[test]
    fn test_internal_validation() {
        let mut config = ZekeConfigSchema::default();
        
        // Valid configuration should pass
        assert!(config.validate_internal().is_ok());
        
        // Invalid log level should fail
        config.logging.level = "invalid".to_string();
        assert!(config.validate_internal().is_err());
        
        // TLS enabled without cert path should fail
        config.logging.level = "info".to_string();
        config.server.tls_enabled = true;
        assert!(config.validate_internal().is_err());
    }
    
    #[test]
    fn test_documentation_generation() {
        let docs = ZekeConfigSchema::generate_schema_docs();
        assert!(docs.contains("# Zeke Configuration Schema"));
        assert!(docs.contains("## logging"));
        assert!(docs.contains("## database"));
    }
}