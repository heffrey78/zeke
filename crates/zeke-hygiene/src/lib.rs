//! # Zeke Hygiene Engine
//!
//! Automated code hygiene enforcement with pattern detection and anti-pattern prevention.
//!
//! This crate provides comprehensive hygiene rule enforcement for Zeke projects,
//! detecting forbidden patterns, debug artifacts, and maintaining code quality standards.
//!
//! # Quick Start
//!
//! ```rust
//! use zeke_hygiene::{check_hygiene, HygieneRules};
//!
//! // Basic hygiene check
//! let rules = HygieneRules::default();
//! let result = check_hygiene("my_function_new")
//!     .with_rules(&rules)
//!     .validate();
//!
//! assert!(result.is_err()); // Contains forbidden suffix "_new"
//! ```
//!
//! # Pattern Detection
//!
//! ```rust
//! use zeke_hygiene::{PatternDetector, ForbiddenPattern};
//!
//! let mut detector = PatternDetector::new()
//!     .add_pattern(ForbiddenPattern::suffix("_new"))
//!     .add_pattern(ForbiddenPattern::prefix("debug_"));
//!
//! let violations = detector.scan_identifier("debug_my_function_new");
//! assert_eq!(violations.len(), 2); // Both prefix and suffix violations
//! ```
//!
//! # AST Integration
//!
//! ```rust
//! use zeke_hygiene::{HygieneAnalyzer, Language};
//!
//! let analyzer = HygieneAnalyzer::new(Language::Rust);
//! let code = r#"
//!     fn my_function_temp() {
//!         // This will be flagged as forbidden suffix
//!     }
//! "#;
//!
//! let violations = analyzer.analyze_code(code).unwrap();
//! assert!(!violations.is_empty());
//! ```

pub mod patterns;
pub mod rules;
pub mod analyzer;
pub mod analyzer_interface;
pub mod analyzer_validator;
pub mod detector;
pub mod violations;
pub mod config;
pub mod config_manager;
pub mod examples;
pub mod naming;
pub mod ast_analysis;
pub mod pattern_detection;

// Re-export core Zeke types
pub use zeke_core::{Error, Result, ResultExt};
pub use zeke_ast::{language::Language, parser::Parser};

// Re-export main types
pub use patterns::{ForbiddenPattern, PatternType, PatternMatch as PatternDetection};
pub use rules::{HygieneRules, HygieneRule};
pub use violations::RuleSeverity;
pub use analyzer::{HygieneAnalyzer, AnalysisContext};
pub use analyzer_interface::{
    Analyzer, AnalyzerRegistry, AnalysisResult,
    AnalyzerContext, AnalyzerConfig, AnalyzerCapabilities, AnalyzerId, ViolationSeverity,
    Violation, AnalysisMetrics, RegistryStats,
};
pub use examples::{
    SimpleAnalyzer, NamingAnalyzer, ComplexityAnalyzer, SecurityAnalyzer,
    ComplexityThresholds, SecurityPatterns
};
pub use naming::{
    ForbiddenSuffixAnalyzer, ForbiddenSuffixConfig,
    DebugPrefixAnalyzer, DebugPrefixConfig,
    ConventionAnalyzer, NamingConvention, ConventionConfig,
};
pub use analyzer_validator::{AnalyzerValidator, AnalyzerValidationBuilder, validate_with_analyzers};
pub use detector::{PatternDetector, DetectionResult};
pub use violations::{HygieneViolation, ViolationReport, ViolationFormatter};
pub use config::{
    HygieneConfig, GlobalHygieneSettings, RuleConfig, PatternConfig,
    LanguageConfig, OverrideConfig, FileConfig, RuleOverride,
};
pub use config_manager::{HygieneConfigManager, ConfigSnapshot};
pub use ast_analysis::{
    AstAnalysisEngine, AstAnalysisEngineFactory, AstQuery, QueryResult, QueryMetrics,
    DependencyGraph, DependencyReference, NodeContext, AstCache,
};
pub use pattern_detection::{
    PatternDetectionEngine, PatternDetectionEngineFactory, PatternDetectionConfig,
    StructuralPattern, PatternMatch, PatternDetectionResult, PatternAnalysisMetrics,
    ComplexityMetrics,
};

/// Convenience function to start hygiene checking
///
/// Creates a new hygiene check chain for the given identifier or code,
/// following the same fluent API pattern as the validation framework.
///
/// # Examples
///
/// ```rust
/// use zeke_hygiene::check_hygiene;
///
/// // Check an identifier for forbidden patterns
/// let result = check_hygiene("my_function_new")
///     .validate();
///
/// assert!(result.is_err()); // Contains forbidden suffix
/// ```
///
/// ```rust
/// use zeke_hygiene::{check_hygiene, HygieneRules};
///
/// // Check with custom rules
/// let rules = HygieneRules::new()
///     .add_forbidden_suffix("_temp")
///     .add_forbidden_prefix("test_");
///
/// let result = check_hygiene("test_my_function")
///     .with_rules(&rules)
///     .validate();
///
/// assert!(result.is_err()); // Contains forbidden prefix
/// ```
pub fn check_hygiene(target: impl Into<String>) -> HygieneCheck {
    HygieneCheck::new(target.into())
}

/// Fluent API for hygiene checking
///
/// Similar to the validation framework's ValidationChain,
/// this provides a chainable interface for applying hygiene rules.
pub struct HygieneCheck {
    target: String,
    rules: Option<HygieneRules>,
    context: Option<AnalysisContext>,
}

impl HygieneCheck {
    /// Create a new hygiene check
    pub fn new(target: String) -> Self {
        Self {
            target,
            rules: None,
            context: None,
        }
    }

    /// Apply custom hygiene rules
    pub fn with_rules(mut self, rules: &HygieneRules) -> Self {
        self.rules = Some(rules.clone());
        self
    }

    /// Add analysis context (for AST-based checking)
    pub fn with_context(mut self, context: AnalysisContext) -> Self {
        self.context = Some(context);
        self
    }

    /// Perform the hygiene validation
    pub fn validate(self) -> Result<()> {
        let rules = self.rules.unwrap_or_default();
        let mut detector = PatternDetector::from_rules(&rules);

        // If we have context, do AST-based analysis
        if let Some(context) = self.context {
            let analyzer = HygieneAnalyzer::with_context(context);
            let violations = analyzer.analyze_code(&self.target)?;
            
            if violations.is_empty() {
                Ok(())
            } else {
                Err(Error::HygieneViolation {
                    rule: "pattern_detection".to_string(),
                    details: format!("Found {} hygiene violations", violations.len()),
                    severity: violations.iter()
                        .map(|v| v.severity().to_string())
                        .max()
                        .unwrap_or("warning".to_string()),
                    violations: Some(format!("{} violations detected", violations.len())),
                })
            }
        } else {
            // Simple identifier-based checking
            let violations = detector.scan_identifier(&self.target);
            
            if violations.is_empty() {
                Ok(())
            } else {
                Err(Error::HygieneViolation {
                    rule: "identifier_patterns".to_string(), 
                    details: format!("Identifier '{}' contains forbidden patterns", self.target),
                    severity: violations.iter()
                        .map(|v| v.severity().to_string())
                        .max()
                        .unwrap_or("warning".to_string()),
                    violations: Some(format!("{} violations detected", violations.len())),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_hygiene_basic() {
        let result = check_hygiene("my_function_new").validate();
        assert!(result.is_err(), "Should detect forbidden suffix '_new'");
        
        if let Err(Error::HygieneViolation { rule: _, details, .. }) = result {
            assert!(details.contains("forbidden patterns"));
            assert!(details.contains("my_function_new"));
        } else {
            panic!("Expected HygieneViolation error");
        }
    }

    #[test] 
    fn test_check_hygiene_clean() {
        let result = check_hygiene("clean_function_name").validate();
        assert!(result.is_ok(), "Should not detect any violations");
    }

    #[test]
    fn test_check_hygiene_with_custom_rules() {
        let custom_rules = HygieneRules::new()
            .add_forbidden_suffix("_custom");
            
        let result = check_hygiene("my_function_custom")
            .with_rules(&custom_rules)
            .validate();
            
        assert!(result.is_err(), "Should detect custom forbidden suffix");
    }
}