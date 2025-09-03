//! Integration tests for Zeke system
//!
//! These tests verify cross-component interactions using real dependencies
//! including Qdrant vector database, Tree-sitter AST parsing, and GraphQL schemas.

mod common;
mod qdrant;
mod schema;
mod ast;
mod search;

pub use common::*;