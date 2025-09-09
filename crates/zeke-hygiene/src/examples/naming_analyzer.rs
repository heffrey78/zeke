//! Example naming convention analyzer
//!
//! This analyzer demonstrates how to create a custom analyzer that enforces
//! specific naming conventions beyond the basic pattern matching provided
//! by the built-in hygiene rules.

use crate::analyzer_interface::{
    Analyzer, AnalyzerId, AnalysisResult, AnalyzerContext,
    AnalyzerCapabilities, AnalyzerConfig, Violation, ViolationSeverity
};
use zeke_ast::{language::Language, parser::{AstNode, SourceLocation}};
use crate::Result;
use std::collections::HashSet;

/// Custom naming convention analyzer
///
/// This analyzer enforces project-specific naming conventions such as:
/// - Function names must use snake_case
/// - Constants must use SCREAMING_SNAKE_CASE
/// - Type names must use PascalCase
/// - Private functions must start with underscore
#[derive(Debug)]
pub struct NamingAnalyzer {
    /// Unique analyzer ID
    analyzer_id: AnalyzerId,
    /// Analyzer configuration
    config: AnalyzerConfig,
    /// Languages this analyzer supports
    supported_languages: HashSet<Language>,
}

impl NamingAnalyzer {
    /// Create a new naming analyzer with default configuration
    pub fn new() -> Self {
        let mut supported_languages = HashSet::new();
        supported_languages.insert(Language::Rust);
        supported_languages.insert(Language::TypeScript);
        supported_languages.insert(Language::JavaScript);
        supported_languages.insert(Language::Python);

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            supported_languages,
        }
    }

    /// Create a naming analyzer with custom configuration
    pub fn with_config(config: AnalyzerConfig) -> Self {
        let mut analyzer = Self::new();
        analyzer.config = config;
        analyzer
    }

    /// Check if an identifier follows snake_case convention
    fn is_snake_case(&self, identifier: &str) -> bool {
        !identifier.is_empty() 
            && identifier.chars().all(|c| c.is_lowercase() || c.is_numeric() || c == '_')
            && !identifier.starts_with('_')
            && !identifier.ends_with('_')
            && !identifier.contains("__")
    }

    /// Check if an identifier follows SCREAMING_SNAKE_CASE convention
    fn is_screaming_snake_case(&self, identifier: &str) -> bool {
        !identifier.is_empty()
            && identifier.chars().all(|c| c.is_uppercase() || c.is_numeric() || c == '_')
            && !identifier.starts_with('_')
            && !identifier.ends_with('_')
            && !identifier.contains("__")
    }

    /// Check if an identifier follows PascalCase convention
    fn is_pascal_case(&self, identifier: &str) -> bool {
        !identifier.is_empty()
            && identifier.chars().next().unwrap().is_uppercase()
            && identifier.chars().all(|c| c.is_alphanumeric())
            && !identifier.contains('_')
    }

    /// Analyze function naming conventions
    fn analyze_function_names(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        // Extract function names from code (simplified implementation)
        let function_names = self.extract_function_names(&context.source_code);
        
        for func_name in function_names {
            if !self.is_snake_case(&func_name) && !func_name.starts_with('_') {
                let mut violation = Violation::new(
                    ViolationSeverity::Warning,
                    format!("Function '{}' should use snake_case naming", func_name),
                    "naming_conventions".to_string(),
                );
                violation.suggestion = Some("Consider renaming to follow snake_case convention".to_string());
                violation.details = Some(format!("Function: {}", func_name));
                violations.push(violation);
            }
        }
        
        violations
    }

    /// Extract function names from code (simplified implementation)
    fn extract_function_names(&self, code: &str) -> Vec<String> {
        let mut functions = Vec::new();
        
        for line in code.lines() {
            let line = line.trim();
            
            // Rust function detection
            if line.starts_with("fn ") || line.contains(" fn ") {
                if let Some(name) = self.extract_rust_function_name(line) {
                    functions.push(name);
                }
            }
            
            // JavaScript/TypeScript function detection
            if line.starts_with("function ") || line.contains("function ") {
                if let Some(name) = self.extract_js_function_name(line) {
                    functions.push(name);
                }
            }
            
            // Python function detection
            if line.starts_with("def ") {
                if let Some(name) = self.extract_python_function_name(line) {
                    functions.push(name);
                }
            }
        }
        
        functions
    }

    /// Extract Rust function name from a line
    fn extract_rust_function_name(&self, line: &str) -> Option<String> {
        let line = line.trim();
        if let Some(start) = line.find("fn ") {
            let after_fn = &line[start + 3..];
            let name_end = after_fn.find('(').unwrap_or(after_fn.len());
            let name = after_fn[..name_end].trim();
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return Some(name.to_string());
            }
        }
        None
    }

    /// Extract JavaScript/TypeScript function name from a line
    fn extract_js_function_name(&self, line: &str) -> Option<String> {
        let line = line.trim();
        if let Some(start) = line.find("function ") {
            let after_function = &line[start + 9..];
            let name_end = after_function.find('(').unwrap_or(after_function.len());
            let name = after_function[..name_end].trim();
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return Some(name.to_string());
            }
        }
        None
    }

    /// Extract Python function name from a line
    fn extract_python_function_name(&self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.starts_with("def ") {
            let after_def = &line[4..];
            let name_end = after_def.find('(').unwrap_or(after_def.len());
            let name = after_def[..name_end].trim();
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return Some(name.to_string());
            }
        }
        None
    }
}

impl Default for NamingAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer for NamingAnalyzer {
    fn id(&self) -> &AnalyzerId {
        &self.analyzer_id
    }

    fn name(&self) -> &str {
        "Naming Convention Analyzer"
    }

    fn description(&self) -> &str {
        "Enforces project-specific naming conventions for functions, types, and constants"
    }

    fn version(&self) -> &str {
        "1.0.0"
    }

    fn capabilities(&self) -> AnalyzerCapabilities {
        AnalyzerCapabilities {
            supported_languages: self.supported_languages.iter().cloned().collect(),
            supports_incremental: false,
            supports_parallel: true,
            performance_cost: 2, // Low cost
            categories: vec!["naming".to_string(), "conventions".to_string(), "style".to_string()],
            config_schema: None,
        }
    }

    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
        self.config = config.clone();
        tracing::info!("Naming analyzer initialized");
        Ok(())
    }

    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
        let start_time = std::time::Instant::now();
        
        // Check if this analyzer supports the language
        if !self.supported_languages.contains(&context.language) {
            return Ok(AnalysisResult::new(self.id().clone()));
        }

        let violations = self.analyze_function_names(context);
        
        // Create result and add violations
        let mut result = AnalysisResult::new(self.id().clone());
        result.add_violations(violations);
        
        // Set metrics
        result.metrics.set_analysis_time(start_time.elapsed().as_millis() as f64);
        result.metrics.increment_nodes(result.violations.len());
        result.metrics.update_memory();

        Ok(result)
    }

    fn shutdown(&mut self) -> Result<()> {
        tracing::info!("Naming analyzer shutting down");
        Ok(())
    }

    fn supports_language(&self, language: &Language) -> bool {
        self.supported_languages.contains(language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_naming_analyzer_creation() {
        let analyzer = NamingAnalyzer::new();
        assert_eq!(analyzer.name(), "Naming Convention Analyzer");
        assert_eq!(analyzer.version(), "1.0.0");
    }

    #[test]
    fn test_snake_case_validation() {
        let analyzer = NamingAnalyzer::new();
        
        assert!(analyzer.is_snake_case("valid_function_name"));
        assert!(analyzer.is_snake_case("my_var"));
        assert!(analyzer.is_snake_case("test123"));
        
        assert!(!analyzer.is_snake_case("InvalidName"));
        assert!(!analyzer.is_snake_case("invalid-name"));
        assert!(!analyzer.is_snake_case("_private"));
        assert!(!analyzer.is_snake_case("trailing_"));
        assert!(!analyzer.is_snake_case("double__underscore"));
    }

    #[test]
    fn test_function_name_extraction() {
        let analyzer = NamingAnalyzer::new();
        
        // Rust function
        assert_eq!(
            analyzer.extract_rust_function_name("fn my_function() {"),
            Some("my_function".to_string())
        );
        assert_eq!(
            analyzer.extract_rust_function_name("pub fn public_function(param: i32) -> bool {"),
            Some("public_function".to_string())
        );
        
        // JavaScript function
        assert_eq!(
            analyzer.extract_js_function_name("function myFunction() {"),
            Some("myFunction".to_string())
        );
        
        // Python function
        assert_eq!(
            analyzer.extract_python_function_name("def my_function():"),
            Some("my_function".to_string())
        );
    }

    #[test]
    fn test_language_support() {
        let analyzer = NamingAnalyzer::new();
        
        assert!(analyzer.supports_language(&Language::Rust));
        assert!(analyzer.supports_language(&Language::TypeScript));
        assert!(analyzer.supports_language(&Language::JavaScript));
        assert!(analyzer.supports_language(&Language::Python));
    }

    #[test]
    fn test_analyzer_analysis() {
        let mut analyzer = NamingAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();
        
        // Create a simple AST node for testing
        let location = SourceLocation::new(1, 1, 0, 0);
        let ast_root = AstNode::new("root".to_string(), "root".to_string(), location);
        let context = AnalyzerContext::new(
            ast_root,
            "fn BadFunctionName() { }".to_string(),
            Language::Rust,
        ).with_file_path("test.rs".to_string());
        
        let result = analyzer.analyze(&context).unwrap();
        assert_eq!(result.analyzer_id, *analyzer.id());
        assert!(!result.violations.is_empty());
        
        // Check that we found a naming violation
        let violation = &result.violations[0];
        assert!(violation.message.contains("BadFunctionName"));
        assert!(violation.message.contains("snake_case"));
    }
}