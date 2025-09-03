//! Anchor token validation and format compliance checking
//!
//! This module provides validation functionality to ensure anchor tokens conform to
//! the expected format and maintain consistency across the codebase.

use crate::anchor_token::{AnchorToken, AnchorTokenType, AnchorVersion};
use anyhow::{anyhow, Result};
use regex::Regex;
use std::collections::{HashMap, HashSet};

/// Validates anchor tokens for format compliance and consistency
pub struct AnchorTokenValidator {
    /// Regex for validating anchor token format
    opening_token_regex: Regex,
    closing_token_regex: Regex,
    /// Set of valid identifier characters
    identifier_chars: HashSet<char>,
}

impl AnchorTokenValidator {
    /// Create a new validator with default rules
    pub fn new() -> Result<Self> {
        let opening_token_regex = Regex::new(r"^//@@([A-Z]+):([a-zA-Z_][a-zA-Z0-9_]*):v(\d+)\.(\d+)\.(\d+)@@$")?;
        let closing_token_regex = Regex::new(r"^//@@END:([a-zA-Z_][a-zA-Z0-9_]*)@@$")?;
        
        let mut identifier_chars = HashSet::new();
        // Allow letters, numbers, and underscores in identifiers
        for c in 'a'..='z' {
            identifier_chars.insert(c);
        }
        for c in 'A'..='Z' {
            identifier_chars.insert(c);
        }
        for c in '0'..='9' {
            identifier_chars.insert(c);
        }
        identifier_chars.insert('_');

        Ok(Self {
            opening_token_regex,
            closing_token_regex,
            identifier_chars,
        })
    }

    /// Validate a single anchor token
    pub fn validate_token(&self, token: &AnchorToken) -> Result<ValidationResult> {
        let mut issues = Vec::new();

        // Validate token type
        if let Err(e) = self.validate_token_type(&token.token_type) {
            issues.push(ValidationIssue::new(
                ValidationSeverity::Error,
                "Invalid token type".to_string(),
                e.to_string(),
            ));
        }

        // Validate name format
        if let Err(e) = self.validate_name_format(&token.name) {
            issues.push(ValidationIssue::new(
                ValidationSeverity::Error,
                "Invalid name format".to_string(),
                e.to_string(),
            ));
        }

        // Validate version format
        if let Err(e) = self.validate_version_format(&token.version) {
            issues.push(ValidationIssue::new(
                ValidationSeverity::Error,
                "Invalid version format".to_string(),
                e.to_string(),
            ));
        }

        // Validate line numbers
        if let Err(e) = self.validate_line_numbers(token.start_line, token.end_line) {
            issues.push(ValidationIssue::new(
                ValidationSeverity::Warning,
                "Invalid line numbers".to_string(),
                e.to_string(),
            ));
        }

        // Validate opening token format
        let opening_token = token.opening_token();
        if let Err(e) = self.validate_opening_token_format(&opening_token) {
            issues.push(ValidationIssue::new(
                ValidationSeverity::Error,
                "Invalid opening token format".to_string(),
                e.to_string(),
            ));
        }

        // Validate closing token format
        let closing_token = token.closing_token();
        if let Err(e) = self.validate_closing_token_format(&closing_token) {
            issues.push(ValidationIssue::new(
                ValidationSeverity::Error,
                "Invalid closing token format".to_string(),
                e.to_string(),
            ));
        }

        Ok(ValidationResult::new(issues))
    }

    /// Validate multiple anchor tokens for consistency
    pub fn validate_tokens(&self, tokens: &[AnchorToken]) -> Result<ValidationSummary> {
        let mut all_issues = Vec::new();
        let mut token_results = HashMap::new();
        let mut duplicate_names = HashMap::new();
        
        // Track duplicate names within same type
        for token in tokens {
            let key = (token.token_type.clone(), token.name.clone());
            *duplicate_names.entry(key).or_insert(0) += 1;
        }

        // Validate each token individually
        for (index, token) in tokens.iter().enumerate() {
            let result = self.validate_token(token)?;
            
            // Check for duplicates
            let key = (token.token_type.clone(), token.name.clone());
            if duplicate_names[&key] > 1 {
                let mut issues = result.issues;
                issues.push(ValidationIssue::new(
                    ValidationSeverity::Error,
                    "Duplicate token name".to_string(),
                    format!("Token {}:{} appears {} times", token.token_type, token.name, duplicate_names[&key]),
                ));
                token_results.insert(index, ValidationResult::new(issues));
            } else {
                token_results.insert(index, result);
            }
        }

        // Collect all issues
        for result in token_results.values() {
            all_issues.extend(result.issues.clone());
        }

        Ok(ValidationSummary {
            total_tokens: tokens.len(),
            token_results,
            global_issues: all_issues,
        })
    }

    /// Validate anchor token format in source text
    pub fn validate_source_tokens(&self, source: &str) -> Result<Vec<ValidationIssue>> {
        let mut issues = Vec::new();
        let mut opening_tokens = HashMap::new();
        let mut closing_tokens = HashSet::new();

        for (line_num, line) in source.lines().enumerate() {
            let line_number = line_num + 1;
            let trimmed = line.trim();

            // Check for opening tokens
            if trimmed.starts_with("//@@") && !trimmed.contains("END:") {
                // Extract just the token part (before any trailing comment)
                let token_part = if let Some(pos) = trimmed.find("@@") {
                    if let Some(end_pos) = trimmed[pos+2..].find("@@") {
                        &trimmed[..pos+2+end_pos+2]
                    } else {
                        trimmed
                    }
                } else {
                    trimmed
                };
                
                if let Err(e) = self.validate_opening_token_format(token_part) {
                    issues.push(ValidationIssue::new(
                        ValidationSeverity::Error,
                        format!("Invalid opening token at line {}", line_number),
                        e.to_string(),
                    ));
                } else if let Ok(token) = self.parse_opening_token(token_part) {
                    opening_tokens.insert(token.name.clone(), line_number);
                }
            }

            // Check for closing tokens
            if trimmed.starts_with("//@@END:") {
                // Extract just the token part (before any trailing comment)
                let token_part = if let Some(pos) = trimmed.find("@@") {
                    if let Some(end_pos) = trimmed[pos+2..].find("@@") {
                        &trimmed[..pos+2+end_pos+2]
                    } else {
                        trimmed
                    }
                } else {
                    trimmed
                };
                
                if let Err(e) = self.validate_closing_token_format(token_part) {
                    issues.push(ValidationIssue::new(
                        ValidationSeverity::Error,
                        format!("Invalid closing token at line {}", line_number),
                        e.to_string(),
                    ));
                } else if let Ok(name) = self.parse_closing_token(token_part) {
                    closing_tokens.insert(name);
                }
            }
        }

        // Check for unmatched tokens
        for (name, line_num) in &opening_tokens {
            if !closing_tokens.contains(name) {
                issues.push(ValidationIssue::new(
                    ValidationSeverity::Warning,
                    format!("Unmatched opening token at line {}", line_num),
                    format!("No closing token found for '{}'", name),
                ));
            }
        }

        for name in &closing_tokens {
            if !opening_tokens.contains_key(name) {
                issues.push(ValidationIssue::new(
                    ValidationSeverity::Warning,
                    "Orphaned closing token".to_string(),
                    format!("Closing token '{}' has no matching opening token", name),
                ));
            }
        }

        Ok(issues)
    }

    /// Validate token type
    fn validate_token_type(&self, token_type: &AnchorTokenType) -> Result<()> {
        // All defined types are valid
        match token_type {
            AnchorTokenType::Function |
            AnchorTokenType::Method |
            AnchorTokenType::Class |
            AnchorTokenType::Interface |
            AnchorTokenType::Struct |
            AnchorTokenType::Impl |
            AnchorTokenType::Module => Ok(()),
        }
    }

    /// Validate name format (identifier rules)
    fn validate_name_format(&self, name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(anyhow!("Name cannot be empty"));
        }

        // Must start with letter or underscore
        let first_char = name.chars().next().unwrap();
        if !first_char.is_ascii_alphabetic() && first_char != '_' {
            return Err(anyhow!("Name must start with letter or underscore"));
        }

        // All characters must be valid identifier characters
        for c in name.chars() {
            if !self.identifier_chars.contains(&c) {
                return Err(anyhow!("Invalid character '{}' in name", c));
            }
        }

        // Check reasonable length limits
        if name.len() > 100 {
            return Err(anyhow!("Name too long (maximum 100 characters)"));
        }

        Ok(())
    }

    /// Validate version format
    fn validate_version_format(&self, version: &AnchorVersion) -> Result<()> {
        // Basic sanity checks
        if version.major > 999 {
            return Err(anyhow!("Major version too large (maximum 999)"));
        }
        if version.minor > 999 {
            return Err(anyhow!("Minor version too large (maximum 999)"));
        }
        if version.patch > 999 {
            return Err(anyhow!("Patch version too large (maximum 999)"));
        }
        Ok(())
    }

    /// Validate line numbers
    fn validate_line_numbers(&self, start_line: usize, end_line: Option<usize>) -> Result<()> {
        if start_line == 0 {
            return Err(anyhow!("Start line cannot be zero"));
        }
        
        if let Some(end) = end_line {
            if end < start_line {
                return Err(anyhow!("End line ({}) cannot be before start line ({})", end, start_line));
            }
            if end == start_line {
                return Err(anyhow!("End line should be different from start line for multi-line elements"));
            }
        }
        
        Ok(())
    }

    /// Validate opening token format using regex
    fn validate_opening_token_format(&self, token: &str) -> Result<()> {
        if !self.opening_token_regex.is_match(token) {
            return Err(anyhow!("Token does not match expected format: //@@TYPE:NAME:vX.Y.Z@@"));
        }
        Ok(())
    }

    /// Validate closing token format using regex
    fn validate_closing_token_format(&self, token: &str) -> Result<()> {
        if !self.closing_token_regex.is_match(token) {
            return Err(anyhow!("Token does not match expected format: //@@END:NAME@@"));
        }
        Ok(())
    }

    /// Parse opening token from string
    fn parse_opening_token(&self, token_str: &str) -> Result<AnchorToken> {
        let caps = self.opening_token_regex.captures(token_str)
            .ok_or_else(|| anyhow!("Invalid token format"))?;

        let token_type = caps[1].parse::<AnchorTokenType>()?;
        let name = caps[2].to_string();
        let major = caps[3].parse::<u32>()?;
        let minor = caps[4].parse::<u32>()?;
        let patch = caps[5].parse::<u32>()?;

        let version = AnchorVersion::new(major, minor, patch);

        Ok(AnchorToken::new(token_type, name, version, 0, None))
    }

    /// Parse closing token from string
    fn parse_closing_token(&self, token_str: &str) -> Result<String> {
        let caps = self.closing_token_regex.captures(token_str)
            .ok_or_else(|| anyhow!("Invalid closing token format"))?;

        Ok(caps[1].to_string())
    }
}

impl Default for AnchorTokenValidator {
    fn default() -> Self {
        Self::new().expect("Failed to create default validator")
    }
}

/// Represents a validation issue
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationIssue {
    pub severity: ValidationSeverity,
    pub message: String,
    pub details: String,
}

impl ValidationIssue {
    pub fn new(severity: ValidationSeverity, message: String, details: String) -> Self {
        Self {
            severity,
            message,
            details,
        }
    }
}

/// Severity levels for validation issues
#[derive(Debug, Clone, PartialEq)]
pub enum ValidationSeverity {
    Error,
    Warning,
    Info,
}

/// Result of validating a single token
#[derive(Debug)]
pub struct ValidationResult {
    pub issues: Vec<ValidationIssue>,
}

impl ValidationResult {
    pub fn new(issues: Vec<ValidationIssue>) -> Self {
        Self { issues }
    }

    pub fn is_valid(&self) -> bool {
        !self.has_errors()
    }

    pub fn has_errors(&self) -> bool {
        self.issues.iter().any(|issue| issue.severity == ValidationSeverity::Error)
    }

    pub fn has_warnings(&self) -> bool {
        self.issues.iter().any(|issue| issue.severity == ValidationSeverity::Warning)
    }

    pub fn error_count(&self) -> usize {
        self.issues.iter().filter(|issue| issue.severity == ValidationSeverity::Error).count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues.iter().filter(|issue| issue.severity == ValidationSeverity::Warning).count()
    }
}

/// Summary of validation results for multiple tokens
#[derive(Debug)]
pub struct ValidationSummary {
    pub total_tokens: usize,
    pub token_results: HashMap<usize, ValidationResult>,
    pub global_issues: Vec<ValidationIssue>,
}

impl ValidationSummary {
    pub fn is_valid(&self) -> bool {
        !self.has_errors()
    }

    pub fn has_errors(&self) -> bool {
        self.global_issues.iter().any(|issue| issue.severity == ValidationSeverity::Error) ||
        self.token_results.values().any(|result| result.has_errors())
    }

    pub fn has_warnings(&self) -> bool {
        self.global_issues.iter().any(|issue| issue.severity == ValidationSeverity::Warning) ||
        self.token_results.values().any(|result| result.has_warnings())
    }

    pub fn total_error_count(&self) -> usize {
        let global_errors = self.global_issues.iter()
            .filter(|issue| issue.severity == ValidationSeverity::Error)
            .count();
        let token_errors: usize = self.token_results.values()
            .map(|result| result.error_count())
            .sum();
        global_errors + token_errors
    }

    pub fn total_warning_count(&self) -> usize {
        let global_warnings = self.global_issues.iter()
            .filter(|issue| issue.severity == ValidationSeverity::Warning)
            .count();
        let token_warnings: usize = self.token_results.values()
            .map(|result| result.warning_count())
            .sum();
        global_warnings + token_warnings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anchor_token::{AnchorTokenType, AnchorVersion};

    fn create_test_token(name: &str, version: AnchorVersion) -> AnchorToken {
        AnchorToken::new(
            AnchorTokenType::Function,
            name.to_string(),
            version,
            10,
            Some(20),
        )
    }

    #[test]
    fn test_validator_creation() {
        let validator = AnchorTokenValidator::new();
        assert!(validator.is_ok());
    }

    #[test]
    fn test_valid_token() {
        let validator = AnchorTokenValidator::new().unwrap();
        let token = create_test_token("validFunction", AnchorVersion::initial());
        
        let result = validator.validate_token(&token).unwrap();
        assert!(result.is_valid());
        assert_eq!(result.error_count(), 0);
        assert_eq!(result.warning_count(), 0);
    }

    #[test]
    fn test_invalid_name_format() {
        let validator = AnchorTokenValidator::new().unwrap();
        
        // Test empty name
        let empty_token = create_test_token("", AnchorVersion::initial());
        let result = validator.validate_token(&empty_token).unwrap();
        assert!(!result.is_valid());
        assert!(result.has_errors());

        // Test name starting with number
        let number_token = create_test_token("2invalid", AnchorVersion::initial());
        let result = validator.validate_token(&number_token).unwrap();
        assert!(!result.is_valid());
        assert!(result.has_errors());

        // Test name with invalid characters
        let invalid_char_token = create_test_token("invalid-name", AnchorVersion::initial());
        let result = validator.validate_token(&invalid_char_token).unwrap();
        assert!(!result.is_valid());
        assert!(result.has_errors());
    }

    #[test]
    fn test_valid_name_format() {
        let validator = AnchorTokenValidator::new().unwrap();
        
        let valid_names = vec![
            "validName",
            "_privateFunction", 
            "function_with_underscores",
            "CamelCaseFunction",
            "function123",
            "a",
            "_",
        ];

        for name in valid_names {
            let token = create_test_token(name, AnchorVersion::initial());
            let result = validator.validate_token(&token).unwrap();
            assert!(result.is_valid(), "Name '{}' should be valid", name);
        }
    }

    #[test]
    fn test_line_number_validation() {
        let validator = AnchorTokenValidator::new().unwrap();
        
        // Test zero start line
        let mut token = create_test_token("test", AnchorVersion::initial());
        token.start_line = 0;
        let result = validator.validate_token(&token).unwrap();
        assert!(result.has_warnings());

        // Test end line before start line
        token.start_line = 20;
        token.end_line = Some(10);
        let result = validator.validate_token(&token).unwrap();
        assert!(result.has_warnings());
    }

    #[test]
    fn test_opening_token_format_validation() {
        let validator = AnchorTokenValidator::new().unwrap();
        
        let valid_tokens = vec![
            "//@@FUNCTION:testFunction:v1.0.0@@",
            "//@@METHOD:getUserById:v2.1.3@@",
            "//@@CLASS:UserController:v1.0.0@@",
        ];

        for token in valid_tokens {
            let result = validator.validate_opening_token_format(token);
            assert!(result.is_ok(), "Token '{}' should be valid", token);
        }

        let invalid_tokens = vec![
            "//@@FUNCTION:testFunction@@", // Missing version
            "//@@:testFunction:v1.0.0@@",  // Missing type
            "//@@FUNCTION::v1.0.0@@",      // Missing name
            "@@FUNCTION:testFunction:v1.0.0@@", // Missing //
            "//@@FUNCTION:testFunction:1.0.0@@", // Missing v prefix
        ];

        for token in invalid_tokens {
            let result = validator.validate_opening_token_format(token);
            assert!(result.is_err(), "Token '{}' should be invalid", token);
        }
    }

    #[test]
    fn test_closing_token_format_validation() {
        let validator = AnchorTokenValidator::new().unwrap();
        
        let valid_tokens = vec![
            "//@@END:testFunction@@",
            "//@@END:_privateFunction@@",
            "//@@END:function_with_underscores@@",
        ];

        for token in valid_tokens {
            let result = validator.validate_closing_token_format(token);
            assert!(result.is_ok(), "Token '{}' should be valid", token);
        }

        let invalid_tokens = vec![
            "//@@END:@@",           // Missing name
            "@@END:testFunction@@", // Missing //
            "//@@END:test-func@@",  // Invalid character
        ];

        for token in invalid_tokens {
            let result = validator.validate_closing_token_format(token);
            assert!(result.is_err(), "Token '{}' should be invalid", token);
        }
    }

    #[test]
    fn test_duplicate_token_detection() {
        let validator = AnchorTokenValidator::new().unwrap();
        
        let token1 = create_test_token("duplicateFunction", AnchorVersion::initial());
        let token2 = create_test_token("duplicateFunction", AnchorVersion::new(1, 0, 1));
        
        let tokens = vec![token1, token2];
        let summary = validator.validate_tokens(&tokens).unwrap();
        
        assert!(!summary.is_valid());
        assert!(summary.has_errors());
    }

    #[test]
    fn test_source_token_validation() {
        let validator = AnchorTokenValidator::new().unwrap();
        
        let source = r#"
//@@FUNCTION:testFunction:v1.0.0@@
function testFunction() {
    return "test";
}
//@@END:testFunction@@

//@@METHOD:invalidMethod:v1@@  // Invalid version format
function invalidMethod() {}
        "#;

        let issues = validator.validate_source_tokens(source).unwrap();
        assert!(!issues.is_empty());
        
        // Should have error for invalid version format
        let has_version_error = issues.iter().any(|issue| 
            issue.severity == ValidationSeverity::Error && 
            issue.message.contains("Invalid opening token")
        );
        assert!(has_version_error);
    }

    #[test]
    fn test_unmatched_tokens() {
        let validator = AnchorTokenValidator::new().unwrap();
        
        let source = r#"
//@@FUNCTION:orphanFunction:v1.0.0@@
function orphanFunction() {}
// Missing closing token

//@@END:ghostFunction@@  // No opening token
        "#;

        let issues = validator.validate_source_tokens(source).unwrap();
        assert_eq!(issues.len(), 2); // One unmatched opening, one orphaned closing
        
        let has_unmatched = issues.iter().any(|issue| 
            issue.message.contains("Unmatched opening token")
        );
        let has_orphaned = issues.iter().any(|issue| 
            issue.message.contains("Orphaned closing token")
        );
        
        assert!(has_unmatched);
        assert!(has_orphaned);
    }
}