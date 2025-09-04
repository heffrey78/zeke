//! # Demo: Advanced Zeke Features
//!
//! This demo shows advanced usage of the Zeke system including correlation IDs, tracing,
//! and middleware integration.

use anyhow::Result;
use zeke_core::{
    logging::{CorrelationId, CorrelationContext},
    middleware::CliCorrelationMiddleware,
    tracing::{TracingConfig, init_tracing},
};

fn main() -> Result<()> {
    println!("Zeke Advanced Features Demo");
    println!("==========================");
    
    // Initialize tracing
    let tracing_config = TracingConfig::default();
    init_tracing(tracing_config).map_err(|e| anyhow::anyhow!("Failed to init tracing: {}", e))?;
    
    // Demo correlation ID usage
    demo_correlation_ids()?;
    
    // Demo middleware integration
    tokio::runtime::Runtime::new()?.block_on(demo_middleware())?;
    
    println!("\nDemo completed successfully!");
    Ok(())
}

fn demo_correlation_ids() -> Result<()> {
    println!("\n--- Correlation ID Demo ---");
    
    // Generate a correlation ID
    let correlation_id = CorrelationId::new();
    println!("Generated correlation ID: {}", correlation_id);
    
    // Set it in the context
    CorrelationContext::set(correlation_id.clone());
    
    // Verify it's retrievable
    if let Some(retrieved_id) = CorrelationContext::get() {
        println!("Retrieved correlation ID: {}", retrieved_id);
        assert_eq!(correlation_id, retrieved_id);
    }
    
    // Demo scoped execution
    let result = CorrelationContext::with_id(CorrelationId::new(), || {
        let scoped_id = CorrelationContext::get();
        println!("Scoped correlation ID: {:?}", scoped_id);
        "scoped_result"
    });
    
    println!("Scoped execution result: {}", result);
    
    Ok(())
}

async fn demo_middleware() -> Result<()> {
    println!("\n--- Middleware Demo ---");
    
    // Create CLI middleware
    let middleware = CliCorrelationMiddleware::new("demo_command");
    
    // Execute with middleware
    middleware.execute(|| {
        Box::pin(async {
            println!("Executing command with correlation ID middleware");
            
            // Check that correlation ID is available
            if let Some(correlation_id) = CorrelationContext::get() {
                println!("Command correlation ID: {}", correlation_id);
            }
            
            // Simulate some work
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            println!("Command execution completed");
        })
    }).await;
    
    Ok(())
}