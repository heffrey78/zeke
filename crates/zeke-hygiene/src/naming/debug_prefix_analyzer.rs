//! Debug prefix analyzer for detecting debugging and testing artifacts
//!
//! This analyzer identifies function and variable names that start with
//! debugging prefixes like "test_", "debug_", "tmp_" which typically
//! indicate temporary code, debugging artifacts, or misplaced test code.

use crate::analyzer_interface::{
    Analyzer, AnalyzerId, AnalysisResult, AnalyzerContext,
    AnalyzerCapabilities, AnalyzerConfig, Violation, ViolationSeverity
};
use crate::patterns::{ForbiddenPattern, PatternType};
use crate::detector::PatternDetector;
use zeke_ast::{language::Language, parser::{AstNode, SourceLocation}};
use crate::Result;
use std::collections::HashSet;

/// Configuration for debug prefix detection
#[derive(Debug, Clone)]
pub struct DebugPrefixConfig {
    /// List of forbidden prefixes to detect
    pub forbidden_prefixes: Vec<String>,
    /// Severity level for violations
    pub severity: ViolationSeverity,
    /// Languages to analyze
    pub enabled_languages: HashSet<Language>,
}

impl Default for DebugPrefixConfig {
    fn default() -> Self {
        let mut enabled_languages = HashSet::new();
        enabled_languages.insert(Language::Rust);
        enabled_languages.insert(Language::TypeScript);
        enabled_languages.insert(Language::JavaScript);
        enabled_languages.insert(Language::Python);

        Self {
            forbidden_prefixes: vec![
                "test_".to_string(),
                "debug_".to_string(),
                "tmp_".to_string(),
                "temp_".to_string(),
                "experimental_".to_string(),
                "hack_".to_string(),
                "quick_".to_string(),
                "sample_".to_string(),
                "demo_".to_string(),
            ],
            severity: ViolationSeverity::Warning,
            enabled_languages,
        }
    }
}

/// Analyzer that detects debug and testing prefixes in identifiers
/// 
/// This analyzer helps maintain code hygiene by detecting debugging artifacts
/// and misplaced test code. Common violations include:
/// - `test_function()` - Should be in test modules or use proper test framework
/// - `debug_helper()` - Should use proper logging or be removed
/// - `tmp_variable` - Should have permanent, descriptive name
/// - `experimental_feature()` - Should be properly documented or removed
#[derive(Debug)]
pub struct DebugPrefixAnalyzer {
    /// Unique analyzer ID
    analyzer_id: AnalyzerId,
    /// Analyzer configuration
    config: AnalyzerConfig,
    /// Debug prefix configuration
    prefix_config: DebugPrefixConfig,
    /// Pattern detector for prefix matching
    detector: PatternDetector,
    /// Languages this analyzer supports
    supported_languages: HashSet<Language>,
}

impl DebugPrefixAnalyzer {
    /// Create a new debug prefix analyzer with default configuration
    pub fn new() -> Self {
        let prefix_config = DebugPrefixConfig::default();
        let supported_languages = prefix_config.enabled_languages.clone();
        let detector = Self::build_detector(&prefix_config);

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            prefix_config,
            detector,
            supported_languages,
        }
    }

    /// Create analyzer with custom prefix configuration
    pub fn with_prefix_config(config: DebugPrefixConfig) -> Self {
        let supported_languages = config.enabled_languages.clone();
        let detector = Self::build_detector(&config);

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            prefix_config: config,
            detector,
            supported_languages,
        }
    }

    /// Build pattern detector from prefix configuration
    fn build_detector(config: &DebugPrefixConfig) -> PatternDetector {
        let mut detector = PatternDetector::new();
        
        for prefix in &config.forbidden_prefixes {
            let pattern = ForbiddenPattern::prefix_with_suggestion(
                prefix,
                &Self::get_suggestion_for_prefix(prefix)
            );
            detector = detector.add_pattern(pattern);
        }
        
        detector
    }

    /// Get appropriate suggestion for a specific prefix
    fn get_suggestion_for_prefix(prefix: &str) -> String {
        match prefix {
            "test_" => "Move to test module or use proper test framework".to_string(),
            "debug_" => "Remove debug code or use proper logging framework".to_string(),
            "tmp_" | "temp_" => "Choose a permanent, descriptive name".to_string(),
            "experimental_" => "Document as experimental or move to feature flag".to_string(),
            "hack_" => "Implement proper solution or document technical debt".to_string(),
            "quick_" => "Implement proper solution or choose descriptive name".to_string(),
            "sample_" => "Remove sample code or use descriptive name".to_string(),
            "demo_" => "Remove demo code or move to examples directory".to_string(),
            _ => "Choose a more descriptive, permanent name".to_string(),
        }
    }

    /// Extract identifiers from source code for analysis
    fn extract_identifiers(&self, context: &AnalyzerContext) -> Vec<String> {
        let mut identifiers = Vec::new();
        
        // Extract function names
        identifiers.extend(self.extract_function_names(&context.source_code));
        
        // Extract variable names
        identifiers.extend(self.extract_variable_names(&context.source_code));
        
        // Extract type/class names
        identifiers.extend(self.extract_type_names(&context.source_code));
        
        identifiers
    }

    /// Extract function names from source code
    fn extract_function_names(&self, source_code: &str) -> Vec<String> {
        let mut functions = Vec::new();
        
        for line in source_code.lines() {
            let line = line.trim();
            
            // Rust function detection
            if let Some(name) = self.extract_rust_function_name(line) {
                functions.push(name);
            }
            
            // JavaScript/TypeScript function detection
            if let Some(name) = self.extract_js_function_name(line) {
                functions.push(name);
            }
            
            // Python function detection
            if let Some(name) = self.extract_python_function_name(line) {
                functions.push(name);
            }
        }
        
        functions
    }

    /// Extract variable names from source code
    fn extract_variable_names(&self, source_code: &str) -> Vec<String> {
        let mut variables = Vec::new();
        
        for line in source_code.lines() {
            let line = line.trim();
            
            // Rust variable detection
            variables.extend(self.extract_rust_variables(line));
            
            // JavaScript/TypeScript variable detection
            variables.extend(self.extract_js_variables(line));
            
            // Python variable detection
            variables.extend(self.extract_python_variables(line));
        }
        
        variables
    }

    /// Extract type/class names from source code
    fn extract_type_names(&self, source_code: &str) -> Vec<String> {
        let mut types = Vec::new();
        
        for line in source_code.lines() {
            let line = line.trim();
            
            // Rust struct/enum detection
            if let Some(name) = self.extract_rust_type_name(line) {
                types.push(name);
            }
            
            // JavaScript/TypeScript class detection
            if let Some(name) = self.extract_js_class_name(line) {
                types.push(name);
            }
            
            // Python class detection
            if let Some(name) = self.extract_python_class_name(line) {
                types.push(name);
            }
        }
        
        types
    }

    /// Extract Rust function name from a line
    fn extract_rust_function_name(&self, line: &str) -> Option<String> {
        if let Some(start) = line.find("fn ") {
            let after_fn = &line[start + 3..];
            if let Some(end) = after_fn.find('(') {
                let name = after_fn[..end].trim();
                if self.is_valid_identifier(name) {
                    return Some(name.to_string());
                }
            }
        }
        None
    }

    /// Extract JavaScript/TypeScript function name from a line
    fn extract_js_function_name(&self, line: &str) -> Option<String> {
        // Function declarations: function name() or const name = function()
        if let Some(start) = line.find("function ") {
            let after_function = &line[start + 9..];
            if let Some(end) = after_function.find('(') {
                let name = after_function[..end].trim();
                if self.is_valid_identifier(name) {
                    return Some(name.to_string());
                }
            }
        }
        
        // Arrow functions: const name = () =>
        if line.contains("const ") && line.contains("=") && line.contains("=>") {
            if let Some(const_pos) = line.find("const ") {
                let after_const = &line[const_pos + 6..];
                if let Some(eq_pos) = after_const.find('=') {
                    let name = after_const[..eq_pos].trim();
                    if self.is_valid_identifier(name) {
                        return Some(name.to_string());
                    }
                }
            }
        }
        
        None
    }

    /// Extract Python function name from a line
    fn extract_python_function_name(&self, line: &str) -> Option<String> {
        if line.starts_with("def ") {
            let after_def = &line[4..];
            if let Some(end) = after_def.find('(') {
                let name = after_def[..end].trim();
                if self.is_valid_identifier(name) {
                    return Some(name.to_string());
                }
            }
        }
        None
    }

    /// Extract Rust variables from a line
    fn extract_rust_variables(&self, line: &str) -> Vec<String> {
        let mut variables = Vec::new();
        
        // let variable = ...
        if let Some(start) = line.find("let ") {
            let after_let = &line[start + 4..];
            if let Some(end) = after_let.find(['=', ':', ';']) {
                let name = after_let[..end].trim();
                if self.is_valid_identifier(name) {
                    variables.push(name.to_string());
                }
            }
        }
        
        variables
    }

    /// Extract JavaScript/TypeScript variables from a line
    fn extract_js_variables(&self, line: &str) -> Vec<String> {
        let mut variables = Vec::new();
        
        // const/let/var variable = ...
        for keyword in &["const ", "let ", "var "] {
            if let Some(start) = line.find(keyword) {
                let after_keyword = &line[start + keyword.len()..];
                if let Some(end) = after_keyword.find(['=', ':', ';']) {
                    let name = after_keyword[..end].trim();
                    if self.is_valid_identifier(name) {
                        variables.push(name.to_string());
                    }
                }
            }
        }
        
        variables
    }

    /// Extract Python variables from a line
    fn extract_python_variables(&self, line: &str) -> Vec<String> {
        let mut variables = Vec::new();
        
        // variable = ...
        if let Some(eq_pos) = line.find('=') {
            let before_eq = line[..eq_pos].trim();
            
            // Handle simple variables
            if self.is_valid_identifier(before_eq) && !before_eq.contains(' ') {
                variables.push(before_eq.to_string());
            }
            // Handle attribute assignments like self.variable_name = ...
            else if let Some(dot_pos) = before_eq.rfind('.') {
                let attr_name = &before_eq[dot_pos + 1..];
                if self.is_valid_identifier(attr_name) && !attr_name.contains(' ') {
                    variables.push(attr_name.to_string());
                }
            }
        }
        
        variables
    }

    /// Extract Rust type names from a line
    fn extract_rust_type_name(&self, line: &str) -> Option<String> {
        // struct Name or enum Name
        for keyword in &["struct ", "enum "] {
            if let Some(start) = line.find(keyword) {
                let after_keyword = &line[start + keyword.len()..];
                if let Some(end) = after_keyword.find([' ', '{', '<']) {
                    let name = after_keyword[..end].trim();
                    if self.is_valid_identifier(name) {
                        return Some(name.to_string());
                    }
                } else {
                    let name = after_keyword.trim();
                    if self.is_valid_identifier(name) {
                        return Some(name.to_string());
                    }
                }
            }
        }
        None
    }

    /// Extract JavaScript/TypeScript class names from a line
    fn extract_js_class_name(&self, line: &str) -> Option<String> {
        if let Some(start) = line.find("class ") {
            let after_class = &line[start + 6..];
            if let Some(end) = after_class.find([' ', '{', '<']) {
                let name = after_class[..end].trim();
                if self.is_valid_identifier(name) {
                    return Some(name.to_string());
                }
            }
        }
        None
    }

    /// Extract Python class names from a line
    fn extract_python_class_name(&self, line: &str) -> Option<String> {
        if line.starts_with("class ") {
            let after_class = &line[6..];
            if let Some(end) = after_class.find(['(', ':']) {
                let name = after_class[..end].trim();
                if self.is_valid_identifier(name) {
                    return Some(name.to_string());
                }
            }
        }
        None
    }

    /// Check if a string is a valid identifier
    fn is_valid_identifier(&self, s: &str) -> bool {
        !s.is_empty() 
            && s.chars().all(|c| c.is_alphanumeric() || c == '_')
            && !s.chars().next().unwrap().is_numeric()
    }

    /// Analyze identifiers for forbidden prefix violations
    fn analyze_forbidden_prefixes(&mut self, identifiers: &[String]) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        for identifier in identifiers {
            // Use the pattern detector to check for forbidden prefixes
            let hygiene_violations = self.detector.scan_identifier(identifier);
            
            // Convert hygiene violations to analyzer violations
            for hygiene_violation in hygiene_violations {
                let mut violation = Violation::new(
                    self.prefix_config.severity.clone(),
                    hygiene_violation.message,
                    "forbidden_prefix".to_string(),
                );
                
                if let Some(suggestion) = &hygiene_violation.suggestion {
                    violation.suggestion = Some(suggestion.clone());
                }
                
                violation.details = Some(format!("Identifier: {}", identifier));
                violations.push(violation);
            }
        }
        
        violations
    }
}

impl Default for DebugPrefixAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer for DebugPrefixAnalyzer {
    fn id(&self) -> &AnalyzerId {
        &self.analyzer_id
    }

    fn name(&self) -> &str {
        "Debug Prefix Analyzer"
    }

    fn description(&self) -> &str {
        "Detects debugging prefixes like 'test_', 'debug_', 'tmp_' that indicate temporary code or misplaced tests"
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
            categories: vec!["naming".to_string(), "hygiene".to_string(), "debugging".to_string()],
            config_schema: None,
        }
    }

    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
        self.config = config.clone();
        tracing::info!("Debug Prefix Analyzer initialized with {} prefix patterns", 
                      self.prefix_config.forbidden_prefixes.len());
        Ok(())
    }

    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
        let start_time = std::time::Instant::now();
        
        // Check if this analyzer supports the language
        if !self.supported_languages.contains(&context.language) {
            return Ok(AnalysisResult::new(self.id().clone()));
        }

        // Extract identifiers from source code
        let identifiers = self.extract_identifiers(context);
        
        // Analyze for forbidden prefix violations
        let violations = {
            let mut mutable_self = self.clone();
            mutable_self.analyze_forbidden_prefixes(&identifiers)
        };
        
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
        tracing::info!("Debug Prefix Analyzer shutting down");
        Ok(())
    }

    fn supports_language(&self, language: &Language) -> bool {
        self.supported_languages.contains(language)
    }
}

// We need Clone for the mutable_self workaround in analyze()
impl Clone for DebugPrefixAnalyzer {
    fn clone(&self) -> Self {
        Self {
            analyzer_id: AnalyzerId::new(), // Generate new ID for clone
            config: self.config.clone(),
            prefix_config: self.prefix_config.clone(),
            detector: Self::build_detector(&self.prefix_config), // Rebuild detector with config
            supported_languages: self.supported_languages.clone(),
        }
    }
}