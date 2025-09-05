//! Fluent API builder for composable validation

use crate::error::{Error, Result, ResultExt};
use super::traits::ZekeValidator;
use super::validators::{
    LengthValidator, EmailValidator, RegexValidator, NumericRangeValidator,
    ComponentIdValidator, RequirementIdValidator, SemanticVersionValidator, FilePathValidator,
};

/// Validation chain builder for fluent API
pub struct ValidationChain<T> {
    value: T,
    validators: Vec<Box<dyn ZekeValidator<T>>>,
}

/// Composition mode for combining validation results
#[derive(Debug, Clone, Copy)]
pub enum CompositionMode {
    /// All validators must pass (default)
    And,
    /// At least one validator must pass  
    Or,
    /// Custom conditional logic
    Conditional,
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
    
    /// Execute all validators in the chain (AND composition)
    pub fn validate(self) -> Result<T> {
        self.validate_with_mode(CompositionMode::And)
    }
    
    /// Execute validators with specified composition mode
    pub fn validate_with_mode(self, mode: CompositionMode) -> Result<T> {
        match mode {
            CompositionMode::And => {
                for validator in &self.validators {
                    validator.validate(&self.value)
                        .with_validation_context(validator.name())?;
                }
                Ok(self.value)
            }
            CompositionMode::Or => {
                if self.validators.is_empty() {
                    return Ok(self.value);
                }
                
                let mut errors = Vec::new();
                for validator in &self.validators {
                    match validator.validate(&self.value) {
                        Ok(()) => return Ok(self.value),
                        Err(e) => errors.push((validator.name(), e)),
                    }
                }
                
                // All validators failed
                let error_details = errors.into_iter()
                    .map(|(name, err)| format!("{}: {}", name, err))
                    .collect::<Vec<_>>()
                    .join(", ");
                
                Err(Error::validation_with_path(
                    format!("All OR validations failed: {}", error_details),
                    None::<String>
                ))
            }
            CompositionMode::Conditional => {
                // For conditional mode, execute all validators and collect results
                // This allows for custom logic in consuming code
                let mut results = Vec::new();
                for validator in &self.validators {
                    let result = validator.validate(&self.value)
                        .with_validation_context(validator.name());
                    results.push((validator.name(), result));
                }
                
                // Default behavior: succeed if at least one passes
                let passed = results.iter().any(|(_, result)| result.is_ok());
                if passed {
                    Ok(self.value)
                } else {
                    let error_details = results.into_iter()
                        .filter_map(|(name, result)| {
                            result.err().map(|e| format!("{}: {}", name, e))
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    
                    Err(Error::validation_with_path(
                        format!("Conditional validation failed: {}", error_details),
                        None::<String>
                    ))
                }
            }
        }
    }
    
    /// Get a reference to the value being validated
    pub fn value(&self) -> &T {
        &self.value
    }
}

/// Fluent API methods for String validation
impl ValidationChain<String> {
    /// Add length validation with minimum length
    pub fn min_length(self, min: usize) -> Self {
        self.add_validator(Box::new(LengthValidator::min(min)))
    }
    
    /// Add length validation with maximum length
    pub fn max_length(self, max: usize) -> Self {
        self.add_validator(Box::new(LengthValidator::max(max)))
    }
    
    /// Add length validation with range
    pub fn length_range(self, min: usize, max: usize) -> Self {
        self.add_validator(Box::new(LengthValidator::range(min, max)))
    }
    
    /// Add length validation for exact length
    pub fn exact_length(self, length: usize) -> Self {
        self.add_validator(Box::new(LengthValidator::exact(length)))
    }
    
    /// Add email format validation
    pub fn email(self) -> Self {
        self.add_validator(Box::new(EmailValidator::new()))
    }
    
    /// Add regex pattern validation
    pub fn matches_pattern(self, pattern: &str, name: &'static str) -> Result<Self> {
        let validator = RegexValidator::new(pattern, name)
            .map_err(|e| Error::validation_with_path(
                format!("Invalid regex pattern: {}", e),
                None::<String>
            ))?;
        Ok(self.add_validator(Box::new(validator)))
    }
    
    /// Add Zeke component ID validation
    pub fn component_id(self) -> Self {
        self.add_validator(Box::new(ComponentIdValidator::new()))
    }
    
    /// Add Zeke requirement ID validation
    pub fn requirement_id(self) -> Self {
        self.add_validator(Box::new(RequirementIdValidator::new()))
    }
    
    /// Add semantic version validation
    pub fn semantic_version(self) -> Self {
        self.add_validator(Box::new(SemanticVersionValidator::new()))
    }
    
    /// Add file path validation
    pub fn file_path(self) -> Self {
        self.add_validator(Box::new(FilePathValidator::new()))
    }
    
    /// Add file path validation with extension restrictions
    pub fn file_path_with_extensions(self, extensions: Vec<String>) -> Self {
        self.add_validator(Box::new(
            FilePathValidator::new().with_extensions(extensions)
        ))
    }
    
    /// Add file path validation for documentation files
    pub fn documentation_file(self) -> Self {
        self.add_validator(Box::new(FilePathValidator::documentation()))
    }
}

/// Fluent API methods for numeric validation
impl<T> ValidationChain<T> 
where 
    T: PartialOrd + Copy + std::fmt::Display + 'static,
{
    /// Add numeric range validation
    pub fn range(self, min: T, max: T) -> Self {
        self.add_validator(Box::new(NumericRangeValidator::new(min, max)))
    }
}

impl<T> ValidationChain<T>
where 
    T: PartialOrd + Copy + std::fmt::Display + num_traits::Bounded + 'static,
{
    /// Add minimum value validation
    pub fn min_value(self, min: T) -> Self {
        self.add_validator(Box::new(NumericRangeValidator::min(min)))
    }
    
    /// Add maximum value validation  
    pub fn max_value(self, max: T) -> Self {
        self.add_validator(Box::new(NumericRangeValidator::max(max)))
    }
}

/// Nested validation support for structs with field path tracking
impl<T> ValidationChain<T> {
    /// Validate a nested field with field path tracking
    pub fn nested_field<F, U>(
        self,
        field_name: &str,
        field_extractor: F,
        nested_validation: impl FnOnce(ValidationChain<U>) -> Result<U>,
    ) -> Result<Self>
    where
        F: Fn(&T) -> U,
    {
        let field_value = field_extractor(&self.value);
        let field_chain = ValidationChain::new(field_value);
        
        match nested_validation(field_chain) {
            Ok(_) => Ok(self),
            Err(e) => {
                match e {
                    Error::Validation { details, field_path } => {
                        let new_path = match field_path {
                            Some(path) => format!("{}.{}", field_name, path),
                            None => field_name.to_string(),
                        };
                        Err(Error::validation_with_path(details, Some(new_path)))
                    }
                    other => Err(other),
                }
            }
        }
    }
}

/// Convenience functions for common validation patterns
pub mod convenience {
    use super::*;
    
    /// Validate an email address with comprehensive checks
    pub fn validate_email(email: &str) -> Result<()> {
        crate::validation::validate(email.to_string())
            .email()
            .min_length(3)
            .max_length(320) // RFC 5321 limit
            .validate()
            .map(|_| ())
    }
    
    /// Validate a user name with length and format requirements
    pub fn validate_username(username: &str) -> Result<()> {
        crate::validation::validate(username.to_string())
            .min_length(2)
            .max_length(50)
            .matches_pattern(r"^[a-zA-Z0-9_-]+$", "username_format")?
            .validate()
            .map(|_| ())
    }
    
    /// Validate a password with common security requirements
    pub fn validate_password(password: &str) -> Result<()> {
        crate::validation::validate(password.to_string())
            .min_length(8)
            .max_length(128)
            .validate()
            .map(|_| ())
    }
    
    /// Validate a Zeke component definition ID
    pub fn validate_zeke_component_id(id: &str) -> Result<()> {
        crate::validation::validate(id.to_string())
            .component_id()
            .validate()
            .map(|_| ())
    }
    
    /// Validate a Zeke requirement ID
    pub fn validate_zeke_requirement_id(id: &str) -> Result<()> {
        crate::validation::validate(id.to_string())
            .requirement_id()
            .validate()
            .map(|_| ())
    }
    
    /// Validate a semantic version string
    pub fn validate_semver(version: &str) -> Result<()> {
        crate::validation::validate(version.to_string())
            .semantic_version()
            .validate()
            .map(|_| ())
    }
    
    /// Validate documentation file path
    pub fn validate_documentation_path(path: &str) -> Result<()> {
        crate::validation::validate(path.to_string())
            .documentation_file()
            .min_length(1)
            .max_length(260) // Windows path limit
            .validate()
            .map(|_| ())
    }
    
    /// Validate age (0-150 years)
    pub fn validate_age(age: u8) -> Result<()> {
        crate::validation::validate(age)
            .range(0, 150)
            .validate()
            .map(|_| ())
    }
    
    /// Validate percentage (0-100)
    pub fn validate_percentage(value: f32) -> Result<()> {
        crate::validation::validate(value)
            .range(0.0, 100.0)
            .validate()
            .map(|_| ())
    }
    
    /// Validate port number (1-65535)
    pub fn validate_port(port: u16) -> Result<()> {
        crate::validation::validate(port)
            .range(1, 65535)
            .validate()
            .map(|_| ())
    }
}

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
    
    #[test]
    fn test_fluent_api_string_validation() {
        // Test successful validation chain
        let result = ValidationChain::new("test@example.com".to_string())
            .min_length(5)
            .max_length(50)
            .email()
            .validate();
        
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "test@example.com".to_string());
    }
    
    #[test]
    fn test_fluent_api_string_validation_failure() {
        let result = ValidationChain::new("not-email".to_string())
            .min_length(5)
            .email()
            .validate();
        
        assert!(result.is_err());
    }
    
    #[test]
    fn test_composition_mode_or_success() {
        let validator1 = MockValidator { should_fail: true, name: "fail1" };
        let validator2 = MockValidator { should_fail: false, name: "pass2" };
        
        let result = ValidationChain::new("test".to_string())
            .add_validator(Box::new(validator1))
            .add_validator(Box::new(validator2))
            .validate_with_mode(CompositionMode::Or);
        
        assert!(result.is_ok());
    }
    
    #[test]
    fn test_composition_mode_or_all_fail() {
        let validator1 = MockValidator { should_fail: true, name: "fail1" };
        let validator2 = MockValidator { should_fail: true, name: "fail2" };
        
        let result = ValidationChain::new("test".to_string())
            .add_validator(Box::new(validator1))
            .add_validator(Box::new(validator2))
            .validate_with_mode(CompositionMode::Or);
        
        assert!(result.is_err());
        match result.unwrap_err() {
            Error::Validation { details, .. } => {
                assert!(details.contains("All OR validations failed"));
                assert!(details.contains("fail1"));
                assert!(details.contains("fail2"));
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_composition_mode_conditional() {
        let validator1 = MockValidator { should_fail: true, name: "fail1" };
        let validator2 = MockValidator { should_fail: false, name: "pass2" };
        
        let result = ValidationChain::new("test".to_string())
            .add_validator(Box::new(validator1))
            .add_validator(Box::new(validator2))
            .validate_with_mode(CompositionMode::Conditional);
        
        assert!(result.is_ok());
    }
    
    #[test]
    fn test_numeric_validation() {
        // Test successful numeric range validation
        let result = ValidationChain::new(42i32)
            .range(1, 100)
            .validate();
        
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 42);
        
        // Test failure
        let result = ValidationChain::new(150i32)
            .range(1, 100)
            .validate();
        
        assert!(result.is_err());
    }
    
    #[test]
    fn test_nested_field_validation_success() {
        #[derive(Debug)]
        struct User {
            name: String,
            email: String,
        }
        
        let user = User {
            name: "Alice".to_string(),
            email: "alice@example.com".to_string(),
        };
        
        let result = ValidationChain::new(user)
            .nested_field("name", |u| u.name.clone(), |chain| {
                chain.min_length(2).max_length(50).validate()
            });
        
        assert!(result.is_ok());
    }
    
    #[test]
    fn test_nested_field_validation_failure() {
        #[derive(Debug)]
        struct User {
            name: String,
            email: String,
        }
        
        let user = User {
            name: "".to_string(), // Too short
            email: "alice@example.com".to_string(),
        };
        
        let result = ValidationChain::new(user)
            .nested_field("name", |u| u.name.clone(), |chain| {
                chain.min_length(2).validate()
            });
        
        assert!(result.is_err());
        let err = result.err().unwrap();
        match err {
            Error::Validation { field_path, .. } => {
                assert_eq!(field_path.as_deref(), Some("name.min_length"));
            }
            _ => panic!("Expected validation error with field path"),
        }
    }
    
    #[test] 
    fn test_nested_field_deep_path() {
        #[derive(Debug, Clone)]
        struct Address {
            street: String,
        }
        
        #[derive(Debug, Clone)]
        struct User {
            address: Address,
        }
        
        let user = User {
            address: Address {
                street: "".to_string(), // Invalid
            }
        };
        
        let result = ValidationChain::new(user)
            .nested_field("address", |u| u.address.clone(), |chain| {
                chain.nested_field("street", |a| a.street.clone(), |chain| {
                    chain.min_length(1).validate()
                })?.validate()
            });
        
        assert!(result.is_err());
        let err = result.err().unwrap();
        match err {
            Error::Validation { field_path, .. } => {
                assert_eq!(field_path.as_deref(), Some("address.street.min_length"));
            }
            _ => panic!("Expected validation error with nested field path"),
        }
    }
    
    #[test]
    fn test_convenience_functions() {
        use super::convenience::*;
        
        // Test email validation
        assert!(validate_email("test@example.com").is_ok());
        assert!(validate_email("invalid-email").is_err());
        
        // Test username validation
        assert!(validate_username("alice123").is_ok());
        assert!(validate_username("a").is_err()); // Too short
        assert!(validate_username("user@domain").is_err()); // Invalid characters
        
        // Test password validation
        assert!(validate_password("password123").is_ok());
        assert!(validate_password("short").is_err()); // Too short
        
        // Test age validation
        assert!(validate_age(25).is_ok());
        assert!(validate_age(200).is_err()); // Too old
        
        // Test percentage validation
        assert!(validate_percentage(50.0).is_ok());
        assert!(validate_percentage(150.0).is_err()); // Out of range
        
        // Test port validation
        assert!(validate_port(8080).is_ok());
        assert!(validate_port(0).is_err()); // Invalid port
    }
    
    #[test]
    fn test_zeke_specific_validators() {
        // Test component ID validation
        let result = ValidationChain::new("12345678-1234-4123-8123-123456789abc".to_string())
            .component_id()
            .validate();
        assert!(result.is_ok());
        
        let result = ValidationChain::new("not-a-uuid".to_string())
            .component_id()
            .validate();
        assert!(result.is_err());
        
        // Test requirement ID validation
        let result = ValidationChain::new("REQ-0001-FUNC-01".to_string())
            .requirement_id()
            .validate();
        assert!(result.is_ok());
        
        let result = ValidationChain::new("invalid-req".to_string())
            .requirement_id()
            .validate();
        assert!(result.is_err());
        
        // Test semantic version validation
        let result = ValidationChain::new("1.2.3".to_string())
            .semantic_version()
            .validate();
        assert!(result.is_ok());
        
        let result = ValidationChain::new("invalid-version".to_string())
            .semantic_version()
            .validate();
        assert!(result.is_err());
    }
    
    #[test]
    fn test_file_path_validation() {
        // Test documentation file validation
        let result = ValidationChain::new("README.md".to_string())
            .documentation_file()
            .validate();
        assert!(result.is_ok());
        
        let result = ValidationChain::new("script.py".to_string())
            .documentation_file()
            .validate();
        assert!(result.is_err()); // Wrong extension
        
        // Test custom extensions
        let result = ValidationChain::new("config.json".to_string())
            .file_path_with_extensions(vec!["json".to_string(), "yaml".to_string()])
            .validate();
        assert!(result.is_ok());
    }
}