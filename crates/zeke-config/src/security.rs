use serde::{Deserialize, Serialize, Deserializer, Serializer};
use schemars::JsonSchema;
use std::fmt;

/// A secure string type that masks its value in debug output and logs
#[derive(Clone, PartialEq, Eq)]
pub struct SecretString(String);

impl JsonSchema for SecretString {
    fn schema_name() -> String {
        "SecretString".to_owned()
    }
    
    fn json_schema(gen: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        String::json_schema(gen)
    }
}

impl SecretString {
    /// Create a new SecretString
    pub fn new(value: String) -> Self {
        Self(value)
    }
    
    /// Get the secret value (use with caution)
    pub fn expose(&self) -> &str {
        &self.0
    }
    
    /// Convert to owned String (use with caution)  
    pub fn expose_owned(self) -> String {
        self.0
    }
    
    /// Check if the secret is empty
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    
    /// Get the length of the secret
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[REDACTED]")
    }
}

impl fmt::Display for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[REDACTED]")
    }
}

impl From<String> for SecretString {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for SecretString {
    fn from(value: &str) -> Self {
        Self::new(value.to_string())
    }
}

impl<'de> Deserialize<'de> for SecretString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Ok(SecretString::new(value))
    }
}

impl Serialize for SecretString {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // When serializing, we expose the value for configuration purposes
        // In production, this should be carefully controlled
        self.0.serialize(serializer)
    }
}

/// Trait for types that contain sensitive values
pub trait SensitiveValue {
    /// Mask sensitive fields for logging/debugging
    fn mask_sensitive(&self) -> String;
    
    /// Check if this value contains any sensitive data
    fn is_sensitive(&self) -> bool;
}

impl SensitiveValue for SecretString {
    fn mask_sensitive(&self) -> String {
        "[REDACTED]".to_string()
    }
    
    fn is_sensitive(&self) -> bool {
        true
    }
}

impl<T: SensitiveValue> SensitiveValue for Option<T> {
    fn mask_sensitive(&self) -> String {
        match self {
            Some(value) => value.mask_sensitive(),
            None => "None".to_string(),
        }
    }
    
    fn is_sensitive(&self) -> bool {
        self.as_ref().map_or(false, |v| v.is_sensitive())
    }
}

/// Helper function to redact sensitive configuration values for logging
pub fn redact_sensitive_config<T: Serialize>(config: &T) -> serde_json::Value {
    let mut value = serde_json::to_value(config).unwrap_or(serde_json::Value::Null);
    redact_value(&mut value);
    value
}

/// Recursively redact sensitive values in JSON
fn redact_value(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, val) in map.iter_mut() {
                if is_sensitive_field_name(key) {
                    *val = serde_json::Value::String("[REDACTED]".to_string());
                } else {
                    redact_value(val);
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for val in arr.iter_mut() {
                redact_value(val);
            }
        }
        _ => {}
    }
}

/// Check if a field name indicates sensitive data
fn is_sensitive_field_name(name: &str) -> bool {
    let sensitive_patterns = [
        "password", "secret", "key", "token", "credential",
        "auth", "jwt", "api_key", "private", "sensitive"
    ];
    
    let name_lower = name.to_lowercase();
    sensitive_patterns.iter().any(|&pattern| name_lower.contains(pattern))
}

/// Secure configuration loading with environment variable support
pub struct SecureConfigLoader;

impl SecureConfigLoader {
    /// Load sensitive value from environment variable or use default
    pub fn load_secret_from_env(env_var: &str, default: Option<&str>) -> SecretString {
        match std::env::var(env_var) {
            Ok(value) => SecretString::new(value),
            Err(_) => {
                if let Some(default_val) = default {
                    SecretString::new(default_val.to_string())
                } else {
                    SecretString::new(String::new())
                }
            }
        }
    }
    
    /// Validate that required secrets are not empty
    pub fn validate_secrets(secrets: &[(&str, &SecretString)]) -> Result<(), String> {
        for (name, secret) in secrets {
            if secret.is_empty() {
                return Err(format!("Required secret '{}' is empty", name));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    
    #[test]
    fn test_secret_string_debug() {
        let secret = SecretString::new("super_secret".to_string());
        let debug_output = format!("{:?}", secret);
        assert_eq!(debug_output, "[REDACTED]");
        assert!(!debug_output.contains("super_secret"));
    }
    
    #[test]
    fn test_secret_string_display() {
        let secret = SecretString::new("super_secret".to_string());
        let display_output = format!("{}", secret);
        assert_eq!(display_output, "[REDACTED]");
        assert!(!display_output.contains("super_secret"));
    }
    
    #[test]
    fn test_secret_string_expose() {
        let secret = SecretString::new("super_secret".to_string());
        assert_eq!(secret.expose(), "super_secret");
    }
    
    #[test]
    fn test_secret_string_serde() {
        let secret = SecretString::new("test_secret".to_string());
        
        // Serialize
        let serialized = serde_json::to_string(&secret).unwrap();
        assert_eq!(serialized, r#""test_secret""#);
        
        // Deserialize
        let deserialized: SecretString = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized.expose(), "test_secret");
    }
    
    #[test]
    fn test_sensitive_field_detection() {
        assert!(is_sensitive_field_name("password"));
        assert!(is_sensitive_field_name("database_password"));
        assert!(is_sensitive_field_name("SECRET_KEY"));
        assert!(is_sensitive_field_name("jwt_token"));
        assert!(!is_sensitive_field_name("username"));
        assert!(!is_sensitive_field_name("host"));
    }
    
    #[test]
    fn test_config_redaction() {
        let config = json!({
            "database": {
                "host": "localhost",
                "password": "secret123",
                "username": "admin"
            },
            "api_key": "super_secret_key",
            "debug": true
        });
        
        let mut config_copy = config.clone();
        redact_value(&mut config_copy);
        
        assert_eq!(config_copy["database"]["host"], "localhost");
        assert_eq!(config_copy["database"]["username"], "admin");
        assert_eq!(config_copy["database"]["password"], "[REDACTED]");
        assert_eq!(config_copy["api_key"], "[REDACTED]");
        assert_eq!(config_copy["debug"], true);
    }
    
    #[test]
    fn test_secure_config_loader() {
        // Test with environment variable
        std::env::set_var("TEST_SECRET", "env_value");
        let secret = SecureConfigLoader::load_secret_from_env("TEST_SECRET", Some("default"));
        assert_eq!(secret.expose(), "env_value");
        
        // Test with default when env var doesn't exist
        let secret2 = SecureConfigLoader::load_secret_from_env("NONEXISTENT_VAR", Some("default_value"));
        assert_eq!(secret2.expose(), "default_value");
        
        // Test validation
        let secret1 = SecretString::new("value1".to_string());
        let secret2 = SecretString::new("".to_string());
        let secrets = vec![
            ("secret1", &secret1),
            ("secret2", &secret2),
        ];
        
        let result = SecureConfigLoader::validate_secrets(&secrets);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("secret2"));
    }
}