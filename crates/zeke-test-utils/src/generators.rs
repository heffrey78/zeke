//! Property-based test generators using proptest

use zeke_core::{
    component::{Component, ComponentType},
    requirement::{Requirement, RequirementType, Priority, RequirementStatus},
    types::{ComponentId, Metadata, Version},
};
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use std::collections::HashMap;
use chrono::{DateTime, Utc, TimeZone};
use uuid::Uuid;

/// Strategy for generating ComponentId
pub fn component_id_strategy() -> impl Strategy<Value = ComponentId> {
    Just(()).prop_map(|_| ComponentId(Uuid::new_v4()))
}

/// Strategy for generating Version
pub fn version_strategy() -> impl Strategy<Value = Version> {
    (0u32..10, 0u32..100, 0u32..1000).prop_map(|(major, minor, patch)| Version {
        major,
        minor,
        patch,
    })
}

/// Strategy for generating ComponentType
pub fn component_type_strategy() -> impl Strategy<Value = ComponentType> {
    prop_oneof![
        Just(ComponentType::Function),
        Just(ComponentType::Class),
        Just(ComponentType::Module),
        Just(ComponentType::Interface),
        Just(ComponentType::Type),
    ]
}

/// Strategy for generating RequirementType
pub fn requirement_type_strategy() -> impl Strategy<Value = RequirementType> {
    prop_oneof![
        Just(RequirementType::Functional),
        Just(RequirementType::NonFunctional),
        Just(RequirementType::Technical),
        Just(RequirementType::Business),
        Just(RequirementType::Interface),
    ]
}

/// Strategy for generating Priority
pub fn priority_strategy() -> impl Strategy<Value = Priority> {
    prop_oneof![
        Just(Priority::P0),
        Just(Priority::P1),
        Just(Priority::P2),
        Just(Priority::P3),
    ]
}

/// Strategy for generating RequirementStatus
pub fn requirement_status_strategy() -> impl Strategy<Value = RequirementStatus> {
    prop_oneof![
        Just(RequirementStatus::Draft),
        Just(RequirementStatus::Approved),
        Just(RequirementStatus::InProgress),
        Just(RequirementStatus::Implemented),
        Just(RequirementStatus::Tested),
        Just(RequirementStatus::Complete),
    ]
}

/// Strategy for generating DateTime<Utc>
pub fn datetime_strategy() -> impl Strategy<Value = DateTime<Utc>> {
    (0i64..=2_147_483_647).prop_map(|timestamp| Utc.timestamp_opt(timestamp, 0).unwrap())
}

/// Strategy for generating a HashMap<String, String>
pub fn string_map_strategy() -> impl Strategy<Value = HashMap<String, String>> {
    prop::collection::hash_map(
        "[a-zA-Z][a-zA-Z0-9_]{0,19}",  // Keys: valid identifiers
        "[a-zA-Z0-9 ._-]{1,100}",      // Values: reasonable strings
        0..10,                          // 0 to 10 entries
    )
}

/// Strategy for generating Vec<String> (tags)
pub fn tags_strategy() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec(
        "[a-zA-Z][a-zA-Z0-9_-]{0,19}", // Valid tag names
        0..10,                          // 0 to 10 tags
    )
}

/// Strategy for generating Metadata
pub fn metadata_strategy() -> impl Strategy<Value = Metadata> {
    (
        tags_strategy(),
        string_map_strategy(),
        datetime_strategy(),
        datetime_strategy(),
    )
        .prop_map(|(tags, attributes, created_at, updated_at)| Metadata {
            tags,
            attributes,
            created_at,
            updated_at: if updated_at >= created_at { updated_at } else { created_at },
        })
}

/// Strategy for generating Component
pub fn component_strategy() -> impl Strategy<Value = Component> {
    (
        component_id_strategy(),
        "[a-zA-Z][a-zA-Z0-9_]{0,49}",  // Valid component names
        version_strategy(),
        component_type_strategy(),
        metadata_strategy(),
    )
        .prop_map(|(id, name, version, component_type, metadata)| Component {
            id,
            name,
            version,
            component_type,
            metadata,
        })
}

/// Strategy for generating requirement IDs
pub fn requirement_id_strategy() -> impl Strategy<Value = String> {
    "REQ-[0-9]{4}-(FUNC|NFUNC|TECH|BUS|INTF)-[0-9]{2}"
}

/// Strategy for generating Requirement
pub fn requirement_strategy() -> impl Strategy<Value = Requirement> {
    (
        requirement_id_strategy(),
        "[A-Za-z][A-Za-z0-9 ]{10,99}",  // Title: 10-100 chars
        "[A-Za-z][A-Za-z0-9 .,!?]{20,500}", // Description: 20-500 chars
        requirement_type_strategy(),
        priority_strategy(),
        requirement_status_strategy(),
        metadata_strategy(),
    )
        .prop_map(|(id, title, description, requirement_type, priority, status, metadata)| {
            Requirement {
                id,
                title,
                description,
                requirement_type,
                priority,
                status,
                metadata,
            }
        })
}

/// Strategy for generating lists of components
pub fn component_list_strategy() -> impl Strategy<Value = Vec<Component>> {
    prop::collection::vec(component_strategy(), 0..20)
}

/// Strategy for generating lists of requirements
pub fn requirement_list_strategy() -> impl Strategy<Value = Vec<Requirement>> {
    prop::collection::vec(requirement_strategy(), 0..20)
}

/// Strategy for generating realistic component names
pub fn realistic_component_name_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        "get[A-Z][a-zA-Z0-9]{1,20}",     // getters
        "set[A-Z][a-zA-Z0-9]{1,20}",     // setters
        "create[A-Z][a-zA-Z0-9]{1,20}",  // creators
        "update[A-Z][a-zA-Z0-9]{1,20}",  // updaters
        "delete[A-Z][a-zA-Z0-9]{1,20}",  // deleters
        "validate[A-Z][a-zA-Z0-9]{1,20}", // validators
        "[a-z][a-zA-Z0-9]{1,20}Utils",   // utilities
        "[A-Z][a-zA-Z0-9]{1,20}Manager", // managers
        "[A-Z][a-zA-Z0-9]{1,20}Service", // services
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::test_runner::TestRunner;

    proptest! {
        #[test]
        fn component_id_strategy_generates_valid_ids(id in component_id_strategy()) {
            // ComponentId should always be valid UUID v4
            assert_eq!(id.0.get_version(), Some(uuid::Version::Random));
            assert_ne!(id.0, Uuid::nil()); // Should not be nil UUID
        }

        #[test]
        fn version_strategy_generates_valid_versions(version in version_strategy()) {
            // All version parts should be within expected ranges
            assert!(version.major < 10);
            assert!(version.minor < 100);
            assert!(version.patch < 1000);
        }

        #[test]
        fn metadata_strategy_generates_consistent_dates(metadata in metadata_strategy()) {
            // updated_at should be >= created_at
            assert!(metadata.updated_at >= metadata.created_at);
        }

        #[test]
        fn component_strategy_generates_valid_components(component in component_strategy()) {
            // Component should have non-empty name
            assert!(!component.name.is_empty());
            // Metadata dates should be consistent
            assert!(component.metadata.updated_at >= component.metadata.created_at);
        }

        #[test]
        fn requirement_strategy_generates_valid_requirements(req in requirement_strategy()) {
            // Requirement should have valid structure
            assert!(!req.id.is_empty());
            assert!(!req.title.is_empty());
            assert!(!req.description.is_empty());
            assert!(req.metadata.updated_at >= req.metadata.created_at);
        }
    }

    #[test]
    fn can_generate_component_lists() {
        let mut runner = TestRunner::default();
        let strategy = component_list_strategy();
        
        for _ in 0..10 {
            let components = strategy.new_tree(&mut runner).unwrap().current();
            assert!(components.len() <= 20);
        }
    }

    #[test]
    fn realistic_names_are_valid() {
        let mut runner = TestRunner::default();
        let strategy = realistic_component_name_strategy();
        
        for _ in 0..10 {
            let name = strategy.new_tree(&mut runner).unwrap().current();
            assert!(!name.is_empty());
            assert!(name.len() <= 50); // Reasonable length
            // Should not contain invalid characters for identifiers
            assert!(!name.contains(' '));
            assert!(!name.contains('-'));
        }
    }
}