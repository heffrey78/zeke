//! Anchor token generation and management
//!
//! This module provides functionality to generate unique anchor tokens for code elements
//! and manage their lifecycle, including conflict resolution and version management.

use crate::anchor_token::{AnchorToken, AnchorTokenType, AnchorVersion, AnchorableElement};
use anyhow::{anyhow, Result};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Generates unique anchor tokens for code elements
pub struct AnchorTokenGenerator {
    /// Existing tokens mapped by identifier (TYPE:NAME)
    existing_tokens: HashMap<String, AnchorToken>,
    /// Track used names per type to handle conflicts
    name_usage: HashMap<AnchorTokenType, HashSet<String>>,
}

impl AnchorTokenGenerator {
    /// Create a new anchor token generator
    pub fn new() -> Self {
        Self {
            existing_tokens: HashMap::new(),
            name_usage: HashMap::new(),
        }
    }

    /// Create generator with existing tokens
    pub fn with_existing_tokens(existing_tokens: Vec<AnchorToken>) -> Self {
        let mut generator = Self::new();
        
        for token in existing_tokens {
            generator.register_existing_token(token);
        }
        
        generator
    }

    /// Register an existing token to track conflicts
    pub fn register_existing_token(&mut self, token: AnchorToken) {
        let identifier = token.identifier();
        
        // Track name usage
        self.name_usage
            .entry(token.token_type.clone())
            .or_insert_with(HashSet::new)
            .insert(token.name.clone());
        
        // Store the token
        self.existing_tokens.insert(identifier, token);
    }

    /// Generate a unique anchor token for an element
    pub fn generate_token(&mut self, element: &AnchorableElement) -> Result<AnchorToken> {
        let unique_name = self.ensure_unique_name(&element.element_type, &element.name)?;
        let version = self.determine_version(&element.element_type, &unique_name)?;

        let token = AnchorToken::new(
            element.element_type.clone(),
            unique_name.clone(),
            version,
            element.start_line,
            Some(element.end_line),
        );

        // Register the new token
        self.register_existing_token(token.clone());

        Ok(token)
    }

    /// Generate tokens for multiple elements
    pub fn generate_tokens(&mut self, elements: &[AnchorableElement]) -> Result<Vec<AnchorToken>> {
        let mut tokens = Vec::new();
        
        for element in elements {
            let token = self.generate_token(element)?;
            tokens.push(token);
        }
        
        Ok(tokens)
    }

    /// Update an existing token with new version
    pub fn update_token(&mut self, identifier: &str, element: &AnchorableElement) -> Result<AnchorToken> {
        if let Some(existing_token) = self.existing_tokens.get(identifier) {
            // Increment version based on content changes
            let mut new_version = existing_token.version.clone();
            
            // For now, increment patch version for any update
            // TODO: Implement semantic change detection for minor/major increments
            new_version.increment_patch();

            let updated_token = AnchorToken::new(
                element.element_type.clone(),
                existing_token.name.clone(),
                new_version,
                element.start_line,
                Some(element.end_line),
            );

            // Update the stored token
            self.existing_tokens.insert(identifier.to_string(), updated_token.clone());

            Ok(updated_token)
        } else {
            // Token doesn't exist, generate new one
            self.generate_token(element)
        }
    }

    /// Ensure name is unique within its type scope
    fn ensure_unique_name(&self, token_type: &AnchorTokenType, base_name: &str) -> Result<String> {
        let used_names = self.name_usage.get(token_type).cloned().unwrap_or_default();
        
        if !used_names.contains(base_name) {
            return Ok(base_name.to_string());
        }

        // Generate unique variant
        for i in 1..=999 {
            let variant_name = format!("{}_{}", base_name, i);
            if !used_names.contains(&variant_name) {
                return Ok(variant_name);
            }
        }

        // Fallback to UUID-based naming if we exhaust numeric variants
        let uuid_suffix = Uuid::new_v4().to_string()[..8].to_string();
        Ok(format!("{}_{}", base_name, uuid_suffix))
    }

    /// Determine appropriate version for a token
    fn determine_version(&self, token_type: &AnchorTokenType, name: &str) -> Result<AnchorVersion> {
        let identifier = format!("{}:{}", token_type, name);
        
        if let Some(existing_token) = self.existing_tokens.get(&identifier) {
            // Return existing version (will be incremented if updated)
            Ok(existing_token.version.clone())
        } else {
            // New token gets initial version
            Ok(AnchorVersion::initial())
        }
    }

    /// Get all existing tokens
    pub fn get_existing_tokens(&self) -> Vec<&AnchorToken> {
        self.existing_tokens.values().collect()
    }

    /// Check if a token exists
    pub fn token_exists(&self, identifier: &str) -> bool {
        self.existing_tokens.contains_key(identifier)
    }

    /// Remove a token (for cleanup/refactoring scenarios)
    pub fn remove_token(&mut self, identifier: &str) -> Option<AnchorToken> {
        if let Some(token) = self.existing_tokens.remove(identifier) {
            // Remove from name usage tracking
            if let Some(used_names) = self.name_usage.get_mut(&token.token_type) {
                used_names.remove(&token.name);
            }
            Some(token)
        } else {
            None
        }
    }

    /// Get statistics about token usage
    pub fn get_statistics(&self) -> TokenStatistics {
        let mut stats = TokenStatistics::default();
        
        for token in self.existing_tokens.values() {
            *stats.by_type.entry(token.token_type.clone()).or_insert(0) += 1;
            stats.total_tokens += 1;
        }
        
        stats
    }
}

impl Default for AnchorTokenGenerator {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about anchor token usage
#[derive(Debug, Default)]
pub struct TokenStatistics {
    pub total_tokens: usize,
    pub by_type: HashMap<AnchorTokenType, usize>,
}

impl TokenStatistics {
    pub fn tokens_of_type(&self, token_type: &AnchorTokenType) -> usize {
        self.by_type.get(token_type).copied().unwrap_or(0)
    }
}

/// Conflict resolution strategy for duplicate names
#[derive(Debug, Clone, PartialEq)]
pub enum ConflictResolution {
    /// Add numeric suffix (name_1, name_2, etc.)
    NumericSuffix,
    /// Add UUID-based suffix
    UuidSuffix,
    /// Use qualified names with parent context
    QualifiedNames,
    /// Manual resolution required
    Manual,
}

/// Manages conflict resolution for anchor token generation
pub struct ConflictResolver {
    strategy: ConflictResolution,
}

impl ConflictResolver {
    pub fn new(strategy: ConflictResolution) -> Self {
        Self { strategy }
    }

    /// Resolve naming conflict using configured strategy
    pub fn resolve_conflict(
        &self,
        base_name: &str,
        used_names: &HashSet<String>,
        _element: &AnchorableElement,
    ) -> Result<String> {
        match self.strategy {
            ConflictResolution::NumericSuffix => {
                self.resolve_with_numeric_suffix(base_name, used_names)
            },
            ConflictResolution::UuidSuffix => {
                self.resolve_with_uuid_suffix(base_name)
            },
            ConflictResolution::QualifiedNames => {
                // TODO: Implement qualified naming with parent context
                self.resolve_with_numeric_suffix(base_name, used_names)
            },
            ConflictResolution::Manual => {
                Err(anyhow!("Manual conflict resolution required for name: {}", base_name))
            },
        }
    }

    fn resolve_with_numeric_suffix(&self, base_name: &str, used_names: &HashSet<String>) -> Result<String> {
        for i in 1..=999 {
            let candidate = format!("{}_{}", base_name, i);
            if !used_names.contains(&candidate) {
                return Ok(candidate);
            }
        }
        
        Err(anyhow!("Unable to resolve conflict for name: {} (too many variants)", base_name))
    }

    fn resolve_with_uuid_suffix(&self, base_name: &str) -> Result<String> {
        let uuid_suffix = Uuid::new_v4().to_string()[..8].to_string();
        Ok(format!("{}_{}", base_name, uuid_suffix))
    }
}

impl Default for ConflictResolver {
    fn default() -> Self {
        Self::new(ConflictResolution::NumericSuffix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anchor_token::{AnchorTokenType, AnchorVersion};

    fn create_test_element(name: &str, element_type: AnchorTokenType) -> AnchorableElement {
        AnchorableElement {
            element_type,
            name: name.to_string(),
            start_line: 1,
            end_line: 10,
            node_text: "test code".to_string(),
        }
    }

    #[test]
    fn test_generator_creation() {
        let generator = AnchorTokenGenerator::new();
        assert_eq!(generator.existing_tokens.len(), 0);
        assert_eq!(generator.name_usage.len(), 0);
    }

    #[test]
    fn test_generate_token() {
        let mut generator = AnchorTokenGenerator::new();
        let element = create_test_element("testFunction", AnchorTokenType::Function);
        
        let token = generator.generate_token(&element).unwrap();
        
        assert_eq!(token.token_type, AnchorTokenType::Function);
        assert_eq!(token.name, "testFunction");
        assert_eq!(token.version, AnchorVersion::initial());
        assert_eq!(token.start_line, 1);
        assert_eq!(token.end_line, Some(10));
    }

    #[test]
    fn test_name_conflict_resolution() {
        let mut generator = AnchorTokenGenerator::new();
        
        // Create first element
        let element1 = create_test_element("testFunction", AnchorTokenType::Function);
        let token1 = generator.generate_token(&element1).unwrap();
        assert_eq!(token1.name, "testFunction");
        
        // Create second element with same name - should get unique name
        let element2 = create_test_element("testFunction", AnchorTokenType::Function);
        let token2 = generator.generate_token(&element2).unwrap();
        assert_eq!(token2.name, "testFunction_1");
        
        // Third element with same name
        let element3 = create_test_element("testFunction", AnchorTokenType::Function);
        let token3 = generator.generate_token(&element3).unwrap();
        assert_eq!(token3.name, "testFunction_2");
    }

    #[test]
    fn test_different_types_same_name() {
        let mut generator = AnchorTokenGenerator::new();
        
        // Same name but different types should not conflict
        let function_element = create_test_element("test", AnchorTokenType::Function);
        let class_element = create_test_element("test", AnchorTokenType::Class);
        
        let function_token = generator.generate_token(&function_element).unwrap();
        let class_token = generator.generate_token(&class_element).unwrap();
        
        assert_eq!(function_token.name, "test");
        assert_eq!(class_token.name, "test");
        assert_ne!(function_token.identifier(), class_token.identifier());
    }

    #[test]
    fn test_update_token() {
        let mut generator = AnchorTokenGenerator::new();
        let element = create_test_element("testFunction", AnchorTokenType::Function);
        
        // Generate initial token
        let token = generator.generate_token(&element).unwrap();
        assert_eq!(token.version, AnchorVersion::initial());
        
        // Update token
        let identifier = token.identifier();
        let updated_element = AnchorableElement {
            start_line: 5,
            end_line: 15,
            ..element
        };
        
        let updated_token = generator.update_token(&identifier, &updated_element).unwrap();
        assert_eq!(updated_token.version, AnchorVersion::new(1, 0, 1)); // Patch incremented
        assert_eq!(updated_token.start_line, 5);
        assert_eq!(updated_token.end_line, Some(15));
    }

    #[test]
    fn test_with_existing_tokens() {
        let existing_token = AnchorToken::new(
            AnchorTokenType::Function,
            "existingFunction".to_string(),
            AnchorVersion::new(2, 1, 0),
            1,
            Some(10),
        );
        
        let generator = AnchorTokenGenerator::with_existing_tokens(vec![existing_token.clone()]);
        
        assert!(generator.token_exists(&existing_token.identifier()));
        assert_eq!(generator.existing_tokens.len(), 1);
    }

    #[test]
    fn test_remove_token() {
        let mut generator = AnchorTokenGenerator::new();
        let element = create_test_element("testFunction", AnchorTokenType::Function);
        
        let token = generator.generate_token(&element).unwrap();
        let identifier = token.identifier();
        
        assert!(generator.token_exists(&identifier));
        
        let removed_token = generator.remove_token(&identifier);
        assert!(removed_token.is_some());
        assert!(!generator.token_exists(&identifier));
    }

    #[test]
    fn test_statistics() {
        let mut generator = AnchorTokenGenerator::new();
        
        let function_element = create_test_element("func1", AnchorTokenType::Function);
        let method_element = create_test_element("method1", AnchorTokenType::Method);
        let class_element = create_test_element("class1", AnchorTokenType::Class);
        
        generator.generate_token(&function_element).unwrap();
        generator.generate_token(&method_element).unwrap();
        generator.generate_token(&class_element).unwrap();
        
        let stats = generator.get_statistics();
        assert_eq!(stats.total_tokens, 3);
        assert_eq!(stats.tokens_of_type(&AnchorTokenType::Function), 1);
        assert_eq!(stats.tokens_of_type(&AnchorTokenType::Method), 1);
        assert_eq!(stats.tokens_of_type(&AnchorTokenType::Class), 1);
        assert_eq!(stats.tokens_of_type(&AnchorTokenType::Interface), 0);
    }

    #[test]
    fn test_conflict_resolver_numeric_suffix() {
        let resolver = ConflictResolver::new(ConflictResolution::NumericSuffix);
        let mut used_names = HashSet::new();
        used_names.insert("test".to_string());
        used_names.insert("test_1".to_string());
        
        let element = create_test_element("test", AnchorTokenType::Function);
        let resolved = resolver.resolve_conflict("test", &used_names, &element).unwrap();
        
        assert_eq!(resolved, "test_2");
    }

    #[test]
    fn test_conflict_resolver_uuid_suffix() {
        let resolver = ConflictResolver::new(ConflictResolution::UuidSuffix);
        let used_names = HashSet::new();
        
        let element = create_test_element("test", AnchorTokenType::Function);
        let resolved = resolver.resolve_conflict("test", &used_names, &element).unwrap();
        
        assert!(resolved.starts_with("test_"));
        assert!(resolved.len() > "test_".len());
    }

    #[test]
    fn test_conflict_resolver_manual() {
        let resolver = ConflictResolver::new(ConflictResolution::Manual);
        let used_names = HashSet::new();
        
        let element = create_test_element("test", AnchorTokenType::Function);
        let result = resolver.resolve_conflict("test", &used_names, &element);
        
        assert!(result.is_err());
    }
}