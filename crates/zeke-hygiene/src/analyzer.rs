//! AST-based hygiene analysis
//!
//! This module provides higher-level analysis capabilities that work with
//! parsed code to detect hygiene violations in context.

use crate::{Result, Error};
use crate::rules::{HygieneRules, HygieneRule};
use crate::detector::PatternDetector;
use crate::violations::{HygieneViolation, ViolationReport};
use zeke_ast::{language::Language, parser::{Parser, ParserFactory, LanguageParser}};
use std::path::Path;

/// Context for hygiene analysis
#[derive(Debug, Clone)]
pub struct AnalysisContext {
    /// The programming language being analyzed
    pub language: Language,
    /// File path being analyzed (for reporting)
    pub file_path: Option<String>,
    /// Additional context metadata
    pub metadata: std::collections::HashMap<String, String>,
}

impl AnalysisContext {
    /// Create a new analysis context
    pub fn new(language: Language) -> Self {
        Self {
            language,
            file_path: None,
            metadata: std::collections::HashMap::new(),
        }
    }

    /// Set the file path for this context
    pub fn with_file_path(mut self, file_path: String) -> Self {
        self.file_path = Some(file_path);
        self
    }

    /// Add metadata to the context
    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }
}

/// High-level hygiene analyzer that works with parsed code
pub struct HygieneAnalyzer {
    /// Analysis context
    context: AnalysisContext,
    /// Rules to apply
    rules: HygieneRules,
    /// AST parser (optional - falls back to simple parsing if not available)
    parser: Option<Box<dyn Parser>>,
}

impl HygieneAnalyzer {
    /// Create a new analyzer with default rules
    pub fn new(language: Language) -> Self {
        Self {
            context: AnalysisContext::new(language),
            rules: HygieneRules::with_defaults(),
            parser: None,
        }
    }

    /// Create analyzer with specific context
    pub fn with_context(context: AnalysisContext) -> Self {
        Self {
            context,
            rules: HygieneRules::with_defaults(),
            parser: None,
        }
    }

    /// Set custom rules
    pub fn with_rules(mut self, rules: HygieneRules) -> Self {
        self.rules = rules;
        self
    }

    /// Initialize the AST parser with graceful fallback
    /// 
    /// Attempts to initialize Tree-sitter parser. If not fully implemented,
    /// logs a warning and continues with simple identifier parsing.
    pub fn init_parser(&mut self) -> Result<()> {
        let language_parser = match self.context.language {
            Language::Rust => LanguageParser::Rust,
            Language::TypeScript => LanguageParser::TypeScript,
            Language::JavaScript => LanguageParser::JavaScript,
            Language::Python => LanguageParser::Python,
        };
        
        match ParserFactory::create_parser(language_parser) {
            Ok(parser) => {
                self.parser = Some(parser);
                tracing::debug!("AST parser initialized for {:?}", self.context.language);
            }
            Err(e) => {
                tracing::warn!(
                    "AST parser initialization failed for {:?}: {}. Using simple identifier parsing.",
                    self.context.language, e
                );
                // Continue without parser - simple parsing still works
            }
        }
        Ok(())
    }

    /// Analyze raw code for hygiene violations
    pub fn analyze_code(&self, code: &str) -> Result<Vec<HygieneViolation>> {
        // For now, implement simple identifier extraction
        // Full AST analysis will come later when we integrate with zeke-ast
        let identifiers = self.extract_identifiers_simple(code);
        
        let mut all_violations = Vec::new();
        let file_path = self.context.file_path.as_deref().unwrap_or("<input>");

        // Apply rules that match this file, or all rules if file path is generic
        let applicable_rules = if file_path == "<input>" {
            self.rules.enabled_rules()  // Apply all rules for generic input
        } else {
            self.rules.rules_for_file(file_path)
        };

        for rule in applicable_rules {
            let mut detector = PatternDetector::from_rule(rule);
            let violations = self.analyze_identifiers_with_rule(&identifiers, rule, &mut detector);
            all_violations.extend(violations);
        }

        Ok(all_violations)
    }

    /// Analyze a file for hygiene violations
    pub fn analyze_file<P: AsRef<Path>>(&mut self, file_path: P) -> Result<ViolationReport> {
        let path = file_path.as_ref();
        let content = std::fs::read_to_string(path)
            .map_err(|e| Error::Io(e))?;

        // Update context with file path
        self.context.file_path = Some(path.to_string_lossy().to_string());

        let violations = self.analyze_code(&content)?;
        let mut report = ViolationReport::new();
        report.add_violations(violations);
        
        Ok(report)
    }

    /// Simple identifier extraction (placeholder for full AST analysis)
    fn extract_identifiers_simple(&self, code: &str) -> Vec<String> {
        let mut identifiers = Vec::new();
        
        // Basic regex-based extraction for common patterns
        // This is a placeholder - full implementation will use AST parsing
        
        match self.context.language {
            Language::Rust => {
                // Extract function names, struct names, etc.
                self.extract_rust_identifiers(code, &mut identifiers);
            }
            Language::TypeScript | Language::JavaScript => {
                // Extract function names, variable names, etc.
                self.extract_js_ts_identifiers(code, &mut identifiers);
            }
            Language::Python => {
                // Extract Python function names, class names, etc.
                self.extract_python_identifiers(code, &mut identifiers);
            }
        }

        identifiers
    }

    /// Extract Rust identifiers (basic implementation)
    fn extract_rust_identifiers(&self, code: &str, identifiers: &mut Vec<String>) {
        // Function definitions
        for line in code.lines() {
            if let Some(func_match) = self.extract_rust_function_name(line) {
                identifiers.push(func_match);
            }
            if let Some(struct_match) = self.extract_rust_struct_name(line) {
                identifiers.push(struct_match);
            }
        }
    }

    /// Extract function name from Rust function definition
    fn extract_rust_function_name(&self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.starts_with("fn ") || line.contains(" fn ") {
            // Simple regex alternative using string operations
            let after_fn = line.split("fn ").nth(1)?;
            let before_paren = after_fn.split('(').next()?;
            let name = before_paren.trim();
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return Some(name.to_string());
            }
        }
        None
    }

    /// Extract struct name from Rust struct definition
    fn extract_rust_struct_name(&self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.starts_with("struct ") || line.contains(" struct ") {
            // Find "struct " in the line
            let struct_pos = line.find("struct ")?;
            let after_struct = &line[struct_pos + 7..]; // 7 is length of "struct "
            
            // Get the name (until whitespace, '{', or '<')
            let name_end = after_struct
                .find(|c: char| c.is_whitespace() || c == '{' || c == '<' || c == '(')
                .unwrap_or(after_struct.len());
            
            let name = &after_struct[..name_end].trim();
            if !name.is_empty() && is_valid_identifier(name) {
                return Some(name.to_string());
            }
        }
        None
    }

    /// Extract JavaScript/TypeScript identifiers (basic implementation)
    fn extract_js_ts_identifiers(&self, code: &str, identifiers: &mut Vec<String>) {
        for line in code.lines() {
            if let Some(func_match) = self.extract_js_function_name(line) {
                identifiers.push(func_match);
            }
        }
    }

    /// Extract Python identifiers (basic implementation)
    fn extract_python_identifiers(&self, code: &str, identifiers: &mut Vec<String>) {
        for line in code.lines() {
            if let Some(func_match) = self.extract_python_function_name(line) {
                identifiers.push(func_match);
            }
            if let Some(class_match) = self.extract_python_class_name(line) {
                identifiers.push(class_match);
            }
        }
    }

    /// Extract function name from JavaScript/TypeScript function definition
    fn extract_js_function_name(&self, line: &str) -> Option<String> {
        let line = line.trim();
        
        // function functionName() or function functionName(
        if line.starts_with("function ") {
            let after_function = line.split("function ").nth(1)?;
            let before_paren = after_function.split('(').next()?;
            let name = before_paren.trim();
            if !name.is_empty() && is_valid_identifier(name) {
                return Some(name.to_string());
            }
        }
        
        // const functionName = () => or const functionName = function
        if line.contains("const ") && (line.contains(" = ") && (line.contains("=>") || line.contains("function"))) {
            let after_const = line.split("const ").nth(1)?;
            let before_equals = after_const.split(" = ").next()?;
            let name = before_equals.trim();
            if !name.is_empty() && is_valid_identifier(name) {
                return Some(name.to_string());
            }
        }
        
        None
    }

    /// Extract function name from Python function definition
    fn extract_python_function_name(&self, line: &str) -> Option<String> {
        let line = line.trim();
        
        // def function_name( or def function_name():
        if line.starts_with("def ") {
            let after_def = line.split("def ").nth(1)?;
            let before_paren = after_def.split('(').next()?;
            let name = before_paren.trim();
            if !name.is_empty() && is_valid_identifier(name) {
                return Some(name.to_string());
            }
        }
        
        None
    }

    /// Extract class name from Python class definition
    fn extract_python_class_name(&self, line: &str) -> Option<String> {
        let line = line.trim();
        
        // class ClassName: or class ClassName(
        if line.starts_with("class ") {
            let after_class = line.split("class ").nth(1)?;
            let name_end = after_class
                .find(|c: char| c == ':' || c == '(' || c.is_whitespace())
                .unwrap_or(after_class.len());
            
            let name = &after_class[..name_end].trim();
            if !name.is_empty() && is_valid_identifier(name) {
                return Some(name.to_string());
            }
        }
        
        None
    }

    /// Analyze identifiers with a specific rule
    fn analyze_identifiers_with_rule(
        &self,
        identifiers: &[String],
        rule: &HygieneRule,
        detector: &mut PatternDetector,
    ) -> Vec<HygieneViolation> {
        let mut violations = Vec::new();
        
        for identifier in identifiers {
            let mut detected_violations = detector.scan_identifier(identifier);
            
            // Update violations with rule-specific information
            for violation in &mut detected_violations {
                violation.rule_name = rule.name.clone();
                violation.severity = self.rules.effective_severity(rule);
                
                // Add file location if available
                if let Some(file_path) = &self.context.file_path {
                    violation.location = format!("{}:{}", file_path, identifier);
                }
            }
            
            violations.extend(detected_violations);
        }
        
        violations
    }
}

/// Check if a string is a valid identifier
fn is_valid_identifier(s: &str) -> bool {
    !s.is_empty() 
        && s.chars().next().unwrap().is_alphabetic()
        && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analysis_context() {
        let context = AnalysisContext::new(Language::Rust)
            .with_file_path("src/main.rs".to_string())
            .with_metadata("project".to_string(), "test".to_string());

        assert_eq!(context.language, Language::Rust);
        assert_eq!(context.file_path, Some("src/main.rs".to_string()));
        assert_eq!(context.metadata.get("project"), Some(&"test".to_string()));
    }

    #[test]
    fn test_analyzer_creation() {
        let analyzer = HygieneAnalyzer::new(Language::Rust);
        assert_eq!(analyzer.context.language, Language::Rust);
        assert!(!analyzer.rules.is_empty());
    }

    #[test]
    fn test_rust_function_extraction() {
        let analyzer = HygieneAnalyzer::new(Language::Rust);
        
        assert_eq!(
            analyzer.extract_rust_function_name("fn test_function_new() {"),
            Some("test_function_new".to_string())
        );
        
        assert_eq!(
            analyzer.extract_rust_function_name("  pub fn debug_helper(x: i32) -> i32 {"),
            Some("debug_helper".to_string())
        );
        
        assert_eq!(
            analyzer.extract_rust_function_name("let x = 5;"),
            None
        );
    }

    #[test]
    fn test_rust_struct_extraction() {
        let analyzer = HygieneAnalyzer::new(Language::Rust);
        
        assert_eq!(
            analyzer.extract_rust_struct_name("struct MyStruct_new {"),
            Some("MyStruct_new".to_string())
        );
        
        assert_eq!(
            analyzer.extract_rust_struct_name("  pub struct Helper {"),
            Some("Helper".to_string())
        );
        
        assert_eq!(
            analyzer.extract_rust_struct_name("let x = 5;"),
            None
        );
    }

    #[test]
    fn test_js_function_extraction() {
        let analyzer = HygieneAnalyzer::new(Language::JavaScript);
        
        assert_eq!(
            analyzer.extract_js_function_name("function test_function_new() {"),
            Some("test_function_new".to_string())
        );
        
        assert_eq!(
            analyzer.extract_js_function_name("const debug_helper = () => {"),
            Some("debug_helper".to_string())
        );
        
        assert_eq!(
            analyzer.extract_js_function_name("const temp_func = function() {"),
            Some("temp_func".to_string())
        );
        
        assert_eq!(
            analyzer.extract_js_function_name("let x = 5;"),
            None
        );
    }

    #[test]
    fn test_identifier_validation() {
        assert!(is_valid_identifier("validName"));
        assert!(is_valid_identifier("valid_name"));
        assert!(is_valid_identifier("valid123"));
        
        assert!(!is_valid_identifier(""));
        assert!(!is_valid_identifier("123invalid"));
        assert!(!is_valid_identifier("invalid-name"));
    }

    #[test]
    fn test_simple_code_analysis() {
        let analyzer = HygieneAnalyzer::new(Language::Rust);
        
        let code = r#"
            fn clean_function() {}
            fn bad_function_new() {}
            fn debug_helper() {}
            struct MyStruct {}
            struct TempStruct_temp {}
        "#;

        let violations = analyzer.analyze_code(code).unwrap();
        
        // Should find violations for function and struct names
        assert!(!violations.is_empty());
        
        // Check that specific violations are found
        let violation_messages: Vec<String> = violations.iter()
            .map(|v| v.message.clone())
            .collect();
        
        let has_new_suffix = violation_messages.iter()
            .any(|msg| msg.contains("bad_function_new") && msg.contains("_new"));
        let has_debug_prefix = violation_messages.iter()
            .any(|msg| msg.contains("debug_helper") && msg.contains("debug_"));
        let has_temp_suffix = violation_messages.iter()
            .any(|msg| msg.contains("TempStruct_temp") && msg.contains("_temp"));
        
        assert!(has_new_suffix, "Should detect _new suffix violation");
        assert!(has_debug_prefix, "Should detect debug_ prefix violation");  
        assert!(has_temp_suffix, "Should detect _temp suffix violation");
    }

    #[test]
    fn test_custom_rules() {
        let custom_rules = HygieneRules::new()
            .add_forbidden_suffix("_custom")
            .add_forbidden_prefix("custom_");

        let analyzer = HygieneAnalyzer::new(Language::Rust)
            .with_rules(custom_rules);

        let code = r#"
            fn custom_function() {}
            fn function_custom() {}
        "#;

        let violations = analyzer.analyze_code(code).unwrap();
        assert_eq!(violations.len(), 2);
    }
}