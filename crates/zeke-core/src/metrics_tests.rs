//! Comprehensive tests for the metrics collection system

#[cfg(test)]
mod tests {
    use crate::logging::{CorrelationId, CorrelationContext};
    use crate::metrics::*;
    use std::time::Duration;

    #[test]
    fn test_metrics_registry_creation() {
        let registry = MetricsRegistry::new();
        let summary = registry.get_summary();
        assert_eq!(summary.total_counters, 0);
        assert_eq!(summary.total_gauges, 0);
        assert_eq!(summary.total_histograms, 0);
        assert!(summary.timestamp > 0);
    }

    #[test]
    fn test_counter_basic_operations() {
        let registry = MetricsRegistry::new();
        let counter = registry.counter("test_counter");
        
        // Initial state
        assert_eq!(counter.get(), 0.0);
        
        // Increment operations
        counter.inc();
        assert_eq!(counter.get(), 1.0);
        
        counter.inc_by(5.0);
        assert_eq!(counter.get(), 6.0);
        
        // Negative increments should work
        counter.inc_by(-2.0);
        assert_eq!(counter.get(), 4.0);
    }

    #[test]
    fn test_counter_thread_safety() {
        let registry = MetricsRegistry::new();
        let counter = registry.counter("thread_safe_counter");
        
        let handles: Vec<_> = (0..10)
            .map(|_| {
                let counter_clone = counter.clone();
                std::thread::spawn(move || {
                    for _ in 0..100 {
                        counter_clone.inc();
                    }
                })
            })
            .collect();
        
        for handle in handles {
            handle.join().unwrap();
        }
        
        assert_eq!(counter.get(), 1000.0);
    }

    #[test]
    fn test_gauge_operations() {
        let registry = MetricsRegistry::new();
        let gauge = registry.gauge("test_gauge");
        
        // Initial state
        assert_eq!(gauge.get(), 0.0);
        
        // Set operations
        gauge.set(10.0);
        assert_eq!(gauge.get(), 10.0);
        
        // Increment operations
        gauge.inc();
        assert_eq!(gauge.get(), 11.0);
        
        gauge.inc_by(5.0);
        assert_eq!(gauge.get(), 16.0);
        
        // Decrement operations
        gauge.dec();
        assert_eq!(gauge.get(), 15.0);
        
        gauge.dec_by(3.0);
        assert_eq!(gauge.get(), 12.0);
        
        // Set to negative
        gauge.set(-5.0);
        assert_eq!(gauge.get(), -5.0);
    }

    #[test]
    fn test_gauge_concurrent_access() {
        let registry = MetricsRegistry::new();
        let gauge = registry.gauge("concurrent_gauge");
        
        let handles: Vec<_> = (0..5)
            .map(|i| {
                let gauge_clone = gauge.clone();
                std::thread::spawn(move || {
                    gauge_clone.set(i as f64 * 10.0);
                    std::thread::sleep(Duration::from_millis(1));
                    gauge_clone.inc_by(i as f64);
                })
            })
            .collect();
        
        for handle in handles {
            handle.join().unwrap();
        }
        
        // Final value depends on timing, but should be valid
        let final_value = gauge.get();
        assert!(final_value >= 0.0);
    }

    #[test]
    fn test_histogram_basic_operations() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("test_histogram");
        
        // Observe values
        histogram.observe(0.1);
        histogram.observe(0.5);
        histogram.observe(1.0);
        histogram.observe(2.5);
        
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 4);
        assert_eq!(summary.sum, 4.1);
        assert!(summary.buckets.len() > 0);
        assert_eq!(summary.bucket_counts.len(), summary.buckets.len());
        
        // Check bucket distribution
        let bucket_0_1 = summary.buckets.iter().position(|&b| b >= 0.1).unwrap();
        assert!(summary.bucket_counts[bucket_0_1] >= 1);
    }

    #[test]
    fn test_histogram_custom_buckets() {
        let registry = MetricsRegistry::new();
        let buckets = vec![0.1, 0.5, 1.0, 5.0, 10.0];
        let histogram = registry.histogram_with_buckets("custom_buckets", buckets.clone());
        
        histogram.observe(0.05);  // Below first bucket
        histogram.observe(0.3);   // Between first and second
        histogram.observe(3.0);   // Between third and fourth
        histogram.observe(15.0);  // Above all buckets
        
        let summary = histogram.get_summary();
        assert_eq!(summary.buckets, buckets);
        assert_eq!(summary.count, 4);
        
        // Check that observations are correctly distributed
        // 0.05 should be in bucket 0.1, 0.3 should be in bucket 0.5
        assert!(summary.bucket_counts[1] >= 2); // 0.05 and 0.3 should be in 0.5 bucket
        assert!(summary.bucket_counts[3] >= 3); // 0.05, 0.3, 3.0 should be in 5.0 bucket
    }

    #[test]
    fn test_histogram_timing() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("timing_test");
        
        let result = histogram.time(|| {
            std::thread::sleep(Duration::from_millis(10));
            "test_result"
        });
        
        assert_eq!(result, "test_result");
        
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 1);
        assert!(summary.sum > 0.008); // Should be at least 8ms (accounting for timing variance)
        assert!(summary.sum < 0.1);   // But less than 100ms
    }

    #[tokio::test]
    async fn test_histogram_async_timing() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("async_timing_test");
        
        let result = histogram.time_async(async {
            tokio::time::sleep(Duration::from_millis(15)).await;
            "async_result"
        }).await;
        
        assert_eq!(result, "async_result");
        
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 1);
        assert!(summary.sum > 0.01);  // Should be at least 10ms
        assert!(summary.sum < 0.1);   // But less than 100ms
    }

    #[test]
    fn test_prometheus_export_format() {
        let registry = MetricsRegistry::new();
        
        let counter = registry.counter("http_requests_total");
        let gauge = registry.gauge("active_connections");
        let histogram = registry.histogram("request_duration_seconds");
        
        counter.inc_by(42.0);
        gauge.set(15.0);
        histogram.observe(0.5);
        histogram.observe(1.2);
        
        let export = registry.export_prometheus();
        
        // Check counter format
        assert!(export.contains("# TYPE http_requests_total counter"));
        assert!(export.contains("http_requests_total 42"));
        
        // Check gauge format
        assert!(export.contains("# TYPE active_connections gauge"));
        assert!(export.contains("active_connections 15"));
        
        // Check histogram format
        assert!(export.contains("# TYPE request_duration_seconds histogram"));
        assert!(export.contains("request_duration_seconds_count 2"));
        assert!(export.contains("request_duration_seconds_sum 1.7"));
        assert!(export.contains("request_duration_seconds_bucket"));
        assert!(export.contains("le=\"+Inf\""));
    }

    #[test]
    fn test_standard_metrics() {
        let registry = MetricsRegistry::new();
        let metrics = StandardMetrics::new(&registry);
        
        // Test all standard metrics
        metrics.request_count.inc();
        metrics.request_duration.observe(0.25);
        metrics.error_count.inc_by(3.0);
        metrics.active_requests.set(5.0);
        metrics.memory_usage.set(1024.0 * 1024.0); // 1MB
        metrics.cpu_usage.set(25.5);
        
        // Verify values
        assert_eq!(metrics.request_count.get(), 1.0);
        assert_eq!(metrics.error_count.get(), 3.0);
        assert_eq!(metrics.active_requests.get(), 5.0);
        assert_eq!(metrics.memory_usage.get(), 1024.0 * 1024.0);
        assert_eq!(metrics.cpu_usage.get(), 25.5);
        
        let duration_summary = metrics.request_duration.get_summary();
        assert_eq!(duration_summary.count, 1);
        assert_eq!(duration_summary.sum, 0.25);
    }

    #[test]
    fn test_correlation_id_integration() {
        let registry = MetricsRegistry::new();
        let counter = registry.counter("correlated_counter");
        
        // Set correlation ID context
        let correlation_id = CorrelationId::new();
        CorrelationContext::set(correlation_id.clone());
        
        // Increment counter (should record correlation ID)
        counter.inc();
        
        // Clear context
        CorrelationContext::clear();
        
        // This is more of an integration test - we can't easily verify
        // the correlation ID was recorded without exposing internals
        assert_eq!(counter.get(), 1.0);
    }

    #[test]
    fn test_global_registry() {
        let registry1 = global_registry();
        let registry2 = global_registry();
        
        // Should be the same instance
        assert!(std::ptr::eq(registry1, registry2));
        
        // Test that it works
        let counter = registry1.counter("global_test");
        counter.inc();
        assert_eq!(counter.get(), 1.0);
    }

    #[test]
    fn test_init_global_metrics() {
        let metrics = init_global_metrics();
        
        // Test that standard metrics are properly initialized
        metrics.request_count.inc();
        assert_eq!(metrics.request_count.get(), 1.0);
        
        // Verify global labels are set
        let registry = global_registry();
        let export = registry.export_prometheus();
        
        // The global labels should be reflected in the export
        // (though this test doesn't verify the exact format)
        assert!(!export.is_empty());
    }

    #[test]
    fn test_exporter_config() {
        let default_config = ExporterConfig::default();
        assert_eq!(default_config.interval, Duration::from_secs(60));
        assert!(default_config.enabled);
        assert!(default_config.endpoint.is_none());
        assert!(matches!(default_config.format, ExportFormat::Prometheus));
        
        let custom_config = ExporterConfig {
            interval: Duration::from_secs(30),
            endpoint: Some("http://localhost:9090".to_string()),
            format: ExportFormat::Json,
            enabled: false,
        };
        
        assert_eq!(custom_config.interval, Duration::from_secs(30));
        assert!(!custom_config.enabled);
        assert_eq!(custom_config.endpoint, Some("http://localhost:9090".to_string()));
        assert!(matches!(custom_config.format, ExportFormat::Json));
    }

    #[test]
    fn test_metrics_registry_isolation() {
        let registry1 = MetricsRegistry::new();
        let registry2 = MetricsRegistry::new();
        
        let counter1 = registry1.counter("test_counter");
        let counter2 = registry2.counter("test_counter");
        
        counter1.inc();
        counter2.inc_by(5.0);
        
        // Counters with same name in different registries should be independent
        assert_eq!(counter1.get(), 1.0);
        assert_eq!(counter2.get(), 5.0);
        
        let export1 = registry1.export_prometheus();
        let export2 = registry2.export_prometheus();
        
        assert!(export1.contains("test_counter 1"));
        assert!(export2.contains("test_counter 5"));
    }

    #[test]
    fn test_histogram_edge_cases() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("edge_cases");
        
        // Test zero values
        histogram.observe(0.0);
        
        // Test negative values (should work for histograms)
        histogram.observe(-1.0);
        
        // Test very large values
        histogram.observe(1000000.0);
        
        // Test very small values
        histogram.observe(0.000001);
        
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 4);
        assert_eq!(summary.sum, 999999.000001);
    }

    #[test]
    fn test_metrics_summary_serialization() {
        let registry = MetricsRegistry::new();
        let _counter = registry.counter("test");
        let _gauge = registry.gauge("test");
        let _histogram = registry.histogram("test");
        
        let summary = registry.get_summary();
        
        // Test that summary can be serialized to JSON
        let json = serde_json::to_string(&summary).unwrap();
        assert!(json.contains("total_counters"));
        assert!(json.contains("total_gauges"));
        assert!(json.contains("total_histograms"));
        assert!(json.contains("timestamp"));
        
        // Test deserialization
        let deserialized: MetricsSummary = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.total_counters, summary.total_counters);
        assert_eq!(deserialized.total_gauges, summary.total_gauges);
        assert_eq!(deserialized.total_histograms, summary.total_histograms);
        assert_eq!(deserialized.timestamp, summary.timestamp);
    }

    #[test]
    fn test_default_latency_buckets() {
        let buckets = default_latency_buckets();
        
        // Should have reasonable latency buckets
        assert!(buckets.len() > 5);
        assert!(buckets.contains(&0.001)); // 1ms
        assert!(buckets.contains(&0.1));   // 100ms
        assert!(buckets.contains(&1.0));   // 1s
        assert!(buckets.contains(&10.0));  // 10s
        
        // Should be sorted
        let mut sorted_buckets = buckets.clone();
        sorted_buckets.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(buckets, sorted_buckets);
    }

    #[tokio::test]
    async fn test_metrics_exporter_setup() {
        let registry = MetricsRegistry::new();
        let config = ExporterConfig {
            interval: Duration::from_millis(100),
            endpoint: None,
            format: ExportFormat::Prometheus,
            enabled: true,
        };
        
        let result = registry.setup_exporter(config);
        assert!(result.is_ok());
        
        // Give the exporter a moment to run
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    #[test]
    fn test_time_operation_macro() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("macro_test");
        
        let result = time_operation!(histogram, {
            std::thread::sleep(Duration::from_millis(5));
            42
        });
        
        assert_eq!(result, 42);
        
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 1);
        assert!(summary.sum > 0.004); // At least 4ms
    }

    #[tokio::test]
    async fn test_time_operation_async_macro() {
        let registry = MetricsRegistry::new();
        let histogram = registry.histogram("async_macro_test");
        
        let result = time_operation_async!(histogram, async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            "async_result"
        });
        
        assert_eq!(result, "async_result");
        
        let summary = histogram.get_summary();
        assert_eq!(summary.count, 1);
        assert!(summary.sum > 0.008); // At least 8ms
    }

    #[test] 
    fn test_metric_name_uniqueness() {
        let registry = MetricsRegistry::new();
        
        // Same name should return same metric instance
        let counter1 = registry.counter("unique_test");
        let counter2 = registry.counter("unique_test");
        
        counter1.inc();
        assert_eq!(counter2.get(), 1.0); // Should see the same value
        
        counter2.inc_by(5.0);
        assert_eq!(counter1.get(), 6.0); // Should see the updated value
    }

    #[test]
    fn test_concurrent_registry_access() {
        let registry = MetricsRegistry::new();
        let registry_clone = registry.clone();
        
        let handle = std::thread::spawn(move || {
            for i in 0..100 {
                let counter = registry_clone.counter(&format!("counter_{}", i));
                counter.inc();
            }
        });
        
        for i in 100..200 {
            let gauge = registry.gauge(&format!("gauge_{}", i));
            gauge.set(i as f64);
        }
        
        handle.join().unwrap();
        
        let summary = registry.get_summary();
        assert_eq!(summary.total_counters, 100);
        assert_eq!(summary.total_gauges, 100);
    }

    #[test]
    fn test_export_format_variants() {
        // Test that all export formats can be created
        let prometheus = ExportFormat::Prometheus;
        let _json = ExportFormat::Json;
        let _influx = ExportFormat::InfluxDB;
        
        // Test serialization/deserialization
        let config = ExporterConfig {
            interval: Duration::from_secs(30),
            endpoint: None,
            format: prometheus,
            enabled: true,
        };
        
        let json_str = serde_json::to_string(&config).unwrap();
        let deserialized: ExporterConfig = serde_json::from_str(&json_str).unwrap();
        
        assert_eq!(deserialized.interval, Duration::from_secs(30));
        assert!(matches!(deserialized.format, ExportFormat::Prometheus));
    }
}