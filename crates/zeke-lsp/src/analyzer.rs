//! Real-time hygiene analysis engine for LSP

use std::sync::Arc;
use tokio::sync::{RwLock, mpsc, broadcast};
use tokio_stream::{wrappers::UnboundedReceiverStream, StreamExt};
use url::Url;
use zeke_hygiene::{HygieneAnalyzer, violations::HygieneViolation, analyzer::AnalysisContext};
use zeke_ast::language::Language;

use crate::{Error, Result};
use crate::config::LspConfigManager;
use crate::incremental::IncrementalAnalyzer;
use crate::memory::MemoryManager;
use crate::metrics::MetricsCollector;


/// Background analysis request
#[derive(Debug, Clone)]
pub struct AnalysisRequest {
    pub uri: Url,
    pub content: String,
    pub priority: AnalysisPriority,
}

/// Analysis priority levels for background processing
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnalysisPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Urgent = 3,
}

/// Analysis result with metadata
#[derive(Debug, Clone)]
pub struct AnalysisResult {
    pub uri: Url,
    pub violations: Vec<HygieneViolation>,
    pub processing_time: std::time::Duration,
    pub was_incremental: bool,
}

/// Real-time analyzer that provides incremental hygiene checking with background processing
pub struct RealtimeAnalyzer {
    /// Configuration manager
    config_manager: Arc<RwLock<LspConfigManager>>,
    /// Memory manager for intelligent caching
    memory_manager: Arc<MemoryManager>,
    /// Active hygiene analyzer
    hygiene_analyzer: Arc<RwLock<HygieneAnalyzer>>,
    /// Incremental analyzer for performance optimization
    incremental_analyzer: Arc<IncrementalAnalyzer>,
    /// Background processing task sender
    background_sender: Option<mpsc::UnboundedSender<AnalysisRequest>>,
    /// Results broadcast sender
    results_sender: broadcast::Sender<AnalysisResult>,
    /// Performance metrics collector (optional)
    metrics_collector: Option<Arc<MetricsCollector>>,
}

impl RealtimeAnalyzer {
    /// Create a new real-time analyzer with background processing
    pub fn new(config_manager: Arc<RwLock<LspConfigManager>>) -> Result<Self> {
        // Create hygiene analyzer with default language (Rust)
        let hygiene_analyzer = Arc::new(RwLock::new(
            HygieneAnalyzer::new(Language::Rust)
        ));

        // Create incremental analyzer
        let incremental_analyzer = Arc::new(IncrementalAnalyzer::new());

        // Create memory manager for intelligent caching
        let memory_manager = Arc::new(MemoryManager::new());

        // Create background processing channels
        let (background_sender, background_receiver) = mpsc::unbounded_channel::<AnalysisRequest>();
        let (results_sender, _) = broadcast::channel(1000);

        let analyzer = Self {
            config_manager: config_manager.clone(),
            memory_manager: memory_manager.clone(),
            hygiene_analyzer: hygiene_analyzer.clone(),
            incremental_analyzer: incremental_analyzer.clone(),
            background_sender: Some(background_sender),
            results_sender: results_sender.clone(),
            metrics_collector: None,
        };

        // Start background processing task
        analyzer.start_background_processing(
            background_receiver,
            config_manager,
            hygiene_analyzer,
            incremental_analyzer,
            results_sender,
        );

        Ok(analyzer)
    }

    /// Set metrics collector for performance monitoring
    pub fn set_metrics_collector(&mut self, metrics_collector: Arc<MetricsCollector>) {
        self.metrics_collector = Some(metrics_collector);
    }

    /// Start background processing task for analysis requests
    fn start_background_processing(
        &self,
        receiver: mpsc::UnboundedReceiver<AnalysisRequest>,
        config_manager: Arc<RwLock<LspConfigManager>>,
        hygiene_analyzer: Arc<RwLock<HygieneAnalyzer>>,
        incremental_analyzer: Arc<IncrementalAnalyzer>,
        results_sender: broadcast::Sender<AnalysisResult>,
    ) {
        tokio::spawn(async move {
            // Convert receiver to stream for advanced processing
            let mut stream = UnboundedReceiverStream::new(receiver);

            // Create a priority queue-like processing system
            let mut pending_requests: Vec<AnalysisRequest> = Vec::new();

            while let Some(request) = stream.next().await {
                // Add to pending requests
                pending_requests.push(request);
                
                // Sort by priority (highest first)
                pending_requests.sort_by(|a, b| b.priority.cmp(&a.priority));

                // Process up to 3 requests at a time to prevent blocking
                let batch_size = std::cmp::min(3, pending_requests.len());
                let mut current_batch = pending_requests.drain(..batch_size).collect::<Vec<_>>();

                // Process batch concurrently
                let futures = current_batch.drain(..).map(|req| {
                    Self::process_background_request(
                        req,
                        config_manager.clone(),
                        hygiene_analyzer.clone(),
                        incremental_analyzer.clone(),
                    )
                });

                // Execute batch and collect results
                let results = futures::future::join_all(futures).await;
                
                // Send results via broadcast channel
                for result in results {
                    if let Ok(analysis_result) = result {
                        if let Err(e) = results_sender.send(analysis_result) {
                            tracing::warn!("Failed to broadcast analysis result: {}", e);
                        }
                    }
                }

                // Add some breathing room to prevent CPU overload
                if pending_requests.len() > 10 {
                    tokio::task::yield_now().await;
                }
            }

            tracing::info!("Background analysis processor shut down");
        });
    }

    /// Process a single background analysis request
    async fn process_background_request(
        request: AnalysisRequest,
        config_manager: Arc<RwLock<LspConfigManager>>,
        hygiene_analyzer: Arc<RwLock<HygieneAnalyzer>>,
        incremental_analyzer: Arc<IncrementalAnalyzer>,
    ) -> Result<AnalysisResult> {
        let start_time = std::time::Instant::now();
        
        tracing::debug!("Processing background analysis for {} (priority: {:?})", 
                       request.uri, request.priority);

        // Check if we can use incremental analysis
        let can_use_incremental = incremental_analyzer
            .can_analyze_incrementally(&request.uri, &request.content)
            .await?;

        let violations = if can_use_incremental {
            tracing::debug!("Using incremental analysis for {}", request.uri);
            
            // Get changed elements
            let changed_elements = incremental_analyzer
                .get_changed_elements(&request.uri, &request.content)
                .await?;

            if changed_elements.is_empty() {
                // No changes, return cached result or empty
                Vec::new()
            } else {
                // Analyze only changed elements
                Self::analyze_elements(
                    &request.uri,
                    &request.content,
                    &changed_elements,
                    config_manager,
                    hygiene_analyzer,
                ).await?
            }
        } else {
            tracing::debug!("Using full analysis for {}", request.uri);
            
            // Perform full analysis
            Self::analyze_full_content(
                &request.uri,
                &request.content,
                config_manager,
                hygiene_analyzer,
            ).await?
        };

        // Update incremental analyzer state
        incremental_analyzer
            .update_document_state(&request.uri, &request.content)
            .await?;

        let processing_time = start_time.elapsed();
        
        tracing::debug!("Background analysis completed for {} in {:?} (incremental: {})",
                       request.uri, processing_time, can_use_incremental);

        Ok(AnalysisResult {
            uri: request.uri,
            violations,
            processing_time,
            was_incremental: can_use_incremental,
        })
    }

    /// Analyze specific code elements (incremental analysis)
    async fn analyze_elements(
        uri: &Url,
        content: &str,
        changed_elements: &[crate::incremental::CodeElement],
        config_manager: Arc<RwLock<LspConfigManager>>,
        hygiene_analyzer: Arc<RwLock<HygieneAnalyzer>>,
    ) -> Result<Vec<HygieneViolation>> {
        // Determine language from file extension
        let language = Self::detect_language_static(uri)?;
        
        // Create analysis context
        let context = AnalysisContext::new(language)
            .with_file_path(uri.path().to_string());

        // Get hygiene rules from configuration
        let config = config_manager.read().await;
        let hygiene_rules = config.hygiene_config_manager().build_hygiene_rules()?;

        // Update analyzer with current context and rules
        {
            let mut analyzer = hygiene_analyzer.write().await;
            *analyzer = HygieneAnalyzer::with_context(context)
                .with_rules(hygiene_rules);
        }

        // For now, perform full analysis on the content
        // TODO: Implement true element-wise analysis using AST spans
        let violations = {
            let analyzer = hygiene_analyzer.read().await;
            analyzer.analyze_code(content)?
        };

        // Filter violations to only those in changed elements (approximate)
        let filtered_violations = violations.into_iter()
            .filter(|violation| {
                // Simple filtering based on line numbers
                // TODO: Use precise AST spans for filtering
                let line = violation.line_number.unwrap_or(0) as usize;
                changed_elements.iter().any(|element| {
                    line >= element.line_range.start && line <= element.line_range.end
                })
            })
            .collect();

        Ok(filtered_violations)
    }

    /// Analyze full content (fallback method)
    async fn analyze_full_content(
        uri: &Url,
        content: &str,
        config_manager: Arc<RwLock<LspConfigManager>>,
        hygiene_analyzer: Arc<RwLock<HygieneAnalyzer>>,
    ) -> Result<Vec<HygieneViolation>> {
        // Determine language from file extension
        let language = Self::detect_language_static(uri)?;
        
        // Create analysis context
        let context = AnalysisContext::new(language)
            .with_file_path(uri.path().to_string());

        // Get hygiene rules from configuration
        let config = config_manager.read().await;
        let hygiene_rules = config.hygiene_config_manager().build_hygiene_rules()?;

        // Update analyzer with current context and rules
        {
            let mut analyzer = hygiene_analyzer.write().await;
            *analyzer = HygieneAnalyzer::with_context(context)
                .with_rules(hygiene_rules);
        }

        // Perform analysis
        let violations = {
            let analyzer = hygiene_analyzer.read().await;
            analyzer.analyze_code(content)?
        };

        Ok(violations)
    }

    /// Submit analysis request for background processing
    pub async fn submit_background_analysis(&self, uri: Url, content: String, priority: AnalysisPriority) -> Result<()> {
        if let Some(sender) = &self.background_sender {
            let request = AnalysisRequest { uri, content, priority };
            sender.send(request)
                .map_err(|e| Error::Analysis(format!("Failed to submit background analysis: {}", e)))?;
        } else {
            return Err(Error::Analysis("Background processing not available".to_string()));
        }
        Ok(())
    }

    /// Subscribe to analysis results
    pub fn subscribe_to_results(&self) -> broadcast::Receiver<AnalysisResult> {
        self.results_sender.subscribe()
    }

    /// Analyze content and return hygiene violations (immediate analysis)
    pub async fn analyze_content(&self, uri: &Url, content: &str) -> Result<Vec<HygieneViolation>> {
        let _content_hash = self.calculate_content_hash(content);
        
        // Check if we have this content cached in memory manager
        if let Some(cached_results) = self.memory_manager.analysis_cache().get(uri).await {
            // For now, use the first result if available
            if let Some(result) = cached_results.first() {
                // Record cache hit
                if let Some(metrics) = &self.metrics_collector {
                    metrics.record_cache_result(true).await;
                }
                tracing::debug!("Using cached analysis for {}", uri);
                return Ok(result.violations.clone());
            }
        }
        
        // Record cache miss
        if let Some(metrics) = &self.metrics_collector {
            metrics.record_cache_result(false).await;
        }

        // Check if we can use incremental analysis
        let can_use_incremental = self.incremental_analyzer
            .can_analyze_incrementally(uri, content)
            .await?;

        let violations = if can_use_incremental {
            tracing::debug!("Using incremental analysis for {}", uri);
            
            // Get changed elements
            let changed_elements = self.incremental_analyzer
                .get_changed_elements(uri, content)
                .await?;

            if changed_elements.is_empty() {
                // No changes detected, return empty violations or cached result
                Vec::new()
            } else {
                // Analyze only changed elements
                Self::analyze_elements(
                    uri,
                    content,
                    &changed_elements,
                    self.config_manager.clone(),
                    self.hygiene_analyzer.clone(),
                ).await?
            }
        } else {
            tracing::debug!("Using full analysis for {}", uri);
            
            // Perform full analysis
            Self::analyze_full_content(
                uri,
                content,
                self.config_manager.clone(),
                self.hygiene_analyzer.clone(),
            ).await?
        };

        // Update incremental analyzer state
        self.incremental_analyzer
            .update_document_state(uri, content)
            .await?;

        // Cache the result in memory manager
        let analysis_result = AnalysisResult {
            uri: uri.clone(),
            violations: violations.clone(),
            processing_time: std::time::Duration::from_millis(0), // Placeholder
            was_incremental: can_use_incremental,
        };
        
        // Estimate cache entry size (rough calculation)
        let cache_entry_size = std::mem::size_of::<AnalysisResult>() + 
            violations.iter().map(|v| v.message.len() + v.rule_name.len()).sum::<usize>();
        
        if let Err(e) = self.memory_manager.analysis_cache()
            .insert(uri.clone(), vec![analysis_result], cache_entry_size).await {
            tracing::warn!("Failed to cache analysis result: {}", e);
        }

        tracing::debug!("Analyzed {} and found {} violations", uri, violations.len());
        Ok(violations)
    }

    /// Perform fresh analysis without cache
    async fn analyze_fresh(&self, uri: &Url, content: &str) -> Result<Vec<HygieneViolation>> {
        // Determine language from file extension
        let language = self.detect_language(uri)?;
        
        // Create analysis context
        let context = AnalysisContext::new(language)
            .with_file_path(uri.path().to_string());

        // Get hygiene rules from configuration
        let config = self.config_manager.read().await;
        let hygiene_rules = config.hygiene_config_manager().build_hygiene_rules()?;

        // Update analyzer with current context and rules
        {
            let mut analyzer = self.hygiene_analyzer.write().await;
            *analyzer = HygieneAnalyzer::with_context(context)
                .with_rules(hygiene_rules);
        }

        // Perform analysis
        let violations = {
            let analyzer = self.hygiene_analyzer.read().await;
            analyzer.analyze_code(content)?
        };

        Ok(violations)
    }

    /// Detect programming language from URI
    fn detect_language(&self, uri: &Url) -> Result<Language> {
        Self::detect_language_static(uri)
    }

    /// Static helper for detecting programming language from URI
    fn detect_language_static(uri: &Url) -> Result<Language> {
        let path = uri.path();
        
        if let Some(extension) = std::path::Path::new(path).extension() {
            match extension.to_str().unwrap_or("") {
                "rs" => Ok(Language::Rust),
                "ts" | "tsx" => Ok(Language::TypeScript),
                "js" | "jsx" => Ok(Language::JavaScript),
                _ => {
                    tracing::warn!("Unknown file extension for {}, defaulting to Rust", path);
                    Ok(Language::Rust)
                }
            }
        } else {
            tracing::warn!("No file extension for {}, defaulting to Rust", path);
            Ok(Language::Rust)
        }
    }

    /// Calculate hash for content to enable caching
    fn calculate_content_hash(&self, content: &str) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        hasher.finish()
    }

    /// Clear analysis cache
    pub async fn clear_cache(&self) {
        self.memory_manager.clear_all().await;
        tracing::info!("Cleared analysis cache");
    }

    /// Clear cache entry for specific URI
    pub async fn clear_cache_for(&self, uri: &Url) {
        self.memory_manager.analysis_cache().remove(uri).await;
        self.memory_manager.content_cache().remove(uri).await;
        tracing::debug!("Cleared cache for {}", uri);
    }

    /// Get cache statistics
    pub async fn cache_stats(&self) -> (usize, usize) {
        let stats = self.memory_manager.memory_stats().await;
        (stats.analysis_cache.total_entries, stats.analysis_cache.total_entries)
    }

    /// Get detailed memory statistics
    pub async fn memory_stats(&self) -> crate::memory::MemoryStats {
        self.memory_manager.memory_stats().await
    }

    /// Perform incremental analysis on changed content
    /// This is a placeholder for future optimization where we only re-analyze changed functions/structs
    pub async fn analyze_incremental(&self, uri: &Url, _old_content: &str, new_content: &str) -> Result<Vec<HygieneViolation>> {
        // For now, perform full analysis
        // TODO: Implement true incremental analysis using AST diffing
        tracing::debug!("Performing incremental analysis for {} (full analysis for now)", uri);
        self.analyze_content(uri, new_content).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LspConfigManager;
    use url::Url;

    #[tokio::test]
    async fn test_analyzer_creation() {
        let config_manager = Arc::new(RwLock::new(
            LspConfigManager::new().expect("Failed to create config manager")
        ));
        
        let analyzer = RealtimeAnalyzer::new(config_manager);
        assert!(analyzer.is_ok());
    }

    #[tokio::test]
    async fn test_language_detection() {
        let config_manager = Arc::new(RwLock::new(
            LspConfigManager::new().expect("Failed to create config manager")
        ));
        let analyzer = RealtimeAnalyzer::new(config_manager).expect("Failed to create analyzer");
        
        let rust_uri = Url::parse("file:///test.rs").unwrap();
        let ts_uri = Url::parse("file:///test.ts").unwrap();
        let js_uri = Url::parse("file:///test.js").unwrap();
        
        assert!(matches!(analyzer.detect_language(&rust_uri).unwrap(), Language::Rust));
        assert!(matches!(analyzer.detect_language(&ts_uri).unwrap(), Language::TypeScript));
        assert!(matches!(analyzer.detect_language(&js_uri).unwrap(), Language::JavaScript));
    }

    #[tokio::test]
    async fn test_content_hashing() {
        let config_manager = Arc::new(RwLock::new(
            LspConfigManager::new().expect("Failed to create config manager")
        ));
        let analyzer = RealtimeAnalyzer::new(config_manager).expect("Failed to create analyzer");
        
        let content1 = "fn test() {}";
        let content2 = "fn test() {}";
        let content3 = "fn different() {}";
        
        assert_eq!(analyzer.calculate_content_hash(content1), analyzer.calculate_content_hash(content2));
        assert_ne!(analyzer.calculate_content_hash(content1), analyzer.calculate_content_hash(content3));
    }

    #[tokio::test]
    async fn test_cache_operations() {
        let config_manager = Arc::new(RwLock::new(
            LspConfigManager::new().expect("Failed to create config manager")
        ));
        let analyzer = RealtimeAnalyzer::new(config_manager).expect("Failed to create analyzer");
        
        let uri = Url::parse("file:///test.rs").unwrap();
        
        // Initial cache should be empty
        let (total, valid) = analyzer.cache_stats().await;
        assert_eq!(total, 0);
        assert_eq!(valid, 0);
        
        // Clear cache should not fail on empty cache
        analyzer.clear_cache().await;
        analyzer.clear_cache_for(&uri).await;
    }
}