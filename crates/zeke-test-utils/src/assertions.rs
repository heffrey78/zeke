//! Custom assertion helpers for Zeke testing

use zeke_core::{
    component::{Component, ComponentType},
    requirement::{Requirement, RequirementType, Priority, RequirementStatus},
    types::{Metadata, Version},
};

/// Assert that a component has valid structure
pub fn assert_valid_component(component: &Component) {
    assert!(!component.name.is_empty(), "Component name should not be empty");
    // Version numbers are u32, so they're always non-negative
    assert!(
        component.metadata.updated_at >= component.metadata.created_at,
        "Updated timestamp should be >= created timestamp"
    );
}

/// Assert that a requirement has valid structure
pub fn assert_valid_requirement(requirement: &Requirement) {
    assert!(!requirement.id.is_empty(), "Requirement ID should not be empty");
    assert!(!requirement.title.is_empty(), "Requirement title should not be empty");
    assert!(!requirement.description.is_empty(), "Requirement description should not be empty");
    assert!(
        requirement.metadata.updated_at >= requirement.metadata.created_at,
        "Updated timestamp should be >= created timestamp"
    );
}

/// Assert that metadata has consistent timestamps
pub fn assert_valid_metadata(metadata: &Metadata) {
    assert!(
        metadata.updated_at >= metadata.created_at,
        "Updated timestamp ({:?}) should be >= created timestamp ({:?})",
        metadata.updated_at,
        metadata.created_at
    );
}

/// Assert that two versions are semantically ordered
pub fn assert_version_order(older: &Version, newer: &Version) {
    let older_tuple = (older.major, older.minor, older.patch);
    let newer_tuple = (newer.major, newer.minor, newer.patch);
    assert!(
        older_tuple <= newer_tuple,
        "Version {:?} should be <= {:?}",
        older_tuple,
        newer_tuple
    );
}

/// Assert that a collection contains unique IDs
pub fn assert_unique_component_ids(components: &[Component]) {
    let mut ids = std::collections::HashSet::new();
    for component in components {
        assert!(
            ids.insert(&component.id),
            "Duplicate component ID found: {:?}",
            component.id
        );
    }
}

/// Assert that requirement priorities are properly ordered
pub fn assert_priority_order(requirements: &[&Requirement]) {
    for window in requirements.windows(2) {
        assert!(
            window[0].priority <= window[1].priority,
            "Requirements should be ordered by priority: {:?} <= {:?}",
            window[0].priority,
            window[1].priority
        );
    }
}

/// Assert that a requirement ID follows the expected format
pub fn assert_valid_requirement_id(id: &str) {
    let re = regex::Regex::new(r"^REQ-\d{4}-(FUNC|NFUNC|TECH|BUS|INTF)-\d{2}$").unwrap();
    assert!(
        re.is_match(id),
        "Requirement ID '{}' should match format REQ-XXXX-TYPE-XX",
        id
    );
}

/// Assert that two JSON values are equivalent (ignoring order)
pub fn assert_json_equivalent(actual: &serde_json::Value, expected: &serde_json::Value) {
    match (actual, expected) {
        (serde_json::Value::Object(actual_map), serde_json::Value::Object(expected_map)) => {
            assert_eq!(
                actual_map.len(),
                expected_map.len(),
                "JSON objects have different numbers of keys"
            );
            for (key, expected_value) in expected_map {
                let actual_value = actual_map.get(key).unwrap_or_else(|| {
                    panic!("Missing key '{}' in actual JSON", key)
                });
                assert_json_equivalent(actual_value, expected_value);
            }
        }
        (serde_json::Value::Array(actual_arr), serde_json::Value::Array(expected_arr)) => {
            assert_eq!(
                actual_arr.len(),
                expected_arr.len(),
                "JSON arrays have different lengths"
            );
            for (actual_item, expected_item) in actual_arr.iter().zip(expected_arr.iter()) {
                assert_json_equivalent(actual_item, expected_item);
            }
        }
        _ => {
            assert_eq!(actual, expected, "JSON values are not equal");
        }
    }
}

/// Assert that a duration is within expected bounds
pub fn assert_duration_within_bounds(
    actual: std::time::Duration,
    expected: std::time::Duration,
    tolerance_percent: f64,
) {
    let tolerance = expected.as_nanos() as f64 * (tolerance_percent / 100.0);
    let lower_bound = expected.as_nanos() as f64 - tolerance;
    let upper_bound = expected.as_nanos() as f64 + tolerance;
    let actual_nanos = actual.as_nanos() as f64;

    assert!(
        actual_nanos >= lower_bound && actual_nanos <= upper_bound,
        "Duration {:?} is not within {}% of expected {:?}",
        actual,
        tolerance_percent,
        expected
    );
}

/// Assert that two floating-point vectors are approximately equal
pub fn assert_vectors_approx_equal(actual: &[f32], expected: &[f32], epsilon: f32) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "Vectors have different lengths: {} vs {}",
        actual.len(),
        expected.len()
    );

    for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        assert!(
            (a - e).abs() < epsilon,
            "Vectors differ at index {}: {} vs {} (diff: {})",
            i,
            a,
            e,
            (a - e).abs()
        );
    }
}

/// Assert that a result is an error with specific message
pub fn assert_error_contains<T, E>(result: &Result<T, E>, expected_message: &str)
where
    E: std::fmt::Display,
{
    match result {
        Ok(_) => panic!("Expected error but got Ok"),
        Err(e) => {
            let error_message = e.to_string();
            assert!(
                error_message.contains(expected_message),
                "Error message '{}' does not contain '{}'",
                error_message,
                expected_message
            );
        }
    }
}

/// Macro for asserting that an async operation completes within a timeout
#[macro_export]
macro_rules! assert_completes_within {
    ($timeout:expr, $operation:expr) => {{
        use tokio::time::{timeout, Duration};
        let result = timeout($timeout, $operation).await;
        assert!(
            result.is_ok(),
            "Operation did not complete within {:?}",
            $timeout
        );
        result.unwrap()
    }};
}

/// Macro for asserting that collections have expected sizes
#[macro_export]
macro_rules! assert_collection_sizes {
    ($($collection:expr => $expected_size:expr),+ $(,)?) => {
        $(
            assert_eq!(
                $collection.len(),
                $expected_size,
                "Collection has size {} but expected {}",
                $collection.len(),
                $expected_size
            );
        )+
    };
}

/// Fluent assertion builder for components
pub struct ComponentAssertion<'a> {
    component: &'a Component,
}

impl<'a> ComponentAssertion<'a> {
    pub fn new(component: &'a Component) -> Self {
        Self { component }
    }

    pub fn has_name(self, expected_name: &str) -> Self {
        assert_eq!(self.component.name, expected_name);
        self
    }

    pub fn has_version(self, major: u32, minor: u32, patch: u32) -> Self {
        assert_eq!(self.component.version.major, major);
        assert_eq!(self.component.version.minor, minor);
        assert_eq!(self.component.version.patch, patch);
        self
    }

    pub fn has_type(self, expected_type: ComponentType) -> Self {
        assert_eq!(self.component.component_type, expected_type);
        self
    }

    pub fn has_tag(self, tag: &str) -> Self {
        assert!(
            self.component.metadata.tags.contains(&tag.to_string()),
            "Component does not have tag '{}'",
            tag
        );
        self
    }

    pub fn is_valid(self) -> Self {
        assert_valid_component(self.component);
        self
    }
}

/// Fluent assertion builder for requirements
pub struct RequirementAssertion<'a> {
    requirement: &'a Requirement,
}

impl<'a> RequirementAssertion<'a> {
    pub fn new(requirement: &'a Requirement) -> Self {
        Self { requirement }
    }

    pub fn has_id(self, expected_id: &str) -> Self {
        assert_eq!(self.requirement.id, expected_id);
        self
    }

    pub fn has_priority(self, expected_priority: Priority) -> Self {
        assert_eq!(self.requirement.priority, expected_priority);
        self
    }

    pub fn has_status(self, expected_status: RequirementStatus) -> Self {
        assert_eq!(self.requirement.status, expected_status);
        self
    }

    pub fn has_type(self, expected_type: RequirementType) -> Self {
        assert_eq!(self.requirement.requirement_type, expected_type);
        self
    }

    pub fn is_valid(self) -> Self {
        assert_valid_requirement(self.requirement);
        self
    }
}

/// Extension trait for easier assertions on components and requirements
pub trait AssertionExt {
    fn assert_that(&self) -> ComponentAssertion<'_>;
}

impl AssertionExt for Component {
    fn assert_that(&self) -> ComponentAssertion<'_> {
        ComponentAssertion::new(self)
    }
}

pub trait RequirementAssertionExt {
    fn assert_that(&self) -> RequirementAssertion<'_>;
}

impl RequirementAssertionExt for Requirement {
    fn assert_that(&self) -> RequirementAssertion<'_> {
        RequirementAssertion::new(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builders::*;
    use std::time::Duration;

    #[test]
    fn assert_valid_component_passes_for_good_component() {
        let component = ComponentBuilder::new()
            .with_name("test_component")
            .with_version(1, 0, 0)
            .build();
        
        assert_valid_component(&component);
    }

    #[test]
    fn assert_valid_requirement_passes_for_good_requirement() {
        let requirement = RequirementBuilder::new()
            .with_id("REQ-0001-FUNC-01")
            .with_title("Test Requirement")
            .build();
        
        assert_valid_requirement(&requirement);
    }

    #[test]
    fn fluent_assertions_work_correctly() {
        let component = ComponentBuilder::new()
            .with_name("test_function")
            .with_version(2, 1, 0)
            .with_component_type(ComponentType::Function)
            .build();

        component
            .assert_that()
            .has_name("test_function")
            .has_version(2, 1, 0)
            .has_type(ComponentType::Function)
            .is_valid();
    }

    #[test]
    fn vector_comparison_works() {
        let vec1 = vec![1.0, 2.0, 3.0];
        let vec2 = vec![1.001, 1.999, 3.001];
        
        assert_vectors_approx_equal(&vec1, &vec2, 0.01);
    }

    #[test]
    fn duration_bounds_checking_works() {
        let actual = Duration::from_millis(105);
        let expected = Duration::from_millis(100);
        
        assert_duration_within_bounds(actual, expected, 10.0); // 10% tolerance
    }

    #[tokio::test]
    async fn timeout_assertion_macro_works() {
        let result = assert_completes_within!(
            Duration::from_millis(100),
            async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                "completed"
            }
        );
        
        assert_eq!(result, "completed");
    }

    #[test] 
    fn collection_size_macro_works() {
        let vec1 = vec![1, 2, 3];
        let vec2 = vec!["a", "b"];
        
        assert_collection_sizes!(
            vec1 => 3,
            vec2 => 2,
        );
    }
}