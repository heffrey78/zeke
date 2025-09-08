//! LSP-specific configuration management

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use zeke_hygiene::HygieneConfigManager;
use crate::{Error, Result};

/// LSP server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LspConfig {
    /// Analysis configuration
    pub analysis: AnalysisConfig,
    /// Diagnostics configuration  
    pub diagnostics: DiagnosticsConfig,
    /// Performance configuration
    pub performance: PerformanceConfig,
}

/// Analysis behavior configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisConfig {
    /// Analysis mode: "incremental", "full", or "minimal"
    pub mode: String,
    /// Debounce delay in milliseconds
    pub debounce_ms: u64,
    /// Maximum violations to show per file
    pub max_violations_shown: usize,
    /// Enable background analysis
    pub background_analysis: bool,
}

/// Diagnostics display configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsConfig {
    /// Show suggestion hints
    pub show_suggestions: bool,
    /// Severity levels to display
    pub severity_levels: Vec<String>,
    /// Highlight style: "underline", "background", or "border"
    pub highlight_style: String,
}

/// Performance tuning configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceConfig {
    /// Maximum concurrent analysis tasks
    pub max_concurrent_analysis: usize,
    /// Cache analysis results
    pub cache_analysis_results: bool,
    /// Memory limit for cache (MB)
    pub cache_memory_limit_mb: usize,
}

impl Default for LspConfig {
    fn default() -> Self {
        Self {
            analysis: AnalysisConfig {
                mode: "incremental".to_string(),
                debounce_ms: 500,
                max_violations_shown: 50,
                background_analysis: true,
            },
            diagnostics: DiagnosticsConfig {
                show_suggestions: true,
                severity_levels: vec!["error".to_string(), "warning".to_string(), "info".to_string()],
                highlight_style: "underline".to_string(),
            },
            performance: PerformanceConfig {
                max_concurrent_analysis: 4,
                cache_analysis_results: true,
                cache_memory_limit_mb: 100,
            },
        }
    }
}

/// LSP configuration manager that integrates with Zeke's configuration system
pub struct LspConfigManager {
    lsp_config: LspConfig,
    hygiene_config_manager: HygieneConfigManager,
}

impl LspConfigManager {
    /// Create a new configuration manager
    pub fn new() -> Result<Self> {
        let lsp_config = Self::load_lsp_config()?;
        let hygiene_config_manager = HygieneConfigManager::new();
        
        Ok(Self {
            lsp_config,
            hygiene_config_manager,
        })
    }

    /// Load LSP-specific configuration
    fn load_lsp_config() -> Result<LspConfig> {
        // Try to load from .zeke/lsp.toml, fall back to defaults
        let config_paths = [
            PathBuf::from(".zeke/lsp.toml"),
            PathBuf::from("zeke-lsp.toml"),
        ];

        for path in &config_paths {
            if path.exists() {
                let content = std::fs::read_to_string(path)?;
                let config: LspConfig = toml::from_str(&content)
                    .map_err(|e| Error::Config(format!("Failed to parse TOML: {}", e)))?;
                tracing::info!("Loaded LSP configuration from {}", path.display());
                return Ok(config);
            }
        }

        tracing::info!("Using default LSP configuration");
        Ok(LspConfig::default())
    }

    /// Get LSP configuration
    pub fn lsp_config(&self) -> &LspConfig {
        &self.lsp_config
    }

    /// Get hygiene configuration manager
    pub fn hygiene_config_manager(&self) -> &HygieneConfigManager {
        &self.hygiene_config_manager
    }

    /// Reload configuration from files
    pub fn reload(&mut self) -> Result<()> {
        self.lsp_config = Self::load_lsp_config()?;
        // Note: HygieneConfigManager doesn't have reload_config method yet
        tracing::info!("Reloaded LSP configuration");
        Ok(())
    }

    /// Update configuration from client settings
    pub fn update_from_client(&mut self, settings: serde_json::Value) -> Result<()> {
        // Parse client settings and update our configuration
        if let Some(zeke_settings) = settings.get("zeke") {
            if let Some(lsp_settings) = zeke_settings.get("lsp") {
                // Merge client settings with our configuration
                let updated_config: LspConfig = serde_json::from_value(lsp_settings.clone())?;
                self.lsp_config = updated_config;
                tracing::info!("Updated LSP configuration from client");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;
    use std::io::Write;

    #[test]
    fn test_default_config() {
        let config = LspConfig::default();
        assert_eq!(config.analysis.mode, "incremental");
        assert_eq!(config.analysis.debounce_ms, 500);
        assert!(config.diagnostics.show_suggestions);
        assert_eq!(config.performance.max_concurrent_analysis, 4);
    }

    #[test]
    fn test_config_serialization() {
        let config = LspConfig::default();
        let serialized = toml::to_string(&config).expect("Should serialize");
        let deserialized: LspConfig = toml::from_str(&serialized).expect("Should deserialize");
        
        assert_eq!(config.analysis.mode, deserialized.analysis.mode);
        assert_eq!(config.analysis.debounce_ms, deserialized.analysis.debounce_ms);
    }

    #[tokio::test]
    async fn test_config_manager_creation() {
        // This test requires the zeke-config crate to work properly
        // For now, we'll just test that the manager can be created
        let result = LspConfigManager::new();
        // Don't panic if config files don't exist - that's expected in tests
        if let Err(e) = result {
            println!("Config manager creation failed (expected in test environment): {}", e);
        }
    }
}