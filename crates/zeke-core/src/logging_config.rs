//! # Logging Configuration
//!
//! This module provides configurable log levels, filtering, and output formatting
//! for the Zeke system with support for environment-based configuration.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use tracing::Level;
use tracing_subscriber::{
    filter::{EnvFilter, LevelFilter},
    fmt::time::ChronoUtc,
    layer::SubscriberExt,
    Layer, Registry,
};

/// Logging configuration for the Zeke system
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    /// Global log level
    pub level: LogLevel,
    /// Module-specific log levels
    pub module_levels: HashMap<String, LogLevel>,
    /// Output format configuration
    pub format: LogFormat,
    /// Whether to include file and line information
    pub include_location: bool,
    /// Whether to include thread information
    pub include_thread: bool,
    /// Whether to include timing information
    pub include_timing: bool,
    /// Whether to include correlation IDs
    pub include_correlation_id: bool,
    /// Custom filter directives
    pub filter_directives: Vec<String>,
    /// Output destinations
    pub outputs: Vec<LogOutput>,
    /// Sampling configuration for high-volume scenarios
    pub sampling: Option<SamplingConfig>,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: LogLevel::Info,
            module_levels: HashMap::new(),
            format: LogFormat::Structured,
            include_location: true,
            include_thread: true,
            include_timing: true,
            include_correlation_id: true,
            filter_directives: Vec::new(),
            outputs: vec![LogOutput::Stdout],
            sampling: None,
        }
    }
}

/// Available log levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    /// Convert to tracing::Level
    pub fn to_tracing_level(self) -> Level {
        match self {
            LogLevel::Trace => Level::TRACE,
            LogLevel::Debug => Level::DEBUG,
            LogLevel::Info => Level::INFO,
            LogLevel::Warn => Level::WARN,
            LogLevel::Error => Level::ERROR,
        }
    }

    /// Convert to LevelFilter
    pub fn to_level_filter(self) -> LevelFilter {
        match self {
            LogLevel::Trace => LevelFilter::TRACE,
            LogLevel::Debug => LevelFilter::DEBUG,
            LogLevel::Info => LevelFilter::INFO,
            LogLevel::Warn => LevelFilter::WARN,
            LogLevel::Error => LevelFilter::ERROR,
        }
    }

    /// Parse from string (case-insensitive)
    pub fn from_str(s: &str) -> Result<Self, LoggingError> {
        match s.to_lowercase().as_str() {
            "trace" => Ok(LogLevel::Trace),
            "debug" => Ok(LogLevel::Debug),
            "info" => Ok(LogLevel::Info),
            "warn" | "warning" => Ok(LogLevel::Warn),
            "error" => Ok(LogLevel::Error),
            _ => Err(LoggingError::InvalidLogLevel(s.to_string())),
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LogLevel::Trace => write!(f, "trace"),
            LogLevel::Debug => write!(f, "debug"),
            LogLevel::Info => write!(f, "info"),
            LogLevel::Warn => write!(f, "warn"),
            LogLevel::Error => write!(f, "error"),
        }
    }
}

/// Available log output formats
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogFormat {
    /// Human-readable format with colors (default for development)
    Pretty,
    /// Structured JSON format (default for production)
    Structured,
    /// Compact single-line format
    Compact,
    /// Custom format with template
    Custom(String),
}

/// Log output destinations
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogOutput {
    /// Standard output
    Stdout,
    /// Standard error
    Stderr,
    /// File output
    File { path: String, rotate: bool },
    /// Syslog output
    Syslog { facility: String },
    /// Custom output handler
    Custom(String),
}

/// Sampling configuration to reduce log volume
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingConfig {
    /// Sample rate (0.0 to 1.0)
    pub rate: f64,
    /// Maximum samples per second
    pub max_per_second: Option<u64>,
    /// Modules to exclude from sampling
    pub exclude_modules: Vec<String>,
}

/// Logging configuration errors
#[derive(Debug, thiserror::Error)]
pub enum LoggingError {
    #[error("Invalid log level: {0}")]
    InvalidLogLevel(String),
    #[error("Invalid filter directive: {0}")]
    InvalidFilterDirective(String),
    #[error("Configuration error: {0}")]
    ConfigError(String),
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

impl LoggingConfig {
    /// Create a new logging configuration builder
    pub fn builder() -> LoggingConfigBuilder {
        LoggingConfigBuilder::default()
    }

    /// Load configuration from environment variables
    pub fn from_env() -> Self {
        let mut config = Self::default();

        // Load global log level from ZEKE_LOG or RUST_LOG
        if let Ok(level_str) = std::env::var("ZEKE_LOG") {
            if let Ok(level) = LogLevel::from_str(&level_str) {
                config.level = level;
            }
        } else if let Ok(level_str) = std::env::var("RUST_LOG") {
            if let Ok(level) = LogLevel::from_str(&level_str) {
                config.level = level;
            }
        }

        // Load format from ZEKE_LOG_FORMAT
        if let Ok(format_str) = std::env::var("ZEKE_LOG_FORMAT") {
            match format_str.to_lowercase().as_str() {
                "pretty" => config.format = LogFormat::Pretty,
                "structured" | "json" => config.format = LogFormat::Structured,
                "compact" => config.format = LogFormat::Compact,
                _ => config.format = LogFormat::Custom(format_str),
            }
        }

        // Load location inclusion from ZEKE_LOG_LOCATION
        if let Ok(location_str) = std::env::var("ZEKE_LOG_LOCATION") {
            config.include_location = location_str.parse().unwrap_or(true);
        }

        // Load thread inclusion from ZEKE_LOG_THREAD
        if let Ok(thread_str) = std::env::var("ZEKE_LOG_THREAD") {
            config.include_thread = thread_str.parse().unwrap_or(true);
        }

        // Load correlation ID inclusion from ZEKE_LOG_CORRELATION
        if let Ok(correlation_str) = std::env::var("ZEKE_LOG_CORRELATION") {
            config.include_correlation_id = correlation_str.parse().unwrap_or(true);
        }

        config
    }

    /// Build an EnvFilter from this configuration
    pub fn build_env_filter(&self) -> Result<EnvFilter, LoggingError> {
        let mut filter = EnvFilter::new("");

        // Set global level
        filter = filter.add_directive(self.level.to_level_filter().into());

        // Add module-specific levels
        for (module, level) in &self.module_levels {
            let directive = format!("{}={}", module, level);
            filter = filter.add_directive(
                directive
                    .parse()
                    .map_err(|_| LoggingError::InvalidFilterDirective(directive.clone()))?,
            );
        }

        // Add custom filter directives
        for directive in &self.filter_directives {
            filter = filter.add_directive(
                directive
                    .parse()
                    .map_err(|_| LoggingError::InvalidFilterDirective(directive.clone()))?,
            );
        }

        Ok(filter)
    }

    /// Initialize logging with this configuration
    pub fn init(&self) -> Result<(), LoggingError> {
        let env_filter = self.build_env_filter()?;
        let registry = Registry::default().with(env_filter);

        // Configure format layer based on configuration
        let fmt_layer = match &self.format {
            LogFormat::Pretty => tracing_subscriber::fmt::layer()
                .pretty()
                .with_ansi(true)
                .with_target(true)
                .with_file(self.include_location)
                .with_line_number(self.include_location)
                .with_thread_ids(self.include_thread)
                .with_timer(ChronoUtc::rfc_3339())
                .boxed(),

            LogFormat::Structured => tracing_subscriber::fmt::layer()
                .json()
                .with_target(true)
                .with_file(self.include_location)
                .with_line_number(self.include_location)
                .with_thread_ids(self.include_thread)
                .with_timer(ChronoUtc::rfc_3339())
                .boxed(),

            LogFormat::Compact => tracing_subscriber::fmt::layer()
                .compact()
                .with_target(false)
                .with_file(false)
                .with_line_number(false)
                .with_thread_ids(false)
                .boxed(),

            LogFormat::Custom(_template) => {
                // For now, fall back to pretty format
                // TODO: Implement custom template formatting
                tracing_subscriber::fmt::layer()
                    .pretty()
                    .with_ansi(true)
                    .boxed()
            }
        };

        let subscriber = registry.with(fmt_layer);

        tracing::subscriber::set_global_default(subscriber)
            .map_err(|e| LoggingError::ConfigError(e.to_string()))?;

        Ok(())
    }

    /// Add a module-specific log level
    pub fn add_module_level(&mut self, module: String, level: LogLevel) {
        self.module_levels.insert(module, level);
    }

    /// Add a custom filter directive
    pub fn add_filter_directive(&mut self, directive: String) {
        self.filter_directives.push(directive);
    }

    /// Enable correlation ID logging
    pub fn with_correlation_id(mut self, enabled: bool) -> Self {
        self.include_correlation_id = enabled;
        self
    }

    /// Set sampling configuration
    pub fn with_sampling(mut self, sampling: SamplingConfig) -> Self {
        self.sampling = Some(sampling);
        self
    }
}

/// Builder for logging configuration
#[derive(Debug, Default)]
pub struct LoggingConfigBuilder {
    config: LoggingConfig,
}

impl LoggingConfigBuilder {
    pub fn level(mut self, level: LogLevel) -> Self {
        self.config.level = level;
        self
    }

    pub fn format(mut self, format: LogFormat) -> Self {
        self.config.format = format;
        self
    }

    pub fn module_level(mut self, module: impl Into<String>, level: LogLevel) -> Self {
        self.config.module_levels.insert(module.into(), level);
        self
    }

    pub fn include_location(mut self, enabled: bool) -> Self {
        self.config.include_location = enabled;
        self
    }

    pub fn include_thread(mut self, enabled: bool) -> Self {
        self.config.include_thread = enabled;
        self
    }

    pub fn include_timing(mut self, enabled: bool) -> Self {
        self.config.include_timing = enabled;
        self
    }

    pub fn include_correlation_id(mut self, enabled: bool) -> Self {
        self.config.include_correlation_id = enabled;
        self
    }

    pub fn filter_directive(mut self, directive: impl Into<String>) -> Self {
        self.config.filter_directives.push(directive.into());
        self
    }

    pub fn output(mut self, output: LogOutput) -> Self {
        self.config.outputs.push(output);
        self
    }

    pub fn sampling(mut self, sampling: SamplingConfig) -> Self {
        self.config.sampling = Some(sampling);
        self
    }

    pub fn build(self) -> LoggingConfig {
        self.config
    }
}

/// Utility functions for common logging configurations
pub mod presets {
    use super::*;

    /// Development configuration with pretty formatting and debug level
    pub fn development() -> LoggingConfig {
        LoggingConfig::builder()
            .level(LogLevel::Debug)
            .format(LogFormat::Pretty)
            .include_location(true)
            .include_thread(true)
            .include_correlation_id(true)
            .build()
    }

    /// Production configuration with structured JSON and info level
    pub fn production() -> LoggingConfig {
        LoggingConfig::builder()
            .level(LogLevel::Info)
            .format(LogFormat::Structured)
            .include_location(false)
            .include_thread(false)
            .include_correlation_id(true)
            .sampling(SamplingConfig {
                rate: 1.0,
                max_per_second: Some(1000),
                exclude_modules: vec!["hyper".to_string(), "tokio".to_string()],
            })
            .build()
    }

    /// Testing configuration with minimal output
    pub fn testing() -> LoggingConfig {
        LoggingConfig::builder()
            .level(LogLevel::Warn)
            .format(LogFormat::Compact)
            .include_location(false)
            .include_thread(false)
            .include_correlation_id(false)
            .build()
    }

    /// High-performance configuration with sampling
    pub fn high_performance() -> LoggingConfig {
        LoggingConfig::builder()
            .level(LogLevel::Info)
            .format(LogFormat::Structured)
            .include_location(false)
            .include_thread(false)
            .include_correlation_id(true)
            .sampling(SamplingConfig {
                rate: 0.1, // Sample only 10% of logs
                max_per_second: Some(100),
                exclude_modules: vec![
                    "tokio".to_string(),
                    "hyper".to_string(),
                    "tower".to_string(),
                ],
            })
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_level_parsing() {
        assert_eq!(LogLevel::from_str("info").unwrap(), LogLevel::Info);
        assert_eq!(LogLevel::from_str("INFO").unwrap(), LogLevel::Info);
        assert_eq!(LogLevel::from_str("debug").unwrap(), LogLevel::Debug);
        assert_eq!(LogLevel::from_str("warn").unwrap(), LogLevel::Warn);
        assert_eq!(LogLevel::from_str("warning").unwrap(), LogLevel::Warn);
        assert!(LogLevel::from_str("invalid").is_err());
    }

    #[test]
    fn test_log_level_ordering() {
        assert!(LogLevel::Error > LogLevel::Warn);
        assert!(LogLevel::Warn > LogLevel::Info);
        assert!(LogLevel::Info > LogLevel::Debug);
        assert!(LogLevel::Debug > LogLevel::Trace);
    }

    #[test]
    fn test_default_config() {
        let config = LoggingConfig::default();
        assert_eq!(config.level, LogLevel::Info);
        assert_eq!(config.format, LogFormat::Structured);
        assert!(config.include_location);
        assert!(config.include_thread);
        assert!(config.include_correlation_id);
    }

    #[test]
    fn test_config_builder() {
        let config = LoggingConfig::builder()
            .level(LogLevel::Debug)
            .format(LogFormat::Pretty)
            .module_level("zeke::ast", LogLevel::Trace)
            .include_location(false)
            .filter_directive("tokio=warn")
            .build();

        assert_eq!(config.level, LogLevel::Debug);
        assert_eq!(config.format, LogFormat::Pretty);
        assert_eq!(config.module_levels.get("zeke::ast"), Some(&LogLevel::Trace));
        assert!(!config.include_location);
        assert_eq!(config.filter_directives, vec!["tokio=warn"]);
    }

    #[test]
    fn test_env_filter_building() {
        let mut config = LoggingConfig::default();
        config.level = LogLevel::Debug;
        config.add_module_level("zeke::ast".to_string(), LogLevel::Trace);
        config.add_filter_directive("tokio=warn".to_string());

        let filter = config.build_env_filter();
        assert!(filter.is_ok());
    }

    #[test]
    fn test_preset_configs() {
        let dev_config = presets::development();
        assert_eq!(dev_config.level, LogLevel::Debug);
        assert_eq!(dev_config.format, LogFormat::Pretty);

        let prod_config = presets::production();
        assert_eq!(prod_config.level, LogLevel::Info);
        assert_eq!(prod_config.format, LogFormat::Structured);
        assert!(prod_config.sampling.is_some());

        let test_config = presets::testing();
        assert_eq!(test_config.level, LogLevel::Warn);
        assert_eq!(test_config.format, LogFormat::Compact);

        let perf_config = presets::high_performance();
        assert!(perf_config.sampling.is_some());
        let sampling = perf_config.sampling.unwrap();
        assert_eq!(sampling.rate, 0.1);
    }

    #[test]
    fn test_sampling_config() {
        let sampling = SamplingConfig {
            rate: 0.5,
            max_per_second: Some(100),
            exclude_modules: vec!["tokio".to_string()],
        };

        let config = LoggingConfig::builder()
            .sampling(sampling.clone())
            .build();

        assert!(config.sampling.is_some());
        let config_sampling = config.sampling.unwrap();
        assert_eq!(config_sampling.rate, 0.5);
        assert_eq!(config_sampling.max_per_second, Some(100));
        assert_eq!(config_sampling.exclude_modules, vec!["tokio"]);
    }
}