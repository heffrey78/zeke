//! # Zeke Configuration Management
//!
//! Hierarchical configuration system supporting TOML/YAML formats with schema validation,
//! environment-specific overrides, hot-reloading, and secure handling of sensitive values.

pub mod error;
pub mod formats;
pub mod loader;
pub mod manager;
pub mod schema;
pub mod security;
pub mod validation;
pub mod watcher;
pub mod env_substitution;

// Re-export main types for public API
pub use error::{ConfigError, FormatError, ValidationError};
pub use formats::{ConfigFormat, TomlFormat, YamlFormat, get_format_parser};
pub use loader::{ConfigLoader, Environment};
pub use manager::ConfigManager;
pub use schema::{ZekeConfigSchema, LoggingConfig, DatabaseConfig, ServerConfig, FeatureFlags};
pub use security::{SecretString, SensitiveValue};
pub use validation::ConfigValidator;
pub use error::ValidationErrorDetail;
pub use watcher::{ConfigWatcher, ConfigUpdate};
pub use env_substitution::EnvSubstitution;

/// Configuration management result type
pub type Result<T> = std::result::Result<T, ConfigError>;