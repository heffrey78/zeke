# Zeke System Architecture

## High-Level System Architecture

```mermaid
flowchart TB
    subgraph "User Interface Layer"
        REQ[Requirement Input]
        HUMAN[Human Oversight Interface]
        IDE[IDE Integration]
    end
    
    subgraph "Core Zeke Engine"
        NLP[NLP Pipeline<br/>Requirement Translation]
        WORKFLOW[Development Workflow<br/>Orchestrator]
        CONFLICT[Conflict Resolution<br/>Engine]
    end
    
    subgraph "Knowledge Systems"
        SCHEMA[GraphQL Documentation<br/>Schema Registry]
        CAPABILITY[Capability Index<br/>Semantic + Structural Search]
        HYGIENE[Code Hygiene<br/>Engine]
    end
    
    subgraph "Generation Pipeline"
        LLM[Event-Driven<br/>LLM Pipeline]
        CODEGEN[Code Generation<br/>Engine]
        VALIDATION[Validation &<br/>Testing Engine]
    end
    
    subgraph "Storage & Tracking"
        ANCHOR[Anchor Token<br/>Management]
        STUB[Dependency Stub<br/>Tracker]
        LEARN[Continuous Learning<br/>Feedback System]
    end
    
    subgraph "External Integrations"
        MCP_LIFECYCLE[Lifecycle-MCP<br/>Requirements & Tasks]
        MCP_CONTEXT[Context7-MCP<br/>Library Documentation]
        TREESITTER[Tree-sitter<br/>AST Parser]
    end
    
    %% User flows
    REQ --> NLP
    HUMAN --> WORKFLOW
    IDE --> ANCHOR
    
    %% Core processing flow
    NLP --> CAPABILITY
    NLP --> SCHEMA
    WORKFLOW --> LLM
    CONFLICT --> WORKFLOW
    
    %% Knowledge system interactions
    CAPABILITY --> CODEGEN
    SCHEMA --> CODEGEN
    HYGIENE --> VALIDATION
    
    %% Generation pipeline
    LLM --> CODEGEN
    CODEGEN --> VALIDATION
    VALIDATION --> ANCHOR
    
    %% Tracking and learning
    ANCHOR --> STUB
    VALIDATION --> LEARN
    LEARN --> CAPABILITY
    
    %% External integrations
    MCP_LIFECYCLE --> WORKFLOW
    MCP_CONTEXT --> CAPABILITY
    TREESITTER --> HYGIENE
    TREESITTER --> ANCHOR
    
    %% Feedback loops
    STUB --> WORKFLOW
    HYGIENE --> CONFLICT
    HUMAN --> CONFLICT
```

## Detailed Component Interaction Flow

```mermaid
sequenceDiagram
    participant User
    participant NLP as NLP Pipeline
    participant Cap as Capability Index
    participant Schema as GraphQL Schema
    participant LLM as LLM Pipeline
    participant CodeGen as Code Generator
    participant Hygiene as Hygiene Engine
    participant Anchor as Anchor Tokens
    
    User->>NLP: "Add user search functionality"
    NLP->>Cap: Parse → [search, user, display]
    Cap->>Cap: Semantic search + GraphQL relationships
    Cap->>Schema: Find existing UserService, SearchAPI
    Schema->>LLM: Trigger event: schema_update_needed
    
    LLM->>CodeGen: Generate with context: {schema, capability_graph, patterns}
    CodeGen->>Hygiene: Validate against rules
    Hygiene-->>CodeGen: ✓ No forbidden patterns
    CodeGen->>Anchor: Update //@@METHOD:searchUsers:v1.0.0@@
    
    Anchor->>Schema: Sync documentation
    Schema->>Cap: Update capability embeddings
    Cap->>User: ✓ Implementation complete
```

## Data Flow Architecture

```mermaid
flowchart LR
    subgraph "Input Processing"
        REQ_TEXT[Natural Language<br/>Requirements]
        PARSED_REQ[Structured<br/>Requirements]
        CAPABILITIES[Required<br/>Capabilities]
    end
    
    subgraph "Knowledge Discovery"
        SEMANTIC_INDEX[Semantic<br/>Embeddings]
        GRAPHQL_SCHEMA[GraphQL<br/>Relationships]
        CAPABILITY_GRAPH[Capability<br/>Graph]
    end
    
    subgraph "Decision Making"
        REUSE_ANALYSIS[Reuse vs<br/>New Analysis]
        DEPENDENCY_PLAN[Dependency<br/>Resolution Plan]
        GENERATION_CONTEXT[LLM Generation<br/>Context]
    end
    
    subgraph "Code Generation"
        GENERATED_CODE[Generated<br/>Code]
        HYGIENE_CHECK[Hygiene<br/>Validation]
        ANCHOR_TOKENS[Anchor Token<br/>Integration]
    end
    
    subgraph "System Update"
        UPDATED_SCHEMA[Updated<br/>Schema]
        UPDATED_INDEX[Updated<br/>Index]
        RESOLVED_STUBS[Resolved<br/>Stubs]
    end
    
    REQ_TEXT --> PARSED_REQ
    PARSED_REQ --> CAPABILITIES
    
    CAPABILITIES --> SEMANTIC_INDEX
    CAPABILITIES --> GRAPHQL_SCHEMA
    SEMANTIC_INDEX --> CAPABILITY_GRAPH
    GRAPHQL_SCHEMA --> CAPABILITY_GRAPH
    
    CAPABILITY_GRAPH --> REUSE_ANALYSIS
    REUSE_ANALYSIS --> DEPENDENCY_PLAN
    DEPENDENCY_PLAN --> GENERATION_CONTEXT
    
    GENERATION_CONTEXT --> GENERATED_CODE
    GENERATED_CODE --> HYGIENE_CHECK
    HYGIENE_CHECK --> ANCHOR_TOKENS
    
    ANCHOR_TOKENS --> UPDATED_SCHEMA
    ANCHOR_TOKENS --> UPDATED_INDEX
    ANCHOR_TOKENS --> RESOLVED_STUBS
    
    UPDATED_INDEX -.-> SEMANTIC_INDEX
    UPDATED_SCHEMA -.-> GRAPHQL_SCHEMA
```

## Technical Stack Architecture

```mermaid
flowchart TD
    subgraph "Language Core - Rust"
        AST[Tree-sitter<br/>AST Analysis]
        EMBED[Sentence Transformers<br/>Semantic Embeddings]
        GRAPH[petgraph<br/>Dependency Graphs]
    end
    
    subgraph "Schema & Query - GraphQL"
        SDL[Schema Definition<br/>Language]
        RESOLVER[GraphQL Resolvers<br/>Component Queries]
        INTROSPECT[Schema Introspection<br/>& Validation]
    end
    
    subgraph "AI Integration"
        LLM_API[LLM API<br/>Code Generation]
        CONTEXT_ASSEMBLY[Context Assembly<br/>Pipeline]
        VALIDATION_LLM[Validation<br/>LLM Checks]
    end
    
    subgraph "Storage"
        VECTOR_DB[Vector Database<br/>Capability Embeddings]
        SCHEMA_STORE[Schema Store<br/>Versioned Schemas]
        STUB_TRACKER[Stub Tracking<br/>Database]
    end
    
    AST --> EMBED
    EMBED --> VECTOR_DB
    SDL --> RESOLVER
    RESOLVER --> INTROSPECT
    
    VECTOR_DB --> CONTEXT_ASSEMBLY
    SCHEMA_STORE --> CONTEXT_ASSEMBLY
    CONTEXT_ASSEMBLY --> LLM_API
    LLM_API --> VALIDATION_LLM
    
    GRAPH --> STUB_TRACKER
    VALIDATION_LLM --> SCHEMA_STORE
```

## Key Architecture Principles Illustrated

1. **Documentation Authority**: GraphQL Schema is central to all operations
2. **Hybrid Intelligence**: Semantic embeddings + structural relationships
3. **Event-Driven Flow**: Schema changes trigger cascading updates
4. **Progressive Refinement**: Stub resolution enables continuous improvement
5. **Human Oversight**: Multiple intervention points for quality control