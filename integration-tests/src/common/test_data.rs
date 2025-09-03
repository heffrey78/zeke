//! Test fixtures and sample data for integration tests

use once_cell::sync::Lazy;
use std::collections::HashMap;

/// Sample code snippets for testing
pub static TEST_CODE_SAMPLES: Lazy<TestCodeSamples> = Lazy::new(TestCodeSamples::new);

/// Test fixtures for integration tests
pub struct TestFixtures {
    pub embeddings: HashMap<String, Vec<f32>>,
    pub metadata: HashMap<String, serde_json::Value>,
}

impl TestFixtures {
    pub fn new() -> Self {
        let mut embeddings = HashMap::new();
        let mut metadata = HashMap::new();
        
        // Sample embeddings for consistent testing
        embeddings.insert(
            "rust_function".to_string(),
            (0..384).map(|i| (i as f32 * 0.01).sin()).collect(),
        );
        
        embeddings.insert(
            "typescript_class".to_string(),
            (0..384).map(|i| (i as f32 * 0.02).cos()).collect(),
        );

        // Sample metadata
        metadata.insert(
            "rust_function".to_string(),
            serde_json::json!({
                "language": "rust",
                "type": "function",
                "complexity": "medium"
            }),
        );
        
        metadata.insert(
            "typescript_class".to_string(),
            serde_json::json!({
                "language": "typescript", 
                "type": "class",
                "complexity": "high"
            }),
        );

        Self {
            embeddings,
            metadata,
        }
    }

    pub fn get_embedding(&self, key: &str) -> Option<&Vec<f32>> {
        self.embeddings.get(key)
    }

    pub fn get_metadata(&self, key: &str) -> Option<&serde_json::Value> {
        self.metadata.get(key)
    }
}

impl Default for TestFixtures {
    fn default() -> Self {
        Self::new()
    }
}

/// Sample code snippets for parsing and analysis tests
pub struct TestCodeSamples {
    pub rust_samples: Vec<&'static str>,
    pub typescript_samples: Vec<&'static str>,
    pub javascript_samples: Vec<&'static str>,
}

impl TestCodeSamples {
    fn new() -> Self {
        Self {
            rust_samples: vec![
                r#"
//@@METHOD:calculate_similarity:v1.0.0@@
pub fn calculate_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot_product / (norm_a * norm_b)
}
//@@END:calculate_similarity@@
                "#,
                r#"
//@@STRUCT:ComponentMetadata:v1.0.0@@
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentMetadata {
    pub id: String,
    pub name: String,
    pub version: semver::Version,
    pub dependencies: Vec<String>,
    pub capabilities: Vec<String>,
}
//@@END:ComponentMetadata@@
                "#,
                r#"
//@@METHOD:search_similar_components:v1.0.0@@
pub async fn search_similar_components(
    client: &QdrantClient,
    query_vector: Vec<f32>,
    collection: &str,
    limit: usize,
) -> Result<Vec<SearchResult>, QdrantError> {
    client
        .search_points(collection, query_vector, limit, None, None)
        .await
}
//@@END:search_similar_components@@
                "#,
            ],
            typescript_samples: vec![
                r#"
//@@CLASS:VectorStore:v1.0.0@@
export class VectorStore {
    private client: QdrantClient;
    private collection: string;

    constructor(client: QdrantClient, collection: string) {
        this.client = client;
        this.collection = collection;
    }

    async search(vector: number[], limit: number = 10): Promise<SearchResult[]> {
        return await this.client.search(this.collection, { vector, limit });
    }
}
//@@END:VectorStore@@
                "#,
                r#"
//@@INTERFACE:ComponentSchema:v1.0.0@@
interface ComponentSchema {
    id: string;
    name: string;
    type: 'function' | 'class' | 'interface' | 'type';
    signature: string;
    dependencies: string[];
    metadata: Record<string, unknown>;
}
//@@END:ComponentSchema@@
                "#,
            ],
            javascript_samples: vec![
                r#"
//@@FUNCTION:parseAST:v1.0.0@@
function parseAST(code, language) {
    const parser = new Parser();
    parser.setLanguage(languages[language]);
    return parser.parse(code);
}
//@@END:parseAST@@
                "#,
                r#"
//@@FUNCTION:extractComponents:v1.0.0@@
async function extractComponents(ast, metadata = {}) {
    const components = [];
    const cursor = ast.walk();
    
    do {
        const node = cursor.currentNode();
        if (isComponent(node)) {
            components.push({
                type: node.type,
                text: node.text,
                ...metadata
            });
        }
    } while (cursor.gotoNextSibling());
    
    return components;
}
//@@END:extractComponents@@
                "#,
            ],
        }
    }

    pub fn get_rust_sample(&self, index: usize) -> Option<&str> {
        self.rust_samples.get(index).copied()
    }

    pub fn get_typescript_sample(&self, index: usize) -> Option<&str> {
        self.typescript_samples.get(index).copied()
    }

    pub fn get_javascript_sample(&self, index: usize) -> Option<&str> {
        self.javascript_samples.get(index).copied()
    }

    pub fn all_samples(&self) -> impl Iterator<Item = (&str, &str)> {
        self.rust_samples.iter().map(|s| ("rust", *s))
            .chain(self.typescript_samples.iter().map(|s| ("typescript", *s)))
            .chain(self.javascript_samples.iter().map(|s| ("javascript", *s)))
    }
}

/// GraphQL schema test fixtures
pub const VALID_SCHEMA: &str = r#"
type Component {
  id: ID!
  name: String!
  version: String!
  type: ComponentType!
  capabilities: [String!]!
  dependencies: [Component!]!
}

enum ComponentType {
  FUNCTION
  CLASS
  INTERFACE
  TYPE
}

type Query {
  component(id: ID!): Component
  searchComponents(query: String!, limit: Int = 10): [Component!]!
}
"#;

pub const INVALID_SCHEMA: &str = r#"
type Component {
  id: ID!
  name: String!
  # Missing required fields and invalid syntax
  invalid_field: UnknownType
}

type Query {
  # Missing return type
  component(id: ID!)
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fixtures_creation() {
        let fixtures = TestFixtures::new();
        assert!(fixtures.get_embedding("rust_function").is_some());
        assert!(fixtures.get_metadata("rust_function").is_some());
    }

    #[test]
    fn test_code_samples() {
        let samples = &*TEST_CODE_SAMPLES;
        assert!(!samples.rust_samples.is_empty());
        assert!(!samples.typescript_samples.is_empty());
        assert!(!samples.javascript_samples.is_empty());
        
        // Verify anchor tokens are present
        assert!(samples.get_rust_sample(0).unwrap().contains("@@METHOD:"));
        assert!(samples.get_typescript_sample(0).unwrap().contains("@@CLASS:"));
    }

    #[test]
    fn test_schema_fixtures() {
        assert!(VALID_SCHEMA.contains("type Component"));
        assert!(INVALID_SCHEMA.contains("UnknownType"));
    }
}