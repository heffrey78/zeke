//! Example complexity analyzer
//!
//! This analyzer demonstrates how to measure code complexity metrics
//! and flag functions that exceed complexity thresholds.

use crate::analyzer_interface::{
    Analyzer, AnalyzerId, AnalysisResult, AnalyzerContext,
    AnalyzerCapabilities, AnalyzerConfig, Violation, ViolationSeverity
};
use zeke_ast::{language::Language, parser::{AstNode, SourceLocation}};
use crate::Result;
use std::collections::HashSet;

/// Complexity thresholds for different metrics
#[derive(Debug, Clone)]
pub struct ComplexityThresholds {
    /// Maximum cyclomatic complexity
    pub max_cyclomatic: u32,
    /// Maximum function length in lines
    pub max_function_lines: u32,
    /// Maximum nesting depth
    pub max_nesting_depth: u32,
}

impl Default for ComplexityThresholds {
    fn default() -> Self {
        Self {
            max_cyclomatic: 10,
            max_function_lines: 50,
            max_nesting_depth: 4,
        }
    }
}

/// Function complexity metrics
#[derive(Debug, Clone)]
pub struct FunctionComplexity {
    pub name: String,
    pub line_count: u32,
    pub cyclomatic_complexity: u32,
    pub nesting_depth: u32,
    pub start_line: u32,
}

/// Custom complexity analyzer
///
/// This analyzer measures various complexity metrics:
/// - Cyclomatic complexity (decision points)
/// - Function length (lines of code)
/// - Nesting depth (levels of indentation)
#[derive(Debug)]
pub struct ComplexityAnalyzer {
    /// Unique analyzer ID
    analyzer_id: AnalyzerId,
    /// Analyzer configuration
    config: AnalyzerConfig,
    /// Complexity thresholds
    thresholds: ComplexityThresholds,
    /// Languages this analyzer supports
    supported_languages: HashSet<Language>,
}

impl ComplexityAnalyzer {
    /// Create a new complexity analyzer with default thresholds
    pub fn new() -> Self {
        let mut supported_languages = HashSet::new();
        supported_languages.insert(Language::Rust);
        supported_languages.insert(Language::TypeScript);
        supported_languages.insert(Language::JavaScript);
        supported_languages.insert(Language::Python);

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            thresholds: ComplexityThresholds::default(),
            supported_languages,
        }
    }

    /// Create a complexity analyzer with custom thresholds
    pub fn with_thresholds(thresholds: ComplexityThresholds) -> Self {
        let mut analyzer = Self::new();
        analyzer.thresholds = thresholds;
        analyzer
    }

    /// Analyze functions for complexity violations
    fn analyze_function_complexity(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        let functions = self.extract_functions(&context.source_code);

        for func in functions {
            // Check cyclomatic complexity
            if func.cyclomatic_complexity > self.thresholds.max_cyclomatic {
                let mut violation = Violation::new(
                    ViolationSeverity::Warning,
                    format!(
                        "Function '{}' has cyclomatic complexity of {} (max: {})",
                        func.name, func.cyclomatic_complexity, self.thresholds.max_cyclomatic
                    ),
                    "complexity_cyclomatic".to_string(),
                );
                violation.suggestion = Some("Consider breaking this function into smaller functions".to_string());
                violation.details = Some(format!("Function: {} at line {}", func.name, func.start_line));
                violations.push(violation);
            }

            // Check function length
            if func.line_count > self.thresholds.max_function_lines {
                let mut violation = Violation::new(
                    ViolationSeverity::Info,
                    format!(
                        "Function '{}' is {} lines long (max: {})",
                        func.name, func.line_count, self.thresholds.max_function_lines
                    ),
                    "complexity_length".to_string(),
                );
                violation.suggestion = Some("Consider breaking this function into smaller functions".to_string());
                violation.details = Some(format!("Function: {} at line {}", func.name, func.start_line));
                violations.push(violation);
            }

            // Check nesting depth
            if func.nesting_depth > self.thresholds.max_nesting_depth {
                let mut violation = Violation::new(
                    ViolationSeverity::Warning,
                    format!(
                        "Function '{}' has nesting depth of {} (max: {})",
                        func.name, func.nesting_depth, self.thresholds.max_nesting_depth
                    ),
                    "complexity_nesting".to_string(),
                );
                violation.suggestion = Some("Consider extracting nested logic into separate functions".to_string());
                violation.details = Some(format!("Function: {} at line {}", func.name, func.start_line));
                violations.push(violation);
            }
        }

        violations
    }

    /// Extract functions and their complexity metrics from code
    fn extract_functions(&self, code: &str) -> Vec<FunctionComplexity> {
        let mut functions = Vec::new();
        let lines: Vec<&str> = code.lines().collect();
        let mut current_function: Option<(String, u32)> = None;
        let mut brace_depth = 0;
        let mut in_function = false;

        for (line_num, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            let line_number = (line_num + 1) as u32;

            // Detect function start
            if let Some(func_name) = self.extract_function_start(trimmed) {
                current_function = Some((func_name, line_number));
                brace_depth = 0;
                in_function = true;
                continue;
            }

            if in_function {
                // Count opening braces
                brace_depth += trimmed.matches('{').count() as i32;
                brace_depth -= trimmed.matches('}').count() as i32;

                // End of function
                if brace_depth <= 0 {
                    if let Some((func_name, start_line)) = current_function.take() {
                        let func_lines = &lines[(start_line - 1) as usize..=line_num];
                        let complexity = self.calculate_complexity(func_lines);
                        
                        functions.push(FunctionComplexity {
                            name: func_name,
                            line_count: (line_number - start_line + 1),
                            cyclomatic_complexity: complexity.0,
                            nesting_depth: complexity.1,
                            start_line,
                        });
                    }
                    in_function = false;
                }
            }
        }

        functions
    }

    /// Extract function name from a line that starts a function
    fn extract_function_start(&self, line: &str) -> Option<String> {
        // Rust function
        if line.contains("fn ") {
            if let Some(start) = line.find("fn ") {
                let after_fn = &line[start + 3..];
                if let Some(paren) = after_fn.find('(') {
                    let name = after_fn[..paren].trim();
                    if !name.is_empty() {
                        return Some(name.to_string());
                    }
                }
            }
        }

        // JavaScript/TypeScript function
        if line.contains("function ") {
            if let Some(start) = line.find("function ") {
                let after_function = &line[start + 9..];
                if let Some(paren) = after_function.find('(') {
                    let name = after_function[..paren].trim();
                    if !name.is_empty() {
                        return Some(name.to_string());
                    }
                }
            }
        }

        // Python function
        if line.starts_with("def ") {
            let after_def = &line[4..];
            if let Some(paren) = after_def.find('(') {
                let name = after_def[..paren].trim();
                if !name.is_empty() {
                    return Some(name.to_string());
                }
            }
        }

        None
    }

    /// Calculate cyclomatic complexity and max nesting depth for a function
    fn calculate_complexity(&self, func_lines: &[&str]) -> (u32, u32) {
        let mut cyclomatic = 1; // Base complexity
        let mut max_nesting = 0;
        let mut current_nesting = 0;

        for line in func_lines {
            let trimmed = line.trim();

            // Count decision points for cyclomatic complexity
            cyclomatic += trimmed.matches("if ").count() as u32;
            cyclomatic += trimmed.matches("else if ").count() as u32;
            cyclomatic += trimmed.matches("while ").count() as u32;
            cyclomatic += trimmed.matches("for ").count() as u32;
            cyclomatic += trimmed.matches("match ").count() as u32;
            cyclomatic += trimmed.matches("case ").count() as u32;
            cyclomatic += trimmed.matches("&&").count() as u32;
            cyclomatic += trimmed.matches("||").count() as u32;
            cyclomatic += trimmed.matches("catch ").count() as u32;

            // Track nesting depth
            let open_braces = trimmed.matches('{').count() as i32;
            let close_braces = trimmed.matches('}').count() as i32;
            
            current_nesting += open_braces;
            max_nesting = max_nesting.max(current_nesting as u32);
            current_nesting -= close_braces;
            current_nesting = current_nesting.max(0);
        }

        (cyclomatic, max_nesting)
    }
}

impl Default for ComplexityAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer for ComplexityAnalyzer {
    fn id(&self) -> &AnalyzerId {
        &self.analyzer_id
    }

    fn name(&self) -> &str {
        "Complexity Analyzer"
    }

    fn description(&self) -> &str {
        "Measures code complexity metrics and identifies functions that exceed thresholds"
    }

    fn version(&self) -> &str {
        "1.0.0"
    }

    fn capabilities(&self) -> AnalyzerCapabilities {
        AnalyzerCapabilities {
            supported_languages: self.supported_languages.iter().cloned().collect(),
            supports_incremental: false,
            supports_parallel: true,
            performance_cost: 3, // Medium cost due to complexity calculations
            categories: vec!["complexity".to_string(), "metrics".to_string(), "quality".to_string()],
            config_schema: None,
        }
    }

    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
        self.config = config.clone();
        tracing::info!("Complexity analyzer initialized with thresholds: {:?}", self.thresholds);
        Ok(())
    }

    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
        let start_time = std::time::Instant::now();

        // Check if this analyzer supports the language
        if !self.supported_languages.contains(&context.language) {
            return Ok(AnalysisResult::new(self.id().clone()));
        }

        let violations = self.analyze_function_complexity(context);
        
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
        tracing::info!("Complexity analyzer shutting down");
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
    fn test_complexity_analyzer_creation() {
        let analyzer = ComplexityAnalyzer::new();
        assert_eq!(analyzer.name(), "Complexity Analyzer");
        assert_eq!(analyzer.version(), "1.0.0");
    }

    #[test]
    fn test_custom_thresholds() {
        let thresholds = ComplexityThresholds {
            max_cyclomatic: 5,
            max_function_lines: 25,
            max_nesting_depth: 3,
        };
        let analyzer = ComplexityAnalyzer::with_thresholds(thresholds.clone());
        assert_eq!(analyzer.thresholds.max_cyclomatic, 5);
        assert_eq!(analyzer.thresholds.max_function_lines, 25);
        assert_eq!(analyzer.thresholds.max_nesting_depth, 3);
    }

    #[test]
    fn test_function_extraction() {
        let analyzer = ComplexityAnalyzer::new();
        
        let code = r#"
fn simple_function() {
    println!("Hello");
}

fn complex_function() {
    if condition {
        if nested {
            for i in 0..10 {
                match value {
                    Some(x) => println!("{}", x),
                    None => return,
                }
            }
        }
    }
}
"#;
        
        let functions = analyzer.extract_functions(code);
        assert_eq!(functions.len(), 2);
        
        let simple = functions.iter().find(|f| f.name == "simple_function").unwrap();
        assert_eq!(simple.cyclomatic_complexity, 1);
        
        let complex = functions.iter().find(|f| f.name == "complex_function").unwrap();
        assert!(complex.cyclomatic_complexity > 1);
        assert!(complex.nesting_depth > 0);
    }

    #[test]
    fn test_complexity_analysis() {
        let mut analyzer = ComplexityAnalyzer::with_thresholds(ComplexityThresholds {
            max_cyclomatic: 2,
            max_function_lines: 10,
            max_nesting_depth: 2,
        });
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();

        let code = r#"
fn overly_complex_function() {
    if a {
        if b {
            if c {
                for i in items {
                    match i {
                        Some(x) => {
                            if x > 0 {
                                println!("Complex logic here");
                            }
                        }
                        None => continue,
                    }
                }
            }
        }
    }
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
        assert!(!result.violations.is_empty());
        
        // Should have violations for cyclomatic complexity and nesting depth
        let has_cyclomatic = result.violations.iter().any(|v| v.rule_name.contains("cyclomatic"));
        let has_nesting = result.violations.iter().any(|v| v.rule_name.contains("nesting"));
        
        assert!(has_cyclomatic || has_nesting);
    }
}