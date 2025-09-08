//! Incremental analysis for efficient real-time hygiene checking
//!
//! This module provides sophisticated incremental analysis capabilities that
//! analyze only changed functions, structs, and other code elements rather
//! than re-analyzing entire documents.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use tokio::sync::RwLock;
use url::Url;
use zeke_hygiene::violations::HygieneViolation;
use crate::{Result, Error};

/// Represents a code element (function, struct, etc.) that can be analyzed
#[derive(Debug, Clone, PartialEq)]
pub struct CodeElement {
    /// Type of element (function, struct, enum, etc.)
    pub element_type: ElementType,
    /// Name of the element
    pub name: String,
    /// Line range in the document (0-indexed)
    pub line_range: Range<usize>,
    /// Character range within the line range
    pub char_range: Range<usize>,
    /// Hash of the element content for change detection
    pub content_hash: u64,
    /// Full content of the element
    pub content: String,
}

/// Types of code elements we can track
#[derive(Debug, Clone, PartialEq)]
pub enum ElementType {
    Function,
    Struct,
    Enum,
    Trait,
    Impl,
    Module,
    Type,
    Const,
    Variable,
}

/// Represents changes between two document states
#[derive(Debug, Clone)]
pub struct DocumentDiff {
    /// Elements that have been added
    pub added: Vec<CodeElement>,
    /// Elements that have been modified
    pub modified: Vec<CodeElement>,
    /// Elements that have been removed
    pub removed: Vec<CodeElement>,
    /// Elements that are unchanged
    pub unchanged: Vec<CodeElement>,
}

/// Document state for incremental analysis
#[derive(Debug, Clone)]
struct DocumentState {
    /// Content hash of the entire document
    content_hash: u64,
    /// Parsed code elements
    elements: Vec<CodeElement>,
    /// Last analysis timestamp
    last_analyzed: std::time::Instant,
    /// Cached violations for unchanged elements
    cached_violations: HashMap<String, Vec<HygieneViolation>>,
}

/// Incremental analysis manager
pub struct IncrementalAnalyzer {
    /// Document states by URI
    document_states: Arc<RwLock<HashMap<Url, DocumentState>>>,
    /// Analysis metrics
    metrics: Arc<RwLock<IncrementalMetrics>>,
}

/// Performance metrics for incremental analysis
#[derive(Debug, Clone, Default)]
pub struct IncrementalMetrics {
    /// Total documents analyzed
    pub total_documents: u64,
    /// Total elements analyzed
    pub total_elements: u64,
    /// Elements skipped due to no changes
    pub elements_skipped: u64,
    /// Average elements per document
    pub avg_elements_per_doc: f64,
    /// Cache hit rate (percentage)
    pub cache_hit_rate: f64,
    /// Time saved through incremental analysis (milliseconds)
    pub time_saved_ms: u64,
}

impl IncrementalAnalyzer {
    /// Create a new incremental analyzer
    pub fn new() -> Self {
        Self {
            document_states: Arc::new(RwLock::new(HashMap::new())),
            metrics: Arc::new(RwLock::new(IncrementalMetrics::default())),
        }
    }

    /// Analyze document incrementally, returning only elements that need analysis
    pub async fn get_elements_to_analyze(&self, uri: &Url, content: &str) -> Result<DocumentDiff> {
        let content_hash = self.calculate_content_hash(content);
        let new_elements = self.parse_elements(content, uri).await?;

        let mut document_states = self.document_states.write().await;
        
        let diff = if let Some(previous_state) = document_states.get(uri) {
            // Compare with previous state
            self.calculate_diff(&previous_state.elements, &new_elements)
        } else {
            // First analysis - everything is new
            DocumentDiff {
                added: new_elements.clone(),
                modified: vec![],
                removed: vec![],
                unchanged: vec![],
            }
        };

        // Update document state
        let new_state = DocumentState {
            content_hash,
            elements: new_elements,
            last_analyzed: std::time::Instant::now(),
            cached_violations: document_states.get(uri)
                .map(|s| s.cached_violations.clone())
                .unwrap_or_default(),
        };

        document_states.insert(uri.clone(), new_state);

        // Update metrics
        self.update_metrics(&diff).await;

        Ok(diff)
    }

    /// Parse code elements from document content
    async fn parse_elements(&self, content: &str, _uri: &Url) -> Result<Vec<CodeElement>> {
        let mut elements = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        // Simple parsing for now - this will be enhanced with proper AST parsing
        for (line_idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // Parse Rust functions
            if let Some(function_name) = self.parse_rust_function(trimmed) {
                let element = CodeElement {
                    element_type: ElementType::Function,
                    name: function_name.clone(),
                    line_range: line_idx..line_idx + 1, // Simple single-line for now
                    char_range: 0..line.len(),
                    content_hash: self.calculate_string_hash(trimmed), // Use trimmed for consistent hashing
                    content: trimmed.to_string(), // Store normalized content
                };
                elements.push(element);
            }

            // Parse Rust structs
            if let Some(struct_name) = self.parse_rust_struct(trimmed) {
                let element = CodeElement {
                    element_type: ElementType::Struct,
                    name: struct_name.clone(),
                    line_range: line_idx..line_idx + 1,
                    char_range: 0..line.len(),
                    content_hash: self.calculate_string_hash(trimmed), // Use trimmed for consistent hashing
                    content: trimmed.to_string(), // Store normalized content
                };
                elements.push(element);
            }

            // Parse Rust enums
            if let Some(enum_name) = self.parse_rust_enum(trimmed) {
                let element = CodeElement {
                    element_type: ElementType::Enum,
                    name: enum_name.clone(),
                    line_range: line_idx..line_idx + 1,
                    char_range: 0..line.len(),
                    content_hash: self.calculate_string_hash(trimmed), // Use trimmed for consistent hashing
                    content: trimmed.to_string(), // Store normalized content
                };
                elements.push(element);
            }
        }

        Ok(elements)
    }

    /// Parse Rust function declaration
    fn parse_rust_function(&self, line: &str) -> Option<String> {
        if line.starts_with("fn ") || line.contains(" fn ") {
            let after_fn = line.split("fn ").nth(1)?;
            let before_paren = after_fn.split('(').next()?;
            let name = before_paren.trim();
            if !name.is_empty() && is_valid_identifier(name) {
                return Some(name.to_string());
            }
        }
        None
    }

    /// Parse Rust struct declaration
    fn parse_rust_struct(&self, line: &str) -> Option<String> {
        if line.starts_with("struct ") || line.contains(" struct ") {
            let struct_pos = line.find("struct ")?;
            let after_struct = &line[struct_pos + 7..];
            
            let name_end = after_struct
                .find(|c: char| c.is_whitespace() || c == '{' || c == '<' || c == '(')
                .unwrap_or(after_struct.len());
            
            let name = after_struct[..name_end].trim();
            if !name.is_empty() && is_valid_identifier(name) {
                return Some(name.to_string());
            }
        }
        None
    }

    /// Parse Rust enum declaration
    fn parse_rust_enum(&self, line: &str) -> Option<String> {
        if line.starts_with("enum ") || line.contains(" enum ") {
            let enum_pos = line.find("enum ")?;
            let after_enum = &line[enum_pos + 5..];
            
            let name_end = after_enum
                .find(|c: char| c.is_whitespace() || c == '{' || c == '<')
                .unwrap_or(after_enum.len());
            
            let name = after_enum[..name_end].trim();
            if !name.is_empty() && is_valid_identifier(name) {
                return Some(name.to_string());
            }
        }
        None
    }

    /// Calculate diff between old and new element sets
    fn calculate_diff(&self, old_elements: &[CodeElement], new_elements: &[CodeElement]) -> DocumentDiff {
        let mut added = Vec::new();
        let mut modified = Vec::new();
        let mut removed = Vec::new();
        let mut unchanged = Vec::new();

        // Create lookup maps for efficient comparison
        let old_by_name: HashMap<String, &CodeElement> = old_elements.iter()
            .map(|e| (e.name.clone(), e))
            .collect();

        let new_by_name: HashMap<String, &CodeElement> = new_elements.iter()
            .map(|e| (e.name.clone(), e))
            .collect();

        // Find added, modified, and unchanged elements
        for new_element in new_elements {
            if let Some(old_element) = old_by_name.get(&new_element.name) {
                if old_element.content_hash != new_element.content_hash {
                    // Element was modified
                    modified.push(new_element.clone());
                } else {
                    // Element is unchanged
                    unchanged.push(new_element.clone());
                }
            } else {
                // Element was added
                added.push(new_element.clone());
            }
        }

        // Find removed elements
        for old_element in old_elements {
            if !new_by_name.contains_key(&old_element.name) {
                removed.push(old_element.clone());
            }
        }

        DocumentDiff {
            added,
            modified,
            removed,
            unchanged,
        }
    }

    /// Calculate hash for content
    fn calculate_content_hash(&self, content: &str) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        hasher.finish()
    }

    /// Calculate hash for a string
    fn calculate_string_hash(&self, s: &str) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        
        let mut hasher = DefaultHasher::new();
        s.hash(&mut hasher);
        hasher.finish()
    }

    /// Update analysis metrics
    async fn update_metrics(&self, diff: &DocumentDiff) {
        let mut metrics = self.metrics.write().await;
        
        metrics.total_documents += 1;
        
        let total_elements = diff.added.len() + diff.modified.len() + diff.unchanged.len();
        metrics.total_elements += total_elements as u64;
        metrics.elements_skipped += diff.unchanged.len() as u64;
        
        // Update averages
        metrics.avg_elements_per_doc = metrics.total_elements as f64 / metrics.total_documents as f64;
        
        // Update cache hit rate
        if total_elements > 0 {
            metrics.cache_hit_rate = (diff.unchanged.len() as f64 / total_elements as f64) * 100.0;
        }
        
        // Estimate time saved (approximate)
        let time_saved_per_element_ms = 5; // Estimated 5ms per element analysis
        metrics.time_saved_ms += diff.unchanged.len() as u64 * time_saved_per_element_ms;
    }

    /// Get cached violations for unchanged elements
    pub async fn get_cached_violations(&self, uri: &Url, element_name: &str) -> Option<Vec<HygieneViolation>> {
        let document_states = self.document_states.read().await;
        document_states.get(uri)
            .and_then(|state| state.cached_violations.get(element_name))
            .cloned()
    }

    /// Cache violations for an element
    pub async fn cache_violations(&self, uri: &Url, element_name: &str, violations: Vec<HygieneViolation>) {
        let mut document_states = self.document_states.write().await;
        
        // Create document state if it doesn't exist
        let state = document_states.entry(uri.clone()).or_insert_with(|| DocumentState {
            content_hash: 0,
            elements: Vec::new(),
            last_analyzed: std::time::Instant::now(),
            cached_violations: HashMap::new(),
        });
        
        state.cached_violations.insert(element_name.to_string(), violations);
    }

    /// Clear cache for a document
    pub async fn clear_document_cache(&self, uri: &Url) {
        let mut document_states = self.document_states.write().await;
        document_states.remove(uri);
    }

    /// Get current metrics
    pub async fn metrics(&self) -> IncrementalMetrics {
        self.metrics.read().await.clone()
    }

    /// Reset metrics
    pub async fn reset_metrics(&self) {
        let mut metrics = self.metrics.write().await;
        *metrics = IncrementalMetrics::default();
    }

    /// Check if incremental analysis can be used for this document
    pub async fn can_analyze_incrementally(&self, uri: &Url, _content: &str) -> Result<bool> {
        let document_states = self.document_states.read().await;
        // Can analyze incrementally if we have previous state for this document
        Ok(document_states.contains_key(uri))
    }

    /// Get changed elements since last analysis
    pub async fn get_changed_elements(&self, uri: &Url, content: &str) -> Result<Vec<CodeElement>> {
        let diff = self.get_elements_to_analyze(uri, content).await?;
        
        // Return both added and modified elements as "changed"
        let mut changed_elements = diff.added;
        changed_elements.extend(diff.modified);
        
        Ok(changed_elements)
    }

    /// Update document state after analysis
    pub async fn update_document_state(&self, uri: &Url, content: &str) -> Result<()> {
        // This is already handled by get_elements_to_analyze
        let _ = self.get_elements_to_analyze(uri, content).await?;
        Ok(())
    }
}

/// Check if string is a valid identifier
fn is_valid_identifier(s: &str) -> bool {
    !s.is_empty() 
        && s.chars().next().unwrap().is_alphabetic()
        && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

impl Default for IncrementalAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_parse_rust_elements() {
        let analyzer = IncrementalAnalyzer::new();
        let uri = Url::parse("file:///test.rs").unwrap();
        
        let content = r#"
            fn test_function() {}
            struct TestStruct {}
            enum TestEnum {}
            fn another_function(x: i32) -> i32 {}
        "#;

        let elements = analyzer.parse_elements(content, &uri).await.unwrap();
        
        assert_eq!(elements.len(), 4);
        
        let function_names: Vec<&str> = elements.iter()
            .filter(|e| e.element_type == ElementType::Function)
            .map(|e| e.name.as_str())
            .collect();
        assert!(function_names.contains(&"test_function"));
        assert!(function_names.contains(&"another_function"));
        
        let struct_names: Vec<&str> = elements.iter()
            .filter(|e| e.element_type == ElementType::Struct)
            .map(|e| e.name.as_str())
            .collect();
        assert!(struct_names.contains(&"TestStruct"));
        
        let enum_names: Vec<&str> = elements.iter()
            .filter(|e| e.element_type == ElementType::Enum)
            .map(|e| e.name.as_str())
            .collect();
        assert!(enum_names.contains(&"TestEnum"));
    }

    #[tokio::test]
    async fn test_incremental_analysis() {
        let analyzer = IncrementalAnalyzer::new();
        let uri = Url::parse("file:///test.rs").unwrap();
        
        // First analysis
        let content1 = "fn original_function() {}";
        let diff1 = analyzer.get_elements_to_analyze(&uri, content1).await.unwrap();
        
        assert_eq!(diff1.added.len(), 1);
        assert_eq!(diff1.modified.len(), 0);
        assert_eq!(diff1.removed.len(), 0);
        assert_eq!(diff1.unchanged.len(), 0);
        
        // Second analysis with modification
        let content2 = r#"
            fn original_function() {}
            fn new_function() {}
        "#;
        let diff2 = analyzer.get_elements_to_analyze(&uri, content2).await.unwrap();
        
        assert_eq!(diff2.added.len(), 1); // new_function added
        assert_eq!(diff2.unchanged.len(), 1); // original_function unchanged
        assert_eq!(diff2.modified.len(), 0);
        assert_eq!(diff2.removed.len(), 0);
    }

    #[tokio::test]
    async fn test_element_modification_detection() {
        let analyzer = IncrementalAnalyzer::new();
        let uri = Url::parse("file:///test.rs").unwrap();
        
        // First analysis
        let content1 = "fn test_function() { println!('hello'); }";
        analyzer.get_elements_to_analyze(&uri, content1).await.unwrap();
        
        // Second analysis with modified function
        let content2 = "fn test_function() { println!('world'); }";
        let diff = analyzer.get_elements_to_analyze(&uri, content2).await.unwrap();
        
        assert_eq!(diff.modified.len(), 1);
        assert_eq!(diff.modified[0].name, "test_function");
        assert_eq!(diff.unchanged.len(), 0);
    }

    #[tokio::test]
    async fn test_metrics_collection() {
        let analyzer = IncrementalAnalyzer::new();
        let uri = Url::parse("file:///test.rs").unwrap();
        
        let content = r#"
            fn function1() {}
            fn function2() {}
            struct MyStruct {}
        "#;
        
        analyzer.get_elements_to_analyze(&uri, content).await.unwrap();
        
        let metrics = analyzer.metrics().await;
        assert_eq!(metrics.total_documents, 1);
        assert_eq!(metrics.total_elements, 3);
        assert!(metrics.avg_elements_per_doc > 0.0);
    }

    #[tokio::test]
    async fn test_cache_operations() {
        let analyzer = IncrementalAnalyzer::new();
        let uri = Url::parse("file:///test.rs").unwrap();
        
        let violations = vec![]; // Empty violations for test
        
        // Cache violations
        analyzer.cache_violations(&uri, "test_function", violations.clone()).await;
        
        // Retrieve cached violations
        let cached = analyzer.get_cached_violations(&uri, "test_function").await;
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().len(), 0);
        
        // Clear cache
        analyzer.clear_document_cache(&uri).await;
        let cached_after_clear = analyzer.get_cached_violations(&uri, "test_function").await;
        assert!(cached_after_clear.is_none());
    }
}