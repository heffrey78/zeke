//! File system watching for workspace changes
//!
//! This module provides intelligent file system monitoring to detect changes
//! in workspace files and trigger appropriate analysis updates.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, mpsc, RwLock, Mutex};
use url::Url;
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tracing::{debug, info, warn, error};

use crate::{Result, Error};
use crate::load_balancer::{LoadBalancer, LoadFeature};
use crate::analyzer::RealtimeAnalyzer;

/// File change event types
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileChangeEvent {
    /// File was created
    Created(Url),
    /// File was modified
    Modified(Url),
    /// File was deleted
    Deleted(Url),
    /// File was renamed
    Renamed { from: Url, to: Url },
}

/// File watcher configuration
#[derive(Debug, Clone)]
pub struct FileWatcherConfig {
    /// Whether to enable file watching
    pub enabled: bool,
    /// Debounce delay for file events (milliseconds)
    pub debounce_delay_ms: u64,
    /// Maximum number of events to buffer
    pub max_event_buffer: usize,
    /// File patterns to watch (globs)
    pub watch_patterns: Vec<String>,
    /// File patterns to ignore (globs)
    pub ignore_patterns: Vec<String>,
    /// Maximum depth for recursive watching
    pub max_watch_depth: usize,
}

impl Default for FileWatcherConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            debounce_delay_ms: 100,
            max_event_buffer: 1000,
            watch_patterns: vec![
                "*.rs".to_string(),
                "*.ts".to_string(),
                "*.tsx".to_string(),
                "*.js".to_string(),
                "*.jsx".to_string(),
                "Cargo.toml".to_string(),
                "package.json".to_string(),
            ],
            ignore_patterns: vec![
                "target/**".to_string(),
                "node_modules/**".to_string(),
                ".git/**".to_string(),
                "*.tmp".to_string(),
                "*.swp".to_string(),
                "*.bak".to_string(),
                ".DS_Store".to_string(),
            ],
            max_watch_depth: 10,
        }
    }
}

/// Debounced file event
#[derive(Debug, Clone)]
struct DebouncedEvent {
    /// The file change event
    event: FileChangeEvent,
    /// When the event was first seen
    first_seen: Instant,
    /// When the event was last updated
    last_updated: Instant,
    /// Number of times this event has been updated
    update_count: usize,
}

/// File system watcher for workspace changes
pub struct FileWatcher {
    /// Configuration
    config: FileWatcherConfig,
    /// Notify watcher instance
    _watcher: Option<RecommendedWatcher>,
    /// Event sender for broadcasting changes
    event_sender: broadcast::Sender<FileChangeEvent>,
    /// Watched directories
    watched_dirs: Arc<RwLock<HashMap<PathBuf, RecursiveMode>>>,
    /// Debounced events by file path
    debounced_events: Arc<Mutex<HashMap<PathBuf, DebouncedEvent>>>,
    /// Background task handle
    debounce_task: Option<tokio::task::JoinHandle<()>>,
    /// Load balancer for throttling under high load
    load_balancer: Option<Arc<Mutex<LoadBalancer>>>,
    /// Real-time analyzer for triggering analysis
    analyzer: Option<Arc<RealtimeAnalyzer>>,
}

impl FileWatcher {
    /// Create a new file watcher
    pub fn new(config: FileWatcherConfig) -> Result<Self> {
        let (event_sender, _) = broadcast::channel(config.max_event_buffer);
        
        Ok(Self {
            config,
            _watcher: None,
            event_sender,
            watched_dirs: Arc::new(RwLock::new(HashMap::new())),
            debounced_events: Arc::new(Mutex::new(HashMap::new())),
            debounce_task: None,
            load_balancer: None,
            analyzer: None,
        })
    }

    /// Set load balancer for throttling
    pub fn set_load_balancer(&mut self, load_balancer: Arc<Mutex<LoadBalancer>>) {
        self.load_balancer = Some(load_balancer);
    }

    /// Set analyzer for triggering analysis
    pub fn set_analyzer(&mut self, analyzer: Arc<RealtimeAnalyzer>) {
        self.analyzer = Some(analyzer);
    }

    /// Start file watching
    pub fn start(&mut self) -> Result<()> {
        if !self.config.enabled {
            info!("File watcher is disabled");
            return Ok(());
        }

        // Create notify watcher
        let event_sender = self.event_sender.clone();
        let debounced_events = self.debounced_events.clone();
        let config = self.config.clone();

        let (tx, mut rx) = mpsc::unbounded_channel();

        let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Err(e) = tx.send(res) {
                error!("Failed to send file system event: {}", e);
            }
        })?;

        // Start event processing task
        let event_sender_clone = event_sender.clone();
        tokio::spawn(async move {
            while let Some(result) = rx.recv().await {
                match result {
                    Ok(event) => {
                        if let Err(e) = Self::process_fs_event(
                            event, 
                            &event_sender_clone, 
                            &debounced_events, 
                            &config
                        ).await {
                            error!("Failed to process file system event: {}", e);
                        }
                    }
                    Err(e) => {
                        error!("File system watcher error: {}", e);
                    }
                }
            }
        });

        self._watcher = Some(watcher);

        // Start debouncing task
        self.start_debounce_task();

        info!("File watcher started successfully");
        Ok(())
    }

    /// Process a file system event
    async fn process_fs_event(
        event: Event,
        event_sender: &broadcast::Sender<FileChangeEvent>,
        debounced_events: &Arc<Mutex<HashMap<PathBuf, DebouncedEvent>>>,
        config: &FileWatcherConfig,
    ) -> Result<()> {
        // Filter events based on patterns
        let relevant_paths: Vec<PathBuf> = event.paths.into_iter()
            .filter(|path| Self::should_watch_path(path, config))
            .collect();

        if relevant_paths.is_empty() {
            return Ok(());
        }

        // Convert to file change events
        let file_events = Self::convert_to_file_events(&event.kind, relevant_paths)?;

        // Add to debounced events
        let now = Instant::now();
        let mut debounced = debounced_events.lock().await;

        for file_event in file_events {
            let path = match &file_event {
                FileChangeEvent::Created(url) |
                FileChangeEvent::Modified(url) |
                FileChangeEvent::Deleted(url) => url.to_file_path().map_err(|_| {
                    Error::Analysis("Failed to convert URL to path".to_string())
                })?,
                FileChangeEvent::Renamed { to, .. } => to.to_file_path().map_err(|_| {
                    Error::Analysis("Failed to convert URL to path".to_string())
                })?,
            };

            let entry = debounced.entry(path).or_insert_with(|| DebouncedEvent {
                event: file_event.clone(),
                first_seen: now,
                last_updated: now,
                update_count: 0,
            });

            entry.event = file_event;
            entry.last_updated = now;
            entry.update_count += 1;
        }

        Ok(())
    }

    /// Check if a path should be watched based on patterns
    fn should_watch_path(path: &Path, config: &FileWatcherConfig) -> bool {
        let path_str = path.to_string_lossy();

        // Check ignore patterns first
        for ignore_pattern in &config.ignore_patterns {
            if glob::Pattern::new(ignore_pattern)
                .map(|p| p.matches(&path_str))
                .unwrap_or(false) 
            {
                return false;
            }
        }

        // Check watch patterns
        if config.watch_patterns.is_empty() {
            return true; // Watch everything if no patterns specified
        }

        for watch_pattern in &config.watch_patterns {
            if glob::Pattern::new(watch_pattern)
                .map(|p| p.matches(&path_str))
                .unwrap_or(false)
            {
                return true;
            }
        }

        false
    }

    /// Convert notify events to file change events
    fn convert_to_file_events(
        event_kind: &EventKind,
        paths: Vec<PathBuf>,
    ) -> Result<Vec<FileChangeEvent>> {
        let mut events = Vec::new();

        match event_kind {
            EventKind::Create(_) => {
                for path in paths {
                    if let Ok(url) = Url::from_file_path(&path) {
                        events.push(FileChangeEvent::Created(url));
                    }
                }
            }
            EventKind::Modify(_) => {
                for path in paths {
                    if let Ok(url) = Url::from_file_path(&path) {
                        events.push(FileChangeEvent::Modified(url));
                    }
                }
            }
            EventKind::Remove(_) => {
                for path in paths {
                    if let Ok(url) = Url::from_file_path(&path) {
                        events.push(FileChangeEvent::Deleted(url));
                    }
                }
            }
            _ => {
                // Handle other events as modifications for now
                for path in paths {
                    if let Ok(url) = Url::from_file_path(&path) {
                        events.push(FileChangeEvent::Modified(url));
                    }
                }
            }
        }

        Ok(events)
    }

    /// Start the debouncing task
    fn start_debounce_task(&mut self) {
        let debounced_events = self.debounced_events.clone();
        let event_sender = self.event_sender.clone();
        let debounce_delay = Duration::from_millis(self.config.debounce_delay_ms);
        let load_balancer = self.load_balancer.clone();
        let analyzer = self.analyzer.clone();

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(50)); // Check every 50ms
            
            loop {
                interval.tick().await;
                
                let now = Instant::now();
                let mut events_to_send = Vec::new();

                // Collect events that are ready to be sent
                {
                    let mut debounced = debounced_events.lock().await;
                    let mut keys_to_remove = Vec::new();

                    for (path, debounced_event) in debounced.iter() {
                        if now.duration_since(debounced_event.last_updated) >= debounce_delay {
                            events_to_send.push(debounced_event.event.clone());
                            keys_to_remove.push(path.clone());
                        }
                    }

                    // Remove processed events
                    for key in keys_to_remove {
                        debounced.remove(&key);
                    }
                }

                // Send events and trigger analysis
                for event in events_to_send {
                    // Check load conditions before processing
                    let should_process = if let Some(load_balancer) = &load_balancer {
                        load_balancer.lock().await.should_enable_feature(LoadFeature::BackgroundAnalysis).await
                    } else {
                        true
                    };

                    if should_process {
                        // Send event to subscribers
                        if let Err(e) = event_sender.send(event.clone()) {
                            debug!("No subscribers for file change event: {}", e);
                        }

                        // Trigger analysis if analyzer is available
                        if let Some(analyzer) = &analyzer {
                            if let Err(e) = Self::handle_file_change(&event, analyzer).await {
                                error!("Failed to handle file change: {}", e);
                            }
                        }
                    } else {
                        debug!("Skipped file change processing due to high load: {:?}", event);
                    }
                }
            }
        });

        self.debounce_task = Some(handle);
    }

    /// Handle a file change event by triggering appropriate analysis
    async fn handle_file_change(
        event: &FileChangeEvent,
        analyzer: &Arc<RealtimeAnalyzer>,
    ) -> Result<()> {
        match event {
            FileChangeEvent::Created(url) | FileChangeEvent::Modified(url) => {
                // For created/modified files, read content and analyze
                if let Ok(path) = url.to_file_path() {
                    if let Ok(content) = tokio::fs::read_to_string(&path).await {
                        debug!("Triggering analysis for modified file: {}", url);
                        if let Err(e) = analyzer.analyze_content(url, &content).await {
                            warn!("Analysis failed for {}: {}", url, e);
                        }
                    }
                }
            }
            FileChangeEvent::Deleted(url) => {
                // For deleted files, clear any cached analysis
                debug!("Clearing cache for deleted file: {}", url);
                analyzer.clear_cache_for(url).await;
            }
            FileChangeEvent::Renamed { from, to } => {
                // For renamed files, clear old cache and analyze new location
                debug!("Handling file rename: {} -> {}", from, to);
                analyzer.clear_cache_for(from).await;
                
                if let Ok(path) = to.to_file_path() {
                    if let Ok(content) = tokio::fs::read_to_string(&path).await {
                        if let Err(e) = analyzer.analyze_content(to, &content).await {
                            warn!("Analysis failed for renamed file {}: {}", to, e);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Add a directory to watch
    pub fn watch_directory(&mut self, path: PathBuf, recursive: bool) -> Result<()> {
        if !self.config.enabled {
            return Ok(());
        }

        let mode = if recursive {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };

        if let Some(watcher) = &mut self._watcher {
            watcher.watch(&path, mode)?;
            
            // Track watched directories
            tokio::spawn({
                let watched_dirs = self.watched_dirs.clone();
                let path = path.clone();
                async move {
                    let mut dirs = watched_dirs.write().await;
                    dirs.insert(path.clone(), mode);
                }
            });

            info!("Started watching directory: {} (recursive: {})", path.display(), recursive);
        }

        Ok(())
    }

    /// Remove a directory from watching
    pub fn unwatch_directory(&mut self, path: &Path) -> Result<()> {
        if let Some(watcher) = &mut self._watcher {
            watcher.unwatch(path)?;
            
            // Remove from tracked directories
            tokio::spawn({
                let watched_dirs = self.watched_dirs.clone();
                let path = path.to_path_buf();
                async move {
                    let mut dirs = watched_dirs.write().await;
                    dirs.remove(&path);
                }
            });

            info!("Stopped watching directory: {}", path.display());
        }

        Ok(())
    }

    /// Subscribe to file change events
    pub fn subscribe(&self) -> broadcast::Receiver<FileChangeEvent> {
        self.event_sender.subscribe()
    }

    /// Get current watcher statistics
    pub async fn stats(&self) -> FileWatcherStats {
        let watched_dirs = self.watched_dirs.read().await;
        let debounced_events = self.debounced_events.lock().await;
        
        FileWatcherStats {
            enabled: self.config.enabled,
            watched_directories: watched_dirs.len(),
            pending_events: debounced_events.len(),
            subscriber_count: self.event_sender.receiver_count(),
        }
    }

    /// Update configuration
    pub fn update_config(&mut self, config: FileWatcherConfig) -> Result<()> {
        let was_enabled = self.config.enabled;
        self.config = config;

        // Handle enable/disable state changes
        if !was_enabled && self.config.enabled {
            self.start()?;
        } else if was_enabled && !self.config.enabled {
            self.stop();
        }

        Ok(())
    }

    /// Stop file watching
    pub fn stop(&mut self) {
        if let Some(handle) = self.debounce_task.take() {
            handle.abort();
        }
        
        self._watcher = None;
        
        // Clear watched directories
        tokio::spawn({
            let watched_dirs = self.watched_dirs.clone();
            async move {
                let mut dirs = watched_dirs.write().await;
                dirs.clear();
            }
        });

        info!("File watcher stopped");
    }
}

impl Drop for FileWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

/// File watcher statistics
#[derive(Debug, Clone)]
pub struct FileWatcherStats {
    /// Whether file watching is enabled
    pub enabled: bool,
    /// Number of directories being watched
    pub watched_directories: usize,
    /// Number of pending debounced events
    pub pending_events: usize,
    /// Number of event subscribers
    pub subscriber_count: usize,
}


#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;
    use tokio::time::{sleep, timeout};

    #[tokio::test]
    async fn test_file_watcher_creation() {
        let config = FileWatcherConfig::default();
        let watcher = FileWatcher::new(config);
        assert!(watcher.is_ok());
    }

    #[tokio::test]
    async fn test_pattern_matching() {
        let config = FileWatcherConfig {
            watch_patterns: vec!["*.rs".to_string()],
            ignore_patterns: vec!["target/**".to_string()],
            ..Default::default()
        };

        assert!(FileWatcher::should_watch_path(Path::new("src/main.rs"), &config));
        assert!(!FileWatcher::should_watch_path(Path::new("target/debug/main"), &config));
        assert!(!FileWatcher::should_watch_path(Path::new("README.md"), &config));
    }

    #[tokio::test]
    async fn test_event_conversion() {
        let paths = vec![PathBuf::from("/tmp/test.rs")];
        
        let create_events = FileWatcher::convert_to_file_events(
            &EventKind::Create(notify::event::CreateKind::File),
            paths.clone()
        ).unwrap();
        
        assert_eq!(create_events.len(), 1);
        matches!(create_events[0], FileChangeEvent::Created(_));
    }

    #[tokio::test]
    async fn test_debouncing() {
        let config = FileWatcherConfig {
            debounce_delay_ms: 50,
            ..Default::default()
        };
        
        let mut watcher = FileWatcher::new(config).unwrap();
        let mut receiver = watcher.subscribe();
        
        // Note: Full integration test would require setting up a real file system watcher
        // For now, we just test the basic structure
        let stats = watcher.stats().await;
        assert_eq!(stats.watched_directories, 0);
        assert_eq!(stats.pending_events, 0);
    }

    #[tokio::test]
    async fn test_config_update() {
        let mut config = FileWatcherConfig::default();
        let mut watcher = FileWatcher::new(config.clone()).unwrap();
        
        config.enabled = false;
        assert!(watcher.update_config(config).is_ok());
    }

    #[test]
    fn test_file_change_event_variants() {
        let url1 = Url::parse("file:///tmp/test1.rs").unwrap();
        let url2 = Url::parse("file:///tmp/test2.rs").unwrap();
        
        let events = vec![
            FileChangeEvent::Created(url1.clone()),
            FileChangeEvent::Modified(url1.clone()),
            FileChangeEvent::Deleted(url1.clone()),
            FileChangeEvent::Renamed { from: url1, to: url2 },
        ];
        
        assert_eq!(events.len(), 4);
    }
}