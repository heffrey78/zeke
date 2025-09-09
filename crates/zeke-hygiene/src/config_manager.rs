//! Configuration manager for hygiene rules with inheritance and hot-reloading
//!
//! This module provides a configuration manager that handles loading, merging,
//! and hot-reloading of hygiene configuration with support for inheritance
//! and environment-specific overrides.

use crate::{Result, Error};
use crate::config::*;
use crate::rules::{HygieneRules, HygieneRule};
use crate::patterns::ForbiddenPattern;
use crate::violations::RuleSeverity;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use std::sync::{Arc, RwLock};
use std::time::SystemTime;

/// Configuration manager for hygiene rules
pub struct HygieneConfigManager {
    /// Currently loaded configuration
    config: Arc<RwLock<HygieneConfig>>,
    /// Configuration file paths in priority order (highest priority first)
    config_paths: Vec<PathBuf>,
    /// Current environment name
    environment: String,
    /// Project name for project-specific overrides
    project_name: Option<String>,
    /// Team name for team-specific overrides
    team_name: Option<String>,
    /// Last modification times for config files (for hot-reload)
    file_timestamps: HashMap<PathBuf, SystemTime>,
    /// Hot-reload enabled flag
    hot_reload_enabled: bool,
}

/// Thread-safe snapshot of configuration manager state
#[derive(Debug, Clone)]
pub struct ConfigSnapshot {
    /// Shared reference to configuration
    config: Arc<RwLock<HygieneConfig>>,
    /// Environment name
    environment: String,
    /// Project name
    project_name: Option<String>,
    /// Team name
    team_name: Option<String>,
}

impl ConfigSnapshot {
    /// Get a read-only view of the configuration
    pub fn get_config(&self) -> Result<HygieneConfig> {
        self.config.read()
            .map_err(|e| Error::System {
                message: format!("Failed to acquire config read lock: {}", e),
            })
            .map(|guard| guard.clone())
    }

    /// Build HygieneRules from the snapshot
    pub fn build_hygiene_rules(&self) -> Result<HygieneRules> {
        let config = self.config.read()
            .map_err(|e| Error::System {
                message: format!("Failed to acquire config read lock: {}", e),
            })?;
        let mut rules = HygieneRules::new();

        // Apply global settings
        rules.set_enabled(config.global.enabled);
        if config.global.default_severity != RuleSeverity::Warning {
            rules.set_global_severity(config.global.default_severity.clone());
        }

        // Build rules from configuration
        for (rule_id, rule_config) in &config.rules {
            if !rule_config.enabled {
                continue;
            }

            let mut rule = HygieneRule::new(
                rule_id.clone(),
                rule_config.description.clone().unwrap_or_else(|| rule_id.clone()),
                format!("Configured rule: {}", rule_id),
            );

            rule = rule.with_enabled(rule_config.enabled);
            if let Some(severity) = &rule_config.severity {
                rule = rule.with_severity(severity.clone());
            }

            for pattern_config in &rule_config.patterns {
                let forbidden_pattern: ForbiddenPattern = pattern_config.clone().into();
                rule = rule.with_pattern(forbidden_pattern);
            }

            if !rule_config.include.is_empty() {
                rule = rule.with_includes(rule_config.include.clone());
            }
            if !rule_config.exclude.is_empty() {
                rule = rule.with_excludes(rule_config.exclude.clone());
            }

            rules.add_rule(rule);
        }

        Ok(rules)
    }

    /// Get environment name
    pub fn environment(&self) -> &str {
        &self.environment
    }

    /// Get project name
    pub fn project_name(&self) -> Option<&str> {
        self.project_name.as_deref()
    }

    /// Get team name  
    pub fn team_name(&self) -> Option<&str> {
        self.team_name.as_deref()
    }
}

impl HygieneConfigManager {
    /// Create a new configuration manager
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(HygieneConfig::default())),
            config_paths: Vec::new(),
            environment: "development".to_string(),
            project_name: None,
            team_name: None,
            file_timestamps: HashMap::new(),
            hot_reload_enabled: false,
        }
    }

    /// Add a configuration file path (higher priority than existing paths)
    pub fn add_config_path<P: Into<PathBuf>>(mut self, path: P) -> Self {
        self.config_paths.insert(0, path.into());
        self
    }

    /// Set the environment name for environment-specific overrides
    pub fn with_environment<S: Into<String>>(mut self, environment: S) -> Self {
        self.environment = environment.into();
        self
    }

    /// Set the project name for project-specific overrides
    pub fn with_project<S: Into<String>>(mut self, project_name: S) -> Self {
        self.project_name = Some(project_name.into());
        self
    }

    /// Set the team name for team-specific overrides
    pub fn with_team<S: Into<String>>(mut self, team_name: S) -> Self {
        self.team_name = Some(team_name.into());
        self
    }

    /// Load configuration from all configured sources with proper inheritance
    pub fn load_config(&mut self) -> Result<()> {
        // Start with default configuration
        let mut merged_config = HygieneConfig::default();

        // Load and merge configuration files in reverse priority order (lowest first)
        for config_path in self.config_paths.iter().rev() {
            if config_path.exists() {
                let file_config = self.load_config_file(config_path)?;
                merged_config = self.merge_configs(merged_config, file_config)?;
            }
        }

        // Apply environment-specific overrides
        if let Some(env_override) = merged_config.overrides.environment.clone().get(&self.environment) {
            merged_config = self.apply_environment_override(merged_config, env_override.clone())?;
        }

        // Apply project-specific overrides
        if let Some(project_name) = &self.project_name {
            if let Some(project_override) = merged_config.overrides.project.clone().get(project_name) {
                merged_config = self.apply_rule_overrides(merged_config, project_override.clone())?;
            }
        }

        // Apply team-specific overrides
        if let Some(team_name) = &self.team_name {
            if let Some(team_override) = merged_config.overrides.team.clone().get(team_name) {
                merged_config = self.apply_rule_overrides(merged_config, team_override.clone())?;
            }
        }

        // Store the final merged configuration
        *self.config.write()
            .map_err(|e| Error::System {
                message: format!("Failed to acquire config write lock: {}", e),
            })? = merged_config;
        Ok(())
    }

    /// Load a single configuration file
    fn load_config_file<P: AsRef<Path>>(&self, path: P) -> Result<HygieneConfig> {
        let content = fs::read_to_string(&path)
            .map_err(|e| Error::System { 
                message: format!("Failed to read config file {}: {}", path.as_ref().display(), e)
            })?;

        // Determine format from file extension
        let config = if path.as_ref().extension().and_then(|s| s.to_str()) == Some("json") {
            serde_json::from_str(&content)
                .map_err(|e| Error::System { 
                    message: format!("Invalid JSON in {}: {}", path.as_ref().display(), e)
                })?
        } else {
            // Default to TOML
            toml::from_str(&content)
                .map_err(|e| Error::System { 
                    message: format!("Invalid TOML in {}: {}", path.as_ref().display(), e)
                })?
        };

        Ok(config)
    }

    /// Merge two configurations with proper inheritance
    fn merge_configs(&self, base: HygieneConfig, override_config: HygieneConfig) -> Result<HygieneConfig> {
        let mut merged = base;

        // Merge global settings (override takes precedence)
        if override_config.global.enabled != merged.global.enabled {
            merged.global.enabled = override_config.global.enabled;
        }
        if override_config.global.default_severity != merged.global.default_severity {
            merged.global.default_severity = override_config.global.default_severity;
        }
        if override_config.global.max_violations != merged.global.max_violations {
            merged.global.max_violations = override_config.global.max_violations;
        }
        if override_config.global.fail_on_error != merged.global.fail_on_error {
            merged.global.fail_on_error = override_config.global.fail_on_error;
        }
        if override_config.global.show_suggestions != merged.global.show_suggestions {
            merged.global.show_suggestions = override_config.global.show_suggestions;
        }

        // Merge rules
        for (rule_id, rule_config) in override_config.rules {
            merged.rules.insert(rule_id, rule_config);
        }

        // Merge languages
        for (lang, lang_config) in override_config.languages {
            merged.languages.insert(lang, lang_config);
        }

        // Merge overrides
        for (project, override_rule) in override_config.overrides.project {
            merged.overrides.project.insert(project, override_rule);
        }
        for (team, override_rule) in override_config.overrides.team {
            merged.overrides.team.insert(team, override_rule);
        }
        for (user, override_rule) in override_config.overrides.user {
            merged.overrides.user.insert(user, override_rule);
        }
        for (env, env_override) in override_config.overrides.environment {
            merged.overrides.environment.insert(env, env_override);
        }

        // Merge file configurations (override patterns extend, not replace)
        merged.files.include.extend(override_config.files.include);
        merged.files.exclude.extend(override_config.files.exclude);
        if override_config.files.max_file_size != merged.files.max_file_size {
            merged.files.max_file_size = override_config.files.max_file_size;
        }
        if override_config.files.follow_symlinks != merged.files.follow_symlinks {
            merged.files.follow_symlinks = override_config.files.follow_symlinks;
        }

        Ok(merged)
    }

    /// Apply environment-specific overrides
    fn apply_environment_override(
        &self, 
        mut config: HygieneConfig, 
        env_override: EnvironmentOverride
    ) -> Result<HygieneConfig> {
        // Apply global overrides
        if let Some(global_override) = env_override.global {
            config.global = global_override;
        }

        // Apply rule overrides
        for (rule_id, rule_override) in env_override.rules {
            config = self.apply_single_rule_override(config, rule_id, rule_override)?;
        }

        Ok(config)
    }

    /// Apply rule overrides (project/team/user level)
    fn apply_rule_overrides(
        &self,
        mut config: HygieneConfig,
        rule_override: RuleOverride
    ) -> Result<HygieneConfig> {
        // For now, apply to all rules - could be made more specific
        for rule_id in config.rules.keys().cloned().collect::<Vec<_>>() {
            config = self.apply_single_rule_override(config, rule_id, rule_override.clone())?;
        }

        Ok(config)
    }

    /// Apply a single rule override
    fn apply_single_rule_override(
        &self,
        mut config: HygieneConfig,
        rule_id: String,
        rule_override: RuleOverride
    ) -> Result<HygieneConfig> {
        let rule_config = config.rules.entry(rule_id).or_insert_with(|| RuleConfig {
            enabled: true,
            severity: None,
            patterns: Vec::new(),
            include: Vec::new(),
            exclude: Vec::new(),
            description: None,
        });

        // Apply overrides
        if let Some(enabled) = rule_override.enabled {
            rule_config.enabled = enabled;
        }
        if let Some(severity) = rule_override.severity {
            rule_config.severity = Some(severity);
        }

        // Add patterns
        rule_config.patterns.extend(rule_override.add_patterns);

        // Remove patterns
        for pattern_to_remove in rule_override.remove_patterns {
            rule_config.patterns.retain(|p| p.pattern != pattern_to_remove);
        }

        Ok(config)
    }

    /// Convert configuration to HygieneRules for use with the hygiene engine
    pub fn build_hygiene_rules(&self) -> Result<HygieneRules> {
        let config = self.config.read()
            .map_err(|e| Error::System {
                message: format!("Failed to acquire config read lock: {}", e),
            })?;
        let mut rules = HygieneRules::new();

        // Apply global settings
        rules.set_enabled(config.global.enabled);
        if config.global.default_severity != RuleSeverity::Warning {
            rules.set_global_severity(config.global.default_severity.clone());
        }

        // Build rules from configuration
        for (rule_id, rule_config) in &config.rules {
            if !rule_config.enabled {
                continue;
            }

            let mut rule = HygieneRule::new(
                rule_id.clone(),
                rule_config.description.clone().unwrap_or_else(|| rule_id.clone()),
                format!("Configured rule: {}", rule_id),
            );

            // Set rule properties
            rule = rule.with_enabled(rule_config.enabled);
            if let Some(severity) = &rule_config.severity {
                rule = rule.with_severity(severity.clone());
            }

            // Add patterns
            for pattern_config in &rule_config.patterns {
                let forbidden_pattern: ForbiddenPattern = pattern_config.clone().into();
                rule = rule.with_pattern(forbidden_pattern);
            }

            // Set file patterns
            if !rule_config.include.is_empty() {
                rule = rule.with_includes(rule_config.include.clone());
            }
            if !rule_config.exclude.is_empty() {
                rule = rule.with_excludes(rule_config.exclude.clone());
            }

            rules.add_rule(rule);
        }

        Ok(rules)
    }

    /// Get the current configuration (read-only)
    pub fn get_config(&self) -> Result<HygieneConfig> {
        self.config.read()
            .map_err(|e| Error::System {
                message: format!("Failed to acquire config read lock: {}", e),
            })
            .map(|guard| guard.clone())
    }

    /// Save the current configuration to the primary config file
    pub fn save_config(&self) -> Result<()> {
        if let Some(primary_path) = self.config_paths.first() {
            let config = self.config.read()
                .map_err(|e| Error::System {
                    message: format!("Failed to acquire config read lock: {}", e),
                })?;
            let content = toml::to_string_pretty(&*config)
                .map_err(|e| Error::System { 
                    message: format!("Failed to serialize config: {}", e)
                })?;

            fs::write(primary_path, content)
                .map_err(|e| Error::System { 
                    message: format!("Failed to write config to {}: {}", primary_path.display(), e)
                })?;
        }
        Ok(())
    }

    /// Enable or disable hot-reloading of configuration files
    pub fn enable_hot_reload(mut self, enabled: bool) -> Self {
        self.hot_reload_enabled = enabled;
        self
    }

    /// Check if any configuration files have been modified and reload if needed
    pub fn check_and_reload(&mut self) -> Result<bool> {
        if !self.hot_reload_enabled {
            return Ok(false);
        }

        let mut modified = false;

        for config_path in &self.config_paths {
            if config_path.exists() {
                if let Ok(metadata) = fs::metadata(config_path) {
                    if let Ok(modified_time) = metadata.modified() {
                        let last_known = self.file_timestamps.get(config_path);
                        
                        if last_known.map_or(true, |&last| modified_time > last) {
                            self.file_timestamps.insert(config_path.clone(), modified_time);
                            modified = true;
                        }
                    }
                }
            }
        }

        if modified {
            tracing::info!("Configuration files modified, reloading...");
            self.load_config()?;
        }

        Ok(modified)
    }

    /// Reload configuration from all sources
    pub fn reload(&mut self) -> Result<()> {
        self.load_config()
    }

    /// Load configuration with caching of file modification times
    pub fn load_config_with_caching(&mut self) -> Result<()> {
        // Cache file timestamps for hot-reload
        for config_path in &self.config_paths {
            if config_path.exists() {
                if let Ok(metadata) = fs::metadata(config_path) {
                    if let Ok(modified_time) = metadata.modified() {
                        self.file_timestamps.insert(config_path.clone(), modified_time);
                    }
                }
            }
        }
        
        self.load_config()
    }

    /// Get a snapshot of the configuration manager for thread-safe access
    pub fn snapshot(&self) -> ConfigSnapshot {
        ConfigSnapshot {
            config: self.config.clone(),
            environment: self.environment.clone(),
            project_name: self.project_name.clone(),
            team_name: self.team_name.clone(),
        }
    }

    /// Dynamically add a rule at runtime
    pub fn add_runtime_rule(&mut self, rule_id: String, rule_config: RuleConfig) -> Result<()> {
        {
            let mut config = self.config.write()
                .map_err(|e| Error::System {
                    message: format!("Failed to acquire config write lock: {}", e),
                })?;
            config.rules.insert(rule_id.clone(), rule_config);
        }
        
        tracing::info!("Added runtime rule: {}", rule_id);
        Ok(())
    }

    /// Dynamically remove a rule at runtime
    pub fn remove_runtime_rule(&mut self, rule_id: &str) -> Result<Option<RuleConfig>> {
        let removed = {
            let mut config = self.config.write()
                .map_err(|e| Error::System {
                    message: format!("Failed to acquire config write lock: {}", e),
                })?;
            config.rules.remove(rule_id)
        };
        
        if removed.is_some() {
            tracing::info!("Removed runtime rule: {}", rule_id);
        }
        
        Ok(removed)
    }

    /// Update a rule's configuration at runtime
    pub fn update_runtime_rule(&mut self, rule_id: String, rule_config: RuleConfig) -> Result<()> {
        {
            let mut config = self.config.write()
                .map_err(|e| Error::System {
                    message: format!("Failed to acquire config write lock: {}", e),
                })?;
            config.rules.insert(rule_id.clone(), rule_config);
        }
        
        tracing::info!("Updated runtime rule: {}", rule_id);
        Ok(())
    }

    /// Get list of all rule IDs
    pub fn list_rule_ids(&self) -> Result<Vec<String>> {
        let config = self.config.read()
            .map_err(|e| Error::System {
                message: format!("Failed to acquire config read lock: {}", e),
            })?;
        Ok(config.rules.keys().cloned().collect())
    }

    /// Export current configuration to string (TOML format)
    pub fn export_config_toml(&self) -> Result<String> {
        let config = self.config.read()
            .map_err(|e| Error::System {
                message: format!("Failed to acquire config read lock: {}", e),
            })?;
        toml::to_string_pretty(&*config)
            .map_err(|e| Error::System { 
                message: format!("Failed to export config as TOML: {}", e)
            })
    }

    /// Export current configuration to string (JSON format)
    pub fn export_config_json(&self) -> Result<String> {
        let config = self.config.read()
            .map_err(|e| Error::System {
                message: format!("Failed to acquire config read lock: {}", e),
            })?;
        serde_json::to_string_pretty(&*config)
            .map_err(|e| Error::System { 
                message: format!("Failed to export config as JSON: {}", e)
            })
    }

    /// Create default configuration files
    pub fn create_default_config_files(&self) -> Result<()> {
        // Create a comprehensive default configuration
        let default_config = self.create_comprehensive_default_config();

        if let Some(primary_path) = self.config_paths.first() {
            // Create parent directory if it doesn't exist
            if let Some(parent) = primary_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| Error::System {
                        message: format!("Failed to create config directory {}: {}", parent.display(), e)
                    })?;
            }

            let content = toml::to_string_pretty(&default_config)
                .map_err(|e| Error::System { 
                    message: format!("Failed to serialize default config: {}", e)
                })?;

            fs::write(primary_path, content)
                .map_err(|e| Error::System { 
                    message: format!("Failed to write default config to {}: {}", primary_path.display(), e)
                })?;
        }

        Ok(())
    }

    /// Create a comprehensive default configuration
    fn create_comprehensive_default_config(&self) -> HygieneConfig {
        let mut config = HygieneConfig::default();

        // Add default rules with comprehensive patterns
        let forbidden_suffixes_rule = RuleConfig {
            enabled: true,
            severity: Some(RuleSeverity::Error),
            patterns: vec![
                PatternConfig {
                    pattern: "_new".to_string(),
                    pattern_type: PatternTypeConfig::Suffix,
                    description: Some("Forbidden suffix indicating temporary implementation".to_string()),
                    suggestion: Some("Choose a descriptive name or refactor existing function".to_string()),
                },
                PatternConfig {
                    pattern: "_temp".to_string(),
                    pattern_type: PatternTypeConfig::Suffix,
                    description: Some("Temporary suffix should be removed".to_string()),
                    suggestion: Some("Choose a permanent, descriptive name".to_string()),
                },
                PatternConfig {
                    pattern: "_fixed".to_string(),
                    pattern_type: PatternTypeConfig::Suffix,
                    description: Some("Fix should be integrated into original function".to_string()),
                    suggestion: Some("Integrate fix into original function or use descriptive name".to_string()),
                },
            ],
            include: vec!["**/*.rs".to_string(), "**/*.ts".to_string(), "**/*.js".to_string()],
            exclude: vec!["**/target/**".to_string(), "**/node_modules/**".to_string()],
            description: Some("Detects forbidden suffixes like _new, _temp, _fixed".to_string()),
        };

        let forbidden_prefixes_rule = RuleConfig {
            enabled: true,
            severity: Some(RuleSeverity::Error),
            patterns: vec![
                PatternConfig {
                    pattern: "debug_".to_string(),
                    pattern_type: PatternTypeConfig::Prefix,
                    description: Some("Debug prefix should be removed from production code".to_string()),
                    suggestion: Some("Remove debug code or use proper logging".to_string()),
                },
                PatternConfig {
                    pattern: "test_".to_string(),
                    pattern_type: PatternTypeConfig::Prefix,
                    description: Some("Test prefix outside of test modules".to_string()),
                    suggestion: Some("Move to test module or use proper test framework".to_string()),
                },
                PatternConfig {
                    pattern: "tmp_".to_string(),
                    pattern_type: PatternTypeConfig::Prefix,
                    description: Some("Temporary prefix should be removed".to_string()),
                    suggestion: Some("Choose a descriptive, permanent name".to_string()),
                },
            ],
            include: vec!["**/*.rs".to_string(), "**/*.ts".to_string(), "**/*.js".to_string()],
            exclude: vec!["**/tests/**".to_string(), "**/*test*".to_string()],
            description: Some("Detects forbidden prefixes like debug_, test_, tmp_".to_string()),
        };

        config.rules.insert("forbidden_suffixes".to_string(), forbidden_suffixes_rule);
        config.rules.insert("forbidden_prefixes".to_string(), forbidden_prefixes_rule);

        // Add language-specific configurations
        config.languages.insert("rust".to_string(), LanguageConfig {
            enabled: true,
            rules: HashMap::new(),
            patterns: vec![],
            extensions: vec!["rs".to_string()],
        });

        config.languages.insert("typescript".to_string(), LanguageConfig {
            enabled: true,
            rules: HashMap::new(),
            patterns: vec![],
            extensions: vec!["ts".to_string(), "tsx".to_string()],
        });

        config.languages.insert("javascript".to_string(), LanguageConfig {
            enabled: true,
            rules: HashMap::new(),
            patterns: vec![],
            extensions: vec!["js".to_string(), "jsx".to_string()],
        });

        config
    }
}

impl Default for HygieneConfigManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::time::Duration;

    #[test]
    fn test_config_manager_creation() {
        let manager = HygieneConfigManager::new();
        let config = manager.get_config().unwrap();
        
        assert!(config.global.enabled);
        assert_eq!(config.global.default_severity, RuleSeverity::Warning);
    }

    #[test]
    fn test_config_file_loading() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("hygiene.toml");
        
        let test_config = r#"
[global]
enabled = true
default_severity = "Error"
max_violations = 100
fail_on_error = true
show_suggestions = true

[[rules.forbidden_suffixes.patterns]]
pattern = "_custom"
pattern_type = "suffix"
description = "Custom forbidden suffix"
suggestion = "Use a better name"

[files]
include = ["**/*.rs"]
exclude = ["**/target/**"]
"#;

        fs::write(&config_path, test_config).unwrap();

        let mut manager = HygieneConfigManager::new()
            .add_config_path(&config_path);
        
        manager.load_config().unwrap();
        let config = manager.get_config().unwrap();

        assert!(config.global.enabled);
        assert_eq!(config.global.default_severity, RuleSeverity::Error);
        assert_eq!(config.global.max_violations, 100);
    }

    #[test]
    fn test_rule_building() {
        let mut manager = HygieneConfigManager::new();
        manager.load_config().unwrap();
        
        let rules = manager.build_hygiene_rules().unwrap();
        assert!(rules.enabled);
    }

    #[test]
    fn test_environment_overrides() {
        let manager = HygieneConfigManager::new()
            .with_environment("production")
            .with_project("my_project")
            .with_team("backend_team");

        assert_eq!(manager.environment, "production");
        assert_eq!(manager.project_name, Some("my_project".to_string()));
        assert_eq!(manager.team_name, Some("backend_team".to_string()));
    }

    #[test]
    fn test_default_config_creation() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("hygiene.toml");
        
        let manager = HygieneConfigManager::new()
            .add_config_path(&config_path);
        
        manager.create_default_config_files().unwrap();
        assert!(config_path.exists());

        let content = fs::read_to_string(&config_path).unwrap();
        assert!(content.contains("forbidden_suffixes"));
        assert!(content.contains("forbidden_prefixes"));
    }

    #[test]
    fn test_project_level_overrides() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("hygiene.toml");
        
        let test_config = r#"
[global]
enabled = true
default_severity = "Warning"

[rules.forbidden_suffixes]
enabled = true
severity = "Warning"

[[rules.forbidden_suffixes.patterns]]
pattern = "_old"
pattern_type = "suffix"
description = "Old suffix pattern"

[overrides.project.my_project]
enabled = true
severity = "Error"
add_patterns = [
    { pattern = "_legacy", pattern_type = "suffix", description = "Legacy code marker" }
]
reason = "Stricter rules for production project"
"#;

        fs::write(&config_path, test_config).unwrap();

        let mut manager = HygieneConfigManager::new()
            .add_config_path(&config_path)
            .with_project("my_project");
        
        manager.load_config().unwrap();
        let config = manager.get_config().unwrap();

        // Check that project override was applied
        let project_override = config.overrides.project.get("my_project").unwrap();
        assert_eq!(project_override.severity, Some(RuleSeverity::Error));
        assert_eq!(project_override.add_patterns.len(), 1);
        assert_eq!(project_override.add_patterns[0].pattern, "_legacy");
    }

    #[test] 
    fn test_team_level_overrides() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("hygiene.toml");
        
        let test_config = r#"
[global]
enabled = true
default_severity = "Warning"

[overrides.team.backend_team]
enabled = false
reason = "Backend team uses different naming conventions"
"#;

        fs::write(&config_path, test_config).unwrap();

        let mut manager = HygieneConfigManager::new()
            .add_config_path(&config_path)
            .with_team("backend_team");
        
        manager.load_config().unwrap();
        let config = manager.get_config().unwrap();

        let team_override = config.overrides.team.get("backend_team").unwrap();
        assert_eq!(team_override.enabled, Some(false));
        assert_eq!(team_override.reason.as_ref().unwrap(), "Backend team uses different naming conventions");
    }

    #[test]
    fn test_environment_specific_config() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("hygiene.toml");
        
        let test_config = r#"
[global]
enabled = true
default_severity = "Warning"
fail_on_error = false

[overrides.environment.production]
[overrides.environment.production.global]
enabled = true
default_severity = "Error" 
fail_on_error = true
max_violations = 0

[overrides.environment.development]
[overrides.environment.development.global]
enabled = true
default_severity = "Info"
fail_on_error = false
max_violations = 100
"#;

        fs::write(&config_path, test_config).unwrap();

        // Test production environment
        let mut prod_manager = HygieneConfigManager::new()
            .add_config_path(&config_path)
            .with_environment("production");
        
        prod_manager.load_config().unwrap();
        let prod_config = prod_manager.get_config().unwrap();
        
        assert_eq!(prod_config.global.default_severity, RuleSeverity::Error);
        assert!(prod_config.global.fail_on_error);
        assert_eq!(prod_config.global.max_violations, 0);

        // Test development environment
        let mut dev_manager = HygieneConfigManager::new()
            .add_config_path(&config_path)
            .with_environment("development");
        
        dev_manager.load_config().unwrap();
        let dev_config = dev_manager.get_config().unwrap();
        
        assert_eq!(dev_config.global.default_severity, RuleSeverity::Info);
        assert!(!dev_config.global.fail_on_error);
        assert_eq!(dev_config.global.max_violations, 100);
    }

    #[test]
    fn test_configuration_priority_order() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create base config
        let base_config_path = temp_dir.path().join("base.toml");
        let base_config = r#"
[global]
enabled = true
default_severity = "Info"
max_violations = 50
"#;
        fs::write(&base_config_path, base_config).unwrap();

        // Create override config (higher priority)
        let override_config_path = temp_dir.path().join("override.toml");
        let override_config = r#"
[global]
default_severity = "Error"
max_violations = 10
"#;
        fs::write(&override_config_path, override_config).unwrap();

        let mut manager = HygieneConfigManager::new()
            .add_config_path(&base_config_path)
            .add_config_path(&override_config_path); // Higher priority
        
        manager.load_config().unwrap();
        let config = manager.get_config().unwrap();

        // Override config should take precedence
        assert_eq!(config.global.default_severity, RuleSeverity::Error);
        assert_eq!(config.global.max_violations, 10);
        assert!(config.global.enabled); // From base config (not overridden)
    }

    #[test]
    fn test_config_save_and_reload() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("save_test.toml");
        
        let manager = HygieneConfigManager::new()
            .add_config_path(&config_path);
        
        // Create and save default config
        manager.create_default_config_files().unwrap();
        assert!(config_path.exists());

        // Load the saved config
        let mut loaded_manager = HygieneConfigManager::new()
            .add_config_path(&config_path);
        loaded_manager.load_config().unwrap();

        let config = loaded_manager.get_config().unwrap();
        assert!(!config.rules.is_empty());
        assert!(config.rules.contains_key("forbidden_suffixes"));
        assert!(config.rules.contains_key("forbidden_prefixes"));
    }

    #[test]
    fn test_hot_reload_functionality() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("hot_reload.toml");
        
        let initial_config = r#"
[global]
enabled = true
default_severity = "Warning"

[rules.test_rule]
enabled = true
severity = "Info"
"#;
        fs::write(&config_path, initial_config).unwrap();

        let mut manager = HygieneConfigManager::new()
            .add_config_path(&config_path)
            .enable_hot_reload(true);
        
        manager.load_config_with_caching().unwrap();
        let config = manager.get_config().unwrap();
        assert_eq!(config.global.default_severity, RuleSeverity::Warning);

        // Simulate file modification with a delay
        std::thread::sleep(Duration::from_millis(10));
        
        let updated_config = r#"
[global]
enabled = true
default_severity = "Error"

[rules.test_rule]
enabled = true
severity = "Error"
"#;
        fs::write(&config_path, updated_config).unwrap();

        // Check and reload should detect changes
        let reloaded = manager.check_and_reload().unwrap();
        assert!(reloaded);

        let config = manager.get_config().unwrap();
        assert_eq!(config.global.default_severity, RuleSeverity::Error);
    }

    #[test]
    fn test_runtime_rule_management() {
        let mut manager = HygieneConfigManager::new();
        manager.load_config().unwrap();

        // Add a runtime rule
        let rule_config = RuleConfig {
            enabled: true,
            severity: Some(RuleSeverity::Error),
            patterns: vec![PatternConfig {
                pattern: "_runtime".to_string(),
                pattern_type: PatternTypeConfig::Suffix,
                description: Some("Runtime added pattern".to_string()),
                suggestion: Some("Remove runtime suffix".to_string()),
            }],
            include: vec!["**/*.rs".to_string()],
            exclude: vec![],
            description: Some("Runtime rule".to_string()),
        };

        manager.add_runtime_rule("runtime_rule".to_string(), rule_config).unwrap();

        // Check rule was added
        let rule_ids = manager.list_rule_ids().unwrap();
        assert!(rule_ids.contains(&"runtime_rule".to_string()));

        let config = manager.get_config().unwrap();
        assert!(config.rules.contains_key("runtime_rule"));

        // Update the rule
        let updated_rule_config = RuleConfig {
            enabled: false,
            severity: Some(RuleSeverity::Warning),
            patterns: vec![],
            include: vec![],
            exclude: vec![],
            description: Some("Updated runtime rule".to_string()),
        };

        manager.update_runtime_rule("runtime_rule".to_string(), updated_rule_config).unwrap();

        let config = manager.get_config().unwrap();
        let rule = config.rules.get("runtime_rule").unwrap();
        assert!(!rule.enabled);
        assert_eq!(rule.severity, Some(RuleSeverity::Warning));

        // Remove the rule
        let removed = manager.remove_runtime_rule("runtime_rule").unwrap();
        assert!(removed.is_some());

        let rule_ids = manager.list_rule_ids().unwrap();
        assert!(!rule_ids.contains(&"runtime_rule".to_string()));
    }

    #[test]
    fn test_config_snapshot() {
        let mut manager = HygieneConfigManager::new()
            .with_environment("test")
            .with_project("test_project")
            .with_team("test_team");
        
        manager.load_config().unwrap();

        let snapshot = manager.snapshot();
        assert_eq!(snapshot.environment(), "test");
        assert_eq!(snapshot.project_name(), Some("test_project"));
        assert_eq!(snapshot.team_name(), Some("test_team"));

        let config = snapshot.get_config().unwrap();
        assert!(config.global.enabled);

        let rules = snapshot.build_hygiene_rules().unwrap();
        assert!(rules.enabled);
    }

    #[test]
    fn test_config_export() {
        let mut manager = HygieneConfigManager::new();
        manager.load_config().unwrap();

        // Test TOML export
        let toml_export = manager.export_config_toml().unwrap();
        assert!(toml_export.contains("[global]"));

        // Test JSON export
        let json_export = manager.export_config_json().unwrap();
        assert!(json_export.contains("\"global\""));

        // Verify we can parse the exported formats
        let _: HygieneConfig = toml::from_str(&toml_export).unwrap();
        let _: HygieneConfig = serde_json::from_str(&json_export).unwrap();
    }

    #[test]
    fn test_hot_reload_disabled() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("no_hot_reload.toml");
        
        let config = r#"
[global]
enabled = true
default_severity = "Warning"
"#;
        fs::write(&config_path, config).unwrap();

        let mut manager = HygieneConfigManager::new()
            .add_config_path(&config_path)
            .enable_hot_reload(false);
        
        manager.load_config_with_caching().unwrap();

        // Modify file
        let updated_config = r#"
[global]
enabled = true
default_severity = "Error"
"#;
        fs::write(&config_path, updated_config).unwrap();

        // Should not reload since hot-reload is disabled
        let reloaded = manager.check_and_reload().unwrap();
        assert!(!reloaded);

        let config = manager.get_config().unwrap();
        assert_eq!(config.global.default_severity, RuleSeverity::Warning); // Unchanged
    }
}