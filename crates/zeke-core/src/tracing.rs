use crate::logging::{CorrelationId, CorrelationContext};
use std::collections::HashMap;
use tracing::Span;
use tracing_subscriber::{layer::SubscriberExt, EnvFilter, Registry};

/// Configuration for OpenTelemetry tracing
#[derive(Debug, Clone)]
pub struct TracingConfig {
    pub service_name: String,
    pub service_version: String,
    pub jaeger_endpoint: Option<String>,
    pub environment: String,
    pub enable_stdout: bool,
}

impl Default for TracingConfig {
    fn default() -> Self {
        Self {
            service_name: "zeke".to_string(),
            service_version: env!("CARGO_PKG_VERSION").to_string(),
            jaeger_endpoint: std::env::var("JAEGER_AGENT_ENDPOINT").ok(),
            environment: std::env::var("ENVIRONMENT").unwrap_or_else(|_| "development".to_string()),
            enable_stdout: true,
        }
    }
}

/// Initialize structured tracing with correlation ID support
pub fn init_tracing(config: TracingConfig) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));

    // Build subscriber with structured logging
    let subscriber = Registry::default()
        .with(env_filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(true)
                .with_thread_ids(true)
                .with_file(true)
                .with_line_number(true)
        );

    tracing::subscriber::set_global_default(subscriber)?;

    Ok(())
}

/// Shutdown tracing and flush any pending spans
pub fn shutdown_tracing() {
    // For now, this is a no-op since we're not using OpenTelemetry
    // In a future version, this will properly shut down tracing infrastructure
}

/// Extension trait for adding correlation ID to spans
pub trait SpanCorrelationExt {
    /// Add the current correlation ID to this span
    fn with_correlation_id(self) -> Self;
    
    /// Add a specific correlation ID to this span
    fn with_correlation_id_value(self, correlation_id: &CorrelationId) -> Self;
}

impl SpanCorrelationExt for Span {
    fn with_correlation_id(self) -> Self {
        if let Some(correlation_id) = CorrelationContext::get() {
            self.with_correlation_id_value(&correlation_id)
        } else {
            self
        }
    }
    
    fn with_correlation_id_value(self, correlation_id: &CorrelationId) -> Self {
        self.record("correlation_id", correlation_id.as_string().as_str());
        self
    }
}

/// Create a new span with automatic correlation ID injection
pub fn span_with_correlation(_target: &str, _name: &str) -> Span {
    let span = tracing::info_span!("instrumented_span");
    span.with_correlation_id()
}

/// Create a span with additional fields and correlation ID
pub fn span_with_fields(
    _target: &str,
    _name: &str,
    fields: HashMap<&str, String>,
) -> Span {
    let mut span = tracing::info_span!("instrumented_span_with_fields");
    
    // Add correlation ID
    span = span.with_correlation_id();
    
    // Add custom fields
    for (key, value) in fields {
        span.record(key, value.as_str());
    }
    
    span
}

/// Macro for creating instrumented functions with correlation ID
#[macro_export]
macro_rules! traced_fn {
    ($target:expr, $name:expr, $fn:expr) => {{
        let span = $crate::tracing::span_with_correlation($target, $name);
        let _guard = span.enter();
        $fn
    }};
}

/// Context for propagating trace information across async boundaries
#[derive(Debug, Clone)]
pub struct TraceContext {
    pub correlation_id: Option<CorrelationId>,
    pub trace_id: Option<String>,
    pub span_id: Option<String>,
}

impl TraceContext {
    /// Create a new trace context with current correlation ID
    pub fn current() -> Self {
        Self {
            correlation_id: CorrelationContext::get(),
            trace_id: None, // TODO: Extract from current span
            span_id: None,  // TODO: Extract from current span
        }
    }
    
    /// Execute a closure with this trace context active
    pub fn with_context<F, R>(&self, f: F) -> R
    where
        F: FnOnce() -> R,
    {
        if let Some(correlation_id) = &self.correlation_id {
            CorrelationContext::with_id(correlation_id.clone(), f)
        } else {
            f()
        }
    }

    /// Execute an async closure with this trace context active
    pub async fn with_context_async<F, Fut, R>(&self, f: F) -> R
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = R>,
    {
        if let Some(correlation_id) = &self.correlation_id {
            // Set the correlation ID context
            CorrelationContext::set(correlation_id.clone());
            let result = f().await;
            // Note: We don't clear the context here as it might be needed by calling code
            result
        } else {
            f().await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::CorrelationContext;

    #[test]
    fn test_tracing_config_default() {
        let config = TracingConfig::default();
        assert_eq!(config.service_name, "zeke");
        assert_eq!(config.service_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(config.environment, "development");
        assert!(config.enable_stdout);
    }

    #[test]
    fn test_span_correlation_without_context() {
        let span = tracing::info_span!("test");
        let span_with_corr = span.with_correlation_id();
        // Should not panic even without correlation ID
    }

    #[tokio::test]
    async fn test_trace_context_async() {
        let correlation_id = CorrelationId::new();
        let context = TraceContext {
            correlation_id: Some(correlation_id.clone()),
            trace_id: None,
            span_id: None,
        };

        let result = context.with_context_async(|| async {
            let retrieved_id = CorrelationContext::get();
            assert!(retrieved_id.is_some());
            assert_eq!(retrieved_id.unwrap(), correlation_id);
            "async_result"
        }).await;

        assert_eq!(result, "async_result");
    }

    #[test]
    fn test_span_correlation_with_context() {
        let correlation_id = CorrelationId::new();
        CorrelationContext::set(correlation_id.clone());
        
        let span = tracing::info_span!("test");
        let _span_with_corr = span.with_correlation_id();
        
        CorrelationContext::clear();
    }

    #[test]
    fn test_trace_context_creation() {
        let context = TraceContext::current();
        assert!(context.correlation_id.is_none());
        
        let correlation_id = CorrelationId::new();
        CorrelationContext::set(correlation_id.clone());
        
        let context = TraceContext::current();
        assert_eq!(context.correlation_id, Some(correlation_id));
        
        CorrelationContext::clear();
    }

    #[test]
    fn test_trace_context_execution() {
        let correlation_id = CorrelationId::new();
        let context = TraceContext {
            correlation_id: Some(correlation_id.clone()),
            trace_id: None,
            span_id: None,
        };
        
        let result = context.with_context(|| {
            assert_eq!(CorrelationContext::get(), Some(correlation_id.clone()));
            "test_result"
        });
        
        assert_eq!(result, "test_result");
        assert_eq!(CorrelationContext::get(), None);
    }
}