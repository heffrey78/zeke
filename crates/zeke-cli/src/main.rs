//! # Zeke CLI
//!
//! Command-line interface for the Zeke documentation-first development system.

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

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

    // Setup logging
    let level = if cli.verbose { Level::DEBUG } else { Level::INFO };
    let subscriber = FmtSubscriber::builder()
        .with_max_level(level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    match cli.command {
        Commands::Init => {
            info!("Initializing new Zeke project...");
            // TODO: Implement project initialization
            println!("Zeke project initialization - Coming soon!");
        }
        Commands::Analyze { path } => {
            info!("Analyzing code at: {}", path);
            // TODO: Implement code analysis
            println!("Code analysis for {} - Coming soon!", path);
        }
        Commands::Check => {
            info!("Checking code hygiene...");
            // TODO: Implement hygiene checking
            println!("Code hygiene check - Coming soon!");
        }
        Commands::Version => {
            println!("Zeke v{}", zeke_core::VERSION);
        }
    }

    Ok(())
}