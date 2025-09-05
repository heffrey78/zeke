//! # Metrics Collection and Aggregation Infrastructure
//!
//! This module provides Prometheus-compatible metrics collection with type-safe
//! registry, standard metrics for latency/throughput/errors, and performance monitoring.

use crate::logging::CorrelationContext;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Metrics registry with thread-safe access and type safety
#[derive(Clone)]
pub struct MetricsRegistry {
    inner: Arc<RwLock<MetricsRegistryInner>>,
    exporter: Arc<Mutex<Option<MetricsExporter>>>,
}

struct MetricsRegistryInner {
    counters: HashMap<String, Arc<Mutex<Counter>>>,
    gauges: HashMap<String, Arc<Mutex<Gauge>>>,
    histograms: HashMap<String, Arc<Mutex<Histogram>>>,
    labels: HashMap<String, HashMap<String, String>>,
}

impl MetricsRegistry {
    /// Create a new metrics registry
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(MetricsRegistryInner {
                counters: HashMap::new(),
                gauges: HashMap::new(),
                histograms: HashMap::new(),
                labels: HashMap::new(),
            })),
            exporter: Arc::new(Mutex::new(None)),
        }
    }

    /// Register a counter metric
    pub fn counter(&self, name: impl Into<String>) -> CounterHandle {
        let name = name.into();
        let mut registry = self.inner.write().unwrap();
        
        let counter = registry.counters.entry(name.clone())
            .or_insert_with(|| Arc::new(Mutex::new(Counter::new(name.clone()))))
            .clone();

        CounterHandle { counter }
    }

    /// Register a gauge metric
    pub fn gauge(&self, name: impl Into<String>) -> GaugeHandle {
        let name = name.into();
        let mut registry = self.inner.write().unwrap();
        
        let gauge = registry.gauges.entry(name.clone())
            .or_insert_with(|| Arc::new(Mutex::new(Gauge::new(name.clone()))))
            .clone();

        GaugeHandle { gauge }
    }

    /// Register a histogram metric
    pub fn histogram(&self, name: impl Into<String>) -> HistogramHandle {
        self.histogram_with_buckets(name, default_latency_buckets())
    }

    /// Register a histogram with custom buckets
    pub fn histogram_with_buckets(&self, name: impl Into<String>, buckets: Vec<f64>) -> HistogramHandle {
        let name = name.into();
        let mut registry = self.inner.write().unwrap();
        
        let histogram = registry.histograms.entry(name.clone())
            .or_insert_with(|| Arc::new(Mutex::new(Histogram::new(name.clone(), buckets))))
            .clone();

        HistogramHandle { histogram }
    }

    /// Get the global metrics registry instance
    pub fn global() -> &'static MetricsRegistry {
        global_registry()
    }

    /// Set global labels for all metrics
    pub fn set_global_labels(&self, labels: HashMap<String, String>) {
        let mut registry = self.inner.write().unwrap();
        registry.labels.insert("_global".to_string(), labels);
    }

    /// Get all metrics as a map
    pub async fn get_metrics(&self) -> HashMap<String, serde_json::Value> {
        let registry = self.inner.read().unwrap();
        let mut metrics = HashMap::new();

        // Add counters
        for (name, counter) in &registry.counters {
            let counter = counter.lock().unwrap();
            metrics.insert(
                name.clone(),
                serde_json::json!({
                    "type": "counter",
                    "value": counter.value,
                    "last_correlation_id": counter.last_correlation_id
                })
            );
        }

        // Add gauges
        for (name, gauge) in &registry.gauges {
            let gauge = gauge.lock().unwrap();
            metrics.insert(
                name.clone(),
                serde_json::json!({
                    "type": "gauge", 
                    "value": gauge.value,
                    "last_correlation_id": gauge.last_correlation_id
                })
            );
        }

        // Add histograms
        for (name, histogram) in &registry.histograms {
            let histogram = histogram.lock().unwrap();
            let summary = histogram.get_summary();
            metrics.insert(
                name.clone(),
                serde_json::json!({
                    "type": "histogram",
                    "count": summary.count,
                    "sum": summary.sum,
                    "buckets": summary.buckets,
                    "bucket_counts": summary.bucket_counts,
                    "last_correlation_id": histogram.last_correlation_id
                })
            );
        }

        metrics
    }

    /// Export metrics in Prometheus format
    pub fn export_prometheus(&self) -> String {
        let registry = self.inner.read().unwrap();
        let mut output = String::new();
        
        // Export counters
        for counter in registry.counters.values() {
            let counter = counter.lock().unwrap();
            output.push_str(&counter.prometheus_format());
            output.push('\n');
        }
        
        // Export gauges
        for gauge in registry.gauges.values() {
            let gauge = gauge.lock().unwrap();
            output.push_str(&gauge.prometheus_format());
            output.push('\n');
        }
        
        // Export histograms
        for histogram in registry.histograms.values() {
            let histogram = histogram.lock().unwrap();
            output.push_str(&histogram.prometheus_format());
            output.push('\n');
        }
        
        output
    }

    /// Get metrics summary for monitoring
    pub fn get_summary(&self) -> MetricsSummary {
        let registry = self.inner.read().unwrap();
        
        MetricsSummary {
            total_counters: registry.counters.len(),
            total_gauges: registry.gauges.len(),
            total_histograms: registry.histograms.len(),
            timestamp: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs(),
        }
    }

    /// Set up periodic metrics export
    pub fn setup_exporter(&self, config: ExporterConfig) -> Result<(), MetricsError> {
        let exporter = MetricsExporter::new(config, self.clone());
        let mut exporter_guard = self.exporter.lock().unwrap();
        *exporter_guard = Some(exporter);
        Ok(())
    }
}

impl Default for MetricsRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Handle for counter metrics with correlation ID support
#[derive(Clone)]
pub struct CounterHandle {
    counter: Arc<Mutex<Counter>>,
}

impl CounterHandle {
    /// Increment counter by 1
    pub fn inc(&self) {
        self.inc_by(1.0);
    }

    /// Increment counter by specific value
    pub fn inc_by(&self, value: f64) {
        let mut counter = self.counter.lock().unwrap();
        counter.value += value;
        counter.record_correlation_id();
    }

    /// Get current value
    pub fn get(&self) -> f64 {
        self.counter.lock().unwrap().value
    }
}

/// Handle for gauge metrics
#[derive(Clone)]
pub struct GaugeHandle {
    gauge: Arc<Mutex<Gauge>>,
}

impl GaugeHandle {
    /// Set gauge value
    pub fn set(&self, value: f64) {
        let mut gauge = self.gauge.lock().unwrap();
        gauge.value = value;
        gauge.record_correlation_id();
    }

    /// Increment gauge
    pub fn inc(&self) {
        self.inc_by(1.0);
    }

    /// Increment gauge by specific value
    pub fn inc_by(&self, value: f64) {
        let mut gauge = self.gauge.lock().unwrap();
        gauge.value += value;
        gauge.record_correlation_id();
    }

    /// Decrement gauge
    pub fn dec(&self) {
        self.dec_by(1.0);
    }

    /// Decrement gauge by specific value
    pub fn dec_by(&self, value: f64) {
        let mut gauge = self.gauge.lock().unwrap();
        gauge.value -= value;
        gauge.record_correlation_id();
    }

    /// Get current value
    pub fn get(&self) -> f64 {
        self.gauge.lock().unwrap().value
    }
}

/// Handle for histogram metrics
#[derive(Clone)]
pub struct HistogramHandle {
    histogram: Arc<Mutex<Histogram>>,
}

impl HistogramHandle {
    /// Observe a value
    pub fn observe(&self, value: f64) {
        let mut histogram = self.histogram.lock().unwrap();
        histogram.observe(value);
        histogram.record_correlation_id();
    }

    /// Time a closure and observe the duration
    pub fn time<F, R>(&self, f: F) -> R 
    where
        F: FnOnce() -> R,
    {
        let start = Instant::now();
        let result = f();
        let duration = start.elapsed();
        self.observe(duration.as_secs_f64());
        result
    }

    /// Time an async closure and observe the duration
    pub async fn time_async<F, R>(&self, f: F) -> R 
    where
        F: std::future::Future<Output = R>,
    {
        let start = Instant::now();
        let result = f.await;
        let duration = start.elapsed();
        self.observe(duration.as_secs_f64());
        result
    }

    /// Get histogram summary
    pub fn get_summary(&self) -> HistogramSummary {
        self.histogram.lock().unwrap().get_summary()
    }
}

/// Counter metric implementation
struct Counter {
    name: String,
    value: f64,
    last_correlation_id: Option<String>,
}

impl Counter {
    fn new(name: String) -> Self {
        Self {
            name,
            value: 0.0,
            last_correlation_id: None,
        }
    }

    fn record_correlation_id(&mut self) {
        if let Some(id) = CorrelationContext::get() {
            self.last_correlation_id = Some(id.as_string());
        }
    }

    fn prometheus_format(&self) -> String {
        format!("# TYPE {} counter\n{} {}", self.name, self.name, self.value)
    }
}

/// Gauge metric implementation
struct Gauge {
    name: String,
    value: f64,
    last_correlation_id: Option<String>,
}

impl Gauge {
    fn new(name: String) -> Self {
        Self {
            name,
            value: 0.0,
            last_correlation_id: None,
        }
    }

    fn record_correlation_id(&mut self) {
        if let Some(id) = CorrelationContext::get() {
            self.last_correlation_id = Some(id.as_string());
        }
    }

    fn prometheus_format(&self) -> String {
        format!("# TYPE {} gauge\n{} {}", self.name, self.name, self.value)
    }
}

/// Histogram metric implementation
struct Histogram {
    name: String,
    buckets: Vec<f64>,
    bucket_counts: Vec<u64>,
    count: u64,
    sum: f64,
    last_correlation_id: Option<String>,
}

impl Histogram {
    fn new(name: String, buckets: Vec<f64>) -> Self {
        let bucket_counts = vec![0; buckets.len()];
        Self {
            name,
            buckets,
            bucket_counts,
            count: 0,
            sum: 0.0,
            last_correlation_id: None,
        }
    }

    fn observe(&mut self, value: f64) {
        self.count += 1;
        self.sum += value;
        
        for (i, &bucket) in self.buckets.iter().enumerate() {
            if value <= bucket {
                self.bucket_counts[i] += 1;
            }
        }
    }

    fn record_correlation_id(&mut self) {
        if let Some(id) = CorrelationContext::get() {
            self.last_correlation_id = Some(id.as_string());
        }
    }

    fn get_summary(&self) -> HistogramSummary {
        HistogramSummary {
            count: self.count,
            sum: self.sum,
            buckets: self.buckets.clone(),
            bucket_counts: self.bucket_counts.clone(),
        }
    }

    fn prometheus_format(&self) -> String {
        let mut output = String::new();
        output.push_str(&format!("# TYPE {} histogram\n", self.name));
        
        // Bucket counts
        for (i, &bucket) in self.buckets.iter().enumerate() {
            output.push_str(&format!("{}_bucket{{le=\"{}\"}} {}\n", 
                self.name, bucket, self.bucket_counts[i]));
        }
        
        // +Inf bucket
        output.push_str(&format!("{}_bucket{{le=\"+Inf\"}} {}\n", self.name, self.count));
        
        // Count and sum
        output.push_str(&format!("{}_count {}\n", self.name, self.count));
        output.push_str(&format!("{}_sum {}", self.name, self.sum));
        
        output
    }
}

/// Standard metrics for system monitoring
pub struct StandardMetrics {
    pub request_duration: HistogramHandle,
    pub request_count: CounterHandle,
    pub error_count: CounterHandle,
    pub active_requests: GaugeHandle,
    pub memory_usage: GaugeHandle,
    pub cpu_usage: GaugeHandle,
}

impl StandardMetrics {
    pub fn new(registry: &MetricsRegistry) -> Self {
        Self {
            request_duration: registry.histogram("zeke_request_duration_seconds"),
            request_count: registry.counter("zeke_requests_total"),
            error_count: registry.counter("zeke_errors_total"),
            active_requests: registry.gauge("zeke_active_requests"),
            memory_usage: registry.gauge("zeke_memory_usage_bytes"),
            cpu_usage: registry.gauge("zeke_cpu_usage_percent"),
        }
    }
}

/// Exporter configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExporterConfig {
    pub interval: Duration,
    pub endpoint: Option<String>,
    pub format: ExportFormat,
    pub enabled: bool,
}

impl Default for ExporterConfig {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(60),
            endpoint: None,
            format: ExportFormat::Prometheus,
            enabled: true,
        }
    }
}

/// Export formats supported
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExportFormat {
    Prometheus,
    Json,
    InfluxDB,
}

/// Metrics exporter for periodic export
struct MetricsExporter {
    _config: ExporterConfig,
    _registry: MetricsRegistry,
    _handle: tokio::task::JoinHandle<()>,
}

impl MetricsExporter {
    fn new(config: ExporterConfig, registry: MetricsRegistry) -> Self {
        let config_clone = config.clone();
        let registry_clone = registry.clone();
        
        let handle = tokio::spawn(async move {
            if !config_clone.enabled {
                return;
            }
            
            let mut interval = tokio::time::interval(config_clone.interval);
            
            loop {
                interval.tick().await;
                
                match config_clone.format {
                    ExportFormat::Prometheus => {
                        let metrics = registry_clone.export_prometheus();
                        tracing::debug!("Exported metrics:\n{}", metrics);
                    }
                    ExportFormat::Json => {
                        let summary = registry_clone.get_summary();
                        if let Ok(json) = serde_json::to_string(&summary) {
                            tracing::debug!("Exported metrics: {}", json);
                        }
                    }
                    ExportFormat::InfluxDB => {
                        // TODO: Implement InfluxDB export
                        tracing::warn!("InfluxDB export not yet implemented");
                    }
                }
            }
        });
        
        Self {
            _config: config,
            _registry: registry,
            _handle: handle,
        }
    }
}

/// Summary data structures
#[derive(Debug, Serialize, Deserialize)]
pub struct MetricsSummary {
    pub total_counters: usize,
    pub total_gauges: usize,
    pub total_histograms: usize,
    pub timestamp: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HistogramSummary {
    pub count: u64,
    pub sum: f64,
    pub buckets: Vec<f64>,
    pub bucket_counts: Vec<u64>,
}

/// Default latency buckets (in seconds)
pub fn default_latency_buckets() -> Vec<f64> {
    vec![
        0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0
    ]
}

/// Metrics errors
#[derive(Debug, thiserror::Error)]
pub enum MetricsError {
    #[error("Registry error: {0}")]
    RegistryError(String),
    #[error("Export error: {0}")]
    ExportError(String),
    #[error("Configuration error: {0}")]
    ConfigError(String),
}

/// Global metrics registry instance
static GLOBAL_REGISTRY: std::sync::OnceLock<MetricsRegistry> = std::sync::OnceLock::new();

/// Get the global metrics registry
pub fn global_registry() -> &'static MetricsRegistry {
    GLOBAL_REGISTRY.get_or_init(MetricsRegistry::new)
}

/// Initialize global metrics with standard metrics
pub fn init_global_metrics() -> StandardMetrics {
    let registry = global_registry();
    
    // Set global labels
    let mut labels = HashMap::new();
    labels.insert("service".to_string(), "zeke".to_string());
    labels.insert("version".to_string(), crate::VERSION.to_string());
    registry.set_global_labels(labels);
    
    StandardMetrics::new(registry)
}

/// Macro for timing operations with metrics
#[macro_export]
macro_rules! time_operation {
    ($histogram:expr, $operation:expr) => {{
        let start = std::time::Instant::now();
        let result = $operation;
        let duration = start.elapsed();
        $histogram.observe(duration.as_secs_f64());
        result
    }};
}

/// Macro for timing async operations with metrics
#[macro_export]
macro_rules! time_operation_async {
    ($histogram:expr, $operation:expr) => {{
        let start = std::time::Instant::now();
        let result = $operation.await;
        let duration = start.elapsed();
        $histogram.observe(duration.as_secs_f64());
        result
    }};
}

// Include comprehensive tests
#[cfg(test)]
#[path = "metrics_tests.rs"]
mod metrics_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metrics_registry_creation() {
        let registry = MetricsRegistry::new();
        let summary = registry.get_summary();
        assert_eq!(summary.total_counters, 0);
        assert_eq!(summary.total_gauges, 0);
        assert_eq!(summary.total_histograms, 0);
    }

    #[test]
    fn test_counter_operations() {
        let registry = MetricsRegistry::new();
        let counter = registry.counter("test_counter");
        
        assert_eq!(counter.get(), 0.0);
        counter.inc();
        assert_eq!(counter.get(), 1.0);
        counter.inc_by(5.0);
        assert_eq!(counter.get(), 6.0);
    }

    #[test]
    fn test_gauge_operations() {
        let registry = MetricsRegistry::new();
        let gauge = registry.gauge("test_gauge");
        
        assert_eq!(gauge.get(), 0.0);
        gauge.set(10.0);
        assert_eq!(gauge.get(), 10.0);
        gauge.inc_by(5.0);
        assert_eq!(gauge.get(), 15.0);
        gauge.dec_by(3.0);
        assert_eq!(gauge.get(), 12.0);
    }

    #[test]
    fn test_histogram_operations() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("test_histogram");
        
        histogram.observe(0.5);
        histogram.observe(1.5);
        histogram.observe(2.5);
        
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 3);
        assert_eq!(summary.sum, 4.5);
    }

    #[test]
    fn test_histogram_timing() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("test_timing");
        
        let result = histogram.time(|| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            "result"
        });
        
        assert_eq!(result, "result");
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 1);
        assert!(summary.sum > 0.0);
    }

    #[tokio::test]
    async fn test_histogram_async_timing() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("test_async_timing");
        
        let result = histogram.time_async(async {
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
            "async_result"
        }).await;
        
        assert_eq!(result, "async_result");
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 1);
        assert!(summary.sum > 0.0);
    }

    #[test]
    fn test_prometheus_export() {
        let registry = MetricsRegistry::new();
        let counter = registry.counter("test_counter");
        let gauge = registry.gauge("test_gauge");
        let histogram = registry.histogram("test_histogram");
        
        counter.inc_by(5.0);
        gauge.set(10.0);
        histogram.observe(1.5);
        
        let export = registry.export_prometheus();
        assert!(export.contains("test_counter 5"));
        assert!(export.contains("test_gauge 10"));
        assert!(export.contains("test_histogram_count 1"));
        assert!(export.contains("test_histogram_sum 1.5"));
    }

    #[test]
    fn test_standard_metrics() {
        let registry = MetricsRegistry::new();
        let metrics = StandardMetrics::new(&registry);
        
        metrics.request_count.inc();
        metrics.request_duration.observe(0.5);
        metrics.active_requests.set(10.0);
        
        assert_eq!(metrics.request_count.get(), 1.0);
        assert_eq!(metrics.active_requests.get(), 10.0);
        
        let duration_summary = metrics.request_duration.get_summary();
        assert_eq!(duration_summary.count, 1);
        assert_eq!(duration_summary.sum, 0.5);
    }

    #[test]
    fn test_global_registry() {
        let registry1 = global_registry();
        let registry2 = global_registry();
        
        // Should be the same instance
        assert!(std::ptr::eq(registry1, registry2));
    }

    #[test]
    fn test_exporter_config() {
        let config = ExporterConfig::default();
        assert_eq!(config.interval, Duration::from_secs(60));
        assert!(config.enabled);
        assert!(matches!(config.format, ExportFormat::Prometheus));
    }
}