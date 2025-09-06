# Validation Framework Integration Guide

This guide shows how to integrate Zeke's validation framework with existing error handling, web frameworks, and other systems.

## Table of Contents

1. [Error Handling Integration](#error-handling-integration)
2. [Web Framework Integration](#web-framework-integration)
3. [Database Integration](#database-integration)
4. [Async Integration Patterns](#async-integration-patterns)
5. [Testing Integration](#testing-integration)
6. [Custom Error Types](#custom-error-types)

## Error Handling Integration

### Converting Validation Errors

Zeke's validation framework seamlessly integrates with the existing error system:

```rust
use validator::Validate;
use zeke_core::validation::ValidateExt;
use zeke_core::error::{Error, Result};

#[derive(Validate)]
struct CreateUserRequest {
    #[validate(length(min = 1, max = 50))]
    name: String,
    #[validate(email)]
    email: String,
}

fn create_user(request: CreateUserRequest) -> Result<User> {
    // Convert validator errors to Zeke errors
    request.validate().validate_with_zeke_errors()?;
    
    // Continue with business logic
    Ok(User::new(request.name, request.email))
}
```

### Field Path Context

Add context to validation errors for nested structures:

```rust
use zeke_core::validation::ValidateExt;

#[derive(Validate)]
struct Profile {
    #[validate(length(min = 1, max = 200))]
    bio: String,
}

#[derive(Validate)]  
struct User {
    #[validate]
    profile: Profile,
}

fn validate_user(user: &User) -> Result<()> {
    // Add field context for nested validation
    user.profile.validate()
        .validate_with_field_context("user.profile")?;
    Ok(())
}
```

### Result Chain Integration

Use Zeke's `ResultExt` trait for additional context:

```rust
use zeke_core::error::ResultExt;
use zeke_core::validation::validate;

fn validate_and_process_email(email: &str) -> Result<ProcessedEmail> {
    let validated_email = validate(email.to_string())
        .email()
        .length_range(5, 320)
        .validate()
        .with_context("Email validation failed")?;
    
    // Process the validated email
    Ok(ProcessedEmail::new(validated_email))
}
```

## Web Framework Integration

### Axum Integration

```rust
use axum::{
    extract::Json,
    response::{IntoResponse, Response},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use validator::Validate;
use zeke_core::validation::ValidateExt;
use zeke_core::error::Error;

#[derive(Deserialize, Validate)]
struct CreateUserRequest {
    #[validate(length(min = 1, max = 50))]
    name: String,
    #[validate(email)]
    email: String,
    #[validate(range(min = 18, max = 120))]
    age: u8,
}

#[derive(Serialize)]
struct CreateUserResponse {
    id: String,
    name: String,
    email: String,
}

// Convert Zeke errors to HTTP responses
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        match self {
            Error::Validation { details, field_path } => {
                let mut message = details;
                if let Some(path) = field_path {
                    message = format!("{} (field: {})", message, path);
                }
                (StatusCode::BAD_REQUEST, message).into_response()
            }
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error").into_response(),
        }
    }
}

async fn create_user(Json(request): Json<CreateUserRequest>) -> Result<Json<CreateUserResponse>, Error> {
    // Validate the request
    request.validate().validate_with_zeke_errors()?;
    
    // Create user (business logic)
    let user = User::create(request.name, request.email, request.age).await?;
    
    Ok(Json(CreateUserResponse {
        id: user.id,
        name: user.name,
        email: user.email,
    }))
}
```

### Warp Integration

```rust
use warp::{Filter, Reply, Rejection, reject::Reject};
use serde::{Deserialize, Serialize};
use validator::Validate;
use zeke_core::validation::ValidateExt;
use zeke_core::error::Error;

#[derive(Debug)]
struct ValidationError(Error);

impl Reject for ValidationError {}

async fn create_user_handler(request: CreateUserRequest) -> Result<impl Reply, Rejection> {
    // Validate request
    request.validate()
        .validate_with_zeke_errors()
        .map_err(ValidationError)
        .map_err(warp::reject::custom)?;
    
    // Process request
    let user = User::create(request.name, request.email).await
        .map_err(|e| warp::reject::custom(ValidationError(e)))?;
    
    Ok(warp::reply::json(&user))
}

// Error recovery
async fn handle_rejection(err: Rejection) -> Result<impl Reply, Rejection> {
    if let Some(ValidationError(e)) = err.find() {
        match e {
            Error::Validation { details, .. } => {
                return Ok(warp::reply::with_status(
                    details.clone(),
                    warp::http::StatusCode::BAD_REQUEST,
                ));
            }
        }
    }
    Err(err)
}
```

## Database Integration

### With SQLx

```rust
use sqlx::{PgPool, Row};
use zeke_core::validation::{validate, CustomValidator, AsyncValidator};
use zeke_core::error::{Error, Result};
use std::pin::Pin;
use std::future::Future;

struct UniqueEmailValidator {
    pool: PgPool,
}

impl AsyncValidator<str> for UniqueEmailValidator {
    fn validate<'a>(&'a self, email: &'a str) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            let count: i64 = sqlx::query("SELECT COUNT(*) as count FROM users WHERE email = $1")
                .bind(email)
                .fetch_one(&self.pool)
                .await
                .map_err(|e| Error::Database { 
                    message: e.to_string(),
                    query: Some("count users by email".to_string()),
                })?
                .get("count");
            
            if count > 0 {
                Err(Error::Validation {
                    details: format!("Email '{}' is already registered", email),
                    field_path: None,
                })
            } else {
                Ok(())
            }
        })
    }
    
    fn name(&self) -> &'static str {
        "unique_email"
    }
}

async fn register_user(pool: &PgPool, request: CreateUserRequest) -> Result<User> {
    // Basic validation
    request.validate().validate_with_zeke_errors()?;
    
    // Async uniqueness validation
    let unique_validator = UniqueEmailValidator { pool: pool.clone() };
    unique_validator.validate(&request.email).await?;
    
    // Insert user
    let user = sqlx::query_as!(
        User,
        "INSERT INTO users (name, email) VALUES ($1, $2) RETURNING *",
        request.name,
        request.email
    )
    .fetch_one(pool)
    .await
    .map_err(|e| Error::Database {
        message: e.to_string(),
        query: Some("insert user".to_string()),
    })?;
    
    Ok(user)
}
```

### With Diesel

```rust
use diesel::prelude::*;
use zeke_core::validation::{CustomValidator, ValidationContext, CrossFieldValidator};
use zeke_core::error::{Error, Result};

struct UniqueEmailValidator<'a> {
    conn: &'a mut PgConnection,
}

impl<'a> CustomValidator<str> for UniqueEmailValidator<'a> {
    fn validate(&self, email: &str) -> Result<()> {
        use schema::users::dsl::*;
        
        let count = users
            .filter(email.eq(email))
            .count()
            .get_result::<i64>(self.conn)
            .map_err(|e| Error::Database {
                message: e.to_string(),
                query: Some("count users by email".to_string()),
            })?;
        
        if count > 0 {
            Err(Error::Validation {
                details: format!("Email '{}' is already registered", email),
                field_path: None,
            })
        } else {
            Ok(())
        }
    }
    
    fn name(&self) -> &'static str {
        "unique_email"
    }
}

fn register_user(conn: &mut PgConnection, request: CreateUserRequest) -> Result<User> {
    // Basic validation
    request.validate().validate_with_zeke_errors()?;
    
    // Database uniqueness validation
    let unique_validator = UniqueEmailValidator { conn };
    unique_validator.validate(&request.email)?;
    
    // Insert user
    diesel::insert_into(users::table)
        .values(&request)
        .get_result(conn)
        .map_err(|e| Error::Database {
            message: e.to_string(),
            query: Some("insert user".to_string()),
        })
}
```

## Async Integration Patterns

### Async Cross-Field Validation

```rust
use zeke_core::validation::{AsyncValidator, ValidationContext};
use tokio::time::{timeout, Duration};

struct ExternalServiceValidator {
    client: reqwest::Client,
    service_url: String,
}

impl AsyncValidator<str> for ExternalServiceValidator {
    fn validate<'a>(&'a self, value: &'a str) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            let response = timeout(
                Duration::from_secs(5),
                self.client.post(&self.service_url)
                    .json(&serde_json::json!({"value": value}))
                    .send()
            )
            .await
            .map_err(|_| Error::Validation {
                details: "External validation service timeout".to_string(),
                field_path: None,
            })?
            .map_err(|e| Error::Validation {
                details: format!("External validation failed: {}", e),
                field_path: None,
            })?;
            
            if response.status().is_success() {
                Ok(())
            } else {
                Err(Error::Validation {
                    details: "External validation rejected the value".to_string(),
                    field_path: None,
                })
            }
        })
    }
    
    fn name(&self) -> &'static str {
        "external_service"
    }
}

async fn validate_with_external_service(value: &str) -> Result<()> {
    let validator = ExternalServiceValidator {
        client: reqwest::Client::new(),
        service_url: "https://api.example.com/validate".to_string(),
    };
    
    validator.validate(value).await
}
```

### Batch Async Validation

```rust
use futures::future::try_join_all;
use zeke_core::validation::AsyncValidator;

async fn validate_multiple_emails(emails: Vec<String>) -> Result<Vec<String>> {
    let validator = UniqueEmailValidator { /* ... */ };
    
    // Validate all emails concurrently
    let validations = emails.iter()
        .map(|email| validator.validate(email))
        .collect::<Vec<_>>();
    
    try_join_all(validations).await?;
    Ok(emails)
}
```

## Testing Integration

### Unit Testing Validators

```rust
use zeke_core::validation::{CustomValidator, ValidationContext, CrossFieldValidator};
use zeke_core::error::Error;

#[cfg(test)]
mod tests {
    use super::*;
    
    struct TestPasswordValidator;
    
    impl CustomValidator<str> for TestPasswordValidator {
        fn validate(&self, password: &str) -> Result<()> {
            if password.len() < 8 {
                return Err(Error::Validation {
                    details: "Password too short".to_string(),
                    field_path: None,
                });
            }
            Ok(())
        }
        
        fn name(&self) -> &'static str {
            "password_strength"
        }
    }
    
    #[test]
    fn test_password_validator() {
        let validator = TestPasswordValidator;
        
        // Test valid password
        assert!(validator.validate("longpassword").is_ok());
        
        // Test invalid password
        let result = validator.validate("short");
        assert!(result.is_err());
        
        match result.unwrap_err() {
            Error::Validation { details, .. } => {
                assert!(details.contains("too short"));
            }
            _ => panic!("Expected validation error"),
        }
    }
    
    #[test]
    fn test_cross_field_validation() {
        struct PasswordMatchValidator;
        
        impl CrossFieldValidator<str> for PasswordMatchValidator {
            fn validate(&self, confirm: &str, context: &ValidationContext) -> Result<()> {
                let password: Option<String> = context.get_field("password")?;
                match password {
                    Some(pwd) if pwd == confirm => Ok(()),
                    _ => Err(Error::Validation {
                        details: "Passwords do not match".to_string(),
                        field_path: None,
                    })
                }
            }
            
            fn name(&self) -> &'static str {
                "password_match"
            }
            
            fn depends_on(&self) -> Vec<&'static str> {
                vec!["password"]
            }
        }
        
        let validator = PasswordMatchValidator;
        let context = ValidationContext::new()
            .with_field("password", &"secret123".to_string())
            .unwrap();
        
        // Test matching passwords
        assert!(validator.validate("secret123", &context).is_ok());
        
        // Test non-matching passwords
        assert!(validator.validate("different", &context).is_err());
    }
}
```

### Integration Testing with Mock Services

```rust
use mockito::{mock, server_url};
use zeke_core::validation::AsyncValidator;

#[tokio::test]
async fn test_external_validation_integration() {
    // Mock external service
    let _m = mock("POST", "/validate")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"valid": true}"#)
        .create();
    
    let validator = ExternalServiceValidator {
        client: reqwest::Client::new(),
        service_url: format!("{}/validate", server_url()),
    };
    
    let result = validator.validate("test@example.com").await;
    assert!(result.is_ok());
}
```

## Custom Error Types

### Custom Validation Error Types

```rust
use zeke_core::error::Error;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct ValidationErrorDetail {
    pub field: Option<String>,
    pub code: String,
    pub message: String,
    pub severity: ErrorSeverity,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum ErrorSeverity {
    Error,
    Warning,
    Info,
}

impl From<Error> for ValidationErrorDetail {
    fn from(error: Error) -> Self {
        match error {
            Error::Validation { details, field_path } => {
                ValidationErrorDetail {
                    field: field_path,
                    code: "VALIDATION_FAILED".to_string(),
                    message: details,
                    severity: ErrorSeverity::Error,
                }
            }
            _ => ValidationErrorDetail {
                field: None,
                code: "INTERNAL_ERROR".to_string(),
                message: error.to_string(),
                severity: ErrorSeverity::Error,
            }
        }
    }
}

// Custom error response format
#[derive(Serialize)]
struct ErrorResponse {
    success: bool,
    errors: Vec<ValidationErrorDetail>,
}

impl From<Error> for ErrorResponse {
    fn from(error: Error) -> Self {
        ErrorResponse {
            success: false,
            errors: vec![error.into()],
        }
    }
}
```

### Builder Pattern for Complex Validation

```rust
use zeke_core::validation::{ValidationContext, CustomValidator};

pub struct ValidationBuilder {
    context: ValidationContext,
    errors: Vec<Error>,
}

impl ValidationBuilder {
    pub fn new() -> Self {
        Self {
            context: ValidationContext::new(),
            errors: Vec::new(),
        }
    }
    
    pub fn with_field<T: serde::Serialize>(mut self, name: &str, value: &T) -> Result<Self> {
        self.context = self.context.with_field(name, value)?;
        Ok(self)
    }
    
    pub fn validate_field<V: CustomValidator<T>, T>(
        mut self, 
        field_name: &str, 
        value: &T, 
        validator: V
    ) -> Self {
        if let Err(e) = validator.validate(value) {
            let mut error = e;
            if let Error::Validation { field_path, .. } = &mut error {
                *field_path = Some(field_name.to_string());
            }
            self.errors.push(error);
        }
        self
    }
    
    pub fn build(self) -> Result<ValidationContext> {
        if self.errors.is_empty() {
            Ok(self.context)
        } else {
            let details = self.errors.into_iter()
                .map(|e| e.to_string())
                .collect::<Vec<_>>()
                .join(", ");
                
            Err(Error::Validation {
                details,
                field_path: None,
            })
        }
    }
}

// Usage
fn validate_complex_form(form: &ComplexForm) -> Result<()> {
    ValidationBuilder::new()
        .with_field("email", &form.email)?
        .validate_field("email", &form.email, EmailValidator::new())
        .validate_field("password", &form.password, PasswordValidator::new())
        .validate_field("age", &form.age, AgeValidator::new())
        .build()
        .map(|_| ())
}
```

This integration guide provides comprehensive examples of how to use Zeke's validation framework with various systems and patterns, ensuring seamless integration with existing codebases.