//! Hygiene rule definitions and management
//!
//! This module provides the rule engine for configuring and managing
//! different hygiene rules that can be applied to code analysis.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::patterns::{ForbiddenPattern, default_patterns};
use crate::violations::RuleSeverity;

/// A single hygiene rule definition
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HygieneRule {
    /// Unique identifier for this rule
    pub id: String,
    /// Human-readable name for the rule
    pub name: String,
    /// Description of what this rule checks
    pub description: String,
    /// Severity level for violations of this rule
    pub severity: RuleSeverity,
    /// Whether this rule is enabled
    pub enabled: bool,
    /// Patterns that this rule checks for
    pub patterns: Vec<ForbiddenPattern>,
    /// File patterns to include (glob patterns)
    pub include_patterns: Vec<String>,
    /// File patterns to exclude (glob patterns)  
    pub exclude_patterns: Vec<String>,
}

impl HygieneRule {
    /// Create a new hygiene rule
    pub fn new(id: String, name: String, description: String) -> Self {
        Self {
            id,
            name,
            description,
            severity: RuleSeverity::Warning,
            enabled: true,
            patterns: Vec::new(),
            include_patterns: vec!["**/*.rs".to_string()], // Default to Rust files
            exclude_patterns: vec!["**/target/**".to_string()],
        }
    }

    /// Add a forbidden pattern to this rule
    pub fn with_pattern(mut self, pattern: ForbiddenPattern) -> Self {
        self.patterns.push(pattern);
        self
    }

    /// Set the severity level
    pub fn with_severity(mut self, severity: RuleSeverity) -> Self {
        self.severity = severity;
        self
    }

    /// Enable or disable the rule
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Add include patterns
    pub fn with_includes(mut self, patterns: Vec<String>) -> Self {
        self.include_patterns = patterns;
        self
    }

    /// Add exclude patterns
    pub fn with_excludes(mut self, patterns: Vec<String>) -> Self {
        self.exclude_patterns = patterns;
        self
    }

    /// Check if this rule should be applied to the given file path
    pub fn applies_to_file(&self, file_path: &str) -> bool {
        if !self.enabled {
            return false;
        }

        // Check exclusion patterns first
        for exclude_pattern in &self.exclude_patterns {
            if glob_match(exclude_pattern, file_path) {
                return false;
            }
        }

        // Check inclusion patterns
        for include_pattern in &self.include_patterns {
            if glob_match(include_pattern, file_path) {
                return true;
            }
        }

        false
    }
}

/// Collection of hygiene rules with management capabilities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HygieneRules {
    /// Map of rule ID to rule definition
    pub rules: HashMap<String, HygieneRule>,
    /// Global configuration options
    pub global_severity: Option<RuleSeverity>,
    /// Global enable/disable
    pub enabled: bool,
}

impl HygieneRules {
    /// Create a new empty rule set
    pub fn new() -> Self {
        Self {
            rules: HashMap::new(),
            global_severity: None,
            enabled: true,
        }
    }

    /// Create default rules for Zeke projects
    pub fn with_defaults() -> Self {
        let mut rules = Self::new();

        // Add forbidden suffix rule
        let suffix_rule = HygieneRule::new(
            "forbidden_suffixes".to_string(),
            "Forbidden Suffixes".to_string(),
            "Detects forbidden suffixes like _new, _temp, _fixed".to_string(),
        )
        .with_severity(RuleSeverity::Error);

        // Add patterns for suffixes
        let suffix_rule = default_patterns()
            .into_iter()
            .filter(|p| matches!(p.pattern_type, crate::patterns::PatternType::ForbiddenSuffix))
            .fold(suffix_rule, |rule, pattern| rule.with_pattern(pattern));

        rules.add_rule(suffix_rule);

        // Add forbidden prefix rule
        let prefix_rule = HygieneRule::new(
            "forbidden_prefixes".to_string(),
            "Forbidden Prefixes".to_string(),
            "Detects forbidden prefixes like debug_, test_, tmp_".to_string(),
        )
        .with_severity(RuleSeverity::Error);

        let prefix_rule = default_patterns()
            .into_iter()
            .filter(|p| matches!(p.pattern_type, crate::patterns::PatternType::ForbiddenPrefix))
            .fold(prefix_rule, |rule, pattern| rule.with_pattern(pattern));

        rules.add_rule(prefix_rule);

        rules
    }

    /// Add a rule to the collection
    pub fn add_rule(&mut self, rule: HygieneRule) {
        self.rules.insert(rule.id.clone(), rule);
    }

    /// Remove a rule by ID
    pub fn remove_rule(&mut self, rule_id: &str) -> Option<HygieneRule> {
        self.rules.remove(rule_id)
    }

    /// Get a rule by ID
    pub fn get_rule(&self, rule_id: &str) -> Option<&HygieneRule> {
        self.rules.get(rule_id)
    }

    /// Get all enabled rules
    pub fn enabled_rules(&self) -> Vec<&HygieneRule> {
        if !self.enabled {
            return Vec::new();
        }
        
        self.rules.values().filter(|rule| rule.enabled).collect()
    }

    /// Get rules that apply to a specific file
    pub fn rules_for_file(&self, file_path: &str) -> Vec<&HygieneRule> {
        self.enabled_rules()
            .into_iter()
            .filter(|rule| rule.applies_to_file(file_path))
            .collect()
    }

    /// Enable or disable all rules
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Set global severity override
    pub fn set_global_severity(&mut self, severity: RuleSeverity) {
        self.global_severity = Some(severity);
    }

    /// Get effective severity for a rule (considering global override)
    pub fn effective_severity(&self, rule: &HygieneRule) -> RuleSeverity {
        self.global_severity.clone().unwrap_or(rule.severity.clone())
    }

    /// Builder method to add forbidden suffix
    pub fn add_forbidden_suffix(mut self, suffix: &str) -> Self {
        if let Some(rule) = self.rules.get_mut("forbidden_suffixes") {
            rule.patterns.push(ForbiddenPattern::suffix(suffix));
        } else {
            let rule = HygieneRule::new(
                "forbidden_suffixes".to_string(),
                "Custom Forbidden Suffixes".to_string(),
                "Custom forbidden suffix patterns".to_string(),
            )
            .with_pattern(ForbiddenPattern::suffix(suffix));
            self.add_rule(rule);
        }
        self
    }

    /// Builder method to add forbidden prefix
    pub fn add_forbidden_prefix(mut self, prefix: &str) -> Self {
        if let Some(rule) = self.rules.get_mut("forbidden_prefixes") {
            rule.patterns.push(ForbiddenPattern::prefix(prefix));
        } else {
            let rule = HygieneRule::new(
                "forbidden_prefixes".to_string(),
                "Custom Forbidden Prefixes".to_string(),
                "Custom forbidden prefix patterns".to_string(),
            )
            .with_pattern(ForbiddenPattern::prefix(prefix));
            self.add_rule(rule);
        }
        self
    }

    /// Check if any rules are configured
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Get total number of rules
    pub fn count(&self) -> usize {
        self.rules.len()
    }
}

impl Default for HygieneRules {
    fn default() -> Self {
        Self::with_defaults()  // Call the method that creates rules with patterns
    }
}

/// Simple glob pattern matching (basic implementation)
fn glob_match(pattern: &str, text: &str) -> bool {
    // Handle the most common cases for file patterns
    if pattern == "**" {
        return true;
    }
    
    // Handle **/middle/** patterns (like **/target/**)
    if pattern.starts_with("**/") && pattern.ends_with("/**") {
        let middle = &pattern[3..pattern.len()-3]; // Remove "**/" and "/**"
        return text.contains(&format!("/{}/", middle)) || 
               text.starts_with(&format!("{}/", middle)) ||
               text.ends_with(&format!("/{}", middle));
    }
    
    // Handle **/*.ext patterns (most common case)
    if pattern.starts_with("**/") {
        let suffix = &pattern[3..]; // Remove "**/""
        if suffix.contains('*') {
            // Handle **/*.ext
            if suffix.starts_with('*') && suffix.len() > 1 {
                let extension = &suffix[1..]; // Remove "*"
                return text.ends_with(extension);
            }
        } else {
            // Handle **/filename
            return text.ends_with(suffix);
        }
    }
    
    // Handle prefix/** patterns
    if pattern.ends_with("/**") {
        let prefix = &pattern[..pattern.len() - 3]; // Remove "/**"
        return text.starts_with(prefix);
    }
    
    // Handle simple * wildcards (don't match path separators)
    if pattern.contains('*') && !pattern.contains("**") {
        let parts: Vec<&str> = pattern.split('*').collect();
        if parts.len() == 2 {
            let prefix = parts[0];
            let suffix = parts[1];
            
            if text.starts_with(prefix) && text.ends_with(suffix) {
                // Make sure the middle part doesn't contain path separators for simple *
                let middle_start = prefix.len();
                let middle_end = text.len() - suffix.len();
                if middle_end > middle_start {
                    let middle = &text[middle_start..middle_end];
                    return !middle.contains('/') && !middle.contains('\\');
                } else {
                    return middle_end == middle_start; // Empty middle part is OK
                }
            }
        }
    }
    
    // Exact match
    pattern == text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patterns::ForbiddenPattern;

    #[test]
    fn test_hygiene_rule_creation() {
        let rule = HygieneRule::new(
            "test_rule".to_string(),
            "Test Rule".to_string(),
            "A test rule".to_string(),
        );

        assert_eq!(rule.id, "test_rule");
        assert_eq!(rule.name, "Test Rule");
        assert!(rule.enabled);
        assert_eq!(rule.severity, RuleSeverity::Warning);
    }

    #[test]
    fn test_rule_with_pattern() {
        let rule = HygieneRule::new(
            "test".to_string(),
            "Test".to_string(),
            "Test".to_string(),
        )
        .with_pattern(ForbiddenPattern::suffix("_new"))
        .with_severity(RuleSeverity::Error);

        assert_eq!(rule.patterns.len(), 1);
        assert_eq!(rule.severity, RuleSeverity::Error);
        assert_eq!(rule.patterns[0].pattern, "_new");
    }

    #[test]
    fn test_file_pattern_matching() {
        let mut rule = HygieneRule::new(
            "test".to_string(),
            "Test".to_string(), 
            "Test".to_string(),
        );
        
        rule.include_patterns = vec!["**/*.rs".to_string()];
        rule.exclude_patterns = vec!["**/target/**".to_string()];

        assert!(rule.applies_to_file("src/main.rs"));
        assert!(rule.applies_to_file("tests/integration.rs"));
        assert!(!rule.applies_to_file("target/debug/main.rs"));
        assert!(!rule.applies_to_file("README.md"));
    }

    #[test]
    fn test_disabled_rule() {
        let rule = HygieneRule::new(
            "test".to_string(),
            "Test".to_string(),
            "Test".to_string(),
        )
        .with_enabled(false);

        assert!(!rule.applies_to_file("src/main.rs"));
    }

    #[test]
    fn test_hygiene_rules_default() {
        let rules = HygieneRules::with_defaults();
        
        assert!(!rules.is_empty());
        assert!(rules.rules.contains_key("forbidden_suffixes"));
        assert!(rules.rules.contains_key("forbidden_prefixes"));
        
        let enabled = rules.enabled_rules();
        assert!(!enabled.is_empty());
    }

    #[test]
    fn test_rules_for_file() {
        let rules = HygieneRules::with_defaults();
        let applicable_rules = rules.rules_for_file("src/lib.rs");
        
        assert!(!applicable_rules.is_empty());
    }

    #[test]
    fn test_builder_methods() {
        let rules = HygieneRules::new()
            .add_forbidden_suffix("_custom")
            .add_forbidden_prefix("custom_");

        assert_eq!(rules.count(), 2);
        assert!(rules.rules.contains_key("forbidden_suffixes"));
        assert!(rules.rules.contains_key("forbidden_prefixes"));
    }

    #[test]
    fn test_global_severity_override() {
        let mut rules = HygieneRules::with_defaults();
        rules.set_global_severity(RuleSeverity::Info);

        let rule = rules.get_rule("forbidden_suffixes").unwrap();
        let effective_severity = rules.effective_severity(rule);
        
        assert_eq!(effective_severity, RuleSeverity::Info);
    }

    #[test]
    fn test_glob_matching() {
        assert!(glob_match("**/*.rs", "src/main.rs"));
        assert!(glob_match("**/*.rs", "tests/integration.rs"));
        assert!(!glob_match("**/*.rs", "README.md"));
        
        assert!(glob_match("**/target/**", "project/target/debug/main"));
        assert!(glob_match("src/*.rs", "src/main.rs"));
        assert!(!glob_match("src/*.rs", "src/nested/main.rs"));
    }

    #[test]
    fn test_rule_serialization() {
        let rule = HygieneRule::new(
            "test".to_string(),
            "Test Rule".to_string(),
            "Test description".to_string(),
        );

        let serialized = serde_json::to_string(&rule).expect("Should serialize");
        let deserialized: HygieneRule = serde_json::from_str(&serialized).expect("Should deserialize");
        
        assert_eq!(rule, deserialized);
    }
}