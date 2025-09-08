//! Performance monitoring and metrics collection for LSP server
//!
//! This module provides comprehensive monitoring of LSP server performance,
//! including request timing, cache hit rates, analysis performance, and system resources.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{RwLock, Mutex};
use serde::{Serialize, Deserialize};

/// LSP request types for performance tracking
#[derive(Debug, Clone, Hash, PartialEq, Eq, Serialize, Deserialize)]
pub enum LspRequestType {
    Initialize,
    TextDocumentDidOpen,
    TextDocumentDidChange,
    TextDocumentDidClose,
    TextDocumentHover,
    TextDocumentCodeAction,
    TextDocumentCompletion,
    WorkspaceDidChangeConfiguration,
    WorkspaceDidChangeWatchedFiles,
    Custom(String),
}

/// Performance metrics for a specific request type
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RequestMetrics {
    /// Total number of requests
    pub total_requests: u64,
    /// Total processing time across all requests
    pub total_processing_time: Duration,
    /// Average processing time per request
    pub avg_processing_time: Duration,
    /// Minimum processing time observed
    pub min_processing_time: Duration,
    /// Maximum processing time observed
    pub max_processing_time: Duration,
    /// Number of failed requests
    pub failed_requests: u64,
    /// Request rate (requests per second, calculated over last minute)
    pub request_rate: f64,
    /// P95 processing time
    pub p95_processing_time: Duration,
    /// P99 processing time
    pub p99_processing_time: Duration,
}

/// Analysis performance metrics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnalysisMetrics {
    /// Total analyses performed
    pub total_analyses: u64,
    /// Incremental analyses performed
    pub incremental_analyses: u64,
    /// Full analyses performed
    pub full_analyses: u64,
    /// Cache hits
    pub cache_hits: u64,
    /// Cache misses
    pub cache_misses: u64,
    /// Average analysis time
    pub avg_analysis_time: Duration,
    /// Average violations per analysis
    pub avg_violations_per_analysis: f64,
    /// Total violations found
    pub total_violations: u64,
    /// Analysis queue depth
    pub queue_depth: u64,
}

/// System resource metrics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemMetrics {
    /// Memory usage in bytes
    pub memory_usage_bytes: u64,
    /// CPU usage percentage (0-100)
    pub cpu_usage_percent: f64,
    /// File descriptor count
    pub file_descriptor_count: u64,
    /// Thread count
    pub thread_count: u64,
    /// Open TCP connections
    pub tcp_connections: u64,
}

/// Real-time performance measurements
#[derive(Debug, Clone)]
struct PerformanceSample {
    /// Timestamp of the measurement
    pub timestamp: Instant,
    /// Processing time for this request
    pub processing_time: Duration,
    /// Request type
    pub request_type: LspRequestType,
    /// Success/failure flag
    pub success: bool,
}

/// Comprehensive metrics collector
pub struct MetricsCollector {
    /// Request metrics by type
    request_metrics: Arc<RwLock<HashMap<LspRequestType, RequestMetrics>>>,
    /// Analysis performance metrics
    analysis_metrics: Arc<RwLock<AnalysisMetrics>>,
    /// System resource metrics
    system_metrics: Arc<RwLock<SystemMetrics>>,
    /// Recent performance samples for percentile calculations
    performance_samples: Arc<Mutex<Vec<PerformanceSample>>>,
    /// Configuration
    config: MetricsConfig,
    /// Background monitoring task handle
    monitor_task: Option<tokio::task::JoinHandle<()>>,
}

/// Metrics collection configuration
#[derive(Debug, Clone)]
pub struct MetricsConfig {
    /// Maximum number of performance samples to keep
    pub max_samples: usize,
    /// How long to keep samples for rate calculation
    pub sample_retention: Duration,
    /// System monitoring interval
    pub system_monitor_interval: Duration,
    /// Enable detailed request tracking
    pub detailed_tracking: bool,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            max_samples: 10000,
            sample_retention: Duration::from_secs(300), // 5 minutes
            system_monitor_interval: Duration::from_secs(10), // 10 seconds
            detailed_tracking: true,
        }
    }
}

impl MetricsCollector {
    /// Create a new metrics collector
    pub fn new() -> Self {
        Self::with_config(MetricsConfig::default())
    }

    /// Create a new metrics collector with configuration
    pub fn with_config(config: MetricsConfig) -> Self {
        let collector = Self {
            request_metrics: Arc::new(RwLock::new(HashMap::new())),
            analysis_metrics: Arc::new(RwLock::new(AnalysisMetrics::default())),
            system_metrics: Arc::new(RwLock::new(SystemMetrics::default())),
            performance_samples: Arc::new(Mutex::new(Vec::new())),
            config,
            monitor_task: None,
        };

        collector
    }

    /// Start background monitoring
    pub fn start_monitoring(&mut self) {
        let system_metrics = self.system_metrics.clone();
        let performance_samples = self.performance_samples.clone();
        let config = self.config.clone();

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(config.system_monitor_interval);
            
            loop {
                interval.tick().await;

                // Collect system metrics
                let metrics = Self::collect_system_metrics().await;
                {
                    let mut sys_metrics = system_metrics.write().await;
                    *sys_metrics = metrics;
                }

                // Clean up old performance samples
                {
                    let mut samples = performance_samples.lock().await;
                    let cutoff = Instant::now() - config.sample_retention;
                    samples.retain(|sample| sample.timestamp > cutoff);
                    
                    // Limit total samples to prevent memory growth
                    if samples.len() > config.max_samples {
                        let excess = samples.len() - config.max_samples;
                        samples.drain(0..excess);
                    }
                }

                tracing::trace!("Updated system metrics and cleaned performance samples");
            }
        });

        self.monitor_task = Some(handle);
    }

    /// Record a request completion
    pub async fn record_request(&self, request_type: LspRequestType, processing_time: Duration, success: bool) {
        // Record performance sample
        if self.config.detailed_tracking {
            let sample = PerformanceSample {
                timestamp: Instant::now(),
                processing_time,
                request_type: request_type.clone(),
                success,
            };
            
            let mut samples = self.performance_samples.lock().await;
            samples.push(sample);
        }

        // Update request metrics
        let mut request_metrics = self.request_metrics.write().await;
        let metrics = request_metrics.entry(request_type.clone()).or_default();
        
        metrics.total_requests += 1;
        metrics.total_processing_time += processing_time;
        
        if !success {
            metrics.failed_requests += 1;
        }

        // Update min/max times
        if metrics.min_processing_time == Duration::ZERO || processing_time < metrics.min_processing_time {
            metrics.min_processing_time = processing_time;
        }
        if processing_time > metrics.max_processing_time {
            metrics.max_processing_time = processing_time;
        }

        // Calculate average
        metrics.avg_processing_time = metrics.total_processing_time / metrics.total_requests as u32;

        // Calculate request rate and percentiles (expensive, so do it less frequently)
        if metrics.total_requests % 10 == 0 {
            self.update_derived_metrics(&request_type).await;
        }

        tracing::debug!("Recorded request: {:?}, time: {:?}, success: {}", request_type, processing_time, success);
    }

    /// Record analysis performance
    pub async fn record_analysis(&self, was_incremental: bool, processing_time: Duration, violations_count: u64, queue_depth: u64) {
        let mut metrics = self.analysis_metrics.write().await;
        
        metrics.total_analyses += 1;
        if was_incremental {
            metrics.incremental_analyses += 1;
        } else {
            metrics.full_analyses += 1;
        }

        // Update timing averages
        let total_time = metrics.avg_analysis_time * metrics.total_analyses as u32 + processing_time;
        metrics.avg_analysis_time = total_time / (metrics.total_analyses + 1) as u32;

        // Update violation averages
        metrics.total_violations += violations_count;
        metrics.avg_violations_per_analysis = metrics.total_violations as f64 / metrics.total_analyses as f64;

        metrics.queue_depth = queue_depth;

        tracing::debug!("Recorded analysis: incremental={}, time={:?}, violations={}, queue_depth={}", 
                       was_incremental, processing_time, violations_count, queue_depth);
    }

    /// Record cache hit or miss
    pub async fn record_cache_result(&self, hit: bool) {
        let mut metrics = self.analysis_metrics.write().await;
        if hit {
            metrics.cache_hits += 1;
        } else {
            metrics.cache_misses += 1;
        }
    }

    /// Update derived metrics (request rates, percentiles)
    async fn update_derived_metrics(&self, request_type: &LspRequestType) {
        let now = Instant::now();
        let one_minute_ago = now - Duration::from_secs(60);

        // Calculate request rate and percentiles from samples
        let samples = self.performance_samples.lock().await;
        let relevant_samples: Vec<&PerformanceSample> = samples
            .iter()
            .filter(|s| s.request_type == *request_type && s.timestamp > one_minute_ago)
            .collect();

        if !relevant_samples.is_empty() {
            // Calculate request rate (requests per second over last minute)
            let request_rate = relevant_samples.len() as f64 / 60.0;

            // Calculate percentiles
            let mut processing_times: Vec<Duration> = relevant_samples
                .iter()
                .map(|s| s.processing_time)
                .collect();
            processing_times.sort();

            let p95_index = ((processing_times.len() as f64) * 0.95) as usize;
            let p99_index = ((processing_times.len() as f64) * 0.99) as usize;

            let p95_time = processing_times.get(p95_index.min(processing_times.len() - 1))
                .cloned().unwrap_or(Duration::ZERO);
            let p99_time = processing_times.get(p99_index.min(processing_times.len() - 1))
                .cloned().unwrap_or(Duration::ZERO);

            // Update metrics
            let mut request_metrics = self.request_metrics.write().await;
            if let Some(metrics) = request_metrics.get_mut(request_type) {
                metrics.request_rate = request_rate;
                metrics.p95_processing_time = p95_time;
                metrics.p99_processing_time = p99_time;
            }
        }
    }

    /// Collect system resource metrics
    async fn collect_system_metrics() -> SystemMetrics {
        // Basic system metrics collection
        // In a real implementation, this would use system APIs or libraries like `sysinfo`
        SystemMetrics {
            memory_usage_bytes: Self::get_memory_usage().await,
            cpu_usage_percent: Self::get_cpu_usage().await,
            file_descriptor_count: Self::get_fd_count().await,
            thread_count: Self::get_thread_count().await,
            tcp_connections: Self::get_tcp_connections().await,
        }
    }

    /// Get current process memory usage
    async fn get_memory_usage() -> u64 {
        // Placeholder implementation
        // In practice, would use system APIs
        use std::fs;
        
        if let Ok(status) = fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if line.starts_with("VmRSS:") {
                    if let Some(kb_str) = line.split_whitespace().nth(1) {
                        if let Ok(kb) = kb_str.parse::<u64>() {
                            return kb * 1024; // Convert KB to bytes
                        }
                    }
                }
            }
        }
        
        0 // Default fallback
    }

    /// Get current CPU usage percentage
    async fn get_cpu_usage() -> f64 {
        // Placeholder implementation
        // In practice, would calculate from /proc/stat or use system libraries
        0.0
    }

    /// Get file descriptor count
    async fn get_fd_count() -> u64 {
        // Count files in /proc/self/fd
        if let Ok(entries) = std::fs::read_dir("/proc/self/fd") {
            entries.count() as u64
        } else {
            0
        }
    }

    /// Get thread count
    async fn get_thread_count() -> u64 {
        // Count threads in /proc/self/task
        if let Ok(entries) = std::fs::read_dir("/proc/self/task") {
            entries.count() as u64
        } else {
            0
        }
    }

    /// Get TCP connection count
    async fn get_tcp_connections() -> u64 {
        // Placeholder - would parse /proc/net/tcp or use netstat
        0
    }

    /// Get current metrics snapshot
    pub async fn get_metrics_snapshot(&self) -> MetricsSnapshot {
        let request_metrics = self.request_metrics.read().await.clone();
        let analysis_metrics = self.analysis_metrics.read().await.clone();
        let system_metrics = self.system_metrics.read().await.clone();

        MetricsSnapshot {
            timestamp: Instant::now(),
            request_metrics,
            analysis_metrics,
            system_metrics,
        }
    }

    /// Reset all metrics
    pub async fn reset_metrics(&self) {
        let mut request_metrics = self.request_metrics.write().await;
        request_metrics.clear();

        let mut analysis_metrics = self.analysis_metrics.write().await;
        *analysis_metrics = AnalysisMetrics::default();

        let mut samples = self.performance_samples.lock().await;
        samples.clear();

        tracing::info!("Reset all performance metrics");
    }

    /// Export metrics in JSON format
    pub async fn export_metrics(&self) -> serde_json::Value {
        let snapshot = self.get_metrics_snapshot().await;
        
        // Create a serializable version of the snapshot
        serde_json::json!({
            "timestamp": snapshot.timestamp.elapsed().as_millis(),
            "request_metrics": snapshot.request_metrics,
            "analysis_metrics": snapshot.analysis_metrics,
            "system_metrics": snapshot.system_metrics
        })
    }
}

impl Drop for MetricsCollector {
    fn drop(&mut self) {
        if let Some(handle) = self.monitor_task.take() {
            handle.abort();
        }
    }
}

/// Complete metrics snapshot for export/monitoring
#[derive(Debug, Clone)]
pub struct MetricsSnapshot {
    /// When the snapshot was taken
    pub timestamp: Instant,
    /// Request metrics by type
    pub request_metrics: HashMap<LspRequestType, RequestMetrics>,
    /// Analysis performance metrics
    pub analysis_metrics: AnalysisMetrics,
    /// System resource metrics
    pub system_metrics: SystemMetrics,
}

/// Request timer for automatic metrics recording
pub struct RequestTimer {
    start_time: Instant,
    request_type: LspRequestType,
    metrics_collector: Arc<MetricsCollector>,
}

impl RequestTimer {
    /// Start timing a request
    pub fn start(request_type: LspRequestType, metrics_collector: Arc<MetricsCollector>) -> Self {
        Self {
            start_time: Instant::now(),
            request_type,
            metrics_collector,
        }
    }

    /// Complete the request and record metrics
    pub async fn complete(self, success: bool) {
        let processing_time = self.start_time.elapsed();
        self.metrics_collector.record_request(self.request_type, processing_time, success).await;
    }

    /// Complete the request with automatic success detection
    pub async fn complete_with_result<T, E>(self, result: &Result<T, E>) {
        let success = result.is_ok();
        self.complete(success).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::sleep;

    #[tokio::test]
    async fn test_metrics_collection() {
        let mut collector = MetricsCollector::new();
        
        // Record some requests
        collector.record_request(
            LspRequestType::TextDocumentDidChange,
            Duration::from_millis(100),
            true
        ).await;
        
        collector.record_request(
            LspRequestType::TextDocumentDidChange,
            Duration::from_millis(150),
            true
        ).await;

        let snapshot = collector.get_metrics_snapshot().await;
        let change_metrics = snapshot.request_metrics.get(&LspRequestType::TextDocumentDidChange).unwrap();
        
        assert_eq!(change_metrics.total_requests, 2);
        assert_eq!(change_metrics.failed_requests, 0);
        assert_eq!(change_metrics.avg_processing_time, Duration::from_millis(125));
    }

    #[tokio::test]
    async fn test_analysis_metrics() {
        let collector = MetricsCollector::new();
        
        collector.record_analysis(true, Duration::from_millis(50), 5, 2).await;
        collector.record_analysis(false, Duration::from_millis(200), 10, 1).await;

        let snapshot = collector.get_metrics_snapshot().await;
        let analysis_metrics = &snapshot.analysis_metrics;
        
        assert_eq!(analysis_metrics.total_analyses, 2);
        assert_eq!(analysis_metrics.incremental_analyses, 1);
        assert_eq!(analysis_metrics.full_analyses, 1);
        assert_eq!(analysis_metrics.total_violations, 15);
        assert_eq!(analysis_metrics.avg_violations_per_analysis, 7.5);
    }

    #[tokio::test]
    async fn test_cache_metrics() {
        let collector = MetricsCollector::new();
        
        collector.record_cache_result(true).await;  // hit
        collector.record_cache_result(true).await;  // hit
        collector.record_cache_result(false).await; // miss

        let snapshot = collector.get_metrics_snapshot().await;
        let analysis_metrics = &snapshot.analysis_metrics;
        
        assert_eq!(analysis_metrics.cache_hits, 2);
        assert_eq!(analysis_metrics.cache_misses, 1);
    }

    #[tokio::test]
    async fn test_request_timer() {
        let collector = Arc::new(MetricsCollector::new());
        
        let timer = RequestTimer::start(LspRequestType::TextDocumentHover, collector.clone());
        sleep(Duration::from_millis(10)).await;
        timer.complete(true).await;

        let snapshot = collector.get_metrics_snapshot().await;
        let hover_metrics = snapshot.request_metrics.get(&LspRequestType::TextDocumentHover).unwrap();
        
        assert_eq!(hover_metrics.total_requests, 1);
        assert!(hover_metrics.avg_processing_time >= Duration::from_millis(10));
    }

    #[tokio::test]
    async fn test_metrics_reset() {
        let collector = MetricsCollector::new();
        
        collector.record_request(LspRequestType::Initialize, Duration::from_millis(100), true).await;
        collector.record_analysis(true, Duration::from_millis(50), 3, 1).await;

        let snapshot_before = collector.get_metrics_snapshot().await;
        assert!(!snapshot_before.request_metrics.is_empty());
        assert!(snapshot_before.analysis_metrics.total_analyses > 0);

        collector.reset_metrics().await;

        let snapshot_after = collector.get_metrics_snapshot().await;
        assert!(snapshot_after.request_metrics.is_empty());
        assert_eq!(snapshot_after.analysis_metrics.total_analyses, 0);
    }
}