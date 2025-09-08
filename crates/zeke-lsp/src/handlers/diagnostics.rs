//! Diagnostic publishing and management

use tower_lsp::lsp_types::*;
use zeke_hygiene::violations::{HygieneViolation, RuleSeverity};

/// Convert Zeke hygiene violations to LSP diagnostics
pub fn violations_to_diagnostics(violations: &[HygieneViolation]) -> Vec<Diagnostic> {
    violations.iter().map(violation_to_diagnostic).collect()
}

/// Convert a single violation to LSP diagnostic
pub fn violation_to_diagnostic(violation: &HygieneViolation) -> Diagnostic {
    let severity = match violation.severity() {
        RuleSeverity::Error => DiagnosticSeverity::ERROR,
        RuleSeverity::Warning => DiagnosticSeverity::WARNING,
        RuleSeverity::Info => DiagnosticSeverity::INFORMATION,
    };

    // Create range for the violation
    let line = violation.line_number.unwrap_or(1).saturating_sub(1) as u32;
    let start_col = violation.column_number.unwrap_or(1).saturating_sub(1) as u32;
    
    // Try to get end position from pattern match if available
    let end_col = if let Some(pattern_match) = &violation.pattern_match {
        if let (Some(_start), Some(end)) = (pattern_match.start_pos, pattern_match.end_pos) {
            end as u32
        } else {
            start_col + violation.message.len().min(50) as u32 // Reasonable default
        }
    } else {
        start_col + 10 // Default span
    };

    let range = Range {
        start: Position { line, character: start_col },
        end: Position { line, character: end_col },
    };

    Diagnostic {
        range,
        severity: Some(severity),
        code: Some(NumberOrString::String(violation.rule_name.clone())),
        code_description: None,
        source: Some("zeke".to_string()),
        message: format_violation_message(violation),
        related_information: None,
        tags: None,
        data: None,
    }
}

/// Format violation message with suggestion if available
fn format_violation_message(violation: &HygieneViolation) -> String {
    let mut message = violation.message.clone();
    
    if let Some(suggestion) = &violation.suggestion {
        message.push_str(&format!("\n💡 Suggestion: {}", suggestion));
    }
    
    message
}

/// Group diagnostics by severity for reporting
pub fn group_diagnostics_by_severity(diagnostics: &[Diagnostic]) -> DiagnosticSummary {
    let mut errors = 0;
    let mut warnings = 0;
    let mut info = 0;
    
    for diagnostic in diagnostics {
        match diagnostic.severity {
            Some(DiagnosticSeverity::ERROR) => errors += 1,
            Some(DiagnosticSeverity::WARNING) => warnings += 1,
            Some(DiagnosticSeverity::INFORMATION) => info += 1,
            _ => {}
        }
    }
    
    DiagnosticSummary { errors, warnings, info }
}

/// Summary of diagnostic counts
#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticSummary {
    pub errors: usize,
    pub warnings: usize,
    pub info: usize,
}

impl DiagnosticSummary {
    pub fn total(&self) -> usize {
        self.errors + self.warnings + self.info
    }
    
    pub fn has_errors(&self) -> bool {
        self.errors > 0
    }
    
    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeke_hygiene::violations::HygieneViolation;
    use zeke_hygiene::violations::RuleSeverity;

    #[test]
    fn test_violation_to_diagnostic() {
        let violation = HygieneViolation::new(
            "forbidden_suffix".to_string(),
            RuleSeverity::Error,
            "test_function".to_string(),
            "Function name contains forbidden suffix '_new'".to_string(),
        ).with_location(10, 5);

        let diagnostic = violation_to_diagnostic(&violation);
        
        assert_eq!(diagnostic.severity, Some(DiagnosticSeverity::ERROR));
        assert_eq!(diagnostic.source, Some("zeke".to_string()));
        assert_eq!(diagnostic.range.start.line, 9); // 0-indexed
        assert_eq!(diagnostic.range.start.character, 4); // 0-indexed
        assert!(diagnostic.message.contains("forbidden suffix"));
    }

    #[test]
    fn test_violation_with_suggestion() {
        let violation = HygieneViolation::new(
            "forbidden_suffix".to_string(),
            RuleSeverity::Warning,
            "test_function_new".to_string(),
            "Contains forbidden suffix".to_string(),
        ).with_suggestion("Use 'create_test_function' instead".to_string());

        let message = format_violation_message(&violation);
        
        assert!(message.contains("Contains forbidden suffix"));
        assert!(message.contains("💡 Suggestion: Use 'create_test_function' instead"));
    }

    #[test]
    fn test_diagnostic_grouping() {
        let diagnostics = vec![
            Diagnostic {
                range: Range::default(),
                severity: Some(DiagnosticSeverity::ERROR),
                code: None,
                code_description: None,
                source: None,
                message: "Error 1".to_string(),
                related_information: None,
                tags: None,
                data: None,
            },
            Diagnostic {
                range: Range::default(),
                severity: Some(DiagnosticSeverity::WARNING),
                code: None,
                code_description: None,
                source: None,
                message: "Warning 1".to_string(),
                related_information: None,
                tags: None,
                data: None,
            },
            Diagnostic {
                range: Range::default(),
                severity: Some(DiagnosticSeverity::ERROR),
                code: None,
                code_description: None,
                source: None,
                message: "Error 2".to_string(),
                related_information: None,
                tags: None,
                data: None,
            },
        ];

        let summary = group_diagnostics_by_severity(&diagnostics);
        
        assert_eq!(summary.errors, 2);
        assert_eq!(summary.warnings, 1);
        assert_eq!(summary.info, 0);
        assert_eq!(summary.total(), 3);
        assert!(summary.has_errors());
        assert!(!summary.is_empty());
    }

    #[test]
    fn test_empty_diagnostics() {
        let diagnostics = vec![];
        let summary = group_diagnostics_by_severity(&diagnostics);
        
        assert!(summary.is_empty());
        assert!(!summary.has_errors());
        assert_eq!(summary.total(), 0);
    }
}