//! Convention-based naming analyzer for language-specific naming patterns
//!
//! This analyzer enforces language-specific naming conventions such as
//! snake_case for Rust functions, camelCase for JavaScript, PascalCase
//! for classes, and SCREAMING_SNAKE_CASE for constants.

use crate::analyzer_interface::{
    Analyzer, AnalyzerId, AnalysisResult, AnalyzerContext,
    AnalyzerCapabilities, AnalyzerConfig, Violation, ViolationSeverity
};
use zeke_ast::{language::Language, parser::{AstNode, SourceLocation}};
use crate::Result;
use std::collections::{HashMap, HashSet};
use serde::{Serialize, Deserialize};

/// Naming convention types
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NamingConvention {
    /// snake_case: lowercase with underscores
    SnakeCase,
    /// camelCase: starts lowercase, subsequent words capitalized
    CamelCase,
    /// PascalCase: all words capitalized
    PascalCase,
    /// SCREAMING_SNAKE_CASE: uppercase with underscores
    ScreamingSnakeCase,
    /// kebab-case: lowercase with hyphens (for file names, etc.)
    KebabCase,
}

impl NamingConvention {
    /// Check if identifier follows this naming convention
    pub fn matches(&self, identifier: &str) -> bool {
        if identifier.is_empty() {
            return false;
        }

        match self {
            NamingConvention::SnakeCase => self.is_snake_case(identifier),
            NamingConvention::CamelCase => self.is_camel_case(identifier),
            NamingConvention::PascalCase => self.is_pascal_case(identifier),
            NamingConvention::ScreamingSnakeCase => self.is_screaming_snake_case(identifier),
            NamingConvention::KebabCase => self.is_kebab_case(identifier),
        }
    }

    /// Check if identifier follows snake_case convention
    fn is_snake_case(&self, identifier: &str) -> bool {
        !identifier.is_empty() 
            && identifier.chars().all(|c| c.is_lowercase() || c.is_numeric() || c == '_')
            && !identifier.starts_with('_')
            && !identifier.ends_with('_')
            && !identifier.contains("__")
            && !identifier.chars().next().unwrap().is_numeric()
    }

    /// Check if identifier follows camelCase convention
    fn is_camel_case(&self, identifier: &str) -> bool {
        if identifier.is_empty() || identifier.chars().next().unwrap().is_uppercase() {
            return false;
        }
        
        identifier.chars().all(|c| c.is_alphanumeric()) 
            && !identifier.contains('_')
            && !identifier.chars().next().unwrap().is_numeric()
    }

    /// Check if identifier follows PascalCase convention
    fn is_pascal_case(&self, identifier: &str) -> bool {
        if identifier.is_empty() || identifier.chars().next().unwrap().is_lowercase() {
            return false;
        }
        
        identifier.chars().all(|c| c.is_alphanumeric()) 
            && !identifier.contains('_')
            && !identifier.chars().next().unwrap().is_numeric()
    }

    /// Check if identifier follows SCREAMING_SNAKE_CASE convention
    fn is_screaming_snake_case(&self, identifier: &str) -> bool {
        !identifier.is_empty()
            && identifier.chars().all(|c| c.is_uppercase() || c.is_numeric() || c == '_')
            && !identifier.starts_with('_')
            && !identifier.ends_with('_')
            && !identifier.contains("__")
            && !identifier.chars().next().unwrap().is_numeric()
    }

    /// Check if identifier follows kebab-case convention
    fn is_kebab_case(&self, identifier: &str) -> bool {
        !identifier.is_empty() 
            && identifier.chars().all(|c| c.is_lowercase() || c.is_numeric() || c == '-')
            && !identifier.starts_with('-')
            && !identifier.ends_with('-')
            && !identifier.contains("--")
            && !identifier.chars().next().unwrap().is_numeric()
    }

    /// Get a short name for the naming convention
    pub fn name(&self) -> &str {
        match self {
            NamingConvention::SnakeCase => "snake_case",
            NamingConvention::CamelCase => "camelCase",
            NamingConvention::PascalCase => "PascalCase", 
            NamingConvention::ScreamingSnakeCase => "SCREAMING_SNAKE_CASE",
            NamingConvention::KebabCase => "kebab-case",
        }
    }

    /// Get description of this naming convention
    pub fn description(&self) -> &str {
        match self {
            NamingConvention::SnakeCase => "snake_case (lowercase with underscores)",
            NamingConvention::CamelCase => "camelCase (starts lowercase, subsequent words capitalized)",
            NamingConvention::PascalCase => "PascalCase (all words capitalized)",
            NamingConvention::ScreamingSnakeCase => "SCREAMING_SNAKE_CASE (uppercase with underscores)",
            NamingConvention::KebabCase => "kebab-case (lowercase with hyphens)",
        }
    }
}

/// Configuration for language-specific naming conventions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConventionConfig {
    /// Function naming conventions by language
    pub function_conventions: HashMap<Language, NamingConvention>,
    /// Variable naming conventions by language
    pub variable_conventions: HashMap<Language, NamingConvention>,
    /// Constant naming conventions by language
    pub constant_conventions: HashMap<Language, NamingConvention>,
    /// Type/class naming conventions by language
    pub type_conventions: HashMap<Language, NamingConvention>,
    /// Severity level for violations
    pub severity: ViolationSeverity,
    /// Languages to analyze
    pub enabled_languages: HashSet<Language>,
}

impl Default for ConventionConfig {
    fn default() -> Self {
        let mut function_conventions = HashMap::new();
        let mut variable_conventions = HashMap::new();
        let mut constant_conventions = HashMap::new();
        let mut type_conventions = HashMap::new();
        let mut enabled_languages = HashSet::new();

        // Rust conventions
        function_conventions.insert(Language::Rust, NamingConvention::SnakeCase);
        variable_conventions.insert(Language::Rust, NamingConvention::SnakeCase);
        constant_conventions.insert(Language::Rust, NamingConvention::ScreamingSnakeCase);
        type_conventions.insert(Language::Rust, NamingConvention::PascalCase);
        enabled_languages.insert(Language::Rust);

        // JavaScript/TypeScript conventions
        function_conventions.insert(Language::JavaScript, NamingConvention::CamelCase);
        variable_conventions.insert(Language::JavaScript, NamingConvention::CamelCase);
        constant_conventions.insert(Language::JavaScript, NamingConvention::ScreamingSnakeCase);
        type_conventions.insert(Language::JavaScript, NamingConvention::PascalCase);
        enabled_languages.insert(Language::JavaScript);

        function_conventions.insert(Language::TypeScript, NamingConvention::CamelCase);
        variable_conventions.insert(Language::TypeScript, NamingConvention::CamelCase);
        constant_conventions.insert(Language::TypeScript, NamingConvention::ScreamingSnakeCase);
        type_conventions.insert(Language::TypeScript, NamingConvention::PascalCase);
        enabled_languages.insert(Language::TypeScript);

        // Python conventions
        function_conventions.insert(Language::Python, NamingConvention::SnakeCase);
        variable_conventions.insert(Language::Python, NamingConvention::SnakeCase);
        constant_conventions.insert(Language::Python, NamingConvention::ScreamingSnakeCase);
        type_conventions.insert(Language::Python, NamingConvention::PascalCase);
        enabled_languages.insert(Language::Python);

        Self {
            function_conventions,
            variable_conventions,
            constant_conventions,
            type_conventions,
            severity: ViolationSeverity::Warning,
            enabled_languages,
        }
    }
}

/// Identifier types for convention analysis
#[derive(Debug, Clone, PartialEq, Eq)]
enum IdentifierType {
    Function,
    Variable,
    Constant,
    Type,
}

/// Extracted identifier with context
#[derive(Debug, Clone)]
struct ExtractedIdentifier {
    name: String,
    identifier_type: IdentifierType,
    line_number: usize,
    language: Language,
}

/// Convention-based naming analyzer
/// 
/// This analyzer enforces language-specific naming conventions to maintain
/// consistency across codebases. It analyzes different identifier types
/// (functions, variables, constants, types) and applies appropriate naming
/// rules based on the language being analyzed.
#[derive(Debug)]
pub struct ConventionAnalyzer {
    /// Unique analyzer ID
    analyzer_id: AnalyzerId,
    /// Analyzer configuration
    config: AnalyzerConfig,
    /// Convention configuration
    convention_config: ConventionConfig,
    /// Languages this analyzer supports
    supported_languages: HashSet<Language>,
}

impl ConventionAnalyzer {
    /// Create a new convention analyzer with default configuration
    pub fn new() -> Self {
        let convention_config = ConventionConfig::default();
        let supported_languages = convention_config.enabled_languages.clone();

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            convention_config,
            supported_languages,
        }
    }

    /// Create analyzer with custom convention configuration
    pub fn with_convention_config(config: ConventionConfig) -> Self {
        let supported_languages = config.enabled_languages.clone();

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            convention_config: config,
            supported_languages,
        }
    }

    /// Extract identifiers from source code with their types
    fn extract_typed_identifiers(&self, context: &AnalyzerContext) -> Vec<ExtractedIdentifier> {
        let mut identifiers = Vec::new();
        
        for (line_idx, line) in context.source_code.lines().enumerate() {
            let line = line.trim();
            let line_number = line_idx + 1;
            
            // Extract functions
            if let Some(name) = self.extract_function_name(line, &context.language) {
                identifiers.push(ExtractedIdentifier {
                    name,
                    identifier_type: IdentifierType::Function,
                    line_number,
                    language: context.language.clone(),
                });
            }
            
            // Extract variables
            for name in self.extract_variable_names(line, &context.language) {
                identifiers.push(ExtractedIdentifier {
                    name,
                    identifier_type: IdentifierType::Variable,
                    line_number,
                    language: context.language.clone(),
                });
            }
            
            // Extract constants
            if let Some(name) = self.extract_constant_name(line, &context.language) {
                identifiers.push(ExtractedIdentifier {
                    name,
                    identifier_type: IdentifierType::Constant,
                    line_number,
                    language: context.language.clone(),
                });
            }
            
            // Extract types
            if let Some(name) = self.extract_type_name(line, &context.language) {
                identifiers.push(ExtractedIdentifier {
                    name,
                    identifier_type: IdentifierType::Type,
                    line_number,
                    language: context.language.clone(),
                });
            }
        }
        
        identifiers
    }

    /// Extract function name from a line
    fn extract_function_name(&self, line: &str, language: &Language) -> Option<String> {
        match language {
            Language::Rust => self.extract_rust_function_name(line),
            Language::JavaScript | Language::TypeScript => self.extract_js_function_name(line),
            Language::Python => self.extract_python_function_name(line),
            _ => None,
        }
    }

    /// Extract variable names from a line
    fn extract_variable_names(&self, line: &str, language: &Language) -> Vec<String> {
        match language {
            Language::Rust => self.extract_rust_variables(line),
            Language::JavaScript | Language::TypeScript => self.extract_js_variables(line),
            Language::Python => self.extract_python_variables(line),
            _ => Vec::new(),
        }
    }

    /// Extract constant name from a line
    fn extract_constant_name(&self, line: &str, language: &Language) -> Option<String> {
        match language {
            Language::Rust => self.extract_rust_constant_name(line),
            Language::JavaScript | Language::TypeScript => self.extract_js_constant_name(line),
            Language::Python => self.extract_python_constant_name(line),
            _ => None,
        }
    }

    /// Extract type name from a line
    fn extract_type_name(&self, line: &str, language: &Language) -> Option<String> {
        match language {
            Language::Rust => self.extract_rust_type_name(line),
            Language::JavaScript | Language::TypeScript => self.extract_js_type_name(line),
            Language::Python => self.extract_python_type_name(line),
            _ => None,
        }
    }

    /// Extract Rust function name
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

    /// Extract JavaScript/TypeScript function name
    fn extract_js_function_name(&self, line: &str) -> Option<String> {
        // Function declarations
        if let Some(start) = line.find("function ") {
            let after_function = &line[start + 9..];
            if let Some(end) = after_function.find('(') {
                let name = after_function[..end].trim();
                if self.is_valid_identifier(name) {
                    return Some(name.to_string());
                }
            }
        }
        
        // Arrow functions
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

    /// Extract Python function name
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

    /// Extract Rust variables
    fn extract_rust_variables(&self, line: &str) -> Vec<String> {
        let mut variables = Vec::new();
        
        if let Some(start) = line.find("let ") {
            let after_let = &line[start + 4..];
            if let Some(end) = after_let.find(['=', ':', ';']) {
                let name = after_let[..end].trim();
                if self.is_valid_identifier(name) && !self.looks_like_constant(name) {
                    variables.push(name.to_string());
                }
            }
        }
        
        variables
    }

    /// Extract JavaScript/TypeScript variables
    fn extract_js_variables(&self, line: &str) -> Vec<String> {
        let mut variables = Vec::new();
        
        for keyword in &["const ", "let ", "var "] {
            if let Some(start) = line.find(keyword) {
                let after_keyword = &line[start + keyword.len()..];
                if let Some(end) = after_keyword.find(['=', ':', ';']) {
                    let name = after_keyword[..end].trim();
                    if self.is_valid_identifier(name) && !self.looks_like_constant(name) {
                        variables.push(name.to_string());
                    }
                }
            }
        }
        
        variables
    }

    /// Extract Python variables
    fn extract_python_variables(&self, line: &str) -> Vec<String> {
        let mut variables = Vec::new();
        
        if let Some(eq_pos) = line.find('=') {
            let before_eq = line[..eq_pos].trim();
            if self.is_valid_identifier(before_eq) && !before_eq.contains(' ') && !self.looks_like_constant(before_eq) {
                variables.push(before_eq.to_string());
            }
        }
        
        variables
    }

    /// Extract Rust constant name
    fn extract_rust_constant_name(&self, line: &str) -> Option<String> {
        if let Some(start) = line.find("const ") {
            let after_const = &line[start + 6..];
            if let Some(end) = after_const.find([' ', ':', '=']) {
                let name = after_const[..end].trim();
                if self.is_valid_identifier(name) {
                    return Some(name.to_string());
                }
            }
        }
        None
    }

    /// Extract JavaScript/TypeScript constant name
    fn extract_js_constant_name(&self, line: &str) -> Option<String> {
        if let Some(start) = line.find("const ") {
            let after_const = &line[start + 6..];
            if let Some(end) = after_const.find(['=', ':', ';']) {
                let name = after_const[..end].trim();
                if self.is_valid_identifier(name) && self.looks_like_constant(name) {
                    return Some(name.to_string());
                }
            }
        }
        None
    }

    /// Extract Python constant name
    fn extract_python_constant_name(&self, line: &str) -> Option<String> {
        if let Some(eq_pos) = line.find('=') {
            let before_eq = line[..eq_pos].trim();
            if self.is_valid_identifier(before_eq) && !before_eq.contains(' ') && self.looks_like_constant(before_eq) {
                return Some(before_eq.to_string());
            }
        }
        None
    }

    /// Extract Rust type name
    fn extract_rust_type_name(&self, line: &str) -> Option<String> {
        for keyword in &["struct ", "enum ", "type "] {
            if let Some(start) = line.find(keyword) {
                let after_keyword = &line[start + keyword.len()..];
                if let Some(end) = after_keyword.find([' ', '{', '<', '=']) {
                    let name = after_keyword[..end].trim();
                    if self.is_valid_identifier(name) {
                        return Some(name.to_string());
                    }
                }
            }
        }
        None
    }

    /// Extract JavaScript/TypeScript type name
    fn extract_js_type_name(&self, line: &str) -> Option<String> {
        // Class declarations
        if let Some(start) = line.find("class ") {
            let after_class = &line[start + 6..];
            if let Some(end) = after_class.find([' ', '{', '<']) {
                let name = after_class[..end].trim();
                if self.is_valid_identifier(name) {
                    return Some(name.to_string());
                }
            }
        }
        
        // Interface/type declarations (TypeScript)
        for keyword in &["interface ", "type "] {
            if let Some(start) = line.find(keyword) {
                let after_keyword = &line[start + keyword.len()..];
                if let Some(end) = after_keyword.find([' ', '{', '<', '=']) {
                    let name = after_keyword[..end].trim();
                    if self.is_valid_identifier(name) {
                        return Some(name.to_string());
                    }
                }
            }
        }
        
        None
    }

    /// Extract Python type name
    fn extract_python_type_name(&self, line: &str) -> Option<String> {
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

    /// Check if identifier looks like a constant (all uppercase with underscores)
    fn looks_like_constant(&self, identifier: &str) -> bool {
        !identifier.is_empty() 
            && identifier.chars().all(|c| c.is_uppercase() || c == '_' || c.is_numeric())
            && identifier.chars().any(|c| c.is_uppercase())
    }

    /// Check if a string is a valid identifier
    fn is_valid_identifier(&self, s: &str) -> bool {
        !s.is_empty() 
            && s.chars().all(|c| c.is_alphanumeric() || c == '_')
            && !s.chars().next().unwrap().is_numeric()
    }

    /// Analyze identifiers for naming convention violations
    fn analyze_naming_conventions(&self, identifiers: &[ExtractedIdentifier]) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        for identifier in identifiers {
            if let Some(expected_convention) = self.get_expected_convention(&identifier.identifier_type, &identifier.language) {
                if !expected_convention.matches(&identifier.name) {
                    let violation = Violation::new(
                        self.convention_config.severity.clone(),
                        format!(
                            "{} '{}' should follow {} naming convention",
                            self.identifier_type_description(&identifier.identifier_type),
                            identifier.name,
                            expected_convention.name()
                        ),
                        "naming_convention".to_string(),
                    );
                    
                    violations.push(violation);
                }
            }
        }
        
        violations
    }

    /// Get expected naming convention for identifier type and language
    fn get_expected_convention(&self, identifier_type: &IdentifierType, language: &Language) -> Option<&NamingConvention> {
        match identifier_type {
            IdentifierType::Function => self.convention_config.function_conventions.get(language),
            IdentifierType::Variable => self.convention_config.variable_conventions.get(language),
            IdentifierType::Constant => self.convention_config.constant_conventions.get(language),
            IdentifierType::Type => self.convention_config.type_conventions.get(language),
        }
    }

    /// Get description for identifier type
    fn identifier_type_description(&self, identifier_type: &IdentifierType) -> &str {
        match identifier_type {
            IdentifierType::Function => "Function",
            IdentifierType::Variable => "Variable",
            IdentifierType::Constant => "Constant",
            IdentifierType::Type => "Type",
        }
    }
}

impl Default for ConventionAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer for ConventionAnalyzer {
    fn id(&self) -> &AnalyzerId {
        &self.analyzer_id
    }

    fn name(&self) -> &str {
        "Naming Convention Analyzer"
    }

    fn description(&self) -> &str {
        "Enforces language-specific naming conventions for functions, variables, constants, and types"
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
            categories: vec!["naming".to_string(), "conventions".to_string(), "style".to_string()],
            config_schema: None,
        }
    }

    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
        self.config = config.clone();
        tracing::info!("Naming Convention Analyzer initialized for {} languages", 
                      self.supported_languages.len());
        Ok(())
    }

    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
        let start_time = std::time::Instant::now();
        
        // Check if this analyzer supports the language
        if !self.supported_languages.contains(&context.language) {
            return Ok(AnalysisResult::new(self.id().clone()));
        }

        // Extract typed identifiers from source code
        let identifiers = self.extract_typed_identifiers(context);
        
        // Analyze for naming convention violations
        let violations = self.analyze_naming_conventions(&identifiers);
        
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
        tracing::info!("Naming Convention Analyzer shutting down");
        Ok(())
    }

    fn supports_language(&self, language: &Language) -> bool {
        self.supported_languages.contains(language)
    }
}