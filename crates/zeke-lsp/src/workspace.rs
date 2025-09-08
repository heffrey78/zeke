//! Workspace management for multi-folder projects

use std::collections::HashMap;
use std::path::PathBuf;
use url::Url;
use crate::{Error, Result};

/// Workspace folder information
#[derive(Debug, Clone)]
pub struct WorkspaceFolder {
    /// Folder URI
    pub uri: Url,
    /// Display name
    pub name: String,
    /// Root path
    pub path: PathBuf,
}

/// Manages LSP workspace with support for multi-folder projects
pub struct WorkspaceManager {
    /// Active workspace folders
    folders: HashMap<Url, WorkspaceFolder>,
}

impl WorkspaceManager {
    /// Create a new workspace manager
    pub fn new() -> Self {
        Self {
            folders: HashMap::new(),
        }
    }

    /// Add a workspace folder
    pub async fn add_folder(&mut self, uri: Url, name: String) {
        let path = PathBuf::from(uri.path());
        let folder = WorkspaceFolder {
            uri: uri.clone(),
            name,
            path,
        };
        
        self.folders.insert(uri.clone(), folder);
        tracing::info!("Added workspace folder: {}", uri);
    }

    /// Remove a workspace folder
    pub async fn remove_folder(&mut self, uri: &Url) {
        if self.folders.remove(uri).is_some() {
            tracing::info!("Removed workspace folder: {}", uri);
        }
    }

    /// Get all workspace folders
    pub fn folders(&self) -> &HashMap<Url, WorkspaceFolder> {
        &self.folders
    }

    /// Find the workspace folder containing a given URI
    pub fn find_folder_for(&self, uri: &Url) -> Option<&WorkspaceFolder> {
        let path = uri.path();
        
        // Find the folder with the longest matching path prefix
        self.folders.values()
            .filter(|folder| path.starts_with(folder.uri.path()))
            .max_by_key(|folder| folder.uri.path().len())
    }

    /// Check if a URI is within any workspace folder
    pub fn contains(&self, uri: &Url) -> bool {
        self.find_folder_for(uri).is_some()
    }

    /// Get configuration paths for a workspace
    /// Returns possible locations for zeke configuration files
    pub fn config_paths_for(&self, uri: &Url) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        
        if let Some(folder) = self.find_folder_for(uri) {
            // Workspace-specific config
            paths.push(folder.path.join(".zeke").join("hygiene.toml"));
            paths.push(folder.path.join(".zeke").join("lsp.toml"));
            paths.push(folder.path.join("zeke.toml"));
        }
        
        // Global fallbacks
        if let Ok(home) = std::env::var("HOME") {
            let home_path = PathBuf::from(home);
            paths.push(home_path.join(".config").join("zeke").join("hygiene.toml"));
            paths.push(home_path.join(".zeke").join("hygiene.toml"));
        }
        
        paths
    }

    /// Check if the workspace is empty
    pub fn is_empty(&self) -> bool {
        self.folders.is_empty()
    }

    /// Get workspace root (first folder if multiple)
    pub fn root(&self) -> Option<&WorkspaceFolder> {
        self.folders.values().next()
    }

    /// Scan workspace for relevant source files
    pub async fn scan_source_files(&self) -> Result<Vec<Url>> {
        let mut files = Vec::new();
        
        for folder in self.folders.values() {
            let folder_files = self.scan_folder_files(&folder.path).await?;
            files.extend(folder_files);
        }
        
        Ok(files)
    }

    /// Scan a single folder for source files
    async fn scan_folder_files(&self, path: &PathBuf) -> Result<Vec<Url>> {
        let mut files = Vec::new();
        
        if !path.exists() {
            return Ok(files);
        }

        // Supported file extensions
        let extensions = ["rs", "ts", "tsx", "js", "jsx"];
        
        // Use walkdir for recursive directory traversal
        for entry in walkdir::WalkDir::new(path)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                if let Some(ext) = entry.path().extension() {
                    if extensions.contains(&ext.to_string_lossy().as_ref()) {
                        // Skip common ignore patterns
                        let path_str = entry.path().to_string_lossy();
                        if self.should_ignore_path(&path_str) {
                            continue;
                        }
                        
                        if let Ok(uri) = Url::from_file_path(entry.path()) {
                            files.push(uri);
                        }
                    }
                }
            }
        }
        
        Ok(files)
    }

    /// Check if a path should be ignored
    fn should_ignore_path(&self, path: &str) -> bool {
        let ignore_patterns = [
            "/target/",
            "/node_modules/", 
            "/.git/",
            "/dist/",
            "/build/",
            "/.next/",
            "/coverage/",
            "/tmp/",
            "/temp/",
        ];
        
        ignore_patterns.iter().any(|pattern| path.contains(pattern))
    }
}

impl Default for WorkspaceManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;

    #[tokio::test]
    async fn test_workspace_creation() {
        let workspace = WorkspaceManager::new();
        assert!(workspace.is_empty());
        assert!(workspace.root().is_none());
    }

    #[tokio::test]
    async fn test_add_remove_folder() {
        let mut workspace = WorkspaceManager::new();
        let uri = Url::parse("file:///test/project").unwrap();
        
        workspace.add_folder(uri.clone(), "test".to_string()).await;
        assert!(!workspace.is_empty());
        assert!(workspace.contains(&uri));
        
        workspace.remove_folder(&uri).await;
        assert!(workspace.is_empty());
    }

    #[tokio::test]
    async fn test_find_folder_for() {
        let mut workspace = WorkspaceManager::new();
        
        let root_uri = Url::parse("file:///project").unwrap();
        let sub_uri = Url::parse("file:///project/src/main.rs").unwrap();
        let outside_uri = Url::parse("file:///other/file.rs").unwrap();
        
        workspace.add_folder(root_uri.clone(), "project".to_string()).await;
        
        assert!(workspace.find_folder_for(&sub_uri).is_some());
        assert!(workspace.find_folder_for(&outside_uri).is_none());
    }

    #[tokio::test]
    async fn test_config_paths() {
        let mut workspace = WorkspaceManager::new();
        let uri = Url::parse("file:///project").unwrap();
        let file_uri = Url::parse("file:///project/src/main.rs").unwrap();
        
        workspace.add_folder(uri, "project".to_string()).await;
        
        let paths = workspace.config_paths_for(&file_uri);
        assert!(!paths.is_empty());
        
        // Should include workspace-specific paths
        assert!(paths.iter().any(|p| p.to_string_lossy().contains("project/.zeke")));
    }

    #[test]
    fn test_ignore_patterns() {
        let workspace = WorkspaceManager::new();
        
        assert!(workspace.should_ignore_path("/project/target/debug/main.rs"));
        assert!(workspace.should_ignore_path("/project/node_modules/lib/index.js"));
        assert!(workspace.should_ignore_path("/project/.git/hooks/pre-commit"));
        assert!(!workspace.should_ignore_path("/project/src/main.rs"));
    }
}