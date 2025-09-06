//! Custom validator support for business logic
//!
//! This module provides traits and utilities for implementing custom validators
//! that integrate seamlessly with Zeke's validation framework.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use crate::error::{Error, Result};

/// Trait for implementing custom business logic validators
pub trait CustomValidator<T: ?Sized> {
    /// Validate a value with custom business logic
    fn validate(&self, value: &T) -> Result<()>;
    
    /// Get the validator name for error reporting
    fn name(&self) -> &'static str;
    
    /// Optional description for documentation
    fn description(&self) -> Option<&'static str> {
        None
    }
}

/// Trait for async validators that require external calls
pub trait AsyncValidator<T: ?Sized> {
    /// Validate a value asynchronously
    fn validate<'a>(&'a self, value: &'a T) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>>;
    
    /// Get the validator name for error reporting
    fn name(&self) -> &'static str;
    
    /// Optional description for documentation
    fn description(&self) -> Option<&'static str> {
        None
    }
}

/// Context for cross-field validation
#[derive(Debug, Clone)]
pub struct ValidationContext {
    fields: HashMap<String, serde_json::Value>,
}

impl ValidationContext {
    /// Create a new validation context
    pub fn new() -> Self {
        Self {
            fields: HashMap::new(),
        }
    }
    
    /// Add a field value to the context
    pub fn with_field<T: serde::Serialize>(mut self, name: &str, value: &T) -> Result<Self> {
        let json_value = serde_json::to_value(value)
            .map_err(|e| Error::Validation {
                details: format!("Failed to serialize field '{}': {}", name, e),
                field_path: Some(name.to_string()),
            })?;
        self.fields.insert(name.to_string(), json_value);
        Ok(self)
    }
    
    /// Get a field value from the context
    pub fn get_field<T: serde::de::DeserializeOwned>(&self, name: &str) -> Result<Option<T>> {
        match self.fields.get(name) {
            Some(value) => {
                let deserialized = serde_json::from_value(value.clone())
                    .map_err(|e| Error::Validation {
                        details: format!("Failed to deserialize field '{}': {}", name, e),
                        field_path: Some(name.to_string()),
                    })?;
                Ok(Some(deserialized))
            }
            None => Ok(None),
        }
    }
    
    /// Check if a field exists in the context
    pub fn has_field(&self, name: &str) -> bool {
        self.fields.contains_key(name)
    }
}

impl Default for ValidationContext {
    fn default() -> Self {
        Self::new()
    }
}

/// Trait for cross-field validators that need access to other field values
pub trait CrossFieldValidator<T: ?Sized> {
    /// Validate a value with access to other field values
    fn validate(&self, value: &T, context: &ValidationContext) -> Result<()>;
    
    /// Get the validator name for error reporting
    fn name(&self) -> &'static str;
    
    /// Get the names of fields this validator depends on
    fn depends_on(&self) -> Vec<&'static str>;
}

/// Factory for creating reusable custom validators
pub trait ValidatorFactory<T: ?Sized> {
    type Config;
    type Validator: CustomValidator<T>;
    
    /// Create a new validator instance with the given configuration
    fn create(&self, config: Self::Config) -> Result<Self::Validator>;
    
    /// Get the factory name
    fn name(&self) -> &'static str;
}

/// Conditional validator that applies validation based on context
pub struct ConditionalValidator<T: ?Sized, V> {
    condition: Box<dyn Fn(&T, &ValidationContext) -> bool + Send + Sync>,
    validator: V,
    name: &'static str,
}

impl<T: ?Sized, V> ConditionalValidator<T, V> 
where
    V: CustomValidator<T>,
{
    /// Create a new conditional validator
    pub fn new<F>(condition: F, validator: V, name: &'static str) -> Self 
    where
        F: Fn(&T, &ValidationContext) -> bool + Send + Sync + 'static,
    {
        Self {
            condition: Box::new(condition),
            validator,
            name,
        }
    }
}

impl<T: ?Sized, V> CrossFieldValidator<T> for ConditionalValidator<T, V>
where
    V: CustomValidator<T>,
{
    fn validate(&self, value: &T, context: &ValidationContext) -> Result<()> {
        if (self.condition)(value, context) {
            self.validator.validate(value)
        } else {
            Ok(())
        }
    }
    
    fn name(&self) -> &'static str {
        self.name
    }
    
    fn depends_on(&self) -> Vec<&'static str> {
        // This would need to be configured based on the specific condition
        vec![]
    }
}

/// Registry for managing custom validators
pub struct ValidatorRegistry {
    validators: HashMap<String, Box<dyn std::any::Any + Send + Sync>>,
}

impl ValidatorRegistry {
    /// Create a new validator registry
    pub fn new() -> Self {
        Self {
            validators: HashMap::new(),
        }
    }
    
    /// Register a validator factory
    pub fn register_factory<T: 'static + ?Sized, F>(&mut self, name: &str, factory: F)
    where
        F: ValidatorFactory<T> + Send + Sync + 'static,
    {
        self.validators.insert(name.to_string(), Box::new(factory));
    }
    
    /// Get a validator factory by name
    pub fn get_factory<T: 'static + ?Sized, F>(&self, name: &str) -> Option<&F>
    where
        F: ValidatorFactory<T> + 'static,
    {
        self.validators.get(name)
            .and_then(|any| any.downcast_ref::<F>())
    }
    
    /// List all registered validator names
    pub fn list_validators(&self) -> Vec<String> {
        self.validators.keys().cloned().collect()
    }
}

impl Default for ValidatorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestCustomValidator {
        min_length: usize,
    }

    impl CustomValidator<str> for TestCustomValidator {
        fn validate(&self, value: &str) -> Result<()> {
            if value.len() >= self.min_length {
                Ok(())
            } else {
                Err(Error::Validation {
                    details: format!("String too short: {} < {}", value.len(), self.min_length),
                    field_path: None,
                })
            }
        }

        fn name(&self) -> &'static str {
            "test_custom_validator"
        }
    }

    struct TestAsyncValidator {
        required_prefix: String,
    }

    impl AsyncValidator<str> for TestAsyncValidator {
        fn validate<'a>(&'a self, value: &'a str) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
            let required_prefix = self.required_prefix.clone();
            Box::pin(async move {
                if value.starts_with(&required_prefix) {
                    Ok(())
                } else {
                    Err(Error::Validation {
                        details: format!("String must start with '{}'", required_prefix),
                        field_path: None,
                    })
                }
            })
        }

        fn name(&self) -> &'static str {
            "test_async_validator"
        }
    }

    struct TestCrossFieldValidator;

    impl CrossFieldValidator<str> for TestCrossFieldValidator {
        fn validate(&self, value: &str, context: &ValidationContext) -> Result<()> {
            let other_field: Option<String> = context.get_field("other_field")?;
            match other_field {
                Some(other) if other == value => {
                    Err(Error::Validation {
                        details: "Fields cannot be equal".to_string(),
                        field_path: None,
                    })
                }
                _ => Ok(())
            }
        }

        fn name(&self) -> &'static str {
            "test_cross_field_validator"
        }

        fn depends_on(&self) -> Vec<&'static str> {
            vec!["other_field"]
        }
    }

    struct TestValidatorFactory;

    impl ValidatorFactory<str> for TestValidatorFactory {
        type Config = usize;
        type Validator = TestCustomValidator;

        fn create(&self, config: Self::Config) -> Result<Self::Validator> {
            Ok(TestCustomValidator { min_length: config })
        }

        fn name(&self) -> &'static str {
            "test_validator_factory"
        }
    }

    #[test]
    fn test_custom_validator_success() {
        let validator = TestCustomValidator { min_length: 3 };
        assert!(validator.validate("hello").is_ok());
        assert_eq!(validator.name(), "test_custom_validator");
    }

    #[test]
    fn test_custom_validator_failure() {
        let validator = TestCustomValidator { min_length: 10 };
        let result = validator.validate("short");
        assert!(result.is_err());
        
        match result.unwrap_err() {
            Error::Validation { details, .. } => {
                assert!(details.contains("String too short"));
            }
            _ => panic!("Expected validation error"),
        }
    }

    #[tokio::test]
    async fn test_async_validator_success() {
        let validator = TestAsyncValidator {
            required_prefix: "test_".to_string(),
        };
        assert!(validator.validate("test_value").await.is_ok());
        assert_eq!(validator.name(), "test_async_validator");
    }

    #[tokio::test]
    async fn test_async_validator_failure() {
        let validator = TestAsyncValidator {
            required_prefix: "prefix_".to_string(),
        };
        let result = validator.validate("wrong_prefix").await;
        assert!(result.is_err());
    }

    #[test]
    fn test_validation_context() {
        let mut context = ValidationContext::new();
        context = context.with_field("test_field", &"test_value").unwrap();
        
        assert!(context.has_field("test_field"));
        assert!(!context.has_field("nonexistent"));
        
        let value: Option<String> = context.get_field("test_field").unwrap();
        assert_eq!(value, Some("test_value".to_string()));
    }

    #[test]
    fn test_cross_field_validator() {
        let validator = TestCrossFieldValidator;
        let context = ValidationContext::new()
            .with_field("other_field", &"different".to_string())
            .unwrap();
        
        assert!(validator.validate("same", &context).is_ok());
        
        let context = ValidationContext::new()
            .with_field("other_field", &"same".to_string())
            .unwrap();
        
        assert!(validator.validate("same", &context).is_err());
        assert_eq!(validator.depends_on(), vec!["other_field"]);
    }

    #[test]
    fn test_conditional_validator() {
        let inner_validator = TestCustomValidator { min_length: 5 };
        let condition = |value: &str, context: &ValidationContext| {
            context.has_field("enable_validation")
        };
        
        let validator = ConditionalValidator::new(condition, inner_validator, "conditional_test");
        
        let context_disabled = ValidationContext::new();
        assert!(validator.validate("hi", &context_disabled).is_ok());
        
        let context_enabled = ValidationContext::new()
            .with_field("enable_validation", &true)
            .unwrap();
        assert!(validator.validate("hello_world", &context_enabled).is_ok());
        assert!(validator.validate("hi", &context_enabled).is_err());
    }

    #[test]
    fn test_validator_factory() {
        let factory = TestValidatorFactory;
        let validator = factory.create(8).unwrap();
        
        assert!(validator.validate("long_enough").is_ok());
        assert!(validator.validate("short").is_err());
        assert_eq!(factory.name(), "test_validator_factory");
    }

    #[test]
    fn test_validator_registry() {
        let mut registry = ValidatorRegistry::new();
        let factory = TestValidatorFactory;
        
        registry.register_factory::<str, _>("test_factory", factory);
        
        let retrieved_factory: Option<&TestValidatorFactory> = registry.get_factory("test_factory");
        assert!(retrieved_factory.is_some());
        
        let validators = registry.list_validators();
        assert!(validators.contains(&"test_factory".to_string()));
    }
}