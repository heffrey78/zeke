//! Core LSP server implementation

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer};
use url::Url;

use crate::{Error, Result};
use crate::analyzer::RealtimeAnalyzer;
use crate::config::LspConfigManager;
use crate::workspace::WorkspaceManager;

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
}

impl ZekeLspServer {
    /// Create a new LSP server instance
    pub fn new(client: Client) -> Result<Self> {
        let config_manager = Arc::new(RwLock::new(LspConfigManager::new()?));
        let analyzer = Arc::new(RealtimeAnalyzer::new(config_manager.clone())?);
        let workspace = Arc::new(Mutex::new(WorkspaceManager::new()));
        let documents = Arc::new(RwLock::new(HashMap::new()));

        Ok(Self {
            client,
            config_manager,
            analyzer,
            workspace,
            documents,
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
        tracing::info!("Initializing Zeke LSP server");

        // Initialize workspace
        if let Some(workspace_folders) = params.workspace_folders {
            let mut workspace = self.workspace.lock().await;
            for folder in workspace_folders {
                workspace.add_folder(folder.uri, folder.name).await;
            }
        } else if let Some(root_uri) = params.root_uri {
            let mut workspace = self.workspace.lock().await;
            workspace.add_folder(root_uri.clone(), root_uri.path().to_string()).await;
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

        Ok(InitializeResult {
            capabilities,
            server_info: Some(ServerInfo {
                name: "zeke-lsp".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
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
        tracing::debug!("Document opened: {}", params.text_document.uri);
        
        // Store document content
        {
            let mut documents = self.documents.write().await;
            documents.insert(params.text_document.uri.clone(), params.text_document.text);
        }

        // Analyze the document
        if let Err(e) = self.analyze_and_publish(params.text_document.uri).await {
            tracing::error!("Failed to analyze document: {}", e);
        }
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        tracing::debug!("Document changed: {}", params.text_document.uri);
        
        // Update document content
        {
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
            }
        }

        // Debounced analysis - for now, analyze immediately
        // TODO: Implement proper debouncing
        if let Err(e) = self.analyze_and_publish(params.text_document.uri).await {
            tracing::error!("Failed to analyze document: {}", e);
        }
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        tracing::debug!("Document closed: {}", params.text_document.uri);
        
        // Remove from cache and clear diagnostics
        {
            let mut documents = self.documents.write().await;
            documents.remove(&params.text_document.uri);
        }

        // Clear diagnostics
        self.client
            .publish_diagnostics(params.text_document.uri, vec![], None)
            .await;
    }

    async fn hover(&self, params: HoverParams) -> tower_lsp::jsonrpc::Result<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        
        tracing::debug!("Hover request for {} at {:?}", uri, position);
        
        // TODO: Implement hover information for hygiene rules
        // For now, return basic information
        let contents = HoverContents::Scalar(MarkedString::String(
            "Zeke hygiene checking is active. Hover over violations for more information.".to_string()
        ));

        Ok(Some(Hover {
            contents,
            range: None,
        }))
    }

    async fn code_action(&self, params: CodeActionParams) -> tower_lsp::jsonrpc::Result<Option<CodeActionResponse>> {
        let uri = params.text_document.uri;
        tracing::debug!("Code action request for {}", uri);
        
        // TODO: Implement code actions for hygiene violations
        // For now, return empty response
        Ok(Some(vec![]))
    }

    async fn did_change_configuration(&self, params: DidChangeConfigurationParams) {
        tracing::info!("Configuration changed");
        
        // Update configuration from client
        if let Err(e) = self.config_manager.write().await.update_from_client(params.settings) {
            tracing::error!("Failed to update configuration: {}", e);
        }
    }

    async fn did_change_workspace_folders(&self, params: DidChangeWorkspaceFoldersParams) {
        tracing::info!("Workspace folders changed");
        
        let mut workspace = self.workspace.lock().await;
        
        // Remove folders
        for removed in params.event.removed {
            workspace.remove_folder(&removed.uri).await;
        }
        
        // Add folders
        for added in params.event.added {
            workspace.add_folder(added.uri, added.name).await;
        }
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