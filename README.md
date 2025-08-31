# Zeke

A documentation-first development system that treats structural documentation as the authoritative source of truth for all code changes. Named after Ezekiel's "wheels within wheels" - representing the recursive nature of planning, execution, and inspection cycles in software development.

## Core Principles

1. **Documentation Authority**: All structural changes must be documented first in GraphQL schema format before code implementation
2. **Requirement-Driven Development**: New functionality begins with requirement analysis and capability discovery
3. **Intelligent Code Reuse**: Semantic and structural analysis prevents wheel reinvention
4. **Zero Tolerance for Hygiene Violations**: Strict enforcement against debugging methods, temporary solutions, and orphaned code

## Quick Start

*Note: This project is in early development. Build instructions will be updated as implementation progresses.*

### Prerequisites

- Rust 1.70+ 
- Git

### Development Setup

```bash
# Clone the repository
git clone <repository-url>
cd zeke

# Build the project (once implemented)
cargo build

# Run tests (once implemented)
cargo test
```

## Project Status

This project is currently in the requirements and architecture phase. See the `exports/` directory for comprehensive project documentation including:

- `zeke-requirements.md` - All project requirements
- `zeke-architecture.md` - Architecture Decision Records (ADRs)  
- `zeke-tasks.md` - Implementation tasks
- `zeke-complete-architecture.md` - System architecture diagrams

## Technology Stack

- **Language**: Rust for core structural analysis and enforcement
- **Parsing**: Tree-sitter for language-agnostic AST manipulation
- **Documentation**: GraphQL schema as structural contract
- **Semantic Search**: Sentence transformers for capability matching
- **Vector Database**: Qdrant for semantic similarity search

## Contributing

*Contributing guidelines will be established as the project develops.*

## License

*License to be determined.*