//! # Middleware for automatic correlation ID injection
//!
//! This module provides middleware components for automatically injecting and managing
//! correlation IDs across different types of operations and request flows.

use crate::logging::{CorrelationId, CorrelationContext};
use crate::tracing::{TraceContext, SpanCorrelationExt};
use std::future::Future;
use std::pin::Pin;
use tracing::info_span;

/// Trait for correlation ID middleware that can be applied to different types of operations
pub trait CorrelationMiddleware<T> {
    /// Apply correlation ID middleware to an operation
    fn with_correlation<F, R>(self, operation: F) -> Pin<Box<dyn Future<Output = R> + Send>>
    where
        F: FnOnce(T) -> Pin<Box<dyn Future<Output = R> + Send>> + Send + 'static,
        R: Send + 'static;
}

/// Middleware for CLI commands that ensures correlation ID propagation
#[derive(Debug, Clone)]
pub struct CliCorrelationMiddleware {
    command_name: String,
    correlation_id: Option<CorrelationId>,
    inherit_from_context: bool,
}

impl CliCorrelationMiddleware {
    /// Create new CLI correlation middleware with command name
    pub fn new(command_name: impl Into<String>) -> Self {
        Self {
            command_name: command_name.into(),
            correlation_id: None,
            inherit_from_context: true,
        }
    }

    /// Create middleware with a specific correlation ID
    pub fn with_id(command_name: impl Into<String>, id: CorrelationId) -> Self {
        Self {
            command_name: command_name.into(),
            correlation_id: Some(id),
            inherit_from_context: false,
        }
    }

    /// Create middleware that ignores existing context
    pub fn isolated(command_name: impl Into<String>) -> Self {
        Self {
            command_name: command_name.into(),
            correlation_id: None,
            inherit_from_context: false,
        }
    }

    /// Execute a CLI operation with correlation ID middleware
    pub async fn execute<F, R>(&self, operation: F) -> R
    where
        F: FnOnce() -> Pin<Box<dyn Future<Output = R> + Send>> + Send,
        R: Send,
    {
        let correlation_id = self.determine_correlation_id();
        let trace_context = TraceContext {
            correlation_id: Some(correlation_id.clone()),
            trace_id: None,
            span_id: None,
        };

        trace_context.with_context(|| {
            let span = info_span!(
                target: "zeke::cli",
                "command_execution",
                command = %self.command_name
            ).with_correlation_id();

            async move {
                let _guard = span.enter();
                operation().await
            }
        }).await
    }

    fn determine_correlation_id(&self) -> CorrelationId {
        if let Some(id) = &self.correlation_id {
            id.clone()
        } else if self.inherit_from_context {
            CorrelationContext::get_or_generate()
        } else {
            CorrelationId::new()
        }
    }
}

/// Middleware for function-level correlation ID injection
pub struct FunctionMiddleware;

impl FunctionMiddleware {
    /// Execute a function with automatic correlation ID setup
    pub async fn execute<F, R>(
        function_name: &str,
        _module_path: &str,
        operation: F,
    ) -> R
    where
        F: Future<Output = R>,
    {
        let correlation_id = CorrelationContext::get_or_generate();
        CorrelationContext::set(correlation_id.clone());

        let span = info_span!(
            "function_execution",
            function = function_name
        ).with_correlation_id();

        let _guard = span.enter();
        operation.await
    }

    /// Execute a closure with correlation ID propagation
    pub fn execute_sync<F, R>(
        function_name: &str,
        _module_path: &str,
        operation: F,
    ) -> R
    where
        F: FnOnce() -> R,
    {
        let correlation_id = CorrelationContext::get_or_generate();
        CorrelationContext::set(correlation_id.clone());

        let span = info_span!(
            "function_execution",
            function = function_name
        ).with_correlation_id();

        let _guard = span.enter();
        operation()
    }
}

/// HTTP-like middleware for future web services
#[derive(Debug, Clone)]
pub struct HttpCorrelationMiddleware {
    header_name: String,
    generate_if_missing: bool,
}

impl HttpCorrelationMiddleware {
    /// Create new HTTP correlation middleware
    pub fn new() -> Self {
        Self {
            header_name: "X-Correlation-ID".to_string(),
            generate_if_missing: true,
        }
    }

    /// Set custom header name for correlation ID
    pub fn with_header_name(mut self, header_name: impl Into<String>) -> Self {
        self.header_name = header_name.into();
        self
    }

    /// Configure whether to generate correlation ID if missing
    pub fn generate_if_missing(mut self, generate: bool) -> Self {
        self.generate_if_missing = generate;
        self
    }

    /// Extract or generate correlation ID from headers
    pub fn extract_or_generate(&self, headers: Option<&str>) -> Option<CorrelationId> {
        if let Some(header_value) = headers {
            if let Ok(correlation_id) = CorrelationId::from_string(header_value) {
                return Some(correlation_id);
            }
        }

        if self.generate_if_missing {
            Some(CorrelationId::new())
        } else {
            None
        }
    }

    /// Execute HTTP-like operation with correlation ID middleware
    pub async fn execute<F, R>(
        &self,
        correlation_header: Option<&str>,
        operation: F,
    ) -> (R, CorrelationId)
    where
        F: Future<Output = R>,
    {
        let correlation_id = self.extract_or_generate(correlation_header)
            .unwrap_or_else(CorrelationId::new);

        let result = TraceContext {
            correlation_id: Some(correlation_id.clone()),
            trace_id: None,
            span_id: None,
        }.with_context(|| async {
            let span = info_span!(
                target: "zeke::http",
                "request_processing"
            ).with_correlation_id();

            let _guard = span.enter();
            operation.await
        }).await;

        (result, correlation_id)
    }
}

impl Default for HttpCorrelationMiddleware {
    fn default() -> Self {
        Self::new()
    }
}

/// Macro for automatically wrapping functions with correlation middleware
#[macro_export]
macro_rules! with_correlation {
    ($func_name:expr, $operation:expr) => {{
        let module_path = module_path!();
        $crate::middleware::FunctionMiddleware::execute_sync($func_name, module_path, || $operation)
    }};
}

/// Macro for automatically wrapping async functions with correlation middleware
#[macro_export]
macro_rules! with_correlation_async {
    ($func_name:expr, $operation:expr) => {{
        let module_path = module_path!();
        $crate::middleware::FunctionMiddleware::execute($func_name, module_path, $operation).await
    }};
}

/// Middleware configuration builder
#[derive(Debug, Clone)]
pub struct MiddlewareConfig {
    pub auto_generate: bool,
    pub inherit_context: bool,
    pub trace_integration: bool,
    pub http_header_name: String,
}

impl MiddlewareConfig {
    pub fn builder() -> MiddlewareConfigBuilder {
        MiddlewareConfigBuilder::default()
    }
}

impl Default for MiddlewareConfig {
    fn default() -> Self {
        Self {
            auto_generate: true,
            inherit_context: true,
            trace_integration: true,
            http_header_name: "X-Correlation-ID".to_string(),
        }
    }
}

/// Builder for middleware configuration
#[derive(Debug, Clone)]
pub struct MiddlewareConfigBuilder {
    config: MiddlewareConfig,
}

impl MiddlewareConfigBuilder {
    pub fn auto_generate(mut self, enabled: bool) -> Self {
        self.config.auto_generate = enabled;
        self
    }

    pub fn inherit_context(mut self, enabled: bool) -> Self {
        self.config.inherit_context = enabled;
        self
    }

    pub fn trace_integration(mut self, enabled: bool) -> Self {
        self.config.trace_integration = enabled;
        self
    }

    pub fn http_header_name(mut self, name: impl Into<String>) -> Self {
        self.config.http_header_name = name.into();
        self
    }

    pub fn build(self) -> MiddlewareConfig {
        self.config
    }
}

impl Default for MiddlewareConfigBuilder {
    fn default() -> Self {
        Self {
            config: MiddlewareConfig::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::CorrelationContext;

    #[test]
    fn test_cli_middleware_creation() {
        let middleware = CliCorrelationMiddleware::new("test_command");
        assert_eq!(middleware.command_name, "test_command");
        assert!(middleware.inherit_from_context);
        assert!(middleware.correlation_id.is_none());
    }

    #[test]
    fn test_cli_middleware_with_id() {
        let id = CorrelationId::new();
        let middleware = CliCorrelationMiddleware::with_id("test_command", id.clone());
        assert_eq!(middleware.command_name, "test_command");
        assert!(!middleware.inherit_from_context);
        assert_eq!(middleware.correlation_id, Some(id));
    }

    #[test]
    fn test_cli_middleware_isolated() {
        let middleware = CliCorrelationMiddleware::isolated("test_command");
        assert_eq!(middleware.command_name, "test_command");
        assert!(!middleware.inherit_from_context);
        assert!(middleware.correlation_id.is_none());
    }

    #[tokio::test]
    async fn test_cli_middleware_execution() {
        let middleware = CliCorrelationMiddleware::new("test_command");
        
        let result = middleware.execute(|| {
            Box::pin(async {
                // Verify correlation ID is set
                let correlation_id = CorrelationContext::get();
                assert!(correlation_id.is_some());
                "test_result"
            })
        }).await;
        
        assert_eq!(result, "test_result");
    }

    #[test]
    fn test_function_middleware_sync() {
        CorrelationContext::clear();
        
        let result = FunctionMiddleware::execute_sync("test_function", "test_module", || {
            let correlation_id = CorrelationContext::get();
            assert!(correlation_id.is_some());
            "sync_result"
        });
        
        assert_eq!(result, "sync_result");
    }

    #[tokio::test]
    async fn test_function_middleware_async() {
        CorrelationContext::clear();
        
        let result = FunctionMiddleware::execute("test_function", "test_module", async {
            let correlation_id = CorrelationContext::get();
            assert!(correlation_id.is_some());
            "async_result"
        }).await;
        
        assert_eq!(result, "async_result");
    }

    #[test]
    fn test_http_middleware_creation() {
        let middleware = HttpCorrelationMiddleware::new();
        assert_eq!(middleware.header_name, "X-Correlation-ID");
        assert!(middleware.generate_if_missing);
    }

    #[test]
    fn test_http_middleware_configuration() {
        let middleware = HttpCorrelationMiddleware::new()
            .with_header_name("Custom-Header")
            .generate_if_missing(false);
        
        assert_eq!(middleware.header_name, "Custom-Header");
        assert!(!middleware.generate_if_missing);
    }

    #[test]
    fn test_http_middleware_extract_valid_id() {
        let middleware = HttpCorrelationMiddleware::new();
        let test_id = CorrelationId::new();
        let header_value = test_id.as_string();
        
        let extracted = middleware.extract_or_generate(Some(&header_value));
        assert!(extracted.is_some());
        assert_eq!(extracted.unwrap().as_string(), header_value);
    }

    #[test]
    fn test_http_middleware_generate_if_missing() {
        let middleware = HttpCorrelationMiddleware::new();
        let extracted = middleware.extract_or_generate(None);
        assert!(extracted.is_some());
    }

    #[test]
    fn test_http_middleware_no_generation() {
        let middleware = HttpCorrelationMiddleware::new().generate_if_missing(false);
        let extracted = middleware.extract_or_generate(None);
        assert!(extracted.is_none());
    }

    #[tokio::test]
    async fn test_http_middleware_execution() {
        let middleware = HttpCorrelationMiddleware::new();
        let test_id = CorrelationId::new();
        let header_value = test_id.as_string();
        
        let (result, returned_id) = middleware.execute(Some(&header_value), async {
            let correlation_id = CorrelationContext::get();
            assert!(correlation_id.is_some());
            "http_result"
        }).await;
        
        assert_eq!(result, "http_result");
        assert_eq!(returned_id.as_string(), header_value);
    }

    #[test]
    fn test_middleware_config_builder() {
        let config = MiddlewareConfig::builder()
            .auto_generate(false)
            .inherit_context(false)
            .trace_integration(false)
            .http_header_name("Custom-ID")
            .build();
        
        assert!(!config.auto_generate);
        assert!(!config.inherit_context);
        assert!(!config.trace_integration);
        assert_eq!(config.http_header_name, "Custom-ID");
    }

    #[test]
    fn test_with_correlation_macro() {
        CorrelationContext::clear();
        
        let result = with_correlation!("test_macro", {
            let correlation_id = CorrelationContext::get();
            assert!(correlation_id.is_some());
            42
        });
        
        assert_eq!(result, 42);
    }
}