//! Anchor token management for code synchronization
//!
//! This module provides high-level management of anchor tokens, including
//! synchronization with source code, update detection, and batch operations.

use crate::anchor_token::{AnchorToken, AnchorTokenParser, AnchorableElement};
use crate::anchor_token_generator::{AnchorTokenGenerator, TokenStatistics};
use crate::anchor_token_validator::{AnchorTokenValidator, ValidationSummary, ValidationIssue};
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tree_sitter::{Parser, Tree};

/// Manages anchor tokens for a codebase
pub struct AnchorTokenManager {
    /// Parsers for different languages
    parsers: HashMap<String, AnchorTokenParser>,
    /// Token generator for creating new tokens
    generator: AnchorTokenGenerator,
    /// Validator for ensuring token compliance
    validator: AnchorTokenValidator,
    /// Tree-sitter parsers for AST generation
    tree_parsers: HashMap<String, Parser>,
}

impl AnchorTokenManager {
    /// Create a new anchor token manager
    pub fn new() -> Result<Self> {
        let mut parsers = HashMap::new();
        let mut tree_parsers = HashMap::new();

        // Initialize TypeScript support
        let ts_parser = AnchorTokenParser::new_typescript()?;
        parsers.insert("typescript".to_string(), ts_parser);
        
        let mut ts_tree_parser = Parser::new();
        ts_tree_parser.set_language(tree_sitter_typescript::language_typescript())?;
        tree_parsers.insert("typescript".to_string(), ts_tree_parser);

        // Initialize Rust support
        let rust_parser = AnchorTokenParser::new_rust()?;
        parsers.insert("rust".to_string(), rust_parser);
        
        let mut rust_tree_parser = Parser::new();
        rust_tree_parser.set_language(tree_sitter_rust::language())?;
        tree_parsers.insert("rust".to_string(), rust_tree_parser);

        Ok(Self {
            parsers,
            generator: AnchorTokenGenerator::new(),
            validator: AnchorTokenValidator::new()?,
            tree_parsers,
        })
    }

    /// Create manager with existing tokens
    pub fn with_existing_tokens(existing_tokens: Vec<AnchorToken>) -> Result<Self> {
        let mut manager = Self::new()?;
        manager.generator = AnchorTokenGenerator::with_existing_tokens(existing_tokens);
        Ok(manager)
    }

    /// Process a single file for anchor token management
    pub fn process_file(&mut self, file_path: &Path, source: &str) -> Result<FileProcessingResult> {
        let language = self.detect_language(file_path)?;
        
        // Parse existing tokens from source
        let existing_tokens = {
            let parser = self.parsers.get(&language)
                .ok_or_else(|| anyhow!("Unsupported language: {}", language))?;
            parser.parse_existing_tokens(source)?
        };
        
        // Parse AST and extract anchorable elements  
        let tree = self.parse_source(&language, source)?;
        let anchorable_elements = {
            let parser = self.parsers.get(&language)
                .ok_or_else(|| anyhow!("Unsupported language: {}", language))?;
            parser.extract_anchorable_elements(&tree, source)?
        };
        
        // Generate tokens for new elements
        let mut new_tokens = Vec::new();
        let mut updated_tokens = Vec::new();
        
        for element in &anchorable_elements {
            let element_id = format!("{}:{}", element.element_type, element.name);
            
            if let Some(existing) = existing_tokens.iter().find(|t| t.identifier() == element_id) {
                // Check if element changed and needs version update
                if self.element_changed(existing, element) {
                    let updated_token = self.generator.update_token(&element_id, element)?;
                    updated_tokens.push(updated_token);
                }
            } else {
                // New element, generate token
                let new_token = self.generator.generate_token(element)?;
                new_tokens.push(new_token);
            }
        }
        
        // Collect all current tokens
        let mut all_current_tokens = existing_tokens.clone();
        all_current_tokens.extend(new_tokens.clone());
        all_current_tokens.extend(updated_tokens.clone());
        
        // Validate all tokens
        let validation_summary = self.validator.validate_tokens(&all_current_tokens)?;
        let source_validation_issues = self.validator.validate_source_tokens(source)?;
        
        Ok(FileProcessingResult {
            file_path: file_path.to_path_buf(),
            language,
            existing_tokens,
            new_tokens,
            updated_tokens,
            anchorable_elements,
            validation_summary,
            source_validation_issues,
        })
    }

    /// Process multiple files in batch
    pub fn process_files(&mut self, file_paths: &[PathBuf], sources: &[String]) -> Result<BatchProcessingResult> {
        if file_paths.len() != sources.len() {
            return Err(anyhow!("File paths and sources length mismatch"));
        }

        let mut file_results = Vec::new();
        let mut global_issues = Vec::new();
        
        for (file_path, source) in file_paths.iter().zip(sources.iter()) {
            match self.process_file(file_path, source) {
                Ok(result) => file_results.push(result),
                Err(e) => {
                    global_issues.push(ValidationIssue::new(
                        crate::anchor_token_validator::ValidationSeverity::Error,
                        format!("Failed to process file: {}", file_path.display()),
                        e.to_string(),
                    ));
                }
            }
        }

        // Collect cross-file validation issues
        self.validate_cross_file_consistency(&file_results, &mut global_issues)?;

        Ok(BatchProcessingResult {
            file_results,
            global_issues,
        })
    }

    /// Generate updated source code with anchor tokens
    pub fn generate_updated_source(&self, original_source: &str, tokens: &[AnchorToken]) -> Result<String> {
        let mut lines: Vec<String> = original_source.lines().map(|s| s.to_string()).collect();
        let mut insertions = Vec::new();

        // Find positions to insert tokens
        for token in tokens {
            // Insert opening token before the element
            if token.start_line > 0 && token.start_line <= lines.len() {
                insertions.push((token.start_line - 1, token.opening_token()));
            }

            // Insert closing token after the element if we have end line
            if let Some(end_line) = token.end_line {
                if end_line <= lines.len() {
                    insertions.push((end_line, token.closing_token()));
                }
            }
        }

        // Sort insertions by line number (descending to avoid offset issues)
        insertions.sort_by(|a, b| b.0.cmp(&a.0));

        // Apply insertions
        for (line_index, token_text) in insertions {
            lines.insert(line_index, token_text);
        }

        Ok(lines.join("\n"))
    }

    /// Remove all anchor tokens from source code
    pub fn strip_anchor_tokens(&self, source: &str) -> String {
        source
            .lines()
            .filter(|line| {
                let trimmed = line.trim();
                !(trimmed.starts_with("//@@") && trimmed.ends_with("@@"))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Get statistics about managed tokens
    pub fn get_statistics(&self) -> TokenStatistics {
        self.generator.get_statistics()
    }

    /// Detect file language from extension
    fn detect_language(&self, file_path: &Path) -> Result<String> {
        match file_path.extension().and_then(|ext| ext.to_str()) {
            Some("ts") | Some("tsx") => Ok("typescript".to_string()),
            Some("rs") => Ok("rust".to_string()),
            Some("js") | Some("jsx") => Ok("javascript".to_string()),
            _ => Err(anyhow!("Unsupported file extension: {:?}", file_path.extension())),
        }
    }

    /// Parse source code to AST using Tree-sitter
    fn parse_source(&mut self, language: &str, source: &str) -> Result<Tree> {
        let parser = self.tree_parsers.get_mut(language)
            .ok_or_else(|| anyhow!("No parser available for language: {}", language))?;
        
        parser.parse(source, None)
            .ok_or_else(|| anyhow!("Failed to parse source code"))
    }

    /// Check if an element has changed compared to existing token
    fn element_changed(&self, token: &AnchorToken, element: &AnchorableElement) -> bool {
        // Simple change detection based on line numbers
        // In a real implementation, this could compare AST hashes or content
        token.start_line != element.start_line || 
        token.end_line != Some(element.end_line)
    }

    /// Validate consistency across multiple files
    fn validate_cross_file_consistency(
        &self,
        file_results: &[FileProcessingResult],
        global_issues: &mut Vec<ValidationIssue>,
    ) -> Result<()> {
        let mut all_tokens = HashMap::new();
        
        // Collect all tokens across files
        for result in file_results {
            for token in &result.existing_tokens {
                let identifier = token.identifier();
                if let Some(existing_file) = all_tokens.get(&identifier) {
                    global_issues.push(ValidationIssue::new(
                        crate::anchor_token_validator::ValidationSeverity::Error,
                        "Duplicate token across files".to_string(),
                        format!("Token '{}' found in both {} and {}", 
                               identifier, existing_file, result.file_path.display()),
                    ));
                } else {
                    all_tokens.insert(identifier, result.file_path.display().to_string());
                }
            }
        }

        Ok(())
    }
}

impl Default for AnchorTokenManager {
    fn default() -> Self {
        Self::new().expect("Failed to create default AnchorTokenManager")
    }
}

/// Result of processing a single file
#[derive(Debug)]
pub struct FileProcessingResult {
    pub file_path: PathBuf,
    pub language: String,
    pub existing_tokens: Vec<AnchorToken>,
    pub new_tokens: Vec<AnchorToken>,
    pub updated_tokens: Vec<AnchorToken>,
    pub anchorable_elements: Vec<AnchorableElement>,
    pub validation_summary: ValidationSummary,
    pub source_validation_issues: Vec<ValidationIssue>,
}

impl FileProcessingResult {
    /// Get all tokens (existing + new + updated)
    pub fn all_tokens(&self) -> Vec<&AnchorToken> {
        let mut tokens = Vec::new();
        tokens.extend(&self.existing_tokens);
        tokens.extend(&self.new_tokens);
        tokens.extend(&self.updated_tokens);
        tokens
    }

    /// Check if file has any validation issues
    pub fn has_issues(&self) -> bool {
        !self.validation_summary.is_valid() || !self.source_validation_issues.is_empty()
    }

    /// Get total issue count
    pub fn total_issue_count(&self) -> usize {
        self.validation_summary.total_error_count() + 
        self.validation_summary.total_warning_count() +
        self.source_validation_issues.len()
    }
}

/// Result of processing multiple files
#[derive(Debug)]
pub struct BatchProcessingResult {
    pub file_results: Vec<FileProcessingResult>,
    pub global_issues: Vec<ValidationIssue>,
}

impl BatchProcessingResult {
    /// Check if batch has any issues
    pub fn has_issues(&self) -> bool {
        !self.global_issues.is_empty() || 
        self.file_results.iter().any(|r| r.has_issues())
    }

    /// Get total issue count across all files
    pub fn total_issue_count(&self) -> usize {
        let file_issues: usize = self.file_results.iter().map(|r| r.total_issue_count()).sum();
        file_issues + self.global_issues.len()
    }

    /// Get statistics across all files
    pub fn get_summary_statistics(&self) -> BatchStatistics {
        let mut stats = BatchStatistics::default();
        
        for result in &self.file_results {
            stats.total_files += 1;
            stats.total_existing_tokens += result.existing_tokens.len();
            stats.total_new_tokens += result.new_tokens.len();
            stats.total_updated_tokens += result.updated_tokens.len();
            stats.total_anchorable_elements += result.anchorable_elements.len();
            
            if result.has_issues() {
                stats.files_with_issues += 1;
            }
        }
        
        stats.total_global_issues = self.global_issues.len();
        stats
    }
}

/// Statistics for batch processing
#[derive(Debug, Default)]
pub struct BatchStatistics {
    pub total_files: usize,
    pub files_with_issues: usize,
    pub total_existing_tokens: usize,
    pub total_new_tokens: usize,
    pub total_updated_tokens: usize,
    pub total_anchorable_elements: usize,
    pub total_global_issues: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_manager_creation() {
        let manager = AnchorTokenManager::new();
        assert!(manager.is_ok());
    }

    #[test]
    fn test_language_detection() {
        let manager = AnchorTokenManager::new().unwrap();
        
        assert_eq!(manager.detect_language(Path::new("test.ts")).unwrap(), "typescript");
        assert_eq!(manager.detect_language(Path::new("test.tsx")).unwrap(), "typescript");
        assert_eq!(manager.detect_language(Path::new("test.rs")).unwrap(), "rust");
        assert!(manager.detect_language(Path::new("test.py")).is_err());
    }

    #[test]
    fn test_strip_anchor_tokens() {
        let manager = AnchorTokenManager::new().unwrap();
        
        let source_with_tokens = r#"
//@@FUNCTION:testFunction:v1.0.0@@
function testFunction() {
    return "test";
}
//@@END:testFunction@@

function normalFunction() {
    return "normal";
}
        "#;

        let stripped = manager.strip_anchor_tokens(source_with_tokens);
        
        assert!(!stripped.contains("@@"));
        assert!(stripped.contains("function testFunction()"));
        assert!(stripped.contains("function normalFunction()"));
    }

    #[test]
    fn test_process_typescript_file() {
        let mut manager = AnchorTokenManager::new().unwrap();
        
        let typescript_source = r#"
interface User {
    id: string;
    name: string;
}

function getUserById(id: string): User {
    return { id, name: "Test" };
}

class UserService {
    getUser(id: string): User {
        return getUserById(id);
    }
}
        "#;

        let file_path = PathBuf::from("test.ts");
        let result = manager.process_file(&file_path, typescript_source);
        
        assert!(result.is_ok());
        let result = result.unwrap();
        
        assert_eq!(result.language, "typescript");
        assert!(!result.anchorable_elements.is_empty());
        // Should find interface, function, class, and method
        assert!(result.anchorable_elements.len() >= 3);
    }

    #[test]
    fn test_batch_processing() {
        let mut manager = AnchorTokenManager::new().unwrap();
        
        let file_paths = vec![
            PathBuf::from("test1.ts"),
            PathBuf::from("test2.rs"),
        ];
        
        let sources = vec![
            "function test1() {}".to_string(),
            "fn test2() {}".to_string(),
        ];
        
        let result = manager.process_files(&file_paths, &sources);
        assert!(result.is_ok());
        
        let result = result.unwrap();
        assert_eq!(result.file_results.len(), 2);
    }

    #[test]
    fn test_generate_updated_source() {
        let manager = AnchorTokenManager::new().unwrap();
        
        let original_source = r#"
function testFunction() {
    return "test";
}
        "#;

        let token = AnchorToken::new(
            crate::anchor_token::AnchorTokenType::Function,
            "testFunction".to_string(),
            crate::anchor_token::AnchorVersion::initial(),
            2,  // Line where function starts
            Some(4), // Line where function ends
        );

        let updated_source = manager.generate_updated_source(original_source, &[token]).unwrap();
        
        assert!(updated_source.contains("//@@FUNCTION:testFunction:v1.0.0@@"));
        assert!(updated_source.contains("//@@END:testFunction@@"));
        assert!(updated_source.contains("function testFunction()"));
    }

    #[test]
    fn test_with_existing_tokens() {
        let existing_token = AnchorToken::new(
            crate::anchor_token::AnchorTokenType::Function,
            "existingFunction".to_string(),
            crate::anchor_token::AnchorVersion::new(2, 1, 0),
            10,
            Some(20),
        );

        let manager = AnchorTokenManager::with_existing_tokens(vec![existing_token]).unwrap();
        let stats = manager.get_statistics();
        
        assert_eq!(stats.total_tokens, 1);
    }
}