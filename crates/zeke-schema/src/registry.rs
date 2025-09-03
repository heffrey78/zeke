//! GraphQL schema registry.

/// Schema registry for managing GraphQL schemas
pub struct SchemaRegistry {
    #[allow(dead_code)]
    schemas: Vec<String>,
}