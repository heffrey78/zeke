//! Memory management and optimization for LSP performance
//!
//! This module provides intelligent caching, memory pressure detection,
//! and automatic cleanup to ensure optimal memory usage.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{RwLock, Mutex};
use url::Url;

use crate::{Result, Error};

/// Memory pressure levels for adaptive behavior
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryPressure {
    Low,
    Medium,
    High,
    Critical,
}

/// Cache entry with size tracking and access patterns
#[derive(Debug, Clone)]
pub struct CacheEntry<T> {
    /// The cached data
    pub data: T,
    /// Size in bytes (estimated)
    pub size_bytes: usize,
    /// Last access timestamp
    pub last_accessed: Instant,
    /// Number of accesses
    pub access_count: u64,
    /// Time when entry was created
    pub created_at: Instant,
}

impl<T> CacheEntry<T> {
    pub fn new(data: T, size_bytes: usize) -> Self {
        let now = Instant::now();
        Self {
            data,
            size_bytes,
            last_accessed: now,
            access_count: 1,
            created_at: now,
        }
    }

    pub fn access(&mut self) -> &T {
        self.last_accessed = Instant::now();
        self.access_count += 1;
        &self.data
    }

    pub fn age(&self) -> Duration {
        self.created_at.elapsed()
    }

    pub fn idle_time(&self) -> Duration {
        self.last_accessed.elapsed()
    }
}

/// Smart cache with memory management
pub struct SmartCache<K, V> {
    /// Cache entries
    entries: Arc<RwLock<HashMap<K, CacheEntry<V>>>>,
    /// Maximum cache size in bytes
    max_size_bytes: usize,
    /// Current cache size in bytes
    current_size_bytes: Arc<Mutex<usize>>,
    /// Cache configuration
    config: CacheConfig,
}

/// Cache configuration parameters
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Maximum time to live for entries
    pub max_ttl: Duration,
    /// Maximum idle time before eviction
    pub max_idle_time: Duration,
    /// Minimum access count to prevent eviction
    pub min_access_count: u64,
    /// Cache size reduction target during cleanup (percentage)
    pub cleanup_target_percent: f32,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_ttl: Duration::from_secs(3600), // 1 hour
            max_idle_time: Duration::from_secs(300), // 5 minutes
            min_access_count: 2,
            cleanup_target_percent: 0.75, // Keep 75% of entries
        }
    }
}

impl<K, V> SmartCache<K, V> 
where
    K: std::hash::Hash + Eq + Clone + std::fmt::Debug,
    V: Clone + std::fmt::Debug,
{
    /// Create a new smart cache
    pub fn new(max_size_bytes: usize) -> Self {
        Self::with_config(max_size_bytes, CacheConfig::default())
    }

    /// Create a new smart cache with configuration
    pub fn with_config(max_size_bytes: usize, config: CacheConfig) -> Self {
        Self {
            entries: Arc::new(RwLock::new(HashMap::new())),
            max_size_bytes,
            current_size_bytes: Arc::new(Mutex::new(0)),
            config,
        }
    }

    /// Get an item from the cache
    pub async fn get(&self, key: &K) -> Option<V> {
        let mut entries = self.entries.write().await;
        if let Some(entry) = entries.get_mut(key) {
            Some(entry.access().clone())
        } else {
            None
        }
    }

    /// Insert an item into the cache
    pub async fn insert(&self, key: K, value: V, size_bytes: usize) -> Result<()> {
        // Check if we need to make room
        if self.would_exceed_capacity(size_bytes).await {
            self.cleanup().await?;
        }

        // If still too large after cleanup, reject the insert
        if self.would_exceed_capacity(size_bytes).await {
            return Err(Error::Analysis(format!(
                "Cache entry too large: {} bytes exceeds available space", 
                size_bytes
            )));
        }

        let mut entries = self.entries.write().await;
        let mut current_size = self.current_size_bytes.lock().await;

        // Remove old entry if it exists
        if let Some(old_entry) = entries.remove(&key) {
            *current_size -= old_entry.size_bytes;
        }

        // Insert new entry
        let entry = CacheEntry::new(value, size_bytes);
        entries.insert(key, entry);
        *current_size += size_bytes;

        tracing::debug!("Cache insert: current size {} bytes", *current_size);
        Ok(())
    }

    /// Remove an item from the cache
    pub async fn remove(&self, key: &K) -> Option<V> {
        let mut entries = self.entries.write().await;
        if let Some(entry) = entries.remove(key) {
            let mut current_size = self.current_size_bytes.lock().await;
            *current_size -= entry.size_bytes;
            Some(entry.data)
        } else {
            None
        }
    }

    /// Clear all entries from the cache
    pub async fn clear(&self) {
        let mut entries = self.entries.write().await;
        entries.clear();
        
        let mut current_size = self.current_size_bytes.lock().await;
        *current_size = 0;
        
        tracing::info!("Cache cleared");
    }

    /// Get current cache statistics
    pub async fn stats(&self) -> CacheStats {
        let entries = self.entries.read().await;
        let current_size = *self.current_size_bytes.lock().await;

        let now = Instant::now();
        let mut expired_count = 0;
        let mut idle_count = 0;
        let mut total_access_count = 0;

        for entry in entries.values() {
            if entry.age() > self.config.max_ttl {
                expired_count += 1;
            }
            if entry.idle_time() > self.config.max_idle_time {
                idle_count += 1;
            }
            total_access_count += entry.access_count;
        }

        CacheStats {
            total_entries: entries.len(),
            total_size_bytes: current_size,
            max_size_bytes: self.max_size_bytes,
            expired_entries: expired_count,
            idle_entries: idle_count,
            avg_access_count: if entries.is_empty() { 0.0 } else { total_access_count as f64 / entries.len() as f64 },
            memory_pressure: self.calculate_memory_pressure(current_size),
        }
    }

    /// Check if adding an entry would exceed capacity
    async fn would_exceed_capacity(&self, additional_bytes: usize) -> bool {
        let current_size = *self.current_size_bytes.lock().await;
        current_size + additional_bytes > self.max_size_bytes
    }

    /// Perform intelligent cache cleanup
    pub async fn cleanup(&self) -> Result<()> {
        let start_time = Instant::now();
        let entries_before = {
            let entries = self.entries.read().await;
            entries.len()
        };

        // Collect candidates for eviction
        let mut eviction_candidates = Vec::new();
        
        {
            let entries = self.entries.read().await;
            let now = Instant::now();

            for (key, entry) in entries.iter() {
                let mut eviction_score = 0.0;

                // Age factor (older = higher score = more likely to evict)
                let age_factor = entry.age().as_secs_f64() / self.config.max_ttl.as_secs_f64();
                eviction_score += age_factor * 2.0;

                // Idle time factor
                let idle_factor = entry.idle_time().as_secs_f64() / self.config.max_idle_time.as_secs_f64();
                eviction_score += idle_factor * 3.0;

                // Access frequency factor (lower frequency = higher score)
                let access_factor = 1.0 / (entry.access_count as f64 + 1.0);
                eviction_score += access_factor * 1.0;

                // Size factor (larger entries get slight preference for eviction)
                let size_factor = (entry.size_bytes as f64) / (1024.0 * 1024.0); // MB
                eviction_score += size_factor * 0.1;

                // Force eviction for expired or very idle entries
                if entry.age() > self.config.max_ttl || entry.idle_time() > self.config.max_idle_time {
                    eviction_score += 10.0;
                }

                eviction_candidates.push((key.clone(), eviction_score, entry.size_bytes));
            }
        }

        // Sort by eviction score (higher score = evict first)
        eviction_candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

        // Calculate how many to evict
        let target_size = (self.max_size_bytes as f32 * self.config.cleanup_target_percent) as usize;
        let current_size = *self.current_size_bytes.lock().await;
        
        let mut size_to_remove = if current_size > target_size {
            current_size - target_size
        } else {
            0
        };

        let mut evicted_count = 0;
        let mut size_removed = 0;

        // Evict entries
        for (key, _score, entry_size) in eviction_candidates {
            if size_to_remove == 0 {
                break;
            }

            if let Some(removed) = self.remove(&key).await {
                evicted_count += 1;
                size_removed += entry_size;
                size_to_remove = size_to_remove.saturating_sub(entry_size);
                
                tracing::debug!("Evicted cache entry: {:?} (size: {} bytes)", key, entry_size);
            }
        }

        let cleanup_duration = start_time.elapsed();
        tracing::info!(
            "Cache cleanup completed: evicted {} entries ({}KB) in {:?}, {} entries remain",
            evicted_count,
            size_removed / 1024,
            cleanup_duration,
            entries_before - evicted_count
        );

        Ok(())
    }

    /// Calculate current memory pressure
    fn calculate_memory_pressure(&self, current_size: usize) -> MemoryPressure {
        let usage_ratio = current_size as f32 / self.max_size_bytes as f32;
        
        match usage_ratio {
            ratio if ratio < 0.5 => MemoryPressure::Low,
            ratio if ratio < 0.75 => MemoryPressure::Medium,
            ratio if ratio < 0.9 => MemoryPressure::High,
            _ => MemoryPressure::Critical,
        }
    }

    /// Get entries count
    pub async fn len(&self) -> usize {
        self.entries.read().await.len()
    }

    /// Check if cache is empty
    pub async fn is_empty(&self) -> bool {
        self.entries.read().await.is_empty()
    }
}

/// Cache statistics
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub total_entries: usize,
    pub total_size_bytes: usize,
    pub max_size_bytes: usize,
    pub expired_entries: usize,
    pub idle_entries: usize,
    pub avg_access_count: f64,
    pub memory_pressure: MemoryPressure,
}

/// Memory manager for the LSP server
pub struct MemoryManager {
    /// Document analysis cache
    analysis_cache: SmartCache<Url, Vec<crate::analyzer::AnalysisResult>>,
    /// Document content cache  
    content_cache: SmartCache<Url, String>,
    /// Configuration
    config: MemoryManagerConfig,
    /// Background cleanup task handle
    cleanup_task: Option<tokio::task::JoinHandle<()>>,
}

/// Memory manager configuration
#[derive(Debug, Clone)]
pub struct MemoryManagerConfig {
    /// Analysis cache size limit (bytes)
    pub analysis_cache_size: usize,
    /// Content cache size limit (bytes)  
    pub content_cache_size: usize,
    /// Cleanup interval
    pub cleanup_interval: Duration,
    /// Enable automatic cleanup
    pub auto_cleanup: bool,
}

impl Default for MemoryManagerConfig {
    fn default() -> Self {
        Self {
            analysis_cache_size: 50 * 1024 * 1024, // 50MB
            content_cache_size: 20 * 1024 * 1024,  // 20MB
            cleanup_interval: Duration::from_secs(60), // 1 minute
            auto_cleanup: true,
        }
    }
}

impl MemoryManager {
    /// Create a new memory manager
    pub fn new() -> Self {
        Self::with_config(MemoryManagerConfig::default())
    }

    /// Create a new memory manager with configuration
    pub fn with_config(config: MemoryManagerConfig) -> Self {
        let analysis_cache = SmartCache::new(config.analysis_cache_size);
        let content_cache = SmartCache::new(config.content_cache_size);
        
        let mut manager = Self {
            analysis_cache,
            content_cache,
            config,
            cleanup_task: None,
        };

        // Start automatic cleanup if enabled
        if manager.config.auto_cleanup {
            manager.start_background_cleanup();
        }

        manager
    }

    /// Start background cleanup task
    fn start_background_cleanup(&mut self) {
        let analysis_cache = self.analysis_cache.entries.clone();
        let content_cache = self.content_cache.entries.clone();
        let cleanup_interval = self.config.cleanup_interval;

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(cleanup_interval);
            loop {
                interval.tick().await;
                
                // Perform cleanup if needed
                // This is a simplified version - in practice you'd check memory pressure
                tracing::trace!("Background memory cleanup check");
                
                // Let the caches handle their own cleanup based on pressure
            }
        });

        self.cleanup_task = Some(handle);
    }

    /// Get analysis cache
    pub fn analysis_cache(&self) -> &SmartCache<Url, Vec<crate::analyzer::AnalysisResult>> {
        &self.analysis_cache
    }

    /// Get content cache
    pub fn content_cache(&self) -> &SmartCache<Url, String> {
        &self.content_cache
    }

    /// Get overall memory statistics
    pub async fn memory_stats(&self) -> MemoryStats {
        let analysis_stats = self.analysis_cache.stats().await;
        let content_stats = self.content_cache.stats().await;

        MemoryStats {
            analysis_cache: analysis_stats,
            content_cache: content_stats,
            total_memory_usage: 0, // TODO: Get actual process memory usage
        }
    }

    /// Perform full cleanup of all caches
    pub async fn cleanup_all(&self) -> Result<()> {
        self.analysis_cache.cleanup().await?;
        self.content_cache.cleanup().await?;
        Ok(())
    }

    /// Clear all caches
    pub async fn clear_all(&self) {
        self.analysis_cache.clear().await;
        self.content_cache.clear().await;
    }
}

impl Drop for MemoryManager {
    fn drop(&mut self) {
        if let Some(handle) = self.cleanup_task.take() {
            handle.abort();
        }
    }
}

/// Overall memory statistics
#[derive(Debug, Clone)]
pub struct MemoryStats {
    pub analysis_cache: CacheStats,
    pub content_cache: CacheStats,
    pub total_memory_usage: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::sleep;

    #[tokio::test]
    async fn test_smart_cache_basic_operations() {
        let cache = SmartCache::new(1024 * 1024); // 1MB

        // Test insert and get
        cache.insert("key1".to_string(), "value1".to_string(), 100).await.unwrap();
        let value = cache.get(&"key1".to_string()).await;
        assert_eq!(value, Some("value1".to_string()));

        // Test cache miss
        let missing = cache.get(&"missing".to_string()).await;
        assert_eq!(missing, None);

        // Test remove
        let removed = cache.remove(&"key1".to_string()).await;
        assert_eq!(removed, Some("value1".to_string()));

        // Verify removal
        let after_remove = cache.get(&"key1".to_string()).await;
        assert_eq!(after_remove, None);
    }

    #[tokio::test]
    async fn test_cache_size_tracking() {
        let cache = SmartCache::new(1000); // 1KB limit

        cache.insert("key1".to_string(), "value1".to_string(), 500).await.unwrap();
        cache.insert("key2".to_string(), "value2".to_string(), 400).await.unwrap();
        
        let stats = cache.stats().await;
        assert_eq!(stats.total_size_bytes, 900);

        // This should trigger cleanup
        cache.insert("key3".to_string(), "value3".to_string(), 300).await.unwrap();
        
        let stats_after = cache.stats().await;
        assert!(stats_after.total_size_bytes <= 1000);
    }

    #[tokio::test]
    async fn test_memory_pressure_calculation() {
        let cache = SmartCache::new(1000);
        
        // Low pressure
        cache.insert("key1".to_string(), "value1".to_string(), 200).await.unwrap();
        let stats = cache.stats().await;
        assert_eq!(stats.memory_pressure, MemoryPressure::Low);

        // High pressure
        cache.insert("key2".to_string(), "value2".to_string(), 700).await.unwrap();
        let stats = cache.stats().await;
        assert!(matches!(stats.memory_pressure, MemoryPressure::High | MemoryPressure::Critical));
    }

    #[tokio::test]
    async fn test_cache_cleanup() {
        let mut config = CacheConfig::default();
        config.max_idle_time = Duration::from_millis(50);
        
        let cache = SmartCache::with_config(1000, config);

        // Add some entries
        cache.insert("key1".to_string(), "value1".to_string(), 400).await.unwrap();
        cache.insert("key2".to_string(), "value2".to_string(), 400).await.unwrap();
        
        // Wait for entries to become idle
        sleep(Duration::from_millis(100)).await;
        
        // Add another entry that should trigger cleanup
        cache.insert("key3".to_string(), "value3".to_string(), 300).await.unwrap();
        
        // Should have cleaned up the idle entries
        let stats = cache.stats().await;
        assert!(stats.total_entries < 3);
    }

    #[tokio::test]
    async fn test_memory_manager() {
        let manager = MemoryManager::new();
        
        let analysis_cache = manager.analysis_cache();
        analysis_cache.insert(
            Url::parse("file:///test.rs").unwrap(),
            vec![],
            100
        ).await.unwrap();

        let content_cache = manager.content_cache();
        content_cache.insert(
            Url::parse("file:///test.rs").unwrap(),
            "fn main() {}".to_string(),
            50
        ).await.unwrap();

        let stats = manager.memory_stats().await;
        assert!(stats.analysis_cache.total_entries > 0);
        assert!(stats.content_cache.total_entries > 0);
    }
}