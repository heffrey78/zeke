# ADR-016: Capability Ontology and Controlled Vocabulary

- **Type**: ADR
- **Status**: Proposed
- **Created**: 2025-08-31
- **Updated**: 2025-08-31
- **Authors**: Architecture Analyst

## Context

The Zeke system relies heavily on semantic understanding of code capabilities for requirement matching, code reuse detection, and intelligent code generation. Currently, ADR-005 mentions sentence transformers for semantic matching, but there's no structured approach to capability vocabulary, taxonomy management, or semantic consistency across the system. Without a controlled ontology, the system faces challenges in:

1. **Inconsistent Vocabulary**: Different components may use varying terms for the same capabilities
2. **Synonym Resolution**: Similar capabilities described differently cannot be matched effectively  
3. **Taxonomy Structure**: No hierarchical relationship between related capabilities
4. **Community Governance**: No process for evolving and maintaining the capability vocabulary
5. **Cross-Language Mapping**: No standardized way to relate capabilities across programming languages

## Decision

Implement a three-tier capability ontology with community governance:

### Tier 1: Core Programming Concepts (Universal)
- **Data Operations**: CRUD, transform, validate, serialize, parse
- **Control Flow**: iterate, condition, exception, async, callback
- **System Integration**: network, database, filesystem, authentication
- **Algorithm Categories**: sort, search, hash, encrypt, compress
- **UI/UX Patterns**: render, event, navigation, layout, validation

### Tier 2: Domain-Specific Vocabularies (Contextual)
- **Web Development**: REST API, GraphQL, middleware, session, routing
- **Data Science**: transform, analyze, visualize, model, predict
- **DevOps**: deploy, monitor, backup, scale, orchestrate
- **Security**: authenticate, authorize, encrypt, audit, sanitize

### Tier 3: Technology-Specific Terms (Implementation)
- **React**: hook, component, state, effect, context
- **Rust**: ownership, lifetime, trait, borrow, unsafe
- **Database**: transaction, index, migration, schema, query

### Governance Structure
- **Core Ontology Steward**: Maintains Tier 1 consistency and evolution
- **Domain Experts**: Manage Tier 2 vocabularies for specific domains
- **Community Contributions**: Process for proposing new terms and mappings
- **Automated Validation**: Consistency checking and conflict detection

### Technical Implementation
- **OWL/RDF-based ontology** with formal semantic relationships
- **Elasticsearch with synonym filters** for runtime query expansion
- **Embedding alignment** to ensure semantic search consistency
- **Version control** for ontology evolution with migration strategies
- **API layer** for ontology queries and updates

## Decision Drivers

- **Semantic Consistency**: Ensure uniform capability understanding across system components
- **Search Accuracy**: Improve capability discovery through standardized vocabulary
- **Community Scalability**: Enable distributed ontology maintenance across domains
- **Technology Evolution**: Accommodate new frameworks and paradigms over time
- **Cross-Language Portability**: Enable capability matching across programming languages
- **Integration with Existing Components**: Work seamlessly with semantic search and LLM pipelines

## Considered Options

1. **Free-form tagging with clustering**: Simple but lacks structure and governance
2. **Fixed hierarchical taxonomy**: Structured but inflexible for evolution
3. **Machine learning-based ontology extraction**: Automated but lacks human expertise
4. **Three-tier governed ontology**: Balanced structure with community input
5. **External ontology adoption (schema.org, etc.)**: Standard but not code-specific

## Consequences

### Positive
- **Improved Search Accuracy**: Standardized vocabulary enhances capability discovery
- **Cross-Domain Consistency**: Unified understanding of capabilities across different domains
- **Community Governance**: Distributed maintenance and evolution of vocabulary
- **Semantic Search Enhancement**: Better query expansion and synonym resolution
- **LLM Context Improvement**: More precise context assembly for code generation

### Negative
- **Initial Setup Complexity**: Significant effort to establish core ontology and governance
- **Governance Overhead**: Ongoing maintenance and community coordination required
- **Migration Effort**: Existing capability descriptions need alignment with new ontology
- **Performance Impact**: Additional ontology queries and validation steps

### Risks
- **Community Adoption**: Governance model may not attract sufficient expert participation
- **Ontology Drift**: Lack of enforcement could lead to inconsistent usage over time
- **Technology Obsolescence**: Rapid technology evolution may outpace ontology updates

## Implementation Phases

### Phase 1: Core Ontology Foundation (Weeks 1-4)
- Define Tier 1 universal programming concepts
- Implement OWL/RDF ontology structure
- Create initial Elasticsearch synonym mappings
- Establish governance roles and processes

### Phase 2: Domain-Specific Extensions (Weeks 5-8)
- Develop Tier 2 vocabularies for web, data, security domains
- Implement community contribution process
- Create automated consistency validation
- Integrate with existing semantic search infrastructure

### Phase 3: Technology Integration (Weeks 9-12)
- Add Tier 3 technology-specific terms
- Implement embedding alignment verification
- Create migration tools for existing capability descriptions
- Deploy API layer for ontology access

### Phase 4: Community Governance (Weeks 13-16)
- Launch community governance process
- Create documentation and contribution guidelines
- Implement ontology versioning and evolution process
- Monitor and optimize performance impact

## Success Metrics

- **Search Accuracy**: >95% relevant results for capability queries
- **Vocabulary Consistency**: <2% term conflicts across domains
- **Community Engagement**: >10 domain experts actively contributing
- **Query Performance**: <100ms ontology resolution time
- **Coverage Completeness**: >90% of existing capabilities mapped to ontology

## Related ADRs

- **ADR-005**: Sentence Transformers for Semantic Capability Matching (enhanced by ontology)
- **ADR-008**: Hybrid Semantic Search with Fallback Strategies (uses ontology for query expansion)
- **ADR-011**: GraphQL Schema + Semantic Search Hybrid Architecture (integrates with ontology API)
- **ADR-017**: Vector Database and Embedding Infrastructure (requires embedding alignment)

## Linked Requirements

- REQ-0002-FUNC-00: Capability Index System
- REQ-0006-FUNC-00: Natural Language Requirement to Capability Translation Engine
- REQ-0008-FUNC-00: Requirement Decomposition and Task Generation Pipeline