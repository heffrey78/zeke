//! Example analyzer implementations demonstrating the pluggable analyzer interface
//!
//! This module contains example analyzers that showcase different patterns and
//! techniques for creating custom analyzers using the Zeke hygiene system.

pub mod simple_analyzer;
pub mod naming_analyzer;
pub mod complexity_analyzer;
pub mod security_analyzer;

// Re-export examples for easy access
pub use simple_analyzer::SimpleAnalyzer;
pub use naming_analyzer::NamingAnalyzer;
pub use complexity_analyzer::{ComplexityAnalyzer, ComplexityThresholds};
pub use security_analyzer::{SecurityAnalyzer, SecurityPatterns};