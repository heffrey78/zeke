use thiserror::Error;

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("Missing required field '{field}' in {file}:{line}")]
    MissingRequired { field: String, file: String, line: u32 },
    
    #[error("Invalid value '{value}' for '{field}'. Expected: {expected}")]
    InvalidValue { field: String, value: String, expected: String },
    
    #[error("Format error: {0}")]
    Format(#[from] FormatError),
    
    #[error("Validation error: {0}")]
    Validation(#[from] ValidationError),
    
    #[error("Environment substitution error: {0}")]
    EnvSubstitution(String),
    
    #[error("File system error: {0}")]
    FileSystem(#[from] std::io::Error),
    
    #[error("Configuration merge error: {0}")]
    Merge(String),
    
    #[error("Hot-reload error: {0}")]
    HotReload(String),
}

#[derive(Error, Debug)]
pub enum FormatError {
    #[error("Failed to read file {path}: {source}")]
    FileRead { path: String, source: std::io::Error },
    
    #[error("Failed to parse TOML in {path}: {source}")]
    TomlParse { path: String, source: toml::de::Error },
    
    #[error("Failed to parse YAML in {path}: {source}")]  
    YamlParse { path: String, source: serde_yaml::Error },
    
    #[error("Unsupported file format for {path}. Supported: .toml, .yaml, .yml")]
    UnsupportedFormat { path: String },
}

#[derive(Error, Debug)]
pub enum ValidationError {
    #[error("Schema compilation failed: {0}")]
    SchemaCompilation(String),
    
    #[error("Configuration validation failed in {file}")]
    ValidationFailed { 
        file: String,
        errors: Vec<ValidationErrorDetail>
    },
    
    #[error("JSON conversion failed: {0}")]
    JsonConversion(#[from] serde_json::Error),
}

impl From<serde_json::Error> for ConfigError {
    fn from(err: serde_json::Error) -> Self {
        ConfigError::Validation(ValidationError::JsonConversion(err))
    }
}

#[derive(Debug, Clone)]
pub struct ValidationErrorDetail {
    pub path: String,
    pub message: String,
    pub suggested_fix: Option<String>,
}