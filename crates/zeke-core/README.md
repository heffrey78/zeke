# Zeke Core - Validation Framework

A comprehensive validation framework for the Zeke documentation-first development system, providing composable validators with seamless error handling integration.

## Features

- **Composable Validators**: Chain multiple validation rules with fluent API
- **Custom Business Logic**: Implement domain-specific validators with custom traits
- **Async Validation**: Support for validators requiring external API calls or database access
- **Cross-Field Validation**: Validate fields based on other field values with context passing
- **Built-in Validators**: Common validation patterns (length, email, regex, numeric ranges)
- **Error Context**: Rich error reporting with field paths and detailed messages
- **Type Safety**: Strong typing with generic support for any validation target

## Quick Start

Add the validation framework to your Zeke project:

```rust
use zeke_core::validation::{validate, ValidationChain, CustomValidator, Error};
```

### Basic Validation

```rust
use zeke_core::validation::validate;

// Simple validation chain
let result = validate("hello@example.com")
    .email()
    .length(1, 100)
    .execute();

assert!(result.is_ok());
```

### Struct Validation with Derive

```rust
use validator::Validate;
use zeke_core::validation::ValidateExt;

#[derive(Validate)]
struct User {
    #[validate(length(min = 1, max = 50))]
    name: String,
    #[validate(email)]
    email: String,
    #[validate(range(min = 18, max = 120))]
    age: u8,
}

let user = User {
    name: "Alice".to_string(),
    email: "alice@example.com".to_string(),
    age: 25,
};

// Convert validation errors to Zeke errors
let result = user.validate().validate_with_zeke_errors();
assert!(result.is_ok());
```

## Validation Patterns

### 1. Fluent API Validation

Chain multiple validators using the fluent API:

```rust
use zeke_core::validation::{validate, CompositionMode};

// AND composition (default)
let result = validate("test@example.com")
    .email()
    .length(5, 100)
    .regex(r".*@example\.com$")
    .execute();

// OR composition
let result = validate("admin")
    .composition_mode(CompositionMode::Or)
    .email()
    .length(3, 20)
    .execute();
```

### 2. Custom Business Logic Validators

Implement domain-specific validation rules:

```rust
use zeke_core::validation::{CustomValidator, Error, Result};

struct PasswordValidator {
    min_strength: u8,
}

impl CustomValidator<str> for PasswordValidator {
    fn validate(&self, password: &str) -> Result<()> {
        let mut strength = 0;
        
        if password.len() >= 8 { strength += 1; }
        if password.chars().any(|c| c.is_uppercase()) { strength += 1; }
        if password.chars().any(|c| c.is_lowercase()) { strength += 1; }
        if password.chars().any(|c| c.is_numeric()) { strength += 1; }
        if password.chars().any(|c| "!@#$%^&*".contains(c)) { strength += 1; }
        
        if strength >= self.min_strength {
            Ok(())
        } else {
            Err(Error::Validation {
                details: format!("Password strength {} below required {}", 
                               strength, self.min_strength),
                field_path: None,
            })
        }
    }
    
    fn name(&self) -> &'static str {
        "password_strength"
    }
}

// Usage
let validator = PasswordValidator { min_strength: 3 };
let result = validator.validate("MyP@ssw0rd");
assert!(result.is_ok());
```

### 3. Async Validation

Validate against external services or databases:

```rust
use zeke_core::validation::{AsyncValidator, Error, Result};
use std::pin::Pin;
use std::future::Future;

struct UniqueEmailValidator {
    database_url: String,
}

impl AsyncValidator<str> for UniqueEmailValidator {
    fn validate<'a>(&'a self, email: &'a str) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            // Simulate database check
            let is_unique = check_email_uniqueness(&self.database_url, email).await?;
            
            if is_unique {
                Ok(())
            } else {
                Err(Error::Validation {
                    details: format!("Email '{}' is already registered", email),
                    field_path: None,
                })
            }
        })
    }
    
    fn name(&self) -> &'static str {
        "unique_email"
    }
}

// Usage
let validator = UniqueEmailValidator { 
    database_url: "postgresql://localhost/mydb".to_string() 
};
let result = validator.validate("new@example.com").await;
```

### 4. Cross-Field Validation

Validate fields based on other field values:

```rust
use zeke_core::validation::{CrossFieldValidator, ValidationContext, Error, Result};

struct PasswordConfirmValidator;

impl CrossFieldValidator<str> for PasswordConfirmValidator {
    fn validate(&self, confirm_password: &str, context: &ValidationContext) -> Result<()> {
        let password: Option<String> = context.get_field("password")?;
        
        match password {
            Some(pwd) if pwd == confirm_password => Ok(()),
            Some(_) => Err(Error::Validation {
                details: "Password confirmation does not match".to_string(),
                field_path: Some("confirm_password".to_string()),
            }),
            None => Err(Error::Validation {
                details: "Password field is required for confirmation".to_string(),
                field_path: Some("password".to_string()),
            }),
        }
    }
    
    fn name(&self) -> &'static str {
        "password_confirmation"
    }
    
    fn depends_on(&self) -> Vec<&'static str> {
        vec!["password"]
    }
}

// Usage
let context = ValidationContext::new()
    .with_field("password", &"secret123")?;

let validator = PasswordConfirmValidator;
let result = validator.validate("secret123", &context);
assert!(result.is_ok());
```

### 5. Conditional Validation

Apply validation rules based on context:

```rust
use zeke_core::validation::{ConditionalValidator, ValidationContext, CustomValidator};

struct RequiredIfValidator {
    required_value: String,
    condition_field: String,
}

impl CustomValidator<str> for RequiredIfValidator {
    fn validate(&self, value: &str) -> Result<()> {
        if value.is_empty() {
            Err(Error::Validation {
                details: "Field is required".to_string(),
                field_path: None,
            })
        } else {
            Ok(())
        }
    }
    
    fn name(&self) -> &'static str {
        "required_if"
    }
}

// Create conditional validator
let required_validator = RequiredIfValidator {
    required_value: "premium".to_string(),
    condition_field: "account_type".to_string(),
};

let condition = |_value: &str, context: &ValidationContext| {
    context.get_field::<String>("account_type")
        .map(|account_type| account_type == Some("premium".to_string()))
        .unwrap_or(false)
};

let conditional = ConditionalValidator::new(condition, required_validator, "premium_required");

// Usage - only validates if account_type is "premium"
let context = ValidationContext::new()
    .with_field("account_type", &"premium")?;

let result = conditional.validate("", &context); // Will fail
assert!(result.is_err());
```

## Built-in Validators

The framework provides several built-in validators for common patterns:

| Validator | Purpose | Example |
|-----------|---------|---------|
| `length(min, max)` | String/collection length | `.length(1, 100)` |
| `email()` | Email format validation | `.email()` |
| `regex(pattern)` | Regular expression matching | `.regex(r"^\d{3}-\d{3}-\d{4}$")` |
| `numeric_range(min, max)` | Numeric range validation | `.numeric_range(0, 100)` |
| `component_id()` | Zeke component ID format | `.component_id()` |
| `requirement_id()` | Zeke requirement ID format | `.requirement_id()` |
| `semantic_version()` | Semantic version format | `.semantic_version()` |
| `file_path()` | File path validation | `.file_path()` |

## Validator Factory Pattern

Create reusable validators with configuration:

```rust
use zeke_core::validation::{ValidatorFactory, CustomValidator, Error, Result};

struct LengthValidatorFactory;

impl ValidatorFactory<str> for LengthValidatorFactory {
    type Config = (usize, usize); // (min, max)
    type Validator = LengthValidator;
    
    fn create(&self, config: Self::Config) -> Result<Self::Validator> {
        Ok(LengthValidator {
            min_length: config.0,
            max_length: config.1,
        })
    }
    
    fn name(&self) -> &'static str {
        "length_validator_factory"
    }
}

// Usage
let factory = LengthValidatorFactory;
let validator = factory.create((5, 50))?;
let result = validator.validate("hello world");
```

## Validator Registry

Register and manage custom validators in a plugin-like system:

```rust
use zeke_core::validation::ValidatorRegistry;

let mut registry = ValidatorRegistry::new();

// Register factories
registry.register_factory::<str, _>("length", LengthValidatorFactory);
registry.register_factory::<str, _>("password", PasswordValidatorFactory);

// Retrieve and use factories
let factory: Option<&LengthValidatorFactory> = registry.get_factory("length");
if let Some(factory) = factory {
    let validator = factory.create((1, 100))?;
    // Use validator...
}

// List all registered validators
let available_validators = registry.list_validators();
println!("Available validators: {:?}", available_validators);
```

## Error Handling

The validation framework integrates seamlessly with Zeke's error handling system:

```rust
use zeke_core::validation::{validate, Error};

let result = validate("")
    .length(1, 100)
    .email()
    .execute();

match result {
    Ok(_) => println!("Validation passed"),
    Err(Error::Validation { details, field_path }) => {
        println!("Validation failed: {}", details);
        if let Some(path) = field_path {
            println!("Field path: {}", path);
        }
    },
    Err(other) => println!("Other error: {:?}", other),
}
```

### Field Path Context

Add context to validation errors for nested structures:

```rust
let result = user.validate().validate_with_field_context("user.profile");

// Error will include field path: "user.profile.email"
```

## Performance Guidelines

### Best Practices

1. **Reuse Validators**: Create validator instances once and reuse them
2. **Early Validation**: Fail fast by ordering validators from least to most expensive
3. **Batch Operations**: Use ValidationChain for multiple rules on the same value
4. **Async Sparingly**: Only use async validators when necessary for external calls

### Performance Characteristics

| Validator Type | Performance | Use Case |
|----------------|-------------|-----------|
| Built-in Sync | Very Fast | Simple format/range checks |
| Custom Sync | Fast | Business logic without I/O |
| Cross-Field | Moderate | Depends on context size |
| Async | Variable | External API/database calls |
| Registry Lookup | Fast | O(1) HashMap access |

### Memory Usage

- **ValidationChain**: Minimal overhead, stores references
- **ValidationContext**: Proportional to number of fields stored
- **Registry**: One-time allocation per registered factory

## Integration Examples

### With Serde Deserialization

```rust
use serde::{Deserialize, Serialize};
use validator::Validate;
use zeke_core::validation::ValidateExt;

#[derive(Deserialize, Validate)]
struct CreateUserRequest {
    #[validate(length(min = 1, max = 50))]
    name: String,
    #[validate(email)]
    email: String,
    #[validate(custom = "validate_password")]
    password: String,
}

fn validate_password(password: &str) -> Result<(), validator::ValidationError> {
    let validator = PasswordValidator { min_strength: 3 };
    validator.validate(password)
        .map_err(|_| validator::ValidationError::new("weak_password"))
}

// In your handler
let request: CreateUserRequest = serde_json::from_str(json_body)?;
request.validate().validate_with_zeke_errors()?;
```

### With Web Framework (Axum)

```rust
use axum::{Json, extract::rejection::JsonRejection};
use serde::Deserialize;
use validator::Validate;
use zeke_core::validation::ValidateExt;

#[derive(Deserialize, Validate)]
struct CreateUser {
    #[validate(length(min = 1, max = 100))]
    name: String,
    #[validate(email)]
    email: String,
}

async fn create_user(
    Json(payload): Json<CreateUser>
) -> Result<Json<User>, Error> {
    // Validate the payload
    payload.validate().validate_with_zeke_errors()?;
    
    // Process validated data
    let user = User::create(payload.name, payload.email).await?;
    Ok(Json(user))
}
```

## Troubleshooting

### Common Issues

**ValidationError not converting to Zeke Error**
```rust
// Wrong
let result = user.validate(); // Returns Result<(), ValidationErrors>

// Correct
let result = user.validate().validate_with_zeke_errors(); // Returns Result<()>
```

**Custom validator not implementing proper error types**
```rust
// Wrong
fn validate(&self, value: &T) -> Result<(), String>

// Correct  
fn validate(&self, value: &T) -> Result<()> // Uses zeke_core::error::Result
```

**Async validator lifetime issues**
```rust
// Wrong
fn validate(&self, value: &T) -> Pin<Box<dyn Future<Output = Result<()>>>>

// Correct
fn validate<'a>(&'a self, value: &'a T) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>>
```

**Cross-field validation missing dependencies**
```rust
// Wrong - empty dependencies
fn depends_on(&self) -> Vec<&'static str> { vec![] }

// Correct - specify dependencies
fn depends_on(&self) -> Vec<&'static str> { vec!["password", "email"] }
```

### Debug Tips

1. **Enable validation logging**: Set `RUST_LOG=zeke_core::validation=debug`
2. **Use field contexts**: Add field paths to identify error locations
3. **Test validators in isolation**: Write unit tests for custom validators
4. **Check composition modes**: Ensure correct AND/OR behavior

## Contributing

When adding new validators or features:

1. Follow the established trait patterns
2. Add comprehensive tests
3. Document with examples
4. Consider performance implications
5. Integrate with Zeke's error system

## Examples Repository

For more examples and advanced usage patterns, see the `examples/` directory in the Zeke repository.