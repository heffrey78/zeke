//! Smart debouncing system for real-time analysis
//!
//! This module provides intelligent debouncing to prevent analysis spam during
//! rapid typing while ensuring responsive feedback for the developer.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};
use tokio::time::sleep;
use url::Url;
use crate::{Result, Error};

/// Debouncer configuration
#[derive(Debug, Clone)]
pub struct DebouncerConfig {
    /// Default debounce delay in milliseconds
    pub default_delay_ms: u64,
    /// Minimum delay for very rapid changes
    pub min_delay_ms: u64,
    /// Maximum delay to ensure responsiveness
    pub max_delay_ms: u64,
    /// Adaptive delay based on content size
    pub adaptive_delay: bool,
    /// Base delay per 1KB of content
    pub delay_per_kb_ms: u64,
}

impl Default for DebouncerConfig {
    fn default() -> Self {
        Self {
            default_delay_ms: 300,
            min_delay_ms: 100,
            max_delay_ms: 1000,
            adaptive_delay: true,
            delay_per_kb_ms: 10,
        }
    }
}

/// Pending analysis request
#[derive(Debug, Clone)]
struct PendingAnalysis {
    /// URI of the document
    uri: Url,
    /// Content to analyze
    content: String,
    /// When the analysis was requested
    requested_at: Instant,
    /// Calculated delay for this analysis
    delay: Duration,
    /// Number of changes since last analysis
    change_count: usize,
}

/// Callback type for analysis execution
pub type AnalysisCallback = Arc<dyn Fn(Url, String) -> Result<()> + Send + Sync>;

/// Smart debouncer for real-time analysis
pub struct AnalysisDebouncer {
    /// Configuration
    config: DebouncerConfig,
    /// Pending analyses by URI
    pending: Arc<RwLock<HashMap<Url, PendingAnalysis>>>,
    /// Analysis callback
    callback: Option<AnalysisCallback>,
    /// Active debounce tasks
    active_tasks: Arc<Mutex<HashMap<Url, tokio::task::JoinHandle<()>>>>,
    /// Performance metrics
    metrics: Arc<RwLock<DebouncerMetrics>>,
}

/// Debouncer performance metrics
#[derive(Debug, Clone, Default)]
pub struct DebouncerMetrics {
    /// Total analysis requests received
    pub total_requests: u64,
    /// Total analyses executed
    pub total_executed: u64,
    /// Total analyses cancelled due to new changes
    pub total_cancelled: u64,
    /// Average delay applied (milliseconds)
    pub avg_delay_ms: f64,
    /// Current pending analyses count
    pub pending_count: usize,
}

impl AnalysisDebouncer {
    /// Create a new analysis debouncer
    pub fn new(config: DebouncerConfig) -> Self {
        Self {
            config,
            pending: Arc::new(RwLock::new(HashMap::new())),
            callback: None,
            active_tasks: Arc::new(Mutex::new(HashMap::new())),
            metrics: Arc::new(RwLock::new(DebouncerMetrics::default())),
        }
    }

    /// Set the analysis callback
    pub fn set_callback(&mut self, callback: AnalysisCallback) {
        self.callback = Some(callback);
    }

    /// Request analysis for a document with smart debouncing
    pub async fn request_analysis(&self, uri: Url, content: String) -> Result<()> {
        if self.callback.is_none() {
            return Err(Error::Analysis("No analysis callback configured".to_string()));
        }

        // Update metrics
        {
            let mut metrics = self.metrics.write().await;
            metrics.total_requests += 1;
        }

        // Calculate adaptive delay
        let delay = self.calculate_delay(&content, &uri).await;
        
        // Cancel any existing analysis for this URI
        self.cancel_pending_analysis(&uri).await?;

        // Create new pending analysis
        let pending_analysis = PendingAnalysis {
            uri: uri.clone(),
            content,
            requested_at: Instant::now(),
            delay,
            change_count: self.get_change_count(&uri).await + 1,
        };

        // Store pending analysis
        {
            let mut pending = self.pending.write().await;
            pending.insert(uri.clone(), pending_analysis.clone());
        }

        // Update metrics
        {
            let mut metrics = self.metrics.write().await;
            metrics.pending_count = self.pending.read().await.len();
            // Update average delay
            let total_delay = metrics.avg_delay_ms * (metrics.total_requests - 1) as f64 + delay.as_millis() as f64;
            metrics.avg_delay_ms = total_delay / metrics.total_requests as f64;
        }

        // Schedule analysis execution
        self.schedule_analysis(pending_analysis).await?;

        Ok(())
    }

    /// Calculate adaptive delay based on content and history
    async fn calculate_delay(&self, content: &str, uri: &Url) -> Duration {
        let mut delay_ms = self.config.default_delay_ms;

        if self.config.adaptive_delay {
            // Adjust based on content size
            let content_kb = content.len() / 1024;
            delay_ms += content_kb as u64 * self.config.delay_per_kb_ms;

            // Adjust based on change frequency
            let change_count = self.get_change_count(uri).await;
            if change_count > 5 {
                // Increase delay for frequently changing files
                delay_ms = (delay_ms as f64 * 1.5) as u64;
            }
        }

        // Clamp to min/max bounds
        delay_ms = delay_ms.max(self.config.min_delay_ms).min(self.config.max_delay_ms);

        Duration::from_millis(delay_ms)
    }

    /// Get change count for a URI (for adaptive delay calculation)
    async fn get_change_count(&self, uri: &Url) -> usize {
        self.pending.read().await
            .get(uri)
            .map(|p| p.change_count)
            .unwrap_or(0)
    }

    /// Cancel any pending analysis for the given URI
    pub async fn cancel_pending_analysis(&self, uri: &Url) -> Result<()> {
        // Cancel active task
        {
            let mut active_tasks = self.active_tasks.lock().await;
            if let Some(handle) = active_tasks.remove(uri) {
                handle.abort();
                
                // Update metrics
                let mut metrics = self.metrics.write().await;
                metrics.total_cancelled += 1;
            }
        }

        // Remove from pending
        {
            let mut pending = self.pending.write().await;
            pending.remove(uri);
        }

        Ok(())
    }

    /// Schedule analysis execution after the calculated delay
    async fn schedule_analysis(&self, pending: PendingAnalysis) -> Result<()> {
        let uri = pending.uri.clone();
        let uri_for_task = uri.clone();
        let delay = pending.delay;
        
        let pending_ref = self.pending.clone();
        let callback = self.callback.clone();
        let metrics_ref = self.metrics.clone();
        let active_tasks_ref = self.active_tasks.clone();

        let handle = tokio::spawn(async move {
            // Wait for the debounce delay
            sleep(delay).await;

            // Check if this analysis is still pending (it should be the latest one for this URI)
            let should_execute = {
                let pending_map = pending_ref.read().await;
                pending_map.get(&uri)
                    .map(|p| p.requested_at == pending.requested_at)
                    .unwrap_or(false)
            };

            if should_execute && callback.is_some() {
                // Execute the analysis
                let callback = callback.unwrap();
                match callback(pending.uri.clone(), pending.content.clone()) {
                    Ok(()) => {
                        // Update metrics on success
                        let mut metrics = metrics_ref.write().await;
                        metrics.total_executed += 1;
                        
                        // Remove from pending
                        let mut pending_map = pending_ref.write().await;
                        pending_map.remove(&pending.uri);
                        metrics.pending_count = pending_map.len();
                    }
                    Err(e) => {
                        tracing::error!("Analysis failed for {}: {}", pending.uri, e);
                    }
                }
            }

            // Remove from active tasks
            let mut active_tasks = active_tasks_ref.lock().await;
            active_tasks.remove(&uri);
        });

        // Store the task handle
        {
            let mut active_tasks = self.active_tasks.lock().await;
            active_tasks.insert(uri_for_task, handle);
        }

        Ok(())
    }

    /// Get current performance metrics
    pub async fn metrics(&self) -> DebouncerMetrics {
        self.metrics.read().await.clone()
    }

    /// Reset performance metrics
    pub async fn reset_metrics(&self) {
        let mut metrics = self.metrics.write().await;
        *metrics = DebouncerMetrics::default();
    }

    /// Get current pending analyses count
    pub async fn pending_count(&self) -> usize {
        self.pending.read().await.len()
    }

    /// Cancel all pending analyses
    pub async fn cancel_all(&self) -> Result<()> {
        let uris: Vec<Url> = {
            let pending = self.pending.read().await;
            pending.keys().cloned().collect()
        };

        for uri in uris {
            self.cancel_pending_analysis(&uri).await?;
        }

        Ok(())
    }

    /// Update debouncer configuration
    pub fn update_config(&mut self, config: DebouncerConfig) {
        self.config = config;
    }
}

/// Builder for creating configured analysis debouncer
pub struct DebouncerBuilder {
    config: DebouncerConfig,
}

impl DebouncerBuilder {
    /// Create a new debouncer builder
    pub fn new() -> Self {
        Self {
            config: DebouncerConfig::default(),
        }
    }

    /// Set default delay
    pub fn default_delay_ms(mut self, delay_ms: u64) -> Self {
        self.config.default_delay_ms = delay_ms;
        self
    }

    /// Set minimum delay
    pub fn min_delay_ms(mut self, delay_ms: u64) -> Self {
        self.config.min_delay_ms = delay_ms;
        self
    }

    /// Set maximum delay
    pub fn max_delay_ms(mut self, delay_ms: u64) -> Self {
        self.config.max_delay_ms = delay_ms;
        self
    }

    /// Enable or disable adaptive delay
    pub fn adaptive_delay(mut self, enabled: bool) -> Self {
        self.config.adaptive_delay = enabled;
        self
    }

    /// Set delay per KB of content
    pub fn delay_per_kb_ms(mut self, delay_ms: u64) -> Self {
        self.config.delay_per_kb_ms = delay_ms;
        self
    }

    /// Build the debouncer
    pub fn build(self) -> AnalysisDebouncer {
        AnalysisDebouncer::new(self.config)
    }
}

impl Default for DebouncerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::time::timeout;

    #[tokio::test]
    async fn test_basic_debouncing() {
        let mut debouncer = DebouncerBuilder::new()
            .default_delay_ms(50)
            .min_delay_ms(50)  // Set min_delay to match default_delay
            .build();

        let execution_count = Arc::new(AtomicUsize::new(0));
        let execution_count_clone = execution_count.clone();

        debouncer.set_callback(Arc::new(move |_uri, _content| {
            execution_count_clone.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }));

        let uri = Url::parse("file:///test.rs").unwrap();

        // Request multiple rapid analyses
        debouncer.request_analysis(uri.clone(), "content1".to_string()).await.unwrap();
        debouncer.request_analysis(uri.clone(), "content2".to_string()).await.unwrap();
        debouncer.request_analysis(uri.clone(), "content3".to_string()).await.unwrap();

        // Wait for debounce delay plus some buffer
        tokio::time::sleep(Duration::from_millis(150)).await;

        // Only one analysis should have executed
        assert_eq!(execution_count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn test_adaptive_delay() {
        let mut debouncer = DebouncerBuilder::new()
            .default_delay_ms(100)
            .delay_per_kb_ms(50)
            .adaptive_delay(true)
            .build();

        let uri = Url::parse("file:///test.rs").unwrap();

        // Small content should use default delay
        let small_content = "small";
        let small_delay = debouncer.calculate_delay(small_content, &uri).await;
        assert_eq!(small_delay, Duration::from_millis(100));

        // Large content (1KB+) should have increased delay
        let large_content = "x".repeat(2048); // 2KB
        let large_delay = debouncer.calculate_delay(&large_content, &uri).await;
        assert!(large_delay > Duration::from_millis(100));
    }

    #[tokio::test]
    async fn test_metrics_collection() {
        let mut debouncer = DebouncerBuilder::new()
            .default_delay_ms(10)
            .min_delay_ms(10)
            .build();

        let execution_count = Arc::new(AtomicUsize::new(0));
        let execution_count_clone = execution_count.clone();

        debouncer.set_callback(Arc::new(move |_uri, _content| {
            execution_count_clone.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }));

        let uri = Url::parse("file:///test.rs").unwrap();

        // Request analysis
        debouncer.request_analysis(uri, "content".to_string()).await.unwrap();

        // Wait for execution
        tokio::time::sleep(Duration::from_millis(50)).await;

        let metrics = debouncer.metrics().await;
        assert_eq!(metrics.total_requests, 1);
        assert_eq!(metrics.total_executed, 1);
        assert_eq!(metrics.pending_count, 0);
    }

    #[tokio::test]
    async fn test_cancellation() {
        let mut debouncer = DebouncerBuilder::new()
            .default_delay_ms(100)
            .build();

        let execution_count = Arc::new(AtomicUsize::new(0));
        let execution_count_clone = execution_count.clone();

        debouncer.set_callback(Arc::new(move |_uri, _content| {
            execution_count_clone.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }));

        let uri = Url::parse("file:///test.rs").unwrap();

        // Request analysis
        debouncer.request_analysis(uri.clone(), "content1".to_string()).await.unwrap();
        
        // Cancel immediately
        debouncer.cancel_pending_analysis(&uri).await.unwrap();

        // Wait longer than delay
        tokio::time::sleep(Duration::from_millis(150)).await;

        // No analysis should have executed
        assert_eq!(execution_count.load(Ordering::SeqCst), 0);

        let metrics = debouncer.metrics().await;
        assert_eq!(metrics.total_cancelled, 1);
    }

    #[tokio::test]
    async fn test_multiple_documents() {
        let mut debouncer = DebouncerBuilder::new()
            .default_delay_ms(50)
            .min_delay_ms(50)
            .build();

        let execution_count = Arc::new(AtomicUsize::new(0));
        let execution_count_clone = execution_count.clone();

        debouncer.set_callback(Arc::new(move |_uri, _content| {
            execution_count_clone.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }));

        let uri1 = Url::parse("file:///test1.rs").unwrap();
        let uri2 = Url::parse("file:///test2.rs").unwrap();

        // Request analysis for different documents
        debouncer.request_analysis(uri1, "content1".to_string()).await.unwrap();
        debouncer.request_analysis(uri2, "content2".to_string()).await.unwrap();

        // Wait for execution
        tokio::time::sleep(Duration::from_millis(150)).await;

        // Both analyses should execute (different URIs)
        assert_eq!(execution_count.load(Ordering::SeqCst), 2);
    }
}