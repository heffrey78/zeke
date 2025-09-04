//! # Zeke CLI
//!
//! Command-line interface for the Zeke documentation-first development system.

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::info;
use zeke_core::{
    logging_config::{LoggingConfig, presets},
    middleware::CliCorrelationMiddleware,
};

/// Zeke: Documentation-first development system
#[derive(Parser)]
#[command(author, version, about, long_about = None)]
#[command(name = "zeke")]
struct Cli {
    /// Enable verbose logging
    #[arg(short, long)]
    verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new Zeke project
    Init,
    /// Analyze code structure and generate documentation
    Analyze {
        /// Path to analyze
        path: String,
    },
    /// Validate code hygiene rules
    Check,
    /// Show version information
    Version,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Setup configurable logging
    let logging_config = if cli.verbose {
        presets::development()
    } else {
        LoggingConfig::from_env()
    };
    
    logging_config.init().map_err(|e| anyhow::anyhow!("Failed to initialize logging: {}", e))?;

    match cli.command {
        Commands::Init => {
            let middleware = CliCorrelationMiddleware::new("init");
            middleware.execute(|| {
                Box::pin(async {
                    info!("Initializing new Zeke project...");
                    // TODO: Implement project initialization
                    println!("Zeke project initialization - Coming soon!");
                })
            }).await;
        }
        Commands::Analyze { path } => {
            let middleware = CliCorrelationMiddleware::new("analyze");
            middleware.execute(|| {
                Box::pin(async move {
                    info!("Analyzing code at: {}", path);
                    // TODO: Implement code analysis
                    println!("Code analysis for {} - Coming soon!", path);
                })
            }).await;
        }
        Commands::Check => {
            let middleware = CliCorrelationMiddleware::new("check");
            middleware.execute(|| {
                Box::pin(async {
                    info!("Checking code hygiene...");
                    // TODO: Implement hygiene checking
                    println!("Code hygiene check - Coming soon!");
                })
            }).await;
        }
        Commands::Version => {
            let middleware = CliCorrelationMiddleware::new("version");
            middleware.execute(|| {
                Box::pin(async {
                    println!("Zeke v{}", zeke_core::VERSION);
                })
            }).await;
        }
    }

    Ok(())
}