//! Example security-focused analyzer
//!
//! This analyzer demonstrates how to create analyzers that focus on
//! security concerns and potential vulnerabilities in code.

use crate::analyzer_interface::{
    Analyzer, AnalyzerId, AnalysisResult, AnalyzerContext,
    AnalyzerCapabilities, AnalyzerConfig, Violation, ViolationSeverity
};
use zeke_ast::{language::Language, parser::{AstNode, SourceLocation}};
use crate::Result;
use std::collections::HashSet;
use regex::Regex;

/// Security-focused patterns to detect
#[derive(Debug, Clone)]
pub struct SecurityPatterns {
    /// Patterns that might indicate hardcoded secrets
    pub secret_patterns: Vec<String>,
    /// Dangerous function calls to flag
    pub dangerous_functions: Vec<String>,
    /// SQL injection risk patterns
    pub sql_injection_patterns: Vec<String>,
}

impl Default for SecurityPatterns {
    fn default() -> Self {
        Self {
            secret_patterns: vec![
                r"(?i)(password|passwd|pwd)\s*[=:]\s*['\x22][^'\x22]{8,}['\x22]".to_string(),
                r"(?i)(api_?key|apikey)\s*[=:]\s*['\x22][^'\x22]{20,}['\x22]".to_string(),
                r"(?i)(secret|token)\s*[=:]\s*['\x22][^'\x22]{16,}['\x22]".to_string(),
                r"(?i)(private_?key|privatekey)\s*[=:]\s*['\x22][^'\x22]{32,}['\x22]".to_string(),
            ],
            dangerous_functions: vec![
                "eval".to_string(),
                "exec".to_string(),
                "system".to_string(),
                "shell_exec".to_string(),
                "passthru".to_string(),
                "unsafe".to_string(),
                "transmute".to_string(),
            ],
            sql_injection_patterns: vec![
                r#"['\x22].*\+.*['\x22]"#.to_string(), // String concatenation in SQL
                r#"format!\s*\(\s*['\x22].*SELECT.*['\x22]"#.to_string(), // Format macro with SELECT
            ],
        }
    }
}

/// Custom security analyzer
///
/// This analyzer detects potential security issues including:
/// - Hardcoded secrets (passwords, API keys, tokens)
/// - Dangerous function calls
/// - Potential SQL injection vulnerabilities
/// - Unsafe code patterns
#[derive(Debug)]
pub struct SecurityAnalyzer {
    /// Unique analyzer ID
    analyzer_id: AnalyzerId,
    /// Analyzer configuration
    config: AnalyzerConfig,
    /// Security patterns to check
    patterns: SecurityPatterns,
    /// Languages this analyzer supports
    supported_languages: HashSet<Language>,
    /// Compiled regex patterns for efficiency
    compiled_patterns: Option<Vec<Regex>>,
}

impl SecurityAnalyzer {
    /// Create a new security analyzer with default patterns
    pub fn new() -> Self {
        let mut supported_languages = HashSet::new();
        supported_languages.insert(Language::Rust);
        supported_languages.insert(Language::TypeScript);
        supported_languages.insert(Language::JavaScript);
        supported_languages.insert(Language::Python);

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            patterns: SecurityPatterns::default(),
            supported_languages,
            compiled_patterns: None,
        }
    }

    /// Create a security analyzer with custom patterns
    pub fn with_patterns(patterns: SecurityPatterns) -> Self {
        let mut analyzer = Self::new();
        analyzer.patterns = patterns;
        analyzer
    }

    /// Compile regex patterns for efficient matching
    fn compile_patterns(&mut self) -> Result<()> {
        let mut compiled = Vec::new();
        
        for pattern in &self.patterns.secret_patterns {
            match Regex::new(pattern) {
                Ok(regex) => compiled.push(regex),
                Err(e) => tracing::warn!("Invalid secret pattern '{}': {}", pattern, e),
            }
        }
        
        for pattern in &self.patterns.sql_injection_patterns {
            match Regex::new(pattern) {
                Ok(regex) => compiled.push(regex),
                Err(e) => tracing::warn!("Invalid SQL injection pattern '{}': {}", pattern, e),
            }
        }
        
        self.compiled_patterns = Some(compiled);
        Ok(())
    }

    /// Check for hardcoded secrets in code
    fn check_hardcoded_secrets(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        for (line_num, line) in context.source_code.lines().enumerate() {
            // Simple pattern matching for common secret patterns
            if line.contains("password") && (line.contains("=") || line.contains(":")) {
                let mut violation = Violation::new(
                    ViolationSeverity::Warning,
                    "Potential hardcoded password detected".to_string(),
                    "security_hardcoded_secret".to_string(),
                );
                violation.suggestion = Some("Move sensitive values to environment variables".to_string());
                violation.details = Some(format!("Line {}: {}", line_num + 1, line.trim()));
                violations.push(violation);
            }
            if line.contains("api_key") && (line.contains("=") || line.contains(":")) {
                let mut violation = Violation::new(
                    ViolationSeverity::Warning,
                    "Potential hardcoded API key detected".to_string(),
                    "security_hardcoded_secret".to_string(),
                );
                violation.suggestion = Some("Move API keys to secure configuration".to_string());
                violation.details = Some(format!("Line {}: {}", line_num + 1, line.trim()));
                violations.push(violation);
            }
        }
        
        violations
    }

    /// Check for dangerous function calls
    fn check_dangerous_functions(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        for (line_num, line) in context.source_code.lines().enumerate() {
            for dangerous_func in &self.patterns.dangerous_functions {
                if line.contains(dangerous_func) && line.contains("(") {
                    let mut violation = Violation::new(
                        ViolationSeverity::Warning,
                        format!("Dangerous function call '{}' detected", dangerous_func),
                        "security_dangerous_function".to_string(),
                    );
                    violation.suggestion = Some("Review this function call for security implications".to_string());
                    violation.details = Some(format!("Line {}: {}", line_num + 1, line.trim()));
                    violations.push(violation);
                }
            }
        }
        
        violations
    }

    /// Check for potential SQL injection vulnerabilities
    fn check_sql_injection(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        for (line_num, line) in context.source_code.lines().enumerate() {
            // Look for SQL keywords with string concatenation
            let sql_keywords = ["SELECT", "INSERT", "UPDATE", "DELETE", "DROP", "CREATE"];
            
            for keyword in &sql_keywords {
                if line.to_uppercase().contains(keyword) && 
                   (line.contains(" + ") || line.contains("format!") || line.contains("{}")) {
                    let mut violation = Violation::new(
                        ViolationSeverity::Warning,
                        format!("Potential SQL injection vulnerability in {} statement", keyword),
                        "security_sql_injection".to_string(),
                    );
                    violation.suggestion = Some("Use parameterized queries instead of string concatenation".to_string());
                    violation.details = Some(format!("Line {}: {}", line_num + 1, line.trim()));
                    violations.push(violation);
                }
            }
        }
        
        violations
    }

    /// Check for unsafe code blocks (Rust-specific)
    fn check_unsafe_code(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        if context.language != Language::Rust {
            return violations;
        }
        
        for (line_num, line) in context.source_code.lines().enumerate() {
            if line.trim().starts_with("unsafe") && line.contains('{') {
                let mut violation = Violation::new(
                    ViolationSeverity::Info,
                    "Unsafe code block detected".to_string(),
                    "security_unsafe_block".to_string(),
                );
                violation.suggestion = Some("Ensure this unsafe code is properly reviewed and documented".to_string());
                violation.details = Some(format!("Line {}: {}", line_num + 1, line.trim()));
                violations.push(violation);
            }
        }
        
        violations
    }

    /// Mask sensitive data in violation messages
    fn mask_secret(&self, secret: &str) -> String {
        let len = secret.len();
        if len <= 8 {
            "*".repeat(len)
        } else {
            format!("{}***{}", &secret[..2], &secret[len-2..])
        }
    }
}

impl Default for SecurityAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer for SecurityAnalyzer {
    fn id(&self) -> &AnalyzerId {
        &self.analyzer_id
    }

    fn name(&self) -> &str {
        "Security Analyzer"
    }

    fn description(&self) -> &str {
        "Detects potential security vulnerabilities including hardcoded secrets, dangerous functions, and unsafe patterns"
    }

    fn version(&self) -> &str {
        "1.0.0"
    }

    fn capabilities(&self) -> AnalyzerCapabilities {
        AnalyzerCapabilities {
            supported_languages: self.supported_languages.iter().cloned().collect(),
            supports_incremental: false,
            supports_parallel: true,
            performance_cost: 2, // Low to medium cost
            categories: vec!["security".to_string(), "vulnerability".to_string(), "safety".to_string()],
            config_schema: None,
        }
    }

    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
        self.config = config.clone();
        self.compile_patterns()?;
        tracing::info!("Security analyzer initialized with {} secret patterns", 
                      self.patterns.secret_patterns.len());
        Ok(())
    }

    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
        let start_time = std::time::Instant::now();

        // Check if this analyzer supports the language
        if !self.supported_languages.contains(&context.language) {
            return Ok(AnalysisResult::new(self.id().clone()));
        }

        let mut violations = Vec::new();
        
        // Run all security checks
        violations.extend(self.check_hardcoded_secrets(context));
        violations.extend(self.check_dangerous_functions(context));
        violations.extend(self.check_sql_injection(context));
        violations.extend(self.check_unsafe_code(context));
        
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
        tracing::info!("Security analyzer shutting down");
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
    fn test_security_analyzer_creation() {
        let analyzer = SecurityAnalyzer::new();
        assert_eq!(analyzer.name(), "Security Analyzer");
        assert_eq!(analyzer.version(), "1.0.0");
    }

    #[test]
    fn test_hardcoded_secret_detection() {
        let mut analyzer = SecurityAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let code = r#"
let api_key = "sk-1234567890abcdef1234567890abcdef";
let password = "super_secret_password123";
"#;

        // Create a simple AST node for testing
        let location = SourceLocation::new(1, 1, 0, 0);
        let ast_root = AstNode::new("root".to_string(), "root".to_string(), location);
        let context = AnalyzerContext::new(
            ast_root,
            code.to_string(),
            Language::TypeScript,
        ).with_file_path("test.ts".to_string());

        let result = analyzer.analyze(&context).unwrap();
        
        // Should detect hardcoded secrets
        let secret_violations: Vec<_> = result.violations.iter()
            .filter(|v| v.rule_name == "security_hardcoded_secret")
            .collect();
        
        assert!(!secret_violations.is_empty());
    }

    #[test]
    fn test_dangerous_function_detection() {
        let mut analyzer = SecurityAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let code = r#"
let result = eval(user_input);
system("rm -rf " + path);
"#;

        // Create a simple AST node for testing
        let location = SourceLocation::new(1, 1, 0, 0);
        let ast_root = AstNode::new("root".to_string(), "root".to_string(), location);
        let context = AnalyzerContext::new(
            ast_root,
            code.to_string(),
            Language::JavaScript,
        ).with_file_path("test.js".to_string());

        let result = analyzer.analyze(&context).unwrap();
        
        // Should detect dangerous function calls
        let dangerous_violations: Vec<_> = result.violations.iter()
            .filter(|v| v.rule_name == "security_dangerous_function")
            .collect();
        
        assert!(!dangerous_violations.is_empty());
    }

    #[test]
    fn test_sql_injection_detection() {
        let mut analyzer = SecurityAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let code = r#"
let query = "SELECT * FROM users WHERE id = " + user_id;
let update = format!("UPDATE table SET value = {}", user_input);
"#;

        // Create a simple AST node for testing
        let location = SourceLocation::new(1, 1, 0, 0);
        let ast_root = AstNode::new("root".to_string(), "root".to_string(), location);
        let context = AnalyzerContext::new(
            ast_root,
            code.to_string(),
            Language::Rust,
        ).with_file_path("test.rs".to_string());

        let result = analyzer.analyze(&context).unwrap();
        
        // Should detect SQL injection risks
        let sql_violations: Vec<_> = result.violations.iter()
            .filter(|v| v.rule_name == "security_sql_injection")
            .collect();
        
        assert!(!sql_violations.is_empty());
    }

    #[test]
    fn test_unsafe_code_detection() {
        let mut analyzer = SecurityAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let code = r#"
unsafe {
    let raw_ptr = std::ptr::null_mut();
}
"#;

        // Create a simple AST node for testing
        let location = SourceLocation::new(1, 1, 0, 0);
        let ast_root = AstNode::new("root".to_string(), "root".to_string(), location);
        let context = AnalyzerContext::new(
            ast_root,
            code.to_string(),
            Language::Rust,
        ).with_file_path("test.rs".to_string());

        let result = analyzer.analyze(&context).unwrap();
        
        // Should detect unsafe blocks
        let unsafe_violations: Vec<_> = result.violations.iter()
            .filter(|v| v.rule_name == "security_unsafe_block")
            .collect();
        
        assert!(!unsafe_violations.is_empty());
    }

    #[test]
    fn test_secret_masking() {
        let analyzer = SecurityAnalyzer::new();
        
        assert_eq!(analyzer.mask_secret("short"), "*****"); // 5 chars = "*****"
        assert_eq!(analyzer.mask_secret("medium12"), "********"); // 8 chars = "********"
        assert_eq!(analyzer.mask_secret("very_long_secret_key_12345"), "ve***45"); // >8 chars = "ve***45"
    }
}