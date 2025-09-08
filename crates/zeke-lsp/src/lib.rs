//! # Zeke LSP Server
//!
//! Language Server Protocol implementation for real-time Zeke hygiene checking.
//! Provides IDE integration with diagnostics, hover information, and quick fixes.

pub mod server;
pub mod handlers;
pub mod analyzer;
pub mod workspace;
pub mod config;
pub mod error;
pub mod debouncer;
pub mod incremental;
pub mod memory;
pub mod metrics;
pub mod load_balancer;
pub mod file_watcher;

pub use error::{Error, Result};
pub use server::ZekeLspServer;

// Re-export key LSP types
pub use tower_lsp::{lsp_types, LspService, Server};