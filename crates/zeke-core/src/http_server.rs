use crate::health::{HealthService, HealthConfig, BasicHealthChecker, DatabaseHealthChecker, MetricsHealthChecker};
use crate::middleware::HttpCorrelationMiddleware;
use anyhow::Result;
use serde_json::json;
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::info;
use warp::{Filter, Reply, Rejection};

pub struct HttpServer {
    health_service: Arc<RwLock<HealthService>>,
    port: u16,
}

impl HttpServer {
    pub fn new(port: u16) -> Self {
        let health_config = HealthConfig::default();
        let mut health_service = HealthService::new(health_config);
        
        health_service.register_checker(Box::new(BasicHealthChecker::new("core")));
        health_service.register_checker(Box::new(DatabaseHealthChecker::new()));
        health_service.register_checker(Box::new(MetricsHealthChecker::new()));
        
        Self {
            health_service: Arc::new(RwLock::new(health_service)),
            port,
        }
    }

    pub async fn start(&self) -> Result<()> {
        info!("Starting HTTP server on port {}", self.port);
        
        let health_service = self.health_service.clone();
        let middleware = HttpCorrelationMiddleware::new();
        
        let health_route = warp::path("health")
            .and(warp::get())
            .and(with_health_service(health_service.clone()))
            .and(with_middleware(middleware.clone()))
            .and_then(health_handler);

        let ready_route = warp::path("ready")
            .and(warp::get())
            .and(with_health_service(health_service.clone()))
            .and(with_middleware(middleware.clone()))
            .and_then(ready_handler);

        let status_route = warp::path("status")
            .and(warp::get())
            .and(with_health_service(health_service.clone()))
            .and(with_middleware(middleware.clone()))
            .and_then(status_handler);

        let metrics_route = warp::path("metrics")
            .and(warp::get())
            .and(with_middleware(middleware.clone()))
            .and_then(metrics_handler);

        let routes = health_route
            .or(ready_route)
            .or(status_route)
            .or(metrics_route)
            .with(warp::cors().allow_any_origin());

        warp::serve(routes)
            .run(([0, 0, 0, 0], self.port))
            .await;

        Ok(())
    }
}

fn with_health_service(
    health_service: Arc<RwLock<HealthService>>,
) -> impl Filter<Extract = (Arc<RwLock<HealthService>>,), Error = Infallible> + Clone {
    warp::any().map(move || health_service.clone())
}

fn with_middleware(
    middleware: HttpCorrelationMiddleware,
) -> impl Filter<Extract = (HttpCorrelationMiddleware,), Error = Infallible> + Clone {
    warp::any().map(move || middleware.clone())
}

async fn health_handler(
    health_service: Arc<RwLock<HealthService>>,
    middleware: HttpCorrelationMiddleware,
) -> Result<impl Reply, Rejection> {
    let (report, _correlation_id) = middleware.execute(
        None, // No incoming correlation header for this example
        async move {
            let service = health_service.read().await;
            service.health_check().await
        }
    ).await;

    let status_code = match report.overall_status {
        crate::health::HealthStatus::Healthy => warp::http::StatusCode::OK,
        crate::health::HealthStatus::Degraded => warp::http::StatusCode::OK,
        crate::health::HealthStatus::Unhealthy => warp::http::StatusCode::SERVICE_UNAVAILABLE,
    };

    Ok(warp::reply::with_status(
        warp::reply::json(&report),
        status_code,
    ))
}

async fn ready_handler(
    health_service: Arc<RwLock<HealthService>>,
    middleware: HttpCorrelationMiddleware,
) -> Result<impl Reply, Rejection> {
    let (report, _correlation_id) = middleware.execute(
        None,
        async move {
            let service = health_service.read().await;
            service.readiness_check().await
        }
    ).await;

    let status_code = if report.ready {
        warp::http::StatusCode::OK
    } else {
        warp::http::StatusCode::SERVICE_UNAVAILABLE
    };

    Ok(warp::reply::with_status(
        warp::reply::json(&report),
        status_code,
    ))
}

async fn status_handler(
    health_service: Arc<RwLock<HealthService>>,
    middleware: HttpCorrelationMiddleware,
) -> Result<impl Reply, Rejection> {
    let (report, _correlation_id) = middleware.execute(
        None,
        async move {
            let service = health_service.read().await;
            service.status_report().await
        }
    ).await;

    Ok(warp::reply::json(&report))
}

async fn metrics_handler(
    middleware: HttpCorrelationMiddleware,
) -> Result<impl Reply, Rejection> {
    let (result, _correlation_id) = middleware.execute(
        None,
        async move {
            let registry = crate::metrics::MetricsRegistry::global();
            let metrics = registry.get_metrics().await;
            
            json!({
                "timestamp": chrono::Utc::now(),
                "metrics_count": metrics.len(),
                "metrics": metrics
            })
        }
    ).await;

    Ok(warp::reply::json(&result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_http_server_creation() {
        let server = HttpServer::new(8080);
        assert_eq!(server.port, 8080);
    }

    #[tokio::test]
    async fn test_health_service_setup() {
        let server = HttpServer::new(8080);
        let service = server.health_service.read().await;
        let report = service.health_check().await;
        
        assert!(report.checks.contains_key("core"));
        assert!(report.checks.contains_key("database"));
        assert!(report.checks.contains_key("metrics"));
    }
}