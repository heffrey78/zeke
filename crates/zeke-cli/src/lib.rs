//! # Zeke CLI Library
//!
//! Shared functionality for the Zeke command-line interface.

pub mod commands;
pub mod config;
pub mod utils;
pub mod workflow;

pub use zeke_core::{Error, Result};

#[cfg(test)]
mod tests {
    #[test]
    fn test_placeholder() {
        // Placeholder test to ensure crate compiles
        assert_eq!(2 + 2, 4);
    }
}