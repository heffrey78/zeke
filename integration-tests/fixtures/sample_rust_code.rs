//! Sample Rust code for integration testing

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

//@@STRUCT:TestComponent:v1.0.0@@
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestComponent {
    pub id: String,
    pub name: String,
    pub metadata: HashMap<String, String>,
}
//@@END:TestComponent@@

//@@METHOD:create_component:v1.0.0@@
pub fn create_component(name: &str) -> TestComponent {
    TestComponent {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        metadata: HashMap::new(),
    }
}
//@@END:create_component@@

//@@METHOD:calculate_vector_similarity:v1.0.0@@
pub fn calculate_vector_similarity(a: &[f32], b: &[f32]) -> Result<f32, &'static str> {
    if a.len() != b.len() {
        return Err("Vectors must have the same length");
    }
    
    let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    
    if norm_a == 0.0 || norm_b == 0.0 {
        return Err("Cannot calculate similarity with zero vector");
    }
    
    Ok(dot_product / (norm_a * norm_b))
}
//@@END:calculate_vector_similarity@@

//@@TRAIT:Searchable:v1.0.0@@
pub trait Searchable {
    fn get_search_terms(&self) -> Vec<String>;
    fn get_embedding(&self) -> Vec<f32>;
}
//@@END:Searchable@@

//@@IMPL:Searchable:v1.0.0@@
impl Searchable for TestComponent {
    fn get_search_terms(&self) -> Vec<String> {
        let mut terms = vec![self.name.clone()];
        terms.extend(self.metadata.keys().cloned());
        terms
    }
    
    fn get_embedding(&self) -> Vec<f32> {
        // Mock embedding generation
        (0..384).map(|i| (i as f32 * 0.01).sin()).collect()
    }
}
//@@END:Searchable@@