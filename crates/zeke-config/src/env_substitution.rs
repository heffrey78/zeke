use regex::Regex;
use std::collections::HashMap;
use std::env;
use crate::error::ConfigError;

/// Environment variable substitution processor
#[derive(Debug)]
pub struct EnvSubstitution {
    /// Cache of compiled regex patterns for performance
    var_pattern: Regex,
    var_with_default_pattern: Regex,
    /// Custom environment variables (for testing or overrides)
    custom_env: HashMap<String, String>,
}

impl EnvSubstitution {
    /// Create a new environment substitution processor
    pub fn new() -> Result<Self, ConfigError> {
        let var_pattern = Regex::new(r"\$\{([A-Z_][A-Z0-9_]*)\}")
            .map_err(|e| ConfigError::EnvSubstitution(format!("Failed to compile regex: {}", e)))?;
            
        let var_with_default_pattern = Regex::new(r"\$\{([A-Z_][A-Z0-9_]*):-(.*?)\}")
            .map_err(|e| ConfigError::EnvSubstitution(format!("Failed to compile regex: {}", e)))?;
        
        Ok(Self {
            var_pattern,
            var_with_default_pattern,
            custom_env: HashMap::new(),
        })
    }
    
    /// Add custom environment variables (useful for testing)
    pub fn with_custom_env(mut self, env_vars: HashMap<String, String>) -> Self {
        self.custom_env = env_vars;
        self
    }
    
    /// Add a single custom environment variable
    pub fn add_custom_var(&mut self, key: String, value: String) {
        self.custom_env.insert(key, value);
    }
    
    /// Process environment variable substitution in a string
    pub fn substitute(&self, input: &str) -> Result<String, ConfigError> {
        let mut result = input.to_string();
        
        // First, handle variables with defaults: ${VAR:-default}
        result = self.var_with_default_pattern.replace_all(&result, |caps: &regex::Captures| {
            let var_name = &caps[1];
            let default_value = &caps[2];
            
            self.get_env_var(var_name).unwrap_or_else(|| default_value.to_string())
        }).to_string();
        
        // Then handle simple variables: ${VAR}
        let mut missing_vars = Vec::new();
        
        result = self.var_pattern.replace_all(&result, |caps: &regex::Captures| {
            let var_name = &caps[1];
            
            match self.get_env_var(var_name) {
                Some(value) => value,
                None => {
                    missing_vars.push(var_name.to_string());
                    caps[0].to_string() // Keep the original placeholder
                }
            }
        }).to_string();
        
        if !missing_vars.is_empty() {
            return Err(ConfigError::EnvSubstitution(format!(
                "Missing required environment variables: {}",
                missing_vars.join(", ")
            )));
        }
        
        Ok(result)
    }
    
    /// Process substitution on configuration content
    pub fn process_config_content(&self, content: &str, file_path: &str) -> Result<String, ConfigError> {
        self.substitute(content).map_err(|e| match e {
            ConfigError::EnvSubstitution(msg) => ConfigError::EnvSubstitution(
                format!("In file {}: {}", file_path, msg)
            ),
            other => other,
        })
    }
    
    /// Validate that all required environment variables are available
    pub fn validate_required_vars(&self, content: &str) -> Result<Vec<String>, ConfigError> {
        let mut required_vars = Vec::new();
        let mut available_vars = Vec::new();
        
        // Find all variable references
        for caps in self.var_pattern.captures_iter(content) {
            let var_name = &caps[1];
            if self.get_env_var(var_name).is_some() {
                available_vars.push(var_name.to_string());
            } else {
                required_vars.push(var_name.to_string());
            }
        }
        
        // Variables with defaults are not required
        for caps in self.var_with_default_pattern.captures_iter(content) {
            let var_name = &caps[1];
            if self.get_env_var(var_name).is_some() {
                available_vars.push(var_name.to_string());
            }
        }
        
        if !required_vars.is_empty() {
            return Err(ConfigError::EnvSubstitution(format!(
                "Missing required environment variables: {}",
                required_vars.join(", ")
            )));
        }
        
        Ok(available_vars)
    }
    
    /// Get all environment variables referenced in content
    pub fn find_all_vars(&self, content: &str) -> Vec<EnvVarReference> {
        let mut vars = Vec::new();
        
        // Simple variables
        for caps in self.var_pattern.captures_iter(content) {
            let var_name = &caps[1];
            vars.push(EnvVarReference {
                name: var_name.to_string(),
                has_default: false,
                default_value: None,
                is_available: self.get_env_var(var_name).is_some(),
                current_value: self.get_env_var(var_name),
            });
        }
        
        // Variables with defaults
        for caps in self.var_with_default_pattern.captures_iter(content) {
            let var_name = &caps[1];
            let default_value = &caps[2];
            
            vars.push(EnvVarReference {
                name: var_name.to_string(),
                has_default: true,
                default_value: Some(default_value.to_string()),
                is_available: self.get_env_var(var_name).is_some(),
                current_value: self.get_env_var(var_name),
            });
        }
        
        // Remove duplicates
        vars.sort_by(|a, b| a.name.cmp(&b.name));
        vars.dedup_by(|a, b| a.name == b.name);
        
        vars
    }
    
    /// Get environment variable value (custom vars take precedence)
    fn get_env_var(&self, name: &str) -> Option<String> {
        self.custom_env.get(name).cloned()
            .or_else(|| env::var(name).ok())
    }
}

impl Default for EnvSubstitution {
    fn default() -> Self {
        Self::new().expect("Failed to create default EnvSubstitution")
    }
}

/// Information about an environment variable reference
#[derive(Debug, Clone, PartialEq)]
pub struct EnvVarReference {
    pub name: String,
    pub has_default: bool,
    pub default_value: Option<String>,
    pub is_available: bool,
    pub current_value: Option<String>,
}

impl EnvVarReference {
    /// Get the effective value (current value or default)
    pub fn effective_value(&self) -> Option<String> {
        self.current_value.clone()
            .or_else(|| self.default_value.clone())
    }
    
    /// Check if this variable is required (no default and not available)
    pub fn is_required(&self) -> bool {
        !self.has_default && !self.is_available
    }
}

/// Batch process multiple configuration strings
pub fn batch_substitute(
    inputs: &[(String, String)], // (content, file_path) pairs
    env_processor: &EnvSubstitution
) -> Result<Vec<String>, Vec<ConfigError>> {
    let mut results = Vec::new();
    let mut errors = Vec::new();
    
    for (content, file_path) in inputs {
        match env_processor.process_config_content(content, file_path) {
            Ok(processed) => results.push(processed),
            Err(err) => errors.push(err),
        }
    }
    
    if errors.is_empty() {
        Ok(results)
    } else {
        Err(errors)
    }
}

/// Create substitution processor with common environment patterns
pub fn create_standard_processor() -> Result<EnvSubstitution, ConfigError> {
    let mut processor = EnvSubstitution::new()?;
    
    // Add some common defaults for development
    let mut dev_vars = HashMap::new();
    dev_vars.insert("RUST_LOG".to_string(), "info".to_string());
    dev_vars.insert("APP_ENV".to_string(), "development".to_string());
    
    // Only add development defaults if not in production
    if env::var("APP_ENV").unwrap_or_default() != "production" {
        processor = processor.with_custom_env(dev_vars);
    }
    
    Ok(processor)
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_simple_substitution() {
        let mut processor = EnvSubstitution::new().unwrap();
        processor.add_custom_var("TEST_VAR".to_string(), "test_value".to_string());
        
        let input = "host: ${TEST_VAR}";
        let result = processor.substitute(input).unwrap();
        assert_eq!(result, "host: test_value");
    }
    
    #[test]
    fn test_substitution_with_default() {
        let processor = EnvSubstitution::new().unwrap();
        
        let input = "host: ${MISSING_VAR:-localhost}";
        let result = processor.substitute(input).unwrap();
        assert_eq!(result, "host: localhost");
    }
    
    #[test]
    fn test_substitution_with_default_override() {
        let mut processor = EnvSubstitution::new().unwrap();
        processor.add_custom_var("PRESENT_VAR".to_string(), "custom_value".to_string());
        
        let input = "host: ${PRESENT_VAR:-localhost}";
        let result = processor.substitute(input).unwrap();
        assert_eq!(result, "host: custom_value");
    }
    
    #[test]
    fn test_missing_required_variable() {
        let processor = EnvSubstitution::new().unwrap();
        
        let input = "host: ${MISSING_REQUIRED_VAR}";
        let result = processor.substitute(input);
        assert!(result.is_err());
        
        if let Err(ConfigError::EnvSubstitution(msg)) = result {
            assert!(msg.contains("MISSING_REQUIRED_VAR"));
        }
    }
    
    #[test]
    fn test_multiple_substitutions() {
        let mut processor = EnvSubstitution::new().unwrap();
        processor.add_custom_var("DB_HOST".to_string(), "db.example.com".to_string());
        processor.add_custom_var("DB_PORT".to_string(), "5432".to_string());
        
        let input = r#"
            host: ${DB_HOST}
            port: ${DB_PORT}
            database: ${DB_NAME:-myapp}
        "#;
        
        let result = processor.substitute(input).unwrap();
        assert!(result.contains("host: db.example.com"));
        assert!(result.contains("port: 5432"));
        assert!(result.contains("database: myapp"));
    }
    
    #[test]
    fn test_find_all_vars() {
        let processor = EnvSubstitution::new().unwrap();
        
        let input = r#"
            host: ${DB_HOST}
            port: ${DB_PORT:-5432}
            password: ${DB_PASSWORD}
        "#;
        
        let vars = processor.find_all_vars(input);
        assert_eq!(vars.len(), 3);
        
        let db_host = vars.iter().find(|v| v.name == "DB_HOST").unwrap();
        assert!(!db_host.has_default);
        
        let db_port = vars.iter().find(|v| v.name == "DB_PORT").unwrap();
        assert!(db_port.has_default);
        assert_eq!(db_port.default_value.as_ref().unwrap(), "5432");
    }
    
    #[test]
    fn test_validation() {
        let mut processor = EnvSubstitution::new().unwrap();
        processor.add_custom_var("AVAILABLE_VAR".to_string(), "value".to_string());
        
        let input = r#"
            available: ${AVAILABLE_VAR}
            missing: ${MISSING_VAR}
            with_default: ${ANOTHER_MISSING:-default}
        "#;
        
        let result = processor.validate_required_vars(input);
        assert!(result.is_err());
        
        if let Err(ConfigError::EnvSubstitution(msg)) = result {
            assert!(msg.contains("MISSING_VAR"));
            assert!(!msg.contains("ANOTHER_MISSING")); // Has default, so not required
        }
    }
    
    #[test]
    fn test_complex_patterns() {
        let mut processor = EnvSubstitution::new().unwrap();
        processor.add_custom_var("API_KEY".to_string(), "secret123".to_string());
        
        let input = r#"
            # Complex configuration
            api_url: "https://api.example.com"
            api_key: "${API_KEY}"
            timeout: ${API_TIMEOUT:-30}
            debug: ${DEBUG_MODE:-false}
        "#;
        
        let result = processor.substitute(input).unwrap();
        assert!(result.contains(r#"api_key: "secret123""#));
        assert!(result.contains("timeout: 30"));
        assert!(result.contains("debug: false"));
    }
    
    #[test]
    fn test_batch_processing() {
        let mut processor = EnvSubstitution::new().unwrap();
        processor.add_custom_var("SHARED_VAR".to_string(), "shared_value".to_string());
        
        let inputs = vec![
            ("host: ${SHARED_VAR}".to_string(), "config1.toml".to_string()),
            ("port: ${SHARED_VAR}".to_string(), "config2.toml".to_string()),
            ("invalid: ${MISSING_VAR}".to_string(), "config3.toml".to_string()),
        ];
        
        let result = batch_substitute(&inputs, &processor);
        assert!(result.is_err());
        
        if let Err(errors) = result {
            assert_eq!(errors.len(), 1); // Only one file should fail
        }
    }
    
    #[test]
    fn test_edge_cases() {
        let processor = EnvSubstitution::new().unwrap();
        
        // Empty string
        assert_eq!(processor.substitute("").unwrap(), "");
        
        // No substitutions
        let no_vars = "simple: value";
        assert_eq!(processor.substitute(no_vars).unwrap(), no_vars);
        
        // Malformed patterns (should be left unchanged)
        let malformed = "bad: ${INCOMPLETE";
        assert_eq!(processor.substitute(malformed).unwrap(), malformed);
        
        // Empty variable name
        let empty_var = "bad: ${}";
        assert_eq!(processor.substitute(empty_var).unwrap(), empty_var);
    }
}