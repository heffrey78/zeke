//! Pattern detection engine for hygiene violations
//!
//! This module implements the core pattern detection logic that scans
//! identifiers and code for violations of hygiene rules.

use std::collections::HashMap;
use regex::Regex;
use crate::patterns::{ForbiddenPattern, PatternMatch, PatternType};
use crate::rules::{HygieneRules, HygieneRule};
use crate::violations::{HygieneViolation, ViolationReport, RuleSeverity};

/// Detection result containing all matches for a single scan
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionResult {
    /// The target that was scanned
    pub target: String,
    /// All pattern matches found
    pub matches: Vec<PatternMatch>,
    /// Any errors encountered during detection
    pub errors: Vec<String>,
}

impl DetectionResult {
    /// Create a new empty detection result
    pub fn new(target: String) -> Self {
        Self {
            target,
            matches: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// Add a pattern match to the result
    pub fn add_match(&mut self, pattern_match: PatternMatch) {
        self.matches.push(pattern_match);
    }

    /// Add an error to the result
    pub fn add_error(&mut self, error: String) {
        self.errors.push(error);
    }

    /// Check if any matches were found
    pub fn has_matches(&self) -> bool {
        !self.matches.is_empty()
    }

    /// Check if any errors occurred
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    /// Convert detection result to hygiene violations
    pub fn to_violations(&self, rule_name: &str, severity: RuleSeverity) -> Vec<HygieneViolation> {
        self.matches
            .iter()
            .map(|pattern_match| {
                HygieneViolation::from_pattern_match(
                    rule_name.to_string(),
                    severity.clone(),
                    pattern_match.clone(),
                )
            })
            .collect()
    }
}

/// Core pattern detection engine
#[derive(Debug, Clone)]
pub struct PatternDetector {
    /// Patterns to check for
    patterns: Vec<ForbiddenPattern>,
    /// Cache for compiled regex patterns
    regex_cache: HashMap<String, Regex>,
}

impl PatternDetector {
    /// Create a new empty pattern detector
    pub fn new() -> Self {
        Self {
            patterns: Vec::new(),
            regex_cache: HashMap::new(),
        }
    }

    /// Create detector from hygiene rules
    pub fn from_rules(rules: &HygieneRules) -> Self {
        let mut detector = Self::new();
        
        for rule in rules.enabled_rules() {
            for pattern in &rule.patterns {
                detector.patterns.push(pattern.clone());
            }
        }
        
        detector
    }

    /// Create detector from a single rule
    pub fn from_rule(rule: &HygieneRule) -> Self {
        let mut detector = Self::new();
        
        if rule.enabled {
            for pattern in &rule.patterns {
                detector.patterns.push(pattern.clone());
            }
        }
        
        detector
    }

    /// Add a pattern to detect
    pub fn add_pattern(mut self, pattern: ForbiddenPattern) -> Self {
        self.patterns.push(pattern);
        self
    }

    /// Scan a single identifier for pattern violations
    pub fn scan_identifier(&mut self, identifier: &str) -> Vec<HygieneViolation> {
        let mut violations = Vec::new();
        
        // Clone patterns to avoid borrowing conflicts
        let patterns = self.patterns.clone();
        for pattern in patterns {
            if pattern.matches(identifier) {
                let pattern_match = PatternMatch::new(
                    pattern.clone(),
                    identifier.to_string(),
                    self.extract_matched_text(identifier, &pattern),
                    self.find_match_start(identifier, &pattern),
                    self.find_match_end(identifier, &pattern),
                );
                
                let violation = HygieneViolation::from_pattern_match(
                    "pattern_detection".to_string(),
                    RuleSeverity::Warning, // Default severity - should be overridden by rule
                    pattern_match,
                );
                
                violations.push(violation);
            }
        }
        
        violations
    }

    /// Scan multiple identifiers
    pub fn scan_identifiers(&mut self, identifiers: &[String]) -> ViolationReport {
        let mut report = ViolationReport::new();
        
        for identifier in identifiers {
            let violations = self.scan_identifier(identifier);
            report.add_violations(violations);
        }
        
        report
    }

    /// Get detailed detection result for an identifier
    pub fn detect_patterns(&mut self, identifier: &str) -> DetectionResult {
        let mut result = DetectionResult::new(identifier.to_string());
        
        // Clone patterns to avoid borrowing conflicts
        let patterns = self.patterns.clone();
        for pattern in patterns {
            if pattern.matches(identifier) {
                let pattern_match = PatternMatch::new(
                    pattern.clone(),
                    identifier.to_string(),
                    self.extract_matched_text(identifier, &pattern),
                    self.find_match_start(identifier, &pattern),
                    self.find_match_end(identifier, &pattern),
                );
                
                result.add_match(pattern_match);
            }
        }
        
        result
    }

    /// Check if detector has any patterns configured
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// Get number of configured patterns
    pub fn pattern_count(&self) -> usize {
        self.patterns.len()
    }

    /// Get all patterns by type
    pub fn patterns_by_type(&self, pattern_type: PatternType) -> Vec<&ForbiddenPattern> {
        self.patterns
            .iter()
            .filter(|p| p.pattern_type == pattern_type)
            .collect()
    }

    /// Extract the matched text from the identifier
    fn extract_matched_text(&mut self, identifier: &str, pattern: &ForbiddenPattern) -> String {
        match pattern.pattern_type {
            PatternType::ForbiddenSuffix => {
                if identifier.ends_with(&pattern.pattern) {
                    pattern.pattern.clone()
                } else {
                    String::new()
                }
            }
            PatternType::ForbiddenPrefix => {
                if identifier.starts_with(&pattern.pattern) {
                    pattern.pattern.clone()
                } else {
                    String::new()
                }
            }
            PatternType::ExactMatch => {
                if identifier == pattern.pattern {
                    identifier.to_string()
                } else {
                    String::new()
                }
            }
            PatternType::Regex => {
                if let Some(regex) = self.get_cached_regex(&pattern.pattern) {
                    regex.find(identifier)
                        .map(|m| m.as_str().to_string())
                        .unwrap_or_else(|| pattern.pattern.clone())
                } else {
                    pattern.pattern.clone()
                }
            }
        }
    }

    /// Find the start position of a match
    fn find_match_start(&mut self, identifier: &str, pattern: &ForbiddenPattern) -> Option<usize> {
        match pattern.pattern_type {
            PatternType::ForbiddenPrefix => Some(0),
            PatternType::ForbiddenSuffix => {
                if identifier.ends_with(&pattern.pattern) {
                    Some(identifier.len() - pattern.pattern.len())
                } else {
                    None
                }
            }
            PatternType::ExactMatch => {
                if identifier == pattern.pattern {
                    Some(0)
                } else {
                    None
                }
            }
            PatternType::Regex => {
                self.get_regex_match_start(identifier, &pattern.pattern)
            }
        }
    }

    /// Find the end position of a match
    fn find_match_end(&mut self, identifier: &str, pattern: &ForbiddenPattern) -> Option<usize> {
        match pattern.pattern_type {
            PatternType::ForbiddenPrefix => {
                if identifier.starts_with(&pattern.pattern) {
                    Some(pattern.pattern.len())
                } else {
                    None
                }
            }
            PatternType::ForbiddenSuffix => {
                if identifier.ends_with(&pattern.pattern) {
                    Some(identifier.len())
                } else {
                    None
                }
            }
            PatternType::ExactMatch => {
                if identifier == pattern.pattern {
                    Some(identifier.len())
                } else {
                    None
                }
            }
            PatternType::Regex => {
                self.get_regex_match_end(identifier, &pattern.pattern)
            }
        }
    }

    /// Get or compile a regex pattern from cache
    fn get_cached_regex(&mut self, pattern: &str) -> Option<&Regex> {
        if !self.regex_cache.contains_key(pattern) {
            match Regex::new(pattern) {
                Ok(regex) => {
                    self.regex_cache.insert(pattern.to_string(), regex);
                }
                Err(_) => {
                    // Invalid regex pattern - log and skip
                    tracing::warn!("Invalid regex pattern: {}", pattern);
                    return None;
                }
            }
        }
        self.regex_cache.get(pattern)
    }

    /// Find regex match start position
    fn get_regex_match_start(&mut self, identifier: &str, pattern: &str) -> Option<usize> {
        let regex = self.get_cached_regex(pattern)?;
        regex.find(identifier).map(|m| m.start())
    }

    /// Find regex match end position  
    fn get_regex_match_end(&mut self, identifier: &str, pattern: &str) -> Option<usize> {
        let regex = self.get_cached_regex(pattern)?;
        regex.find(identifier).map(|m| m.end())
    }
}

impl Default for PatternDetector {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for creating pattern detectors with fluent API
pub struct PatternDetectorBuilder {
    detector: PatternDetector,
}

impl PatternDetectorBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            detector: PatternDetector::new(),
        }
    }

    /// Add a forbidden suffix pattern
    pub fn forbidden_suffix(mut self, suffix: &str) -> Self {
        self.detector = self.detector.add_pattern(ForbiddenPattern::suffix(suffix));
        self
    }

    /// Add a forbidden prefix pattern  
    pub fn forbidden_prefix(mut self, prefix: &str) -> Self {
        self.detector = self.detector.add_pattern(ForbiddenPattern::prefix(prefix));
        self
    }

    /// Add a custom pattern
    pub fn pattern(mut self, pattern: ForbiddenPattern) -> Self {
        self.detector = self.detector.add_pattern(pattern);
        self
    }

    /// Build the detector
    pub fn build(self) -> PatternDetector {
        self.detector
    }
}

impl Default for PatternDetectorBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patterns::ForbiddenPattern;
    use crate::rules::HygieneRules;

    #[test]
    fn test_pattern_detector_creation() {
        let detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"))
            .add_pattern(ForbiddenPattern::prefix("debug_"));

        assert_eq!(detector.pattern_count(), 2);
        assert!(!detector.is_empty());
    }

    #[test]
    fn test_identifier_scanning() {
        let mut detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"));

        let violations = detector.scan_identifier("my_function_new");
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].rule_name, "pattern_detection");
    }

    #[test]
    fn test_multiple_pattern_matches() {
        let mut detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"))
            .add_pattern(ForbiddenPattern::prefix("debug_"));

        let violations = detector.scan_identifier("debug_function_new");
        assert_eq!(violations.len(), 2); // Both patterns should match
    }

    #[test]
    fn test_no_matches() {
        let mut detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"));

        let violations = detector.scan_identifier("clean_function_name");
        assert!(violations.is_empty());
    }

    #[test]
    fn test_detection_result() {
        let mut detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"));

        let result = detector.detect_patterns("function_new");
        assert!(result.has_matches());
        assert!(!result.has_errors());
        assert_eq!(result.matches.len(), 1);
        assert_eq!(result.matches[0].matched_text, "_new");
    }

    #[test]
    fn test_match_positions() {
        let mut detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"));

        let result = detector.detect_patterns("my_function_new");
        assert_eq!(result.matches.len(), 1);
        
        let match_result = &result.matches[0];
        assert_eq!(match_result.start_pos, Some(11)); // "_new" starts at position 11
        assert_eq!(match_result.end_pos, Some(15)); // "_new" ends at position 15
    }

    #[test]
    fn test_detector_from_rules() {
        let rules = HygieneRules::with_defaults();
        let mut detector = PatternDetector::from_rules(&rules);
        
        assert!(!detector.is_empty());
        
        // Should detect default forbidden patterns
        let violations = detector.scan_identifier("test_function_new");
        assert!(!violations.is_empty());
    }

    #[test]
    fn test_patterns_by_type() {
        let detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"))
            .add_pattern(ForbiddenPattern::prefix("debug_"))
            .add_pattern(ForbiddenPattern::suffix("_temp"));

        let suffixes = detector.patterns_by_type(PatternType::ForbiddenSuffix);
        let prefixes = detector.patterns_by_type(PatternType::ForbiddenPrefix);
        
        assert_eq!(suffixes.len(), 2);
        assert_eq!(prefixes.len(), 1);
    }

    #[test]
    fn test_builder_pattern() {
        let mut detector = PatternDetectorBuilder::new()
            .forbidden_suffix("_new")
            .forbidden_prefix("debug_")
            .pattern(ForbiddenPattern::exact("forbidden", "Test"))
            .build();

        assert_eq!(detector.pattern_count(), 3);
        
        // Test each pattern type
        let violations_suffix = detector.scan_identifier("func_new");
        let violations_prefix = detector.scan_identifier("debug_func");
        let violations_exact = detector.scan_identifier("forbidden");
        
        assert!(!violations_suffix.is_empty());
        assert!(!violations_prefix.is_empty());
        assert!(!violations_exact.is_empty());
    }

    #[test]
    fn test_multiple_identifiers_scanning() {
        let mut detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"));

        let identifiers = vec![
            "clean_function".to_string(),
            "bad_function_new".to_string(),
            "another_clean".to_string(),
            "another_bad_new".to_string(),
        ];

        let report = detector.scan_identifiers(&identifiers);
        assert_eq!(report.total_count(), 2); // Two violations
        assert_eq!(report.warning_count, 2);
        assert_eq!(report.error_count, 0);
    }

    #[test]
    fn test_violation_conversion() {
        let mut detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::suffix("_new"));

        let result = detector.detect_patterns("function_new");
        let violations = result.to_violations("test_rule", RuleSeverity::Error);
        
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].rule_name, "test_rule");
        assert_eq!(violations[0].severity, RuleSeverity::Error);
    }

    #[test]
    fn test_regex_pattern_position_finding() {
        use crate::patterns::PatternType;
        
        let mut detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::new(
                PatternType::Regex,
                r"test\d+".to_string(), // Matches "test" followed by digits
                "No test digits allowed".to_string(),
            ));

        // Test regex pattern matching and position finding
        let result = detector.detect_patterns("my_test123_function");
        assert_eq!(result.matches.len(), 1);
        
        let pattern_match = &result.matches[0];
        assert_eq!(pattern_match.matched_text, "test123"); // Should extract the matched portion
        assert_eq!(pattern_match.start_pos, Some(3)); // Position of "test123" in "my_test123_function"
        assert_eq!(pattern_match.end_pos, Some(10)); // End position
        
        // Test with no match
        let no_match_result = detector.detect_patterns("clean_function_name");
        assert_eq!(no_match_result.matches.len(), 0);
        
        // Test regex compilation error handling
        let mut bad_detector = PatternDetector::new()
            .add_pattern(ForbiddenPattern::new(
                PatternType::Regex,
                r"[invalid regex(".to_string(), // Invalid regex
                "Bad regex".to_string(),
            ));
            
        let bad_result = bad_detector.detect_patterns("any_string");
        assert_eq!(bad_result.matches.len(), 0); // Should handle gracefully
    }
}