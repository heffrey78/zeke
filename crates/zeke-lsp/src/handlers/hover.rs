//! Hover information provider

use tower_lsp::lsp_types::*;
use zeke_hygiene::violations::HygieneViolation;

/// Provide hover information for hygiene rules and violations
pub fn create_hover_info(rule_name: &str, violations: &[HygieneViolation]) -> Option<Hover> {
    let content = create_hover_content(rule_name, violations)?;
    
    Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: content,
        }),
        range: None,
    })
}

/// Create hover content for a specific hygiene rule
fn create_hover_content(rule_name: &str, violations: &[HygieneViolation]) -> Option<String> {
    let mut content = String::new();
    
    // Rule title
    content.push_str(&format!("## 🔍 Zeke Hygiene Rule: `{}`\n\n", rule_name));
    
    // Rule description based on name
    let description = get_rule_description(rule_name);
    content.push_str(&format!("{}\n\n", description));
    
    // Show violations if any
    if !violations.is_empty() {
        content.push_str("### Current Violations:\n\n");
        for (i, violation) in violations.iter().enumerate() {
            if i >= 3 { // Limit to first 3 violations to avoid clutter
                content.push_str(&format!("... and {} more\n", violations.len() - 3));
                break;
            }
            
            let severity_emoji = match violation.severity() {
                zeke_hygiene::violations::RuleSeverity::Error => "❌",
                zeke_hygiene::violations::RuleSeverity::Warning => "⚠️", 
                zeke_hygiene::violations::RuleSeverity::Info => "ℹ️",
            };
            
            content.push_str(&format!("- {} {}\n", severity_emoji, violation.message));
            
            if let Some(suggestion) = &violation.suggestion {
                content.push_str(&format!("  💡 *Suggestion: {}*\n", suggestion));
            }
        }
        content.push('\n');
    }
    
    // Documentation link
    content.push_str("📚 [Learn more about Zeke hygiene rules](https://zeke-docs.example.com/hygiene)\n");
    
    Some(content)
}

/// Get description for known hygiene rules
fn get_rule_description(rule_name: &str) -> String {
    match rule_name {
        "forbidden_suffix" => {
            "Detects function and type names with forbidden suffixes like `_new`, `_temp`, `_fixed`. \
             These suffixes often indicate temporary or debugging code that should not remain in production."
        },
        "forbidden_prefix" => {
            "Detects function and type names with forbidden prefixes like `debug_`, `test_`, `tmp_`. \
             These prefixes usually indicate debugging helpers or temporary code."
        },
        "duplicate_logic" => {
            "Identifies duplicate code patterns that should be refactored into reusable functions. \
             Helps maintain DRY (Don't Repeat Yourself) principles."
        },
        "missing_tests" => {
            "Ensures new methods and functions have corresponding unit tests. \
             Helps maintain code quality and prevent regressions."
        },
        "orphaned_code" => {
            "Finds unreferenced code components that can be safely removed. \
             Helps keep the codebase clean and maintainable."
        },
        _ => {
            "Custom hygiene rule that enforces code quality standards specific to your project."
        }
    }.to_string()
}

/// Create hover info for general Zeke information (when not over a specific violation)
pub fn create_general_hover() -> Hover {
    let content = r#"## 🛡️ Zeke Hygiene Checking

**Real-time code quality enforcement**

Zeke analyzes your code for hygiene violations and provides immediate feedback to maintain consistent code quality.

### Features:
- 🚫 **Anti-pattern detection**: Prevents debugging code from reaching production
- 🔄 **Duplicate logic prevention**: Encourages code reuse and DRY principles  
- ✅ **Test coverage validation**: Ensures new code has proper test coverage
- 🧹 **Orphaned code cleanup**: Identifies unused code components

*Hover over highlighted violations for specific guidance and suggestions.*"#;

    Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: content.to_string(),
        }),
        range: None,
    }
}

/// Extract rule name from LSP position context
pub fn extract_rule_at_position(
    _content: &str, 
    _position: Position,
    violations: &[HygieneViolation]
) -> Option<String> {
    // For now, return the first violation's rule name if any violations exist
    // TODO: Implement precise position-based rule detection using AST
    violations.first().map(|v| v.rule_name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeke_hygiene::violations::{HygieneViolation, RuleSeverity};

    #[test]
    fn test_rule_descriptions() {
        assert!(get_rule_description("forbidden_suffix").contains("_new"));
        assert!(get_rule_description("forbidden_prefix").contains("debug_"));
        assert!(get_rule_description("unknown_rule").contains("Custom hygiene rule"));
    }

    #[test]
    fn test_hover_content_creation() {
        let violations = vec![
            HygieneViolation::new(
                "forbidden_suffix".to_string(),
                RuleSeverity::Error,
                "test_function_new".to_string(),
                "Contains forbidden suffix '_new'".to_string(),
            ).with_suggestion("Use 'create_test_function' instead".to_string()),
        ];

        let content = create_hover_content("forbidden_suffix", &violations);
        assert!(content.is_some());
        
        let content = content.unwrap();
        assert!(content.contains("## 🔍 Zeke Hygiene Rule"));
        assert!(content.contains("forbidden_suffix"));
        assert!(content.contains("❌"));
        assert!(content.contains("💡 *Suggestion:"));
        assert!(content.contains("create_test_function"));
    }

    #[test]
    fn test_hover_without_violations() {
        let content = create_hover_content("forbidden_suffix", &[]);
        assert!(content.is_some());
        
        let content = content.unwrap();
        assert!(content.contains("## 🔍 Zeke Hygiene Rule"));
        assert!(!content.contains("Current Violations"));
    }

    #[test]
    fn test_general_hover() {
        let hover = create_general_hover();
        
        if let HoverContents::Markup(markup) = hover.contents {
            assert!(markup.value.contains("🛡️ Zeke Hygiene Checking"));
            assert!(markup.value.contains("Real-time code quality"));
            assert_eq!(markup.kind, MarkupKind::Markdown);
        } else {
            panic!("Expected markup content");
        }
    }

    #[test]
    fn test_violation_limit() {
        let violations: Vec<HygieneViolation> = (0..5)
            .map(|i| HygieneViolation::new(
                "test_rule".to_string(),
                RuleSeverity::Warning,
                format!("violation_{}", i),
                format!("Test violation {}", i),
            ))
            .collect();

        let content = create_hover_content("test_rule", &violations).unwrap();
        
        // Should contain "... and 2 more" since we limit to 3 violations
        assert!(content.contains("... and 2 more"));
    }
}