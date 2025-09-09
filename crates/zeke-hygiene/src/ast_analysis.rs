//! AST Analysis Engine for structural pattern detection and code hygiene
//!
//! This module provides the core AST analysis infrastructure needed by hygiene
//! analyzers to detect structural patterns, extract dependencies, and perform
//! incremental analysis across different programming languages.

use crate::Result;
use zeke_ast::{AstNode, AstTraversal, LanguageParser, ParserFactory, ParseConfig};
use zeke_core::types::SourceLocation;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use uuid::Uuid;
use serde::{Serialize, Deserialize};

/// Unified AST query interface for structural pattern detection
#[derive(Debug, Clone)]
pub struct AstQuery {
    /// Node type patterns to match (e.g., "function_item", "struct_item")
    pub node_types: Vec<String>,
    /// Attribute filters (key -> expected value)
    pub attributes: HashMap<String, String>,
    /// Text content patterns (regex)
    pub text_patterns: Vec<String>,
    /// Depth constraints
    pub max_depth: Option<usize>,
    pub min_depth: Option<usize>,
}

impl AstQuery {
    /// Create a new query for specific node types
    pub fn for_node_types(node_types: Vec<String>) -> Self {
        Self {
            node_types,
            attributes: HashMap::new(),
            text_patterns: Vec::new(),
            max_depth: None,
            min_depth: None,
        }
    }
    
    /// Add attribute filter
    pub fn with_attribute(mut self, key: String, value: String) -> Self {
        self.attributes.insert(key, value);
        self
    }
    
    /// Add text pattern filter
    pub fn with_text_pattern(mut self, pattern: String) -> Self {
        self.text_patterns.push(pattern);
        self
    }
    
    /// Set depth constraints
    pub fn with_depth_range(mut self, min: Option<usize>, max: Option<usize>) -> Self {
        self.min_depth = min;
        self.max_depth = max;
        self
    }
    
    /// Check if a node matches this query
    pub fn matches(&self, node: &AstNode, depth: usize) -> Result<bool> {
        // Check depth constraints
        if let Some(min_depth) = self.min_depth {
            if depth < min_depth {
                return Ok(false);
            }
        }
        if let Some(max_depth) = self.max_depth {
            if depth > max_depth {
                return Ok(false);
            }
        }
        
        // Check node type
        if !self.node_types.is_empty() && !self.node_types.contains(&node.node_type) {
            return Ok(false);
        }
        
        // Check attributes
        for (key, expected_value) in &self.attributes {
            match node.get_attribute(key) {
                Some(actual_value) if actual_value == expected_value => continue,
                _ => return Ok(false),
            }
        }
        
        // Check text patterns
        if !self.text_patterns.is_empty() {
            let text_matches = self.text_patterns.iter().any(|pattern| {
                regex::Regex::new(pattern)
                    .map(|re| re.is_match(&node.text))
                    .unwrap_or(false)
            });
            if !text_matches {
                return Ok(false);
            }
        }
        
        Ok(true)
    }
}

/// Query result containing matched nodes and context
#[derive(Debug, Clone)]
pub struct QueryResult {
    /// Matched AST nodes
    pub nodes: Vec<AstNode>,
    /// Node locations for each match
    pub locations: Vec<SourceLocation>,
    /// Context information (parent nodes, siblings, etc.)
    pub context: HashMap<Uuid, NodeContext>,
    /// Query execution metrics
    pub metrics: QueryMetrics,
}

/// Context information for a matched node
#[derive(Debug, Clone)]
pub struct NodeContext {
    /// Parent node ID
    pub parent_id: Option<Uuid>,
    /// Sibling node IDs
    pub siblings: Vec<Uuid>,
    /// Child node IDs
    pub children: Vec<Uuid>,
    /// Depth in the AST
    pub depth: usize,
    /// Path from root to this node
    pub path: Vec<String>,
}

/// Metrics for query execution
#[derive(Debug, Clone, Default)]
pub struct QueryMetrics {
    /// Time taken to execute the query in milliseconds
    pub execution_time_ms: f64,
    /// Number of nodes examined
    pub nodes_examined: usize,
    /// Number of matches found
    pub matches_found: usize,
    /// Memory usage during query
    pub memory_bytes: usize,
}

/// Dependency reference between code elements
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyReference {
    /// Source location of the reference
    pub location: SourceLocation,
    /// Type of dependency (function_call, import, inheritance, etc.)
    pub dependency_type: String,
    /// Referenced symbol/element
    pub referenced_symbol: String,
    /// Source file path
    pub source_file: PathBuf,
    /// Target file path (if different)
    pub target_file: Option<PathBuf>,
    /// Confidence level (0.0 to 1.0)
    pub confidence: f64,
}

/// Dependency graph for code elements
#[derive(Debug, Clone, Default)]
pub struct DependencyGraph {
    /// Map of file path to its dependencies
    pub file_dependencies: HashMap<PathBuf, Vec<DependencyReference>>,
    /// Map of symbol to files that reference it
    pub symbol_references: HashMap<String, Vec<DependencyReference>>,
    /// Inter-file dependency edges
    pub file_graph: HashMap<PathBuf, HashSet<PathBuf>>,
}

impl DependencyGraph {
    /// Add a dependency reference
    pub fn add_reference(&mut self, reference: DependencyReference) {
        // Add to file dependencies
        self.file_dependencies
            .entry(reference.source_file.clone())
            .or_default()
            .push(reference.clone());
        
        // Add to symbol references
        self.symbol_references
            .entry(reference.referenced_symbol.clone())
            .or_default()
            .push(reference.clone());
        
        // Add file graph edge if target file exists
        if let Some(target_file) = &reference.target_file {
            self.file_graph
                .entry(reference.source_file.clone())
                .or_default()
                .insert(target_file.clone());
        }
    }
    
    /// Get all dependencies for a file
    pub fn get_file_dependencies(&self, file: &Path) -> Vec<&DependencyReference> {
        self.file_dependencies
            .get(file)
            .map(|deps| deps.iter().collect())
            .unwrap_or_default()
    }
    
    /// Get all references to a symbol
    pub fn get_symbol_references(&self, symbol: &str) -> Vec<&DependencyReference> {
        self.symbol_references
            .get(symbol)
            .map(|refs| refs.iter().collect())
            .unwrap_or_default()
    }
    
    /// Check if there's a dependency path between two files
    pub fn has_dependency_path(&self, source: &Path, target: &Path) -> bool {
        let mut visited = HashSet::new();
        let mut stack = vec![source];
        
        while let Some(current) = stack.pop() {
            if current == target {
                return true;
            }
            
            if visited.insert(current) {
                if let Some(deps) = self.file_graph.get(current) {
                    for dep in deps {
                        stack.push(dep);
                    }
                }
            }
        }
        
        false
    }
}

/// Cached AST data for performance optimization
#[derive(Debug, Clone)]
pub struct AstCacheEntry {
    /// Cached AST root node
    pub ast: AstNode,
    /// File modification time when cached
    pub modified_time: std::time::SystemTime,
    /// File size when cached
    pub file_size: u64,
    /// Content hash for integrity checking
    pub content_hash: String,
    /// Query result cache
    pub query_cache: HashMap<String, QueryResult>,
}

/// High-performance AST cache with LRU eviction
#[derive(Debug, Clone)]
pub struct AstCache {
    /// Cache entries by file path
    entries: Arc<RwLock<HashMap<PathBuf, AstCacheEntry>>>,
    /// Maximum cache size in bytes
    max_cache_size: usize,
    /// Current cache size in bytes
    current_size: Arc<RwLock<usize>>,
    /// Access order for LRU eviction
    access_order: Arc<RwLock<Vec<PathBuf>>>,
}

impl AstCache {
    /// Create a new AST cache with specified size limit
    pub fn new(max_cache_size: usize) -> Self {
        Self {
            entries: Arc::new(RwLock::new(HashMap::new())),
            max_cache_size,
            current_size: Arc::new(RwLock::new(0)),
            access_order: Arc::new(RwLock::new(Vec::new())),
        }
    }
    
    /// Get cached AST for a file
    pub fn get(&self, file_path: &Path) -> Option<AstNode> {
        let entries = self.entries.read().ok()?;
        let entry = entries.get(file_path)?;
        
        // Update access order
        if let Ok(mut access_order) = self.access_order.write() {
            if let Some(pos) = access_order.iter().position(|p| p == file_path) {
                access_order.remove(pos);
            }
            access_order.push(file_path.to_path_buf());
        }
        
        Some(entry.ast.clone())
    }
    
    /// Cache an AST for a file
    pub fn put(&self, file_path: PathBuf, ast: AstNode, file_metadata: std::fs::Metadata) -> Result<()> {
        use std::hash::{Hash, Hasher};
        use std::collections::hash_map::DefaultHasher;
        
        let mut hasher = DefaultHasher::new();
        ast.text.hash(&mut hasher);
        let content_hash = format!("{:x}", hasher.finish());
        
        let entry = AstCacheEntry {
            ast,
            modified_time: file_metadata.modified().unwrap_or(std::time::UNIX_EPOCH),
            file_size: file_metadata.len(),
            content_hash,
            query_cache: HashMap::new(),
        };
        
        // Estimate entry size (rough approximation)
        let entry_size = entry.file_size as usize + 
                         entry.content_hash.len() + 
                         std::mem::size_of::<AstCacheEntry>();
        
        {
            let mut entries = self.entries.write()
                .map_err(|_| crate::Error::System { message: "Failed to acquire cache write lock".to_string() })?;
            let mut current_size = self.current_size.write()
                .map_err(|_| crate::Error::System { message: "Failed to acquire size write lock".to_string() })?;
            let mut access_order = self.access_order.write()
                .map_err(|_| crate::Error::System { message: "Failed to acquire access order write lock".to_string() })?;
            
            // Evict entries if needed
            while *current_size + entry_size > self.max_cache_size && !access_order.is_empty() {
                let oldest_path = access_order.remove(0);
                if let Some(old_entry) = entries.remove(&oldest_path) {
                    let old_size = old_entry.file_size as usize + 
                                  old_entry.content_hash.len() + 
                                  std::mem::size_of::<AstCacheEntry>();
                    *current_size = current_size.saturating_sub(old_size);
                }
            }
            
            // Add new entry
            entries.insert(file_path.clone(), entry);
            *current_size += entry_size;
            
            // Update access order
            if let Some(pos) = access_order.iter().position(|p| p == &file_path) {
                access_order.remove(pos);
            }
            access_order.push(file_path);
        }
        
        Ok(())
    }
    
    /// Check if cached AST is still valid
    pub fn is_valid(&self, file_path: &Path, file_metadata: &std::fs::Metadata) -> bool {
        let entries = match self.entries.read() {
            Ok(entries) => entries,
            Err(_) => return false,
        };
        
        let entry = match entries.get(file_path) {
            Some(entry) => entry,
            None => return false,
        };
        
        // Check modification time and file size
        let current_modified = file_metadata.modified().unwrap_or(std::time::UNIX_EPOCH);
        entry.modified_time == current_modified && entry.file_size == file_metadata.len()
    }
    
    /// Clear the cache
    pub fn clear(&self) -> Result<()> {
        let mut entries = self.entries.write()
            .map_err(|_| crate::Error::System { message: "Failed to acquire cache write lock".to_string() })?;
        let mut current_size = self.current_size.write()
            .map_err(|_| crate::Error::System { message: "Failed to acquire size write lock".to_string() })?;
        let mut access_order = self.access_order.write()
            .map_err(|_| crate::Error::System { message: "Failed to acquire access order write lock".to_string() })?;
        
        entries.clear();
        *current_size = 0;
        access_order.clear();
        
        Ok(())
    }
}

/// Core AST analysis engine
#[derive(Debug, Clone)]
pub struct AstAnalysisEngine {
    /// AST cache for performance
    cache: AstCache,
    /// Dependency graph
    dependency_graph: Arc<RwLock<DependencyGraph>>,
    /// Supported language parsers
    parsers: HashMap<String, LanguageParser>,
}

impl AstAnalysisEngine {
    /// Create a new AST analysis engine
    pub fn new(cache_size_mb: usize) -> Self {
        let mut parsers = HashMap::new();
        parsers.insert("rs".to_string(), LanguageParser::Rust);
        parsers.insert("ts".to_string(), LanguageParser::TypeScript);
        parsers.insert("tsx".to_string(), LanguageParser::TypeScript);
        parsers.insert("js".to_string(), LanguageParser::JavaScript);
        parsers.insert("jsx".to_string(), LanguageParser::JavaScript);
        parsers.insert("mjs".to_string(), LanguageParser::JavaScript);
        parsers.insert("py".to_string(), LanguageParser::Python);
        parsers.insert("pyi".to_string(), LanguageParser::Python);
        
        Self {
            cache: AstCache::new(cache_size_mb * 1024 * 1024), // Convert MB to bytes
            dependency_graph: Arc::new(RwLock::new(DependencyGraph::default())),
            parsers,
        }
    }
    
    /// Parse a file and cache the result
    pub fn parse_file(&self, file_path: &Path) -> Result<AstNode> {
        let metadata = std::fs::metadata(file_path)
            .map_err(|e| crate::Error::Io(e))?;
        
        // Check cache first
        if self.cache.is_valid(file_path, &metadata) {
            if let Some(cached_ast) = self.cache.get(file_path) {
                return Ok(cached_ast);
            }
        }
        
        // Determine language from file extension
        let extension = file_path.extension()
            .and_then(|ext| ext.to_str())
            .ok_or_else(|| crate::Error::UnsupportedLanguage {
                language: file_path.to_string_lossy().to_string(),
                reason: "Unable to determine file extension".to_string(),
            })?;
        
        let language_parser = self.parsers.get(extension)
            .ok_or_else(|| crate::Error::UnsupportedLanguage {
                language: extension.to_string(),
                reason: "No parser available for this file type".to_string(),
            })?;
        
        // Create parser and parse file
        let mut parser = ParserFactory::create_parser(language_parser.clone())?;
        let source = std::fs::read_to_string(file_path)
            .map_err(|e| crate::Error::Io(e))?;
        
        let config = ParseConfig::default();
        let parse_result = parser.parse(&source, &config);
        let ast = parse_result.into_result()?;
        
        // Cache the result
        self.cache.put(file_path.to_path_buf(), ast.clone(), metadata)?;
        
        Ok(ast)
    }
    
    /// Execute a query against an AST
    pub fn query_ast(&self, ast: &AstNode, query: &AstQuery) -> Result<QueryResult> {
        use std::time::Instant;
        let start_time = Instant::now();
        
        let mut nodes = Vec::new();
        let mut locations = Vec::new();
        let mut context = HashMap::new();
        let mut nodes_examined = 0;
        
        // Perform depth-first traversal to find matches
        ast.traverse_depth_first(|node| {
            nodes_examined += 1;
            
            // Calculate depth (simplified - could be improved with actual depth tracking)
            let depth = 0; // TODO: Implement proper depth calculation
            
            if query.matches(node, depth)? {
                nodes.push(node.clone());
                locations.push(node.location.clone());
                
                // Build context information
                let node_context = NodeContext {
                    parent_id: None, // TODO: Track parent during traversal
                    siblings: Vec::new(), // TODO: Track siblings
                    children: node.children.iter().map(|c| c.id).collect(),
                    depth,
                    path: Vec::new(), // TODO: Track path from root
                };
                
                context.insert(node.id, node_context);
            }
            
            Ok(())
        })?;
        
        let execution_time = start_time.elapsed();
        let metrics = QueryMetrics {
            execution_time_ms: execution_time.as_secs_f64() * 1000.0,
            nodes_examined,
            matches_found: nodes.len(),
            memory_bytes: nodes.len() * std::mem::size_of::<AstNode>(), // Rough estimate
        };
        
        Ok(QueryResult {
            nodes,
            locations,
            context,
            metrics,
        })
    }
    
    /// Extract dependencies from an AST
    pub fn extract_dependencies(&self, ast: &AstNode, file_path: &Path) -> Result<Vec<DependencyReference>> {
        let mut dependencies = Vec::new();
        
        // Extract function calls
        let function_call_query = AstQuery::for_node_types(vec![
            "call_expression".to_string(),
            "function_call".to_string(),
            "method_call".to_string(),
        ]);
        
        let function_calls = self.query_ast(ast, &function_call_query)?;
        for node in function_calls.nodes {
            let dependency = DependencyReference {
                location: node.location,
                dependency_type: "function_call".to_string(),
                referenced_symbol: node.text.clone(), // Simplified - should extract actual symbol
                source_file: file_path.to_path_buf(),
                target_file: None, // TODO: Resolve target file
                confidence: 0.8, // TODO: Calculate confidence
            };
            dependencies.push(dependency);
        }
        
        // Extract imports/uses
        let import_query = AstQuery::for_node_types(vec![
            "use_declaration".to_string(),
            "import_declaration".to_string(),
            "from_import".to_string(),
        ]);
        
        let imports = self.query_ast(ast, &import_query)?;
        for node in imports.nodes {
            let dependency = DependencyReference {
                location: node.location,
                dependency_type: "import".to_string(),
                referenced_symbol: node.text.clone(), // Simplified - should extract actual symbol
                source_file: file_path.to_path_buf(),
                target_file: None, // TODO: Resolve target file
                confidence: 0.9,
            };
            dependencies.push(dependency);
        }
        
        // Add to dependency graph
        {
            let mut graph = self.dependency_graph.write()
                .map_err(|_| crate::Error::System { message: "Failed to acquire dependency graph lock".to_string() })?;
            
            for dependency in &dependencies {
                graph.add_reference(dependency.clone());
            }
        }
        
        Ok(dependencies)
    }
    
    /// Get the dependency graph
    pub fn get_dependency_graph(&self) -> Result<DependencyGraph> {
        let graph = self.dependency_graph.read()
            .map_err(|_| crate::Error::System { message: "Failed to acquire dependency graph lock".to_string() })?;
        Ok(graph.clone())
    }
    
    /// Perform incremental analysis on changed files
    pub fn analyze_changes(&self, changed_files: Vec<PathBuf>) -> Result<Vec<AstNode>> {
        let mut updated_asts = Vec::new();
        
        for file_path in changed_files {
            // Parse the changed file
            let ast = self.parse_file(&file_path)?;
            
            // Extract dependencies
            let _dependencies = self.extract_dependencies(&ast, &file_path)?;
            
            updated_asts.push(ast);
        }
        
        Ok(updated_asts)
    }
    
    /// Clear all caches and reset the engine
    pub fn reset(&self) -> Result<()> {
        self.cache.clear()?;
        
        let mut graph = self.dependency_graph.write()
            .map_err(|_| crate::Error::System { message: "Failed to acquire dependency graph lock".to_string() })?;
        *graph = DependencyGraph::default();
        
        Ok(())
    }
}

/// Factory for creating pre-configured AST analysis engines
pub struct AstAnalysisEngineFactory;

impl AstAnalysisEngineFactory {
    /// Create an engine optimized for hygiene analysis
    pub fn for_hygiene_analysis() -> AstAnalysisEngine {
        // 128MB cache - good balance for hygiene analysis workloads
        AstAnalysisEngine::new(128)
    }
    
    /// Create an engine optimized for large codebases
    pub fn for_large_codebase() -> AstAnalysisEngine {
        // 512MB cache for large codebases
        AstAnalysisEngine::new(512)
    }
    
    /// Create a minimal engine for testing
    pub fn minimal() -> AstAnalysisEngine {
        // 16MB cache for testing
        AstAnalysisEngine::new(16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;

    #[test]
    fn test_ast_query_creation() {
        let query = AstQuery::for_node_types(vec!["function_item".to_string()])
            .with_attribute("visibility".to_string(), "public".to_string())
            .with_text_pattern(r"fn\s+test".to_string())
            .with_depth_range(Some(1), Some(10));

        assert_eq!(query.node_types, vec!["function_item"]);
        assert_eq!(query.attributes.get("visibility"), Some(&"public".to_string()));
        assert_eq!(query.text_patterns, vec![r"fn\s+test"]);
        assert_eq!(query.min_depth, Some(1));
        assert_eq!(query.max_depth, Some(10));
    }

    #[test]
    fn test_ast_query_matches() {
        let location = SourceLocation::new(1, 0, 0, 10);
        let mut node = AstNode::new("function_item", "fn test() {}", location);
        node.set_attribute("visibility", "public");

        let query = AstQuery::for_node_types(vec!["function_item".to_string()])
            .with_attribute("visibility".to_string(), "public".to_string());

        assert!(query.matches(&node, 0).unwrap());

        let query_no_match = AstQuery::for_node_types(vec!["struct_item".to_string()]);
        assert!(!query_no_match.matches(&node, 0).unwrap());
    }

    #[test]
    fn test_dependency_graph() {
        let mut graph = DependencyGraph::default();
        
        let reference = DependencyReference {
            location: SourceLocation::new(1, 0, 0, 10),
            dependency_type: "function_call".to_string(),
            referenced_symbol: "test_func".to_string(),
            source_file: PathBuf::from("src/main.rs"),
            target_file: Some(PathBuf::from("src/lib.rs")),
            confidence: 0.9,
        };

        graph.add_reference(reference.clone());

        let file_deps = graph.get_file_dependencies(&PathBuf::from("src/main.rs"));
        assert_eq!(file_deps.len(), 1);
        assert_eq!(file_deps[0].referenced_symbol, "test_func");

        let symbol_refs = graph.get_symbol_references("test_func");
        assert_eq!(symbol_refs.len(), 1);
        
        assert!(graph.has_dependency_path(
            &PathBuf::from("src/main.rs"), 
            &PathBuf::from("src/lib.rs")
        ));
    }

    #[test]
    fn test_ast_cache() {
        let cache = AstCache::new(1024 * 1024); // 1MB
        let location = SourceLocation::new(0, 0, 0, 10);
        let ast = AstNode::new("test", "content", location);
        let file_path = PathBuf::from("test.rs");

        // Create mock metadata
        let temp_dir = TempDir::new().unwrap();
        let temp_file = temp_dir.path().join("test.rs");
        fs::write(&temp_file, "test content").unwrap();
        let metadata = fs::metadata(&temp_file).unwrap();

        // Cache the AST
        cache.put(file_path.clone(), ast.clone(), metadata.clone()).unwrap();

        // Retrieve from cache
        let cached_ast = cache.get(&file_path).unwrap();
        assert_eq!(cached_ast.node_type, "test");
        assert_eq!(cached_ast.text, "content");

        // Test cache validity
        assert!(cache.is_valid(&file_path, &metadata));
    }

    #[test]
    fn test_ast_analysis_engine_creation() {
        let engine = AstAnalysisEngine::new(64);
        assert!(engine.parsers.contains_key("rs"));
        assert!(engine.parsers.contains_key("ts"));
        assert!(engine.parsers.contains_key("js"));
        assert!(engine.parsers.contains_key("py"));
    }

    #[test]
    fn test_factory_methods() {
        let hygiene_engine = AstAnalysisEngineFactory::for_hygiene_analysis();
        let large_engine = AstAnalysisEngineFactory::for_large_codebase();
        let minimal_engine = AstAnalysisEngineFactory::minimal();

        // Just verify they can be created without panicking
        assert!(hygiene_engine.parsers.len() > 0);
        assert!(large_engine.parsers.len() > 0);
        assert!(minimal_engine.parsers.len() > 0);
    }

    #[test]
    fn test_query_metrics() {
        let metrics = QueryMetrics {
            execution_time_ms: 15.5,
            nodes_examined: 100,
            matches_found: 5,
            memory_bytes: 1024,
        };

        assert_eq!(metrics.execution_time_ms, 15.5);
        assert_eq!(metrics.nodes_examined, 100);
        assert_eq!(metrics.matches_found, 5);
        assert_eq!(metrics.memory_bytes, 1024);
    }

    #[test]
    fn test_node_context() {
        let context = NodeContext {
            parent_id: Some(Uuid::new_v4()),
            siblings: vec![Uuid::new_v4(), Uuid::new_v4()],
            children: vec![Uuid::new_v4()],
            depth: 2,
            path: vec!["root".to_string(), "function".to_string()],
        };

        assert!(context.parent_id.is_some());
        assert_eq!(context.siblings.len(), 2);
        assert_eq!(context.children.len(), 1);
        assert_eq!(context.depth, 2);
        assert_eq!(context.path.len(), 2);
    }
}