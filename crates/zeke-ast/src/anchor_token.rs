//! Anchor token management system for stable code references
//!
//! This module provides functionality to generate, parse, and manage anchor tokens
//! that serve as stable references to code locations, independent of line numbers.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use tree_sitter::{Node, Tree};

/// Represents the type of code element that an anchor token references
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnchorTokenType {
    Function,
    Method,
    Class,
    Interface,
    Struct,
    Impl,
    Module,
}

impl fmt::Display for AnchorTokenType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnchorTokenType::Function => write!(f, "FUNCTION"),
            AnchorTokenType::Method => write!(f, "METHOD"),
            AnchorTokenType::Class => write!(f, "CLASS"),
            AnchorTokenType::Interface => write!(f, "INTERFACE"),
            AnchorTokenType::Struct => write!(f, "STRUCT"),
            AnchorTokenType::Impl => write!(f, "IMPL"),
            AnchorTokenType::Module => write!(f, "MODULE"),
        }
    }
}

impl std::str::FromStr for AnchorTokenType {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_uppercase().as_str() {
            "FUNCTION" => Ok(AnchorTokenType::Function),
            "METHOD" => Ok(AnchorTokenType::Method),
            "CLASS" => Ok(AnchorTokenType::Class),
            "INTERFACE" => Ok(AnchorTokenType::Interface),
            "STRUCT" => Ok(AnchorTokenType::Struct),
            "IMPL" => Ok(AnchorTokenType::Impl),
            "MODULE" => Ok(AnchorTokenType::Module),
            _ => Err(anyhow!("Unknown anchor token type: {}", s)),
        }
    }
}

/// Represents a semantic version for anchor tokens
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AnchorVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl AnchorVersion {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    pub fn initial() -> Self {
        Self::new(1, 0, 0)
    }

    pub fn increment_patch(&mut self) {
        self.patch += 1;
    }

    pub fn increment_minor(&mut self) {
        self.minor += 1;
        self.patch = 0;
    }

    pub fn increment_major(&mut self) {
        self.major += 1;
        self.minor = 0;
        self.patch = 0;
    }
}

impl fmt::Display for AnchorVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl std::str::FromStr for AnchorVersion {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let version_str = s.strip_prefix('v').unwrap_or(s);
        let parts: Vec<&str> = version_str.split('.').collect();
        
        if parts.len() != 3 {
            return Err(anyhow!("Invalid version format: {}", s));
        }

        let major = parts[0].parse::<u32>()
            .map_err(|_| anyhow!("Invalid major version: {}", parts[0]))?;
        let minor = parts[1].parse::<u32>()
            .map_err(|_| anyhow!("Invalid minor version: {}", parts[1]))?;
        let patch = parts[2].parse::<u32>()
            .map_err(|_| anyhow!("Invalid patch version: {}", parts[2]))?;

        Ok(AnchorVersion::new(major, minor, patch))
    }
}

/// Represents an anchor token with its components
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AnchorToken {
    pub token_type: AnchorTokenType,
    pub name: String,
    pub version: AnchorVersion,
    pub start_line: usize,
    pub end_line: Option<usize>,
}

impl AnchorToken {
    pub fn new(
        token_type: AnchorTokenType,
        name: String,
        version: AnchorVersion,
        start_line: usize,
        end_line: Option<usize>,
    ) -> Self {
        Self {
            token_type,
            name,
            version,
            start_line,
            end_line,
        }
    }

    /// Generate the opening anchor token string
    pub fn opening_token(&self) -> String {
        format!("//@@{}:{}:{}@@", self.token_type, self.name, self.version)
    }

    /// Generate the closing anchor token string  
    pub fn closing_token(&self) -> String {
        format!("//@@END:{}@@", self.name)
    }

    /// Get unique identifier for this anchor token
    pub fn identifier(&self) -> String {
        format!("{}:{}", self.token_type, self.name)
    }
}

impl fmt::Display for AnchorToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.opening_token())
    }
}

/// Parses anchor tokens from source code using Tree-sitter AST
pub struct AnchorTokenParser {
    language: tree_sitter::Language,
}

impl AnchorTokenParser {
    /// Create a new parser for TypeScript
    pub fn new_typescript() -> Result<Self> {
        Ok(Self {
            language: tree_sitter_typescript::language_typescript(),
        })
    }

    /// Create a new parser for Rust
    pub fn new_rust() -> Result<Self> {
        Ok(Self {
            language: tree_sitter_rust::language(),
        })
    }

    /// Parse existing anchor tokens from source code
    pub fn parse_existing_tokens(&self, source: &str) -> Result<Vec<AnchorToken>> {
        let mut tokens = Vec::new();
        
        for (line_num, line) in source.lines().enumerate() {
            if let Some(token) = self.parse_token_from_line(line, line_num + 1)? {
                tokens.push(token);
            }
        }

        Ok(tokens)
    }

    /// Parse a single token from a line of code
    fn parse_token_from_line(&self, line: &str, line_num: usize) -> Result<Option<AnchorToken>> {
        let trimmed = line.trim();
        
        // Check for opening token format: //@@TYPE:NAME:VERSION@@
        if let Some(token_content) = trimmed.strip_prefix("//@@").and_then(|s| s.strip_suffix("@@")) {
            if token_content.starts_with("END:") {
                return Ok(None); // Skip end tokens for now
            }

            let parts: Vec<&str> = token_content.split(':').collect();
            if parts.len() != 3 {
                return Err(anyhow!("Invalid anchor token format at line {}: {}", line_num, line));
            }

            let token_type = parts[0].parse::<AnchorTokenType>()?;
            let name = parts[1].to_string();
            let version = parts[2].parse::<AnchorVersion>()?;

            return Ok(Some(AnchorToken::new(
                token_type,
                name,
                version,
                line_num,
                None,
            )));
        }

        Ok(None)
    }

    /// Extract anchor-able elements from Tree-sitter AST
    pub fn extract_anchorable_elements(&self, tree: &Tree, source: &str) -> Result<Vec<AnchorableElement>> {
        let mut elements = Vec::new();
        let root_node = tree.root_node();
        
        self.traverse_node_for_elements(root_node, source, &mut elements)?;
        
        Ok(elements)
    }

    /// Recursively traverse AST nodes to find anchorable elements
    fn traverse_node_for_elements(
        &self,
        node: Node,
        source: &str,
        elements: &mut Vec<AnchorableElement>,
    ) -> Result<()> {
        match node.kind() {
            // TypeScript function declarations
            "function_declaration" => {
                if let Some(element) = self.extract_function_element(node, source)? {
                    elements.push(element);
                }
            },
            // TypeScript method definitions
            "method_definition" => {
                if let Some(element) = self.extract_method_element(node, source)? {
                    elements.push(element);
                }
            },
            // TypeScript class declarations
            "class_declaration" => {
                if let Some(element) = self.extract_class_element(node, source)? {
                    elements.push(element);
                }
            },
            // TypeScript interface declarations
            "interface_declaration" => {
                if let Some(element) = self.extract_interface_element(node, source)? {
                    elements.push(element);
                }
            },
            // Rust function items
            "function_item" => {
                if let Some(element) = self.extract_rust_function_element(node, source)? {
                    elements.push(element);
                }
            },
            // Rust struct items
            "struct_item" => {
                if let Some(element) = self.extract_rust_struct_element(node, source)? {
                    elements.push(element);
                }
            },
            // Rust impl blocks
            "impl_item" => {
                if let Some(element) = self.extract_rust_impl_element(node, source)? {
                    elements.push(element);
                }
            },
            _ => {}
        }

        // Recursively process child nodes
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.traverse_node_for_elements(child, source, elements)?;
        }

        Ok(())
    }

    /// Extract function element details
    fn extract_function_element(&self, node: Node, source: &str) -> Result<Option<AnchorableElement>> {
        let name_node = node.child_by_field_name("name")
            .ok_or_else(|| anyhow!("Function declaration missing name"))?;
        
        let name = name_node.utf8_text(source.as_bytes())?.to_string();
        let start_line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;

        Ok(Some(AnchorableElement {
            element_type: AnchorTokenType::Function,
            name,
            start_line,
            end_line,
            node_text: node.utf8_text(source.as_bytes())?.to_string(),
        }))
    }

    /// Extract method element details
    fn extract_method_element(&self, node: Node, source: &str) -> Result<Option<AnchorableElement>> {
        let name_node = node.child_by_field_name("name")
            .ok_or_else(|| anyhow!("Method definition missing name"))?;
        
        let name = name_node.utf8_text(source.as_bytes())?.to_string();
        let start_line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;

        Ok(Some(AnchorableElement {
            element_type: AnchorTokenType::Method,
            name,
            start_line,
            end_line,
            node_text: node.utf8_text(source.as_bytes())?.to_string(),
        }))
    }

    /// Extract class element details
    fn extract_class_element(&self, node: Node, source: &str) -> Result<Option<AnchorableElement>> {
        let name_node = node.child_by_field_name("name")
            .ok_or_else(|| anyhow!("Class declaration missing name"))?;
        
        let name = name_node.utf8_text(source.as_bytes())?.to_string();
        let start_line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;

        Ok(Some(AnchorableElement {
            element_type: AnchorTokenType::Class,
            name,
            start_line,
            end_line,
            node_text: node.utf8_text(source.as_bytes())?.to_string(),
        }))
    }

    /// Extract interface element details
    fn extract_interface_element(&self, node: Node, source: &str) -> Result<Option<AnchorableElement>> {
        let name_node = node.child_by_field_name("name")
            .ok_or_else(|| anyhow!("Interface declaration missing name"))?;
        
        let name = name_node.utf8_text(source.as_bytes())?.to_string();
        let start_line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;

        Ok(Some(AnchorableElement {
            element_type: AnchorTokenType::Interface,
            name,
            start_line,
            end_line,
            node_text: node.utf8_text(source.as_bytes())?.to_string(),
        }))
    }

    /// Extract Rust function element details
    fn extract_rust_function_element(&self, node: Node, source: &str) -> Result<Option<AnchorableElement>> {
        let name_node = node.child_by_field_name("name")
            .ok_or_else(|| anyhow!("Rust function missing name"))?;
        
        let name = name_node.utf8_text(source.as_bytes())?.to_string();
        let start_line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;

        Ok(Some(AnchorableElement {
            element_type: AnchorTokenType::Function,
            name,
            start_line,
            end_line,
            node_text: node.utf8_text(source.as_bytes())?.to_string(),
        }))
    }

    /// Extract Rust struct element details
    fn extract_rust_struct_element(&self, node: Node, source: &str) -> Result<Option<AnchorableElement>> {
        let name_node = node.child_by_field_name("name")
            .ok_or_else(|| anyhow!("Rust struct missing name"))?;
        
        let name = name_node.utf8_text(source.as_bytes())?.to_string();
        let start_line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;

        Ok(Some(AnchorableElement {
            element_type: AnchorTokenType::Struct,
            name,
            start_line,
            end_line,
            node_text: node.utf8_text(source.as_bytes())?.to_string(),
        }))
    }

    /// Extract Rust impl element details
    fn extract_rust_impl_element(&self, node: Node, source: &str) -> Result<Option<AnchorableElement>> {
        let type_node = node.child_by_field_name("type")
            .ok_or_else(|| anyhow!("Rust impl missing type"))?;
        
        let name = type_node.utf8_text(source.as_bytes())?.to_string();
        let start_line = node.start_position().row + 1;
        let end_line = node.end_position().row + 1;

        Ok(Some(AnchorableElement {
            element_type: AnchorTokenType::Impl,
            name,
            start_line,
            end_line,
            node_text: node.utf8_text(source.as_bytes())?.to_string(),
        }))
    }
}

/// Represents an element in source code that can have an anchor token
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorableElement {
    pub element_type: AnchorTokenType,
    pub name: String,
    pub start_line: usize,
    pub end_line: usize,
    pub node_text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anchor_token_type_display() {
        assert_eq!(AnchorTokenType::Function.to_string(), "FUNCTION");
        assert_eq!(AnchorTokenType::Method.to_string(), "METHOD");
        assert_eq!(AnchorTokenType::Class.to_string(), "CLASS");
    }

    #[test]
    fn test_anchor_token_type_from_str() {
        assert_eq!("FUNCTION".parse::<AnchorTokenType>().unwrap(), AnchorTokenType::Function);
        assert_eq!("method".parse::<AnchorTokenType>().unwrap(), AnchorTokenType::Method);
        assert!("INVALID".parse::<AnchorTokenType>().is_err());
    }

    #[test]
    fn test_anchor_version_display() {
        let version = AnchorVersion::new(1, 2, 3);
        assert_eq!(version.to_string(), "v1.2.3");
    }

    #[test]
    fn test_anchor_version_from_str() {
        let version: AnchorVersion = "v1.2.3".parse().unwrap();
        assert_eq!(version, AnchorVersion::new(1, 2, 3));

        let version: AnchorVersion = "2.0.1".parse().unwrap();
        assert_eq!(version, AnchorVersion::new(2, 0, 1));

        assert!("invalid".parse::<AnchorVersion>().is_err());
    }

    #[test]
    fn test_anchor_version_increment() {
        let mut version = AnchorVersion::new(1, 0, 0);
        
        version.increment_patch();
        assert_eq!(version, AnchorVersion::new(1, 0, 1));

        version.increment_minor();
        assert_eq!(version, AnchorVersion::new(1, 1, 0));

        version.increment_major();
        assert_eq!(version, AnchorVersion::new(2, 0, 0));
    }

    #[test]
    fn test_anchor_token_creation() {
        let token = AnchorToken::new(
            AnchorTokenType::Method,
            "getUserById".to_string(),
            AnchorVersion::new(1, 0, 0),
            10,
            Some(20),
        );

        assert_eq!(token.opening_token(), "//@@METHOD:getUserById:v1.0.0@@");
        assert_eq!(token.closing_token(), "//@@END:getUserById@@");
        assert_eq!(token.identifier(), "METHOD:getUserById");
    }

    #[test]
    fn test_parse_token_from_line() {
        let parser = AnchorTokenParser::new_typescript().unwrap();
        
        let token = parser.parse_token_from_line("//@@METHOD:getUserById:v1.0.0@@", 10).unwrap();
        assert!(token.is_some());
        
        let token = token.unwrap();
        assert_eq!(token.token_type, AnchorTokenType::Method);
        assert_eq!(token.name, "getUserById");
        assert_eq!(token.version, AnchorVersion::new(1, 0, 0));
        assert_eq!(token.start_line, 10);

        // Test invalid format
        assert!(parser.parse_token_from_line("//@@INVALID@@", 1).is_err());
        
        // Test end token (should be None)
        let end_token = parser.parse_token_from_line("//@@END:getUserById@@", 20).unwrap();
        assert!(end_token.is_none());
    }
}