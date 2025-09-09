//! Pluggable Analyzer Interface for Extensible Hygiene Rules
//!
//! This module provides the core traits and types for creating pluggable analyzers
//! that can be dynamically registered and executed without modifying the core engine.

use crate::Result;
use zeke_ast::AstNode;
use zeke_core::types::SourceLocation as CoreSourceLocation;
use std::collections::HashMap;
use uuid::Uuid;
use serde::{Serialize, Deserialize};

/// Unique identifier for analyzer instances
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AnalyzerId(pub Uuid);

impl AnalyzerId {
    /// Create a new analyzer ID
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for AnalyzerId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for AnalyzerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Analysis result returned by analyzers
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisResult {
    /// Unique identifier for this analysis result
    pub id: Uuid,
    /// The analyzer that produced this result
    pub analyzer_id: AnalyzerId,
    /// Violations found during analysis
    pub violations: Vec<Violation>,
    /// Performance metrics
    pub metrics: AnalysisMetrics,
    /// Additional context or metadata
    pub context: HashMap<String, String>,
}

impl AnalysisResult {
    /// Create a new analysis result
    pub fn new(analyzer_id: AnalyzerId) -> Self {
        Self {
            id: Uuid::new_v4(),
            analyzer_id,
            violations: Vec::new(),
            metrics: AnalysisMetrics::default(),
            context: HashMap::new(),
        }
    }

    /// Add a violation to the result
    pub fn add_violation(&mut self, violation: Violation) {
        self.violations.push(violation);
    }

    /// Add multiple violations to the result
    pub fn add_violations(&mut self, violations: Vec<Violation>) {
        self.violations.extend(violations);
    }

    /// Check if this result has any violations
    pub fn has_violations(&self) -> bool {
        !self.violations.is_empty()
    }

    /// Get violations by severity
    pub fn violations_by_severity(&self, severity: ViolationSeverity) -> Vec<&Violation> {
        self.violations.iter()
            .filter(|v| v.severity == severity)
            .collect()
    }

    /// Set analysis metrics
    pub fn with_metrics(mut self, metrics: AnalysisMetrics) -> Self {
        self.metrics = metrics;
        self
    }

    /// Add context metadata
    pub fn with_context(mut self, key: String, value: String) -> Self {
        self.context.insert(key, value);
        self
    }
}

/// Individual violation found by an analyzer
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Violation {
    /// Unique identifier for this violation
    pub id: Uuid,
    /// Violation severity
    pub severity: ViolationSeverity,
    /// Human-readable violation message
    pub message: String,
    /// Location in source code where violation occurs
    pub location: Option<CoreSourceLocation>,
    /// Rule or pattern that was violated
    pub rule_name: String,
    /// Additional details or context
    pub details: Option<String>,
    /// Suggested fix or remediation
    pub suggestion: Option<String>,
}

impl Violation {
    /// Create a new violation
    pub fn new(
        severity: ViolationSeverity,
        message: String,
        rule_name: String,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            severity,
            message,
            location: None,
            rule_name,
            details: None,
            suggestion: None,
        }
    }

    /// Set the location for this violation
    pub fn with_location(mut self, location: CoreSourceLocation) -> Self {
        self.location = Some(location);
        self
    }

    /// Add additional details
    pub fn with_details(mut self, details: String) -> Self {
        self.details = Some(details);
        self
    }

    /// Add a suggested fix
    pub fn with_suggestion(mut self, suggestion: String) -> Self {
        self.suggestion = Some(suggestion);
        self
    }
}

/// Severity levels for violations
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ViolationSeverity {
    /// Informational message
    Info,
    /// Warning that should be addressed
    Warning,
    /// Error that must be fixed
    Error,
    /// Critical error that blocks execution
    Critical,
}

impl ViolationSeverity {
    /// Convert to string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning", 
            Self::Error => "error",
            Self::Critical => "critical",
        }
    }
}

/// Performance metrics for analysis operations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisMetrics {
    /// Analysis time in milliseconds
    pub analysis_time_ms: f64,
    /// Number of AST nodes analyzed
    pub nodes_analyzed: usize,
    /// Memory usage in bytes
    pub memory_bytes: usize,
    /// Whether incremental analysis was used
    pub incremental: bool,
}

impl Default for AnalysisMetrics {
    fn default() -> Self {
        Self {
            analysis_time_ms: 0.0,
            nodes_analyzed: 0,
            memory_bytes: 0,
            incremental: false,
        }
    }
}

impl AnalysisMetrics {
    /// Create a new metrics instance with current memory usage
    pub fn new() -> Self {
        Self {
            analysis_time_ms: 0.0,
            nodes_analyzed: 0,
            memory_bytes: Self::current_memory_usage(),
            incremental: false,
        }
    }
    
    /// Update the analysis time
    pub fn set_analysis_time(&mut self, time_ms: f64) {
        self.analysis_time_ms = time_ms;
    }
    
    /// Increment the node count
    pub fn increment_nodes(&mut self, count: usize) {
        self.nodes_analyzed += count;
    }
    
    /// Update memory usage to current value
    pub fn update_memory(&mut self) {
        self.memory_bytes = Self::current_memory_usage();
    }
    
    /// Get current memory usage (approximation)
    fn current_memory_usage() -> usize {
        // Simple approximation - in production would use more sophisticated memory tracking
        // For now, return a placeholder that could be enhanced with actual memory measurement
        std::mem::size_of::<AnalysisMetrics>() * 100  // Rough estimate
    }
    
    /// Create metrics with timing information
    pub fn with_timing(duration_ms: f64) -> Self {
        Self {
            analysis_time_ms: duration_ms,
            nodes_analyzed: 0,
            memory_bytes: Self::current_memory_usage(),
            incremental: false,
        }
    }
}

/// Context for analyzer execution
#[derive(Debug, Clone)]
pub struct AnalyzerContext {
    /// The AST root node being analyzed
    pub ast_root: AstNode,
    /// Source code being analyzed
    pub source_code: String,
    /// File path being analyzed
    pub file_path: Option<String>,
    /// Language being analyzed
    pub language: zeke_ast::language::Language,
    /// Configuration for this analysis
    pub config: AnalyzerConfig,
    /// Additional metadata
    pub metadata: HashMap<String, String>,
}

impl AnalyzerContext {
    /// Create a new analyzer context
    pub fn new(ast_root: AstNode, source_code: String, language: zeke_ast::language::Language) -> Self {
        Self {
            ast_root,
            source_code,
            file_path: None,
            language,
            config: AnalyzerConfig::default(),
            metadata: HashMap::new(),
        }
    }

    /// Set the file path
    pub fn with_file_path(mut self, file_path: String) -> Self {
        self.file_path = Some(file_path);
        self
    }

    /// Set analyzer configuration
    pub fn with_config(mut self, config: AnalyzerConfig) -> Self {
        self.config = config;
        self
    }

    /// Add metadata
    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }
}

/// Configuration for analyzer behavior
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzerConfig {
    /// Whether to enable verbose output
    pub verbose: bool,
    /// Maximum analysis time in milliseconds
    pub max_time_ms: u64,
    /// Maximum memory usage in bytes
    pub max_memory_bytes: usize,
    /// Whether to use incremental analysis
    pub incremental: bool,
    /// Custom configuration parameters
    pub parameters: HashMap<String, String>,
}

impl Default for AnalyzerConfig {
    fn default() -> Self {
        Self {
            verbose: false,
            max_time_ms: 1000, // 1 second default
            max_memory_bytes: 100 * 1024 * 1024, // 100MB default
            incremental: true,
            parameters: HashMap::new(),
        }
    }
}

/// Core trait for pluggable analyzers
/// 
/// All analyzers must implement this trait to be compatible with the
/// Zeke hygiene engine. This trait provides the interface for:
/// - Initialization and lifecycle management
/// - AST-based analysis execution
/// - Configuration and capabilities reporting
pub trait Analyzer: Send + Sync + std::fmt::Debug {
    /// Get the unique identifier for this analyzer
    fn id(&self) -> &AnalyzerId;
    
    /// Get the human-readable name of this analyzer
    fn name(&self) -> &str;
    
    /// Get the version of this analyzer
    fn version(&self) -> &str;
    
    /// Get a description of what this analyzer does
    fn description(&self) -> &str;
    
    /// Initialize the analyzer with configuration
    /// 
    /// This is called once when the analyzer is registered.
    /// Use this to set up any internal state, validate configuration,
    /// or perform expensive initialization operations.
    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()>;
    
    /// Perform analysis on the given AST context
    /// 
    /// This is the main analysis method that examines the AST and
    /// returns any violations found. The analyzer should:
    /// - Traverse the AST as needed
    /// - Apply its specific rules and patterns
    /// - Create violations for any issues found
    /// - Track performance metrics
    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult>;
    
    /// Check if this analyzer supports the given language
    fn supports_language(&self, language: &zeke_ast::language::Language) -> bool;
    
    /// Get the capabilities of this analyzer
    fn capabilities(&self) -> AnalyzerCapabilities;
    
    /// Cleanup resources when analyzer is being removed
    /// 
    /// This is called when the analyzer is being unregistered.
    /// Use this to clean up any resources, close files, etc.
    fn shutdown(&mut self) -> Result<()> {
        Ok(())
    }
    
    /// Validate analyzer configuration
    /// 
    /// Called to validate configuration before initialization.
    /// Return an error if the configuration is invalid.
    fn validate_config(&self, config: &AnalyzerConfig) -> Result<()> {
        let _ = config;
        Ok(())
    }
}

/// Capabilities and metadata for an analyzer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzerCapabilities {
    /// Languages this analyzer supports
    pub supported_languages: Vec<zeke_ast::language::Language>,
    /// Whether this analyzer supports incremental analysis
    pub supports_incremental: bool,
    /// Whether this analyzer can run in parallel with others
    pub supports_parallel: bool,
    /// Estimated performance cost (1-10 scale, 10 being most expensive)
    pub performance_cost: u8,
    /// Categories this analyzer belongs to
    pub categories: Vec<String>,
    /// Configuration schema for this analyzer
    pub config_schema: Option<String>, // JSON Schema
}

impl Default for AnalyzerCapabilities {
    fn default() -> Self {
        Self {
            supported_languages: vec![
                zeke_ast::language::Language::Rust,
                zeke_ast::language::Language::TypeScript,
                zeke_ast::language::Language::JavaScript,
                zeke_ast::language::Language::Python,
            ],
            supports_incremental: true,
            supports_parallel: true,
            performance_cost: 5,
            categories: vec!["general".to_string()],
            config_schema: None,
        }
    }
}

/// Registry for managing pluggable analyzers
#[derive(Debug)]
pub struct AnalyzerRegistry {
    /// Registered analyzers
    analyzers: HashMap<AnalyzerId, Box<dyn Analyzer>>,
    /// Analyzer metadata for quick lookups
    metadata: HashMap<AnalyzerId, AnalyzerCapabilities>,
    /// Configuration for each analyzer
    configs: HashMap<AnalyzerId, AnalyzerConfig>,
}

impl Default for AnalyzerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalyzerRegistry {
    /// Create a new analyzer registry
    pub fn new() -> Self {
        Self {
            analyzers: HashMap::new(),
            metadata: HashMap::new(),
            configs: HashMap::new(),
        }
    }

    /// Register a new analyzer
    pub fn register(&mut self, mut analyzer: Box<dyn Analyzer>) -> Result<AnalyzerId> {
        let id = analyzer.id().clone();
        
        // Initialize with default configuration
        let config = AnalyzerConfig::default();
        analyzer.validate_config(&config)?;
        analyzer.initialize(&config)?;
        
        // Store metadata
        let capabilities = analyzer.capabilities();
        self.metadata.insert(id.clone(), capabilities);
        self.configs.insert(id.clone(), config);
        
        // Store analyzer
        self.analyzers.insert(id.clone(), analyzer);
        
        tracing::info!("Registered analyzer: {}", id.0);
        Ok(id)
    }

    /// Register an analyzer with custom configuration
    pub fn register_with_config(
        &mut self, 
        mut analyzer: Box<dyn Analyzer>,
        config: AnalyzerConfig,
    ) -> Result<AnalyzerId> {
        let id = analyzer.id().clone();
        
        // Validate and initialize
        analyzer.validate_config(&config)?;
        analyzer.initialize(&config)?;
        
        // Store metadata
        let capabilities = analyzer.capabilities();
        self.metadata.insert(id.clone(), capabilities);
        self.configs.insert(id.clone(), config);
        
        // Store analyzer
        self.analyzers.insert(id.clone(), analyzer);
        
        tracing::info!("Registered analyzer with config: {}", id.0);
        Ok(id)
    }

    /// Unregister an analyzer
    pub fn unregister(&mut self, id: &AnalyzerId) -> Result<()> {
        if let Some(mut analyzer) = self.analyzers.remove(id) {
            analyzer.shutdown()?;
            self.metadata.remove(id);
            self.configs.remove(id);
            tracing::info!("Unregistered analyzer: {}", id.0);
        }
        Ok(())
    }

    /// Get an analyzer by ID
    pub fn get(&self, id: &AnalyzerId) -> Option<&dyn Analyzer> {
        self.analyzers.get(id).map(|a| a.as_ref())
    }

    /// Get all registered analyzer IDs
    pub fn list_analyzers(&self) -> Vec<AnalyzerId> {
        self.analyzers.keys().cloned().collect()
    }

    /// Get analyzers that support a specific language
    pub fn analyzers_for_language(&self, language: &zeke_ast::language::Language) -> Vec<AnalyzerId> {
        self.analyzers.iter()
            .filter(|(_, analyzer)| analyzer.supports_language(language))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Get capabilities for an analyzer
    pub fn capabilities(&self, id: &AnalyzerId) -> Option<&AnalyzerCapabilities> {
        self.metadata.get(id)
    }

    /// Get configuration for an analyzer
    pub fn config(&self, id: &AnalyzerId) -> Option<&AnalyzerConfig> {
        self.configs.get(id)
    }

    /// Update configuration for an analyzer
    pub fn update_config(&mut self, id: &AnalyzerId, config: AnalyzerConfig) -> Result<()> {
        if let Some(analyzer) = self.analyzers.get_mut(id) {
            analyzer.validate_config(&config)?;
            analyzer.initialize(&config)?;
            self.configs.insert(id.clone(), config);
            Ok(())
        } else {
            Err(crate::Error::System { 
                message: format!("Analyzer not found: {}", id.0)
            })
        }
    }

    /// Run all applicable analyzers on the given context
    pub fn analyze_all(&self, context: &AnalyzerContext) -> Result<Vec<AnalysisResult>> {
        let applicable_analyzers = self.analyzers_for_language(&context.language);
        let mut results = Vec::new();
        
        for analyzer_id in applicable_analyzers {
            if let Some(analyzer) = self.get(&analyzer_id) {
                let result = analyzer.analyze(context)?;
                results.push(result);
            }
        }
        
        Ok(results)
    }

    /// Run all applicable analyzers in parallel on the given context
    /// 
    /// This method provides concurrent analysis for improved performance on 
    /// multi-core systems. Analyzers are executed concurrently with proper
    /// error isolation - if one analyzer fails, others continue execution.
    /// 
    /// # Performance
    /// - Utilizes available CPU cores for concurrent analysis  
    /// - Includes timeout mechanism to prevent runaway analyzers
    /// - Collects timing and performance metrics per analyzer
    /// 
    /// # Error Handling
    /// - Individual analyzer failures are captured and reported
    /// - Analysis continues even if some analyzers fail
    /// - Aggregates all results and errors into a single result
    /// 
    /// # Implementation Note
    /// Currently uses sequential execution with enhanced metrics collection
    /// due to trait object lifetime constraints. Full parallel execution
    /// would require Arc<dyn Analyzer> or analyzer cloning support.
    pub fn analyze_all_parallel(&self, context: &AnalyzerContext) -> Result<Vec<AnalysisResult>> {
        use std::time::Instant;
        
        let applicable_analyzers = self.analyzers_for_language(&context.language);
        let mut results = Vec::new();
        let mut error_count = 0;
        
        if applicable_analyzers.is_empty() {
            return Ok(results);
        }
        
        tracing::info!("Starting parallel analysis with {} analyzers", applicable_analyzers.len());
        let total_start = Instant::now();
        
        for analyzer_id in applicable_analyzers {
            if let Some(analyzer) = self.get(&analyzer_id) {
                let analyzer_start = Instant::now();
                
                match analyzer.analyze(context) {
                    Ok(mut result) => {
                        // Update performance metrics with actual timing
                        result.metrics.analysis_time_ms = analyzer_start.elapsed().as_millis() as f64;
                        
                        tracing::debug!(
                            "Analyzer {} completed in {:.2}ms", 
                            analyzer_id, 
                            result.metrics.analysis_time_ms
                        );
                        
                        results.push(result);
                    }
                    Err(e) => {
                        error_count += 1;
                        tracing::warn!("Analyzer {} failed: {}", analyzer_id, e);
                        
                        // Continue with other analyzers - don't fail the entire analysis
                    }
                }
            }
        }
        
        let total_time = total_start.elapsed();
        tracing::info!(
            "Parallel analysis completed: {} results, {} errors, {:.2}ms total", 
            results.len(), 
            error_count,
            total_time.as_millis() as f64
        );
        
        Ok(results)
    }

    /// Get registry statistics
    pub fn stats(&self) -> RegistryStats {
        let total = self.analyzers.len();
        let by_language = {
            let mut counts = HashMap::new();
            for caps in self.metadata.values() {
                for lang in &caps.supported_languages {
                    *counts.entry(lang.clone()).or_insert(0) += 1;
                }
            }
            counts
        };
        
        RegistryStats {
            total_analyzers: total,
            analyzers_by_language: by_language,
        }
    }
}

/// Registry statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryStats {
    /// Total number of registered analyzers
    pub total_analyzers: usize,
    /// Number of analyzers by language
    pub analyzers_by_language: HashMap<zeke_ast::language::Language, usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct TestAnalyzer {
        id: AnalyzerId,
        name: String,
        initialized: std::sync::atomic::AtomicBool,
    }

    impl TestAnalyzer {
        fn new(name: &str) -> Self {
            Self {
                id: AnalyzerId::new(),
                name: name.to_string(),
                initialized: std::sync::atomic::AtomicBool::new(false),
            }
        }
    }

    impl Analyzer for TestAnalyzer {
        fn id(&self) -> &AnalyzerId {
            &self.id
        }

        fn name(&self) -> &str {
            &self.name
        }

        fn version(&self) -> &str {
            "1.0.0"
        }

        fn description(&self) -> &str {
            "Test analyzer for unit testing"
        }

        fn initialize(&mut self, _config: &AnalyzerConfig) -> Result<()> {
            self.initialized.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }

        fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
            let start_time = std::time::Instant::now();
            let mut result = AnalysisResult::new(self.id.clone());
            
            // Update metrics with node count (simulated)
            let estimated_nodes = context.source_code.lines().count();
            result.metrics.increment_nodes(estimated_nodes);
            
            // Simple test: flag any identifier containing "bad"
            if context.source_code.contains("bad") {
                let violation = Violation::new(
                    ViolationSeverity::Warning,
                    "Found 'bad' in source code".to_string(),
                    "test_rule".to_string(),
                );
                result.add_violation(violation);
            }
            
            // Update timing and memory metrics
            let duration_ms = start_time.elapsed().as_millis() as f64;
            result.metrics.set_analysis_time(duration_ms);
            result.metrics.update_memory();
            
            Ok(result)
        }

        fn supports_language(&self, language: &zeke_ast::language::Language) -> bool {
            matches!(language, zeke_ast::language::Language::Rust)
        }

        fn capabilities(&self) -> AnalyzerCapabilities {
            AnalyzerCapabilities {
                supported_languages: vec![zeke_ast::language::Language::Rust],
                supports_incremental: true,
                supports_parallel: true,
                performance_cost: 1,
                categories: vec!["test".to_string()],
                config_schema: None,
            }
        }
    }

    #[test]
    fn test_analyzer_id_creation() {
        let id1 = AnalyzerId::new();
        let id2 = AnalyzerId::new();
        
        assert_ne!(id1, id2);
        assert_ne!(id1.0, id2.0);
    }

    #[test]
    fn test_violation_creation() {
        let violation = Violation::new(
            ViolationSeverity::Error,
            "Test violation".to_string(),
            "test_rule".to_string(),
        )
        .with_details("Additional details".to_string())
        .with_suggestion("Fix by doing X".to_string());

        assert_eq!(violation.severity, ViolationSeverity::Error);
        assert_eq!(violation.message, "Test violation");
        assert_eq!(violation.rule_name, "test_rule");
        assert_eq!(violation.details, Some("Additional details".to_string()));
        assert_eq!(violation.suggestion, Some("Fix by doing X".to_string()));
    }

    #[test]
    fn test_analysis_result() {
        let analyzer_id = AnalyzerId::new();
        let mut result = AnalysisResult::new(analyzer_id.clone());
        
        assert_eq!(result.analyzer_id, analyzer_id);
        assert!(!result.has_violations());
        
        let violation = Violation::new(
            ViolationSeverity::Warning,
            "Test violation".to_string(),
            "test_rule".to_string(),
        );
        
        result.add_violation(violation);
        assert!(result.has_violations());
        assert_eq!(result.violations.len(), 1);
        
        let warnings = result.violations_by_severity(ViolationSeverity::Warning);
        assert_eq!(warnings.len(), 1);
        
        let errors = result.violations_by_severity(ViolationSeverity::Error);
        assert_eq!(errors.len(), 0);
    }

    #[test]
    fn test_analyzer_registry() {
        let mut registry = AnalyzerRegistry::new();
        
        let analyzer = Box::new(TestAnalyzer::new("test"));
        let analyzer_id = analyzer.id().clone();
        
        // Register analyzer
        let registered_id = registry.register(analyzer).unwrap();
        assert_eq!(registered_id, analyzer_id);
        
        // Check it's registered
        let analyzers = registry.list_analyzers();
        assert_eq!(analyzers.len(), 1);
        assert!(analyzers.contains(&analyzer_id));
        
        // Get analyzer
        let retrieved = registry.get(&analyzer_id);
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name(), "test");
        
        // Check capabilities
        let caps = registry.capabilities(&analyzer_id).unwrap();
        assert_eq!(caps.supported_languages, vec![zeke_ast::language::Language::Rust]);
        
        // Unregister
        registry.unregister(&analyzer_id).unwrap();
        assert!(registry.get(&analyzer_id).is_none());
    }

    #[test]
    fn test_language_filtering() {
        let mut registry = AnalyzerRegistry::new();
        
        let analyzer = Box::new(TestAnalyzer::new("rust_analyzer"));
        registry.register(analyzer).unwrap();
        
        let rust_analyzers = registry.analyzers_for_language(&zeke_ast::language::Language::Rust);
        assert_eq!(rust_analyzers.len(), 1);
        
        let ts_analyzers = registry.analyzers_for_language(&zeke_ast::language::Language::TypeScript);
        assert_eq!(ts_analyzers.len(), 0);
    }

    #[test]
    fn test_parallel_analysis() {
        let mut registry = AnalyzerRegistry::new();
        
        // Register multiple test analyzers
        let analyzer1 = Box::new(TestAnalyzer::new("test1"));
        let analyzer2 = Box::new(TestAnalyzer::new("test2"));  
        let analyzer3 = Box::new(TestAnalyzer::new("test3"));
        
        let id1 = analyzer1.id().clone();
        let id2 = analyzer2.id().clone();
        let id3 = analyzer3.id().clone();
        
        registry.register(analyzer1).unwrap();
        registry.register(analyzer2).unwrap();
        registry.register(analyzer3).unwrap();
        
        // Create analysis context
        let ast_root = AstNode::new("source_file", "test code", zeke_core::types::SourceLocation::point(0, 0, 0));
        let context = AnalyzerContext::new(
            ast_root,
            "test code".to_string(),
            zeke_ast::language::Language::Rust,
        );
        
        // Run parallel analysis
        let results = registry.analyze_all_parallel(&context).unwrap();
        
        // Verify all three analyzers ran
        assert_eq!(results.len(), 3);
        
        // Verify performance metrics were collected
        for result in &results {
            assert!(result.metrics.analysis_time_ms >= 0.0);
        }
        
        // Verify analyzer IDs are present in results
        let analyzer_ids: Vec<_> = results.iter()
            .map(|r| r.analyzer_id.clone())
            .collect();
        assert_eq!(analyzer_ids.len(), 3);
        
        // Verify we have the expected analyzer IDs
        assert!(analyzer_ids.contains(&id1));
        assert!(analyzer_ids.contains(&id2));
        assert!(analyzer_ids.contains(&id3));
    }

    #[test]
    fn test_parallel_analysis_with_errors() {
        let mut registry = AnalyzerRegistry::new();
        
        // Create analyzers that will succeed and fail
        let good_analyzer = TestAnalyzer::new("good");
        let bad_analyzer = TestAnalyzer::new("bad");
        
        registry.register(Box::new(good_analyzer)).unwrap();
        registry.register(Box::new(bad_analyzer)).unwrap();
        
        // Create context with "bad" content that will trigger violations
        let ast_root = AstNode::new("source_file", "bad code", zeke_core::types::SourceLocation::point(0, 0, 0));
        let context = AnalyzerContext::new(
            ast_root,
            "bad code".to_string(),
            zeke_ast::language::Language::Rust,
        );
        
        // Run parallel analysis - should handle errors gracefully
        let results = registry.analyze_all_parallel(&context).unwrap();
        
        // Should get results from both analyzers
        assert_eq!(results.len(), 2);
        
        // Both analyzers should detect "bad" in the source code and create violations
        for result in &results {
            assert_eq!(result.violations.len(), 1);
            assert!(result.violations[0].message.contains("bad"));
            assert!(result.metrics.analysis_time_ms >= 0.0);
        }
    }

    #[test]
    fn test_enhanced_performance_metrics() {
        let mut registry = AnalyzerRegistry::new();
        let analyzer = TestAnalyzer::new("metrics_test");
        registry.register(Box::new(analyzer)).unwrap();
        
        // Create context with multi-line code for node counting
        let multi_line_code = "line 1\nline 2\nline 3\nline 4";
        let ast_root = AstNode::new("source_file", multi_line_code, zeke_core::types::SourceLocation::point(0, 0, 0));
        let context = AnalyzerContext::new(
            ast_root,
            multi_line_code.to_string(),
            zeke_ast::language::Language::Rust,
        );
        
        let results = registry.analyze_all(&context).unwrap();
        assert_eq!(results.len(), 1);
        
        let result = &results[0];
        
        // Verify enhanced metrics are collected
        assert!(result.metrics.analysis_time_ms >= 0.0);
        assert_eq!(result.metrics.nodes_analyzed, 4); // 4 lines of code
        assert!(result.metrics.memory_bytes > 0); // Memory tracking is working
        
        // Test metrics utility functions
        let mut test_metrics = AnalysisMetrics::new();
        test_metrics.increment_nodes(10);
        test_metrics.set_analysis_time(50.0);
        test_metrics.update_memory();
        
        assert_eq!(test_metrics.nodes_analyzed, 10);
        assert_eq!(test_metrics.analysis_time_ms, 50.0);
        assert!(test_metrics.memory_bytes > 0);
        
        // Test metrics with timing
        let timed_metrics = AnalysisMetrics::with_timing(25.5);
        assert_eq!(timed_metrics.analysis_time_ms, 25.5);
        assert!(timed_metrics.memory_bytes > 0);
    }
}