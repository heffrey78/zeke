use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{error, warn};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheck {
    pub name: String,
    pub status: HealthStatus,
    pub message: Option<String>,
    pub last_check: DateTime<Utc>,
    pub response_time_ms: Option<u64>,
    pub error_count: u64,
    pub consecutive_failures: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthReport {
    pub overall_status: HealthStatus,
    pub timestamp: DateTime<Utc>,
    pub checks: HashMap<String, HealthCheck>,
    pub uptime_seconds: u64,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadinessReport {
    pub ready: bool,
    pub timestamp: DateTime<Utc>,
    pub dependencies: HashMap<String, bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusReport {
    pub health: HealthReport,
    pub readiness: ReadinessReport,
    pub metrics_enabled: bool,
    pub logging_level: String,
    pub correlation_context_active: bool,
}

#[derive(Debug, Clone)]
pub struct HealthConfig {
    pub check_interval: Duration,
    pub timeout: Duration,
    pub failure_threshold: u32,
    pub success_threshold: u32,
    pub circuit_breaker_enabled: bool,
    pub cache_duration: Duration,
}

impl Default for HealthConfig {
    fn default() -> Self {
        Self {
            check_interval: Duration::from_secs(30),
            timeout: Duration::from_secs(5),
            failure_threshold: 3,
            success_threshold: 2,
            circuit_breaker_enabled: true,
            cache_duration: Duration::from_secs(10),
        }
    }
}

#[async_trait::async_trait]
pub trait HealthChecker: Send + Sync {
    async fn check(&self) -> Result<HealthCheck>;
    fn name(&self) -> &str;
}

pub struct HealthService {
    checkers: HashMap<String, Box<dyn HealthChecker>>,
    cache: Arc<RwLock<HashMap<String, (HealthCheck, Instant)>>>,
    config: HealthConfig,
    start_time: Instant,
}

impl HealthService {
    pub fn new(config: HealthConfig) -> Self {
        Self {
            checkers: HashMap::new(),
            cache: Arc::new(RwLock::new(HashMap::new())),
            config,
            start_time: Instant::now(),
        }
    }

    pub fn register_checker(&mut self, checker: Box<dyn HealthChecker>) {
        let name = checker.name().to_string();
        self.checkers.insert(name, checker);
    }

    pub async fn health_check(&self) -> HealthReport {
        let mut checks = HashMap::new();
        let mut overall_healthy = true;
        let mut any_degraded = false;

        for (name, checker) in &self.checkers {
            let health_check = self.get_or_check_health(name, checker.as_ref()).await;
            
            match health_check.status {
                HealthStatus::Unhealthy => overall_healthy = false,
                HealthStatus::Degraded => any_degraded = true,
                HealthStatus::Healthy => {}
            }
            
            checks.insert(name.clone(), health_check);
        }

        let overall_status = if !overall_healthy {
            HealthStatus::Unhealthy
        } else if any_degraded {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        };

        HealthReport {
            overall_status,
            timestamp: Utc::now(),
            checks,
            uptime_seconds: self.start_time.elapsed().as_secs(),
            version: crate::VERSION.to_string(),
        }
    }

    pub async fn readiness_check(&self) -> ReadinessReport {
        let mut dependencies = HashMap::new();
        let mut all_ready = true;

        for (name, checker) in &self.checkers {
            let health_check = self.get_or_check_health(name, checker.as_ref()).await;
            let ready = health_check.status == HealthStatus::Healthy;
            dependencies.insert(name.clone(), ready);
            
            if !ready {
                all_ready = false;
            }
        }

        ReadinessReport {
            ready: all_ready,
            timestamp: Utc::now(),
            dependencies,
        }
    }

    pub async fn status_report(&self) -> StatusReport {
        let health = self.health_check().await;
        let readiness = self.readiness_check().await;
        
        StatusReport {
            health,
            readiness,
            metrics_enabled: true,
            logging_level: "INFO".to_string(),
            correlation_context_active: crate::logging::CorrelationContext::current().is_some(),
        }
    }

    async fn get_or_check_health(&self, name: &str, checker: &dyn HealthChecker) -> HealthCheck {
        {
            let cache = self.cache.read().await;
            if let Some((cached_check, cached_at)) = cache.get(name) {
                if cached_at.elapsed() < self.config.cache_duration {
                    return cached_check.clone();
                }
            }
        }

        let start = Instant::now();
        let health_check = match tokio::time::timeout(self.config.timeout, checker.check()).await {
            Ok(Ok(mut check)) => {
                check.response_time_ms = Some(start.elapsed().as_millis() as u64);
                check
            }
            Ok(Err(e)) => {
                warn!("Health check '{}' failed: {}", name, e);
                HealthCheck {
                    name: name.to_string(),
                    status: HealthStatus::Unhealthy,
                    message: Some(format!("Check failed: {}", e)),
                    last_check: Utc::now(),
                    response_time_ms: Some(start.elapsed().as_millis() as u64),
                    error_count: 1,
                    consecutive_failures: 1,
                }
            }
            Err(_) => {
                error!("Health check '{}' timed out after {:?}", name, self.config.timeout);
                HealthCheck {
                    name: name.to_string(),
                    status: HealthStatus::Unhealthy,
                    message: Some("Check timed out".to_string()),
                    last_check: Utc::now(),
                    response_time_ms: Some(self.config.timeout.as_millis() as u64),
                    error_count: 1,
                    consecutive_failures: 1,
                }
            }
        };

        {
            let mut cache = self.cache.write().await;
            cache.insert(name.to_string(), (health_check.clone(), Instant::now()));
        }

        health_check
    }
}

pub struct BasicHealthChecker {
    name: String,
}

impl BasicHealthChecker {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
        }
    }
}

#[async_trait::async_trait]
impl HealthChecker for BasicHealthChecker {
    async fn check(&self) -> Result<HealthCheck> {
        let start = Instant::now();
        
        // Basic service health check - minimal overhead
        // In practice, this might check:
        // - Service startup completion
        // - Essential service state
        // - Memory/resource availability
        
        let response_time = start.elapsed().as_millis() as u64;
        
        Ok(HealthCheck {
            name: self.name.clone(),
            status: HealthStatus::Healthy,
            message: Some("Service operational".to_string()),
            last_check: Utc::now(),
            response_time_ms: Some(response_time),
            error_count: 0,
            consecutive_failures: 0,
        })
    }

    fn name(&self) -> &str {
        &self.name
    }
}

pub struct DatabaseHealthChecker {
    name: String,
}

impl DatabaseHealthChecker {
    pub fn new() -> Self {
        Self {
            name: "database".to_string(),
        }
    }
}

impl Default for DatabaseHealthChecker {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl HealthChecker for DatabaseHealthChecker {
    async fn check(&self) -> Result<HealthCheck> {
        let start = Instant::now();
        
        // Simulate database connectivity check
        // In a real implementation, this would test actual database connectivity:
        // - Connection pool health
        // - Simple query execution (e.g., SELECT 1)
        // - Connection timeout verification
        tokio::time::sleep(Duration::from_millis(1)).await;
        
        let response_time = start.elapsed().as_millis() as u64;
        
        Ok(HealthCheck {
            name: self.name.clone(),
            status: HealthStatus::Healthy,
            message: Some("Database connection healthy".to_string()),
            last_check: Utc::now(),
            response_time_ms: Some(response_time),
            error_count: 0,
            consecutive_failures: 0,
        })
    }

    fn name(&self) -> &str {
        &self.name
    }
}

pub struct MetricsHealthChecker {
    name: String,
}

impl MetricsHealthChecker {
    pub fn new() -> Self {
        Self {
            name: "metrics".to_string(),
        }
    }
}

impl Default for MetricsHealthChecker {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl HealthChecker for MetricsHealthChecker {
    async fn check(&self) -> Result<HealthCheck> {
        let start = Instant::now();
        
        let registry = crate::metrics::MetricsRegistry::global();
        let metrics_count = registry.get_metrics().await.len();
        
        let response_time = start.elapsed().as_millis() as u64;
        
        let status = if metrics_count > 0 {
            HealthStatus::Healthy
        } else {
            HealthStatus::Degraded
        };

        Ok(HealthCheck {
            name: self.name.clone(),
            status,
            message: Some(format!("Metrics registry contains {} metrics", metrics_count)),
            last_check: Utc::now(),
            response_time_ms: Some(response_time),
            error_count: 0,
            consecutive_failures: 0,
        })
    }

    fn name(&self) -> &str {
        &self.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::{sleep, Duration};

    #[tokio::test]
    async fn test_basic_health_checker() {
        let checker = BasicHealthChecker::new("test");
        let result = checker.check().await.unwrap();
        
        assert_eq!(result.name, "test");
        assert_eq!(result.status, HealthStatus::Healthy);
        assert!(result.message.is_some());
    }

    #[tokio::test]
    async fn test_health_service_single_checker() {
        let config = HealthConfig::default();
        let mut service = HealthService::new(config);
        
        service.register_checker(Box::new(BasicHealthChecker::new("basic")));
        
        let report = service.health_check().await;
        assert_eq!(report.overall_status, HealthStatus::Healthy);
        assert_eq!(report.checks.len(), 1);
        assert!(report.checks.contains_key("basic"));
    }

    #[tokio::test]
    async fn test_readiness_check() {
        let config = HealthConfig::default();
        let mut service = HealthService::new(config);
        
        service.register_checker(Box::new(BasicHealthChecker::new("basic")));
        service.register_checker(Box::new(DatabaseHealthChecker::new()));
        
        let readiness = service.readiness_check().await;
        assert!(readiness.ready);
        assert_eq!(readiness.dependencies.len(), 2);
    }

    #[tokio::test]
    async fn test_status_report() {
        let config = HealthConfig::default();
        let mut service = HealthService::new(config);
        
        service.register_checker(Box::new(MetricsHealthChecker::new()));
        
        let status = service.status_report().await;
        assert!(status.metrics_enabled);
        assert_eq!(status.logging_level, "INFO");
    }

    #[tokio::test]
    async fn test_health_cache() {
        let mut config = HealthConfig::default();
        config.cache_duration = Duration::from_millis(100);
        let mut service = HealthService::new(config);
        
        service.register_checker(Box::new(BasicHealthChecker::new("cached")));
        
        let report1 = service.health_check().await;
        let report2 = service.health_check().await;
        
        let check1 = &report1.checks["cached"];
        let check2 = &report2.checks["cached"];
        
        assert_eq!(check1.last_check, check2.last_check);
        
        sleep(Duration::from_millis(150)).await;
        
        let report3 = service.health_check().await;
        let check3 = &report3.checks["cached"];
        
        assert!(check3.last_check > check1.last_check);
    }

    struct FailingHealthChecker {
        name: String,
        should_fail: bool,
    }

    impl FailingHealthChecker {
        fn new(name: impl Into<String>, should_fail: bool) -> Self {
            Self {
                name: name.into(),
                should_fail,
            }
        }
    }

    #[async_trait::async_trait]
    impl HealthChecker for FailingHealthChecker {
        async fn check(&self) -> Result<HealthCheck> {
            if self.should_fail {
                anyhow::bail!("Simulated failure");
            }
            
            Ok(HealthCheck {
                name: self.name.clone(),
                status: HealthStatus::Healthy,
                message: Some("OK".to_string()),
                last_check: Utc::now(),
                response_time_ms: Some(1),
                error_count: 0,
                consecutive_failures: 0,
            })
        }

        fn name(&self) -> &str {
            &self.name
        }
    }

    #[tokio::test]
    async fn test_failing_health_check() {
        let config = HealthConfig::default();
        let mut service = HealthService::new(config);
        
        service.register_checker(Box::new(BasicHealthChecker::new("healthy")));
        service.register_checker(Box::new(FailingHealthChecker::new("failing", true)));
        
        let report = service.health_check().await;
        assert_eq!(report.overall_status, HealthStatus::Unhealthy);
        
        let failing_check = &report.checks["failing"];
        assert_eq!(failing_check.status, HealthStatus::Unhealthy);
        assert!(failing_check.message.as_ref().unwrap().contains("failed"));
    }

    #[tokio::test]
    async fn test_degraded_status() {
        struct DegradedHealthChecker {
            name: String,
        }

        impl DegradedHealthChecker {
            fn new(name: impl Into<String>) -> Self {
                Self { name: name.into() }
            }
        }

        #[async_trait::async_trait]
        impl HealthChecker for DegradedHealthChecker {
            async fn check(&self) -> Result<HealthCheck> {
                Ok(HealthCheck {
                    name: self.name.clone(),
                    status: HealthStatus::Degraded,
                    message: Some("Performance degraded".to_string()),
                    last_check: Utc::now(),
                    response_time_ms: Some(100),
                    error_count: 0,
                    consecutive_failures: 0,
                })
            }

            fn name(&self) -> &str {
                &self.name
            }
        }

        let config = HealthConfig::default();
        let mut service = HealthService::new(config);
        
        service.register_checker(Box::new(BasicHealthChecker::new("healthy")));
        service.register_checker(Box::new(DegradedHealthChecker::new("degraded")));
        
        let report = service.health_check().await;
        assert_eq!(report.overall_status, HealthStatus::Degraded);
    }
}