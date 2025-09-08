//! Zeke LSP Server Binary
//!
//! Language Server Protocol implementation for real-time Zeke hygiene checking.

use tokio::io::{stdin, stdout};
use tower_lsp::{LspService, Server};
use tracing::info;
use tracing_subscriber::EnvFilter;

use zeke_lsp::{ZekeLspServer, Error, Result};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    init_logging()?;
    
    info!("Starting Zeke LSP Server v{}", env!("CARGO_PKG_VERSION"));
    
    // Create LSP service
    let (service, socket) = LspService::build(|client| {
        ZekeLspServer::new(client).expect("Failed to create LSP server")
    })
    .finish();

    // Start the server
    info!("LSP server listening on stdin/stdout");
    Server::new(stdin(), stdout(), socket)
        .serve(service)
        .await;

    info!("Zeke LSP Server shutting down");
    Ok(())
}

/// Initialize logging with environment-based configuration
fn init_logging() -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new("zeke_lsp=info,tower_lsp=warn"))
        .map_err(|e| Error::Protocol(format!("Failed to initialize logging filter: {}", e)))?;

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .json()
        .init();

    Ok(())
}

