//! Naming pattern analysis module
//!
//! This module provides comprehensive naming pattern analysis for code hygiene,
//! including forbidden suffix/prefix detection and convention-based analysis.

pub mod forbidden_suffix_analyzer;
pub mod debug_prefix_analyzer;
pub mod convention_analyzer;

#[cfg(test)]
mod tests;

// Re-export the main analyzers
pub use forbidden_suffix_analyzer::{ForbiddenSuffixAnalyzer, ForbiddenSuffixConfig};
pub use debug_prefix_analyzer::{DebugPrefixAnalyzer, DebugPrefixConfig};
pub use convention_analyzer::{ConventionAnalyzer, NamingConvention, ConventionConfig};