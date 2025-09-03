//! CLI commands for anchor token management

use anyhow::{anyhow, Result};
use clap::{Args, Subcommand};
use std::fs;
use std::path::PathBuf;
use zeke_ast::anchor_token_manager::AnchorTokenManager;
// Note: Config will be implemented in zeke-core later
// For now, using a placeholder type
pub struct Config;

impl Config {
    pub fn new() -> Self {
        Self
    }
}

/// Anchor token management commands
#[derive(Debug, Args)]
pub struct AnchorCommand {
    #[command(subcommand)]
    pub action: AnchorAction,
}

#[derive(Debug, Subcommand)]
pub enum AnchorAction {
    /// Generate anchor tokens for source files
    Generate(GenerateArgs),
    /// Validate existing anchor tokens
    Validate(ValidateArgs),
    /// Update anchor tokens when code changes
    Update(UpdateArgs),
    /// Strip anchor tokens from source files
    Strip(StripArgs),
    /// Show statistics about anchor tokens
    Stats(StatsArgs),
}

#[derive(Debug, Args)]
pub struct GenerateArgs {
    /// Source files or directories to process
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,

    /// File patterns to include (e.g., "*.ts", "*.rs")
    #[arg(short, long)]
    pub include: Vec<String>,

    /// File patterns to exclude
    #[arg(short, long)]
    pub exclude: Vec<String>,

    /// Output directory for generated files (default: in-place)
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Dry run - show what would be generated without writing files
    #[arg(short, long)]
    pub dry_run: bool,

    /// Force generation even if tokens already exist
    #[arg(short, long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// Source files or directories to validate
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,

    /// File patterns to include
    #[arg(short, long)]
    pub include: Vec<String>,

    /// File patterns to exclude  
    #[arg(short, long)]
    pub exclude: Vec<String>,

    /// Show detailed validation results
    #[arg(short, long)]
    pub verbose: bool,

    /// Exit with error if validation fails
    #[arg(long)]
    pub strict: bool,
}

#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// Source files or directories to update
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,

    /// File patterns to include
    #[arg(short, long)]
    pub include: Vec<String>,

    /// File patterns to exclude
    #[arg(short, long)]
    pub exclude: Vec<String>,

    /// Dry run - show what would be updated
    #[arg(short, long)]
    pub dry_run: bool,

    /// Update strategy for version increments
    #[arg(long, default_value = "patch")]
    pub version_strategy: VersionStrategy,
}

#[derive(Debug, Args)]
pub struct StripArgs {
    /// Source files or directories to strip tokens from
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,

    /// File patterns to include
    #[arg(short, long)]
    pub include: Vec<String>,

    /// File patterns to exclude
    #[arg(short, long)]
    pub exclude: Vec<String>,

    /// Output directory for stripped files (default: in-place)
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Dry run - show what would be stripped
    #[arg(short, long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct StatsArgs {
    /// Source files or directories to analyze
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,

    /// File patterns to include
    #[arg(short, long)]
    pub include: Vec<String>,

    /// File patterns to exclude
    #[arg(short, long)]
    pub exclude: Vec<String>,

    /// Output format
    #[arg(short, long, default_value = "table")]
    pub format: OutputFormat,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum VersionStrategy {
    Patch,
    Minor,
    Major,
    Auto,
}

#[derive(Debug, Clone, clap::ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
    Yaml,
    Csv,
}

impl AnchorCommand {
    /// Execute the anchor command
    pub async fn execute(&self, config: &Config) -> Result<()> {
        match &self.action {
            AnchorAction::Generate(args) => self.generate(config, args).await,
            AnchorAction::Validate(args) => self.validate(config, args).await,
            AnchorAction::Update(args) => self.update(config, args).await,
            AnchorAction::Strip(args) => self.strip(config, args).await,
            AnchorAction::Stats(args) => self.stats(config, args).await,
        }
    }

    async fn generate(&self, config: &Config, args: &GenerateArgs) -> Result<()> {
        println!("🔗 Generating anchor tokens...");

        let file_paths = self.collect_files(&args.paths, &args.include, &args.exclude)?;
        if file_paths.is_empty() {
            println!("No files found matching criteria");
            return Ok(());
        }

        let mut manager = AnchorTokenManager::new()?;
        let mut total_generated = 0;
        let mut files_processed = 0;

        for file_path in &file_paths {
            if !args.force && self.has_existing_tokens(file_path)? {
                println!("⏭️  Skipping {} (already has tokens, use --force to override)", file_path.display());
                continue;
            }

            let source = fs::read_to_string(file_path)?;
            let result = manager.process_file(file_path, &source)?;

            if !result.new_tokens.is_empty() || !result.updated_tokens.is_empty() {
                if !args.dry_run {
                    // Generate updated source with tokens
                    let all_tokens: Vec<_> = result.all_tokens().into_iter().cloned().collect();
                    let updated_source = manager.generate_updated_source(&source, &all_tokens)?;
                    
                    let output_path = if let Some(output_dir) = &args.output {
                        output_dir.join(file_path.file_name().unwrap())
                    } else {
                        file_path.clone()
                    };

                    fs::write(&output_path, updated_source)?;
                    println!("✅ Generated tokens for {}", file_path.display());
                } else {
                    println!("🔍 Would generate tokens for {}", file_path.display());
                }

                total_generated += result.new_tokens.len() + result.updated_tokens.len();
                files_processed += 1;
            }

            // Show validation issues if any
            if result.has_issues() {
                println!("⚠️  {} has validation issues", file_path.display());
            }
        }

        println!("\n📊 Summary:");
        println!("  Files processed: {}", files_processed);
        println!("  Tokens generated: {}", total_generated);
        if args.dry_run {
            println!("  (Dry run - no files modified)");
        }

        Ok(())
    }

    async fn validate(&self, config: &Config, args: &ValidateArgs) -> Result<()> {
        println!("🔍 Validating anchor tokens...");

        let file_paths = self.collect_files(&args.paths, &args.include, &args.exclude)?;
        if file_paths.is_empty() {
            println!("No files found matching criteria");
            return Ok(());
        }

        let sources: Result<Vec<_>, _> = file_paths.iter()
            .map(|path| fs::read_to_string(path))
            .collect();
        let sources = sources?;

        let mut manager = AnchorTokenManager::new()?;
        let batch_result = manager.process_files(&file_paths, &sources)?;

        let mut total_errors = 0;
        let mut total_warnings = 0;

        // Show per-file results
        for result in &batch_result.file_results {
            if result.has_issues() {
                println!("\n📁 {}", result.file_path.display());
                
                if args.verbose {
                    // Show detailed validation issues
                    if !result.source_validation_issues.is_empty() {
                        println!("  Source validation issues:");
                        for issue in &result.source_validation_issues {
                            println!("    {:?}: {} - {}", issue.severity, issue.message, issue.details);
                        }
                    }
                }
                
                let file_errors = result.validation_summary.total_error_count() + 
                    result.source_validation_issues.iter()
                        .filter(|i| matches!(i.severity, zeke_ast::anchor_token_validator::ValidationSeverity::Error))
                        .count();
                let file_warnings = result.validation_summary.total_warning_count() + 
                    result.source_validation_issues.iter()
                        .filter(|i| matches!(i.severity, zeke_ast::anchor_token_validator::ValidationSeverity::Warning))
                        .count();

                if file_errors > 0 {
                    println!("  ❌ {} errors", file_errors);
                    total_errors += file_errors;
                }
                if file_warnings > 0 {
                    println!("  ⚠️  {} warnings", file_warnings);
                    total_warnings += file_warnings;
                }
            } else {
                if args.verbose {
                    println!("✅ {}", result.file_path.display());
                }
            }
        }

        // Show global issues
        if !batch_result.global_issues.is_empty() {
            println!("\n🌍 Global Issues:");
            for issue in &batch_result.global_issues {
                println!("  {:?}: {} - {}", issue.severity, issue.message, issue.details);
            }
        }

        println!("\n📊 Validation Summary:");
        println!("  Files checked: {}", file_paths.len());
        println!("  Total errors: {}", total_errors);
        println!("  Total warnings: {}", total_warnings);

        if total_errors > 0 && args.strict {
            return Err(anyhow!("Validation failed with {} errors", total_errors));
        }

        if total_errors == 0 && total_warnings == 0 {
            println!("✅ All anchor tokens are valid!");
        }

        Ok(())
    }

    async fn update(&self, config: &Config, args: &UpdateArgs) -> Result<()> {
        println!("🔄 Updating anchor tokens...");

        let file_paths = self.collect_files(&args.paths, &args.include, &args.exclude)?;
        if file_paths.is_empty() {
            println!("No files found matching criteria");
            return Ok(());
        }

        let mut manager = AnchorTokenManager::new()?;
        let mut total_updated = 0;
        let mut files_processed = 0;

        for file_path in &file_paths {
            let source = fs::read_to_string(file_path)?;
            let result = manager.process_file(file_path, &source)?;

            if !result.updated_tokens.is_empty() {
                if !args.dry_run {
                    let all_tokens: Vec<_> = result.all_tokens().into_iter().cloned().collect();
                    let updated_source = manager.generate_updated_source(&source, &all_tokens)?;
                    fs::write(file_path, updated_source)?;
                    println!("✅ Updated tokens in {}", file_path.display());
                } else {
                    println!("🔍 Would update tokens in {}", file_path.display());
                }

                total_updated += result.updated_tokens.len();
                files_processed += 1;
            }
        }

        println!("\n📊 Update Summary:");
        println!("  Files processed: {}", files_processed);
        println!("  Tokens updated: {}", total_updated);
        if args.dry_run {
            println!("  (Dry run - no files modified)");
        }

        Ok(())
    }

    async fn strip(&self, config: &Config, args: &StripArgs) -> Result<()> {
        println!("✂️  Stripping anchor tokens...");

        let file_paths = self.collect_files(&args.paths, &args.include, &args.exclude)?;
        if file_paths.is_empty() {
            println!("No files found matching criteria");
            return Ok(());
        }

        let manager = AnchorTokenManager::new()?;
        let mut files_processed = 0;

        for file_path in &file_paths {
            let source = fs::read_to_string(file_path)?;
            let stripped_source = manager.strip_anchor_tokens(&source);

            if stripped_source != source {
                if !args.dry_run {
                    let output_path = if let Some(output_dir) = &args.output {
                        output_dir.join(file_path.file_name().unwrap())
                    } else {
                        file_path.clone()
                    };

                    fs::write(&output_path, stripped_source)?;
                    println!("✅ Stripped tokens from {}", file_path.display());
                } else {
                    println!("🔍 Would strip tokens from {}", file_path.display());
                }
                files_processed += 1;
            }
        }

        println!("\n📊 Strip Summary:");
        println!("  Files processed: {}", files_processed);
        if args.dry_run {
            println!("  (Dry run - no files modified)");
        }

        Ok(())
    }

    async fn stats(&self, config: &Config, args: &StatsArgs) -> Result<()> {
        println!("📈 Analyzing anchor token statistics...");

        let file_paths = self.collect_files(&args.paths, &args.include, &args.exclude)?;
        if file_paths.is_empty() {
            println!("No files found matching criteria");
            return Ok(());
        }

        let sources: Result<Vec<_>, _> = file_paths.iter()
            .map(|path| fs::read_to_string(path))
            .collect();
        let sources = sources?;

        let mut manager = AnchorTokenManager::new()?;
        let batch_result = manager.process_files(&file_paths, &sources)?;
        let batch_stats = batch_result.get_summary_statistics();

        match args.format {
            OutputFormat::Table => {
                println!("\n📊 Anchor Token Statistics");
                println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
                println!("Total Files:           {}", batch_stats.total_files);
                println!("Files with Issues:     {}", batch_stats.files_with_issues);
                println!("Existing Tokens:       {}", batch_stats.total_existing_tokens);
                println!("New Tokens:            {}", batch_stats.total_new_tokens);
                println!("Updated Tokens:        {}", batch_stats.total_updated_tokens);
                println!("Anchorable Elements:   {}", batch_stats.total_anchorable_elements);
                println!("Global Issues:         {}", batch_stats.total_global_issues);
                
                // Token type breakdown
                let stats = manager.get_statistics();
                if !stats.by_type.is_empty() {
                    println!("\n🏷️  Token Types:");
                    for (token_type, count) in &stats.by_type {
                        println!("  {:?}: {}", token_type, count);
                    }
                }
            },
            OutputFormat::Json => {
                let json_stats = serde_json::to_string_pretty(&serde_json::json!({
                    "total_files": batch_stats.total_files,
                    "files_with_issues": batch_stats.files_with_issues,
                    "total_existing_tokens": batch_stats.total_existing_tokens,
                    "total_new_tokens": batch_stats.total_new_tokens,
                    "total_updated_tokens": batch_stats.total_updated_tokens,
                    "total_anchorable_elements": batch_stats.total_anchorable_elements,
                    "total_global_issues": batch_stats.total_global_issues,
                }))?;
                println!("{}", json_stats);
            },
            _ => {
                println!("Output format {:?} not yet implemented", args.format);
            }
        }

        Ok(())
    }

    /// Collect files matching the given patterns
    fn collect_files(&self, paths: &[PathBuf], include: &[String], exclude: &[String]) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        
        for path in paths {
            if path.is_file() {
                if self.matches_patterns(&path, include, exclude) {
                    files.push(path.clone());
                }
            } else if path.is_dir() {
                self.collect_from_directory(&path, include, exclude, &mut files)?;
            }
        }
        
        Ok(files)
    }

    /// Recursively collect files from directory
    fn collect_from_directory(&self, dir: &PathBuf, include: &[String], exclude: &[String], files: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_file() {
                if self.matches_patterns(&path, include, exclude) {
                    files.push(path);
                }
            } else if path.is_dir() {
                self.collect_from_directory(&path, include, exclude, files)?;
            }
        }
        Ok(())
    }

    /// Check if file matches include/exclude patterns
    fn matches_patterns(&self, path: &PathBuf, include: &[String], exclude: &[String]) -> bool {
        let file_name = path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");

        // If include patterns specified, file must match at least one
        if !include.is_empty() {
            let matches_include = include.iter().any(|pattern| {
                // Simple glob matching (could be enhanced with proper glob library)
                if pattern.starts_with("*.") {
                    let ext = &pattern[2..];
                    file_name.ends_with(ext)
                } else {
                    file_name.contains(pattern)
                }
            });
            if !matches_include {
                return false;
            }
        } else {
            // Default include patterns for supported languages
            let default_extensions = [".ts", ".tsx", ".rs", ".js", ".jsx"];
            if !default_extensions.iter().any(|ext| file_name.ends_with(ext)) {
                return false;
            }
        }

        // Check exclude patterns
        for pattern in exclude {
            if pattern.starts_with("*.") {
                let ext = &pattern[2..];
                if file_name.ends_with(ext) {
                    return false;
                }
            } else if file_name.contains(pattern) {
                return false;
            }
        }

        true
    }

    /// Check if file already has anchor tokens
    fn has_existing_tokens(&self, file_path: &PathBuf) -> Result<bool> {
        let source = fs::read_to_string(file_path)?;
        Ok(source.contains("//@@") && source.contains("@@"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;

    #[test]
    fn test_matches_patterns() {
        let cmd = AnchorCommand {
            action: AnchorAction::Stats(StatsArgs {
                paths: vec![],
                include: vec!["*.ts".to_string()],
                exclude: vec!["*.test.ts".to_string()],
                format: OutputFormat::Table,
            })
        };

        // Should match TypeScript files
        assert!(cmd.matches_patterns(&PathBuf::from("test.ts"), &["*.ts".to_string()], &[]));
        
        // Should not match excluded test files
        assert!(!cmd.matches_patterns(&PathBuf::from("test.test.ts"), &["*.ts".to_string()], &["*.test.ts".to_string()]));
        
        // Should not match non-TypeScript files
        assert!(!cmd.matches_patterns(&PathBuf::from("test.py"), &["*.ts".to_string()], &[]));
    }

    #[test]
    fn test_has_existing_tokens() {
        let temp_dir = TempDir::new().unwrap();
        
        // File with tokens
        let file_with_tokens = temp_dir.path().join("with_tokens.ts");
        fs::write(&file_with_tokens, "//@@FUNCTION:test:v1.0.0@@\nfunction test() {}\n//@@END:test@@").unwrap();
        
        // File without tokens
        let file_without_tokens = temp_dir.path().join("without_tokens.ts");
        fs::write(&file_without_tokens, "function test() {}").unwrap();

        let cmd = AnchorCommand {
            action: AnchorAction::Stats(StatsArgs {
                paths: vec![],
                include: vec![],
                exclude: vec![],
                format: OutputFormat::Table,
            })
        };

        assert!(cmd.has_existing_tokens(&file_with_tokens).unwrap());
        assert!(!cmd.has_existing_tokens(&file_without_tokens).unwrap());
    }
}