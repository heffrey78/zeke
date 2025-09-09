//! Forbidden suffix analyzer for detecting temporary naming patterns
//!
//! This analyzer specifically targets function and variable names that end with
//! forbidden suffixes like "_new", "_fixed", "_temp", "_old" which typically
//! indicate incomplete refactoring or temporary code that should be cleaned up.

use crate::analyzer_interface::{
    Analyzer, AnalyzerId, AnalysisResult, AnalyzerContext,
    AnalyzerCapabilities, AnalyzerConfig, Violation, ViolationSeverity
};
use crate::patterns::{ForbiddenPattern, PatternType};
use crate::detector::PatternDetector;
use zeke_ast::{language::Language, parser::{AstNode, SourceLocation}};
use crate::Result;
use std::collections::HashSet;

/// Configuration for forbidden suffix detection
#[derive(Debug, Clone)]
pub struct ForbiddenSuffixConfig {
    /// List of forbidden suffixes to detect
    pub forbidden_suffixes: Vec<String>,
    /// Severity level for violations
    pub severity: ViolationSeverity,
    /// Languages to analyze
    pub enabled_languages: HashSet<Language>,
}

impl Default for ForbiddenSuffixConfig {
    fn default() -> Self {
        let mut enabled_languages = HashSet::new();
        enabled_languages.insert(Language::Rust);
        enabled_languages.insert(Language::TypeScript);
        enabled_languages.insert(Language::JavaScript);
        enabled_languages.insert(Language::Python);

        Self {
            forbidden_suffixes: vec![
                "_new".to_string(),
                "_fixed".to_string(), 
                "_temp".to_string(),
                "_old".to_string(),
                "_backup".to_string(),
                "_copy".to_string(),
                "_2".to_string(),
                "_v2".to_string(),
            ],
            severity: ViolationSeverity::Warning,
            enabled_languages,
        }
    }
}

/// Analyzer that detects forbidden suffixes in function and variable names
/// 
/// This analyzer helps maintain code hygiene by detecting temporary naming
/// patterns that often indicate incomplete refactoring or debugging artifacts.
/// Common violations include:
/// - `function_new()` - Should be properly named or replace original
/// - `variable_fixed` - Should integrate fix or use descriptive name
/// - `helper_temp` - Should have permanent, descriptive name
/// - `data_old` - Should remove unused code or use descriptive name
#[derive(Debug)]
pub struct ForbiddenSuffixAnalyzer {
    /// Unique analyzer ID
    analyzer_id: AnalyzerId,
    /// Analyzer configuration
    config: AnalyzerConfig,
    /// Forbidden suffix configuration
    suffix_config: ForbiddenSuffixConfig,
    /// Pattern detector for suffix matching
    detector: PatternDetector,
    /// Languages this analyzer supports
    supported_languages: HashSet<Language>,
}

impl ForbiddenSuffixAnalyzer {
    /// Create a new forbidden suffix analyzer with default configuration
    pub fn new() -> Self {
        let suffix_config = ForbiddenSuffixConfig::default();
        let supported_languages = suffix_config.enabled_languages.clone();
        let detector = Self::build_detector(&suffix_config);

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            suffix_config,
            detector,
            supported_languages,
        }
    }

    /// Create analyzer with custom suffix configuration
    pub fn with_suffix_config(config: ForbiddenSuffixConfig) -> Self {
        let supported_languages = config.enabled_languages.clone();
        let detector = Self::build_detector(&config);

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            suffix_config: config,
            detector,
            supported_languages,
        }
    }

    /// Build pattern detector from suffix configuration
    fn build_detector(config: &ForbiddenSuffixConfig) -> PatternDetector {
        let mut detector = PatternDetector::new();
        
        for suffix in &config.forbidden_suffixes {
            let pattern = ForbiddenPattern::suffix_with_suggestion(
                suffix,
                &Self::get_suggestion_for_suffix(suffix)
            );
            detector = detector.add_pattern(pattern);
        }
        
        detector
    }

    /// Get appropriate suggestion for a specific suffix
    fn get_suggestion_for_suffix(suffix: &str) -> String {
        match suffix {
            "_new" => "Choose a descriptive name or refactor existing function".to_string(),
            "_fixed" => "Integrate fix into original function or use descriptive name".to_string(),
            "_temp" => "Choose a permanent, descriptive name".to_string(),
            "_old" => "Remove unused function or use descriptive name".to_string(),
            "_backup" => "Remove backup code or integrate changes".to_string(),
            "_copy" => "Remove duplicate code or use descriptive name".to_string(),
            "_2" | "_v2" => "Use semantic versioning or descriptive names".to_string(),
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
            if self.is_valid_identifier(before_eq) && !before_eq.contains(' ') {
                variables.push(before_eq.to_string());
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

    /// Analyze identifiers for forbidden suffix violations
    fn analyze_forbidden_suffixes(&mut self, identifiers: &[String]) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        for identifier in identifiers {
            // Use the pattern detector to check for forbidden suffixes
            let hygiene_violations = self.detector.scan_identifier(identifier);
            
            // Convert hygiene violations to analyzer violations
            for hygiene_violation in hygiene_violations {
                let mut violation = Violation::new(
                    self.suffix_config.severity.clone(),
                    hygiene_violation.message,
                    "forbidden_suffix".to_string(),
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

impl Default for ForbiddenSuffixAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer for ForbiddenSuffixAnalyzer {
    fn id(&self) -> &AnalyzerId {
        &self.analyzer_id
    }

    fn name(&self) -> &str {
        "Forbidden Suffix Analyzer"
    }

    fn description(&self) -> &str {
        "Detects forbidden suffixes like '_new', '_fixed', '_temp', '_old' that indicate incomplete refactoring"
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
            categories: vec!["naming".to_string(), "hygiene".to_string(), "temporary-code".to_string()],
            config_schema: None,
        }
    }

    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
        self.config = config.clone();
        tracing::info!("Forbidden Suffix Analyzer initialized with {} suffix patterns", 
                      self.suffix_config.forbidden_suffixes.len());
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
        
        // Analyze for forbidden suffix violations
        let violations = {
            let mut mutable_self = self.clone();
            mutable_self.analyze_forbidden_suffixes(&identifiers)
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
        tracing::info!("Forbidden Suffix Analyzer shutting down");
        Ok(())
    }

    fn supports_language(&self, language: &Language) -> bool {
        self.supported_languages.contains(language)
    }
}

// We need Clone for the mutable_self workaround in analyze()
impl Clone for ForbiddenSuffixAnalyzer {
    fn clone(&self) -> Self {
        Self {
            analyzer_id: AnalyzerId::new(), // Generate new ID for clone
            config: self.config.clone(),
            suffix_config: self.suffix_config.clone(),
            detector: Self::build_detector(&self.suffix_config), // Rebuild detector with config
            supported_languages: self.supported_languages.clone(),
        }
    }
}