//! Load balancing and graceful degradation system
//!
//! This module implements adaptive load management to ensure the LSP server
//! remains responsive under high load conditions.

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{RwLock, Semaphore};
use tracing::{debug, info, warn, error};

use crate::metrics::MetricsCollector;

/// Load management strategies
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadLevel {
    /// Normal operation - all features enabled
    Normal,
    /// Moderate load - reduce non-critical operations
    Moderate,
    /// High load - disable expensive features
    High,
    /// Critical load - minimal operations only
    Critical,
}

/// Load balancer configuration
#[derive(Debug, Clone)]
pub struct LoadBalancerConfig {
    /// Average response time threshold for moderate load (ms)
    pub moderate_threshold_ms: u64,
    /// Average response time threshold for high load (ms)
    pub high_threshold_ms: u64,
    /// Average response time threshold for critical load (ms)
    pub critical_threshold_ms: u64,
    /// Memory usage threshold for load detection (bytes)
    pub memory_threshold_bytes: u64,
    /// CPU usage threshold for load detection (percentage)
    pub cpu_threshold_percent: f64,
    /// How often to check load conditions
    pub check_interval: Duration,
    /// Maximum concurrent analysis operations
    pub max_concurrent_analysis: usize,
    /// Maximum pending analysis queue size
    pub max_analysis_queue_size: usize,
}

impl Default for LoadBalancerConfig {
    fn default() -> Self {
        Self {
            moderate_threshold_ms: 200,
            high_threshold_ms: 500,
            critical_threshold_ms: 1000,
            memory_threshold_bytes: 500 * 1024 * 1024, // 500MB
            cpu_threshold_percent: 80.0,
            check_interval: Duration::from_secs(5),
            max_concurrent_analysis: 4,
            max_analysis_queue_size: 50,
        }
    }
}

/// Adaptive strategies for different load conditions
#[derive(Debug, Clone)]
pub struct LoadStrategy {
    /// Whether to perform incremental analysis
    pub enable_incremental_analysis: bool,
    /// Whether to use caching aggressively
    pub enable_caching: bool,
    /// Whether to perform background analysis
    pub enable_background_analysis: bool,
    /// Whether to provide hover information
    pub enable_hover: bool,
    /// Whether to provide code actions
    pub enable_code_actions: bool,
    /// Analysis timeout duration
    pub analysis_timeout: Duration,
    /// Maximum violations to report per document
    pub max_violations_per_doc: usize,
    /// Debounce delay multiplier
    pub debounce_multiplier: f64,
}

impl LoadStrategy {
    /// Strategy for normal load conditions
    pub fn normal() -> Self {
        Self {
            enable_incremental_analysis: true,
            enable_caching: true,
            enable_background_analysis: true,
            enable_hover: true,
            enable_code_actions: true,
            analysis_timeout: Duration::from_secs(10),
            max_violations_per_doc: 100,
            debounce_multiplier: 1.0,
        }
    }

    /// Strategy for moderate load conditions
    pub fn moderate() -> Self {
        Self {
            enable_incremental_analysis: true,
            enable_caching: true,
            enable_background_analysis: true,
            enable_hover: true,
            enable_code_actions: false, // Disable expensive code actions
            analysis_timeout: Duration::from_secs(5),
            max_violations_per_doc: 50,
            debounce_multiplier: 1.5,
        }
    }

    /// Strategy for high load conditions
    pub fn high() -> Self {
        Self {
            enable_incremental_analysis: true,
            enable_caching: true,
            enable_background_analysis: false, // Disable background processing
            enable_hover: false, // Disable hover for performance
            enable_code_actions: false,
            analysis_timeout: Duration::from_secs(3),
            max_violations_per_doc: 20,
            debounce_multiplier: 2.0,
        }
    }

    /// Strategy for critical load conditions
    pub fn critical() -> Self {
        Self {
            enable_incremental_analysis: false, // Fall back to simple analysis
            enable_caching: true, // Keep caching for performance
            enable_background_analysis: false,
            enable_hover: false,
            enable_code_actions: false,
            analysis_timeout: Duration::from_secs(1),
            max_violations_per_doc: 5,
            debounce_multiplier: 3.0,
        }
    }
}

/// Load balancer for graceful degradation
pub struct LoadBalancer {
    /// Configuration
    config: LoadBalancerConfig,
    /// Current load level
    current_load: Arc<RwLock<LoadLevel>>,
    /// Current strategy
    current_strategy: Arc<RwLock<LoadStrategy>>,
    /// Metrics collector for load detection
    metrics_collector: Arc<MetricsCollector>,
    /// Analysis semaphore to limit concurrent operations
    analysis_semaphore: Arc<Semaphore>,
    /// Last load check timestamp
    last_check: Arc<RwLock<Instant>>,
    /// Load monitoring task handle
    monitor_task: Option<tokio::task::JoinHandle<()>>,
}

impl LoadBalancer {
    /// Create a new load balancer
    pub fn new(config: LoadBalancerConfig, metrics_collector: Arc<MetricsCollector>) -> Self {
        let analysis_semaphore = Arc::new(Semaphore::new(config.max_concurrent_analysis));
        
        Self {
            config,
            current_load: Arc::new(RwLock::new(LoadLevel::Normal)),
            current_strategy: Arc::new(RwLock::new(LoadStrategy::normal())),
            metrics_collector,
            analysis_semaphore,
            last_check: Arc::new(RwLock::new(Instant::now())),
            monitor_task: None,
        }
    }

    /// Start load monitoring
    pub fn start_monitoring(&mut self) {
        let config = self.config.clone();
        let current_load = self.current_load.clone();
        let current_strategy = self.current_strategy.clone();
        let metrics_collector = self.metrics_collector.clone();
        let last_check = self.last_check.clone();

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(config.check_interval);
            
            loop {
                interval.tick().await;
                
                // Update last check time
                {
                    let mut check_time = last_check.write().await;
                    *check_time = Instant::now();
                }

                // Assess current load conditions
                match Self::assess_load(&config, &metrics_collector).await {
                    Ok(new_load) => {
                        let mut load = current_load.write().await;
                        if *load != new_load {
                            info!("Load level changed: {:?} -> {:?}", *load, new_load);
                            *load = new_load;
                            
                            // Update strategy
                            let new_strategy = match new_load {
                                LoadLevel::Normal => LoadStrategy::normal(),
                                LoadLevel::Moderate => LoadStrategy::moderate(),
                                LoadLevel::High => LoadStrategy::high(),
                                LoadLevel::Critical => LoadStrategy::critical(),
                            };
                            
                            let mut strategy = current_strategy.write().await;
                            *strategy = new_strategy;
                            
                            info!("Applied load management strategy for {:?} load", new_load);
                        }
                    }
                    Err(e) => {
                        error!("Failed to assess load conditions: {}", e);
                    }
                }
            }
        });

        self.monitor_task = Some(handle);
        info!("Started load monitoring with interval: {:?}", self.config.check_interval);
    }

    /// Assess current load conditions
    async fn assess_load(
        config: &LoadBalancerConfig,
        metrics_collector: &MetricsCollector,
    ) -> Result<LoadLevel, Box<dyn std::error::Error + Send + Sync>> {
        let snapshot = metrics_collector.get_metrics_snapshot().await;
        
        // Calculate overall average response time across all request types
        let mut total_requests = 0u64;
        let mut total_time_ms = 0u64;
        
        for metrics in snapshot.request_metrics.values() {
            total_requests += metrics.total_requests;
            total_time_ms += metrics.avg_processing_time.as_millis() as u64 * metrics.total_requests;
        }
        
        let avg_response_time_ms = if total_requests > 0 {
            total_time_ms / total_requests
        } else {
            0
        };

        // Check memory pressure
        let memory_pressure = snapshot.system_metrics.memory_usage_bytes > config.memory_threshold_bytes;
        
        // Check CPU pressure
        let cpu_pressure = snapshot.system_metrics.cpu_usage_percent > config.cpu_threshold_percent;
        
        // Check analysis queue depth
        let queue_pressure = snapshot.analysis_metrics.queue_depth > config.max_analysis_queue_size as u64;

        debug!(
            "Load assessment: avg_response={}ms, memory={}MB, cpu={:.1}%, queue_depth={}",
            avg_response_time_ms,
            snapshot.system_metrics.memory_usage_bytes / (1024 * 1024),
            snapshot.system_metrics.cpu_usage_percent,
            snapshot.analysis_metrics.queue_depth
        );

        // Determine load level based on multiple factors
        let load_level = if avg_response_time_ms >= config.critical_threshold_ms || memory_pressure || cpu_pressure || queue_pressure {
            LoadLevel::Critical
        } else if avg_response_time_ms >= config.high_threshold_ms {
            LoadLevel::High
        } else if avg_response_time_ms >= config.moderate_threshold_ms {
            LoadLevel::Moderate
        } else {
            LoadLevel::Normal
        };

        Ok(load_level)
    }

    /// Get current load level
    pub async fn current_load(&self) -> LoadLevel {
        *self.current_load.read().await
    }

    /// Get current load strategy
    pub async fn current_strategy(&self) -> LoadStrategy {
        self.current_strategy.read().await.clone()
    }

    /// Acquire analysis permit (blocks if at capacity)
    pub async fn acquire_analysis_permit(&self) -> Result<tokio::sync::SemaphorePermit<'_>, tokio::sync::AcquireError> {
        self.analysis_semaphore.acquire().await
    }

    /// Try to acquire analysis permit (non-blocking)
    pub fn try_acquire_analysis_permit(&self) -> Result<tokio::sync::SemaphorePermit<'_>, tokio::sync::TryAcquireError> {
        self.analysis_semaphore.try_acquire()
    }

    /// Check if feature should be enabled based on current load
    pub async fn should_enable_feature(&self, feature: LoadFeature) -> bool {
        let strategy = self.current_strategy.read().await;
        
        match feature {
            LoadFeature::IncrementalAnalysis => strategy.enable_incremental_analysis,
            LoadFeature::Caching => strategy.enable_caching,
            LoadFeature::BackgroundAnalysis => strategy.enable_background_analysis,
            LoadFeature::Hover => strategy.enable_hover,
            LoadFeature::CodeActions => strategy.enable_code_actions,
        }
    }

    /// Get adjusted debounce delay based on current load
    pub async fn adjusted_debounce_delay(&self, base_delay: Duration) -> Duration {
        let strategy = self.current_strategy.read().await;
        let adjusted_ms = (base_delay.as_millis() as f64 * strategy.debounce_multiplier) as u64;
        Duration::from_millis(adjusted_ms)
    }

    /// Get analysis timeout for current load conditions
    pub async fn analysis_timeout(&self) -> Duration {
        let strategy = self.current_strategy.read().await;
        strategy.analysis_timeout
    }

    /// Get maximum violations to report based on current load
    pub async fn max_violations_per_document(&self) -> usize {
        let strategy = self.current_strategy.read().await;
        strategy.max_violations_per_doc
    }

    /// Update load balancer configuration
    pub fn update_config(&mut self, config: LoadBalancerConfig) {
        self.config = config;
        info!("Updated load balancer configuration");
    }

    /// Get load statistics
    pub async fn load_stats(&self) -> LoadStats {
        let load = *self.current_load.read().await;
        let last_check = *self.last_check.read().await;
        let available_permits = self.analysis_semaphore.available_permits();
        
        LoadStats {
            current_load: load,
            last_check_elapsed: last_check.elapsed(),
            available_analysis_permits: available_permits,
            max_concurrent_analysis: self.config.max_concurrent_analysis,
        }
    }
}

impl Drop for LoadBalancer {
    fn drop(&mut self) {
        if let Some(handle) = self.monitor_task.take() {
            handle.abort();
        }
    }
}

/// Features that can be disabled under load
#[derive(Debug, Clone, Copy)]
pub enum LoadFeature {
    IncrementalAnalysis,
    Caching,
    BackgroundAnalysis,
    Hover,
    CodeActions,
}

/// Load statistics for monitoring
#[derive(Debug, Clone)]
pub struct LoadStats {
    /// Current load level
    pub current_load: LoadLevel,
    /// Time since last load check
    pub last_check_elapsed: Duration,
    /// Available analysis permits
    pub available_analysis_permits: usize,
    /// Maximum concurrent analysis operations
    pub max_concurrent_analysis: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::MetricsCollector;
    use std::time::Duration;
    use tokio::time::sleep;

    #[tokio::test]
    async fn test_load_balancer_creation() {
        let config = LoadBalancerConfig::default();
        let metrics = Arc::new(MetricsCollector::new());
        let balancer = LoadBalancer::new(config, metrics);
        
        assert_eq!(balancer.current_load().await, LoadLevel::Normal);
        assert!(balancer.should_enable_feature(LoadFeature::Hover).await);
    }

    #[tokio::test]
    async fn test_load_strategies() {
        let normal = LoadStrategy::normal();
        let critical = LoadStrategy::critical();
        
        assert!(normal.enable_hover);
        assert!(!critical.enable_hover);
        assert!(normal.max_violations_per_doc > critical.max_violations_per_doc);
        assert!(critical.debounce_multiplier > normal.debounce_multiplier);
    }

    #[tokio::test]
    async fn test_analysis_permits() {
        let config = LoadBalancerConfig {
            max_concurrent_analysis: 2,
            ..Default::default()
        };
        let metrics = Arc::new(MetricsCollector::new());
        let balancer = LoadBalancer::new(config, metrics);
        
        // Should be able to acquire up to max_concurrent_analysis permits
        let _permit1 = balancer.acquire_analysis_permit().await.unwrap();
        let _permit2 = balancer.acquire_analysis_permit().await.unwrap();
        
        // Third permit should fail with try_acquire
        assert!(balancer.try_acquire_analysis_permit().is_err());
    }

    #[tokio::test]
    async fn test_feature_enablement() {
        let config = LoadBalancerConfig::default();
        let metrics = Arc::new(MetricsCollector::new());
        let mut balancer = LoadBalancer::new(config, metrics);
        
        // Simulate high load by directly setting strategy
        {
            let mut strategy = balancer.current_strategy.write().await;
            *strategy = LoadStrategy::critical();
        }
        
        assert!(!balancer.should_enable_feature(LoadFeature::Hover).await);
        assert!(!balancer.should_enable_feature(LoadFeature::CodeActions).await);
        assert!(balancer.should_enable_feature(LoadFeature::Caching).await); // Still enabled in critical
    }

    #[tokio::test]
    async fn test_debounce_adjustment() {
        let config = LoadBalancerConfig::default();
        let metrics = Arc::new(MetricsCollector::new());
        let balancer = LoadBalancer::new(config, metrics);
        
        let base_delay = Duration::from_millis(100);
        
        // Normal load should not adjust delay
        let adjusted = balancer.adjusted_debounce_delay(base_delay).await;
        assert_eq!(adjusted, base_delay);
        
        // Simulate critical load
        {
            let mut strategy = balancer.current_strategy.write().await;
            *strategy = LoadStrategy::critical();
        }
        
        let adjusted = balancer.adjusted_debounce_delay(base_delay).await;
        assert!(adjusted > base_delay); // Should be increased
    }

    #[tokio::test]
    async fn test_load_stats() {
        let config = LoadBalancerConfig {
            max_concurrent_analysis: 3,
            ..Default::default()
        };
        let metrics = Arc::new(MetricsCollector::new());
        let balancer = LoadBalancer::new(config, metrics);
        
        let stats = balancer.load_stats().await;
        assert_eq!(stats.current_load, LoadLevel::Normal);
        assert_eq!(stats.available_analysis_permits, 3);
        assert_eq!(stats.max_concurrent_analysis, 3);
        assert!(stats.last_check_elapsed < Duration::from_secs(1));
    }
}