# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Architecture

**Zeke** is a documentation-first development system that treats structural documentation as the authoritative source of truth for all code changes. Named after Ezekiel's "wheels within wheels" - representing the recursive nature of planning, execution, and inspection cycles in software development.

### Core Principles

1. **Documentation Authority**: All structural changes must be documented first in GraphQL schema format before code implementation
2. **Requirement-Driven Development**: New functionality begins with requirement analysis and capability discovery
3. **Intelligent Code Reuse**: Semantic and structural analysis prevents wheel reinvention
4. **Zero Tolerance for Hygiene Violations**: Strict enforcement against debugging methods, temporary solutions, and orphaned code

### System Components

#### Documentation Schema (GraphQL)
- Component definitions with semantic versioning
- Dependency graphs and impact analysis
- Invariants, test coverage, and complexity metrics  
- Change history with agent attribution
- Anchor tokens for precise code location (not line numbers)

#### Capability Index
- Semantic embeddings of all existing functionality
- Similarity matching for requirement discovery
- Adaptation analysis (direct reuse vs. wrapper vs. new implementation)
- Learning from implementation feedback

#### Code Hygiene Engine
- Forbidden pattern detection (\_new, \_fixed, \_temp suffixes)
- Duplicate logic prevention
- Mandatory unit test enforcement for new methods
- Structural constraint validation

### Development Workflow

#### For New Requirements:
1. Parse requirement into semantic capabilities
2. Search existing codebase for similar functionality
3. Analyze reuse vs. new implementation decision
4. Update GraphQL documentation schema
5. Generate/modify code from documentation
6. Validate structural consistency
7. Update metadata (coverage, complexity, dependencies)

#### For Code Changes:
1. Locate components using anchor tokens (never line numbers)
2. Validate against component invariants
3. Check for forbidden patterns and hygiene violations
4. Ensure bidirectional sync between documentation and code
5. Update change history with semantic versioning

### Technology Stack

- **Language**: Rust for core structural analysis and enforcement
- **Parsing**: Tree-sitter for language-agnostic AST manipulation  
- **Documentation**: GraphQL schema as structural contract
- **Semantic Search**: Sentence transformers for capability matching
- **Versioning**: Semantic versioning for all components

### Anchor Token System

Code locations are identified using stable markers instead of volatile line numbers:

```
//@@METHOD:getUserById:v1.2.0@@
async getUserById(id: string): Promise<User> {
  // Implementation
}
//@@END:getUserById@@
```

### Conflict Resolution

When documentation and code diverge:
- **Documentation always wins** - regenerate code from schema
- **Undocumented code discovery** - notify user for preservation decision
- **No silent drift** - continuous reconciliation monitoring

### Anti-Patterns Prevention

The system blocks:
- Method name suffixes like `_new`, `_fixed`, `_temp`, `_old`
- Debug prefixes like `test_`, `debug_`, `tmp_` 
- Duplicate logic implementation without justification
- New methods without accompanying unit tests
- Orphaned/unreferenced code components

### Agent Responsibilities

1. **Requirement Processing**: Always search for existing capabilities before proposing new implementations
2. **Schema Maintenance**: Update documentation before making code changes
3. **Hygiene Compliance**: Enforce code quality rules without exception
4. **Impact Analysis**: Consider dependency chains before structural modifications
5. **Test Coverage**: Ensure comprehensive testing for all new functionality

### MCP Server Integration

Zeke leverages two key MCP servers for enhanced functionality:

#### Lifecycle-MCP
- **Requirement Management**: Structured requirement interviews and analysis
- **Task Tracking**: Create implementation tasks from requirements with traceability
- **Status Management**: Track requirement and task lifecycle states
- **GitHub Integration**: Export tasks to GitHub Issues and sync status
- **Documentation Export**: Generate comprehensive project documentation
- **Architecture Decisions**: Record ADRs (Architecture Decision Records)

Key workflows:
- Use `start_requirement_interview` to capture new requirements systematically
- Use `trace_requirement` to follow implementation from requirement to code
- Use `create_task` to break down requirements into actionable development items
- Use `export_project_documentation` to maintain synchronized documentation

#### Context7
- **Library Documentation**: Access up-to-date documentation for any library/framework
- **Technology Decisions**: Research optimal libraries for implementation
- **Code Examples**: Get relevant code snippets and patterns
- **Integration Guidance**: Understand how to integrate external dependencies

Key workflows:
- Use `resolve-library-id` to find the correct library identifier
- Use `get-library-docs` to retrieve focused documentation for implementation
- Essential for GraphQL, Rust, Tree-sitter, and semantic search library decisions

### Integration with Zeke Principles

1. **Documentation Authority**: Lifecycle-MCP maintains requirement traceability and documentation exports align with GraphQL schema
2. **Requirement-Driven Development**: Structured interview process ensures thorough requirement analysis before implementation
3. **Intelligent Code Reuse**: Context7 provides library research to prevent reinventing existing solutions
4. **Zero Tolerance for Hygiene**: Task tracking enforces proper development lifecycle and prevents ad-hoc changes

### Key Commands

*Note: Commands will be added as the project develops and build/test infrastructure is established*
