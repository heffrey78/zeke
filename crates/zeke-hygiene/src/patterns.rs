//! Pattern definitions for hygiene rule enforcement
//!
//! This module defines the various patterns that the hygiene engine
//! can detect, including forbidden suffixes, prefixes, and complex regex patterns.

use serde::{Deserialize, Serialize};
use std::fmt;
use regex::Regex;

/// Types of patterns that can be detected
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatternType {
    /// Forbidden suffix pattern (e.g., "_new", "_temp")
    ForbiddenSuffix,
    /// Forbidden prefix pattern (e.g., "debug_", "test_")
    ForbiddenPrefix,
    /// Complex regex pattern
    Regex,
    /// Exact string match
    ExactMatch,
}

/// A forbidden pattern definition
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForbiddenPattern {
    /// The pattern to match against
    pub pattern: String,
    /// The type of pattern matching to use
    pub pattern_type: PatternType,
    /// Human-readable description of why this pattern is forbidden
    pub description: String,
    /// Suggestion for what to use instead
    pub suggestion: Option<String>,
}

impl ForbiddenPattern {
    /// Create a new forbidden suffix pattern
    pub fn suffix(pattern: &str) -> Self {
        Self {
            pattern: pattern.to_string(),
            pattern_type: PatternType::ForbiddenSuffix,
            description: format!("Forbidden suffix '{}' detected", pattern),
            suggestion: None,
        }
    }

    /// Create a new forbidden suffix pattern with suggestion
    pub fn suffix_with_suggestion(pattern: &str, suggestion: &str) -> Self {
        Self {
            pattern: pattern.to_string(),
            pattern_type: PatternType::ForbiddenSuffix,
            description: format!("Forbidden suffix '{}' detected", pattern),
            suggestion: Some(suggestion.to_string()),
        }
    }

    /// Create a new forbidden prefix pattern
    pub fn prefix(pattern: &str) -> Self {
        Self {
            pattern: pattern.to_string(),
            pattern_type: PatternType::ForbiddenPrefix,
            description: format!("Forbidden prefix '{}' detected", pattern),
            suggestion: None,
        }
    }

    /// Create a new forbidden prefix pattern with suggestion
    pub fn prefix_with_suggestion(pattern: &str, suggestion: &str) -> Self {
        Self {
            pattern: pattern.to_string(),
            pattern_type: PatternType::ForbiddenPrefix,
            description: format!("Forbidden prefix '{}' detected", pattern),
            suggestion: Some(suggestion.to_string()),
        }
    }

    /// Create a regex pattern
    pub fn regex(pattern: &str, description: &str) -> Self {
        Self {
            pattern: pattern.to_string(),
            pattern_type: PatternType::Regex,
            description: description.to_string(),
            suggestion: None,
        }
    }

    /// Create an exact match pattern
    pub fn exact(pattern: &str, description: &str) -> Self {
        Self {
            pattern: pattern.to_string(),
            pattern_type: PatternType::ExactMatch,
            description: description.to_string(),
            suggestion: None,
        }
    }

    /// Create a new forbidden pattern with specified type
    pub fn new(pattern_type: PatternType, pattern: String, description: String) -> Self {
        Self {
            pattern,
            pattern_type,
            description,
            suggestion: None,
        }
    }

    /// Check if the given identifier matches this pattern
    pub fn matches(&self, identifier: &str) -> bool {
        match self.pattern_type {
            PatternType::ForbiddenSuffix => identifier.ends_with(&self.pattern),
            PatternType::ForbiddenPrefix => identifier.starts_with(&self.pattern),
            PatternType::ExactMatch => identifier == self.pattern,
            PatternType::Regex => {
                // Use actual regex matching
                match Regex::new(&self.pattern) {
                    Ok(regex) => regex.is_match(identifier),
                    Err(_) => {
                        // Fallback to simple contains for invalid regex
                        tracing::warn!("Invalid regex pattern: {}", self.pattern);
                        identifier.contains(&self.pattern)
                    }
                }
            }
        }
    }
}

impl fmt::Display for ForbiddenPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.pattern_type {
            PatternType::ForbiddenSuffix => write!(f, "forbidden suffix '{}'", self.pattern),
            PatternType::ForbiddenPrefix => write!(f, "forbidden prefix '{}'", self.pattern),
            PatternType::ExactMatch => write!(f, "forbidden identifier '{}'", self.pattern),
            PatternType::Regex => write!(f, "regex pattern '{}'", self.pattern),
        }
    }
}

/// A match result when a pattern is detected
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternMatch {
    /// The pattern that matched
    pub pattern: ForbiddenPattern,
    /// The location where the match occurred
    pub location: String,
    /// The matched text
    pub matched_text: String,
    /// Position in the identifier where match starts
    pub start_pos: Option<usize>,
    /// Position in the identifier where match ends  
    pub end_pos: Option<usize>,
}

impl PatternMatch {
    /// Create a new pattern match
    pub fn new(
        pattern: ForbiddenPattern,
        location: String,
        matched_text: String,
        start_pos: Option<usize>,
        end_pos: Option<usize>,
    ) -> Self {
        Self {
            pattern,
            location,
            matched_text,
            start_pos,
            end_pos,
        }
    }

    /// Get a human-readable description of this match
    pub fn description(&self) -> String {
        if let Some(suggestion) = &self.pattern.suggestion {
            format!(
                "{} in '{}'. Suggestion: {}",
                self.pattern.description, self.location, suggestion
            )
        } else {
            format!("{} in '{}'", self.pattern.description, self.location)
        }
    }
}

/// Default forbidden patterns for Zeke projects
pub fn default_patterns() -> Vec<ForbiddenPattern> {
    vec![
        // Forbidden suffixes - temporary/debugging artifacts
        ForbiddenPattern::suffix_with_suggestion(
            "_new",
            "Choose a descriptive name or refactor existing function",
        ),
        ForbiddenPattern::suffix_with_suggestion(
            "_fixed", 
            "Integrate fix into original function or use descriptive name",
        ),
        ForbiddenPattern::suffix_with_suggestion(
            "_temp",
            "Choose a permanent, descriptive name",
        ),
        ForbiddenPattern::suffix_with_suggestion(
            "_old",
            "Remove unused function or use descriptive name",
        ),
        ForbiddenPattern::suffix("_backup"),
        ForbiddenPattern::suffix("_copy"),
        ForbiddenPattern::suffix("_2"),
        ForbiddenPattern::suffix("_v2"),
        
        // Forbidden prefixes - debugging/testing artifacts
        ForbiddenPattern::prefix_with_suggestion(
            "debug_",
            "Remove debug code or use proper logging",
        ),
        ForbiddenPattern::prefix_with_suggestion(
            "test_",
            "Move to test module or use proper test framework",
        ),
        ForbiddenPattern::prefix_with_suggestion(
            "tmp_",
            "Choose a descriptive, permanent name",
        ),
        ForbiddenPattern::prefix("experimental_"),
        ForbiddenPattern::prefix("hack_"),
        ForbiddenPattern::prefix("quick_"),
        ForbiddenPattern::prefix("temp_"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_suffix_pattern_matching() {
        let pattern = ForbiddenPattern::suffix("_new");
        
        assert!(pattern.matches("my_function_new"));
        assert!(pattern.matches("_new"));
        assert!(!pattern.matches("new_function"));
        assert!(!pattern.matches("my_function"));
    }

    #[test]
    fn test_prefix_pattern_matching() {
        let pattern = ForbiddenPattern::prefix("debug_");
        
        assert!(pattern.matches("debug_function"));
        assert!(pattern.matches("debug_"));
        assert!(!pattern.matches("function_debug"));
        assert!(!pattern.matches("my_function"));
    }

    #[test]
    fn test_exact_pattern_matching() {
        let pattern = ForbiddenPattern::exact("forbidden", "This identifier is forbidden");
        
        assert!(pattern.matches("forbidden"));
        assert!(!pattern.matches("forbidden_suffix"));
        assert!(!pattern.matches("prefix_forbidden"));
    }

    #[test]
    fn test_pattern_display() {
        let suffix = ForbiddenPattern::suffix("_new");
        let prefix = ForbiddenPattern::prefix("debug_");
        let exact = ForbiddenPattern::exact("forbidden", "Test");

        assert_eq!(suffix.to_string(), "forbidden suffix '_new'");
        assert_eq!(prefix.to_string(), "forbidden prefix 'debug_'");
        assert_eq!(exact.to_string(), "forbidden identifier 'forbidden'");
    }

    #[test]
    fn test_pattern_match_description() {
        let pattern = ForbiddenPattern::suffix_with_suggestion(
            "_new",
            "Use descriptive name",
        );
        let match_result = PatternMatch::new(
            pattern,
            "my_function_new".to_string(),
            "_new".to_string(),
            Some(11),
            Some(15),
        );

        let description = match_result.description();
        assert!(description.contains("Forbidden suffix '_new' detected"));
        assert!(description.contains("my_function_new"));
        assert!(description.contains("Use descriptive name"));
    }

    #[test]
    fn test_default_patterns_completeness() {
        let patterns = default_patterns();
        
        // Should have both suffixes and prefixes
        let has_suffix = patterns.iter().any(|p| p.pattern_type == PatternType::ForbiddenSuffix);
        let has_prefix = patterns.iter().any(|p| p.pattern_type == PatternType::ForbiddenPrefix);
        
        assert!(has_suffix, "Default patterns should include forbidden suffixes");
        assert!(has_prefix, "Default patterns should include forbidden prefixes");
        assert!(!patterns.is_empty(), "Default patterns should not be empty");
    }

    #[test]
    fn test_pattern_serialization() {
        let pattern = ForbiddenPattern::suffix_with_suggestion("_test", "Move to test module");
        
        // Test serialization and deserialization
        let serialized = serde_json::to_string(&pattern).expect("Should serialize");
        let deserialized: ForbiddenPattern = serde_json::from_str(&serialized).expect("Should deserialize");
        
        assert_eq!(pattern, deserialized);
    }
}