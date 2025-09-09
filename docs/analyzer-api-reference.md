# Analyzer API Reference

Complete API documentation for the Zeke pluggable analyzer interface.

## Core Types

### Analyzer Trait

The main interface for all analyzers.

```rust
pub trait Analyzer: Send + Sync {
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

#### Required Methods

##### `fn id(&self) -> &AnalyzerId`
Returns unique identifier for this analyzer instance.

**Returns**: Reference to analyzer's unique ID
**Thread Safety**: Safe to call concurrently

##### `fn name(&self) -> &str`
Returns human-readable name for this analyzer.

**Returns**: Static string name
**Example**: "Simple Analyzer", "Complexity Checker"

##### `fn description(&self) -> &str`
Returns detailed description of analyzer's purpose.

**Returns**: Static string description
**Example**: "Detects overly complex functions and suggests refactoring"

##### `fn version(&self) -> &str`
Returns semantic version of this analyzer.

**Returns**: Version string following semver
**Example**: "1.0.0", "2.1.3-beta"

##### `fn capabilities(&self) -> AnalyzerCapabilities`
Returns analyzer's capabilities and configuration.

**Returns**: `AnalyzerCapabilities` struct
**See**: [AnalyzerCapabilities](#analyzercapabilities)

##### `fn initialize(&mut self, config: &AnalyzerConfig) -> Result<()>`
Initializes analyzer with provided configuration.

**Parameters**:
- `config`: Configuration settings for this analyzer

**Returns**: `Ok(())` on success, error on initialization failure
**Note**: Called once before first analysis

##### `fn analyze(&self, context: &AnalyzerContext) -> Result<AnalysisResult>`
Performs analysis on provided context.

**Parameters**:
- `context`: Analysis context containing AST, source code, metadata

**Returns**: Analysis result with violations and metrics
**Thread Safety**: Must be thread-safe for parallel execution
**See**: [AnalyzerContext](#analyzercontext), [AnalysisResult](#analysisresult)

##### `fn shutdown(&mut self) -> Result<()>`
Cleanup method called before analyzer destruction.

**Returns**: `Ok(())` on success, error on shutdown failure
**Note**: Called once after all analysis is complete

##### `fn supports_language(&self, language: &Language) -> bool`
Checks if analyzer supports the given language.

**Parameters**:
- `language`: Language to check support for

**Returns**: `true` if language is supported

### AnalyzerId

Unique identifier for analyzer instances.

```rust
pub struct AnalyzerId {
    id: String,
}

impl AnalyzerId {
    pub fn new() -> Self;
    pub fn from_string(id: String) -> Self;
    pub fn as_str(&self) -> &str;
}
```

#### Methods

##### `fn new() -> Self`
Creates new unique analyzer ID using UUID.

**Returns**: New unique analyzer ID

##### `fn from_string(id: String) -> Self`
Creates analyzer ID from provided string.

**Parameters**:
- `id`: String identifier

**Returns**: Analyzer ID with specified value
**Note**: Caller responsible for uniqueness

##### `fn as_str(&self) -> &str`
Returns string representation of ID.

**Returns**: String slice of ID

### AnalyzerCapabilities

Declares analyzer capabilities and constraints.

```rust
pub struct AnalyzerCapabilities {
    pub supported_languages: Vec<Language>,
    pub supports_incremental: bool,
    pub supports_parallel: bool,
    pub performance_cost: u8,
    pub categories: Vec<String>,
    pub config_schema: Option<serde_json::Value>,
}
```

#### Fields

##### `supported_languages: Vec<Language>`
Languages this analyzer can process.

**Type**: Vector of `Language` enum values
**Example**: `vec![Language::Rust, Language::TypeScript]`

##### `supports_incremental: bool`
Whether analyzer supports incremental analysis.

**Default**: `false`
**Note**: Incremental analysis only processes changed code sections

##### `supports_parallel: bool`
Whether analyzer is thread-safe for parallel execution.

**Default**: `true`
**Note**: `false` forces sequential execution

##### `performance_cost: u8`
Relative performance cost on scale 1-5.

**Range**: 1 (very fast) to 5 (very slow)
**Use**: Registry uses for scheduling decisions

##### `categories: Vec<String>`
Categories this analyzer belongs to.

**Examples**: `["naming", "complexity", "security"]`
**Use**: Filtering and organization

##### `config_schema: Option<serde_json::Value>`
JSON schema for analyzer configuration.

**Format**: JSON Schema specification
**Use**: UI generation and validation

### AnalyzerContext

Input context for analysis operations.

```rust
pub struct AnalyzerContext {
    pub ast_root: AstNode,
    pub source_code: String,
    pub language: Language,
    pub file_path: Option<String>,
    pub metadata: std::collections::HashMap<String, String>,
}

impl AnalyzerContext {
    pub fn new(ast_root: AstNode, source_code: String, language: Language) -> Self;
    pub fn with_file_path(mut self, file_path: String) -> Self;
    pub fn with_metadata(mut self, key: String, value: String) -> Self;
}
```

#### Fields

##### `ast_root: AstNode`
Root node of parsed AST.

**Type**: `AstNode` from zeke-ast crate
**Note**: Contains full syntax tree

##### `source_code: String`
Original source code text.

**Use**: Pattern matching, line-based analysis
**Note**: May differ from AST representation

##### `language: Language`
Programming language of the code.

**Type**: `Language` enum
**Values**: `Rust`, `TypeScript`, `JavaScript`, `Python`, etc.

##### `file_path: Option<String>`
Optional file path for context.

**Use**: File-specific rules, error reporting

##### `metadata: HashMap<String, String>`
Additional metadata for analysis.

**Examples**: Build settings, project configuration
**Note**: Analyzer-specific interpretation

#### Methods

##### `fn new(ast_root: AstNode, source_code: String, language: Language) -> Self`
Creates new analysis context.

**Parameters**:
- `ast_root`: Root AST node
- `source_code`: Source code string
- `language`: Programming language

**Returns**: New context instance

##### `fn with_file_path(mut self, file_path: String) -> Self`
Adds file path to context (builder pattern).

**Parameters**:
- `file_path`: Path to source file

**Returns**: Modified context

##### `fn with_metadata(mut self, key: String, value: String) -> Self`
Adds metadata entry (builder pattern).

**Parameters**:
- `key`: Metadata key
- `value`: Metadata value

**Returns**: Modified context

### AnalysisResult

Output result from analysis operations.

```rust
pub struct AnalysisResult {
    pub analyzer_id: AnalyzerId,
    pub violations: Vec<Violation>,
    pub metrics: AnalysisMetrics,
    pub metadata: std::collections::HashMap<String, String>,
}

impl AnalysisResult {
    pub fn new(analyzer_id: AnalyzerId) -> Self;
    pub fn add_violation(&mut self, violation: Violation);
    pub fn add_violations(&mut self, violations: Vec<Violation>);
    pub fn with_metadata(mut self, key: String, value: String) -> Self;
}
```

#### Fields

##### `analyzer_id: AnalyzerId`
ID of analyzer that produced this result.

**Use**: Tracing results back to source

##### `violations: Vec<Violation>`
Code quality violations found.

**See**: [Violation](#violation)

##### `metrics: AnalysisMetrics`
Performance and analysis metrics.

**See**: [AnalysisMetrics](#analysismetrics)

##### `metadata: HashMap<String, String>`
Additional result metadata.

**Use**: Analyzer-specific information

#### Methods

##### `fn new(analyzer_id: AnalyzerId) -> Self`
Creates new result for analyzer.

**Parameters**:
- `analyzer_id`: ID of producing analyzer

**Returns**: Empty result instance

##### `fn add_violation(&mut self, violation: Violation)`
Adds single violation to result.

**Parameters**:
- `violation`: Violation to add

##### `fn add_violations(&mut self, violations: Vec<Violation>)`
Adds multiple violations to result.

**Parameters**:
- `violations`: Vector of violations to add

##### `fn with_metadata(mut self, key: String, value: String) -> Self`
Adds metadata entry (builder pattern).

**Parameters**:
- `key`: Metadata key
- `value`: Metadata value

**Returns**: Modified result

### Violation

Individual code quality violation.

```rust
pub struct Violation {
    pub severity: ViolationSeverity,
    pub message: String,
    pub rule_id: String,
    pub suggestion: Option<String>,
    pub details: Option<String>,
}

impl Violation {
    pub fn new(severity: ViolationSeverity, message: String, rule_id: String) -> Self;
}
```

#### Fields

##### `severity: ViolationSeverity`
Severity level of violation.

**Values**: `Error`, `Warning`, `Info`
**See**: [ViolationSeverity](#violationseverity)

##### `message: String`
Human-readable violation message.

**Example**: "Function name violates naming convention"

##### `rule_id: String`
Identifier for the violated rule.

**Example**: "naming_convention", "complexity_limit"
**Use**: Filtering, suppression, documentation

##### `suggestion: Option<String>`
Optional suggestion for fixing violation.

**Example**: "Consider using snake_case naming"

##### `details: Option<String>`
Optional additional context.

**Example**: "Line 42: function badName() {"

#### Methods

##### `fn new(severity: ViolationSeverity, message: String, rule_id: String) -> Self`
Creates new violation.

**Parameters**:
- `severity`: Violation severity level
- `message`: Descriptive message
- `rule_id`: Rule identifier

**Returns**: New violation instance

### ViolationSeverity

Severity levels for violations.

```rust
pub enum ViolationSeverity {
    Error,
    Warning,
    Info,
}

impl ViolationSeverity {
    pub fn to_string(&self) -> String;
}
```

#### Variants

##### `Error`
Critical issues that should block builds.

**Use**: Security vulnerabilities, syntax errors

##### `Warning`
Issues that should be addressed.

**Use**: Code smells, style violations

##### `Info`
Informational notices.

**Use**: Suggestions, best practices

#### Methods

##### `fn to_string(&self) -> String`
Returns string representation.

**Returns**: "Error", "Warning", or "Info"

### AnalysisMetrics

Performance and analysis metrics.

```rust
pub struct AnalysisMetrics {
    pub analysis_time_ms: f64,
    pub nodes_processed: usize,
    pub memory_used_mb: f64,
}

impl AnalysisMetrics {
    pub fn new() -> Self;
    pub fn set_analysis_time(&mut self, time_ms: f64);
    pub fn increment_nodes(&mut self, count: usize);
    pub fn update_memory(&mut self);
}
```

#### Fields

##### `analysis_time_ms: f64`
Time spent in analysis (milliseconds).

**Use**: Performance monitoring

##### `nodes_processed: usize`
Number of AST nodes processed.

**Use**: Complexity estimation

##### `memory_used_mb: f64`
Peak memory usage (megabytes).

**Use**: Resource monitoring

#### Methods

##### `fn new() -> Self`
Creates new metrics instance.

**Returns**: Metrics with zero values

##### `fn set_analysis_time(&mut self, time_ms: f64)`
Sets analysis time.

**Parameters**:
- `time_ms`: Analysis time in milliseconds

##### `fn increment_nodes(&mut self, count: usize)`
Increments node counter.

**Parameters**:
- `count`: Number of nodes to add

##### `fn update_memory(&mut self)`
Updates memory usage to current value.

**Note**: Samples current process memory

## Registry and Management

### AnalyzerRegistry

Central registry for managing analyzers.

```rust
pub struct AnalyzerRegistry {
    // Internal implementation
}

impl AnalyzerRegistry {
    pub fn new() -> Self;
    pub fn register(&mut self, analyzer: Box<dyn Analyzer>) -> Result<()>;
    pub fn get_analyzer(&self, id: &AnalyzerId) -> Option<&dyn Analyzer>;
    pub fn list_analyzers(&self) -> Vec<&dyn Analyzer>;
    pub fn analyze_all_parallel(&self, context: &AnalyzerContext) -> Result<Vec<AnalysisResult>>;
    pub fn get_stats(&self) -> RegistryStats;
}
```

#### Methods

##### `fn new() -> Self`
Creates new empty registry.

**Returns**: New registry instance

##### `fn register(&mut self, analyzer: Box<dyn Analyzer>) -> Result<()>`
Registers analyzer with registry.

**Parameters**:
- `analyzer`: Boxed analyzer implementation

**Returns**: `Ok(())` on success, error if ID conflicts
**Note**: Initializes analyzer with default config

##### `fn get_analyzer(&self, id: &AnalyzerId) -> Option<&dyn Analyzer>`
Retrieves analyzer by ID.

**Parameters**:
- `id`: Analyzer ID to search for

**Returns**: Analyzer reference if found

##### `fn list_analyzers(&self) -> Vec<&dyn Analyzer>`
Lists all registered analyzers.

**Returns**: Vector of analyzer references

##### `fn analyze_all_parallel(&self, context: &AnalyzerContext) -> Result<Vec<AnalysisResult>>`
Runs all applicable analyzers in parallel.

**Parameters**:
- `context`: Analysis context

**Returns**: Results from all analyzers
**Note**: Filters by language support automatically
**Thread Safety**: Runs analyzers concurrently

##### `fn get_stats(&self) -> RegistryStats`
Returns registry statistics.

**Returns**: Statistics about registered analyzers
**See**: [RegistryStats](#registrystats)

### AnalyzerConfig

Configuration for individual analyzers.

```rust
pub struct AnalyzerConfig {
    pub settings: std::collections::HashMap<String, String>,
    pub enabled: bool,
    pub severity_override: Option<ViolationSeverity>,
}

impl AnalyzerConfig {
    pub fn new() -> Self;
    pub fn with_setting(mut self, key: String, value: String) -> Self;
    pub fn with_enabled(mut self, enabled: bool) -> Self;
    pub fn get_setting(&self, key: &str) -> Option<&String>;
}
```

#### Fields

##### `settings: HashMap<String, String>`
Analyzer-specific configuration settings.

**Use**: Thresholds, patterns, feature flags

##### `enabled: bool`
Whether analyzer is enabled.

**Default**: `true`

##### `severity_override: Option<ViolationSeverity>`
Override default violation severity.

**Use**: Organizational policy enforcement

#### Methods

##### `fn new() -> Self`
Creates new default configuration.

**Returns**: Empty configuration with enabled=true

##### `fn with_setting(mut self, key: String, value: String) -> Self`
Adds configuration setting (builder pattern).

**Parameters**:
- `key`: Setting name
- `value`: Setting value

**Returns**: Modified configuration

##### `fn with_enabled(mut self, enabled: bool) -> Self`
Sets enabled state (builder pattern).

**Parameters**:
- `enabled`: Whether analyzer is enabled

**Returns**: Modified configuration

##### `fn get_setting(&self, key: &str) -> Option<&String>`
Retrieves configuration setting.

**Parameters**:
- `key`: Setting name

**Returns**: Setting value if present

### RegistryStats

Statistics about analyzer registry.

```rust
pub struct RegistryStats {
    pub total_analyzers: usize,
    pub enabled_analyzers: usize,
    pub supported_languages: std::collections::HashSet<Language>,
    pub categories: std::collections::HashSet<String>,
}
```

#### Fields

##### `total_analyzers: usize`
Total number of registered analyzers.

##### `enabled_analyzers: usize`
Number of enabled analyzers.

##### `supported_languages: HashSet<Language>`
All languages supported by any analyzer.

##### `categories: HashSet<String>`
All categories represented in registry.

## Validation Framework

### AnalyzerValidator

High-level interface for code validation.

```rust
pub struct AnalyzerValidator {
    // Internal implementation
}

impl AnalyzerValidator {
    pub fn new(registry: AnalyzerRegistry) -> Self;
    pub fn analyze_code(&self, source: &str, language: Language) -> Result<Vec<AnalysisResult>>;
    pub fn analyze_file(&self, file_path: &str) -> Result<Vec<AnalysisResult>>;
    pub fn analyze_with_context(&self, context: &AnalyzerContext) -> Result<Vec<AnalysisResult>>;
}
```

#### Methods

##### `fn new(registry: AnalyzerRegistry) -> Self`
Creates validator with analyzer registry.

**Parameters**:
- `registry`: Configured analyzer registry

**Returns**: New validator instance

##### `fn analyze_code(&self, source: &str, language: Language) -> Result<Vec<AnalysisResult>>`
Analyzes source code string.

**Parameters**:
- `source`: Source code to analyze
- `language`: Programming language

**Returns**: Analysis results from all applicable analyzers
**Note**: Parses AST automatically

##### `fn analyze_file(&self, file_path: &str) -> Result<Vec<AnalysisResult>>`
Analyzes file by path.

**Parameters**:
- `file_path`: Path to source file

**Returns**: Analysis results
**Note**: Detects language from file extension

##### `fn analyze_with_context(&self, context: &AnalyzerContext) -> Result<Vec<AnalysisResult>>`
Analyzes with provided context.

**Parameters**:
- `context`: Pre-built analysis context

**Returns**: Analysis results

### AnalyzerValidationBuilder

Builder for validation operations.

```rust
pub struct AnalyzerValidationBuilder {
    // Internal implementation
}

impl AnalyzerValidationBuilder {
    pub fn new() -> Self;
    pub fn with_registry(self, registry: AnalyzerRegistry) -> Self;
    pub fn with_config(self, config: AnalyzerConfig) -> Self;
    pub fn analyze_code(self, source: &str, language: Language) -> Result<Vec<AnalysisResult>>;
}
```

#### Methods

##### `fn new() -> Self`
Creates new validation builder.

**Returns**: Empty builder

##### `fn with_registry(self, registry: AnalyzerRegistry) -> Self`
Sets analyzer registry (builder pattern).

**Parameters**:
- `registry`: Analyzer registry to use

**Returns**: Modified builder

##### `fn with_config(self, config: AnalyzerConfig) -> Self`
Sets analyzer configuration (builder pattern).

**Parameters**:
- `config`: Configuration to apply

**Returns**: Modified builder

##### `fn analyze_code(self, source: &str, language: Language) -> Result<Vec<AnalysisResult>>`
Performs analysis with built configuration.

**Parameters**:
- `source`: Source code to analyze
- `language`: Programming language

**Returns**: Analysis results

## Helper Functions

### validate_with_analyzers

Convenience function for quick analysis.

```rust
pub fn validate_with_analyzers(
    source: &str,
    language: Language,
    analyzers: Vec<Box<dyn Analyzer>>
) -> Result<Vec<AnalysisResult>>;
```

**Parameters**:
- `source`: Source code to analyze
- `language`: Programming language  
- `analyzers`: Vector of analyzers to use

**Returns**: Analysis results from all analyzers
**Note**: Creates temporary registry internally

## Error Types

Analysis operations return `Result<T, Error>` where `Error` includes:

- `AnalyzerError`: Analyzer-specific failures
- `RegistryError`: Registry operation failures  
- `ConfigurationError`: Configuration issues
- `ParseError`: AST parsing failures
- `SystemError`: System-level failures

See `zeke_core::Error` for complete error type definitions.

## Thread Safety

- All trait methods must be thread-safe (`Send + Sync`)
- Registry supports concurrent analyzer execution
- Analysis contexts are immutable during analysis
- Results can be safely shared between threads

## Performance Considerations

- Set appropriate `performance_cost` in capabilities
- Use `supports_parallel: false` only when necessary
- Cache expensive computations in analyzer state
- Profile with realistic codebases
- Consider memory usage for large files

## Integration Examples

### Basic Usage

```rust
use zeke_hygiene::*;

// Create registry and register analyzers
let mut registry = AnalyzerRegistry::new();
registry.register(Box::new(SimpleAnalyzer::new()))?;

// Create validator and analyze code
let validator = AnalyzerValidator::new(registry);
let results = validator.analyze_code("fn main() {}", Language::Rust)?;

// Process results
for result in results {
    for violation in result.violations {
        println!("{}: {}", violation.severity.to_string(), violation.message);
    }
}
```

### Builder Pattern

```rust
let results = AnalyzerValidationBuilder::new()
    .with_registry(registry)
    .with_config(AnalyzerConfig::new().with_setting("max_complexity".to_string(), "10".to_string()))
    .analyze_code("fn main() {}", Language::Rust)?;
```

### Custom Configuration

```rust
let config = AnalyzerConfig::new()
    .with_setting("naming_pattern".to_string(), "^[a-z_][a-z0-9_]*$".to_string())
    .with_enabled(true);

let mut analyzer = MyCustomAnalyzer::new();
analyzer.initialize(&config)?;
```

This API reference provides complete documentation for the Zeke analyzer interface. Use it alongside the development guide for implementing custom analyzers.