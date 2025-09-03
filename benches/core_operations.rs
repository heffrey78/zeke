use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::time::Duration;
use zeke_ast::parser::AstParser;
use zeke_core::requirement::Requirement;
use zeke_schema::registry::SchemaRegistry;
use zeke_search::similarity::SimilaritySearch;

const SAMPLE_RUST_CODE: &str = r#"
use std::collections::HashMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub version: semver::Version,
    pub metadata: HashMap<String, String>,
}

impl Component {
    pub fn new(id: String, name: String) -> Self {
        Self {
            id,
            name,
            version: semver::Version::new(0, 1, 0),
            metadata: HashMap::new(),
        }
    }
    
    pub fn add_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }
    
    pub async fn validate(&self) -> Result<bool, Box<dyn std::error::Error>> {
        // Validation logic
        Ok(!self.id.is_empty() && !self.name.is_empty())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut component = Component::new(
        "comp-001".to_string(),
        "Example Component".to_string()
    );
    
    component.add_metadata("author".to_string(), "Zeke System".to_string());
    component.add_metadata("category".to_string(), "core".to_string());
    
    let is_valid = component.validate().await?;
    println!("Component valid: {}", is_valid);
    
    Ok(())
}
"#;

const SAMPLE_TYPESCRIPT_CODE: &str = r#"
interface ComponentMetadata {
  author: string;
  category: string;
  tags?: string[];
}

class Component {
  public readonly id: string;
  public name: string;
  public version: string;
  private metadata: ComponentMetadata;

  constructor(id: string, name: string) {
    this.id = id;
    this.name = name;
    this.version = "0.1.0";
    this.metadata = {
      author: "Unknown",
      category: "default"
    };
  }

  public addMetadata(key: keyof ComponentMetadata, value: any): void {
    (this.metadata as any)[key] = value;
  }

  public async validate(): Promise<boolean> {
    return this.id.length > 0 && this.name.length > 0;
  }

  public toJSON(): object {
    return {
      id: this.id,
      name: this.name,
      version: this.version,
      metadata: this.metadata
    };
  }
}

export { Component, ComponentMetadata };
"#;

const SAMPLE_GRAPHQL_SCHEMA: &str = r#"
type Component {
  id: ID!
  name: String!
  version: String!
  metadata: ComponentMetadata
  createdAt: DateTime!
  updatedAt: DateTime!
}

type ComponentMetadata {
  author: String!
  category: String!
  tags: [String!]
  description: String
}

type Query {
  component(id: ID!): Component
  components(
    filter: ComponentFilter
    limit: Int = 10
    offset: Int = 0
  ): [Component!]!
  
  searchComponents(
    query: String!
    limit: Int = 10
    similarity: Float = 0.7
  ): [ComponentSearchResult!]!
}

type Mutation {
  createComponent(input: CreateComponentInput!): Component!
  updateComponent(id: ID!, input: UpdateComponentInput!): Component!
  deleteComponent(id: ID!): Boolean!
}

input ComponentFilter {
  category: String
  author: String
  tags: [String!]
  createdAfter: DateTime
  createdBefore: DateTime
}

input CreateComponentInput {
  name: String!
  metadata: ComponentMetadataInput
}

input UpdateComponentInput {
  name: String
  metadata: ComponentMetadataInput
}

input ComponentMetadataInput {
  author: String
  category: String
  tags: [String!]
  description: String
}

type ComponentSearchResult {
  component: Component!
  similarity: Float!
  highlights: [String!]
}

scalar DateTime
"#;

fn benchmark_ast_parsing(c: &mut Criterion) {
    let mut group = c.benchmark_group("ast_parsing");
    
    // Benchmark Rust parsing
    group.bench_with_input(
        BenchmarkId::new("rust_parsing", "medium_file"),
        &SAMPLE_RUST_CODE,
        |b, code| {
            b.iter(|| {
                let parser = AstParser::new();
                black_box(parser.parse_rust(black_box(code)).unwrap())
            })
        },
    );
    
    // Benchmark TypeScript parsing
    group.bench_with_input(
        BenchmarkId::new("typescript_parsing", "medium_file"),
        &SAMPLE_TYPESCRIPT_CODE,
        |b, code| {
            b.iter(|| {
                let parser = AstParser::new();
                black_box(parser.parse_typescript(black_box(code)).unwrap())
            })
        },
    );
    
    // Benchmark parsing throughput
    group.throughput(Throughput::Bytes(SAMPLE_RUST_CODE.len() as u64));
    group.bench_function("rust_parsing_throughput", |b| {
        let parser = AstParser::new();
        b.iter(|| {
            black_box(parser.parse_rust(black_box(SAMPLE_RUST_CODE)).unwrap())
        })
    });
    
    group.finish();
}

fn benchmark_schema_operations(c: &mut Criterion) {
    let mut group = c.benchmark_group("schema_operations");
    
    // Schema parsing benchmark
    group.bench_with_input(
        BenchmarkId::new("schema_parsing", "graphql_schema"),
        &SAMPLE_GRAPHQL_SCHEMA,
        |b, schema| {
            b.iter(|| {
                let registry = SchemaRegistry::new();
                black_box(registry.parse_schema(black_box(schema)).unwrap())
            })
        },
    );
    
    // Schema validation benchmark
    group.bench_function("schema_validation", |b| {
        let registry = SchemaRegistry::new();
        let parsed_schema = registry.parse_schema(SAMPLE_GRAPHQL_SCHEMA).unwrap();
        
        b.iter(|| {
            black_box(registry.validate_schema(black_box(&parsed_schema)).unwrap())
        })
    });
    
    // Schema introspection benchmark
    group.bench_function("schema_introspection", |b| {
        let registry = SchemaRegistry::new();
        let parsed_schema = registry.parse_schema(SAMPLE_GRAPHQL_SCHEMA).unwrap();
        
        b.iter(|| {
            black_box(registry.get_type_info(black_box(&parsed_schema), "Component").unwrap())
        })
    });
    
    group.finish();
}

fn benchmark_semantic_search(c: &mut Criterion) {
    let mut group = c.benchmark_group("semantic_search");
    
    let search_queries = vec![
        "component validation logic",
        "async function implementation",
        "metadata management system", 
        "error handling patterns",
        "serialization and deserialization",
    ];
    
    let code_samples = vec![
        SAMPLE_RUST_CODE,
        SAMPLE_TYPESCRIPT_CODE,
        SAMPLE_GRAPHQL_SCHEMA,
    ];
    
    // Single query search benchmark
    group.bench_function("single_query_search", |b| {
        let similarity_search = SimilaritySearch::new();
        let query = search_queries[0];
        
        b.iter(|| {
            black_box(
                similarity_search
                    .search_similar_code(black_box(query), black_box(&code_samples))
                    .unwrap()
            )
        })
    });
    
    // Batch search benchmark
    group.bench_function("batch_search", |b| {
        let similarity_search = SimilaritySearch::new();
        
        b.iter(|| {
            for query in &search_queries {
                black_box(
                    similarity_search
                        .search_similar_code(black_box(query), black_box(&code_samples))
                        .unwrap()
                );
            }
        })
    });
    
    // Vector similarity computation benchmark
    group.bench_function("vector_similarity", |b| {
        let similarity_search = SimilaritySearch::new();
        let embeddings = similarity_search.generate_embeddings(&code_samples).unwrap();
        let query_embedding = similarity_search.generate_query_embedding(search_queries[0]).unwrap();
        
        b.iter(|| {
            for embedding in &embeddings {
                black_box(
                    similarity_search
                        .compute_similarity(black_box(&query_embedding), black_box(embedding))
                );
            }
        })
    });
    
    group.finish();
}

fn benchmark_requirement_processing(c: &mut Criterion) {
    let mut group = c.benchmark_group("requirement_processing");
    
    let sample_requirement_text = r#"
    As a developer using the Zeke system, I need the ability to perform semantic code search 
    across multiple programming languages so that I can quickly find relevant code examples 
    and reusable components that match my development needs. The system should support 
    natural language queries, provide relevance scoring, and highlight matching code sections.
    
    Acceptance Criteria:
    - Support search across Rust, TypeScript, JavaScript, and Python codebases
    - Return results with similarity scores above 0.7 threshold
    - Highlight matching code sections in search results  
    - Support fuzzy matching for variable names and function signatures
    - Process search queries under 500ms for codebases up to 100MB
    - Cache embeddings to improve subsequent search performance
    "#;
    
    // Requirement parsing benchmark
    group.bench_function("requirement_parsing", |b| {
        b.iter(|| {
            black_box(
                Requirement::from_text(black_box(sample_requirement_text)).unwrap()
            )
        })
    });
    
    // Requirement validation benchmark  
    group.bench_function("requirement_validation", |b| {
        let requirement = Requirement::from_text(sample_requirement_text).unwrap();
        
        b.iter(|| {
            black_box(requirement.validate().unwrap())
        })
    });
    
    // Requirement analysis benchmark
    group.bench_function("requirement_analysis", |b| {
        let requirement = Requirement::from_text(sample_requirement_text).unwrap();
        
        b.iter(|| {
            black_box(requirement.analyze_complexity().unwrap())
        })
    });
    
    group.finish();
}

fn benchmark_integrated_workflow(c: &mut Criterion) {
    let mut group = c.benchmark_group("integrated_workflow");
    group.measurement_time(Duration::from_secs(10));
    
    // End-to-end workflow: parse code, extract requirements, perform search
    group.bench_function("full_code_analysis_workflow", |b| {
        b.iter(|| {
            // Parse AST
            let parser = AstParser::new();
            let ast = black_box(parser.parse_rust(black_box(SAMPLE_RUST_CODE)).unwrap());
            
            // Extract implied requirements
            let requirements = black_box(parser.extract_requirements(&ast).unwrap());
            
            // Perform semantic search
            let similarity_search = SimilaritySearch::new();
            let search_results = black_box(
                similarity_search
                    .search_similar_code("validation logic", &[SAMPLE_RUST_CODE, SAMPLE_TYPESCRIPT_CODE])
                    .unwrap()
            );
            
            // Validate schema if present
            let registry = SchemaRegistry::new();
            let _schema_valid = black_box(registry.parse_schema(SAMPLE_GRAPHQL_SCHEMA).unwrap());
            
            (ast, requirements, search_results)
        })
    });
    
    group.finish();
}

criterion_group!(
    benches,
    benchmark_ast_parsing,
    benchmark_schema_operations, 
    benchmark_semantic_search,
    benchmark_requirement_processing,
    benchmark_integrated_workflow
);

criterion_main!(benches);