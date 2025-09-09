# Analyzer Development Guide

This guide explains how to create custom analyzers for the Zeke hygiene system using the pluggable analyzer interface.

## Overview

The Zeke analyzer system provides a pluggable interface for creating custom code analysis tools. Analyzers implement the `Analyzer` trait and can be registered with the `AnalyzerRegistry` for coordinated execution.

## Core Concepts

### Analyzer Trait

All analyzers must implement the `Analyzer` trait:

```rust
use zeke_hygiene::{
    Analyzer, AnalyzerContext, AnalysisResult, AnalyzerConfig,
    AnalyzerCapabilities, AnalyzerId, ViolationSeverity, Violation
};

impl Analyzer for MyAnalyzer {
    fn id(&self) -> &AnalyzerId;
    fn name(&self) -> &str;
    fn description(&self) -> &str; 
    fn version(&self) -> &str;
    fn capabilities(&self) -> AnalyzerCapabilities;
    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()>;
    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult>;
    fn shutdown(&mut self) -> Result<()>;
    fn supports_language(&self, language: &Language) -> bool;
}
```

### Key Components

- **AnalyzerId**: Unique identifier for your analyzer
- **AnalyzerContext**: Input containing AST, source code, and metadata
- **AnalysisResult**: Output containing violations and metrics
- **Violation**: Individual code quality issue found by analysis
- **AnalyzerCapabilities**: Declares what your analyzer supports

## Creating a Custom Analyzer

### Step 1: Define Your Analyzer Struct

```rust
use std::collections::HashSet;
use zeke_hygiene::*;

#[derive(Debug)]
pub struct MyCustomAnalyzer {
    analyzer_id: AnalyzerId,
    config: AnalyzerConfig,
    supported_languages: HashSet<Language>,
}

impl MyCustomAnalyzer {
    pub fn new() -> Self {
        let mut supported_languages = HashSet::new();
        supported_languages.insert(Language::Rust);
        supported_languages.insert(Language::TypeScript);

        Self {
            analyzer_id: AnalyzerId::new(),
            config: AnalyzerConfig::default(),
            supported_languages,
        }
    }
}
```

### Step 2: Implement Core Methods

```rust
impl Analyzer for MyCustomAnalyzer {
    fn id(&self) -> &AnalyzerId {
        &self.analyzer_id
    }

    fn name(&self) -> &str {
        "My Custom Analyzer"
    }

    fn description(&self) -> &str {
        "Detects custom code patterns and violations"
    }

    fn version(&self) -> &str {
        "1.0.0"
    }
    
    fn capabilities(&self) -> AnalyzerCapabilities {
        AnalyzerCapabilities {
            supported_languages: self.supported_languages.iter().cloned().collect(),
            supports_incremental: true,
            supports_parallel: true,
            performance_cost: 3, // 1-5 scale
            categories: vec!["custom".to_string(), "patterns".to_string()],
            config_schema: None,
        }
    }
}
```

### Step 3: Implement Analysis Logic

```rust
impl Analyzer for MyCustomAnalyzer {
    fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
        let start_time = std::time::Instant::now();
        
        // Check language support
        if !self.supported_languages.contains(&context.language) {
            return Ok(AnalysisResult::new(self.id().clone()));
        }

        let mut violations = Vec::new();
        
        // Your analysis logic here
        violations.extend(self.check_naming_patterns(context));
        violations.extend(self.check_complexity(context));
        violations.extend(self.check_dependencies(context));
        
        // Create result
        let mut result = AnalysisResult::new(self.id().clone());
        result.add_violations(violations);
        
        // Set metrics
        result.metrics.set_analysis_time(start_time.elapsed().as_millis() as f64);
        result.metrics.increment_nodes(result.violations.len());
        result.metrics.update_memory();

        Ok(result)
    }
    
    fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
        self.config = config.clone();
        tracing::info!("Custom analyzer initialized");
        Ok(())
    }

    fn shutdown(&mut self) -> Result<()> {
        tracing::info!("Custom analyzer shutting down");
        Ok(())
    }

    fn supports_language(&self, language: &Language) -> bool {
        self.supported_languages.contains(language)
    }
}
```

### Step 4: Add Analysis Methods

```rust
impl MyCustomAnalyzer {
    fn check_naming_patterns(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        // Example: Check for bad function names
        for (line_num, line) in context.source_code.lines().enumerate() {
            if line.contains("badFunction") {
                let mut violation = Violation::new(
                    ViolationSeverity::Warning,
                    "Function name violates naming convention".to_string(),
                    "naming_convention".to_string(),
                );
                violation.suggestion = Some("Use snake_case or camelCase".to_string());
                violation.details = Some(format!("Line {}: {}", line_num + 1, line.trim()));
                violations.push(violation);
            }
        }
        
        violations
    }
    
    fn check_complexity(&self, context: &AnalyzerContext) -> Vec<Violation> {
        let mut violations = Vec::new();
        
        // Example: Check for complex functions
        let complexity_score = self.calculate_complexity(&context.ast_root);
        if complexity_score > 10 {
            let violation = Violation::new(
                ViolationSeverity::Error,
                format!("Function complexity too high: {}", complexity_score),
                "complexity".to_string(),
            );
            violations.push(violation);
        }
        
        violations
    }
    
    fn calculate_complexity(&self, ast_node: &AstNode) -> usize {
        // Simple complexity calculation
        let mut complexity = 1;
        
        // Count decision points (if, while, for, etc.)
        if ["if", "while", "for", "switch", "case"].contains(&ast_node.node_type.as_str()) {
            complexity += 1;
        }
        
        // Recursively analyze children
        for child in &ast_node.children {
            complexity += self.calculate_complexity(child);
        }
        
        complexity
    }
}
```

## Registration and Usage

### Register Your Analyzer

```rust
use zeke_hygiene::{AnalyzerRegistry, AnalyzerValidator};

fn main() -> Result<()> {
    let mut registry = AnalyzerRegistry::new();
    
    // Register your analyzer
    let my_analyzer = Box::new(MyCustomAnalyzer::new());
    registry.register(my_analyzer)?;
    
    // Use the validator for coordinated analysis
    let validator = AnalyzerValidator::new(registry);
    
    // Analyze code
    let results = validator
        .analyze_code("fn badFunction() { /* complex code */ }", Language::Rust)?;
        
    // Process results
    for result in results {
        for violation in result.violations {
            println!("{}: {}", violation.severity, violation.message);
        }
    }
    
    Ok(())
}
```

### Parallel Analysis

The registry supports parallel analysis automatically:

```rust
let results = registry.analyze_all_parallel(&context)?;
```

## Best Practices

### 1. Error Handling

Always use proper error handling:

```rust
fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
    // Use ? operator for error propagation
    let parsed_data = self.parse_context(context)?;
    
    // Handle potential failures gracefully
    let violations = match self.analyze_patterns(&parsed_data) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("Pattern analysis failed: {}", e);
            Vec::new() // Return empty instead of failing
        }
    };
    
    Ok(result)
}
```

### 2. Performance Considerations

- Set appropriate `performance_cost` in capabilities
- Use caching for expensive operations
- Implement incremental analysis when possible
- Profile your analyzer with realistic codebases

### 3. Language Support

Be explicit about language support:

```rust
fn supports_language(&self, language: &Language) -> bool {
    match language {
        Language::Rust => true,
        Language::TypeScript => true,
        Language::JavaScript => true,
        _ => false,
    }
}
```

### 4. Violation Quality

Create helpful violations:

```rust
let mut violation = Violation::new(
    ViolationSeverity::Warning,
    "Clear, actionable message".to_string(),
    "specific_rule_category".to_string(),
);
violation.suggestion = Some("Specific suggestion for fix".to_string());
violation.details = Some("Context about why this is a problem".to_string());
```

### 5. Configuration

Support configuration through AnalyzerConfig:

```rust
fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()> {
    self.config = config.clone();
    
    // Extract analyzer-specific settings
    if let Some(max_complexity) = config.get_setting("max_complexity") {
        self.max_complexity = max_complexity.parse().unwrap_or(10);
    }
    
    Ok(())
}
```

## Testing Your Analyzer

### Unit Tests

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analyzer_detects_violations() {
        let mut analyzer = MyCustomAnalyzer::new();
        let config = AnalyzerConfig::default();
        analyzer.initialize(&config).unwrap();
        
        let location = SourceLocation::new(1, 1, 0, 0);
        let ast_root = AstNode::new("root".to_string(), "root".to_string(), location);
        let context = AnalyzerContext::new(
            ast_root,
            "fn badFunction() { }".to_string(),
            Language::Rust,
        );
        
        let result = analyzer.analyze(&context).unwrap();
        assert!(!result.violations.is_empty());
        assert!(result.violations[0].message.contains("naming convention"));
    }
}
```

### Integration Tests

Test with the full registry:

```rust
#[test]
fn test_analyzer_integration() {
    let mut registry = AnalyzerRegistry::new();
    registry.register(Box::new(MyCustomAnalyzer::new())).unwrap();
    
    let validator = AnalyzerValidator::new(registry);
    let results = validator.analyze_code("test code", Language::Rust).unwrap();
    
    assert!(!results.is_empty());
}
```

## Common Patterns

### AST Traversal

```rust
fn traverse_ast(&self, node: &AstNode, violations: &mut Vec<Violation>) {
    // Process current node
    if self.is_problematic_pattern(node) {
        violations.push(self.create_violation(node));
    }
    
    // Recursively process children
    for child in &node.children {
        self.traverse_ast(child, violations);
    }
}
```

### Pattern Matching

```rust
fn check_patterns(&self, source: &str) -> Vec<Violation> {
    let mut violations = Vec::new();
    
    // Use regex for complex patterns
    let pattern = Regex::new(r"function\s+bad\w+").unwrap();
    for mat in pattern.find_iter(source) {
        let violation = Violation::new(
            ViolationSeverity::Warning,
            "Bad function name pattern".to_string(),
            "naming".to_string(),
        );
        violations.push(violation);
    }
    
    violations
}
```

## Troubleshooting

### Common Issues

1. **Analyzer not running**: Check language support and registration
2. **Performance problems**: Reduce complexity or implement caching
3. **False positives**: Refine pattern matching logic
4. **Missing violations**: Check AST traversal completeness

### Debug Logging

```rust
use tracing::{debug, info, warn};

fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult> {
    debug!("Starting analysis for file: {:?}", context.file_path);
    
    let violations = self.find_violations(context);
    info!("Found {} violations", violations.len());
    
    if violations.is_empty() {
        debug!("No violations found");
    } else {
        warn!("Analysis found {} issues", violations.len());
    }
    
    Ok(result)
}
```

## Advanced Features

### Incremental Analysis

For performance-sensitive scenarios:

```rust
fn supports_incremental(&self) -> bool {
    true
}

fn analyze_incremental(&self, context: &AnalyzerContext, changes: &[Change]) -> Result<AnalysisResult> {
    // Only analyze changed sections
    let mut result = AnalysisResult::new(self.id().clone());
    
    for change in changes {
        let violations = self.analyze_change(context, change)?;
        result.add_violations(violations);
    }
    
    Ok(result)
}
```

### Configuration Schema

Provide schema for user configuration:

```rust
fn capabilities(&self) -> AnalyzerCapabilities {
    AnalyzerCapabilities {
        // ... other fields
        config_schema: Some(serde_json::json!({
            "type": "object",
            "properties": {
                "max_complexity": {
                    "type": "number",
                    "default": 10,
                    "description": "Maximum allowed complexity score"
                },
                "naming_patterns": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "Forbidden naming patterns (regex)"
                }
            }
        })),
    }
}
```

This guide provides a comprehensive foundation for creating custom analyzers in the Zeke hygiene system. Follow these patterns and best practices to build effective, maintainable analyzers that integrate seamlessly with the pluggable architecture.