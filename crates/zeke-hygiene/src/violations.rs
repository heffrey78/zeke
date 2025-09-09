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
    /// Violation category for grouping
    pub category: String,
    /// Impact assessment of this violation
    pub impact: ViolationImpact,
    /// Code snippet showing the violation context
    pub code_snippet: Option<CodeSnippet>,
    /// Related violations or references
    pub related_violations: Vec<String>,
}

/// Impact assessment for violations
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ViolationImpact {
    /// Low impact - cosmetic or minor issues
    Low,
    /// Medium impact - may affect maintainability
    Medium,
    /// High impact - likely to cause bugs or major issues
    High,
    /// Critical impact - security or data integrity concerns
    Critical,
}

impl Default for ViolationImpact {
    fn default() -> Self {
        ViolationImpact::Medium
    }
}

impl fmt::Display for ViolationImpact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ViolationImpact::Low => write!(f, "low"),
            ViolationImpact::Medium => write!(f, "medium"),
            ViolationImpact::High => write!(f, "high"),
            ViolationImpact::Critical => write!(f, "critical"),
        }
    }
}

/// Code snippet with before/after context
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeSnippet {
    /// Lines before the violation
    pub before_lines: Vec<String>,
    /// The line containing the violation
    pub violation_line: String,
    /// Lines after the violation
    pub after_lines: Vec<String>,
    /// Suggested replacement line (if available)
    pub suggested_fix: Option<String>,
    /// Starting line number in the source file
    pub start_line: u32,
}

impl HygieneViolation {
    /// Create a new hygiene violation
    pub fn new(
        rule_name: String,
        severity: RuleSeverity,
        location: String,
        message: String,
    ) -> Self {
        let category = Self::infer_category(&rule_name);
        let impact = Self::infer_impact(&severity);
        
        Self {
            rule_name,
            severity,
            location,
            message,
            suggestion: None,
            pattern_match: None,
            line_number: None,
            column_number: None,
            category,
            impact,
            code_snippet: None,
            related_violations: Vec::new(),
        }
    }

    /// Infer category from rule name
    fn infer_category(rule_name: &str) -> String {
        match rule_name {
            name if name.contains("suffix") => "naming".to_string(),
            name if name.contains("prefix") => "naming".to_string(),
            name if name.contains("convention") => "naming".to_string(),
            name if name.contains("orphaned") => "structural".to_string(),
            name if name.contains("unused") => "structural".to_string(),
            name if name.contains("duplicate") => "structural".to_string(),
            name if name.contains("circular") => "structural".to_string(),
            name if name.contains("coverage") => "testing".to_string(),
            name if name.contains("security") => "security".to_string(),
            _ => "general".to_string(),
        }
    }

    /// Infer impact from severity
    fn infer_impact(severity: &RuleSeverity) -> ViolationImpact {
        match severity {
            RuleSeverity::Info => ViolationImpact::Low,
            RuleSeverity::Warning => ViolationImpact::Medium,
            RuleSeverity::Error => ViolationImpact::High,
        }
    }

    /// Create a violation from a pattern match
    pub fn from_pattern_match(
        rule_name: String,
        severity: RuleSeverity,
        pattern_match: PatternMatch,
    ) -> Self {
        let category = Self::infer_category(&rule_name);
        let impact = Self::infer_impact(&severity);
        
        Self {
            rule_name,
            severity,
            location: pattern_match.location.clone(),
            message: pattern_match.description(),
            suggestion: pattern_match.pattern.suggestion.clone(),
            pattern_match: Some(pattern_match),
            line_number: None,
            column_number: None,
            category,
            impact,
            code_snippet: None,
            related_violations: Vec::new(),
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

    /// Set the category for this violation
    pub fn with_category(mut self, category: String) -> Self {
        self.category = category;
        self
    }

    /// Set the impact assessment
    pub fn with_impact(mut self, impact: ViolationImpact) -> Self {
        self.impact = impact;
        self
    }

    /// Add code snippet with context
    pub fn with_code_snippet(mut self, code_snippet: CodeSnippet) -> Self {
        self.code_snippet = Some(code_snippet);
        self
    }

    /// Add related violation references
    pub fn with_related_violations(mut self, related: Vec<String>) -> Self {
        self.related_violations = related;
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
    /// Summary statistics by severity
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    /// Statistics by category
    pub category_stats: std::collections::HashMap<String, usize>,
    /// Statistics by impact level
    pub impact_stats: std::collections::HashMap<String, usize>,
    /// Files with violations count
    pub affected_files: std::collections::HashSet<String>,
    /// Trend analysis data
    pub trend_data: Option<TrendAnalysis>,
}

/// Trend analysis for violation history
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendAnalysis {
    /// Previous violation count (for comparison)
    pub previous_count: usize,
    /// Change from previous analysis (+/- violations)
    pub change: i32,
    /// Percentage change
    pub change_percent: f64,
    /// New violations introduced
    pub new_violations: usize,
    /// Fixed violations from previous run
    pub fixed_violations: usize,
}

impl ViolationReport {
    /// Create a new empty violation report
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a violation to the report
    pub fn add_violation(&mut self, violation: HygieneViolation) {
        // Update severity counts
        match violation.severity {
            RuleSeverity::Error => self.error_count += 1,
            RuleSeverity::Warning => self.warning_count += 1,
            RuleSeverity::Info => self.info_count += 1,
        }

        // Update category statistics
        *self.category_stats.entry(violation.category.clone()).or_insert(0) += 1;

        // Update impact statistics
        *self.impact_stats.entry(violation.impact.to_string()).or_insert(0) += 1;

        // Track affected files
        self.affected_files.insert(violation.location.clone());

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

    /// Get violations by category
    pub fn violations_for_category(&self, category: &str) -> Vec<&HygieneViolation> {
        self.violations
            .iter()
            .filter(|v| v.category == category)
            .collect()
    }

    /// Get violations by impact level
    pub fn violations_for_impact(&self, impact: ViolationImpact) -> Vec<&HygieneViolation> {
        self.violations
            .iter()
            .filter(|v| v.impact == impact)
            .collect()
    }

    /// Get violations by rule name
    pub fn violations_for_rule(&self, rule_name: &str) -> Vec<&HygieneViolation> {
        self.violations
            .iter()
            .filter(|v| v.rule_name == rule_name)
            .collect()
    }

    /// Sort violations by severity (errors first)
    pub fn sorted_by_severity(&self) -> Vec<&HygieneViolation> {
        let mut violations: Vec<&HygieneViolation> = self.violations.iter().collect();
        violations.sort_by(|a, b| b.severity.cmp(&a.severity));
        violations
    }

    /// Sort violations by location
    pub fn sorted_by_location(&self) -> Vec<&HygieneViolation> {
        let mut violations: Vec<&HygieneViolation> = self.violations.iter().collect();
        violations.sort_by(|a, b| {
            a.location.cmp(&b.location)
                .then_with(|| a.line_number.unwrap_or(0).cmp(&b.line_number.unwrap_or(0)))
        });
        violations
    }

    /// Get category statistics
    pub fn category_breakdown(&self) -> &std::collections::HashMap<String, usize> {
        &self.category_stats
    }

    /// Get impact statistics
    pub fn impact_breakdown(&self) -> &std::collections::HashMap<String, usize> {
        &self.impact_stats
    }

    /// Get count of affected files
    pub fn affected_files_count(&self) -> usize {
        self.affected_files.len()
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

    /// Format violations as YAML
    pub fn format_yaml(report: &ViolationReport) -> crate::Result<String> {
        serde_yaml::to_string(report).map_err(|e| crate::Error::Other(e.into()))
    }

    /// Format violations as HTML report
    pub fn format_html(report: &ViolationReport) -> crate::Result<String> {
        use minijinja::{Environment, context};

        let template_str = r#"
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Zeke Hygiene Report</title>
    <style>
        body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; margin: 0; padding: 20px; background: #f8f9fa; }
        .container { max-width: 1200px; margin: 0 auto; }
        .header { background: white; padding: 30px; border-radius: 8px; box-shadow: 0 2px 4px rgba(0,0,0,0.1); margin-bottom: 20px; }
        .title { font-size: 2.5em; margin: 0; color: #2c3e50; }
        .summary { display: flex; gap: 20px; margin-top: 20px; }
        .stat-card { background: #e3f2fd; padding: 15px; border-radius: 6px; text-align: center; flex: 1; }
        .stat-card.error { background: #ffebee; }
        .stat-card.warning { background: #fff3e0; }
        .stat-card.info { background: #f3e5f5; }
        .stat-number { font-size: 2em; font-weight: bold; margin: 0; }
        .stat-label { color: #666; margin: 5px 0 0 0; }
        .section { background: white; padding: 20px; border-radius: 8px; box-shadow: 0 2px 4px rgba(0,0,0,0.1); margin-bottom: 20px; }
        .section h2 { margin-top: 0; color: #34495e; }
        .violation { border-left: 4px solid #ddd; padding: 15px; margin: 10px 0; background: #f8f9fa; border-radius: 0 4px 4px 0; }
        .violation.error { border-left-color: #e74c3c; }
        .violation.warning { border-left-color: #f39c12; }
        .violation.info { border-left-color: #3498db; }
        .violation-header { display: flex; justify-content: between; align-items: center; margin-bottom: 10px; }
        .violation-title { font-weight: bold; color: #2c3e50; }
        .violation-severity { padding: 3px 8px; border-radius: 12px; font-size: 0.8em; color: white; }
        .violation-severity.error { background: #e74c3c; }
        .violation-severity.warning { background: #f39c12; }
        .violation-severity.info { background: #3498db; }
        .violation-location { color: #7f8c8d; margin-bottom: 5px; }
        .violation-message { margin-bottom: 10px; }
        .violation-suggestion { background: #e8f5e8; padding: 10px; border-radius: 4px; border-left: 3px solid #27ae60; }
        .code-snippet { background: #2d3748; color: #e2e8f0; padding: 15px; border-radius: 4px; font-family: 'Monaco', 'Consolas', monospace; overflow-x: auto; margin: 10px 0; }
        .line-highlight { background: #4a5568; }
        .category-stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 15px; }
        .category-item { background: #f8f9fa; padding: 15px; border-radius: 6px; border-left: 4px solid #3498db; }
        .category-name { font-weight: bold; color: #2c3e50; }
        .category-count { font-size: 1.5em; color: #3498db; }
        .no-violations { text-align: center; color: #27ae60; font-size: 1.2em; padding: 40px; }
        .filters { margin-bottom: 20px; }
        .filter-button { background: #ecf0f1; border: none; padding: 8px 16px; margin: 0 5px 5px 0; border-radius: 4px; cursor: pointer; }
        .filter-button.active { background: #3498db; color: white; }
    </style>
    <script>
        function filterViolations(category) {
            const violations = document.querySelectorAll('.violation');
            const buttons = document.querySelectorAll('.filter-button');
            
            buttons.forEach(b => b.classList.remove('active'));
            event.target.classList.add('active');
            
            violations.forEach(v => {
                if (category === 'all' || v.dataset.category === category) {
                    v.style.display = 'block';
                } else {
                    v.style.display = 'none';
                }
            });
        }
    </script>
</head>
<body>
    <div class="container">
        <div class="header">
            <h1 class="title">🧹 Zeke Hygiene Report</h1>
            <div class="summary">
                <div class="stat-card error">
                    <div class="stat-number">{{ report.error_count }}</div>
                    <div class="stat-label">Errors</div>
                </div>
                <div class="stat-card warning">
                    <div class="stat-number">{{ report.warning_count }}</div>
                    <div class="stat-label">Warnings</div>
                </div>
                <div class="stat-card info">
                    <div class="stat-number">{{ report.info_count }}</div>
                    <div class="stat-label">Info</div>
                </div>
                <div class="stat-card">
                    <div class="stat-number">{{ report.affected_files | length }}</div>
                    <div class="stat-label">Affected Files</div>
                </div>
            </div>
        </div>

        {% if report.category_stats %}
        <div class="section">
            <h2>📊 Categories</h2>
            <div class="filters">
                <button class="filter-button active" onclick="filterViolations('all')">All</button>
                {% for category in report.category_stats %}
                <button class="filter-button" onclick="filterViolations('{{ category }}')">{{ category | title }} ({{ report.category_stats[category] }})</button>
                {% endfor %}
            </div>
            <div class="category-stats">
                {% for category in report.category_stats %}
                <div class="category-item">
                    <div class="category-name">{{ category | title }}</div>
                    <div class="category-count">{{ report.category_stats[category] }}</div>
                </div>
                {% endfor %}
            </div>
        </div>
        {% endif %}

        <div class="section">
            <h2>🚨 Violations</h2>
            {% if report.violations %}
                {% for violation in report.violations %}
                <div class="violation {{ violation.severity | lower }}" data-category="{{ violation.category }}">
                    <div class="violation-header">
                        <div class="violation-title">{{ violation.rule_name }}</div>
                        <span class="violation-severity {{ violation.severity | lower }}">{{ violation.severity | upper }}</span>
                    </div>
                    <div class="violation-location">📍 {% if violation.line_number and violation.column_number %}{{ violation.location }}:{{ violation.line_number }}:{{ violation.column_number }}{% elif violation.line_number %}{{ violation.location }}:{{ violation.line_number }}{% else %}{{ violation.location }}{% endif %}</div>
                    <div class="violation-message">{{ violation.message }}</div>
                    {% if violation.suggestion %}
                    <div class="violation-suggestion">
                        💡 <strong>Suggestion:</strong> {{ violation.suggestion }}
                    </div>
                    {% endif %}
                    {% if violation.code_snippet %}
                    <div class="code-snippet">
                        {% for line in violation.code_snippet.before_lines %}
                        <div>{{ line }}</div>
                        {% endfor %}
                        <div class="line-highlight">{{ violation.code_snippet.violation_line }}</div>
                        {% if violation.code_snippet.suggested_fix %}
                        <div style="color: #68d391;">+ {{ violation.code_snippet.suggested_fix }}</div>
                        {% endif %}
                        {% for line in violation.code_snippet.after_lines %}
                        <div>{{ line }}</div>
                        {% endfor %}
                    </div>
                    {% endif %}
                </div>
                {% endfor %}
            {% else %}
                <div class="no-violations">
                    ✅ No hygiene violations found! Your code is squeaky clean.
                </div>
            {% endif %}
        </div>
    </div>
</body>
</html>
"#;

        let mut env = Environment::new();
        env.add_template("report", template_str)
            .map_err(|e| crate::Error::Other(e.into()))?;
        
        let template = env.get_template("report")
            .map_err(|e| crate::Error::Other(e.into()))?;
        
        template.render(context! { report => report })
            .map_err(|e| crate::Error::Other(e.into()))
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

    #[test]
    fn test_violation_impact_assessment() {
        let low_impact = HygieneViolation::new(
            "info_rule".to_string(),
            RuleSeverity::Info,
            "test.rs".to_string(),
            "Info message".to_string(),
        );
        assert_eq!(low_impact.impact, ViolationImpact::Low);

        let medium_impact = HygieneViolation::new(
            "warning_rule".to_string(),
            RuleSeverity::Warning,
            "test.rs".to_string(),
            "Warning message".to_string(),
        );
        assert_eq!(medium_impact.impact, ViolationImpact::Medium);

        let high_impact = HygieneViolation::new(
            "error_rule".to_string(),
            RuleSeverity::Error,
            "test.rs".to_string(),
            "Error message".to_string(),
        );
        assert_eq!(high_impact.impact, ViolationImpact::High);
    }

    #[test]
    fn test_violation_category_inference() {
        let naming_violation = HygieneViolation::new(
            "forbidden_suffix".to_string(),
            RuleSeverity::Warning,
            "test.rs".to_string(),
            "Test message".to_string(),
        );
        assert_eq!(naming_violation.category, "naming");

        let structural_violation = HygieneViolation::new(
            "orphaned_method".to_string(),
            RuleSeverity::Error,
            "test.rs".to_string(),
            "Test message".to_string(),
        );
        assert_eq!(structural_violation.category, "structural");

        let security_violation = HygieneViolation::new(
            "security_issue".to_string(),
            RuleSeverity::Error,
            "test.rs".to_string(),
            "Test message".to_string(),
        );
        assert_eq!(security_violation.category, "security");
    }

    #[test]
    fn test_code_snippet_creation() {
        let snippet = CodeSnippet {
            before_lines: vec!["fn good_function() {".to_string()],
            violation_line: "    let bad_variable_new = 42;".to_string(),
            after_lines: vec!["}".to_string()],
            suggested_fix: Some("    let good_variable = 42;".to_string()),
            start_line: 10,
        };

        let violation = HygieneViolation::new(
            "forbidden_suffix".to_string(),
            RuleSeverity::Warning,
            "test.rs".to_string(),
            "Variable contains forbidden suffix".to_string(),
        )
        .with_code_snippet(snippet);

        assert!(violation.code_snippet.is_some());
        let code_snippet = violation.code_snippet.unwrap();
        assert_eq!(code_snippet.start_line, 10);
        assert_eq!(code_snippet.before_lines.len(), 1);
        assert_eq!(code_snippet.after_lines.len(), 1);
        assert!(code_snippet.suggested_fix.is_some());
    }

    #[test]
    fn test_enhanced_violation_report_statistics() {
        let mut report = ViolationReport::new();
        
        // Add violations from different categories
        report.add_violation(HygieneViolation::new(
            "forbidden_suffix".to_string(),
            RuleSeverity::Error,
            "file1.rs".to_string(),
            "Naming violation".to_string(),
        ));
        
        report.add_violation(HygieneViolation::new(
            "orphaned_method".to_string(),
            RuleSeverity::Warning,
            "file2.rs".to_string(),
            "Structural violation".to_string(),
        ));
        
        report.add_violation(HygieneViolation::new(
            "debug_prefix".to_string(),
            RuleSeverity::Warning,
            "file1.rs".to_string(),
            "Another naming violation".to_string(),
        ));

        // Test category statistics
        let category_stats = report.category_breakdown();
        assert_eq!(category_stats.get("naming"), Some(&2));
        assert_eq!(category_stats.get("structural"), Some(&1));

        // Test impact statistics
        let impact_stats = report.impact_breakdown();
        assert_eq!(impact_stats.get("high"), Some(&1)); // Error = High
        assert_eq!(impact_stats.get("medium"), Some(&2)); // Warning = Medium

        // Test affected files count
        assert_eq!(report.affected_files_count(), 2);
    }

    #[test]
    fn test_violation_filtering_and_sorting() {
        let mut report = ViolationReport::new();
        
        report.add_violation(HygieneViolation::new(
            "forbidden_suffix".to_string(), // This will infer "naming" category
            RuleSeverity::Error,
            "a.rs".to_string(),
            "Error message".to_string(),
        ));
        
        report.add_violation(HygieneViolation::new(
            "rule2".to_string(),
            RuleSeverity::Warning,
            "b.rs".to_string(),
            "Warning message".to_string(),
        ).with_category("custom".to_string()));

        // Test filtering by category
        let naming_violations = report.violations_for_category("naming");
        assert_eq!(naming_violations.len(), 1);

        let custom_violations = report.violations_for_category("custom");
        assert_eq!(custom_violations.len(), 1);

        // Test filtering by impact
        let high_impact = report.violations_for_impact(ViolationImpact::High);
        assert_eq!(high_impact.len(), 1);

        // Test sorting by severity (errors first)
        let sorted = report.sorted_by_severity();
        assert_eq!(sorted.len(), 2);
        assert_eq!(sorted[0].severity, RuleSeverity::Error);
        assert_eq!(sorted[1].severity, RuleSeverity::Warning);

        // Test sorting by location
        let sorted_by_location = report.sorted_by_location();
        assert_eq!(sorted_by_location[0].location, "a.rs");
        assert_eq!(sorted_by_location[1].location, "b.rs");
    }

    #[test]
    fn test_yaml_formatting() {
        let mut report = ViolationReport::new();
        report.add_violation(HygieneViolation::new(
            "test_rule".to_string(),
            RuleSeverity::Warning,
            "test.rs".to_string(),
            "Test message".to_string(),
        ));

        let yaml_output = ViolationFormatter::format_yaml(&report).expect("Should format as YAML");
        assert!(yaml_output.contains("violations:"));
        assert!(yaml_output.contains("rule_name: test_rule"));
        assert!(yaml_output.contains("severity: Warning"));
    }

    #[test] 
    fn test_html_formatting() {
        let mut report = ViolationReport::new();
        report.add_violation(HygieneViolation::new(
            "forbidden_suffix".to_string(),
            RuleSeverity::Error,
            "test.rs".to_string(),
            "Test error message".to_string(),
        ).with_suggestion("Use a descriptive name".to_string()));

        let html_output = ViolationFormatter::format_html(&report).expect("Should format as HTML");
        assert!(html_output.contains("<!DOCTYPE html>"));
        assert!(html_output.contains("Zeke Hygiene Report"));
        assert!(html_output.contains("forbidden_suffix"));
        assert!(html_output.contains("Test error message"));
        assert!(html_output.contains("Use a descriptive name"));
        assert!(html_output.contains("class=\"violation error\""));
    }

    #[test]
    fn test_empty_report_html_formatting() {
        let report = ViolationReport::new();
        let html_output = ViolationFormatter::format_html(&report).expect("Should format empty report");
        assert!(html_output.contains("No hygiene violations found"));
        assert!(html_output.contains("squeaky clean"));
    }

    #[test]
    fn test_violation_builder_methods() {
        let violation = HygieneViolation::new(
            "test_rule".to_string(),
            RuleSeverity::Warning,
            "test.rs".to_string(),
            "Test message".to_string(),
        )
        .with_suggestion("Fix suggestion".to_string())
        .with_location(15, 10)
        .with_category("custom".to_string())
        .with_impact(ViolationImpact::Critical)
        .with_related_violations(vec!["related1".to_string(), "related2".to_string()]);

        assert_eq!(violation.suggestion, Some("Fix suggestion".to_string()));
        assert_eq!(violation.line_number, Some(15));
        assert_eq!(violation.column_number, Some(10));
        assert_eq!(violation.category, "custom");
        assert_eq!(violation.impact, ViolationImpact::Critical);
        assert_eq!(violation.related_violations.len(), 2);
        assert_eq!(violation.location_string(), "test.rs:15:10");
    }

    #[test]
    fn test_violation_impact_ordering() {
        assert!(ViolationImpact::Low < ViolationImpact::Medium);
        assert!(ViolationImpact::Medium < ViolationImpact::High);
        assert!(ViolationImpact::High < ViolationImpact::Critical);
    }
}