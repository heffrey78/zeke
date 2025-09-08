//! Completion suggestions for better naming

use tower_lsp::lsp_types::*;

/// Provide completion suggestions for identifiers to prevent hygiene violations
pub fn create_completion_suggestions(
    _uri: &Url,
    _position: Position,
    _context: &str,
) -> Option<CompletionResponse> {
    // For now, return basic suggestions
    // TODO: Implement context-aware completion based on:
    // - Current identifier being typed
    // - Project naming conventions
    // - Similar identifiers in codebase
    
    let items = vec![
        create_completion_item("create_", "Function prefix for constructors", "create_user", CompletionItemKind::FUNCTION),
        create_completion_item("build_", "Function prefix for builders", "build_config", CompletionItemKind::FUNCTION),
        create_completion_item("parse_", "Function prefix for parsers", "parse_input", CompletionItemKind::FUNCTION),
        create_completion_item("validate_", "Function prefix for validators", "validate_data", CompletionItemKind::FUNCTION),
        create_completion_item("format_", "Function prefix for formatters", "format_output", CompletionItemKind::FUNCTION),
        create_completion_item("process_", "Function prefix for processors", "process_request", CompletionItemKind::FUNCTION),
    ];
    
    Some(CompletionResponse::Array(items))
}

/// Create a completion item with hygiene-friendly naming suggestion
fn create_completion_item(
    label: &str,
    detail: &str,
    insert_text: &str,
    kind: CompletionItemKind,
) -> CompletionItem {
    CompletionItem {
        label: label.to_string(),
        label_details: None,
        kind: Some(kind),
        detail: Some(detail.to_string()),
        documentation: None,
        deprecated: None,
        preselect: None,
        sort_text: None,
        filter_text: None,
        insert_text: Some(insert_text.to_string()),
        insert_text_format: Some(InsertTextFormat::PLAIN_TEXT),
        insert_text_mode: None,
        text_edit: None,
        additional_text_edits: None,
        command: None,
        commit_characters: None,
        data: None,
        tags: None,
    }
}

/// Generate naming suggestions based on context and existing violations
pub fn suggest_better_names(identifier: &str, rule_name: &str) -> Vec<String> {
    let mut suggestions = Vec::new();
    
    match rule_name {
        "forbidden_suffix" => {
            suggestions.extend(remove_suffix_suggestions(identifier));
        },
        "forbidden_prefix" => {
            suggestions.extend(remove_prefix_suggestions(identifier));
        },
        _ => {
            // Generic suggestions
            suggestions.extend(generic_naming_suggestions(identifier));
        }
    }
    
    // Remove duplicates and invalid suggestions
    suggestions.dedup();
    suggestions.retain(|s| is_valid_identifier(s));
    
    suggestions
}

/// Generate suggestions by removing forbidden suffixes
fn remove_suffix_suggestions(identifier: &str) -> Vec<String> {
    let forbidden_suffixes = ["_new", "_temp", "_tmp", "_fixed", "_old", "_backup", "_copy"];
    let mut suggestions = Vec::new();
    
    for suffix in &forbidden_suffixes {
        if identifier.ends_with(suffix) {
            let base = &identifier[..identifier.len() - suffix.len()];
            if !base.is_empty() {
                suggestions.push(base.to_string());
                
                // Add common alternatives
                suggestions.push(format!("create_{}", base));
                suggestions.push(format!("build_{}", base));
                suggestions.push(format!("{}_builder", base));
                suggestions.push(format!("{}_factory", base));
            }
        }
    }
    
    suggestions
}

/// Generate suggestions by removing forbidden prefixes
fn remove_prefix_suggestions(identifier: &str) -> Vec<String> {
    let forbidden_prefixes = ["debug_", "test_", "tmp_", "temp_"];
    let mut suggestions = Vec::new();
    
    for prefix in &forbidden_prefixes {
        if identifier.starts_with(prefix) {
            let base = &identifier[prefix.len()..];
            if !base.is_empty() {
                suggestions.push(base.to_string());
                
                // Add common alternatives based on context
                match *prefix {
                    "debug_" => {
                        suggestions.push(format!("format_{}", base));
                        suggestions.push(format!("display_{}", base));
                    },
                    "test_" | "tmp_" | "temp_" => {
                        suggestions.push(format!("process_{}", base));
                        suggestions.push(format!("handle_{}", base));
                    },
                    _ => {}
                }
            }
        }
    }
    
    suggestions
}

/// Generate generic naming suggestions
fn generic_naming_suggestions(identifier: &str) -> Vec<String> {
    let mut suggestions = Vec::new();
    
    // Common function prefixes
    let prefixes = ["create", "build", "make", "get", "set", "update", "process", "handle", "parse", "format"];
    
    for prefix in &prefixes {
        suggestions.push(format!("{}_{}", prefix, identifier));
    }
    
    // Common suffixes for types/data
    if identifier.chars().next().map_or(false, |c| c.is_uppercase()) {
        let suffixes = ["Config", "Builder", "Manager", "Handler", "Service"];
        for suffix in &suffixes {
            suggestions.push(format!("{}{}", identifier, suffix));
        }
    }
    
    suggestions
}

/// Check if string is a valid identifier
fn is_valid_identifier(s: &str) -> bool {
    !s.is_empty() 
        && s.chars().next().unwrap().is_alphabetic()
        && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remove_suffix_suggestions() {
        let suggestions = remove_suffix_suggestions("user_new");
        assert!(suggestions.contains(&"user".to_string()));
        assert!(suggestions.contains(&"create_user".to_string()));
        assert!(suggestions.contains(&"build_user".to_string()));
    }

    #[test]
    fn test_remove_prefix_suggestions() {
        let suggestions = remove_prefix_suggestions("debug_helper");
        assert!(suggestions.contains(&"helper".to_string()));
        assert!(suggestions.contains(&"format_helper".to_string()));
        assert!(suggestions.contains(&"display_helper".to_string()));
    }

    #[test]
    fn test_generic_suggestions() {
        let suggestions = generic_naming_suggestions("data");
        assert!(suggestions.contains(&"create_data".to_string()));
        assert!(suggestions.contains(&"process_data".to_string()));
        assert!(suggestions.contains(&"handle_data".to_string()));
    }

    #[test]
    fn test_suggest_better_names() {
        let suggestions = suggest_better_names("test_function_new", "forbidden_suffix");
        assert!(!suggestions.is_empty());
        assert!(suggestions.iter().any(|s| s.contains("test_function")));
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
    fn test_completion_item_creation() {
        let item = create_completion_item(
            "create_",
            "Function prefix for constructors",
            "create_user",
            CompletionItemKind::FUNCTION,
        );
        
        assert_eq!(item.label, "create_");
        assert_eq!(item.detail, Some("Function prefix for constructors".to_string()));
        assert_eq!(item.insert_text, Some("create_user".to_string()));
        assert_eq!(item.kind, Some(CompletionItemKind::FUNCTION));
    }
}