use serde::de::DeserializeOwned;
use std::path::Path;
use crate::error::FormatError;

/// Trait for configuration format parsers
pub trait ConfigFormat {
    /// Parse configuration from string content
    fn parse_from_str<T: DeserializeOwned>(&self, content: &str, path: &str) -> Result<T, FormatError>;
    
    /// Parse configuration from file
    fn parse_from_file<T: DeserializeOwned>(&self, path: &Path) -> Result<T, FormatError>;
    
    /// Get the file extensions this format supports
    fn supported_extensions(&self) -> &[&str];
    
    /// Get the format name
    fn format_name(&self) -> &str;
}

/// TOML format parser
#[derive(Debug, Clone)]
pub struct TomlFormat;

impl ConfigFormat for TomlFormat {
    fn parse_from_str<T: DeserializeOwned>(&self, content: &str, path: &str) -> Result<T, FormatError> {
        toml::from_str(content).map_err(|e| FormatError::TomlParse { 
            path: path.to_string(), 
            source: e 
        })
    }
    
    fn parse_from_file<T: DeserializeOwned>(&self, path: &Path) -> Result<T, FormatError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| FormatError::FileRead { 
                path: path.display().to_string(), 
                source: e 
            })?;
        self.parse_from_str(&content, &path.display().to_string())
    }
    
    fn supported_extensions(&self) -> &[&str] {
        &["toml"]
    }
    
    fn format_name(&self) -> &str {
        "TOML"
    }
}

/// YAML format parser
#[derive(Debug, Clone)]
pub struct YamlFormat;

impl ConfigFormat for YamlFormat {
    fn parse_from_str<T: DeserializeOwned>(&self, content: &str, path: &str) -> Result<T, FormatError> {
        serde_yaml::from_str(content).map_err(|e| FormatError::YamlParse { 
            path: path.to_string(), 
            source: e 
        })
    }
    
    fn parse_from_file<T: DeserializeOwned>(&self, path: &Path) -> Result<T, FormatError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| FormatError::FileRead { 
                path: path.display().to_string(), 
                source: e 
            })?;
        self.parse_from_str(&content, &path.display().to_string())
    }
    
    fn supported_extensions(&self) -> &[&str] {
        &["yaml", "yml"]
    }
    
    fn format_name(&self) -> &str {
        "YAML"
    }
}

/// Configuration format enum to avoid dyn trait issues
#[derive(Debug, Clone)]
pub enum ConfigFormatParser {
    Toml(TomlFormat),
    Yaml(YamlFormat),
}

impl ConfigFormatParser {
    pub fn parse_from_str<T: DeserializeOwned>(&self, content: &str, path: &str) -> Result<T, FormatError> {
        match self {
            ConfigFormatParser::Toml(parser) => parser.parse_from_str(content, path),
            ConfigFormatParser::Yaml(parser) => parser.parse_from_str(content, path),
        }
    }
    
    pub fn parse_from_file<T: DeserializeOwned>(&self, path: &Path) -> Result<T, FormatError> {
        match self {
            ConfigFormatParser::Toml(parser) => parser.parse_from_file(path),
            ConfigFormatParser::Yaml(parser) => parser.parse_from_file(path),
        }
    }
    
    pub fn format_name(&self) -> &str {
        match self {
            ConfigFormatParser::Toml(parser) => parser.format_name(),
            ConfigFormatParser::Yaml(parser) => parser.format_name(),
        }
    }
}

/// Get appropriate format parser based on file extension
pub fn get_format_parser(path: &Path) -> Result<ConfigFormatParser, FormatError> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("toml") => Ok(ConfigFormatParser::Toml(TomlFormat)),
        Some("yaml") | Some("yml") => Ok(ConfigFormatParser::Yaml(YamlFormat)),
        _ => Err(FormatError::UnsupportedFormat { 
            path: path.display().to_string() 
        }),
    }
}

/// Get all supported format parsers
pub fn get_all_parsers() -> Vec<ConfigFormatParser> {
    vec![
        ConfigFormatParser::Toml(TomlFormat),
        ConfigFormatParser::Yaml(YamlFormat),
    ]
}

/// Check if a file extension is supported
pub fn is_supported_format(extension: &str) -> bool {
    matches!(extension.to_lowercase().as_str(), "toml" | "yaml" | "yml")
}

/// Auto-detect format from file content (fallback when extension is ambiguous)
pub fn detect_format_from_content(content: &str) -> Result<ConfigFormatParser, FormatError> {
    // Try YAML first (more permissive)
    if content.trim_start().starts_with("---") || content.contains(": ") {
        return Ok(ConfigFormatParser::Yaml(YamlFormat));
    }
    
    // Try TOML patterns
    if content.contains(" = ") || content.contains("[") {
        return Ok(ConfigFormatParser::Toml(TomlFormat));
    }
    
    // Default to YAML as it's more flexible
    Ok(ConfigFormatParser::Yaml(YamlFormat))
}

/// Configuration format utilities
pub struct FormatUtils;

impl FormatUtils {
    /// Convert configuration between formats
    pub fn convert_format<T>(
        input: &str, 
        from_format: &ConfigFormatParser,
        to_format: &ConfigFormatParser,
        source_path: &str
    ) -> Result<String, FormatError> 
    where 
        T: DeserializeOwned + serde::Serialize
    {
        // Parse with source format
        let config: T = from_format.parse_from_str(input, source_path)?;
        
        // Serialize with target format - simplified error handling
        match to_format.format_name() {
            "TOML" => {
                toml::to_string_pretty(&config)
                    .map_err(|_| FormatError::UnsupportedFormat {
                        path: format!("TOML serialization failed for {}", source_path),
                    })
            },
            "YAML" => {
                serde_yaml::to_string(&config)
                    .map_err(|e| FormatError::YamlParse {
                        path: source_path.to_string(),
                        source: e,
                    })
            },
            _ => Err(FormatError::UnsupportedFormat {
                path: format!("target format: {}", to_format.format_name())
            })
        }
    }
    
    /// Validate that file content matches expected format
    pub fn validate_format_consistency(path: &Path, content: &str) -> Result<(), FormatError> {
        let expected_parser = get_format_parser(path)?;
        let detected_parser = detect_format_from_content(content)?;
        
        // Allow format mismatch for now, but could be stricter
        if expected_parser.format_name() != detected_parser.format_name() {
            eprintln!(
                "Warning: File {} has extension suggesting {} but content appears to be {}",
                path.display(),
                expected_parser.format_name(),
                detected_parser.format_name()
            );
        }
        
        Ok(())
    }
    
    /// Get recommended file extension for format
    pub fn get_recommended_extension(format: &ConfigFormatParser) -> &str {
        match format.format_name() {
            "TOML" => "toml",
            "YAML" => "yaml",
            _ => "conf",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use tempfile::NamedTempFile;
    
    #[derive(Debug, Deserialize, Serialize, PartialEq)]
    struct TestConfig {
        name: String,
        port: u16,
        debug: bool,
    }
    
    #[test]
    fn test_toml_format() {
        let toml_content = r#"
            name = "test"
            port = 8080
            debug = true
        "#;
        
        let parser = TomlFormat;
        let config: TestConfig = parser.parse_from_str(toml_content, "test.toml").unwrap();
        
        assert_eq!(config.name, "test");
        assert_eq!(config.port, 8080);
        assert_eq!(config.debug, true);
    }
    
    #[test]
    fn test_yaml_format() {
        let yaml_content = r#"
            name: test
            port: 8080
            debug: true
        "#;
        
        let parser = YamlFormat;
        let config: TestConfig = parser.parse_from_str(yaml_content, "test.yaml").unwrap();
        
        assert_eq!(config.name, "test");
        assert_eq!(config.port, 8080);
        assert_eq!(config.debug, true);
    }
    
    #[test]
    fn test_file_parsing() {
        let test_config = TestConfig {
            name: "file_test".to_string(),
            port: 9090,
            debug: false,
        };
        
        // Test TOML file
        let toml_content = toml::to_string_pretty(&test_config).unwrap();
        let toml_file = NamedTempFile::new().unwrap();
        let toml_path = toml_file.path().with_extension("toml");
        std::fs::write(&toml_path, toml_content).unwrap();
        
        let parser = get_format_parser(&toml_path).unwrap();
        let loaded_config: TestConfig = parser.parse_from_file(&toml_path).unwrap();
        assert_eq!(loaded_config, test_config);
        
        // Test YAML file  
        let yaml_content = serde_yaml::to_string(&test_config).unwrap();
        let yaml_file = NamedTempFile::new().unwrap();
        let yaml_path = yaml_file.path().with_extension("yaml");
        std::fs::write(&yaml_path, yaml_content).unwrap();
        
        let parser = get_format_parser(&yaml_path).unwrap();
        let loaded_config: TestConfig = parser.parse_from_file(&yaml_path).unwrap();
        assert_eq!(loaded_config, test_config);
    }
    
    #[test]
    fn test_unsupported_format() {
        let path = Path::new("config.json");
        let result = get_format_parser(path);
        assert!(result.is_err());
        
        if let Err(FormatError::UnsupportedFormat { path }) = result {
            assert!(path.contains("config.json"));
        } else {
            panic!("Expected UnsupportedFormat error");
        }
    }
    
    #[test]
    fn test_format_detection() {
        let toml_content = "name = \"test\"\nport = 8080";
        let parser = detect_format_from_content(toml_content).unwrap();
        assert_eq!(parser.format_name(), "TOML");
        
        let yaml_content = "name: test\nport: 8080";
        let parser = detect_format_from_content(yaml_content).unwrap();
        assert_eq!(parser.format_name(), "YAML");
        
        let yaml_with_separator = "---\nname: test";
        let parser = detect_format_from_content(yaml_with_separator).unwrap();
        assert_eq!(parser.format_name(), "YAML");
    }
    
    #[test]
    fn test_format_conversion() {
        let toml_content = r#"
            name = "convert_test"
            port = 3000
            debug = false
        "#;
        
        let from_format = ConfigFormatParser::Toml(TomlFormat);
        let to_format = ConfigFormatParser::Yaml(YamlFormat);
        
        let yaml_result = FormatUtils::convert_format::<TestConfig>(
            toml_content,
            &from_format,
            &to_format,
            "test.toml"
        ).unwrap();
        
        // Verify the conversion worked by parsing the result
        let config: TestConfig = to_format.parse_from_str(&yaml_result, "converted.yaml").unwrap();
        assert_eq!(config.name, "convert_test");
        assert_eq!(config.port, 3000);
        assert_eq!(config.debug, false);
    }
    
    #[test]
    fn test_supported_extensions() {
        assert!(is_supported_format("toml"));
        assert!(is_supported_format("yaml"));
        assert!(is_supported_format("yml"));
        assert!(!is_supported_format("json"));
        assert!(!is_supported_format("xml"));
    }
}