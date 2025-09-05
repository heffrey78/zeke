//! Fluent API builder for composable validation

use crate::error::Result;
use super::traits::ZekeValidator;

/// Validation chain builder for fluent API
pub struct ValidationChain<T> {
    value: T,
    validators: Vec<Box<dyn ZekeValidator<T>>>,
}

impl<T> ValidationChain<T> {
    /// Create a new validation chain with the given value
    pub fn new(value: T) -> Self {
        Self {
            value,
            validators: Vec::new(),
        }
    }
    
    /// Add a validator to the chain
    pub fn add_validator(mut self, validator: Box<dyn ZekeValidator<T>>) -> Self {
        self.validators.push(validator);
        self
    }
    
    /// Execute all validators in the chain
    pub fn validate(self) -> Result<T> {
        for validator in &self.validators {
            validator.validate(&self.value)?;
        }
        Ok(self.value)
    }
    
    /// Get a reference to the value being validated
    pub fn value(&self) -> &T {
        &self.value
    }
}

// Note: Specific validator implementations (length, email, etc.) will be added in the
// "Basic Validators Implementation" subtask (TASK-0024-02-00)

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;
    
    // Mock validator for testing
    struct MockValidator {
        should_fail: bool,
        name: &'static str,
    }
    
    impl ZekeValidator<String> for MockValidator {
        fn validate(&self, _value: &String) -> Result<()> {
            if self.should_fail {
                Err(Error::validation_with_path(
                    format!("{} validation failed", self.name), 
                    None::<String>
                ))
            } else {
                Ok(())
            }
        }
        
        fn name(&self) -> &'static str {
            self.name
        }
    }
    
    #[test]
    fn test_validation_chain_success() {
        let validator = MockValidator {
            should_fail: false,
            name: "test",
        };
        
        let result = ValidationChain::new("test".to_string())
            .add_validator(Box::new(validator))
            .validate();
            
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "test".to_string());
    }
    
    #[test]
    fn test_validation_chain_failure() {
        let validator = MockValidator {
            should_fail: true,
            name: "test",
        };
        
        let result = ValidationChain::new("test".to_string())
            .add_validator(Box::new(validator))
            .validate();
            
        assert!(result.is_err());
        match result.unwrap_err() {
            Error::Validation { details, .. } => {
                assert!(details.contains("test validation failed"));
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_validation_chain_multiple_validators() {
        let validator1 = MockValidator {
            should_fail: false,
            name: "test1",
        };
        let validator2 = MockValidator {
            should_fail: false,
            name: "test2",
        };
        
        let result = ValidationChain::new("test".to_string())
            .add_validator(Box::new(validator1))
            .add_validator(Box::new(validator2))
            .validate();
            
        assert!(result.is_ok());
    }
    
    #[test]
    fn test_validation_chain_early_failure() {
        let validator1 = MockValidator {
            should_fail: true,
            name: "test1",
        };
        let validator2 = MockValidator {
            should_fail: false,
            name: "test2",
        };
        
        let result = ValidationChain::new("test".to_string())
            .add_validator(Box::new(validator1))
            .add_validator(Box::new(validator2))
            .validate();
            
        assert!(result.is_err());
        match result.unwrap_err() {
            Error::Validation { details, .. } => {
                assert!(details.contains("test1 validation failed"));
            }
            _ => panic!("Expected validation error"),
        }
    }
}