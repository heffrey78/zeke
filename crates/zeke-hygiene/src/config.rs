//! Hygiene configuration schema and management
//!
//! This module provides configuration structures for hygiene rules that integrate
//! with the zeke-config system for hierarchical configuration management.

use serde::{Deserialize, Serialize};
use schemars::JsonSchema;
use std::collections::HashMap;
use crate::violations::RuleSeverity;
use crate::patterns::{ForbiddenPattern, PatternType};

/// Complete hygiene configuration schema
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HygieneConfig {
    /// Global hygiene settings
    #[serde(default)]
    pub global: GlobalHygieneSettings,
    
    /// Rule definitions and customizations
    #[serde(default)]
    pub rules: HashMap<String, RuleConfig>,
    
    /// Language-specific configurations
    #[serde(default)]
    pub languages: HashMap<String, LanguageConfig>,
    
    /// Project and team-level overrides
    #[serde(default)]
    pub overrides: OverrideConfig,
    
    /// File and path configurations
    #[serde(default)]
    pub files: FileConfig,
}

/// Global hygiene settings that apply to all rules
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GlobalHygieneSettings {
    /// Enable or disable hygiene checking globally
    #[serde(default = "default_true")]
    #[schemars(description = "Enable hygiene checking globally")]
    pub enabled: bool,
    
    /// Default severity level for new violations
    #[serde(default = "default_severity")]
    #[schemars(description = "Default severity: error, warning, info")]
    pub default_severity: RuleSeverity,
    
    /// Maximum violations to report before stopping
    #[serde(default = "default_max_violations")]
    #[schemars(description = "Maximum violations to report (0 = unlimited)")]
    pub max_violations: usize,
    
    /// Fail build on violations with error severity
    #[serde(default = "default_true")]
    #[schemars(description = "Fail build on error-level violations")]
    pub fail_on_error: bool,
    
    /// Show suggestions for fixing violations
    #[serde(default = "default_true")]
    #[schemars(description = "Show fix suggestions in violation reports")]
    pub show_suggestions: bool,
}

/// Individual rule configuration
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RuleConfig {
    /// Enable or disable this specific rule
    #[serde(default = "default_true")]
    #[schemars(description = "Enable this rule")]
    pub enabled: bool,
    
    /// Override severity for this rule
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Override severity: error, warning, info")]
    pub severity: Option<RuleSeverity>,
    
    /// Custom patterns for this rule
    #[serde(default)]
    #[schemars(description = "Additional patterns to check")]
    pub patterns: Vec<PatternConfig>,
    
    /// Files to include for this rule (glob patterns)
    #[serde(default)]
    #[schemars(description = "Files to include (glob patterns)")]
    pub include: Vec<String>,
    
    /// Files to exclude from this rule (glob patterns)
    #[serde(default)]
    #[schemars(description = "Files to exclude (glob patterns)")]
    pub exclude: Vec<String>,
    
    /// Custom rule description
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Custom description for this rule")]
    pub description: Option<String>,
}

/// Pattern configuration for rules
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PatternConfig {
    /// The pattern to match
    #[schemars(description = "Pattern to match against identifiers")]
    pub pattern: String,
    
    /// Type of pattern matching
    #[schemars(description = "Pattern type: suffix, prefix, exact, regex")]
    pub pattern_type: PatternTypeConfig,
    
    /// Description of why this pattern is forbidden
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Why this pattern is forbidden")]
    pub description: Option<String>,
    
    /// Suggested replacement or fix
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Suggested fix for this pattern")]
    pub suggestion: Option<String>,
}

/// Pattern type configuration (serializable version)
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PatternTypeConfig {
    /// Forbidden suffix pattern
    Suffix,
    /// Forbidden prefix pattern  
    Prefix,
    /// Exact string match
    Exact,
    /// Regular expression pattern
    Regex,
}

/// Language-specific hygiene configuration
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LanguageConfig {
    /// Enable hygiene checking for this language
    #[serde(default = "default_true")]
    #[schemars(description = "Enable hygiene checking for this language")]
    pub enabled: bool,
    
    /// Language-specific rules to enable/disable
    #[serde(default)]
    #[schemars(description = "Rules to enable/disable for this language")]
    pub rules: HashMap<String, bool>,
    
    /// Language-specific patterns
    #[serde(default)]
    #[schemars(description = "Additional patterns specific to this language")]
    pub patterns: Vec<PatternConfig>,
    
    /// File extensions for this language
    #[serde(default)]
    #[schemars(description = "File extensions for this language")]
    pub extensions: Vec<String>,
}

/// Project and team-level override configuration
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OverrideConfig {
    /// Project-level overrides
    #[serde(default)]
    #[schemars(description = "Project-specific rule overrides")]
    pub project: HashMap<String, RuleOverride>,
    
    /// Team-level overrides  
    #[serde(default)]
    #[schemars(description = "Team-specific rule overrides")]
    pub team: HashMap<String, RuleOverride>,
    
    /// User-level overrides (for development)
    #[serde(default)]
    #[schemars(description = "User-specific rule overrides")]
    pub user: HashMap<String, RuleOverride>,
    
    /// Environment-specific overrides
    #[serde(default)]
    #[schemars(description = "Environment-specific overrides (dev, staging, prod)")]
    pub environment: HashMap<String, EnvironmentOverride>,
}

/// Rule override configuration
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RuleOverride {
    /// Override rule enabled status
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Override enabled status")]
    pub enabled: Option<bool>,
    
    /// Override rule severity
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Override severity level")]
    pub severity: Option<RuleSeverity>,
    
    /// Additional patterns to add
    #[serde(default)]
    #[schemars(description = "Additional patterns to add")]
    pub add_patterns: Vec<PatternConfig>,
    
    /// Patterns to remove
    #[serde(default)]
    #[schemars(description = "Patterns to remove (by pattern string)")]
    pub remove_patterns: Vec<String>,
    
    /// Reason for the override
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Reason for this override")]
    pub reason: Option<String>,
}

/// Environment-specific override configuration
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EnvironmentOverride {
    /// Override global settings
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Override global settings")]
    pub global: Option<GlobalHygieneSettings>,
    
    /// Override specific rules
    #[serde(default)]
    #[schemars(description = "Override specific rules")]
    pub rules: HashMap<String, RuleOverride>,
}

/// File and path configuration
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FileConfig {
    /// Global include patterns (applied to all rules)
    #[serde(default = "default_include_patterns")]
    #[schemars(description = "Global file include patterns")]
    pub include: Vec<String>,
    
    /// Global exclude patterns (applied to all rules)
    #[serde(default = "default_exclude_patterns")]
    #[schemars(description = "Global file exclude patterns")]
    pub exclude: Vec<String>,
    
    /// Maximum file size to analyze (in bytes)
    #[serde(default = "default_max_file_size")]
    #[schemars(description = "Maximum file size to analyze (bytes)")]
    pub max_file_size: u64,
    
    /// Follow symlinks when scanning files
    #[serde(default)]
    #[schemars(description = "Follow symbolic links")]
    pub follow_symlinks: bool,
}

// Default value functions for serde
fn default_true() -> bool { true }
fn default_severity() -> RuleSeverity { RuleSeverity::Warning }
fn default_max_violations() -> usize { 0 } // unlimited
fn default_max_file_size() -> u64 { 10 * 1024 * 1024 } // 10MB

fn default_include_patterns() -> Vec<String> {
    vec![
        "**/*.rs".to_string(),
        "**/*.ts".to_string(),
        "**/*.tsx".to_string(),
        "**/*.js".to_string(),
        "**/*.jsx".to_string(),
    ]
}

fn default_exclude_patterns() -> Vec<String> {
    vec![
        "**/target/**".to_string(),
        "**/node_modules/**".to_string(),
        "**/dist/**".to_string(),
        "**/build/**".to_string(),
        "**/.git/**".to_string(),
    ]
}

impl Default for HygieneConfig {
    fn default() -> Self {
        Self {
            global: GlobalHygieneSettings::default(),
            rules: HashMap::new(),
            languages: HashMap::new(),
            overrides: OverrideConfig::default(),
            files: FileConfig::default(),
        }
    }
}

impl Default for GlobalHygieneSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            default_severity: RuleSeverity::Warning,
            max_violations: 0,
            fail_on_error: true,
            show_suggestions: true,
        }
    }
}

impl Default for OverrideConfig {
    fn default() -> Self {
        Self {
            project: HashMap::new(),
            team: HashMap::new(),
            user: HashMap::new(),
            environment: HashMap::new(),
        }
    }
}

impl Default for FileConfig {
    fn default() -> Self {
        Self {
            include: default_include_patterns(),
            exclude: default_exclude_patterns(),
            max_file_size: default_max_file_size(),
            follow_symlinks: false,
        }
    }
}

// Conversion functions between config types and internal types
impl From<PatternConfig> for ForbiddenPattern {
    fn from(config: PatternConfig) -> Self {
        let pattern_type = match config.pattern_type {
            PatternTypeConfig::Suffix => PatternType::ForbiddenSuffix,
            PatternTypeConfig::Prefix => PatternType::ForbiddenPrefix,
            PatternTypeConfig::Exact => PatternType::ExactMatch,
            PatternTypeConfig::Regex => PatternType::Regex,
        };
        
        ForbiddenPattern {
            pattern: config.pattern,
            pattern_type,
            description: config.description.unwrap_or_else(|| {
                format!("Custom {} pattern", match config.pattern_type {
                    PatternTypeConfig::Suffix => "suffix",
                    PatternTypeConfig::Prefix => "prefix", 
                    PatternTypeConfig::Exact => "exact match",
                    PatternTypeConfig::Regex => "regex",
                })
            }),
            suggestion: config.suggestion,
        }
    }
}

impl From<ForbiddenPattern> for PatternConfig {
    fn from(pattern: ForbiddenPattern) -> Self {
        let pattern_type = match pattern.pattern_type {
            PatternType::ForbiddenSuffix => PatternTypeConfig::Suffix,
            PatternType::ForbiddenPrefix => PatternTypeConfig::Prefix,
            PatternType::ExactMatch => PatternTypeConfig::Exact,
            PatternType::Regex => PatternTypeConfig::Regex,
        };
        
        Self {
            pattern: pattern.pattern,
            pattern_type,
            description: Some(pattern.description),
            suggestion: pattern.suggestion,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json;

    #[test]
    fn test_hygiene_config_serialization() {
        let config = HygieneConfig::default();
        
        let json = serde_json::to_string_pretty(&config).expect("Should serialize");
        let deserialized: HygieneConfig = serde_json::from_str(&json).expect("Should deserialize");
        
        assert_eq!(config.global.enabled, deserialized.global.enabled);
        assert_eq!(config.global.default_severity, deserialized.global.default_severity);
    }

    #[test]
    fn test_pattern_config_conversion() {
        let pattern_config = PatternConfig {
            pattern: "_test".to_string(),
            pattern_type: PatternTypeConfig::Suffix,
            description: Some("Test suffix".to_string()),
            suggestion: Some("Remove suffix".to_string()),
        };
        
        let forbidden_pattern: ForbiddenPattern = pattern_config.clone().into();
        let back_to_config: PatternConfig = forbidden_pattern.into();
        
        assert_eq!(pattern_config.pattern, back_to_config.pattern);
        assert_eq!(pattern_config.suggestion, back_to_config.suggestion);
    }

    #[test]
    fn test_rule_config_defaults() {
        let rule_config = RuleConfig {
            enabled: true,
            severity: None,
            patterns: vec![],
            include: vec![],
            exclude: vec![],
            description: None,
        };
        
        assert!(rule_config.enabled);
        assert!(rule_config.severity.is_none());
        assert!(rule_config.patterns.is_empty());
    }

    #[test]
    fn test_file_config_defaults() {
        let file_config = FileConfig::default();
        
        assert!(!file_config.include.is_empty());
        assert!(!file_config.exclude.is_empty());
        assert!(file_config.include.contains(&"**/*.rs".to_string()));
        assert!(file_config.exclude.contains(&"**/target/**".to_string()));
    }

    #[test]
    fn test_environment_override() {
        let mut env_override = EnvironmentOverride {
            global: Some(GlobalHygieneSettings {
                enabled: false,
                default_severity: RuleSeverity::Info,
                max_violations: 10,
                fail_on_error: false,
                show_suggestions: false,
            }),
            rules: HashMap::new(),
        };
        
        env_override.rules.insert("test_rule".to_string(), RuleOverride {
            enabled: Some(true),
            severity: Some(RuleSeverity::Error),
            add_patterns: vec![],
            remove_patterns: vec![],
            reason: Some("Testing environment requires stricter rules".to_string()),
        });
        
        assert!(env_override.global.is_some());
        assert_eq!(env_override.rules.len(), 1);
    }
}