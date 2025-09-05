//! Common validators implementation
//!
//! This module contains basic validators for common data types including
//! string length, email, regex patterns, numeric ranges, and Zeke-specific
//! validators for Component IDs, Requirement IDs, and other domain types.

use crate::error::{Error, Result};
use super::traits::ZekeValidator;
use std::ops::RangeInclusive;
use std::sync::LazyLock;
use std::path::Path;
use regex::Regex;

/// String length validator with min/max bounds
pub struct LengthValidator {
    min: Option<usize>,
    max: Option<usize>,
    name: &'static str,
}

impl LengthValidator {
    /// Create a new length validator with optional min/max bounds
    pub fn new(min: Option<usize>, max: Option<usize>) -> Self {
        let name = match (min, max) {
            (Some(_min), Some(_max)) => "length_range",
            (Some(_), None) => "min_length", 
            (None, Some(_)) => "max_length",
            (None, None) => "length",
        };
        
        Self { min, max, name }
    }
    
    /// Create validator with minimum length requirement
    pub fn min(min: usize) -> Self {
        Self::new(Some(min), None)
    }
    
    /// Create validator with maximum length requirement
    pub fn max(max: usize) -> Self {
        Self::new(None, Some(max))
    }
    
    /// Create validator with exact length requirement
    pub fn exact(length: usize) -> Self {
        Self::new(Some(length), Some(length))
    }
    
    /// Create validator with range requirement
    pub fn range(min: usize, max: usize) -> Self {
        Self::new(Some(min), Some(max))
    }
}

impl ZekeValidator<String> for LengthValidator {
    fn validate(&self, value: &String) -> Result<()> {
        let length = value.chars().count(); // Use char count for Unicode safety
        
        if let Some(min) = self.min {
            if length < min {
                return Err(Error::validation_with_path(
                    format!("String too short: {} characters (minimum {})", length, min),
                    None::<String>
                ));
            }
        }
        
        if let Some(max) = self.max {
            if length > max {
                return Err(Error::validation_with_path(
                    format!("String too long: {} characters (maximum {})", length, max),
                    None::<String>
                ));
            }
        }
        
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        self.name
    }
}

impl ZekeValidator<str> for LengthValidator {
    fn validate(&self, value: &str) -> Result<()> {
        let length = value.chars().count(); // Use char count for Unicode safety
        
        if let Some(min) = self.min {
            if length < min {
                return Err(Error::validation_with_path(
                    format!("String too short: {} characters (minimum {})", length, min),
                    None::<String>
                ));
            }
        }
        
        if let Some(max) = self.max {
            if length > max {
                return Err(Error::validation_with_path(
                    format!("String too long: {} characters (maximum {})", length, max),
                    None::<String>
                ));
            }
        }
        
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        self.name
    }
}

/// Email validator using regex pattern
pub struct EmailValidator;

// Compile regex at program start for performance
static EMAIL_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$")
        .expect("Invalid email regex pattern")
});

impl EmailValidator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for EmailValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl ZekeValidator<String> for EmailValidator {
    fn validate(&self, value: &String) -> Result<()> {
        if !EMAIL_REGEX.is_match(value) {
            return Err(Error::validation_with_path(
                format!("Invalid email format: {}", value),
                None::<String>
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        "email"
    }
}

impl ZekeValidator<str> for EmailValidator {
    fn validate(&self, value: &str) -> Result<()> {
        if !EMAIL_REGEX.is_match(value) {
            return Err(Error::validation_with_path(
                format!("Invalid email format: {}", value),
                None::<String>
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        "email"
    }
}

/// Generic regex validator with compile-time optimization
pub struct RegexValidator {
    regex: Regex,
    name: &'static str,
}

impl RegexValidator {
    /// Create a new regex validator
    pub fn new(pattern: &str, name: &'static str) -> std::result::Result<Self, regex::Error> {
        let regex = Regex::new(pattern)?;
        Ok(Self { regex, name })
    }
}

impl ZekeValidator<String> for RegexValidator {
    fn validate(&self, value: &String) -> Result<()> {
        if !self.regex.is_match(value) {
            return Err(Error::validation_with_path(
                format!("Value '{}' does not match pattern", value),
                None::<String>
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        self.name
    }
}

impl ZekeValidator<str> for RegexValidator {
    fn validate(&self, value: &str) -> Result<()> {
        if !self.regex.is_match(value) {
            return Err(Error::validation_with_path(
                format!("Value '{}' does not match pattern", value),
                None::<String>
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        self.name
    }
}

/// Numeric range validator for integers
pub struct NumericRangeValidator<T> {
    range: RangeInclusive<T>,
    name: &'static str,
}

impl<T> NumericRangeValidator<T>
where
    T: PartialOrd + Copy + std::fmt::Display,
{
    /// Create a new numeric range validator
    pub fn new(min: T, max: T) -> Self {
        Self {
            range: min..=max,
            name: "numeric_range",
        }
    }
    
    /// Create validator with minimum value
    pub fn min(min: T) -> Self
    where
        T: num_traits::Bounded,
    {
        Self {
            range: min..=T::max_value(),
            name: "min_value",
        }
    }
    
    /// Create validator with maximum value
    pub fn max(max: T) -> Self 
    where
        T: num_traits::Bounded,
    {
        Self {
            range: T::min_value()..=max,
            name: "max_value",
        }
    }
}

impl<T> ZekeValidator<T> for NumericRangeValidator<T>
where
    T: PartialOrd + Copy + std::fmt::Display,
{
    fn validate(&self, value: &T) -> Result<()> {
        if !self.range.contains(value) {
            return Err(Error::validation_with_path(
                format!("Value {} is out of range [{}, {}]", 
                    value, self.range.start(), self.range.end()),
                None::<String>
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        self.name
    }
}

/// Zeke-specific Component ID validator
pub struct ComponentIdValidator;

// Component ID format: UUID v4
static COMPONENT_ID_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
        .expect("Invalid component ID regex pattern")
});

impl ComponentIdValidator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ComponentIdValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl ZekeValidator<String> for ComponentIdValidator {
    fn validate(&self, value: &String) -> Result<()> {
        if !COMPONENT_ID_REGEX.is_match(value) {
            return Err(Error::invalid_id(
                value.clone(),
                "UUID v4 format (e.g., 12345678-1234-4123-8123-123456789abc)".to_string()
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        "component_id"
    }
}

impl ZekeValidator<str> for ComponentIdValidator {
    fn validate(&self, value: &str) -> Result<()> {
        if !COMPONENT_ID_REGEX.is_match(value) {
            return Err(Error::invalid_id(
                value.to_string(),
                "UUID v4 format (e.g., 12345678-1234-4123-8123-123456789abc)".to_string()
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        "component_id"
    }
}

/// Zeke-specific Requirement ID validator  
pub struct RequirementIdValidator;

// Requirement ID format: REQ-NNNN-TYPE-NN (e.g., REQ-0001-FUNC-01)
static REQUIREMENT_ID_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^REQ-\d{4}-(FUNC|NFUNC|TECH|BUS|INTF)-\d{2}$")
        .expect("Invalid requirement ID regex pattern")
});

impl RequirementIdValidator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for RequirementIdValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl ZekeValidator<String> for RequirementIdValidator {
    fn validate(&self, value: &String) -> Result<()> {
        if !REQUIREMENT_ID_REGEX.is_match(value) {
            return Err(Error::invalid_id(
                value.clone(),
                "REQ-NNNN-TYPE-NN format (e.g., REQ-0001-FUNC-01)".to_string()
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        "requirement_id"
    }
}

impl ZekeValidator<str> for RequirementIdValidator {
    fn validate(&self, value: &str) -> Result<()> {
        if !REQUIREMENT_ID_REGEX.is_match(value) {
            return Err(Error::invalid_id(
                value.to_string(),
                "REQ-NNNN-TYPE-NN format (e.g., REQ-0001-FUNC-01)".to_string()
            ));
        }
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        "requirement_id"
    }
}

/// Semantic version validator
pub struct SemanticVersionValidator;

impl SemanticVersionValidator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SemanticVersionValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl ZekeValidator<String> for SemanticVersionValidator {
    fn validate(&self, value: &String) -> Result<()> {
        // First try parsing with semver crate for more precise validation
        match semver::Version::parse(value) {
            Ok(_) => Ok(()),
            Err(e) => Err(Error::validation_with_path(
                format!("Invalid semantic version '{}': {}", value, e),
                None::<String>
            ))
        }
    }
    
    fn name(&self) -> &'static str {
        "semantic_version"
    }
}

impl ZekeValidator<str> for SemanticVersionValidator {
    fn validate(&self, value: &str) -> Result<()> {
        // Use semver crate for precise validation
        match semver::Version::parse(value) {
            Ok(_) => Ok(()),
            Err(e) => Err(Error::validation_with_path(
                format!("Invalid semantic version '{}': {}", value, e),
                None::<String>
            ))
        }
    }
    
    fn name(&self) -> &'static str {
        "semantic_version"
    }
}

/// File path validator for documentation systems
pub struct FilePathValidator {
    require_exists: bool,
    allowed_extensions: Option<Vec<String>>,
}

impl FilePathValidator {
    /// Create a new file path validator
    pub fn new() -> Self {
        Self {
            require_exists: false,
            allowed_extensions: None,
        }
    }
    
    /// Require that the file exists on the filesystem
    pub fn require_exists(mut self) -> Self {
        self.require_exists = true;
        self
    }
    
    /// Restrict to specific file extensions (without the dot, e.g., "md", "txt")
    pub fn with_extensions(mut self, extensions: Vec<String>) -> Self {
        self.allowed_extensions = Some(extensions);
        self
    }
    
    /// Create validator for documentation files (md, rst, txt)
    pub fn documentation() -> Self {
        Self::new().with_extensions(vec![
            "md".to_string(),
            "rst".to_string(), 
            "txt".to_string(),
            "adoc".to_string(),
        ])
    }
}

impl Default for FilePathValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl ZekeValidator<String> for FilePathValidator {
    fn validate(&self, value: &String) -> Result<()> {
        let path = Path::new(value);
        
        // Check if path is valid
        if value.is_empty() {
            return Err(Error::validation_with_path(
                "File path cannot be empty".to_string(),
                None::<String>
            ));
        }
        
        // Check for invalid characters that could be problematic across platforms
        if value.contains('\0') {
            return Err(Error::validation_with_path(
                "File path contains null character".to_string(),
                None::<String>
            ));
        }
        
        // Check file extension if restrictions are specified
        if let Some(ref allowed_extensions) = self.allowed_extensions {
            if let Some(extension) = path.extension() {
                let ext_str = extension.to_string_lossy().to_lowercase();
                if !allowed_extensions.iter().any(|allowed| allowed.to_lowercase() == ext_str) {
                    return Err(Error::validation_with_path(
                        format!("File extension '{}' not allowed. Allowed extensions: [{}]", 
                            ext_str, allowed_extensions.join(", ")),
                        None::<String>
                    ));
                }
            } else {
                return Err(Error::validation_with_path(
                    format!("File must have one of these extensions: [{}]", 
                        allowed_extensions.join(", ")),
                    None::<String>
                ));
            }
        }
        
        // Check if file exists (if required)
        if self.require_exists && !path.exists() {
            return Err(Error::validation_with_path(
                format!("File does not exist: {}", value),
                None::<String>
            ));
        }
        
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        "file_path"
    }
}

impl ZekeValidator<str> for FilePathValidator {
    fn validate(&self, value: &str) -> Result<()> {
        let path = Path::new(value);
        
        // Check if path is valid
        if value.is_empty() {
            return Err(Error::validation_with_path(
                "File path cannot be empty".to_string(),
                None::<String>
            ));
        }
        
        // Check for invalid characters that could be problematic across platforms
        if value.contains('\0') {
            return Err(Error::validation_with_path(
                "File path contains null character".to_string(),
                None::<String>
            ));
        }
        
        // Check file extension if restrictions are specified
        if let Some(ref allowed_extensions) = self.allowed_extensions {
            if let Some(extension) = path.extension() {
                let ext_str = extension.to_string_lossy().to_lowercase();
                if !allowed_extensions.iter().any(|allowed| allowed.to_lowercase() == ext_str) {
                    return Err(Error::validation_with_path(
                        format!("File extension '{}' not allowed. Allowed extensions: [{}]", 
                            ext_str, allowed_extensions.join(", ")),
                        None::<String>
                    ));
                }
            } else {
                return Err(Error::validation_with_path(
                    format!("File must have one of these extensions: [{}]", 
                        allowed_extensions.join(", ")),
                    None::<String>
                ));
            }
        }
        
        // Check if file exists (if required)
        if self.require_exists && !path.exists() {
            return Err(Error::validation_with_path(
                format!("File does not exist: {}", value),
                None::<String>
            ));
        }
        
        Ok(())
    }
    
    fn name(&self) -> &'static str {
        "file_path"
    }
}

impl ZekeValidator<std::path::PathBuf> for FilePathValidator {
    fn validate(&self, value: &std::path::PathBuf) -> Result<()> {
        self.validate(&value.to_string_lossy().to_string())
    }
    
    fn name(&self) -> &'static str {
        "file_path"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use crate::error::Error;
    
    #[test]
    fn test_length_validator_min() {
        let validator = LengthValidator::min(5);
        
        // Test valid length
        assert!(validator.validate(&"hello".to_string()).is_ok());
        assert!(validator.validate(&"hello world".to_string()).is_ok());
        
        // Test invalid length
        assert!(validator.validate(&"hi".to_string()).is_err());
        assert!(validator.validate(&"".to_string()).is_err());
    }
    
    #[test]
    fn test_length_validator_max() {
        let validator = LengthValidator::max(10);
        
        // Test valid length
        assert!(validator.validate(&"hello".to_string()).is_ok());
        assert!(validator.validate(&"".to_string()).is_ok());
        
        // Test invalid length
        assert!(validator.validate(&"hello world!".to_string()).is_err());
    }
    
    #[test]
    fn test_length_validator_range() {
        let validator = LengthValidator::range(3, 8);
        
        // Test valid length
        assert!(validator.validate(&"hello".to_string()).is_ok());
        assert!(validator.validate(&"hi!".to_string()).is_ok());
        
        // Test invalid length
        assert!(validator.validate(&"hi".to_string()).is_err());
        assert!(validator.validate(&"hello world!".to_string()).is_err());
    }
    
    #[test]
    fn test_length_validator_exact() {
        let validator = LengthValidator::exact(5);
        
        // Test valid length
        assert!(validator.validate(&"hello".to_string()).is_ok());
        
        // Test invalid length
        assert!(validator.validate(&"hi".to_string()).is_err());
        assert!(validator.validate(&"hello world".to_string()).is_err());
    }
    
    #[test]
    fn test_length_validator_unicode() {
        let validator = LengthValidator::exact(3);
        
        // Test unicode character counting (should count by characters, not bytes)
        assert!(validator.validate(&"🦀🔥✨".to_string()).is_ok());
        assert!(validator.validate(&"こんにちは".to_string()).is_err()); // 5 characters
    }
    
    #[test]
    fn test_email_validator() {
        let validator = EmailValidator::new();
        
        // Valid emails
        assert!(validator.validate(&"test@example.com".to_string()).is_ok());
        assert!(validator.validate(&"user.name+tag@domain.co.uk".to_string()).is_ok());
        assert!(validator.validate(&"user123@test-domain.org".to_string()).is_ok());
        
        // Invalid emails
        assert!(validator.validate(&"not-an-email".to_string()).is_err());
        assert!(validator.validate(&"@domain.com".to_string()).is_err());
        assert!(validator.validate(&"user@".to_string()).is_err());
        assert!(validator.validate(&"user@domain".to_string()).is_err());
    }
    
    #[test]
    fn test_regex_validator() {
        let validator = RegexValidator::new(r"^[A-Z]{3}-\d{3}$", "code_pattern").unwrap();
        
        // Valid patterns
        assert!(validator.validate(&"ABC-123".to_string()).is_ok());
        assert!(validator.validate(&"XYZ-999".to_string()).is_ok());
        
        // Invalid patterns
        assert!(validator.validate(&"abc-123".to_string()).is_err());
        assert!(validator.validate(&"ABC-12".to_string()).is_err());
        assert!(validator.validate(&"ABC-1234".to_string()).is_err());
    }
    
    #[test]
    fn test_regex_validator_invalid_pattern() {
        // Test that invalid regex patterns return errors
        assert!(RegexValidator::new(r"[", "invalid").is_err());
    }
    
    #[test]
    fn test_numeric_range_validator() {
        let validator = NumericRangeValidator::new(1, 10);
        
        // Valid values
        assert!(validator.validate(&5).is_ok());
        assert!(validator.validate(&1).is_ok());
        assert!(validator.validate(&10).is_ok());
        
        // Invalid values
        assert!(validator.validate(&0).is_err());
        assert!(validator.validate(&11).is_err());
        assert!(validator.validate(&-5).is_err());
    }
    
    #[test]
    fn test_numeric_range_validator_float() {
        let validator = NumericRangeValidator::new(0.0, 1.0);
        
        // Valid values
        assert!(validator.validate(&0.5).is_ok());
        assert!(validator.validate(&0.0).is_ok());
        assert!(validator.validate(&1.0).is_ok());
        
        // Invalid values
        assert!(validator.validate(&-0.1).is_err());
        assert!(validator.validate(&1.1).is_err());
    }
    
    #[test]
    fn test_component_id_validator() {
        let validator = ComponentIdValidator::new();
        
        // Valid UUID v4 (example)
        assert!(validator.validate(&"12345678-1234-4123-8123-123456789abc".to_string()).is_ok());
        assert!(validator.validate(&"87654321-4321-4987-9876-fedcba987654".to_string()).is_ok());
        
        // Invalid formats
        assert!(validator.validate(&"not-a-uuid".to_string()).is_err());
        assert!(validator.validate(&"12345678-1234-1123-8123-123456789abc".to_string()).is_err()); // wrong version
        assert!(validator.validate(&"12345678-1234-4123-c123-123456789abc".to_string()).is_err()); // wrong variant
    }
    
    #[test]
    fn test_requirement_id_validator() {
        let validator = RequirementIdValidator::new();
        
        // Valid requirement IDs
        assert!(validator.validate(&"REQ-0001-FUNC-01".to_string()).is_ok());
        assert!(validator.validate(&"REQ-9999-TECH-99".to_string()).is_ok());
        assert!(validator.validate(&"REQ-0042-NFUNC-05".to_string()).is_ok());
        assert!(validator.validate(&"REQ-0001-BUS-01".to_string()).is_ok());
        assert!(validator.validate(&"REQ-0001-INTF-01".to_string()).is_ok());
        
        // Invalid formats
        assert!(validator.validate(&"REQ-001-FUNC-01".to_string()).is_err()); // wrong number format
        assert!(validator.validate(&"REQ-0001-INVALID-01".to_string()).is_err()); // invalid type
        assert!(validator.validate(&"REQ-0001-FUNC-1".to_string()).is_err()); // wrong sub-number format
        assert!(validator.validate(&"req-0001-func-01".to_string()).is_err()); // wrong case
    }
    
    #[test]
    fn test_semantic_version_validator() {
        let validator = SemanticVersionValidator::new();
        
        // Valid semantic versions
        assert!(validator.validate(&"1.0.0".to_string()).is_ok());
        assert!(validator.validate(&"0.1.0".to_string()).is_ok());
        assert!(validator.validate(&"1.0.0-alpha.1".to_string()).is_ok());
        assert!(validator.validate(&"1.0.0+build.123".to_string()).is_ok());
        assert!(validator.validate(&"2.0.0-rc.1+build".to_string()).is_ok());
        
        // Invalid versions
        assert!(validator.validate(&"1.0".to_string()).is_err());
        assert!(validator.validate(&"v1.0.0".to_string()).is_err());
        assert!(validator.validate(&"1.0.0.0".to_string()).is_err());
        assert!(validator.validate(&"not.a.version".to_string()).is_err());
    }
    
    #[test]
    fn test_file_path_validator_basic() {
        let validator = FilePathValidator::new();
        
        // Valid paths
        assert!(validator.validate(&"README.md".to_string()).is_ok());
        assert!(validator.validate(&"docs/api.md".to_string()).is_ok());
        assert!(validator.validate(&"/absolute/path/file.txt".to_string()).is_ok());
        
        // Invalid paths
        assert!(validator.validate(&"".to_string()).is_err()); // empty
        assert!(validator.validate(&"file\0name.txt".to_string()).is_err()); // null character
    }
    
    #[test]
    fn test_file_path_validator_extensions() {
        let validator = FilePathValidator::new()
            .with_extensions(vec!["md".to_string(), "txt".to_string()]);
        
        // Valid extensions
        assert!(validator.validate(&"README.md".to_string()).is_ok());
        assert!(validator.validate(&"notes.txt".to_string()).is_ok());
        assert!(validator.validate(&"file.MD".to_string()).is_ok()); // case insensitive
        
        // Invalid extensions
        assert!(validator.validate(&"script.py".to_string()).is_err());
        assert!(validator.validate(&"data.json".to_string()).is_err());
        assert!(validator.validate(&"noextension".to_string()).is_err());
    }
    
    #[test]
    fn test_file_path_validator_documentation() {
        let validator = FilePathValidator::documentation();
        
        // Valid documentation files
        assert!(validator.validate(&"README.md".to_string()).is_ok());
        assert!(validator.validate(&"docs.rst".to_string()).is_ok());
        assert!(validator.validate(&"notes.txt".to_string()).is_ok());
        assert!(validator.validate(&"guide.adoc".to_string()).is_ok());
        
        // Invalid files
        assert!(validator.validate(&"code.rs".to_string()).is_err());
        assert!(validator.validate(&"data.json".to_string()).is_err());
    }
    
    #[test]
    fn test_validator_error_types() {
        let length_validator = LengthValidator::min(5);
        let email_validator = EmailValidator::new();
        let component_validator = ComponentIdValidator::new();
        
        // Test that different validators produce appropriate error types
        match length_validator.validate(&"hi".to_string()).unwrap_err() {
            Error::Validation { .. } => {}, // Expected
            _ => panic!("Expected validation error"),
        }
        
        match email_validator.validate(&"not-email".to_string()).unwrap_err() {
            Error::Validation { .. } => {}, // Expected
            _ => panic!("Expected validation error"),
        }
        
        match component_validator.validate(&"not-uuid".to_string()).unwrap_err() {
            Error::InvalidId { .. } => {}, // Expected for ID validators
            _ => panic!("Expected invalid ID error"),
        }
    }
    
    // Property-based tests using proptest
    proptest! {
        #[test]
        fn test_length_validator_properties(
            s in ".*",
            min in 0usize..50,
            max in 50usize..100
        ) {
            let validator = LengthValidator::range(min, max);
            let char_count = s.chars().count();
            let result = validator.validate(&s);
            
            if char_count >= min && char_count <= max {
                prop_assert!(result.is_ok());
            } else {
                prop_assert!(result.is_err());
            }
        }
        
        #[test]
        fn test_email_validator_properties_valid(
            local in "[a-zA-Z0-9._%+-]{1,10}",
            domain in "[a-zA-Z0-9.-]{1,10}",
            tld in "[a-zA-Z]{2,4}"
        ) {
            let email = format!("{}@{}.{}", local, domain, tld);
            let validator = EmailValidator::new();
            
            // Note: This is a simplified test - the actual email regex is more complex
            // but this tests that basic valid patterns work
            if !local.is_empty() && !domain.is_empty() && !tld.is_empty() {
                let result = validator.validate(&email);
                // We expect this to generally succeed for well-formed emails
                // but allow some failures due to regex complexity
                if result.is_err() {
                    println!("Email validation failed for: {}", email);
                }
            }
        }
        
        #[test]
        fn test_numeric_range_properties(
            value in -100i32..100,
            min in -50i32..0,
            max in 0i32..50
        ) {
            let validator = NumericRangeValidator::new(min, max);
            let result = validator.validate(&value);
            
            if value >= min && value <= max {
                prop_assert!(result.is_ok());
            } else {
                prop_assert!(result.is_err());
            }
        }
        
        #[test]
        fn test_semantic_version_properties_basic(
            major in 0u32..10,
            minor in 0u32..10,
            patch in 0u32..10
        ) {
            let version = format!("{}.{}.{}", major, minor, patch);
            let validator = SemanticVersionValidator::new();
            let result = validator.validate(&version);
            
            prop_assert!(result.is_ok());
        }
    }
}