use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Correlation ID for tracking requests across service boundaries
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CorrelationId(Uuid);

impl CorrelationId {
    /// Generate a new correlation ID
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
    
    /// Create from existing UUID string
    pub fn from_string(id: &str) -> Result<Self, uuid::Error> {
        Ok(Self(Uuid::parse_str(id)?))
    }
    
    /// Get the UUID string representation
    pub fn as_string(&self) -> String {
        self.0.to_string()
    }
    
    /// Get the inner UUID
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for CorrelationId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for CorrelationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<Uuid> for CorrelationId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<CorrelationId> for Uuid {
    fn from(id: CorrelationId) -> Self {
        id.0
    }
}

/// Thread-local storage for correlation ID
use std::cell::RefCell;

thread_local! {
    static CORRELATION_ID: RefCell<Option<CorrelationId>> = RefCell::new(None);
}

/// Correlation ID context manager
pub struct CorrelationContext;

impl CorrelationContext {
    /// Set the correlation ID for the current thread
    pub fn set(id: CorrelationId) {
        CORRELATION_ID.with(|cell| {
            *cell.borrow_mut() = Some(id);
        });
    }
    
    /// Get the current correlation ID, generating one if none exists
    pub fn get_or_generate() -> CorrelationId {
        CORRELATION_ID.with(|cell| {
            let mut id_ref = cell.borrow_mut();
            match &*id_ref {
                Some(id) => id.clone(),
                None => {
                    let new_id = CorrelationId::new();
                    *id_ref = Some(new_id.clone());
                    new_id
                }
            }
        })
    }
    
    /// Get the current correlation ID if one exists
    pub fn get() -> Option<CorrelationId> {
        CORRELATION_ID.with(|cell| cell.borrow().clone())
    }
    
    /// Get the current correlation ID - alias for get()
    pub fn current() -> Option<CorrelationId> {
        Self::get()
    }
    
    /// Clear the correlation ID for the current thread
    pub fn clear() {
        CORRELATION_ID.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }
    
    /// Execute a closure with a specific correlation ID
    pub fn with_id<F, R>(id: CorrelationId, f: F) -> R
    where
        F: FnOnce() -> R,
    {
        let previous = Self::get();
        Self::set(id);
        let result = f();
        match previous {
            Some(prev_id) => Self::set(prev_id),
            None => Self::clear(),
        }
        result
    }
}

/// Structured log event
#[derive(Debug, Serialize, Deserialize)]
pub struct LogEvent {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub level: String,
    pub message: String,
    pub correlation_id: Option<CorrelationId>,
    pub module: Option<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub target: String,
    #[serde(flatten)]
    pub fields: serde_json::Map<String, serde_json::Value>,
}

impl LogEvent {
    /// Create a new log event with correlation ID
    pub fn new(
        level: &str,
        message: String,
        target: String,
        module: Option<String>,
        file: Option<String>,
        line: Option<u32>,
    ) -> Self {
        Self {
            timestamp: chrono::Utc::now(),
            level: level.to_string(),
            message,
            correlation_id: CorrelationContext::get(),
            module,
            file,
            line,
            target,
            fields: serde_json::Map::new(),
        }
    }
    
    /// Add a field to the log event
    pub fn with_field<V: serde::Serialize>(mut self, key: &str, value: V) -> Self {
        if let Ok(json_value) = serde_json::to_value(value) {
            self.fields.insert(key.to_string(), json_value);
        }
        self
    }
    
    /// Serialize to JSON string
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
    
    /// Serialize to pretty JSON string
    pub fn to_pretty_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_correlation_id_generation() {
        let id1 = CorrelationId::new();
        let id2 = CorrelationId::new();
        assert_ne!(id1, id2);
        assert!(!id1.as_string().is_empty());
    }

    #[test]
    fn test_correlation_id_from_string() {
        let uuid_str = "550e8400-e29b-41d4-a716-446655440000";
        let id = CorrelationId::from_string(uuid_str).unwrap();
        assert_eq!(id.as_string(), uuid_str);
    }

    #[test]
    fn test_correlation_context() {
        CorrelationContext::clear();
        
        // Test get_or_generate creates new ID
        let id1 = CorrelationContext::get_or_generate();
        let id2 = CorrelationContext::get_or_generate();
        assert_eq!(id1, id2); // Same ID returned
        
        // Test set and get
        let new_id = CorrelationId::new();
        CorrelationContext::set(new_id.clone());
        assert_eq!(CorrelationContext::get(), Some(new_id));
        
        // Test clear
        CorrelationContext::clear();
        assert_eq!(CorrelationContext::get(), None);
    }

    #[test]
    fn test_correlation_context_with_id() {
        CorrelationContext::clear();
        
        let test_id = CorrelationId::new();
        let result = CorrelationContext::with_id(test_id.clone(), || {
            assert_eq!(CorrelationContext::get(), Some(test_id.clone()));
            "test_result"
        });
        
        assert_eq!(result, "test_result");
        assert_eq!(CorrelationContext::get(), None); // Context restored
    }

    #[test]
    fn test_log_event_creation() {
        let event = LogEvent::new(
            "INFO",
            "Test message".to_string(),
            "test_target".to_string(),
            Some("test_module".to_string()),
            Some("test.rs".to_string()),
            Some(42),
        );
        
        assert_eq!(event.level, "INFO");
        assert_eq!(event.message, "Test message");
        assert_eq!(event.target, "test_target");
        assert_eq!(event.module, Some("test_module".to_string()));
        assert_eq!(event.file, Some("test.rs".to_string()));
        assert_eq!(event.line, Some(42));
    }

    #[test]
    fn test_log_event_with_correlation_id() {
        let test_id = CorrelationId::new();
        CorrelationContext::set(test_id.clone());
        
        let event = LogEvent::new(
            "INFO",
            "Test message".to_string(),
            "test_target".to_string(),
            None,
            None,
            None,
        );
        
        assert_eq!(event.correlation_id, Some(test_id));
        CorrelationContext::clear();
    }

    #[test]
    fn test_log_event_serialization() {
        let event = LogEvent::new(
            "INFO",
            "Test message".to_string(),
            "test_target".to_string(),
            None,
            None,
            None,
        ).with_field("custom_field", "custom_value");
        
        let json = event.to_json().unwrap();
        assert!(json.contains("Test message"));
        assert!(json.contains("custom_field"));
        assert!(json.contains("custom_value"));
        
        // Test deserialization
        let deserialized: LogEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.message, "Test message");
        assert_eq!(deserialized.fields.get("custom_field").unwrap(), "custom_value");
    }
}