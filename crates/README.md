# Zeke Workspace Crates

This directory contains the core Rust crates that implement the Zeke documentation-first development system.

## Crate Structure

### `zeke-core`
Core types, traits, and utilities used throughout the Zeke system. This crate provides:
- Component and requirement definitions
- Common error handling
- Shared type definitions
- Version management

### `zeke-ast`
AST parsing and analysis using Tree-sitter for multiple programming languages. Features:
- Language-agnostic AST parsing
- Anchor token management for stable code references
- Multi-language support (Rust, TypeScript, JavaScript)

### `zeke-schema`
GraphQL schema engine for documentation authority and code generation. Provides:
- Schema registry for managing GraphQL schemas
- Bidirectional sync between documentation and code
- Dependency graph analysis
- Version control for schema evolution

### `zeke-search`
Hybrid semantic and structural search using vector embeddings and GraphQL relationships. Includes:
- Semantic similarity search using CodeBERT embeddings
- Vector database integration (Qdrant)
- Capability index for code reuse detection
- Hybrid search combining semantic and structural matching

### `zeke-cli`
Command-line interface for the Zeke system. Features:
- Project initialization and configuration
- Code analysis and hygiene checking
- Integration with development workflows

## Development

Each crate follows Rust 2021 edition standards with comprehensive testing and documentation requirements.

### Building
```bash
# Build all crates
cargo build

# Build specific crate
cargo build -p zeke-core

# Run tests
cargo test

# Check compilation without building
cargo check
```

### Features
Each crate uses feature flags to enable optional functionality:
- `zeke-ast`: Language support (rust, typescript, javascript)
- `zeke-schema`: Server functionality
- `zeke-search`: Vector database backends