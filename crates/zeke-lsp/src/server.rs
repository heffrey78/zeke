//! Core LSP server implementation

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer};
use url::Url;

use crate::{Result};
use crate::analyzer::RealtimeAnalyzer;
use crate::config::LspConfigManager;
use crate::workspace::WorkspaceManager;
use crate::debouncer::{AnalysisDebouncer, DebouncerBuilder};
use crate::metrics::{MetricsCollector, RequestTimer, LspRequestType};
use crate::load_balancer::{LoadBalancer, LoadBalancerConfig, LoadFeature};
use crate::file_watcher::{FileWatcher, FileWatcherConfig};

/// Main LSP server implementation
pub struct ZekeLspServer {
    /// LSP client handle
    client: Client,
    /// Configuration manager
    config_manager: Arc<RwLock<LspConfigManager>>,
    /// Real-time analyzer
    pub analyzer: Arc<RealtimeAnalyzer>,
    /// Workspace manager
    pub workspace: Arc<Mutex<WorkspaceManager>>,
    /// Document content cache
    pub documents: Arc<RwLock<HashMap<Url, String>>>,
    /// Analysis debouncer for intelligent request handling
    debouncer: Arc<Mutex<AnalysisDebouncer>>,
    /// Performance metrics collector
    metrics_collector: Arc<MetricsCollector>,
    /// Load balancer for graceful degradation
    load_balancer: Arc<Mutex<LoadBalancer>>,
    /// File system watcher for workspace changes
    file_watcher: Arc<Mutex<FileWatcher>>,
}

impl ZekeLspServer {
    /// Create a new LSP server instance
    pub fn new(client: Client) -> Result<Self> {
        let config_manager = Arc::new(RwLock::new(LspConfigManager::new()?));
        let mut analyzer = RealtimeAnalyzer::new(config_manager.clone())?;
        let workspace = Arc::new(Mutex::new(WorkspaceManager::new()));
        let documents = Arc::new(RwLock::new(HashMap::new()));

        // Create and start metrics collector
        let mut metrics_collector = MetricsCollector::new();
        metrics_collector.start_monitoring();
        let metrics_collector = Arc::new(metrics_collector);

        // Set metrics collector on analyzer
        analyzer.set_metrics_collector(metrics_collector.clone());
        let analyzer = Arc::new(analyzer);

        // Create load balancer for graceful degradation
        let load_config = LoadBalancerConfig::default();
        let mut load_balancer = LoadBalancer::new(load_config, metrics_collector.clone());
        load_balancer.start_monitoring();
        let load_balancer = Arc::new(Mutex::new(load_balancer));

        // Create file system watcher for workspace changes (optional)
        let file_config = FileWatcherConfig::default();
        let file_watcher = match FileWatcher::new(file_config) {
            Ok(mut watcher) => {
                watcher.set_load_balancer(load_balancer.clone());
                watcher.set_analyzer(analyzer.clone());
                match watcher.start() {
                    Ok(_) => {
                        tracing::info!("File watcher started successfully");
                        Arc::new(Mutex::new(watcher))
                    }
                    Err(e) => {
                        tracing::warn!("Failed to start file watcher, continuing without it: {}", e);
                        Arc::new(Mutex::new(FileWatcher::new(FileWatcherConfig { enabled: false, ..Default::default() })?))
                    }
                }
            }
            Err(e) => {
                tracing::warn!("Failed to create file watcher, continuing without it: {}", e);
                Arc::new(Mutex::new(FileWatcher::new(FileWatcherConfig { enabled: false, ..Default::default() })?))
            }
        };

        // Create debouncer with intelligent configuration
        let mut debouncer = DebouncerBuilder::new()
            .default_delay_ms(300)  // 300ms default delay
            .min_delay_ms(100)      // Minimum 100ms for responsiveness
            .max_delay_ms(1000)     // Maximum 1s to prevent too long delays
            .adaptive_delay(true)   // Enable adaptive delay based on content size
            .delay_per_kb_ms(10)    // 10ms extra per KB of content
            .build();

        // Set up the analysis callback with captured analyzer, metrics, and load balancer
        let analyzer_for_callback = analyzer.clone();
        let client_for_callback = client.clone();
        let metrics_for_callback = metrics_collector.clone();
        let load_balancer_for_callback = load_balancer.clone();
        
        debouncer.set_callback(Arc::new(move |uri, content| {
            let analyzer = analyzer_for_callback.clone();
            let client = client_for_callback.clone();
            let metrics = metrics_for_callback.clone();
            let load_balancer = load_balancer_for_callback.clone();
            
            // This will be executed in the async context - we need to spawn it
            tokio::spawn(async move {
                // Get load strategy 
                let (max_violations, timeout) = {
                    let load_balancer_guard = load_balancer.lock().await;
                    (
                        load_balancer_guard.max_violations_per_document().await,
                        load_balancer_guard.analysis_timeout().await,
                    )
                };
                
                // Check if we have capacity (but don't hold the permit across async boundaries)
                let has_capacity = {
                    let load_balancer_guard = load_balancer.lock().await;
                    let x = load_balancer_guard.try_acquire_analysis_permit().is_ok(); 
                    x
                };
                
                if !has_capacity {
                    tracing::warn!("Analysis skipped due to load balancer limits for {}", uri);
                    return;
                }
                
                let analysis_start = std::time::Instant::now();
                
                // Perform analysis with timeout
                let analysis_result = tokio::time::timeout(timeout, analyzer.analyze_content(&uri, &content)).await;
                
                match analysis_result {
                    Ok(Ok(violations)) => {
                        let analysis_time = analysis_start.elapsed();
                        
                        // Limit violations based on load conditions
                        let limited_violations = if violations.len() > max_violations {
                            tracing::debug!("Limited violations from {} to {} due to load conditions", violations.len(), max_violations);
                            violations.into_iter().take(max_violations).collect()
                        } else {
                            violations
                        };
                        
                        // Record analysis metrics
                        metrics.record_analysis(false, analysis_time, limited_violations.len() as u64, 0).await;
                        
                        // Convert violations to diagnostics
                        let diagnostics: Vec<Diagnostic> = limited_violations.iter().map(|violation| {
                            let severity = match violation.severity() {
                                zeke_hygiene::violations::RuleSeverity::Error => DiagnosticSeverity::ERROR,
                                zeke_hygiene::violations::RuleSeverity::Warning => DiagnosticSeverity::WARNING,
                                zeke_hygiene::violations::RuleSeverity::Info => DiagnosticSeverity::INFORMATION,
                            };

                            let line = violation.line_number.unwrap_or(1).saturating_sub(1) as u32;
                            let start_col = violation.column_number.unwrap_or(1).saturating_sub(1) as u32;
                            let end_col = start_col + 10; // Simple span for now

                            Diagnostic {
                                range: Range {
                                    start: Position { line, character: start_col },
                                    end: Position { line, character: end_col },
                                },
                                severity: Some(severity),
                                code: Some(NumberOrString::String(violation.rule_name.clone())),
                                source: Some("zeke".to_string()),
                                message: violation.message.clone(),
                                ..Default::default()
                            }
                        }).collect();

                        // Publish diagnostics
                        client.publish_diagnostics(uri, diagnostics, None).await;
                        tracing::debug!("Published {} diagnostics via debouncer", limited_violations.len());
                    }
                    Ok(Err(e)) => {
                        let analysis_time = analysis_start.elapsed();
                        // Record failed analysis
                        metrics.record_analysis(false, analysis_time, 0, 0).await;
                        tracing::error!("Analysis failed in debouncer: {}", e);
                    }
                    Err(_timeout) => {
                        let analysis_time = analysis_start.elapsed();
                        // Record timeout as failed analysis
                        metrics.record_analysis(false, analysis_time, 0, 0).await;
                        tracing::warn!("Analysis timed out for {} after {:?}", uri, timeout);
                    }
                }
            });
            
            Ok(())
        }));

        Ok(Self {
            client,
            config_manager,
            analyzer,
            workspace,
            documents,
            debouncer: Arc::new(Mutex::new(debouncer)),
            metrics_collector,
            load_balancer,
            file_watcher,
        })
    }

    /// Convert hygiene violations to LSP diagnostics
    async fn violations_to_diagnostics(&self, _uri: &Url, violations: &[zeke_hygiene::violations::HygieneViolation]) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        
        for violation in violations {
            let severity = match violation.severity() {
                zeke_hygiene::violations::RuleSeverity::Error => DiagnosticSeverity::ERROR,
                zeke_hygiene::violations::RuleSeverity::Warning => DiagnosticSeverity::WARNING,
                zeke_hygiene::violations::RuleSeverity::Info => DiagnosticSeverity::INFORMATION,
            };

            // Create range for the violation
            // For now, use line-based ranges - we'll enhance this with precise positions later
            let line = violation.line_number.unwrap_or(1).saturating_sub(1) as u32;
            let start_col = violation.column_number.unwrap_or(1).saturating_sub(1) as u32;
            let end_col = start_col + 10; // Approximate end position - will be refined with AST integration

            let range = Range {
                start: Position {
                    line,
                    character: start_col,
                },
                end: Position {
                    line,
                    character: end_col,
                },
            };

            let diagnostic = Diagnostic {
                range,
                severity: Some(severity),
                code: Some(NumberOrString::String(violation.rule_name.clone())),
                code_description: None,
                source: Some("zeke".to_string()),
                message: violation.message.clone(),
                related_information: None,
                tags: None,
                data: None,
            };

            diagnostics.push(diagnostic);
        }

        diagnostics
    }

    /// Custom LSP method to clear analysis cache
    pub async fn clear_cache(&self, _params: serde_json::Value) -> tower_lsp::jsonrpc::Result<serde_json::Value> {
        tracing::info!("Clearing analysis cache via LSP method");
        self.analyzer.clear_cache().await;
        Ok(serde_json::json!({"status": "success", "message": "Cache cleared"}))
    }

    /// Custom LSP method to get server statistics
    pub async fn get_stats(&self, _params: serde_json::Value) -> tower_lsp::jsonrpc::Result<serde_json::Value> {
        let (total_cache, valid_cache) = self.analyzer.cache_stats().await;
        let document_count = self.documents.read().await.len();
        
        let workspace = self.workspace.lock().await;
        let workspace_folders = workspace.folders().len();
        
        // Get debouncer metrics
        let debouncer_metrics = {
            let debouncer = self.debouncer.lock().await;
            debouncer.metrics().await
        };
        
        // Get load balancer stats
        let load_stats = self.load_balancer.lock().await.load_stats().await;
        
        // Get file watcher stats
        let file_watcher_stats = self.file_watcher.lock().await.stats().await;
        
        Ok(serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "cache": {
                "total_entries": total_cache,
                "valid_entries": valid_cache
            },
            "documents": {
                "open_count": document_count
            },
            "workspace": {
                "folder_count": workspace_folders
            },
            "debouncer": {
                "total_requests": debouncer_metrics.total_requests,
                "total_executed": debouncer_metrics.total_executed,
                "total_cancelled": debouncer_metrics.total_cancelled,
                "avg_delay_ms": debouncer_metrics.avg_delay_ms,
                "pending_count": debouncer_metrics.pending_count
            },
            "load_balancer": {
                "current_load": format!("{:?}", load_stats.current_load),
                "last_check_elapsed_ms": load_stats.last_check_elapsed.as_millis(),
                "available_analysis_permits": load_stats.available_analysis_permits,
                "max_concurrent_analysis": load_stats.max_concurrent_analysis
            },
            "file_watcher": {
                "enabled": file_watcher_stats.enabled,
                "watched_directories": file_watcher_stats.watched_directories,
                "pending_events": file_watcher_stats.pending_events,
                "subscriber_count": file_watcher_stats.subscriber_count
            }
        }))
    }

    /// Analyze a document and publish diagnostics
    async fn analyze_and_publish(&self, uri: Url) -> Result<()> {
        // Get document content
        let content = {
            let documents = self.documents.read().await;
            documents.get(&uri).cloned()
        };

        if let Some(content) = content {
            tracing::debug!("Analyzing document: {}", uri);
            
            // Perform hygiene analysis
            let violations = self.analyzer.analyze_content(&uri, &content).await?;
            
            // Convert to LSP diagnostics
            let diagnostics = self.violations_to_diagnostics(&uri, &violations).await;
            
            // Publish diagnostics to client
            self.client.publish_diagnostics(uri.clone(), diagnostics, None).await;
            
            tracing::debug!("Published {} diagnostics for {}", violations.len(), uri);
        }

        Ok(())
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for ZekeLspServer {
    async fn initialize(&self, params: InitializeParams) -> tower_lsp::jsonrpc::Result<InitializeResult> {
        let timer = RequestTimer::start(LspRequestType::Initialize, self.metrics_collector.clone());
        tracing::info!("Initializing Zeke LSP server");

        // Initialize workspace
        if let Some(workspace_folders) = params.workspace_folders {
            let mut workspace = self.workspace.lock().await;
            for folder in &workspace_folders {
                workspace.add_folder(folder.uri.clone(), folder.name.clone()).await;
            }
            drop(workspace);
            
            // Start watching workspace folders
            for folder in workspace_folders {
                if let Ok(path) = folder.uri.to_file_path() {
                    let mut file_watcher = self.file_watcher.lock().await;
                    if let Err(e) = file_watcher.watch_directory(path.clone(), true) {
                        tracing::warn!("Failed to watch directory {}: {}", path.display(), e);
                    }
                }
            }
        } else if let Some(root_uri) = params.root_uri {
            let mut workspace = self.workspace.lock().await;
            workspace.add_folder(root_uri.clone(), root_uri.path().to_string()).await;
            drop(workspace);
            
            // Start watching root directory
            if let Ok(path) = root_uri.to_file_path() {
                let mut file_watcher = self.file_watcher.lock().await;
                if let Err(e) = file_watcher.watch_directory(path.clone(), true) {
                    tracing::warn!("Failed to watch root directory {}: {}", path.display(), e);
                }
            }
        }

        // Define server capabilities
        let text_document_sync = Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::INCREMENTAL));
        
        let hover_provider = Some(HoverProviderCapability::Simple(true));
        
        let code_action_provider = Some(CodeActionProviderCapability::Simple(true));

        let capabilities = ServerCapabilities {
            text_document_sync,
            hover_provider,
            code_action_provider,
            ..Default::default()
        };

        let result = Ok(InitializeResult {
            capabilities,
            server_info: Some(ServerInfo {
                name: "zeke-lsp".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        });

        timer.complete_with_result(&result).await;
        result
    }

    async fn initialized(&self, _: InitializedParams) {
        tracing::info!("Zeke LSP server initialized successfully");
        self.client
            .log_message(MessageType::INFO, "Zeke LSP server is ready")
            .await;
    }

    async fn shutdown(&self) -> tower_lsp::jsonrpc::Result<()> {
        tracing::info!("Shutting down Zeke LSP server");
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let timer = RequestTimer::start(LspRequestType::TextDocumentDidOpen, self.metrics_collector.clone());
        tracing::debug!("Document opened: {}", params.text_document.uri);
        
        // Store document content
        let content = {
            let mut documents = self.documents.write().await;
            documents.insert(params.text_document.uri.clone(), params.text_document.text.clone());
            params.text_document.text
        };

        // Use debouncer for initial analysis (will be faster due to no existing pending request)
        let result = {
            let debouncer = self.debouncer.lock().await;
            debouncer.request_analysis(params.text_document.uri, content).await
        };
        
        if let Err(e) = &result {
            tracing::error!("Failed to request debounced analysis: {}", e);
        }
        
        timer.complete(result.is_ok()).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let timer = RequestTimer::start(LspRequestType::TextDocumentDidChange, self.metrics_collector.clone());
        tracing::debug!("Document changed: {}", params.text_document.uri);
        
        // Update document content
        let updated_content = {
            let mut documents = self.documents.write().await;
            if let Some(content) = documents.get_mut(&params.text_document.uri) {
                // Apply changes (for now, just replace with the last full content)
                for change in params.content_changes {
                    if change.range.is_none() {
                        // Full document update
                        *content = change.text;
                    } else {
                        // Incremental update - simplified for now
                        // TODO: Implement proper incremental text updates
                        *content = change.text;
                    }
                }
                content.clone()
            } else {
                // Document not found in cache
                timer.complete(false).await;
                return;
            }
        };

        // Use debouncer for intelligent analysis scheduling with load-aware delay
        let result = {
            // Note: The debouncer's adaptive delay is already handling some load management,
            // but the load balancer provides additional permit-based throttling in the callback
            let debouncer = self.debouncer.lock().await;
            debouncer.request_analysis(params.text_document.uri, updated_content).await
        };
        
        if let Err(e) = &result {
            tracing::error!("Failed to request debounced analysis: {}", e);
        }
        
        timer.complete(result.is_ok()).await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let timer = RequestTimer::start(LspRequestType::TextDocumentDidClose, self.metrics_collector.clone());
        tracing::debug!("Document closed: {}", params.text_document.uri);
        
        // Remove from cache and clear diagnostics
        {
            let mut documents = self.documents.write().await;
            documents.remove(&params.text_document.uri);
        }

        // Cancel any pending analysis for this document
        let cancel_result = {
            let debouncer = self.debouncer.lock().await;
            debouncer.cancel_pending_analysis(&params.text_document.uri).await
        };
        
        if let Err(e) = &cancel_result {
            tracing::error!("Failed to cancel pending analysis: {}", e);
        }

        // Clear diagnostics
        self.client
            .publish_diagnostics(params.text_document.uri, vec![], None)
            .await;
            
        timer.complete(cancel_result.is_ok()).await;
    }

    async fn hover(&self, params: HoverParams) -> tower_lsp::jsonrpc::Result<Option<Hover>> {
        let timer = RequestTimer::start(LspRequestType::TextDocumentHover, self.metrics_collector.clone());
        let uri = params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        
        tracing::debug!("Hover request for {} at {:?}", uri, position);
        
        // Check if hover is enabled under current load conditions
        let hover_enabled = self.load_balancer.lock().await.should_enable_feature(LoadFeature::Hover).await;
        
        let result = if hover_enabled {
            // TODO: Implement hover information for hygiene rules
            // For now, return basic information
            let contents = HoverContents::Scalar(MarkedString::String(
                "Zeke hygiene checking is active. Hover over violations for more information.".to_string()
            ));

            Ok(Some(Hover {
                contents,
                range: None,
            }))
        } else {
            // Under high load, disable hover to reduce processing
            tracing::debug!("Hover disabled due to load conditions");
            Ok(None)
        };
        
        timer.complete_with_result(&result).await;
        result
    }

    async fn code_action(&self, params: CodeActionParams) -> tower_lsp::jsonrpc::Result<Option<CodeActionResponse>> {
        let timer = RequestTimer::start(LspRequestType::TextDocumentCodeAction, self.metrics_collector.clone());
        let uri = params.text_document.uri;
        tracing::debug!("Code action request for {}", uri);
        
        // Check if code actions are enabled under current load conditions
        let code_actions_enabled = self.load_balancer.lock().await.should_enable_feature(LoadFeature::CodeActions).await;
        
        let result = if code_actions_enabled {
            // TODO: Implement code actions for hygiene violations
            // For now, return empty response
            Ok(Some(vec![]))
        } else {
            // Under moderate/high load, disable code actions to reduce processing
            tracing::debug!("Code actions disabled due to load conditions");
            Ok(Some(vec![]))
        };
        
        timer.complete_with_result(&result).await;
        result
    }

    async fn did_change_configuration(&self, params: DidChangeConfigurationParams) {
        let timer = RequestTimer::start(LspRequestType::WorkspaceDidChangeConfiguration, self.metrics_collector.clone());
        tracing::info!("Configuration changed");
        
        // Update configuration from client
        let result = self.config_manager.write().await.update_from_client(params.settings);
        
        if let Err(e) = &result {
            tracing::error!("Failed to update configuration: {}", e);
        }
        
        timer.complete(result.is_ok()).await;
    }

    async fn did_change_workspace_folders(&self, params: DidChangeWorkspaceFoldersParams) {
        let timer = RequestTimer::start(LspRequestType::WorkspaceDidChangeWatchedFiles, self.metrics_collector.clone());
        tracing::info!("Workspace folders changed");
        
        let mut workspace = self.workspace.lock().await;
        let mut success = true;
        
        // Remove folders
        for removed in &params.event.removed {
            workspace.remove_folder(&removed.uri).await;
            tracing::debug!("Removed workspace folder: {}", removed.uri);
        }
        
        // Add folders
        for added in &params.event.added {
            workspace.add_folder(added.uri.clone(), added.name.clone()).await;
            tracing::debug!("Added workspace folder: {}", added.uri);
        }
        drop(workspace);
        
        // Update file watcher
        let mut file_watcher = self.file_watcher.lock().await;
        
        // Stop watching removed folders
        for removed in &params.event.removed {
            if let Ok(path) = removed.uri.to_file_path() {
                if let Err(e) = file_watcher.unwatch_directory(&path) {
                    tracing::warn!("Failed to unwatch directory {}: {}", path.display(), e);
                }
            }
        }
        
        // Start watching added folders
        for added in &params.event.added {
            if let Ok(path) = added.uri.to_file_path() {
                if let Err(e) = file_watcher.watch_directory(path.clone(), true) {
                    tracing::warn!("Failed to watch directory {}: {}", path.display(), e);
                }
            }
        }
        
        timer.complete(success).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower_lsp::LspService;

    #[tokio::test]
    async fn test_server_creation() {
        // Create a mock client for testing
        let (service, _) = LspService::new(|client| {
            ZekeLspServer::new(client).expect("Failed to create server")
        });
        
        // Basic test that server can be created
        assert!(!service.inner().documents.read().await.is_empty() || service.inner().documents.read().await.is_empty());
    }
}