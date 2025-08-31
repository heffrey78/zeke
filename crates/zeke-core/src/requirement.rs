//! Requirement definitions and management.

use crate::types::{ComponentId, Metadata};
use serde::{Deserialize, Serialize};

/// Represents a requirement in the Zeke system
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Requirement {
    pub id: String,
    pub title: String,
    pub description: String,
    pub requirement_type: RequirementType,
    pub priority: Priority,
    pub status: RequirementStatus,
    pub metadata: Metadata,
}

/// Types of requirements
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequirementType {
    Functional,
    NonFunctional,
    Technical,
    Business,
    Interface,
}

/// Priority levels for requirements
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority {
    P0, // Critical
    P1, // High
    P2, // Medium
    P3, // Low
}

/// Status of a requirement
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequirementStatus {
    Draft,
    Approved,
    InProgress,
    Implemented,
    Tested,
    Complete,
}