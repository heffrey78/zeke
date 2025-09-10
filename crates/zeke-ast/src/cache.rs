//! AST Caching and Performance Optimization
//!
//! This module provides high-performance caching for parsed ASTs with intelligent
//! eviction, file modification tracking, and cross-session persistence to meet
//! Zeke's <50ms performance target for real-time developer experience.

use crate::{AstNode, ParseMetrics, Result};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Cache configuration parameters
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Maximum number of cached ASTs
    pub max_entries: usize,
    /// Maximum memory usage in bytes (0 = unlimited)
    pub max_memory_bytes: usize,
    /// Time-to-live for cache entries in seconds
    pub ttl_seconds: u64,
    /// Enable cross-session persistence
    pub enable_persistence: bool,
    /// Cache directory for persistent storage
    pub cache_dir: PathBuf,
    /// Enable cache warming on startup
    pub enable_warming: bool,
    /// Maximum warming time in seconds
    pub warming_timeout_seconds: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_entries: 1000,
            max_memory_bytes: 256 * 1024 * 1024, // 256MB
            ttl_seconds: 24 * 60 * 60, // 24 hours
            enable_persistence: true,
            cache_dir: PathBuf::from(".zeke/cache/ast"),
            enable_warming: true,
            warming_timeout_seconds: 10,
        }
    }
}

/// File metadata for cache invalidation
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMetadata {
    /// File path
    pub path: PathBuf,
    /// Last modification time (Unix timestamp)
    pub modified_time: u64,
    /// File size in bytes
    pub size: u64,
    /// Content hash for additional verification
    pub content_hash: u64,
}

impl FileMetadata {
    /// Create metadata from file path
    pub fn from_path(path: &Path) -> Result<Self> {
        let metadata = fs::metadata(path).map_err(|e| crate::Error::IoError {
            message: format!("Failed to read file metadata: {}", e),
            path: Some(path.to_path_buf()),
        })?;

        let modified_time = metadata
            .modified()
            .map_err(|e| crate::Error::IoError {
                message: format!("Failed to get modification time: {}", e),
                path: Some(path.to_path_buf()),
            })?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let content = fs::read_to_string(path).map_err(|e| crate::Error::IoError {
            message: format!("Failed to read file content: {}", e),
            path: Some(path.to_path_buf()),
        })?;

        Ok(Self {
            path: path.to_path_buf(),
            modified_time,
            size: metadata.len(),
            content_hash: Self::hash_content(&content),
        })
    }

    /// Check if file has been modified since this metadata was created
    pub fn is_stale(&self) -> bool {
        match Self::from_path(&self.path) {
            Ok(current) => current != *self,
            Err(_) => true, // Consider stale if file can't be read
        }
    }

    /// Simple hash function for content verification
    fn hash_content(content: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        content.hash(&mut hasher);
        hasher.finish()
    }
}

/// Cache entry with metadata and TTL
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    /// Unique cache entry ID
    pub id: Uuid,
    /// Cached AST node
    pub ast_node: AstNode,
    /// Parse metrics
    pub metrics: ParseMetrics,
    /// File metadata for invalidation
    pub file_metadata: FileMetadata,
    /// Entry creation time
    pub created_at: SystemTime,
    /// Last access time for LRU
    pub accessed_at: SystemTime,
    /// Access count for statistics
    pub access_count: u64,
    /// Estimated memory usage in bytes
    pub memory_bytes: usize,
}

impl CacheEntry {
    /// Create a new cache entry
    pub fn new(
        ast_node: AstNode,
        metrics: ParseMetrics,
        file_metadata: FileMetadata,
    ) -> Self {
        let now = SystemTime::now();
        let memory_bytes = Self::estimate_memory_usage(&ast_node);

        Self {
            id: Uuid::new_v4(),
            ast_node,
            metrics,
            file_metadata,
            created_at: now,
            accessed_at: now,
            access_count: 0,
            memory_bytes,
        }
    }

    /// Check if entry has expired
    pub fn is_expired(&self, ttl: Duration) -> bool {
        match self.created_at.elapsed() {
            Ok(age) => age > ttl,
            Err(_) => true, // Consider expired if time calculation fails
        }
    }

    /// Check if entry should be invalidated
    pub fn should_invalidate(&self, ttl: Duration) -> bool {
        self.is_expired(ttl) || self.file_metadata.is_stale()
    }

    /// Update access statistics
    pub fn touch(&mut self) {
        self.accessed_at = SystemTime::now();
        self.access_count += 1;
    }

    /// Estimate memory usage of an AST node
    fn estimate_memory_usage(node: &AstNode) -> usize {
        let base_size = std::mem::size_of::<AstNode>();
        let text_size = node.text.len();
        let node_type_size = node.node_type.len();
        let children_size = node.children.iter()
            .map(Self::estimate_memory_usage)
            .sum::<usize>();
        let named_children_size = node.named_children.iter()
            .map(|(k, v)| k.len() + v.iter().map(Self::estimate_memory_usage).sum::<usize>())
            .sum::<usize>();
        let attributes_size = node.attributes.iter()
            .map(|(k, v)| k.len() + v.len())
            .sum::<usize>();

        base_size + text_size + node_type_size + children_size + named_children_size + attributes_size
    }
}

/// Cache statistics for monitoring and optimization
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CacheStats {
    /// Total cache hits
    pub hits: u64,
    /// Total cache misses
    pub misses: u64,
    /// Total evictions
    pub evictions: u64,
    /// Total memory used in bytes
    pub memory_bytes: usize,
    /// Number of cached entries
    pub entry_count: usize,
    /// Cache hit rate (0.0 - 1.0)
    pub hit_rate: f64,
    /// Average parse time for cached entries (ms)
    pub avg_parse_time_ms: f64,
    /// Total time saved by caching (ms)
    pub time_saved_ms: f64,
}

impl CacheStats {
    /// Update cache statistics
    fn update(&mut self) {
        let total_requests = self.hits + self.misses;
        self.hit_rate = if total_requests > 0 {
            self.hits as f64 / total_requests as f64
        } else {
            0.0
        };
    }

    /// Add cache hit
    fn add_hit(&mut self, saved_time_ms: f64) {
        self.hits += 1;
        self.time_saved_ms += saved_time_ms;
        self.update();
    }

    /// Add cache miss
    fn add_miss(&mut self) {
        self.misses += 1;
        self.update();
    }

    /// Add eviction
    fn add_eviction(&mut self) {
        self.evictions += 1;
        self.entry_count = self.entry_count.saturating_sub(1);
    }

    /// Update memory usage
    fn update_memory(&mut self, memory_bytes: usize, entry_count: usize) {
        self.memory_bytes = memory_bytes;
        self.entry_count = entry_count;
    }
}

/// LRU cache implementation for AST nodes
pub struct AstCache {
    /// Cache configuration
    config: CacheConfig,
    /// Cache entries by file path hash
    entries: RwLock<HashMap<u64, CacheEntry>>,
    /// LRU order tracking (file path hash)
    lru_order: RwLock<VecDeque<u64>>,
    /// Current memory usage
    memory_usage: RwLock<usize>,
    /// Cache statistics
    stats: RwLock<CacheStats>,
    /// Last persistence time
    last_persistence: RwLock<Instant>,
}

impl AstCache {
    /// Create a new AST cache with the given configuration
    pub fn new(config: CacheConfig) -> Result<Self> {
        // Ensure cache directory exists
        if config.enable_persistence {
            fs::create_dir_all(&config.cache_dir).map_err(|e| crate::Error::IoError {
                message: format!("Failed to create cache directory: {}", e),
                path: Some(config.cache_dir.clone()),
            })?;
        }

        let cache = Self {
            config,
            entries: RwLock::new(HashMap::new()),
            lru_order: RwLock::new(VecDeque::new()),
            memory_usage: RwLock::new(0),
            stats: RwLock::new(CacheStats::default()),
            last_persistence: RwLock::new(Instant::now()),
        };

        // Load persistent cache if enabled
        if cache.config.enable_persistence {
            cache.load_persistent_cache()?;
        }

        Ok(cache)
    }

    /// Get cached AST for file path
    pub fn get(&self, file_path: &Path) -> Option<(AstNode, ParseMetrics)> {
        let path_hash = self.hash_path(file_path);
        
        let mut entries = self.entries.write().ok()?;
        let mut lru_order = self.lru_order.write().ok()?;
        let mut stats = self.stats.write().ok()?;

        if let Some(entry) = entries.get_mut(&path_hash) {
            // Check if entry should be invalidated
            let ttl = Duration::from_secs(self.config.ttl_seconds);
            if entry.should_invalidate(ttl) {
                entries.remove(&path_hash);
                lru_order.retain(|&x| x != path_hash);
                stats.add_miss();
                return None;
            }

            // Update access statistics and LRU order
            entry.touch();
            self.move_to_front(&mut lru_order, path_hash);
            
            // Record cache hit with estimated time saved
            stats.add_hit(entry.metrics.parse_time_ms);
            
            Some((entry.ast_node.clone(), entry.metrics.clone()))
        } else {
            stats.add_miss();
            None
        }
    }

    /// Put AST into cache
    pub fn put(
        &self,
        file_path: &Path,
        ast_node: AstNode,
        metrics: ParseMetrics,
    ) -> Result<()> {
        let file_metadata = FileMetadata::from_path(file_path)?;
        let entry = CacheEntry::new(ast_node, metrics, file_metadata);
        let path_hash = self.hash_path(file_path);
        let entry_memory = entry.memory_bytes;

        let mut entries = self.entries.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on cache entries".to_string(),
        })?;
        
        let mut lru_order = self.lru_order.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on LRU order".to_string(),
        })?;
        
        let mut memory_usage = self.memory_usage.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on memory usage".to_string(),
        })?;
        
        let mut stats = self.stats.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on stats".to_string(),
        })?;

        // Evict entries if necessary
        self.evict_if_needed(&mut entries, &mut lru_order, &mut memory_usage, &mut stats, entry_memory)?;

        // Add new entry
        if let Some(old_entry) = entries.insert(path_hash, entry) {
            *memory_usage = memory_usage.saturating_sub(old_entry.memory_bytes);
        } else {
            lru_order.push_front(path_hash);
        }
        
        *memory_usage += entry_memory;
        stats.update_memory(*memory_usage, entries.len());

        // Move to front of LRU
        self.move_to_front(&mut lru_order, path_hash);

        drop(entries);
        drop(lru_order);
        drop(memory_usage);
        drop(stats);

        // Persist cache periodically
        self.persist_if_needed()?;

        Ok(())
    }

    /// Clear all cached entries
    pub fn clear(&self) -> Result<()> {
        let mut entries = self.entries.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on cache entries".to_string(),
        })?;
        
        let mut lru_order = self.lru_order.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on LRU order".to_string(),
        })?;
        
        let mut memory_usage = self.memory_usage.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on memory usage".to_string(),
        })?;
        
        let mut stats = self.stats.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on stats".to_string(),
        })?;

        entries.clear();
        lru_order.clear();
        *memory_usage = 0;
        stats.update_memory(0, 0);

        Ok(())
    }

    /// Get cache statistics
    pub fn stats(&self) -> CacheStats {
        self.stats.read().map(|stats| stats.clone()).unwrap_or_default()
    }

    /// Warm cache with recently accessed files
    pub fn warm_cache(&self, file_paths: &[PathBuf]) -> Result<()> {
        let start_time = Instant::now();
        let timeout = Duration::from_secs(self.config.warming_timeout_seconds);
        
        for file_path in file_paths {
            if start_time.elapsed() > timeout {
                break;
            }
            
            // Skip if already cached and valid
            if self.get(file_path).is_some() {
                continue;
            }
            
            // Skip if file doesn't exist or is too large
            if let Ok(metadata) = fs::metadata(file_path) {
                if metadata.len() > 10 * 1024 * 1024 { // 10MB limit
                    continue;
                }
                
                // Pre-load file into cache would require parser integration
                // This is a placeholder for the warming strategy
                log::debug!("Would warm cache for: {}", file_path.display());
            }
        }
        
        Ok(())
    }

    /// Hash file path for consistent cache keys
    fn hash_path(&self, path: &Path) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        path.hash(&mut hasher);
        hasher.finish()
    }

    /// Move entry to front of LRU order
    fn move_to_front(&self, lru_order: &mut VecDeque<u64>, path_hash: u64) {
        lru_order.retain(|&x| x != path_hash);
        lru_order.push_front(path_hash);
    }

    /// Evict entries if cache limits are exceeded
    fn evict_if_needed(
        &self,
        entries: &mut HashMap<u64, CacheEntry>,
        lru_order: &mut VecDeque<u64>,
        memory_usage: &mut usize,
        stats: &mut CacheStats,
        new_entry_size: usize,
    ) -> Result<()> {
        let ttl = Duration::from_secs(self.config.ttl_seconds);
        
        // First, remove expired entries
        let expired_keys: Vec<u64> = entries.iter()
            .filter(|(_, entry)| entry.is_expired(ttl))
            .map(|(key, _)| *key)
            .collect();
            
        for key in expired_keys {
            if let Some(entry) = entries.remove(&key) {
                *memory_usage = memory_usage.saturating_sub(entry.memory_bytes);
                lru_order.retain(|&x| x != key);
                stats.add_eviction();
            }
        }

        // Then, evict LRU entries if limits exceeded
        while (entries.len() >= self.config.max_entries) ||
              (self.config.max_memory_bytes > 0 && 
               *memory_usage + new_entry_size > self.config.max_memory_bytes) {
            
            if let Some(lru_key) = lru_order.pop_back() {
                if let Some(entry) = entries.remove(&lru_key) {
                    *memory_usage = memory_usage.saturating_sub(entry.memory_bytes);
                    stats.add_eviction();
                }
            } else {
                break; // No more entries to evict
            }
        }

        Ok(())
    }

    /// Load persistent cache from disk
    fn load_persistent_cache(&self) -> Result<()> {
        let cache_file = self.config.cache_dir.join("ast_cache.json");
        if !cache_file.exists() {
            return Ok(());
        }

        let contents = fs::read_to_string(&cache_file).map_err(|e| crate::Error::IoError {
            message: format!("Failed to read cache file: {}", e),
            path: Some(cache_file.clone()),
        })?;

        let stored_entries: Vec<CacheEntry> = serde_json::from_str(&contents)
            .map_err(|e| crate::Error::CacheError {
                message: format!("Failed to deserialize cache: {}", e),
            })?;

        let mut entries = self.entries.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on cache entries".to_string(),
        })?;
        
        let mut lru_order = self.lru_order.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on LRU order".to_string(),
        })?;
        
        let mut memory_usage = self.memory_usage.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on memory usage".to_string(),
        })?;

        let ttl = Duration::from_secs(self.config.ttl_seconds);
        let mut total_memory = 0;

        for entry in stored_entries {
            if !entry.should_invalidate(ttl) {
                let path_hash = self.hash_path(&entry.file_metadata.path);
                total_memory += entry.memory_bytes;
                entries.insert(path_hash, entry);
                lru_order.push_back(path_hash);
            }
        }

        *memory_usage = total_memory;
        log::info!("Loaded {} cache entries from disk", entries.len());

        Ok(())
    }

    /// Persist cache to disk if needed
    fn persist_if_needed(&self) -> Result<()> {
        if !self.config.enable_persistence {
            return Ok(());
        }

        let mut last_persistence = self.last_persistence.write().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire write lock on persistence time".to_string(),
        })?;

        // Persist every 5 minutes
        if last_persistence.elapsed() < Duration::from_secs(300) {
            return Ok(());
        }

        let entries = self.entries.read().map_err(|_| crate::Error::CacheError {
            message: "Failed to acquire read lock on cache entries".to_string(),
        })?;

        let cache_entries: Vec<CacheEntry> = entries.values().cloned().collect();
        drop(entries);

        let cache_file = self.config.cache_dir.join("ast_cache.json");
        let contents = serde_json::to_string_pretty(&cache_entries)
            .map_err(|e| crate::Error::CacheError {
                message: format!("Failed to serialize cache: {}", e),
            })?;

        fs::write(&cache_file, contents).map_err(|e| crate::Error::IoError {
            message: format!("Failed to write cache file: {}", e),
            path: Some(cache_file),
        })?;

        *last_persistence = Instant::now();
        log::debug!("Persisted {} cache entries to disk", cache_entries.len());

        Ok(())
    }
}

impl Default for AstCache {
    fn default() -> Self {
        Self::new(CacheConfig::default()).unwrap()
    }
}

/// Cache warming strategies for optimal performance
pub struct CacheWarmer {
    cache: Arc<AstCache>,
}

impl CacheWarmer {
    /// Create a new cache warmer
    pub fn new(cache: Arc<AstCache>) -> Self {
        Self { cache }
    }

    /// Warm cache with recently modified files
    pub fn warm_recently_modified(&self, directory: &Path, max_age_hours: u64) -> Result<()> {
        let max_age = Duration::from_secs(max_age_hours * 3600);
        let cutoff_time = SystemTime::now() - max_age;
        
        let recent_files = self.find_recent_files(directory, cutoff_time)?;
        self.cache.warm_cache(&recent_files)?;
        
        Ok(())
    }

    /// Warm cache with files from git history
    pub fn warm_from_git_history(&self, repo_path: &Path, max_commits: usize) -> Result<()> {
        // This would integrate with git to find recently modified files
        // Placeholder implementation
        let _ = (repo_path, max_commits);
        log::debug!("Git history warming not yet implemented");
        Ok(())
    }

    /// Find recently modified source files
    fn find_recent_files(&self, directory: &Path, cutoff_time: SystemTime) -> Result<Vec<PathBuf>> {
        let mut recent_files = Vec::new();
        
        fn visit_dir(
            dir: &Path,
            cutoff_time: SystemTime,
            files: &mut Vec<PathBuf>,
        ) -> Result<()> {
            for entry in fs::read_dir(dir).map_err(|e| crate::Error::IoError {
                message: format!("Failed to read directory: {}", e),
                path: Some(dir.to_path_buf()),
            })? {
                let entry = entry.map_err(|e| crate::Error::IoError {
                    message: format!("Failed to read directory entry: {}", e),
                    path: Some(dir.to_path_buf()),
                })?;
                
                let path = entry.path();
                if path.is_dir() && !path.file_name().unwrap_or_default().to_string_lossy().starts_with('.') {
                    visit_dir(&path, cutoff_time, files)?;
                } else if path.is_file() {
                    if let Some(ext) = path.extension() {
                        let ext = ext.to_string_lossy().to_lowercase();
                        if matches!(ext.as_str(), "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "pyi") {
                            if let Ok(metadata) = fs::metadata(&path) {
                                if let Ok(modified) = metadata.modified() {
                                    if modified > cutoff_time {
                                        files.push(path);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        }
        
        visit_dir(directory, cutoff_time, &mut recent_files)?;
        Ok(recent_files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_cache_config_default() {
        let config = CacheConfig::default();
        assert_eq!(config.max_entries, 1000);
        assert_eq!(config.max_memory_bytes, 256 * 1024 * 1024);
        assert_eq!(config.ttl_seconds, 24 * 60 * 60);
        assert!(config.enable_persistence);
        assert!(config.enable_warming);
    }

    #[test]
    fn test_file_metadata_creation() {
        let temp_dir = tempdir().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, "fn test() {}").unwrap();

        let metadata = FileMetadata::from_path(&file_path).unwrap();
        assert_eq!(metadata.path, file_path);
        assert!(metadata.modified_time > 0);
        assert_eq!(metadata.size, 11); // "fn test() {}".len()
        assert!(metadata.content_hash != 0);
    }

    #[test]
    fn test_file_metadata_staleness() {
        let temp_dir = tempdir().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, "fn test() {}").unwrap();

        let metadata1 = FileMetadata::from_path(&file_path).unwrap();
        assert!(!metadata1.is_stale());

        // Modify file
        std::thread::sleep(Duration::from_millis(10));
        fs::write(&file_path, "fn modified() {}").unwrap();

        assert!(metadata1.is_stale());
    }

    #[test]
    fn test_cache_entry_creation() {
        let temp_dir = tempdir().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, "fn test() {}").unwrap();

        let location = crate::SourceLocation::point(0, 0, 0);
        let ast_node = AstNode::new("function", "fn test() {}", location);
        let metrics = ParseMetrics::default();
        let file_metadata = FileMetadata::from_path(&file_path).unwrap();

        let entry = CacheEntry::new(ast_node.clone(), metrics.clone(), file_metadata);
        
        assert_eq!(entry.ast_node.node_type, "function");
        assert_eq!(entry.access_count, 0);
        assert!(entry.memory_bytes > 0);
    }

    #[test]
    fn test_cache_entry_expiration() {
        let temp_dir = tempdir().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, "fn test() {}").unwrap();

        let location = crate::SourceLocation::point(0, 0, 0);
        let ast_node = AstNode::new("function", "fn test() {}", location);
        let metrics = ParseMetrics::default();
        let file_metadata = FileMetadata::from_path(&file_path).unwrap();

        let entry = CacheEntry::new(ast_node, metrics, file_metadata);
        
        assert!(!entry.is_expired(Duration::from_secs(60)));
        assert!(entry.is_expired(Duration::from_nanos(1)));
    }

    #[test]
    fn test_cache_stats() {
        let mut stats = CacheStats::default();
        assert_eq!(stats.hit_rate, 0.0);

        stats.add_hit(10.0);
        stats.add_miss();
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hit_rate, 0.5);
        assert_eq!(stats.time_saved_ms, 10.0);

        stats.add_eviction();
        assert_eq!(stats.evictions, 1);
    }

    #[test]
    fn test_ast_cache_creation() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            ..Default::default()
        };

        let cache = AstCache::new(config).unwrap();
        let stats = cache.stats();
        assert_eq!(stats.entry_count, 0);
        assert_eq!(stats.memory_bytes, 0);
        assert_eq!(stats.hit_rate, 0.0);
    }

    #[test]
    fn test_ast_cache_put_get() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ..Default::default()
        };

        let cache = AstCache::new(config).unwrap();
        
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, "fn test() {}").unwrap();

        let location = crate::SourceLocation::point(0, 0, 0);
        let ast_node = AstNode::new("function", "fn test() {}", location);
        let metrics = ParseMetrics {
            parse_time_ms: 25.0,
            memory_bytes: 1024,
            node_count: 10,
            incremental_used: false,
        };

        // Cache miss initially
        assert!(cache.get(&file_path).is_none());

        // Put into cache
        cache.put(&file_path, ast_node.clone(), metrics.clone()).unwrap();

        // Cache hit
        let (cached_node, cached_metrics) = cache.get(&file_path).unwrap();
        assert_eq!(cached_node.node_type, "function");
        assert_eq!(cached_metrics.parse_time_ms, 25.0);

        let stats = cache.stats();
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hit_rate, 0.5);
    }

    #[test]
    fn test_ast_cache_clear() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ..Default::default()
        };

        let cache = AstCache::new(config).unwrap();
        
        let file_path = temp_dir.path().join("test.rs");
        fs::write(&file_path, "fn test() {}").unwrap();

        let location = crate::SourceLocation::point(0, 0, 0);
        let ast_node = AstNode::new("function", "fn test() {}", location);
        let metrics = ParseMetrics::default();

        cache.put(&file_path, ast_node, metrics).unwrap();
        assert!(cache.get(&file_path).is_some());

        cache.clear().unwrap();
        assert!(cache.get(&file_path).is_none());

        let stats = cache.stats();
        assert_eq!(stats.entry_count, 0);
        assert_eq!(stats.memory_bytes, 0);
    }

    #[test]
    fn test_cache_warmer() {
        let temp_dir = tempdir().unwrap();
        let config = CacheConfig {
            cache_dir: temp_dir.path().to_path_buf(),
            enable_persistence: false,
            ..Default::default()
        };

        let cache = Arc::new(AstCache::new(config).unwrap());
        let warmer = CacheWarmer::new(cache.clone());

        // Create some recent files
        let rust_file = temp_dir.path().join("recent.rs");
        fs::write(&rust_file, "fn recent() {}").unwrap();

        let result = warmer.warm_recently_modified(temp_dir.path(), 1);
        assert!(result.is_ok());
    }
}