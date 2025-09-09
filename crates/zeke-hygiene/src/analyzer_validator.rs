//! Integration bridge between the analyzer interface and validation framework
//!
//! This module provides seamless integration between the pluggable analyzer
//! interface and Zeke's existing validation framework patterns.

use crate::{Result, Error};
use crate::analyzer_interface::{
    AnalyzerRegistry, AnalyzerContext, ViolationSeverity
};
use zeke_ast::{AstNode, language::Language};
use std::sync::{Arc, RwLock};

/// Validator that integrates with the analyzer registry
/// 
/// This validator bridges the gap between the pluggable analyzer system
/// and the existing validation framework, allowing analyzers to be used
/// seamlessly in validation chains.
#[derive(Debug, Clone)]
pub struct AnalyzerValidator {
    /// Shared reference to the analyzer registry
    registry: Arc<RwLock<AnalyzerRegistry>>,
    /// Language to analyze
    language: Language,
    /// Whether to include info-level violations
    include_info: bool,
    /// Whether to include warning-level violations as errors
    warnings_as_errors: bool,
}

impl AnalyzerValidator {
    /// Create a new analyzer validator
    pub fn new(registry: Arc<RwLock<AnalyzerRegistry>>, language: Language) -> Self {
        Self {
            registry,
            language,
            include_info: false,
            warnings_as_errors: false,
        }
    }

    /// Include info-level violations in results
    pub fn include_info(mut self) -> Self {
        self.include_info = true;
        self
    }

    /// Treat warnings as errors
    pub fn warnings_as_errors(mut self) -> Self {
        self.warnings_as_errors = true;
        self
    }

    /// Validate code using all applicable analyzers
    pub fn validate_code(
        &self,
        ast_root: AstNode,
        source_code: &str,
        file_path: Option<&str>,
    ) -> Result<()> {
        let registry = self.registry.read().map_err(|e| {
            Error::System {
                message: format!("Failed to acquire registry lock: {}", e),
            }
        })?;

        // Create analyzer context
        let mut context = AnalyzerContext::new(ast_root, source_code.to_string(), self.language.clone());
        if let Some(path) = file_path {
            context.file_path = Some(path.to_string());
        }

        // Run all applicable analyzers
        let results = registry.analyze_all(&context)?;
        
        // Process results and check for violations
        let mut error_messages = Vec::new();
        let mut has_critical_errors = false;

        for result in results {
            // Process violations
            for violation in result.violations {
                // Skip info violations if not included
                if !self.include_info && violation.severity == ViolationSeverity::Info {
                    continue;
                }

                // Convert severity
                let is_error = match violation.severity {
                    ViolationSeverity::Info => false,
                    ViolationSeverity::Warning => self.warnings_as_errors,
                    ViolationSeverity::Error | ViolationSeverity::Critical => true,
                };

                if is_error {
                    has_critical_errors = true;
                    let location = violation.location
                        .as_ref()
                        .map(|loc| format!("{}:{}", loc.line, loc.column))
                        .unwrap_or_else(|| "unknown".to_string());
                    
                    error_messages.push(format!(
                        "{} at {}: {}",
                        violation.rule_name,
                        location,
                        violation.message
                    ));
                }
            }
        }

        if has_critical_errors {
            Err(Error::HygieneViolation {
                rule: "analyzer_validation".to_string(),
                details: format!("{} violations found", error_messages.len()),
                severity: "error".to_string(),
                violations: Some(error_messages.join("; ")),
            })
        } else {
            Ok(())
        }
    }
}

/// Builder for creating analyzer validation chains
/// 
/// This provides a fluent interface for setting up validation chains
/// that use the analyzer registry.
pub struct AnalyzerValidationBuilder {
    registry: Arc<RwLock<AnalyzerRegistry>>,
    language: Option<Language>,
    include_info: bool,
    warnings_as_errors: bool,
}

impl AnalyzerValidationBuilder {
    /// Create a new builder
    pub fn new(registry: Arc<RwLock<AnalyzerRegistry>>) -> Self {
        Self {
            registry,
            language: None,
            include_info: false,
            warnings_as_errors: false,
        }
    }

    /// Set the language to analyze
    pub fn for_language(mut self, language: Language) -> Self {
        self.language = Some(language);
        self
    }

    /// Include info-level violations
    pub fn include_info(mut self) -> Self {
        self.include_info = true;
        self
    }

    /// Treat warnings as errors
    pub fn warnings_as_errors(mut self) -> Self {
        self.warnings_as_errors = true;
        self
    }

    /// Build and validate input immediately
    pub fn validate(self, ast_root: AstNode, source_code: String) -> Result<()> {
        let language = self.language.ok_or_else(|| {
            Error::System {
                message: "Language must be specified".to_string(),
            }
        })?;

        let mut validator = AnalyzerValidator::new(self.registry, language);
        
        if self.include_info {
            validator = validator.include_info();
        }
        
        if self.warnings_as_errors {
            validator = validator.warnings_as_errors();
        }

        validator.validate_code(ast_root, &source_code, None)
    }

    /// Build and validate input with file path
    pub fn validate_file(self, ast_root: AstNode, source_code: String, file_path: &str) -> Result<()> {
        let language = self.language.ok_or_else(|| {
            Error::System {
                message: "Language must be specified".to_string(),
            }
        })?;

        let mut validator = AnalyzerValidator::new(self.registry, language);
        
        if self.include_info {
            validator = validator.include_info();
        }
        
        if self.warnings_as_errors {
            validator = validator.warnings_as_errors();
        }

        validator.validate_code(ast_root, &source_code, Some(file_path))
    }
}

/// Convenience function to create an analyzer validation builder
pub fn validate_with_analyzers(registry: Arc<RwLock<AnalyzerRegistry>>) -> AnalyzerValidationBuilder {
    AnalyzerValidationBuilder::new(registry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer_interface::{Analyzer, AnalyzerId, AnalyzerCapabilities, AnalyzerConfig, Violation, AnalysisResult};
    use zeke_ast::SourceLocation;

    #[derive(Debug)]
    struct TestAnalyzer {
        id: AnalyzerId,
        should_fail: bool,
    }

    impl TestAnalyzer {
        fn new(should_fail: bool) -> Self {
            Self {
                id: AnalyzerId::new(),
                should_fail,
            }
        }
    }

    impl Analyzer for TestAnalyzer {
        fn id(&self) -> &AnalyzerId {
            &self.id
        }

        fn name(&self) -> &str {
            "TestAnalyzer"
        }

        fn version(&self) -> &str {
            "1.0.0"
        }

        fn description(&self) -> &str {
            "Test analyzer for validation integration"
        }

        fn initialize(&mut self, _config: &AnalyzerConfig) -> Result<()> {
            Ok(())
        }

        fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
            let mut result = AnalysisResult::new(self.id.clone());

            if self.should_fail && context.source_code.contains("error") {
                let violation = Violation::new(
                    ViolationSeverity::Error,
                    "Found 'error' in source code".to_string(),
                    "test_rule".to_string(),
                )
                .with_suggestion("Remove the word 'error'".to_string());

                result.add_violation(violation);
            }

            Ok(result)
        }

        fn supports_language(&self, language: &Language) -> bool {
            matches!(language, Language::Rust)
        }

        fn capabilities(&self) -> AnalyzerCapabilities {
            AnalyzerCapabilities {
                supported_languages: vec![Language::Rust],
                supports_incremental: true,
                supports_parallel: true,
                performance_cost: 1,
                categories: vec!["test".to_string()],
                config_schema: None,
            }
        }
    }

    #[test]
    fn test_analyzer_validator_success() {
        let registry = Arc::new(RwLock::new(AnalyzerRegistry::new()));
        
        // Register test analyzer
        {
            let mut reg = registry.write().unwrap();
            let analyzer = Box::new(TestAnalyzer::new(false));
            reg.register(analyzer).unwrap();
        }

        let validator = AnalyzerValidator::new(registry, Language::Rust);
        
        let ast_root = AstNode::new("source_file", "clean code", SourceLocation::point(0, 0, 0));
        let source_code = "clean code";
        
        let result = validator.validate_code(ast_root, source_code, None);
        assert!(result.is_ok());
    }

    #[test]
    fn test_analyzer_validator_failure() {
        let registry = Arc::new(RwLock::new(AnalyzerRegistry::new()));
        
        // Register test analyzer that will fail
        {
            let mut reg = registry.write().unwrap();
            let analyzer = Box::new(TestAnalyzer::new(true));
            reg.register(analyzer).unwrap();
        }

        let validator = AnalyzerValidator::new(registry, Language::Rust);
        
        let ast_root = AstNode::new("source_file", "error code", SourceLocation::point(0, 0, 0));
        let source_code = "error code";
        
        let result = validator.validate_code(ast_root, source_code, None);
        assert!(result.is_err());
        
        if let Err(Error::HygieneViolation { violations: Some(violations), .. }) = result {
            assert!(violations.contains("Found 'error'"));
        } else {
            panic!("Expected HygieneViolation with violations");
        }
    }

    #[test]
    fn test_validation_builder() {
        let registry = Arc::new(RwLock::new(AnalyzerRegistry::new()));
        
        // Register test analyzer
        {
            let mut reg = registry.write().unwrap();
            let analyzer = Box::new(TestAnalyzer::new(false));
            reg.register(analyzer).unwrap();
        }

        let ast_root = AstNode::new("source_file", "clean code", SourceLocation::point(0, 0, 0));
        let source_code = "clean code".to_string();

        let result = validate_with_analyzers(registry)
            .for_language(Language::Rust)
            .include_info()
            .validate(ast_root, source_code);

        assert!(result.is_ok());
    }

    #[test]
    fn test_warnings_as_errors() {
        let registry = Arc::new(RwLock::new(AnalyzerRegistry::new()));
        
        let validator = AnalyzerValidator::new(registry, Language::Rust)
            .warnings_as_errors();
        
        // Test that warnings_as_errors flag is set
        assert!(validator.warnings_as_errors);
    }
}