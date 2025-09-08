//! Real-time hygiene analysis engine for LSP

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use url::Url;
use zeke_hygiene::{HygieneAnalyzer, violations::HygieneViolation, analyzer::AnalysisContext};
use zeke_ast::language::Language;

use crate::{Error, Result};
use crate::config::LspConfigManager;

/// Cache entry for analysis results
#[derive(Debug, Clone)]
struct AnalysisCache {
    content_hash: u64,
    violations: Vec<HygieneViolation>,
    timestamp: std::time::Instant,
}

/// Real-time analyzer that provides incremental hygiene checking
pub struct RealtimeAnalyzer {
    /// Configuration manager
    config_manager: Arc<RwLock<LspConfigManager>>,
    /// Analysis result cache
    cache: Arc<RwLock<HashMap<Url, AnalysisCache>>>,
    /// Active hygiene analyzer
    hygiene_analyzer: Arc<RwLock<HygieneAnalyzer>>,
}

impl RealtimeAnalyzer {
    /// Create a new real-time analyzer
    pub fn new(config_manager: Arc<RwLock<LspConfigManager>>) -> Result<Self> {
        // Create hygiene analyzer with default language (Rust)
        // TODO: Detect language from file extension
        let hygiene_analyzer = Arc::new(RwLock::new(
            HygieneAnalyzer::new(Language::Rust)
        ));

        Ok(Self {
            config_manager,
            cache: Arc::new(RwLock::new(HashMap::new())),
            hygiene_analyzer,
        })
    }

    /// Analyze content and return hygiene violations
    pub async fn analyze_content(&self, uri: &Url, content: &str) -> Result<Vec<HygieneViolation>> {
        let content_hash = self.calculate_content_hash(content);
        
        // Check cache first
        {
            let cache = self.cache.read().await;
            if let Some(cached) = cache.get(uri) {
                if cached.content_hash == content_hash {
                    // Check if cache is still valid (not too old)
                    let _config = self.config_manager.read().await;
                    let cache_ttl = std::time::Duration::from_secs(300); // 5 minutes
                    
                    if cached.timestamp.elapsed() < cache_ttl {
                        tracing::debug!("Using cached analysis for {}", uri);
                        return Ok(cached.violations.clone());
                    }
                }
            }
        }

        // Perform fresh analysis
        let violations = self.analyze_fresh(uri, content).await?;

        // Update cache
        {
            let mut cache = self.cache.write().await;
            cache.insert(uri.clone(), AnalysisCache {
                content_hash,
                violations: violations.clone(),
                timestamp: std::time::Instant::now(),
            });
        }

        tracing::debug!("Analyzed {} and found {} violations", uri, violations.len());
        Ok(violations)
    }

    /// Perform fresh analysis without cache
    async fn analyze_fresh(&self, uri: &Url, content: &str) -> Result<Vec<HygieneViolation>> {
        // Determine language from file extension
        let language = self.detect_language(uri)?;
        
        // Create analysis context
        let context = AnalysisContext::new(language)
            .with_file_path(uri.path().to_string());

        // Get hygiene rules from configuration
        let config = self.config_manager.read().await;
        let hygiene_rules = config.hygiene_config_manager().build_hygiene_rules()?;

        // Update analyzer with current context and rules
        {
            let mut analyzer = self.hygiene_analyzer.write().await;
            *analyzer = HygieneAnalyzer::with_context(context)
                .with_rules(hygiene_rules);
        }

        // Perform analysis
        let violations = {
            let analyzer = self.hygiene_analyzer.read().await;
            analyzer.analyze_code(content)?
        };

        Ok(violations)
    }

    /// Detect programming language from URI
    fn detect_language(&self, uri: &Url) -> Result<Language> {
        let path = uri.path();
        
        if let Some(extension) = std::path::Path::new(path).extension() {
            match extension.to_str().unwrap_or("") {
                "rs" => Ok(Language::Rust),
                "ts" | "tsx" => Ok(Language::TypeScript),
                "js" | "jsx" => Ok(Language::JavaScript),
                _ => {
                    tracing::warn!("Unknown file extension for {}, defaulting to Rust", path);
                    Ok(Language::Rust)
                }
            }
        } else {
            tracing::warn!("No file extension for {}, defaulting to Rust", path);
            Ok(Language::Rust)
        }
    }

    /// Calculate hash for content to enable caching
    fn calculate_content_hash(&self, content: &str) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        hasher.finish()
    }

    /// Clear analysis cache
    pub async fn clear_cache(&self) {
        let mut cache = self.cache.write().await;
        cache.clear();
        tracing::info!("Cleared analysis cache");
    }

    /// Clear cache entry for specific URI
    pub async fn clear_cache_for(&self, uri: &Url) {
        let mut cache = self.cache.write().await;
        cache.remove(uri);
        tracing::debug!("Cleared cache for {}", uri);
    }

    /// Get cache statistics
    pub async fn cache_stats(&self) -> (usize, usize) {
        let cache = self.cache.read().await;
        let total_entries = cache.len();
        
        // Count valid (recent) entries
        let valid_entries = cache.values()
            .filter(|entry| entry.timestamp.elapsed() < std::time::Duration::from_secs(300))
            .count();
            
        (total_entries, valid_entries)
    }

    /// Perform incremental analysis on changed content
    /// This is a placeholder for future optimization where we only re-analyze changed functions/structs
    pub async fn analyze_incremental(&self, uri: &Url, _old_content: &str, new_content: &str) -> Result<Vec<HygieneViolation>> {
        // For now, perform full analysis
        // TODO: Implement true incremental analysis using AST diffing
        tracing::debug!("Performing incremental analysis for {} (full analysis for now)", uri);
        self.analyze_content(uri, new_content).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LspConfigManager;
    use url::Url;

    #[tokio::test]
    async fn test_analyzer_creation() {
        let config_manager = Arc::new(RwLock::new(
            LspConfigManager::new().expect("Failed to create config manager")
        ));
        
        let analyzer = RealtimeAnalyzer::new(config_manager);
        assert!(analyzer.is_ok());
    }

    #[tokio::test]
    async fn test_language_detection() {
        let config_manager = Arc::new(RwLock::new(
            LspConfigManager::new().expect("Failed to create config manager")
        ));
        let analyzer = RealtimeAnalyzer::new(config_manager).expect("Failed to create analyzer");
        
        let rust_uri = Url::parse("file:///test.rs").unwrap();
        let ts_uri = Url::parse("file:///test.ts").unwrap();
        let js_uri = Url::parse("file:///test.js").unwrap();
        
        assert!(matches!(analyzer.detect_language(&rust_uri).unwrap(), Language::Rust));
        assert!(matches!(analyzer.detect_language(&ts_uri).unwrap(), Language::TypeScript));
        assert!(matches!(analyzer.detect_language(&js_uri).unwrap(), Language::JavaScript));
    }

    #[tokio::test]
    async fn test_content_hashing() {
        let config_manager = Arc::new(RwLock::new(
            LspConfigManager::new().expect("Failed to create config manager")
        ));
        let analyzer = RealtimeAnalyzer::new(config_manager).expect("Failed to create analyzer");
        
        let content1 = "fn test() {}";
        let content2 = "fn test() {}";
        let content3 = "fn different() {}";
        
        assert_eq!(analyzer.calculate_content_hash(content1), analyzer.calculate_content_hash(content2));
        assert_ne!(analyzer.calculate_content_hash(content1), analyzer.calculate_content_hash(content3));
    }

    #[tokio::test]
    async fn test_cache_operations() {
        let config_manager = Arc::new(RwLock::new(
            LspConfigManager::new().expect("Failed to create config manager")
        ));
        let analyzer = RealtimeAnalyzer::new(config_manager).expect("Failed to create analyzer");
        
        let uri = Url::parse("file:///test.rs").unwrap();
        
        // Initial cache should be empty
        let (total, valid) = analyzer.cache_stats().await;
        assert_eq!(total, 0);
        assert_eq!(valid, 0);
        
        // Clear cache should not fail on empty cache
        analyzer.clear_cache().await;
        analyzer.clear_cache_for(&uri).await;
    }
}