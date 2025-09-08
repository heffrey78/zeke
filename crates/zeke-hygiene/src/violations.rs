//! Hygiene violation detection and reporting
//!
//! This module defines violation types, severity levels, and reporting mechanisms
//! for code hygiene issues detected by the pattern engine.

use serde::{Deserialize, Serialize};
use schemars::JsonSchema;
use std::fmt;
use crate::patterns::PatternMatch;

/// Severity levels for hygiene violations
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub enum RuleSeverity {
    /// Informational - does not block builds
    Info,
    /// Warning - reported but does not block builds  
    Warning,
    /// Error - blocks builds and commits
    Error,
}

impl fmt::Display for RuleSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleSeverity::Info => write!(f, "info"),
            RuleSeverity::Warning => write!(f, "warning"), 
            RuleSeverity::Error => write!(f, "error"),
        }
    }
}

impl Default for RuleSeverity {
    fn default() -> Self {
        RuleSeverity::Warning
    }
}

/// A detected hygiene violation
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HygieneViolation {
    /// The rule that was violated
    pub rule_name: String,
    /// Severity of this violation
    pub severity: RuleSeverity,
    /// Location where violation was found (file path, identifier, etc.)
    pub location: String,
    /// Detailed description of the violation
    pub message: String,
    /// Optional suggestion for fixing the violation
    pub suggestion: Option<String>,
    /// The pattern match that triggered this violation
    pub pattern_match: Option<PatternMatch>,
    /// Line number if available
    pub line_number: Option<u32>,
    /// Column number if available 
    pub column_number: Option<u32>,
}

impl HygieneViolation {
    /// Create a new hygiene violation
    pub fn new(
        rule_name: String,
        severity: RuleSeverity,
        location: String,
        message: String,
    ) -> Self {
        Self {
            rule_name,
            severity,
            location,
            message,
            suggestion: None,
            pattern_match: None,
            line_number: None,
            column_number: None,
        }
    }

    /// Create a violation from a pattern match
    pub fn from_pattern_match(
        rule_name: String,
        severity: RuleSeverity,
        pattern_match: PatternMatch,
    ) -> Self {
        Self {
            rule_name: rule_name.clone(),
            severity,
            location: pattern_match.location.clone(),
            message: pattern_match.description(),
            suggestion: pattern_match.pattern.suggestion.clone(),
            pattern_match: Some(pattern_match),
            line_number: None,
            column_number: None,
        }
    }

    /// Add a suggestion to this violation
    pub fn with_suggestion(mut self, suggestion: String) -> Self {
        self.suggestion = Some(suggestion);
        self
    }

    /// Add location information
    pub fn with_location(mut self, line: u32, column: u32) -> Self {
        self.line_number = Some(line);
        self.column_number = Some(column);
        self
    }

    /// Get the severity of this violation
    pub fn severity(&self) -> RuleSeverity {
        self.severity.clone()
    }

    /// Check if this is an error-level violation
    pub fn is_error(&self) -> bool {
        self.severity == RuleSeverity::Error
    }

    /// Check if this is a warning-level violation
    pub fn is_warning(&self) -> bool {
        self.severity == RuleSeverity::Warning
    }

    /// Get a formatted location string
    pub fn location_string(&self) -> String {
        match (self.line_number, self.column_number) {
            (Some(line), Some(column)) => format!("{}:{}:{}", self.location, line, column),
            (Some(line), None) => format!("{}:{}", self.location, line),
            _ => self.location.clone(),
        }
    }
}

impl fmt::Display for HygieneViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {} - {}",
            self.severity,
            self.location_string(),
            self.message
        )?;

        if let Some(suggestion) = &self.suggestion {
            write!(f, " (Suggestion: {})", suggestion)?;
        }

        Ok(())
    }
}

/// Collection of hygiene violations with reporting capabilities
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ViolationReport {
    /// All detected violations
    pub violations: Vec<HygieneViolation>,
    /// Summary statistics
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
}

impl ViolationReport {
    /// Create a new empty violation report
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a violation to the report
    pub fn add_violation(&mut self, violation: HygieneViolation) {
        match violation.severity {
            RuleSeverity::Error => self.error_count += 1,
            RuleSeverity::Warning => self.warning_count += 1,
            RuleSeverity::Info => self.info_count += 1,
        }
        self.violations.push(violation);
    }

    /// Add multiple violations to the report
    pub fn add_violations(&mut self, violations: Vec<HygieneViolation>) {
        for violation in violations {
            self.add_violation(violation);
        }
    }

    /// Check if the report contains any violations
    pub fn is_empty(&self) -> bool {
        self.violations.is_empty()
    }

    /// Get total number of violations
    pub fn total_count(&self) -> usize {
        self.violations.len()
    }

    /// Check if the report contains any error-level violations
    pub fn has_errors(&self) -> bool {
        self.error_count > 0
    }

    /// Get only error-level violations
    pub fn errors(&self) -> Vec<&HygieneViolation> {
        self.violations.iter().filter(|v| v.is_error()).collect()
    }

    /// Get only warning-level violations
    pub fn warnings(&self) -> Vec<&HygieneViolation> {
        self.violations.iter().filter(|v| v.is_warning()).collect()
    }

    /// Get violations by location
    pub fn violations_for_location(&self, location: &str) -> Vec<&HygieneViolation> {
        self.violations
            .iter()
            .filter(|v| v.location == location)
            .collect()
    }

    /// Create a summary string
    pub fn summary(&self) -> String {
        match (self.error_count, self.warning_count, self.info_count) {
            (0, 0, 0) => "No hygiene violations found".to_string(),
            (errors, warnings, info) => {
                let mut parts = Vec::new();
                if errors > 0 {
                    parts.push(format!("{} error{}", errors, if errors == 1 { "" } else { "s" }));
                }
                if warnings > 0 {
                    parts.push(format!("{} warning{}", warnings, if warnings == 1 { "" } else { "s" }));
                }
                if info > 0 {
                    parts.push(format!("{} info", info));
                }
                parts.join(", ")
            }
        }
    }
}

impl fmt::Display for ViolationReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return writeln!(f, "No hygiene violations found");
        }

        writeln!(f, "Hygiene Violation Report")?;
        writeln!(f, "========================")?;
        writeln!(f, "{}", self.summary())?;
        writeln!(f)?;

        for violation in &self.violations {
            writeln!(f, "{}", violation)?;
        }

        Ok(())
    }
}

/// Formatter for hygiene violations with different output formats
pub struct ViolationFormatter;

impl ViolationFormatter {
    /// Format violations as plain text
    pub fn format_text(report: &ViolationReport) -> String {
        format!("{}", report)
    }

    /// Format violations as JSON
    pub fn format_json(report: &ViolationReport) -> crate::Result<String> {
        serde_json::to_string_pretty(report).map_err(|e| crate::Error::Serialization(e))
    }

    /// Format violations for GitHub Actions
    pub fn format_github_actions(report: &ViolationReport) -> String {
        let mut output = String::new();
        
        for violation in &report.violations {
            let level = match violation.severity {
                RuleSeverity::Error => "error",
                RuleSeverity::Warning => "warning", 
                RuleSeverity::Info => "notice",
            };
            
            let location = if let (Some(line), Some(column)) = (violation.line_number, violation.column_number) {
                format!("file={},line={},col={}", violation.location, line, column)
            } else {
                format!("file={}", violation.location)
            };
            
            output.push_str(&format!(
                "::{} {}::{}\n",
                level,
                location,
                violation.message
            ));
        }
        
        output
    }

    /// Format violations for VS Code
    pub fn format_vscode(report: &ViolationReport) -> String {
        // VS Code diagnostic format
        let mut output = String::new();
        
        for violation in &report.violations {
            output.push_str(&format!(
                "{}:{}:{}: {}: {}\n",
                violation.location,
                violation.line_number.unwrap_or(1),
                violation.column_number.unwrap_or(1),
                violation.severity,
                violation.message
            ));
        }
        
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patterns::{ForbiddenPattern, PatternMatch};

    #[test]
    fn test_rule_severity_ordering() {
        assert!(RuleSeverity::Info < RuleSeverity::Warning);
        assert!(RuleSeverity::Warning < RuleSeverity::Error);
    }

    #[test]
    fn test_hygiene_violation_creation() {
        let violation = HygieneViolation::new(
            "forbidden_suffix".to_string(),
            RuleSeverity::Error,
            "test_function_new".to_string(),
            "Contains forbidden suffix '_new'".to_string(),
        );

        assert_eq!(violation.rule_name, "forbidden_suffix");
        assert_eq!(violation.severity, RuleSeverity::Error);
        assert!(violation.is_error());
        assert!(!violation.is_warning());
    }

    #[test]
    fn test_violation_from_pattern_match() {
        let pattern = ForbiddenPattern::suffix_with_suggestion("_new", "Use descriptive name");
        let pattern_match = PatternMatch::new(
            pattern,
            "my_function_new".to_string(),
            "_new".to_string(),
            Some(11),
            Some(15),
        );

        let violation = HygieneViolation::from_pattern_match(
            "forbidden_suffix".to_string(),
            RuleSeverity::Error,
            pattern_match,
        );

        assert!(violation.suggestion.is_some());
        assert_eq!(violation.suggestion.unwrap(), "Use descriptive name");
    }

    #[test]
    fn test_violation_report() {
        let mut report = ViolationReport::new();
        
        report.add_violation(HygieneViolation::new(
            "test_rule".to_string(),
            RuleSeverity::Error,
            "file.rs".to_string(),
            "Test error".to_string(),
        ));
        
        report.add_violation(HygieneViolation::new(
            "test_rule".to_string(),
            RuleSeverity::Warning,
            "file.rs".to_string(),
            "Test warning".to_string(),
        ));

        assert_eq!(report.total_count(), 2);
        assert_eq!(report.error_count, 1);
        assert_eq!(report.warning_count, 1);
        assert_eq!(report.info_count, 0);
        assert!(report.has_errors());
        assert!(!report.is_empty());
    }

    #[test]
    fn test_violation_report_summary() {
        let mut report = ViolationReport::new();
        assert_eq!(report.summary(), "No hygiene violations found");

        report.add_violation(HygieneViolation::new(
            "test".to_string(),
            RuleSeverity::Error,
            "test".to_string(),
            "test".to_string(),
        ));
        assert_eq!(report.summary(), "1 error");

        report.add_violation(HygieneViolation::new(
            "test".to_string(),
            RuleSeverity::Warning,
            "test".to_string(),
            "test".to_string(),
        ));
        assert_eq!(report.summary(), "1 error, 1 warning");
    }

    #[test]
    fn test_github_actions_formatting() {
        let mut report = ViolationReport::new();
        report.add_violation(
            HygieneViolation::new(
                "test_rule".to_string(),
                RuleSeverity::Error,
                "src/lib.rs".to_string(),
                "Test error message".to_string(),
            )
            .with_location(10, 5)
        );

        let formatted = ViolationFormatter::format_github_actions(&report);
        assert!(formatted.contains("::error"));
        assert!(formatted.contains("file=src/lib.rs"));
        assert!(formatted.contains("line=10"));
        assert!(formatted.contains("col=5"));
        assert!(formatted.contains("Test error message"));
    }

    #[test]
    fn test_violation_serialization() {
        let violation = HygieneViolation::new(
            "test_rule".to_string(),
            RuleSeverity::Warning,
            "test.rs".to_string(),
            "Test message".to_string(),
        );

        let serialized = serde_json::to_string(&violation).expect("Should serialize");
        let deserialized: HygieneViolation = serde_json::from_str(&serialized).expect("Should deserialize");
        
        assert_eq!(violation, deserialized);
    }
}