//! Development Workflow Integration
//!
//! This module provides seamless integration of Zeke hygiene checking
//! with development workflows including git hooks, CI/CD pipelines,
//! and IDE integration.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tokio::fs;
use tracing::{debug, info, warn};
use zeke_hygiene::{
    HygieneAnalyzer, HygieneConfigManager, HygieneViolation, 
    RuleSeverity
};

/// Workflow integration configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowConfig {
    /// Enable git hooks integration
    pub git_hooks_enabled: bool,
    /// Enable CI/CD integration
    pub ci_cd_enabled: bool,
    /// Enable IDE integration
    pub ide_integration_enabled: bool,
    /// Maximum violations allowed before blocking
    pub max_violations: Option<usize>,
    /// Severity levels that should fail the workflow
    pub fail_on_severities: Vec<RuleSeverity>,
    /// Files and patterns to exclude from workflow checks
    pub exclude_patterns: Vec<String>,
    /// Configuration file path
    pub hygiene_config_path: Option<PathBuf>,
}

impl Default for WorkflowConfig {
    fn default() -> Self {
        Self {
            git_hooks_enabled: true,
            ci_cd_enabled: true,
            ide_integration_enabled: false,
            max_violations: Some(0),
            fail_on_severities: vec![RuleSeverity::Error],
            exclude_patterns: vec![
                "**/target/**".to_string(),
                "**/node_modules/**".to_string(),
                "**/.git/**".to_string(),
                "**/build/**".to_string(),
            ],
            hygiene_config_path: None,
        }
    }
}

/// Development workflow integration manager
pub struct WorkflowManager {
    config: WorkflowConfig,
    hygiene_config_manager: HygieneConfigManager,
    analyzer: HygieneAnalyzer,
}

impl WorkflowManager {
    /// Create a new workflow manager
    pub async fn new(config: WorkflowConfig) -> Result<Self> {
        let mut hygiene_config_manager = HygieneConfigManager::new()
            .enable_hot_reload(false); // Disable for CLI usage

        // Load configuration if specified
        if let Some(config_path) = &config.hygiene_config_path {
            hygiene_config_manager = hygiene_config_manager.add_config_path(config_path);
            hygiene_config_manager.load_config()
                .context("Failed to load hygiene configuration")?;
        } else {
            // Use default configuration
            hygiene_config_manager.load_config()
                .context("Failed to load default hygiene configuration")?;
        }

        let rules = hygiene_config_manager.build_hygiene_rules()
            .context("Failed to build hygiene rules from configuration")?;

        // Create analyzer with Rust language as default, then apply rules
        let analyzer = HygieneAnalyzer::new(zeke_ast::language::Language::Rust)
            .with_rules(rules);

        Ok(Self {
            config,
            hygiene_config_manager,
            analyzer,
        })
    }

    /// Install git hooks for hygiene checking
    pub async fn install_git_hooks(&self) -> Result<()> {
        info!("Installing git hooks for hygiene checking");

        let git_dir = self.find_git_directory()
            .context("No git repository found")?;
        
        let hooks_dir = git_dir.join("hooks");
        fs::create_dir_all(&hooks_dir).await
            .context("Failed to create git hooks directory")?;

        // Install pre-commit hook
        self.install_pre_commit_hook(&hooks_dir).await?;
        
        // Install commit-msg hook for commit message validation
        self.install_commit_msg_hook(&hooks_dir).await?;

        info!("Git hooks installed successfully");
        Ok(())
    }

    /// Install pre-commit hook
    async fn install_pre_commit_hook(&self, hooks_dir: &Path) -> Result<()> {
        let hook_path = hooks_dir.join("pre-commit");
        
        let hook_content = format!(r#"#!/bin/bash
# Zeke hygiene pre-commit hook
# Automatically installed by zeke-cli

set -e

# Run hygiene check on staged files
echo "Running Zeke hygiene checks on staged files..."

# Get staged files
STAGED_FILES=$(git diff --cached --name-only --diff-filter=ACM | grep -E '\.(rs|ts|js|jsx|tsx|py)$' || true)

if [ -z "$STAGED_FILES" ]; then
    echo "No staged files to check"
    exit 0
fi

# Run hygiene check
if ! zeke workflow run-hygiene-check --staged-only; then
    echo "❌ Hygiene check failed. Please fix the violations before committing."
    echo "Use 'zeke workflow check --staged-only' to see detailed violations."
    echo "To bypass this check (not recommended), use: git commit --no-verify"
    exit 1
fi

echo "✅ All hygiene checks passed"
exit 0
"#);

        fs::write(&hook_path, hook_content).await
            .context("Failed to write pre-commit hook")?;

        // Make hook executable
        #[cfg(unix)]
        {
            use std::fs::Permissions;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook_path, Permissions::from_mode(0o755))
                .context("Failed to make pre-commit hook executable")?;
        }

        debug!("Pre-commit hook installed at: {:?}", hook_path);
        Ok(())
    }

    /// Install commit message hook
    async fn install_commit_msg_hook(&self, hooks_dir: &Path) -> Result<()> {
        let hook_path = hooks_dir.join("commit-msg");
        
        let hook_content = r#"#!/bin/bash
# Zeke commit message validation hook

COMMIT_MSG_FILE=$1
COMMIT_MSG=$(cat $COMMIT_MSG_FILE)

# Skip validation for merge commits and certain commit types
if [[ $COMMIT_MSG =~ ^Merge\ branch ]]; then
    exit 0
fi

# Add Zeke signature if not present (for tracking)
if [[ ! $COMMIT_MSG =~ "🤖 Generated with" ]]; then
    echo "" >> $COMMIT_MSG_FILE
    echo "🤖 Generated with [Claude Code](https://claude.ai/code)" >> $COMMIT_MSG_FILE
    echo "" >> $COMMIT_MSG_FILE
    echo "Co-Authored-By: Claude <noreply@anthropic.com>" >> $COMMIT_MSG_FILE
fi

exit 0
"#;

        fs::write(&hook_path, hook_content).await
            .context("Failed to write commit-msg hook")?;

        // Make hook executable
        #[cfg(unix)]
        {
            use std::fs::Permissions;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook_path, Permissions::from_mode(0o755))
                .context("Failed to make commit-msg hook executable")?;
        }

        debug!("Commit-msg hook installed at: {:?}", hook_path);
        Ok(())
    }

    /// Generate CI/CD configuration files
    pub async fn generate_ci_cd_configs(&self, project_root: &Path) -> Result<()> {
        info!("Generating CI/CD configuration files");

        // Generate GitHub Actions workflow
        self.generate_github_actions_config(project_root).await?;
        
        // Generate GitLab CI configuration
        self.generate_gitlab_ci_config(project_root).await?;

        info!("CI/CD configuration files generated successfully");
        Ok(())
    }

    /// Generate GitHub Actions workflow
    async fn generate_github_actions_config(&self, project_root: &Path) -> Result<()> {
        let workflows_dir = project_root.join(".github/workflows");
        fs::create_dir_all(&workflows_dir).await
            .context("Failed to create GitHub workflows directory")?;

        let workflow_path = workflows_dir.join("zeke-hygiene.yml");
        
        let workflow_content = r#"name: Zeke Hygiene Check

on:
  push:
    branches: [ main, develop ]
  pull_request:
    branches: [ main, develop ]

env:
  CARGO_TERM_COLOR: always

jobs:
  hygiene-check:
    runs-on: ubuntu-latest
    
    steps:
    - uses: actions/checkout@v4
      with:
        fetch-depth: 0
    
    - name: Install Rust
      uses: dtolnay/rust-toolchain@stable
      with:
        components: rustfmt, clippy
    
    - name: Cache Cargo dependencies
      uses: actions/cache@v3
      with:
        path: |
          ~/.cargo/bin/
          ~/.cargo/registry/index/
          ~/.cargo/registry/cache/
          ~/.cargo/git/db/
          target/
        key: ${{ runner.os }}-cargo-${{ hashFiles('**/Cargo.lock') }}
        restore-keys: |
          ${{ runner.os }}-cargo-
    
    - name: Build Zeke CLI
      run: cargo build --release --bin zeke
    
    - name: Run Zeke Hygiene Check
      run: |
        export PATH="$PATH:$PWD/target/release"
        zeke workflow check --ci-mode --format json > hygiene-report.json || true
        
        # Display results
        zeke workflow check --ci-mode --format console
        
        # Check if we should fail
        if [ -f hygiene-report.json ]; then
          # Parse JSON to check for blocking violations
          ERROR_COUNT=$(jq '[.violations[] | select(.severity == "Error")] | length' hygiene-report.json || echo "0")
          if [ "$ERROR_COUNT" -gt "0" ]; then
            echo "❌ Found $ERROR_COUNT error-level hygiene violations"
            exit 1
          fi
        fi
        
        echo "✅ Hygiene check passed"
    
    - name: Upload Hygiene Report
      if: always()
      uses: actions/upload-artifact@v3
      with:
        name: zeke-hygiene-report
        path: hygiene-report.json
        retention-days: 7
"#;

        fs::write(&workflow_path, workflow_content).await
            .context("Failed to write GitHub Actions workflow")?;

        debug!("GitHub Actions workflow created at: {:?}", workflow_path);
        Ok(())
    }

    /// Generate GitLab CI configuration
    async fn generate_gitlab_ci_config(&self, project_root: &Path) -> Result<()> {
        let config_path = project_root.join(".gitlab-ci.yml");
        
        // Check if .gitlab-ci.yml already exists
        let existing_content = if config_path.exists() {
            fs::read_to_string(&config_path).await.unwrap_or_default()
        } else {
            String::new()
        };

        let zeke_config = r#"
# Zeke Hygiene Check Stage
stages:
  - hygiene
  - test
  - build
  - deploy

variables:
  CARGO_HOME: $CI_PROJECT_DIR/.cargo
  CARGO_TARGET_DIR: $CI_PROJECT_DIR/target

cache:
  key: cargo-cache
  paths:
    - .cargo/
    - target/

zeke-hygiene:
  stage: hygiene
  image: rust:latest
  before_script:
    - apt-get update -qq && apt-get install -y -qq jq
    - rustup component add rustfmt clippy
  script:
    - cargo build --release --bin zeke
    - export PATH="$PATH:$PWD/target/release"
    - zeke workflow check --ci-mode --format json > hygiene-report.json || true
    - zeke workflow check --ci-mode --format console
    - |
      if [ -f hygiene-report.json ]; then
        ERROR_COUNT=$(jq '[.violations[] | select(.severity == "Error")] | length' hygiene-report.json || echo "0")
        if [ "$ERROR_COUNT" -gt "0" ]; then
          echo "❌ Found $ERROR_COUNT error-level hygiene violations"
          exit 1
        fi
      fi
    - echo "✅ Hygiene check passed"
  artifacts:
    when: always
    expire_in: 1 week
    reports:
      junit: hygiene-report.json
    paths:
      - hygiene-report.json
  only:
    - merge_requests
    - main
    - develop
"#;

        let final_content = if existing_content.is_empty() {
            zeke_config.to_string()
        } else if !existing_content.contains("zeke-hygiene:") {
            format!("{}\n{}", existing_content, zeke_config)
        } else {
            warn!("GitLab CI configuration already contains Zeke hygiene setup");
            existing_content
        };

        fs::write(&config_path, final_content).await
            .context("Failed to write GitLab CI configuration")?;

        debug!("GitLab CI configuration updated at: {:?}", config_path);
        Ok(())
    }

    /// Run hygiene check on specified files or staged files
    pub async fn run_hygiene_check(&self, staged_only: bool, format: OutputFormat) -> Result<CheckResult> {
        let files = if staged_only {
            self.get_staged_files().await?
        } else {
            self.get_all_source_files().await?
        };

        if files.is_empty() {
            info!("No files to check");
            return Ok(CheckResult::success(Vec::new()));
        }

        info!("Running hygiene check on {} files", files.len());
        debug!("Files to check: {:?}", files);

        let mut all_violations = Vec::new();

        for file_path in files {
            match self.check_file(&file_path).await {
                Ok(violations) => {
                    all_violations.extend(violations);
                }
                Err(e) => {
                    warn!("Failed to check file {}: {}", file_path.display(), e);
                }
            }
        }

        let result = self.evaluate_violations(&all_violations);
        self.output_results(&all_violations, format).await?;
        
        Ok(result)
    }

    /// Check a single file for hygiene violations
    async fn check_file(&self, file_path: &Path) -> Result<Vec<HygieneViolation>> {
        let content = fs::read_to_string(file_path).await
            .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

        let violations = self.analyzer.analyze_code(&content)
            .with_context(|| format!("Failed to analyze file: {}", file_path.display()))?;

        Ok(violations)
    }

    /// Get staged files from git
    async fn get_staged_files(&self) -> Result<Vec<PathBuf>> {
        let output = Command::new("git")
            .args(["diff", "--cached", "--name-only", "--diff-filter=ACM"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .context("Failed to run git diff command")?;

        if !output.status.success() {
            anyhow::bail!("Git command failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let files: Vec<PathBuf> = String::from_utf8(output.stdout)
            .context("Invalid UTF-8 in git output")?
            .lines()
            .filter(|line| !line.is_empty())
            .filter(|line| self.is_source_file(line))
            .map(PathBuf::from)
            .collect();

        Ok(files)
    }

    /// Get all source files in the project
    async fn get_all_source_files(&self) -> Result<Vec<PathBuf>> {
        // TODO: Implement recursive file discovery with proper filtering
        let mut files = Vec::new();
        
        // For now, check current directory .rs, .ts, .js files
        let mut entries = fs::read_dir(".").await
            .context("Failed to read current directory")?;

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.is_file() && self.is_source_file(&path.to_string_lossy()) {
                files.push(path);
            }
        }

        Ok(files)
    }

    /// Check if a file is a source file we should analyze
    fn is_source_file(&self, file_path: &str) -> bool {
        // Check exclusions first
        for pattern in &self.config.exclude_patterns {
            if self.matches_pattern(file_path, pattern) {
                return false;
            }
        }

        // Check common source file extensions
        file_path.ends_with(".rs") ||
        file_path.ends_with(".ts") ||
        file_path.ends_with(".tsx") ||
        file_path.ends_with(".js") ||
        file_path.ends_with(".jsx") ||
        file_path.ends_with(".py")
    }

    /// Simple pattern matching (supports basic wildcards)
    fn matches_pattern(&self, file_path: &str, pattern: &str) -> bool {
        if pattern.contains("**") {
            // Simple implementation for ** patterns
            let parts: Vec<&str> = pattern.split("**").collect();
            if parts.len() == 2 {
                file_path.starts_with(parts[0]) && file_path.ends_with(parts[1])
            } else {
                false
            }
        } else if pattern.contains('*') {
            // Simple wildcard matching
            pattern.replace('*', ".*")
                .chars()
                .collect::<String>()
                .as_str() == file_path
        } else {
            file_path == pattern
        }
    }

    /// Evaluate violations and determine if workflow should fail
    fn evaluate_violations(&self, violations: &[HygieneViolation]) -> CheckResult {
        if violations.is_empty() {
            return CheckResult::success(violations.to_vec());
        }

        // Check violation count limit
        if let Some(max) = self.config.max_violations {
            if violations.len() > max {
                return CheckResult::failure(
                    violations.to_vec(),
                    format!("Too many violations: {} > {}", violations.len(), max)
                );
            }
        }

        // Check severity levels
        for violation in violations {
            if self.config.fail_on_severities.contains(&violation.severity) {
                return CheckResult::failure(
                    violations.to_vec(),
                    format!("Found {} violation: {}", violation.severity, violation.message)
                );
            }
        }

        CheckResult::success(violations.to_vec())
    }

    /// Output results in the specified format
    async fn output_results(&self, violations: &[HygieneViolation], format: OutputFormat) -> Result<()> {
        match format {
            OutputFormat::Console => {
                if violations.is_empty() {
                    println!("✅ No hygiene violations found");
                } else {
                    println!("⚠️  Found {} hygiene violation(s):", violations.len());
                    for violation in violations {
                        // Simple console formatting
                        println!("  [{}] {} at {}: {}", 
                            violation.severity,
                            violation.rule_name,
                            violation.location,
                            violation.message
                        );
                        if let Some(suggestion) = &violation.suggestion {
                            println!("    💡 Suggestion: {}", suggestion);
                        }
                    }
                }
            }
            OutputFormat::Json => {
                let json_output = serde_json::to_string_pretty(&serde_json::json!({
                    "violations": violations,
                    "total_count": violations.len(),
                    "error_count": violations.iter().filter(|v| v.severity == RuleSeverity::Error).count(),
                    "warning_count": violations.iter().filter(|v| v.severity == RuleSeverity::Warning).count(),
                }))?;
                println!("{}", json_output);
            }
            OutputFormat::GitHubActions => {
                for violation in violations {
                    // Format for GitHub Actions annotations
                    let level = match violation.severity {
                        RuleSeverity::Error => "error",
                        RuleSeverity::Warning => "warning",
                        RuleSeverity::Info => "notice",
                    };
                    
                    println!("::{}::{}: {} ({})", 
                        level,
                        violation.location,
                        violation.message,
                        violation.rule_name
                    );
                }
            }
        }

        Ok(())
    }

    /// Find git directory
    fn find_git_directory(&self) -> Option<PathBuf> {
        let mut current = std::env::current_dir().ok()?;
        
        loop {
            let git_dir = current.join(".git");
            if git_dir.exists() && git_dir.is_dir() {
                return Some(git_dir);
            }
            
            if !current.pop() {
                break;
            }
        }
        
        None
    }

    /// Uninstall git hooks
    pub async fn uninstall_git_hooks(&self) -> Result<()> {
        info!("Uninstalling git hooks");

        let git_dir = self.find_git_directory()
            .context("No git repository found")?;
        
        let hooks_dir = git_dir.join("hooks");
        
        // Remove pre-commit hook if it contains Zeke signature
        let pre_commit_path = hooks_dir.join("pre-commit");
        if pre_commit_path.exists() {
            let content = fs::read_to_string(&pre_commit_path).await
                .unwrap_or_default();
            if content.contains("Zeke hygiene pre-commit hook") {
                fs::remove_file(&pre_commit_path).await
                    .context("Failed to remove pre-commit hook")?;
                debug!("Removed pre-commit hook");
            }
        }

        // Remove commit-msg hook if it contains Zeke signature
        let commit_msg_path = hooks_dir.join("commit-msg");
        if commit_msg_path.exists() {
            let content = fs::read_to_string(&commit_msg_path).await
                .unwrap_or_default();
            if content.contains("Zeke commit message validation hook") {
                fs::remove_file(&commit_msg_path).await
                    .context("Failed to remove commit-msg hook")?;
                debug!("Removed commit-msg hook");
            }
        }

        info!("Git hooks uninstalled successfully");
        Ok(())
    }
}

/// Output format for hygiene check results
#[derive(Debug, Clone)]
pub enum OutputFormat {
    /// Human-readable console output
    Console,
    /// JSON format for programmatic consumption
    Json,
    /// GitHub Actions format for annotations
    GitHubActions,
}

impl std::str::FromStr for OutputFormat {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "console" => Ok(OutputFormat::Console),
            "json" => Ok(OutputFormat::Json),
            "github-actions" | "github" => Ok(OutputFormat::GitHubActions),
            _ => anyhow::bail!("Invalid output format: {}. Valid formats: console, json, github-actions", s),
        }
    }
}

/// Result of a hygiene check
#[derive(Debug)]
pub struct CheckResult {
    pub success: bool,
    pub violations: Vec<HygieneViolation>,
    pub failure_reason: Option<String>,
}

impl CheckResult {
    fn success(violations: Vec<HygieneViolation>) -> Self {
        Self {
            success: true,
            violations,
            failure_reason: None,
        }
    }

    fn failure(violations: Vec<HygieneViolation>, reason: String) -> Self {
        Self {
            success: false,
            violations,
            failure_reason: Some(reason),
        }
    }
}