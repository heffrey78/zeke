//! Component definitions and management.

use crate::types::{ComponentId, Metadata, Version};
use serde::{Deserialize, Serialize};

/// Represents a code component in the Zeke system
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Component {
    pub id: ComponentId,
    pub name: String,
    pub version: Version,
    pub component_type: ComponentType,
    pub metadata: Metadata,
}

/// Types of components that Zeke can manage
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComponentType {
    Function,
    Class,
    Module,
    Interface,
    Type,
}