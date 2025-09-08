//! Code actions for fixing hygiene violations

use tower_lsp::lsp_types::*;
use zeke_hygiene::violations::HygieneViolation;

/// Generate code actions for hygiene violations
pub fn create_code_actions(
    uri: &Url,
    violations: &[HygieneViolation],
    range: Range,
) -> Vec<CodeActionOrCommand> {
    let mut actions = Vec::new();
    
    for violation in violations {
        // Check if violation overlaps with the requested range
        if violation_overlaps_range(violation, &range) {
            if let Some(action) = create_fix_action(uri, violation) {
                actions.push(CodeActionOrCommand::CodeAction(action));
            }
        }
    }
    
    // Add bulk fix action if multiple violations
    if violations.len() > 1 {
        if let Some(bulk_action) = create_bulk_fix_action(uri, violations) {
            actions.push(CodeActionOrCommand::CodeAction(bulk_action));
        }
    }
    
    actions
}

/// Check if violation overlaps with the given range
fn violation_overlaps_range(violation: &HygieneViolation, range: &Range) -> bool {
    // For now, use simple line-based overlap check
    // TODO: Implement precise position-based overlap with AST integration
    if let Some(violation_line) = violation.line_number {
        let violation_line = violation_line.saturating_sub(1) as u32; // Convert to 0-indexed
        violation_line >= range.start.line && violation_line <= range.end.line
    } else {
        true // Include violations without specific line numbers
    }
}

/// Create a code action to fix a specific violation
fn create_fix_action(uri: &Url, violation: &HygieneViolation) -> Option<CodeAction> {
    let fix_edit = create_fix_edit(uri, violation)?;
    
    let title = if let Some(suggestion) = &violation.suggestion {
        format!("Fix: {}", suggestion)
    } else {
        format!("Fix hygiene violation: {}", violation.rule_name)
    };
    
    Some(CodeAction {
        title,
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: None,
        edit: Some(fix_edit),
        command: None,
        is_preferred: Some(true),
        disabled: None,
        data: None,
    })
}

/// Create workspace edit for fixing a violation
fn create_fix_edit(uri: &Url, violation: &HygieneViolation) -> Option<WorkspaceEdit> {
    let text_edit = create_text_edit_for_violation(violation)?;
    
    let mut changes = std::collections::HashMap::new();
    changes.insert(uri.clone(), vec![text_edit]);
    
    Some(WorkspaceEdit {
        changes: Some(changes),
        document_changes: None,
        change_annotations: None,
    })
}

/// Create text edit for a specific violation
fn create_text_edit_for_violation(violation: &HygieneViolation) -> Option<TextEdit> {
    // Generate fix based on violation type and suggestion
    let new_text = generate_fix_text(violation)?;
    let range = violation_to_range(violation);
    
    Some(TextEdit { range, new_text })
}

/// Generate fix text based on violation type
fn generate_fix_text(violation: &HygieneViolation) -> Option<String> {
    match violation.rule_name.as_str() {
        "forbidden_suffix" => {
            // Remove forbidden suffix and suggest alternative
            if let Some(suggestion) = &violation.suggestion {
                Some(extract_identifier_from_suggestion(suggestion))
            } else {
                remove_forbidden_suffix(&violation.location)
            }
        },
        "forbidden_prefix" => {
            // Remove forbidden prefix
            if let Some(suggestion) = &violation.suggestion {
                Some(extract_identifier_from_suggestion(suggestion))
            } else {
                remove_forbidden_prefix(&violation.location)
            }
        },
        _ => {
            // Use suggestion if available, otherwise can't auto-fix
            violation.suggestion.clone()
        }
    }
}

/// Extract identifier name from suggestion text
fn extract_identifier_from_suggestion(suggestion: &str) -> String {
    // Look for patterns like "Use 'new_name' instead" or "Try 'better_name'"
    if let Some(start) = suggestion.find('\'') {
        if let Some(end) = suggestion[start + 1..].find('\'') {
            return suggestion[start + 1..start + 1 + end].to_string();
        }
    }
    
    // Look for patterns like "Use new_name instead"
    let words: Vec<&str> = suggestion.split_whitespace().collect();
    for (i, word) in words.iter().enumerate() {
        if word.eq_ignore_ascii_case("use") && i + 1 < words.len() {
            let candidate = words[i + 1].trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
            if is_valid_identifier(candidate) {
                return candidate.to_string();
            }
        }
    }
    
    // Fallback: return suggestion as-is
    suggestion.to_string()
}

/// Remove forbidden suffix from identifier
fn remove_forbidden_suffix(identifier: &str) -> Option<String> {
    let forbidden_suffixes = ["_new", "_temp", "_tmp", "_fixed", "_old", "_backup"];
    
    for suffix in &forbidden_suffixes {
        if identifier.ends_with(suffix) {
            let new_name = &identifier[..identifier.len() - suffix.len()];
            if !new_name.is_empty() && is_valid_identifier(new_name) {
                return Some(new_name.to_string());
            }
        }
    }
    
    None
}

/// Remove forbidden prefix from identifier
fn remove_forbidden_prefix(identifier: &str) -> Option<String> {
    let forbidden_prefixes = ["debug_", "test_", "tmp_", "temp_"];
    
    for prefix in &forbidden_prefixes {
        if identifier.starts_with(prefix) {
            let new_name = &identifier[prefix.len()..];
            if !new_name.is_empty() && is_valid_identifier(new_name) {
                return Some(new_name.to_string());
            }
        }
    }
    
    None
}

/// Check if string is a valid identifier
fn is_valid_identifier(s: &str) -> bool {
    !s.is_empty() 
        && s.chars().next().unwrap().is_alphabetic()
        && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Convert violation to LSP range
fn violation_to_range(violation: &HygieneViolation) -> Range {
    let line = violation.line_number.unwrap_or(1).saturating_sub(1) as u32;
    let start_col = violation.column_number.unwrap_or(1).saturating_sub(1) as u32;
    let end_col = start_col + violation.location.len() as u32;
    
    Range {
        start: Position { line, character: start_col },
        end: Position { line, character: end_col },
    }
}

/// Create bulk fix action for multiple violations
fn create_bulk_fix_action(uri: &Url, violations: &[HygieneViolation]) -> Option<CodeAction> {
    let fixable_count = violations.iter()
        .filter(|v| can_auto_fix_violation(v))
        .count();
    
    if fixable_count == 0 {
        return None;
    }
    
    // Create workspace edit with all fixes
    let mut text_edits = Vec::new();
    for violation in violations {
        if let Some(edit) = create_text_edit_for_violation(violation) {
            text_edits.push(edit);
        }
    }
    
    if text_edits.is_empty() {
        return None;
    }
    
    let mut changes = std::collections::HashMap::new();
    changes.insert(uri.clone(), text_edits);
    
    let edit = WorkspaceEdit {
        changes: Some(changes),
        document_changes: None,
        change_annotations: None,
    };
    
    Some(CodeAction {
        title: format!("Fix all {} hygiene violations", fixable_count),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: None,
        edit: Some(edit),
        command: None,
        is_preferred: Some(false), // Bulk fixes are less preferred than individual ones
        disabled: None,
        data: None,
    })
}

/// Check if violation can be automatically fixed
fn can_auto_fix_violation(violation: &HygieneViolation) -> bool {
    match violation.rule_name.as_str() {
        "forbidden_suffix" | "forbidden_prefix" => true,
        _ => violation.suggestion.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeke_hygiene::violations::{HygieneViolation, RuleSeverity};

    #[test]
    fn test_remove_forbidden_suffix() {
        assert_eq!(remove_forbidden_suffix("test_function_new"), Some("test_function".to_string()));
        assert_eq!(remove_forbidden_suffix("helper_temp"), Some("helper".to_string()));
        assert_eq!(remove_forbidden_suffix("data_old"), Some("data".to_string()));
        assert_eq!(remove_forbidden_suffix("clean_function"), None);
        assert_eq!(remove_forbidden_suffix("_new"), None); // Invalid identifier
    }

    #[test]
    fn test_remove_forbidden_prefix() {
        assert_eq!(remove_forbidden_prefix("debug_helper"), Some("helper".to_string()));
        assert_eq!(remove_forbidden_prefix("test_function"), Some("function".to_string()));
        assert_eq!(remove_forbidden_prefix("tmp_data"), Some("data".to_string()));
        assert_eq!(remove_forbidden_prefix("clean_function"), None);
        assert_eq!(remove_forbidden_prefix("debug_"), None); // Invalid identifier
    }

    #[test]
    fn test_extract_identifier_from_suggestion() {
        assert_eq!(extract_identifier_from_suggestion("Use 'better_name' instead"), "better_name");
        assert_eq!(extract_identifier_from_suggestion("Try 'new_function'"), "new_function");
        assert_eq!(extract_identifier_from_suggestion("Use clean_helper instead"), "clean_helper");
        assert_eq!(extract_identifier_from_suggestion("No identifier here"), "No identifier here");
    }

    #[test]
    fn test_is_valid_identifier() {
        assert!(is_valid_identifier("valid_name"));
        assert!(is_valid_identifier("ValidName"));
        assert!(is_valid_identifier("name123"));
        assert!(!is_valid_identifier("123invalid"));
        assert!(!is_valid_identifier(""));
        assert!(!is_valid_identifier("invalid-name"));
    }

    #[test]
    fn test_can_auto_fix_violation() {
        let suffix_violation = HygieneViolation::new(
            "forbidden_suffix".to_string(),
            RuleSeverity::Error,
            "test_new".to_string(),
            "Has forbidden suffix".to_string(),
        );
        
        let prefix_violation = HygieneViolation::new(
            "forbidden_prefix".to_string(),
            RuleSeverity::Error,
            "debug_test".to_string(),
            "Has forbidden prefix".to_string(),
        );
        
        let custom_violation_with_suggestion = HygieneViolation::new(
            "custom_rule".to_string(),
            RuleSeverity::Warning,
            "bad_name".to_string(),
            "Custom violation".to_string(),
        ).with_suggestion("Use good_name instead".to_string());
        
        let custom_violation_without_suggestion = HygieneViolation::new(
            "custom_rule".to_string(),
            RuleSeverity::Warning,
            "bad_name".to_string(),
            "Custom violation".to_string(),
        );
        
        assert!(can_auto_fix_violation(&suffix_violation));
        assert!(can_auto_fix_violation(&prefix_violation));
        assert!(can_auto_fix_violation(&custom_violation_with_suggestion));
        assert!(!can_auto_fix_violation(&custom_violation_without_suggestion));
    }

    #[test]
    fn test_violation_overlaps_range() {
        let violation = HygieneViolation::new(
            "test_rule".to_string(),
            RuleSeverity::Error,
            "test".to_string(),
            "Test violation".to_string(),
        ).with_location(10, 5);

        let overlapping_range = Range {
            start: Position { line: 8, character: 0 },
            end: Position { line: 12, character: 0 },
        };

        let non_overlapping_range = Range {
            start: Position { line: 15, character: 0 },
            end: Position { line: 20, character: 0 },
        };

        assert!(violation_overlaps_range(&violation, &overlapping_range));
        assert!(!violation_overlaps_range(&violation, &non_overlapping_range));
    }
}