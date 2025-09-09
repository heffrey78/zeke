//! Simple example analyzer for demonstration purposes
//!
//! This analyzer provides a minimal working example of the pluggable analyzer interface.

use crate::analyzer_interface::{
    Analyzer, AnalyzerId, AnalysisResult, AnalyzerContext,
    AnalyzerCapabilities, AnalyzerConfig, Violation, ViolationSeverity
};
use zeke_ast::parser::{AstNode, SourceLocation};
use crate::Result;
use zeke_ast::language::Language;
use std::collections::HashSet;

/// Simple demonstration analyzer
///
/// This analyzer checks for basic naming patterns and serves as a template
/// for creating more complex analyzers.
#[derive(Debug)]
pub struct SimpleAnalyzer {
    /// Unique analyzer ID
    analyzer_id: AnalyzerId,
    /// Analyzer configuration
    config: AnalyzerConfig,
    /// Languages this analyzer supports
    supported_languages: HashSet<Language>,
}

impl SimpleAnalyzer {
    /// Create a new simple analyzer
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

    /// Check for simple naming violations
    fn check_naming(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        // Simple check: flag functions with "bad" in the name
        for (line_num, line) in context.source_code.lines().enumerate() {
            if line.contains("bad_") || line.contains("_bad") {
                let mut violation = Violation::new(
                    ViolationSeverity::Warning,
                    "Function name contains 'bad' which may indicate poor naming".to_string(),
                    "naming_convention".to_string(),
                );
                violation.suggestion = Some("Consider using a more descriptive name".to_string());
                violation.details = Some(format!("Line {}: {}", line_num + 1, line.trim()));
                violations.push(violation);
            }
        }

        violations
    }
}

impl Default for SimpleAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer for SimpleAnalyzer {
    fn id(&self) -> &AnalyzerId {
        &self.analyzer_id
    }

    fn name(&self) -> &str {
        "Simple Analyzer"
    }

    fn description(&self) -> &str {
        "A simple example analyzer for demonstration purposes"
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
            categories: vec!["example".to_string(), "naming".to_string()],
            config_schema: None,
        }
    }

    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
        self.config = config.clone();
        tracing::info!("Simple analyzer initialized");
        Ok(())
    }

    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
        let start_time = std::time::Instant::now();
        
        // Check if this analyzer supports the language
        if !self.supported_languages.contains(&context.language) {
            return Ok(AnalysisResult::new(self.id().clone()));
        }

        let violations = self.check_naming(context);
        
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
        tracing::info!("Simple analyzer shutting down");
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
    fn test_simple_analyzer_creation() {
        let analyzer = SimpleAnalyzer::new();
        assert_eq!(analyzer.name(), "Simple Analyzer");
        assert_eq!(analyzer.version(), "1.0.0");
    }

    #[test]
    fn test_language_support() {
        let analyzer = SimpleAnalyzer::new();
        
        assert!(analyzer.supports_language(&Language::Rust));
        assert!(analyzer.supports_language(&Language::TypeScript));
        assert!(analyzer.supports_language(&Language::JavaScript));
        assert!(analyzer.supports_language(&Language::Python));
    }

    #[test]
    fn test_analyzer_analysis() {
        let mut analyzer = SimpleAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();
        
        // Create a simple AST node for testing
        let location = SourceLocation::new(1, 1, 0, 0);
        let ast_root = AstNode::new("root".to_string(), "root".to_string(), location);
        let context = AnalyzerContext::new(
            ast_root,
            "fn bad_function() { }".to_string(),
            Language::Rust,
        ).with_file_path("test.rs".to_string());
        
        let result = analyzer.analyze(&context).unwrap();
        assert_eq!(result.analyzer_id, *analyzer.id());
        
        // Should find a naming violation
        assert!(!result.violations.is_empty());
        let violation = &result.violations[0];
        assert!(violation.message.contains("bad"));
    }
}