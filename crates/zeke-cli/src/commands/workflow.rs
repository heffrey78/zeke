//! Workflow integration commands

use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use std::path::PathBuf;
use tracing::{info, error};
use crate::workflow::{WorkflowManager, WorkflowConfig, OutputFormat};
use zeke_hygiene::RuleSeverity;

/// Workflow integration commands
#[derive(Debug, Args)]
pub struct WorkflowCommand {
    #[command(subcommand)]
    pub subcommand: WorkflowSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum WorkflowSubcommand {
    /// Install development workflow integrations
    Install {
        /// Install git hooks for hygiene checking
        #[arg(long, default_value = "true")]
        git_hooks: bool,
        
        /// Generate CI/CD configuration files
        #[arg(long, default_value = "true")]
        ci_cd: bool,
        
        /// Path to hygiene configuration file
        #[arg(long)]
        config: Option<PathBuf>,
    },
    
    /// Uninstall workflow integrations
    Uninstall {
        /// Remove git hooks
        #[arg(long, default_value = "true")]
        git_hooks: bool,
    },
    
    /// Run hygiene check
    Check {
        /// Only check staged files (for pre-commit hooks)
        #[arg(long)]
        staged_only: bool,
        
        /// Output format
        #[arg(long, default_value = "console")]
        format: String,
        
        /// CI/CD mode (non-interactive)
        #[arg(long)]
        ci_mode: bool,
        
        /// Path to hygiene configuration file
        #[arg(long)]
        config: Option<PathBuf>,
        
        /// Maximum number of violations allowed
        #[arg(long)]
        max_violations: Option<usize>,
        
        /// Fail on these severity levels (comma-separated: error,warning,info)
        #[arg(long, default_value = "error")]
        fail_on: String,
    },
    
    /// Generate workflow configurations
    Generate {
        /// Generate GitHub Actions workflow
        #[arg(long)]
        github_actions: bool,
        
        /// Generate GitLab CI configuration
        #[arg(long)]
        gitlab_ci: bool,
        
        /// Generate pre-commit configuration
        #[arg(long)]
        pre_commit: bool,
        
        /// Output directory
        #[arg(long, default_value = ".")]
        output: PathBuf,
    },
    
    /// Show workflow status and configuration
    Status,
    
    /// Run hygiene check (internal command for git hooks)
    #[command(hide = true)]
    RunHygieneCheck {
        /// Only check staged files
        #[arg(long)]
        staged_only: bool,
    },
}

impl WorkflowCommand {
    /// Execute the workflow command
    pub async fn execute(&self) -> Result<()> {
        match &self.subcommand {
            WorkflowSubcommand::Install { git_hooks, ci_cd, config } => {
                self.install_workflow(*git_hooks, *ci_cd, config.clone()).await
            }
            WorkflowSubcommand::Uninstall { git_hooks } => {
                self.uninstall_workflow(*git_hooks).await
            }
            WorkflowSubcommand::Check { 
                staged_only, format, ci_mode, config, max_violations, fail_on 
            } => {
                self.run_hygiene_check(
                    *staged_only, 
                    format, 
                    *ci_mode, 
                    config.clone(), 
                    *max_violations, 
                    fail_on
                ).await
            }
            WorkflowSubcommand::Generate { 
                github_actions, gitlab_ci, pre_commit, output 
            } => {
                self.generate_configurations(*github_actions, *gitlab_ci, *pre_commit, output).await
            }
            WorkflowSubcommand::Status => {
                self.show_status().await
            }
            WorkflowSubcommand::RunHygieneCheck { staged_only } => {
                self.run_internal_hygiene_check(*staged_only).await
            }
        }
    }

    /// Install workflow integrations
    async fn install_workflow(&self, git_hooks: bool, ci_cd: bool, config_path: Option<PathBuf>) -> Result<()> {
        info!("Installing Zeke workflow integrations");

        let workflow_config = WorkflowConfig {
            git_hooks_enabled: git_hooks,
            ci_cd_enabled: ci_cd,
            hygiene_config_path: config_path,
            ..Default::default()
        };

        let manager = WorkflowManager::new(workflow_config).await
            .context("Failed to create workflow manager")?;

        if git_hooks {
            manager.install_git_hooks().await
                .context("Failed to install git hooks")?;
            println!("✅ Git hooks installed successfully");
        }

        if ci_cd {
            let project_root = std::env::current_dir()
                .context("Failed to get current directory")?;
            manager.generate_ci_cd_configs(&project_root).await
                .context("Failed to generate CI/CD configurations")?;
            println!("✅ CI/CD configurations generated successfully");
        }

        println!("\n🎉 Workflow integration setup complete!");
        println!("\nNext steps:");
        println!("1. Review generated configuration files");
        println!("2. Customize hygiene rules in .zeke/hygiene.toml (if needed)");
        println!("3. Test the integration with: zeke workflow check");

        Ok(())
    }

    /// Uninstall workflow integrations
    async fn uninstall_workflow(&self, git_hooks: bool) -> Result<()> {
        info!("Uninstalling Zeke workflow integrations");

        if git_hooks {
            let config = WorkflowConfig::default();
            let manager = WorkflowManager::new(config).await
                .context("Failed to create workflow manager")?;
            
            manager.uninstall_git_hooks().await
                .context("Failed to uninstall git hooks")?;
            println!("✅ Git hooks uninstalled successfully");
        }

        println!("🧹 Workflow integrations removed");
        Ok(())
    }

    /// Run hygiene check
    async fn run_hygiene_check(
        &self,
        staged_only: bool,
        format_str: &str,
        ci_mode: bool,
        config_path: Option<PathBuf>,
        max_violations: Option<usize>,
        fail_on: &str,
    ) -> Result<()> {
        let format: OutputFormat = format_str.parse()
            .with_context(|| format!("Invalid output format: {}", format_str))?;

        let fail_on_severities = self.parse_severities(fail_on)
            .context("Failed to parse fail-on severities")?;

        let workflow_config = WorkflowConfig {
            hygiene_config_path: config_path,
            max_violations,
            fail_on_severities,
            ..Default::default()
        };

        let manager = WorkflowManager::new(workflow_config).await
            .context("Failed to create workflow manager")?;

        let result = manager.run_hygiene_check(staged_only, format).await
            .context("Failed to run hygiene check")?;

        if !result.success {
            if let Some(reason) = &result.failure_reason {
                error!("Hygiene check failed: {}", reason);
            }
            if ci_mode {
                std::process::exit(1);
            } else {
                anyhow::bail!("Hygiene check failed");
            }
        }

        if !ci_mode && !result.violations.is_empty() {
            println!("\n💡 Tip: Use 'zeke workflow check --help' to see formatting options");
        }

        Ok(())
    }

    /// Generate workflow configurations
    async fn generate_configurations(
        &self,
        github_actions: bool,
        gitlab_ci: bool,
        pre_commit: bool,
        output_dir: &PathBuf,
    ) -> Result<()> {
        info!("Generating workflow configurations");

        let config = WorkflowConfig::default();
        let manager = WorkflowManager::new(config).await
            .context("Failed to create workflow manager")?;

        if github_actions || gitlab_ci {
            manager.generate_ci_cd_configs(output_dir).await
                .context("Failed to generate CI/CD configurations")?;
            println!("✅ CI/CD configurations generated");
        }

        if pre_commit {
            self.generate_pre_commit_config(output_dir).await
                .context("Failed to generate pre-commit configuration")?;
            println!("✅ Pre-commit configuration generated");
        }

        Ok(())
    }

    /// Show workflow status
    async fn show_status(&self) -> Result<()> {
        println!("🔧 Zeke Workflow Integration Status");
        println!("====================================");

        // Check git repository
        let git_dir = self.find_git_directory();
        if let Some(git_dir) = git_dir {
            println!("📁 Git repository: {}", git_dir.parent().unwrap().display());
            
            // Check hooks
            let hooks_dir = git_dir.join("hooks");
            let pre_commit = hooks_dir.join("pre-commit");
            let commit_msg = hooks_dir.join("commit-msg");
            
            println!("🪝 Git hooks:");
            println!("   pre-commit: {}", if pre_commit.exists() { "✅ Installed" } else { "❌ Not installed" });
            println!("   commit-msg: {}", if commit_msg.exists() { "✅ Installed" } else { "❌ Not installed" });
        } else {
            println!("📁 Git repository: ❌ Not found");
        }

        // Check CI/CD files
        println!("\n🚀 CI/CD configurations:");
        println!("   GitHub Actions: {}", if std::path::Path::new(".github/workflows/zeke-hygiene.yml").exists() {
            "✅ Configured"
        } else {
            "❌ Not configured"
        });
        println!("   GitLab CI: {}", if std::path::Path::new(".gitlab-ci.yml").exists() {
            "✅ Configured"
        } else {
            "❌ Not configured"
        });

        // Check configuration files
        println!("\n⚙️  Configuration files:");
        let hygiene_config_paths = [
            ".zeke/hygiene.toml",
            "zeke-hygiene.toml",
            "hygiene.toml",
        ];
        
        let mut config_found = false;
        for path in &hygiene_config_paths {
            if std::path::Path::new(path).exists() {
                println!("   {}: ✅ Found", path);
                config_found = true;
            }
        }
        
        if !config_found {
            println!("   Hygiene config: ❌ Using defaults");
        }

        println!("\n📊 Quick hygiene check:");
        let config = WorkflowConfig::default();
        match WorkflowManager::new(config).await {
            Ok(manager) => {
                match manager.run_hygiene_check(false, crate::workflow::OutputFormat::Console).await {
                    Ok(result) => {
                        if result.success {
                            println!("   Status: ✅ All checks passed");
                        } else {
                            println!("   Status: ⚠️  {} violation(s) found", result.violations.len());
                        }
                    }
                    Err(e) => {
                        println!("   Status: ❌ Check failed: {}", e);
                    }
                }
            }
            Err(e) => {
                println!("   Status: ❌ Manager creation failed: {}", e);
            }
        }

        Ok(())
    }

    /// Internal hygiene check for git hooks
    async fn run_internal_hygiene_check(&self, staged_only: bool) -> Result<()> {
        let config = WorkflowConfig::default();
        let manager = WorkflowManager::new(config).await
            .context("Failed to create workflow manager")?;

        let result = manager.run_hygiene_check(staged_only, OutputFormat::Console).await
            .context("Failed to run hygiene check")?;

        if !result.success {
            std::process::exit(1);
        }

        Ok(())
    }

    /// Generate pre-commit configuration file
    async fn generate_pre_commit_config(&self, output_dir: &PathBuf) -> Result<()> {
        let config_path = output_dir.join(".pre-commit-config.yaml");
        
        let config_content = r#"# Pre-commit configuration for Zeke
# See https://pre-commit.com for more information
repos:
  - repo: local
    hooks:
      - id: zeke-hygiene
        name: Zeke Hygiene Check
        entry: zeke workflow run-hygiene-check --staged-only
        language: system
        files: \.(rs|ts|js|jsx|tsx|py)$
        pass_filenames: false
        stages: [commit]
      
  - repo: https://github.com/pre-commit/pre-commit-hooks
    rev: v4.4.0
    hooks:
      - id: trailing-whitespace
      - id: end-of-file-fixer
      - id: check-yaml
      - id: check-toml
      - id: check-json
"#;

        tokio::fs::write(&config_path, config_content).await
            .context("Failed to write pre-commit configuration")?;

        println!("📄 Pre-commit configuration created at: {}", config_path.display());
        println!("   To use it, install pre-commit: pip install pre-commit");
        println!("   Then run: pre-commit install");

        Ok(())
    }

    /// Parse severity levels from comma-separated string
    fn parse_severities(&self, fail_on: &str) -> Result<Vec<RuleSeverity>> {
        let mut severities = Vec::new();
        
        for severity_str in fail_on.split(',') {
            let severity = match severity_str.trim().to_lowercase().as_str() {
                "error" => RuleSeverity::Error,
                "warning" => RuleSeverity::Warning,
                "info" => RuleSeverity::Info,
                other => anyhow::bail!("Invalid severity level: {}. Valid levels: error, warning, info", other),
            };
            severities.push(severity);
        }
        
        Ok(severities)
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
}