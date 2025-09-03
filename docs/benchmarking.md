# Zeke Performance Benchmarking Guide

## Overview

The Zeke system includes comprehensive performance benchmarking using [Criterion.rs](https://github.com/bheisler/criterion.rs) for statistical analysis and regression detection. This document explains how to interpret benchmark results and understand performance targets.

## Benchmark Categories

### 1. AST Parsing Operations

**Location**: `benchmark_ast_parsing`
**Purpose**: Measure parsing performance across supported languages

#### Performance Targets
- **Rust parsing**: < 150μs for medium files (~2KB)
- **TypeScript parsing**: < 200μs for medium files (~2KB)
- **Throughput**: > 1MB/s parsing rate

#### Key Metrics
- `rust_parsing/medium_file`: Parse typical Rust source files
- `typescript_parsing/medium_file`: Parse typical TypeScript source files
- `rust_parsing_throughput`: Raw parsing throughput measurement

#### Regression Detection
- Alert threshold: 200% increase from baseline
- Critical threshold: 300% increase (CI failure)

### 2. Schema Operations

**Location**: `benchmark_schema_operations`
**Purpose**: Measure GraphQL schema processing performance

#### Performance Targets
- **Schema parsing**: < 50μs for typical schemas
- **Schema validation**: < 25μs for validated schemas
- **Schema introspection**: < 10μs for type lookups

#### Key Metrics
- `schema_parsing/graphql_schema`: Parse GraphQL schema definitions
- `schema_validation`: Validate parsed schemas
- `schema_introspection`: Type information retrieval

### 3. Semantic Search Operations

**Location**: `benchmark_semantic_search`  
**Purpose**: Measure semantic search and similarity computation performance

#### Performance Targets
- **Single query search**: < 500ms for small codebases
- **Batch search processing**: < 100ms per query
- **Vector similarity**: < 1μs per comparison

#### Key Metrics
- `single_query_search`: Individual search query performance
- `batch_search`: Multiple query processing efficiency
- `vector_similarity`: Raw similarity computation speed

### 4. Requirement Processing

**Location**: `benchmark_requirement_processing`
**Purpose**: Measure requirement analysis and processing performance

#### Performance Targets
- **Requirement parsing**: < 100μs for typical requirements
- **Requirement validation**: < 50μs for parsed requirements
- **Requirement analysis**: < 200μs for complexity analysis

### 5. Integrated Workflow

**Location**: `benchmark_integrated_workflow`
**Purpose**: Measure end-to-end system performance

#### Performance Targets
- **Full workflow**: < 1000ms for complete analysis cycle

#### Key Metrics
- `full_code_analysis_workflow`: Parse → Extract → Search → Validate cycle

## Running Benchmarks

### Local Development

```bash
# Run all benchmarks
cargo bench

# Run specific benchmark group
cargo bench ast_parsing

# Run with baseline comparison
cargo bench -- --save-baseline main
cargo bench -- --baseline main

# Generate detailed reports
cargo bench -- --output-format json
```

### Benchmark Configuration

Benchmarks are configured in `.bencher.json`:
- Performance thresholds for each operation
- Alert boundaries for regression detection
- Units and measurement targets

### Interpreting Results

#### Statistical Significance
- Criterion.rs provides statistical analysis with confidence intervals
- Look for consistent trends across multiple runs
- Pay attention to variance and outliers

#### Key Metrics to Monitor
1. **Mean execution time**: Primary performance indicator
2. **Standard deviation**: Performance consistency
3. **Throughput**: Operations per second
4. **Regression percentage**: Change from baseline

#### Warning Signs
- **High variance**: Inconsistent performance, investigate system load
- **Gradual degradation**: Performance drift over time
- **Sharp increases**: Potential performance regression

## CI Integration

### Automated Benchmarking
- Benchmarks run on every merge to `main`
- Results stored in GitHub Actions artifacts
- Historical trending via benchmark-action
- Automatic regression detection with alerts

### Performance Gates
- **Alert threshold**: 200% increase triggers notification
- **Failure threshold**: 300% increase fails CI
- **Team notification**: Maintainers alerted on regressions

### Benchmark Storage
- Results retained for 30 days in CI artifacts
- Long-term trending data in repository GitHub Pages
- JSON output available for external analysis

## Performance Optimization Guidelines

### General Principles
1. **Profile before optimizing**: Use benchmarks to identify bottlenecks
2. **Measure impact**: Verify optimizations with before/after benchmarks
3. **Consider trade-offs**: Balance performance vs. code clarity
4. **Test thoroughly**: Ensure optimizations don't break functionality

### Common Optimization Areas

#### AST Parsing
- **Parser caching**: Reuse parsers when possible
- **Incremental parsing**: Parse only changed sections
- **Memory management**: Minimize allocations in hot paths

#### Semantic Search
- **Embedding caching**: Cache computed embeddings
- **Index optimization**: Use efficient similarity indices
- **Batch processing**: Process multiple queries together

#### Schema Operations
- **Schema caching**: Cache parsed and validated schemas
- **Lazy loading**: Load schema components on demand
- **Validation optimization**: Skip redundant validation steps

## Troubleshooting Performance Issues

### Common Issues
1. **Cold start effects**: First benchmark run may be slower
2. **System load**: Background processes affecting results
3. **Memory pressure**: Garbage collection impacting timing
4. **Thermal throttling**: CPU scaling affecting consistency

### Debug Strategies
1. **Isolate components**: Benchmark individual operations
2. **Profile with tools**: Use `perf`, `valgrind`, or `flamegraph`
3. **Compare baselines**: Use git bisect with benchmarks
4. **Load testing**: Verify performance under realistic conditions

## Benchmark Maintenance

### Regular Tasks
1. **Update baselines**: Refresh after significant improvements
2. **Review thresholds**: Adjust alert boundaries as system evolves
3. **Add new benchmarks**: Cover new critical operations
4. **Clean up obsolete**: Remove benchmarks for deprecated code

### Best Practices
1. **Representative data**: Use realistic test cases
2. **Stable environment**: Minimize external performance factors
3. **Version control**: Track benchmark changes with code changes
4. **Documentation**: Keep performance targets current

## Performance Targets Summary

| Operation | Target | Alert Threshold | Critical Threshold |
|-----------|--------|-----------------|-------------------|
| Rust Parsing | < 150μs | 300μs | 450μs |
| TypeScript Parsing | < 200μs | 400μs | 600μs |
| Schema Parsing | < 50μs | 100μs | 150μs |
| Single Search | < 500ms | 1000ms | 1500ms |
| Requirement Parse | < 100μs | 200μs | 300μs |
| Full Workflow | < 1000ms | 2000ms | 3000ms |

These targets ensure the Zeke system remains responsive and scalable for development workflows.