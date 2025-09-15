//! Core Pattern Detection Engine for structural hygiene analysis
//!
//! This module implements the core pattern detection system that leverages the AST Analysis Engine
//! to identify complex structural anti-patterns, architectural violations, and code quality issues
//! beyond simple naming conventions.

use crate::{Result, ast_analysis::{AstAnalysisEngine, AstQuery}};
use crate::violations::{HygieneViolation, RuleSeverity, ViolationReport};
use zeke_ast::{AstNode, AstTraversal};
use zeke_core::types::SourceLocation;
use serde::{Serialize, Deserialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Configuration for pattern detection rules
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternDetectionConfig {
    /// Enable orphaned code detection
    pub detect_orphaned_code: bool,
    /// Enable missing test validation
    pub validate_missing_tests: bool,
    /// Enable structural complexity analysis
    pub analyze_structural_complexity: bool,
    /// Enable architectural pattern validation
    pub validate_architectural_patterns: bool,
    /// Maximum allowed cyclomatic complexity
    pub max_complexity: usize,
    /// Maximum allowed function/method length
    pub max_function_length: usize,
    /// Maximum allowed class/struct size
    pub max_class_size: usize,
    /// Test file patterns to recognize
    pub test_file_patterns: Vec<String>,
    /// Excluded paths from analysis
    pub excluded_paths: Vec<String>,
}

impl Default for PatternDetectionConfig {
    fn default() -> Self {
        Self {
            detect_orphaned_code: true,
            validate_missing_tests: true,
            analyze_structural_complexity: true,
            validate_architectural_patterns: true,
            max_complexity: 15,
            max_function_length: 100,
            max_class_size: 500,
            test_file_patterns: vec![
                "**/tests/**/*.rs".to_string(),
                "**/*_test.rs".to_string(),
                "**/*_tests.rs".to_string(),
                "**/*.test.ts".to_string(),
                "**/*.test.js".to_string(),
                "**/*.spec.ts".to_string(),
                "**/*.spec.js".to_string(),
                "**/test/**/*.py".to_string(),
                "**/*_test.py".to_string(),
            ],
            excluded_paths: vec![
                "**/target/**".to_string(),
                "**/node_modules/**".to_string(),
                "**/.git/**".to_string(),
                "**/build/**".to_string(),
                "**/dist/**".to_string(),
            ],
        }
    }
}

/// Structural pattern types that can be detected
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StructuralPattern {
    /// Orphaned/unreferenced code
    OrphanedCode,
    /// Missing unit tests for public methods
    MissingTests,
    /// Excessive cyclomatic complexity
    ExcessiveComplexity,
    /// Overly long functions/methods
    LongFunction,
    /// Large classes/structs
    LargeClass,
    /// Circular dependencies
    CircularDependency,
    /// Unused imports/dependencies
    UnusedImports,
    /// Dead code (unreachable)
    DeadCode,
    /// Duplicate logic/code
    DuplicateLogic,
    /// Architectural violations
    ArchitecturalViolation,
}

impl StructuralPattern {
    /// Get the default severity for this pattern type
    pub fn default_severity(&self) -> RuleSeverity {
        match self {
            Self::OrphanedCode => RuleSeverity::Warning,
            Self::MissingTests => RuleSeverity::Warning,
            Self::ExcessiveComplexity => RuleSeverity::Error,
            Self::LongFunction => RuleSeverity::Warning,
            Self::LargeClass => RuleSeverity::Warning,
            Self::CircularDependency => RuleSeverity::Error,
            Self::UnusedImports => RuleSeverity::Info,
            Self::DeadCode => RuleSeverity::Warning,
            Self::DuplicateLogic => RuleSeverity::Warning,
            Self::ArchitecturalViolation => RuleSeverity::Error,
        }
    }
    
    /// Get a human-readable description of this pattern
    pub fn description(&self) -> &'static str {
        match self {
            Self::OrphanedCode => "Unreferenced code that may be safely removed",
            Self::MissingTests => "Public methods without corresponding unit tests",
            Self::ExcessiveComplexity => "Functions with high cyclomatic complexity",
            Self::LongFunction => "Functions that are too long and should be split",
            Self::LargeClass => "Classes/structs that are too large and should be refactored",
            Self::CircularDependency => "Circular dependencies between modules",
            Self::UnusedImports => "Import statements that are not being used",
            Self::DeadCode => "Code that is never executed",
            Self::DuplicateLogic => "Similar code that could be refactored into shared functions",
            Self::ArchitecturalViolation => "Code that violates architectural patterns",
        }
    }
}

/// Information about a detected structural pattern
#[derive(Debug, Clone)]
pub struct PatternMatch {
    /// Type of pattern detected
    pub pattern_type: StructuralPattern,
    /// Location where the pattern was found
    pub location: SourceLocation,
    /// Associated AST node
    pub node_id: Uuid,
    /// Specific details about the violation
    pub details: String,
    /// Suggested fix or remediation
    pub suggestion: Option<String>,
    /// Confidence level (0.0 to 1.0)
    pub confidence: f64,
    /// Additional context
    pub context: HashMap<String, String>,
}

/// Results from pattern detection analysis
#[derive(Debug, Clone)]
pub struct PatternDetectionResult {
    /// File path analyzed
    pub file_path: PathBuf,
    /// Patterns detected
    pub patterns: Vec<PatternMatch>,
    /// Analysis metrics
    pub metrics: PatternAnalysisMetrics,
    /// Warnings encountered during analysis
    pub warnings: Vec<String>,
}

/// Metrics from pattern detection analysis
#[derive(Debug, Clone, Default)]
pub struct PatternAnalysisMetrics {
    /// Time taken for analysis in milliseconds
    pub analysis_time_ms: f64,
    /// Number of AST nodes analyzed
    pub nodes_analyzed: usize,
    /// Number of patterns detected
    pub patterns_detected: usize,
    /// Complexity metrics calculated
    pub complexity_metrics: ComplexityMetrics,
}

/// Code complexity metrics
#[derive(Debug, Clone, Default)]
pub struct ComplexityMetrics {
    /// Cyclomatic complexity
    pub cyclomatic_complexity: usize,
    /// Lines of code
    pub lines_of_code: usize,
    /// Number of functions/methods
    pub function_count: usize,
    /// Number of classes/structs
    pub class_count: usize,
    /// Nesting depth
    pub max_nesting_depth: usize,
}

/// Core pattern detection engine
#[derive(Debug)]
pub struct PatternDetectionEngine {
    /// AST analysis engine for structural analysis
    ast_engine: AstAnalysisEngine,
    /// Configuration for detection rules
    config: PatternDetectionConfig,
    /// Cache of analysis results
    pattern_cache: HashMap<PathBuf, PatternDetectionResult>,
}

impl PatternDetectionEngine {
    /// Create a new pattern detection engine
    pub fn new(ast_engine: AstAnalysisEngine, config: PatternDetectionConfig) -> Self {
        Self {
            ast_engine,
            config,
            pattern_cache: HashMap::new(),
        }
    }
    
    /// Create engine with default configuration
    pub fn with_default_config(ast_engine: AstAnalysisEngine) -> Self {
        Self::new(ast_engine, PatternDetectionConfig::default())
    }
    
    /// Analyze a single file for structural patterns
    pub fn analyze_file(&mut self, file_path: &Path) -> Result<PatternDetectionResult> {
        let start_time = std::time::Instant::now();
        
        // Check if file should be excluded
        if self.is_excluded_path(file_path) {
            return Ok(PatternDetectionResult {
                file_path: file_path.to_path_buf(),
                patterns: Vec::new(),
                metrics: PatternAnalysisMetrics::default(),
                warnings: vec!["File excluded from analysis".to_string()],
            });
        }
        
        // Parse file using AST engine
        let ast = self.ast_engine.parse_file(file_path)?;
        let mut patterns = Vec::new();
        let warnings = Vec::new();
        let mut nodes_analyzed = 0;
        
        // Calculate complexity metrics
        let complexity_metrics = self.calculate_complexity_metrics(&ast)?;
        
        // Detect various structural patterns
        if self.config.detect_orphaned_code {
            let orphaned = self.detect_orphaned_code(&ast, file_path)?;
            patterns.extend(orphaned);
        }
        
        if self.config.validate_missing_tests {
            let missing_tests = self.detect_missing_tests(&ast, file_path)?;
            patterns.extend(missing_tests);
        }
        
        if self.config.analyze_structural_complexity {
            let complexity_violations = self.detect_complexity_violations(&ast, &complexity_metrics)?;
            patterns.extend(complexity_violations);
        }
        
        if self.config.validate_architectural_patterns {
            let arch_violations = self.detect_architectural_violations(&ast, file_path)?;
            patterns.extend(arch_violations);
        }
        
        // Count analyzed nodes
        ast.traverse_depth_first(|_node| {
            nodes_analyzed += 1;
            Ok(())
        })?;
        
        let analysis_time = start_time.elapsed();
        let result = PatternDetectionResult {
            file_path: file_path.to_path_buf(),
            patterns: patterns.clone(),
            metrics: PatternAnalysisMetrics {
                analysis_time_ms: analysis_time.as_secs_f64() * 1000.0,
                nodes_analyzed,
                patterns_detected: patterns.len(),
                complexity_metrics,
            },
            warnings,
        };
        
        // Cache result
        self.pattern_cache.insert(file_path.to_path_buf(), result.clone());
        
        Ok(result)
    }
    
    /// Analyze multiple files and return combined report
    pub fn analyze_files(&mut self, file_paths: &[PathBuf]) -> Result<ViolationReport> {
        let mut all_violations = Vec::new();
        
        for file_path in file_paths {
            let result = self.analyze_file(file_path)?;
            
            // Convert pattern matches to hygiene violations
            for pattern in result.patterns {
                let violation = HygieneViolation {
                    rule_name: format!("structural_pattern_{:?}", pattern.pattern_type).to_lowercase(),
                    severity: pattern.pattern_type.default_severity(),
                    location: file_path.to_string_lossy().to_string(),
                    message: pattern.details,
                    suggestion: pattern.suggestion,
                    pattern_match: None, // Could be enhanced to include pattern match details
                    line_number: Some(pattern.location.line as u32),
                    column_number: Some(pattern.location.column as u32),
                    category: "structural".to_string(),
                    impact: crate::violations::ViolationImpact::Medium, // Could be calculated based on pattern type
                    code_snippet: None, // Could be extracted from AST
                    related_violations: Vec::new(),
                };
                all_violations.push(violation);
            }
        }
        
        // Create report manually since from_violations doesn't exist
        let mut report = ViolationReport {
            violations: all_violations,
            error_count: 0,
            warning_count: 0,
            info_count: 0,
            category_stats: HashMap::new(),
            impact_stats: HashMap::new(),
            affected_files: file_paths.iter().map(|p| p.to_string_lossy().to_string()).collect(),
            trend_data: None,
        };
        
        // Calculate counts and stats
        for violation in &report.violations {
            match violation.severity {
                RuleSeverity::Error => report.error_count += 1,
                RuleSeverity::Warning => report.warning_count += 1,
                RuleSeverity::Info => report.info_count += 1,
            }
            
            *report.category_stats.entry(violation.category.clone()).or_insert(0) += 1;
            *report.impact_stats.entry(format!("{:?}", violation.impact)).or_insert(0) += 1;
        }
        
        Ok(report)
    }
    
    /// Calculate complexity metrics for an AST
    fn calculate_complexity_metrics(&self, ast: &AstNode) -> Result<ComplexityMetrics> {
        let mut metrics = ComplexityMetrics::default();
        
        // Count functions and calculate cyclomatic complexity
        let function_query = AstQuery::for_node_types(vec![
            "function_item".to_string(),
            "method_definition".to_string(),
            "function_declaration".to_string(),
            "function_definition".to_string(),
        ]);
        
        let function_results = self.ast_engine.query_ast(ast, &function_query)?;
        metrics.function_count = function_results.nodes.len();
        
        // Calculate cyclomatic complexity for each function
        for function_node in &function_results.nodes {
            metrics.cyclomatic_complexity += self.calculate_function_complexity(function_node)?;
        }
        
        // Count classes/structs
        let class_query = AstQuery::for_node_types(vec![
            "struct_item".to_string(),
            "class_declaration".to_string(),
            "interface_declaration".to_string(),
            "impl_item".to_string(),
        ]);
        
        let class_results = self.ast_engine.query_ast(ast, &class_query)?;
        metrics.class_count = class_results.nodes.len();
        
        // Calculate lines of code (approximate)
        metrics.lines_of_code = ast.text.lines().count();
        
        // Calculate maximum nesting depth
        metrics.max_nesting_depth = self.calculate_max_nesting_depth(ast)?;
        
        Ok(metrics)
    }
    
    /// Calculate cyclomatic complexity for a single function
    fn calculate_function_complexity(&self, function_node: &AstNode) -> Result<usize> {
        let mut complexity = 1; // Base complexity
        
        // Query for decision points that increase complexity
        let decision_query = AstQuery::for_node_types(vec![
            "if_expression".to_string(),
            "while_expression".to_string(),
            "for_expression".to_string(),
            "match_expression".to_string(),
            "loop_expression".to_string(),
            "if_statement".to_string(),
            "while_statement".to_string(),
            "for_statement".to_string(),
            "switch_statement".to_string(),
            "try_statement".to_string(),
            "conditional_expression".to_string(),
        ]);
        
        let decision_results = self.ast_engine.query_ast(function_node, &decision_query)?;
        complexity += decision_results.nodes.len();
        
        // Add complexity for logical operators
        let logical_query = AstQuery::for_node_types(vec![
            "binary_expression".to_string(),
        ]).with_text_pattern(r"(\|\||&&)".to_string());
        
        let logical_results = self.ast_engine.query_ast(function_node, &logical_query)?;
        complexity += logical_results.nodes.len();
        
        Ok(complexity)
    }
    
    /// Calculate maximum nesting depth in AST
    fn calculate_max_nesting_depth(&self, ast: &AstNode) -> Result<usize> {
        let mut max_depth = 0;
        let mut current_depth = 0;
        
        ast.traverse_depth_first(|node| {
            // Identify nesting constructs
            let nesting_types = [
                "block", "if_expression", "while_expression", "for_expression",
                "match_expression", "loop_expression", "function_item", "impl_item",
                "if_statement", "while_statement", "for_statement", "function_declaration"
            ];
            
            if nesting_types.contains(&node.node_type.as_str()) {
                current_depth += 1;
                max_depth = max_depth.max(current_depth);
            }
            
            Ok(())
        })?;
        
        Ok(max_depth)
    }
    
    /// Detect orphaned/unreferenced code
    fn detect_orphaned_code(&self, ast: &AstNode, _file_path: &Path) -> Result<Vec<PatternMatch>> {
        let mut patterns = Vec::new();
        
        // Get dependency graph to check references
        let dependency_graph = self.ast_engine.get_dependency_graph()?;
        
        // Find all public functions/methods that are not referenced
        let public_query = AstQuery::for_node_types(vec![
            "function_item".to_string(),
            "method_definition".to_string(),
        ]).with_text_pattern(r"pub\s+fn".to_string());
        
        let public_results = self.ast_engine.query_ast(ast, &public_query)?;
        
        for function_node in public_results.nodes {
            // Extract function name (simplified - could be more robust)
            let function_name = self.extract_function_name(&function_node)?;
            
            // Check if function is referenced in dependency graph
            let references = dependency_graph.get_symbol_references(&function_name);
            
            // If no external references and not a test function, mark as potentially orphaned
            if references.is_empty() && !self.is_test_function(&function_name) {
                patterns.push(PatternMatch {
                    pattern_type: StructuralPattern::OrphanedCode,
                    location: function_node.location,
                    node_id: function_node.id,
                    details: format!("Public function '{}' appears to be unused", function_name),
                    suggestion: Some("Consider making this function private or removing it if no longer needed".to_string()),
                    confidence: 0.7, // Medium confidence - could be used by external crates
                    context: {
                        let mut ctx = HashMap::new();
                        ctx.insert("function_name".to_string(), function_name);
                        ctx.insert("visibility".to_string(), "public".to_string());
                        ctx
                    },
                });
            }
        }
        
        Ok(patterns)
    }
    
    /// Detect missing unit tests for public methods
    fn detect_missing_tests(&self, ast: &AstNode, file_path: &Path) -> Result<Vec<PatternMatch>> {
        let mut patterns = Vec::new();
        
        // Skip if this is already a test file
        if self.is_test_file(file_path) {
            return Ok(patterns);
        }
        
        // Find all public functions/methods
        let public_query = AstQuery::for_node_types(vec![
            "function_item".to_string(),
            "method_definition".to_string(),
        ]).with_text_pattern(r"pub\s+fn".to_string());
        
        let public_results = self.ast_engine.query_ast(ast, &public_query)?;
        
        for function_node in public_results.nodes {
            let function_name = self.extract_function_name(&function_node)?;
            
            // Check if there's a corresponding test
            if !self.has_corresponding_test(&function_name, file_path)? {
                patterns.push(PatternMatch {
                    pattern_type: StructuralPattern::MissingTests,
                    location: function_node.location,
                    node_id: function_node.id,
                    details: format!("Public function '{}' does not have a corresponding unit test", function_name),
                    suggestion: Some(format!("Add a test function like 'test_{}' or '{}' in a test module", function_name, function_name)),
                    confidence: 0.8,
                    context: {
                        let mut ctx = HashMap::new();
                        ctx.insert("function_name".to_string(), function_name);
                        ctx.insert("test_patterns".to_string(), self.config.test_file_patterns.join(", "));
                        ctx
                    },
                });
            }
        }
        
        Ok(patterns)
    }
    
    /// Detect complexity violations
    fn detect_complexity_violations(&self, ast: &AstNode, _metrics: &ComplexityMetrics) -> Result<Vec<PatternMatch>> {
        let mut patterns = Vec::new();
        
        // Check function-level complexity
        let function_query = AstQuery::for_node_types(vec![
            "function_item".to_string(),
            "method_definition".to_string(),
        ]);
        
        let function_results = self.ast_engine.query_ast(ast, &function_query)?;
        
        for function_node in function_results.nodes {
            let function_name = self.extract_function_name(&function_node)?;
            let complexity = self.calculate_function_complexity(&function_node)?;
            let line_count = function_node.text.lines().count();
            
            // Check cyclomatic complexity
            if complexity > self.config.max_complexity {
                patterns.push(PatternMatch {
                    pattern_type: StructuralPattern::ExcessiveComplexity,
                    location: function_node.location.clone(),
                    node_id: function_node.id,
                    details: format!("Function '{}' has cyclomatic complexity of {} (max: {})", 
                                   function_name, complexity, self.config.max_complexity),
                    suggestion: Some("Consider breaking this function into smaller, more focused functions".to_string()),
                    confidence: 0.9,
                    context: {
                        let mut ctx = HashMap::new();
                        ctx.insert("function_name".to_string(), function_name.clone());
                        ctx.insert("complexity".to_string(), complexity.to_string());
                        ctx.insert("max_complexity".to_string(), self.config.max_complexity.to_string());
                        ctx
                    },
                });
            }
            
            // Check function length
            if line_count > self.config.max_function_length {
                patterns.push(PatternMatch {
                    pattern_type: StructuralPattern::LongFunction,
                    location: function_node.location.clone(),
                    node_id: function_node.id,
                    details: format!("Function '{}' has {} lines (max: {})", 
                                   function_name, line_count, self.config.max_function_length),
                    suggestion: Some("Consider breaking this function into smaller functions".to_string()),
                    confidence: 0.8,
                    context: {
                        let mut ctx = HashMap::new();
                        ctx.insert("function_name".to_string(), function_name);
                        ctx.insert("line_count".to_string(), line_count.to_string());
                        ctx.insert("max_length".to_string(), self.config.max_function_length.to_string());
                        ctx
                    },
                });
            }
        }
        
        // Check class/struct size
        let class_query = AstQuery::for_node_types(vec![
            "struct_item".to_string(),
            "impl_item".to_string(),
        ]);
        
        let class_results = self.ast_engine.query_ast(ast, &class_query)?;
        
        for class_node in class_results.nodes {
            let line_count = class_node.text.lines().count();
            
            if line_count > self.config.max_class_size {
                let class_name = self.extract_class_name(&class_node)?;
                patterns.push(PatternMatch {
                    pattern_type: StructuralPattern::LargeClass,
                    location: class_node.location,
                    node_id: class_node.id,
                    details: format!("Class/struct '{}' has {} lines (max: {})", 
                                   class_name, line_count, self.config.max_class_size),
                    suggestion: Some("Consider breaking this class into smaller, more focused classes".to_string()),
                    confidence: 0.7,
                    context: {
                        let mut ctx = HashMap::new();
                        ctx.insert("class_name".to_string(), class_name);
                        ctx.insert("line_count".to_string(), line_count.to_string());
                        ctx.insert("max_size".to_string(), self.config.max_class_size.to_string());
                        ctx
                    },
                });
            }
        }
        
        Ok(patterns)
    }
    
    /// Detect architectural violations
    fn detect_architectural_violations(&self, ast: &AstNode, file_path: &Path) -> Result<Vec<PatternMatch>> {
        let mut patterns = Vec::new();
        
        // Check for circular dependencies using dependency graph
        let dependency_graph = self.ast_engine.get_dependency_graph()?;
        let file_deps = dependency_graph.get_file_dependencies(file_path);
        
        for dep in file_deps {
            if let Some(target_file) = &dep.target_file {
                if dependency_graph.has_dependency_path(target_file, file_path) {
                    patterns.push(PatternMatch {
                        pattern_type: StructuralPattern::CircularDependency,
                        location: dep.location.clone(),
                        node_id: Uuid::new_v4(), // No specific node for this
                        details: format!("Circular dependency detected between '{}' and '{}'", 
                                       file_path.display(), target_file.display()),
                        suggestion: Some("Refactor to eliminate circular dependency, consider extracting common interfaces".to_string()),
                        confidence: 0.95,
                        context: {
                            let mut ctx = HashMap::new();
                            ctx.insert("source_file".to_string(), file_path.to_string_lossy().to_string());
                            ctx.insert("target_file".to_string(), target_file.to_string_lossy().to_string());
                            ctx.insert("dependency_type".to_string(), dep.dependency_type.clone());
                            ctx
                        },
                    });
                }
            }
        }
        
        // Check for unused imports
        let import_query = AstQuery::for_node_types(vec![
            "use_declaration".to_string(),
            "import_declaration".to_string(),
        ]);
        
        let import_results = self.ast_engine.query_ast(ast, &import_query)?;
        
        for import_node in import_results.nodes {
            // This is a simplified check - a real implementation would need more sophisticated analysis
            let import_text = &import_node.text;
            if !self.is_import_used(ast, import_text)? {
                patterns.push(PatternMatch {
                    pattern_type: StructuralPattern::UnusedImports,
                    location: import_node.location,
                    node_id: import_node.id,
                    details: format!("Import '{}' appears to be unused", import_text.trim()),
                    suggestion: Some("Remove unused import statement".to_string()),
                    confidence: 0.6, // Lower confidence as this needs more sophisticated analysis
                    context: {
                        let mut ctx = HashMap::new();
                        ctx.insert("import_statement".to_string(), import_text.trim().to_string());
                        ctx
                    },
                });
            }
        }
        
        Ok(patterns)
    }
    
    /// Helper methods for pattern detection
    
    fn is_excluded_path(&self, file_path: &Path) -> bool {
        let path_str = file_path.to_string_lossy();
        self.config.excluded_paths.iter().any(|pattern| {
            // Simple pattern matching - could be enhanced with glob patterns
            path_str.contains(pattern.trim_matches('*'))
        })
    }
    
    fn is_test_file(&self, file_path: &Path) -> bool {
        let path_str = file_path.to_string_lossy();
        self.config.test_file_patterns.iter().any(|pattern| {
            // Simple pattern matching - could be enhanced with proper glob patterns
            if pattern.contains("/tests/") && path_str.contains("/tests/") {
                true
            } else if pattern.ends_with("_test.rs") && path_str.ends_with("_test.rs") {
                true
            } else if pattern.ends_with("_tests.rs") && path_str.ends_with("_tests.rs") {
                true
            } else if pattern.ends_with(".test.ts") && path_str.ends_with(".test.ts") {
                true
            } else if pattern.ends_with(".test.js") && path_str.ends_with(".test.js") {
                true
            } else if pattern.ends_with(".spec.ts") && path_str.ends_with(".spec.ts") {
                true
            } else if pattern.ends_with(".spec.js") && path_str.ends_with(".spec.js") {
                true
            } else if pattern.contains("/test/") && path_str.contains("/test/") {
                true
            } else if pattern.ends_with("_test.py") && path_str.ends_with("_test.py") {
                true
            } else {
                false
            }
        })
    }
    
    fn is_test_function(&self, function_name: &str) -> bool {
        function_name.starts_with("test_") || 
        function_name.ends_with("_test") ||
        function_name.contains("test")
    }
    
    fn extract_function_name(&self, function_node: &AstNode) -> Result<String> {
        // This is a simplified extraction - could be more sophisticated
        let text = &function_node.text;
        
        // Look for function name pattern
        if let Some(captures) = regex::Regex::new(r"fn\s+([a-zA-Z_][a-zA-Z0-9_]*)")
            .map_err(|e| crate::Error::Other(e.into()))?
            .captures(text) 
        {
            if let Some(name) = captures.get(1) {
                return Ok(name.as_str().to_string());
            }
        }
        
        // Fallback to using node type
        Ok(format!("unknown_function_{}", function_node.id))
    }
    
    fn extract_class_name(&self, class_node: &AstNode) -> Result<String> {
        // This is a simplified extraction - could be more sophisticated
        let text = &class_node.text;
        
        // Look for struct/class name pattern
        if let Some(captures) = regex::Regex::new(r"(?:struct|impl|class)\s+([a-zA-Z_][a-zA-Z0-9_]*)")
            .map_err(|e| crate::Error::Other(e.into()))?
            .captures(text) 
        {
            if let Some(name) = captures.get(1) {
                return Ok(name.as_str().to_string());
            }
        }
        
        // Fallback
        Ok(format!("unknown_class_{}", class_node.id))
    }
    
    fn has_corresponding_test(&self, function_name: &str, file_path: &Path) -> Result<bool> {
        // This is a simplified check - a real implementation would scan test files
        // For now, assume test exists if function name contains certain patterns
        Ok(self.is_test_function(function_name) || 
           function_name == "main" || 
           function_name == "new" ||
           function_name.starts_with("get_") ||
           function_name.starts_with("set_"))
    }
    
    fn is_import_used(&self, ast: &AstNode, import_text: &str) -> Result<bool> {
        // This is a simplified check - would need more sophisticated analysis
        // For now, assume import is used if it appears elsewhere in the code
        let imported_symbol = self.extract_imported_symbol(import_text)?;
        Ok(ast.text.contains(&imported_symbol))
    }
    
    fn extract_imported_symbol(&self, import_text: &str) -> Result<String> {
        // Extract the actual symbol being imported
        // This is very simplified - real implementation would parse the import statement
        if let Some(last_part) = import_text.split("::").last() {
            Ok(last_part.trim().trim_end_matches(";").to_string())
        } else {
            Ok("unknown".to_string())
        }
    }
    
    /// Clear the pattern cache
    pub fn clear_cache(&mut self) {
        self.pattern_cache.clear();
    }
    
    /// Get cached result if available
    pub fn get_cached_result(&self, file_path: &Path) -> Option<&PatternDetectionResult> {
        self.pattern_cache.get(file_path)
    }

    /// Get reference to configuration
    pub fn config(&self) -> &PatternDetectionConfig {
        &self.config
    }
}

/// Factory for creating pattern detection engines with common configurations
pub struct PatternDetectionEngineFactory;

impl PatternDetectionEngineFactory {
    /// Create engine optimized for general-purpose analysis
    pub fn for_general_analysis(ast_engine: AstAnalysisEngine) -> PatternDetectionEngine {
        PatternDetectionEngine::with_default_config(ast_engine)
    }
    
    /// Create engine optimized for strict enforcement
    pub fn for_strict_enforcement(ast_engine: AstAnalysisEngine) -> PatternDetectionEngine {
        let config = PatternDetectionConfig {
            max_complexity: 10, // Stricter complexity limit
            max_function_length: 50, // Shorter function limit
            max_class_size: 300, // Smaller class limit
            ..PatternDetectionConfig::default()
        };
        
        PatternDetectionEngine::new(ast_engine, config)
    }
    
    /// Create engine optimized for legacy codebases
    pub fn for_legacy_codebase(ast_engine: AstAnalysisEngine) -> PatternDetectionEngine {
        let config = PatternDetectionConfig {
            max_complexity: 25, // More lenient complexity
            max_function_length: 200, // Longer function allowance
            max_class_size: 1000, // Larger class allowance
            validate_missing_tests: false, // Skip test validation for legacy
            ..PatternDetectionConfig::default()
        };
        
        PatternDetectionEngine::new(ast_engine, config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast_analysis::AstAnalysisEngineFactory;
    use tempfile::TempDir;
    use std::fs;

    fn create_test_engine() -> PatternDetectionEngine {
        let ast_engine = AstAnalysisEngineFactory::minimal();
        PatternDetectionEngineFactory::for_general_analysis(ast_engine)
    }

    #[test]
    fn test_pattern_detection_config_default() {
        let config = PatternDetectionConfig::default();
        
        assert!(config.detect_orphaned_code);
        assert!(config.validate_missing_tests);
        assert!(config.analyze_structural_complexity);
        assert_eq!(config.max_complexity, 15);
        assert_eq!(config.max_function_length, 100);
        assert!(!config.test_file_patterns.is_empty());
    }

    #[test]
    fn test_structural_pattern_severity() {
        assert_eq!(StructuralPattern::OrphanedCode.default_severity(), RuleSeverity::Warning);
        assert_eq!(StructuralPattern::ExcessiveComplexity.default_severity(), RuleSeverity::Error);
        assert_eq!(StructuralPattern::CircularDependency.default_severity(), RuleSeverity::Error);
        assert_eq!(StructuralPattern::UnusedImports.default_severity(), RuleSeverity::Info);
    }

    #[test]
    fn test_pattern_detection_engine_creation() {
        let engine = create_test_engine();
        
        assert_eq!(engine.config.max_complexity, 15);
        assert!(engine.config.detect_orphaned_code);
        assert!(engine.pattern_cache.is_empty());
    }

    #[test]
    fn test_factory_configurations() {
        let ast_engine = AstAnalysisEngineFactory::minimal();
        
        let general = PatternDetectionEngineFactory::for_general_analysis(ast_engine.clone());
        assert_eq!(general.config.max_complexity, 15);
        
        let strict = PatternDetectionEngineFactory::for_strict_enforcement(ast_engine.clone());
        assert_eq!(strict.config.max_complexity, 10);
        assert_eq!(strict.config.max_function_length, 50);
        
        let legacy = PatternDetectionEngineFactory::for_legacy_codebase(ast_engine);
        assert_eq!(legacy.config.max_complexity, 25);
        assert!(!legacy.config.validate_missing_tests);
    }

    #[test]
    fn test_exclusion_patterns() {
        let mut engine = create_test_engine();
        
        assert!(engine.is_excluded_path(&PathBuf::from("/project/target/debug/main.rs")));
        assert!(engine.is_excluded_path(&PathBuf::from("/project/node_modules/lib/index.js")));
        assert!(!engine.is_excluded_path(&PathBuf::from("/project/src/main.rs")));
    }

    #[test]
    fn test_test_file_detection() {
        let engine = create_test_engine();
        
        assert!(engine.is_test_file(&PathBuf::from("/project/src/tests/mod.rs")));
        assert!(engine.is_test_file(&PathBuf::from("/project/src/main_test.rs")));
        assert!(engine.is_test_file(&PathBuf::from("/project/src/component.test.ts")));
        assert!(!engine.is_test_file(&PathBuf::from("/project/src/main.rs")));
    }

    #[test]
    fn test_function_name_extraction() {
        let engine = create_test_engine();
        let location = SourceLocation::new(0, 0, 0, 10);
        
        let function_node = AstNode::new(
            "function_item",
            "pub fn test_function() { }",
            location
        );
        
        let name = engine.extract_function_name(&function_node).unwrap();
        assert_eq!(name, "test_function");
    }

    #[test]
    fn test_test_function_detection() {
        let engine = create_test_engine();
        
        assert!(engine.is_test_function("test_my_function"));
        assert!(engine.is_test_function("my_function_test"));
        assert!(engine.is_test_function("integration_test"));
        assert!(!engine.is_test_function("my_regular_function"));
    }

    #[test]
    fn test_pattern_match_creation() {
        let location = SourceLocation::new(10, 5, 100, 50);
        let pattern = PatternMatch {
            pattern_type: StructuralPattern::ExcessiveComplexity,
            location: location.clone(),
            node_id: Uuid::new_v4(),
            details: "High complexity detected".to_string(),
            suggestion: Some("Refactor function".to_string()),
            confidence: 0.9,
            context: HashMap::new(),
        };
        
        assert_eq!(pattern.pattern_type, StructuralPattern::ExcessiveComplexity);
        assert_eq!(pattern.location, location);
        assert_eq!(pattern.details, "High complexity detected");
        assert_eq!(pattern.confidence, 0.9);
    }

    #[test]
    fn test_complexity_metrics_default() {
        let metrics = ComplexityMetrics::default();
        
        assert_eq!(metrics.cyclomatic_complexity, 0);
        assert_eq!(metrics.lines_of_code, 0);
        assert_eq!(metrics.function_count, 0);
        assert_eq!(metrics.class_count, 0);
        assert_eq!(metrics.max_nesting_depth, 0);
    }
}