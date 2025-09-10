//! Cached Parser Integration
//!
//! This module provides a caching layer over the existing Parser trait to deliver
//! sub-50ms performance for repeated AST parsing operations through intelligent
//! LRU caching with file modification tracking.

use crate::{
    cache::{AstCache, CacheConfig},
    AstNode, ParseConfig, ParseMetrics, ParseResult, Parser, LanguageParser,
    ParserCapabilities, ParseError, Result,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// A caching wrapper around any Parser implementation
pub struct CachedParser {
    /// Underlying parser implementation
    inner: Box<dyn Parser>,
    /// Shared AST cache
    cache: Arc<AstCache>,
    /// File path for current parsing context
    current_file: Option<PathBuf>,
}

impl CachedParser {
    /// Create a new cached parser with default cache configuration
    pub fn new(parser: Box<dyn Parser>) -> Result<Self> {
        let cache = Arc::new(AstCache::new(CacheConfig::default())?);
        
        Ok(Self {
            inner: parser,
            cache,
            current_file: None,
        })
    }

    /// Create a new cached parser with custom cache configuration
    pub fn with_config(parser: Box<dyn Parser>, config: CacheConfig) -> Result<Self> {
        let cache = Arc::new(AstCache::new(config)?);
        
        Ok(Self {
            inner: parser,
            cache,
            current_file: None,
        })
    }

    /// Create a new cached parser with shared cache instance
    pub fn with_shared_cache(parser: Box<dyn Parser>, cache: Arc<AstCache>) -> Self {
        Self {
            inner: parser,
            cache,
            current_file: None,
        }
    }

    /// Set the file path context for caching
    pub fn set_file_context(&mut self, file_path: impl Into<PathBuf>) {
        self.current_file = Some(file_path.into());
    }

    /// Parse a file with caching support
    pub fn parse_file(&mut self, file_path: &Path, config: &ParseConfig) -> ParseResult<AstNode> {
        self.current_file = Some(file_path.to_path_buf());
        
        // Check cache first
        if let Some((cached_ast, cached_metrics)) = self.cache.get(file_path) {
            let mut result = ParseResult::success(cached_ast, cached_metrics);
            // Mark that this result came from cache
            result.metrics.parse_time_ms = 0.0; // Cache hit has ~0ms parse time
            return result;
        }

        // Cache miss - parse with underlying parser
        let start_time = Instant::now();
        let source = match std::fs::read_to_string(file_path) {
            Ok(content) => content,
            Err(e) => {
                let error = ParseError {
                    message: format!("Failed to read file: {}", e),
                    location: None,
                    severity: crate::ErrorSeverity::Error,
                    code: "FILE_READ_ERROR".to_string(),
                };
                return ParseResult::failure(vec![error], ParseMetrics::default());
            }
        };

        let mut result = self.inner.parse(&source, config);
        result.metrics.parse_time_ms = start_time.elapsed().as_millis() as f64;

        // Cache successful parse results
        if let Some(ref ast_node) = result.result {
            if let Err(e) = self.cache.put(file_path, ast_node.clone(), result.metrics.clone()) {
                // Log cache error but don't fail the parse
                log::warn!("Failed to cache parse result for {}: {}", file_path.display(), e);
            }
        }

        result
    }

    /// Get cache statistics
    pub fn cache_stats(&self) -> crate::cache::CacheStats {
        self.cache.stats()
    }

    /// Clear the cache
    pub fn clear_cache(&self) -> Result<()> {
        self.cache.clear()
    }

    /// Get shared reference to the cache for use with cache warmer
    pub fn cache(&self) -> Arc<AstCache> {
        self.cache.clone()
    }
}

impl std::fmt::Debug for CachedParser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachedParser")
            .field("language", &self.inner.language())
            .field("current_file", &self.current_file)
            .field("cache_stats", &self.cache.stats())
            .finish()
    }
}

impl Parser for CachedParser {
    fn parse(&mut self, source: &str, config: &ParseConfig) -> ParseResult<AstNode> {
        // For in-memory parsing, we can't use file-based caching effectively
        // since we don't have a file path. Fall back to underlying parser.
        // 
        // Future enhancement could hash source content for cache key, but
        // would need to be careful about memory usage for large sources.
        self.inner.parse(source, config)
    }

    fn parse_incremental(
        &mut self,
        source: &str,
        old_tree: Option<&tree_sitter::Tree>,
        config: &ParseConfig,
    ) -> ParseResult<AstNode> {
        // For incremental parsing, we typically want fresh parsing
        // since the content has changed. Cache invalidation would
        // happen at the file level in parse_file().
        self.inner.parse_incremental(source, old_tree, config)
    }

    fn language(&self) -> LanguageParser {
        self.inner.language()
    }

    fn supports_extension(&self, extension: &str) -> bool {
        self.inner.supports_extension(extension)
    }

    fn validate_syntax(&mut self, source: &str) -> Vec<ParseError> {
        // Syntax validation is typically fast and doesn't benefit much from caching
        self.inner.validate_syntax(source)
    }

    fn capabilities(&self) -> ParserCapabilities {
        let mut caps = self.inner.capabilities();
        // Add caching to the version information
        caps.version = format!("{} (cached)", caps.version);
        caps
    }
}

/// Factory for creating cached parsers
pub struct CachedParserFactory {
    /// Shared cache instance across all parsers
    cache: Arc<AstCache>,
}

impl CachedParserFactory {
    /// Create a new factory with default cache configuration
    pub fn new() -> Result<Self> {
        let cache = Arc::new(AstCache::new(CacheConfig::default())?);
        Ok(Self { cache })
    }

    /// Create a new factory with custom cache configuration
    pub fn with_config(config: CacheConfig) -> Result<Self> {
        let cache = Arc::new(AstCache::new(config)?);
        Ok(Self { cache })
    }

    /// Create a cached parser for the specified language
    pub fn create_parser(&self, language: LanguageParser) -> Result<CachedParser> {
        let inner_parser = crate::ParserFactory::create_parser(language)?;
        Ok(CachedParser::with_shared_cache(inner_parser, self.cache.clone()))
    }

    /// Get shared cache reference for monitoring or cache warming
    pub fn cache(&self) -> Arc<AstCache> {
        self.cache.clone()
    }

    /// Get cache statistics across all parsers
    pub fn cache_stats(&self) -> crate::cache::CacheStats {
        self.cache.stats()
    }
}

impl Default for CachedParserFactory {
    fn default() -> Self {
        Self::new().expect("Failed to create default cached parser factory")
    }
}

/// Parse manager for coordinating multiple cached parsers
pub struct ParseManager {
    /// Factory for creating cached parsers
    factory: CachedParserFactory,
    /// Active parsers by language
    parsers: std::collections::HashMap<LanguageParser, CachedParser>,
}

impl ParseManager {
    /// Create a new parse manager with default configuration
    pub fn new() -> Result<Self> {
        let factory = CachedParserFactory::new()?;
        Ok(Self {
            factory,
            parsers: std::collections::HashMap::new(),
        })
    }

    /// Create a new parse manager with custom cache configuration
    pub fn with_config(config: CacheConfig) -> Result<Self> {
        let factory = CachedParserFactory::with_config(config)?;
        Ok(Self {
            factory,
            parsers: std::collections::HashMap::new(),
        })
    }

    /// Parse a file, automatically selecting the appropriate language parser
    pub fn parse_file(&mut self, file_path: &Path, config: &ParseConfig) -> ParseResult<AstNode> {
        // Detect language from file extension
        let language = match crate::ParserFactory::detect_language(
            file_path.to_str().unwrap_or("")
        ) {
            Some(lang) => lang,
            None => {
                let error = ParseError {
                    message: format!("Unsupported file type: {}", file_path.display()),
                    location: None,
                    severity: crate::ErrorSeverity::Error,
                    code: "UNSUPPORTED_FILE_TYPE".to_string(),
                };
                return ParseResult::failure(vec![error], ParseMetrics::default());
            }
        };

        // Get or create cached parser for this language
        if !self.parsers.contains_key(&language) {
            match self.factory.create_parser(language.clone()) {
                Ok(parser) => {
                    self.parsers.insert(language.clone(), parser);
                }
                Err(e) => {
                    let error = ParseError {
                        message: format!("Failed to create parser for {}: {}", 
                                       file_path.display(), e),
                        location: None,
                        severity: crate::ErrorSeverity::Error,
                        code: "PARSER_CREATION_ERROR".to_string(),
                    };
                    return ParseResult::failure(vec![error], ParseMetrics::default());
                }
            }
        }

        // Parse with cached parser
        let parser = self.parsers.get_mut(&language).unwrap();
        parser.parse_file(file_path, config)
    }

    /// Get cache statistics for all parsers
    pub fn cache_stats(&self) -> crate::cache::CacheStats {
        self.factory.cache_stats()
    }

    /// Clear cache for all parsers
    pub fn clear_cache(&self) -> Result<()> {
        self.factory.cache().clear()
    }

    /// Warm cache with recently modified files in a directory
    pub fn warm_cache(&self, directory: &Path, max_age_hours: u64) -> Result<()> {
        let warmer = crate::cache::CacheWarmer::new(self.factory.cache());
        warmer.warm_recently_modified(directory, max_age_hours)
    }
}

impl Default for ParseManager {
    fn default() -> Self {
        Self::new().expect("Failed to create default parse manager")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use std::fs;

    // Mock parser for testing
    #[derive(Debug)]
    struct MockParser {
        language: LanguageParser,
        parse_time_ms: f64,
        should_fail: bool,
    }

    impl MockParser {
        fn new(language: LanguageParser) -> Self {
            Self {
                language,
                parse_time_ms: 25.0,
                should_fail: false,
            }
        }

        fn with_parse_time(mut self, time_ms: f64) -> Self {
            self.parse_time_ms = time_ms;
            self
        }

        fn with_failure(mut self) -> Self {
            self.should_fail = true;
            self
        }
    }

    impl Parser for MockParser {
        fn parse(&mut self, source: &str, _config: &ParseConfig) -> ParseResult<AstNode> {
            if self.should_fail {
                let error = ParseError {
                    message: "Mock parse failure".to_string(),
                    location: None,
                    severity: crate::ErrorSeverity::Error,
                    code: "MOCK_FAILURE".to_string(),
                };
                return ParseResult::failure(vec![error], ParseMetrics::default());
            }

            let location = crate::SourceLocation::point(0, 0, 0);
            let ast_node = AstNode::new("mock_root", source, location);
            let metrics = ParseMetrics {
                parse_time_ms: self.parse_time_ms,
                memory_bytes: source.len(),
                node_count: 1,
                incremental_used: false,
            };

            ParseResult::success(ast_node, metrics)
        }

        fn parse_incremental(
            &mut self,
            source: &str,
            _old_tree: Option<&tree_sitter::Tree>,
            config: &ParseConfig,
        ) -> ParseResult<AstNode> {
            let mut result = self.parse(source, config);
            result.metrics.incremental_used = true;
            result
        }

        fn language(&self) -> LanguageParser {
            self.language.clone()
        }

        fn validate_syntax(&mut self, _source: &str) -> Vec<ParseError> {
            Vec::new()
        }

        fn capabilities(&self) -> ParserCapabilities {
            ParserCapabilities::default()
        }
    }

    #[test]
    fn test_cached_parser_creation() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ..Default::default()
        };

        let mock_parser = Box::new(MockParser::new(LanguageParser::Rust));
        let cached_parser = CachedParser::with_config(mock_parser, config);
        assert!(cached_parser.is_ok());
    }

    #[test]
    fn test_cached_parser_file_parsing() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ..Default::default()
        };

        let mock_parser = Box::new(MockParser::new(LanguageParser::Rust).with_parse_time(50.0));
        let mut cached_parser = CachedParser::with_config(mock_parser, config).unwrap();

        // Create test file
        let test_file = temp_dir.path().join("test.rs");
        fs::write(&test_file, "fn test() {}").unwrap();

        let parse_config = ParseConfig::default();

        // First parse - cache miss
        let result1 = cached_parser.parse_file(&test_file, &parse_config);
        assert!(result1.is_success());
        assert!(result1.metrics.parse_time_ms > 0.0);

        // Second parse - cache hit
        let result2 = cached_parser.parse_file(&test_file, &parse_config);
        assert!(result2.is_success());
        assert_eq!(result2.metrics.parse_time_ms, 0.0); // Cache hit

        // Verify cache statistics
        let stats = cached_parser.cache_stats();
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hit_rate, 0.5);
    }

    #[test]
    fn test_cached_parser_cache_invalidation() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ttl_seconds: 1, // Very short TTL for testing
            ..Default::default()
        };

        let mock_parser = Box::new(MockParser::new(LanguageParser::Rust));
        let mut cached_parser = CachedParser::with_config(mock_parser, config).unwrap();

        let test_file = temp_dir.path().join("test.rs");
        fs::write(&test_file, "fn test() {}").unwrap();

        let parse_config = ParseConfig::default();

        // First parse
        let result1 = cached_parser.parse_file(&test_file, &parse_config);
        assert!(result1.is_success());

        // Wait for TTL expiration
        std::thread::sleep(std::time::Duration::from_millis(1100));

        // Second parse should be cache miss due to TTL expiration
        let result2 = cached_parser.parse_file(&test_file, &parse_config);
        assert!(result2.is_success());

        let stats = cached_parser.cache_stats();
        assert_eq!(stats.misses, 2); // Both should be misses
    }

    #[test]
    fn test_cached_parser_factory() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ..Default::default()
        };

        let factory = CachedParserFactory::with_config(config);
        assert!(factory.is_ok());

        let factory = factory.unwrap();
        let stats = factory.cache_stats();
        assert_eq!(stats.entry_count, 0);
    }

    #[test]
    fn test_parse_manager_creation() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ..Default::default()
        };

        let manager = ParseManager::with_config(config);
        assert!(manager.is_ok());

        let manager = manager.unwrap();
        let stats = manager.cache_stats();
        assert_eq!(stats.entry_count, 0);
    }

    #[test]
    fn test_parse_manager_unsupported_file() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ..Default::default()
        };

        let mut manager = ParseManager::with_config(config).unwrap();

        // Create unsupported file type
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "some text content").unwrap();

        let parse_config = ParseConfig::default();
        let result = manager.parse_file(&test_file, &parse_config);
        
        assert!(!result.is_success());
        assert!(result.errors[0].message.contains("Unsupported file type"));
    }

    #[test]
    fn test_cache_statistics_integration() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            max_entries: 2, // Small cache for testing eviction
            ..Default::default()
        };

        let mock_parser = Box::new(MockParser::new(LanguageParser::Rust).with_parse_time(30.0));
        let mut cached_parser = CachedParser::with_config(mock_parser, config).unwrap();

        let parse_config = ParseConfig::default();

        // Create multiple test files
        let files = vec![
            temp_dir.path().join("test1.rs"),
            temp_dir.path().join("test2.rs"),
            temp_dir.path().join("test3.rs"), // This should cause eviction
        ];

        for (i, file) in files.iter().enumerate() {
            fs::write(file, format!("fn test{}() {{}}", i)).unwrap();
        }

        // Parse all files (should cause eviction)
        for file in &files {
            let result = cached_parser.parse_file(file, &parse_config);
            assert!(result.is_success());
        }

        // Parse first file again (should be cache miss due to eviction)
        let result = cached_parser.parse_file(&files[0], &parse_config);
        assert!(result.is_success());

        let stats = cached_parser.cache_stats();
        assert!(stats.evictions > 0); // Should have evicted at least one entry
        assert!(stats.time_saved_ms > 0.0); // Should have saved some time from cache hits
    }

    #[test]
    fn test_cached_parser_memory_tracking() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            max_memory_bytes: 1024, // Very small memory limit
            ..Default::default()
        };

        let mock_parser = Box::new(MockParser::new(LanguageParser::Rust));
        let mut cached_parser = CachedParser::with_config(mock_parser, config).unwrap();

        let test_file = temp_dir.path().join("large_test.rs");
        let large_content = "fn test() {}".repeat(100); // Large content to test memory limits
        fs::write(&test_file, &large_content).unwrap();

        let parse_config = ParseConfig::default();

        // Parse large file
        let result = cached_parser.parse_file(&test_file, &parse_config);
        assert!(result.is_success());

        let stats = cached_parser.cache_stats();
        // Memory tracking should be working
        assert!(stats.memory_bytes <= config.max_memory_bytes || stats.entry_count == 0);
    }
}