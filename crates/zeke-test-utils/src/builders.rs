//! Test data builders for creating valid test data structures

use zeke_core::{
    component::{Component, ComponentType},
    requirement::{Requirement, RequirementType, Priority, RequirementStatus},
    types::{ComponentId, Metadata, Version},
};
use std::collections::HashMap;
use chrono::{DateTime, Utc};

/// Builder for creating test Component instances
#[derive(Debug, Clone)]
pub struct ComponentBuilder {
    id: Option<ComponentId>,
    name: Option<String>,
    version: Option<Version>,
    component_type: Option<ComponentType>,
    metadata: Option<Metadata>,
}

impl ComponentBuilder {
    pub fn new() -> Self {
        Self {
            id: None,
            name: None,
            version: None,
            component_type: None,
            metadata: None,
        }
    }

    pub fn with_id(mut self, id: ComponentId) -> Self {
        self.id = Some(id);
        self
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn with_version(mut self, major: u32, minor: u32, patch: u32) -> Self {
        self.version = Some(Version { major, minor, patch });
        self
    }

    pub fn with_component_type(mut self, component_type: ComponentType) -> Self {
        self.component_type = Some(component_type);
        self
    }

    pub fn with_metadata(mut self, metadata: Metadata) -> Self {
        self.metadata = Some(metadata);
        self
    }

    pub fn build(self) -> Component {
        let now = Utc::now();
        Component {
            id: self.id.unwrap_or_default(),
            name: self.name.unwrap_or_else(|| "test_component".to_string()),
            version: self.version.unwrap_or(Version { major: 1, minor: 0, patch: 0 }),
            component_type: self.component_type.unwrap_or(ComponentType::Function),
            metadata: self.metadata.unwrap_or(Metadata {
                tags: vec!["test".to_string()],
                attributes: HashMap::new(),
                created_at: now,
                updated_at: now,
            }),
        }
    }
}

impl Default for ComponentBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for creating test Requirement instances
#[derive(Debug, Clone)]
pub struct RequirementBuilder {
    id: Option<String>,
    title: Option<String>,
    description: Option<String>,
    requirement_type: Option<RequirementType>,
    priority: Option<Priority>,
    status: Option<RequirementStatus>,
    metadata: Option<Metadata>,
}

impl RequirementBuilder {
    pub fn new() -> Self {
        Self {
            id: None,
            title: None,
            description: None,
            requirement_type: None,
            priority: None,
            status: None,
            metadata: None,
        }
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_type(mut self, requirement_type: RequirementType) -> Self {
        self.requirement_type = Some(requirement_type);
        self
    }

    pub fn with_priority(mut self, priority: Priority) -> Self {
        self.priority = Some(priority);
        self
    }

    pub fn with_status(mut self, status: RequirementStatus) -> Self {
        self.status = Some(status);
        self
    }

    pub fn with_metadata(mut self, metadata: Metadata) -> Self {
        self.metadata = Some(metadata);
        self
    }

    pub fn build(self) -> Requirement {
        let now = Utc::now();
        Requirement {
            id: self.id.unwrap_or_else(|| "REQ-TEST-001".to_string()),
            title: self.title.unwrap_or_else(|| "Test Requirement".to_string()),
            description: self.description.unwrap_or_else(|| "Test requirement description".to_string()),
            requirement_type: self.requirement_type.unwrap_or(RequirementType::Functional),
            priority: self.priority.unwrap_or(Priority::P2),
            status: self.status.unwrap_or(RequirementStatus::Draft),
            metadata: self.metadata.unwrap_or(Metadata {
                tags: vec!["test".to_string()],
                attributes: HashMap::new(),
                created_at: now,
                updated_at: now,
            }),
        }
    }
}

impl Default for RequirementBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for creating test Metadata instances
#[derive(Debug, Clone)]
pub struct MetadataBuilder {
    tags: Vec<String>,
    attributes: HashMap<String, String>,
    created_at: Option<DateTime<Utc>>,
    updated_at: Option<DateTime<Utc>>,
}

impl MetadataBuilder {
    pub fn new() -> Self {
        Self {
            tags: Vec::new(),
            attributes: HashMap::new(),
            created_at: None,
            updated_at: None,
        }
    }

    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.tags = tags;
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    pub fn with_attribute(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    pub fn with_created_at(mut self, created_at: DateTime<Utc>) -> Self {
        self.created_at = Some(created_at);
        self
    }

    pub fn with_updated_at(mut self, updated_at: DateTime<Utc>) -> Self {
        self.updated_at = Some(updated_at);
        self
    }

    pub fn build(self) -> Metadata {
        let now = Utc::now();
        Metadata {
            tags: self.tags,
            attributes: self.attributes,
            created_at: self.created_at.unwrap_or(now),
            updated_at: self.updated_at.unwrap_or(now),
        }
    }
}

impl Default for MetadataBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_builder_creates_valid_component() {
        let component = ComponentBuilder::new()
            .with_name("test_function")
            .with_version(2, 1, 0)
            .with_component_type(ComponentType::Function)
            .build();

        assert_eq!(component.name, "test_function");
        assert_eq!(component.version.major, 2);
        assert_eq!(component.version.minor, 1);
        assert_eq!(component.version.patch, 0);
        assert_eq!(component.component_type, ComponentType::Function);
    }

    #[test]
    fn requirement_builder_creates_valid_requirement() {
        let requirement = RequirementBuilder::new()
            .with_id("REQ-TEST-123")
            .with_title("Test Requirement")
            .with_type(RequirementType::Technical)
            .with_priority(Priority::P0)
            .with_status(RequirementStatus::Approved)
            .build();

        assert_eq!(requirement.id, "REQ-TEST-123");
        assert_eq!(requirement.title, "Test Requirement");
        assert_eq!(requirement.requirement_type, RequirementType::Technical);
        assert_eq!(requirement.priority, Priority::P0);
        assert_eq!(requirement.status, RequirementStatus::Approved);
    }
}