use notify::{RecommendedWatcher, Watcher, RecursiveMode, Event, EventKind};
use tokio::sync::{mpsc, broadcast};
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use serde::{Serialize, de::DeserializeOwned};
use crate::error::ConfigError;
use crate::loader::{ConfigLoader, LoaderConfig};

/// Configuration update event
#[derive(Debug, Clone)]
pub struct ConfigUpdate {
    /// Path of the file that changed
    pub file_path: PathBuf,
    /// Type of change
    pub change_type: ChangeType,
    /// Timestamp of the change
    pub timestamp: Instant,
    /// Whether the reload was successful
    pub reload_success: bool,
    /// Error message if reload failed
    pub error_message: Option<String>,
}

/// Type of configuration change
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeType {
    Created,
    Modified,
    Deleted,
}

impl From<EventKind> for ChangeType {
    fn from(kind: EventKind) -> Self {
        match kind {
            EventKind::Create(_) => ChangeType::Created,
            EventKind::Modify(_) => ChangeType::Modified,
            EventKind::Remove(_) => ChangeType::Deleted,
            _ => ChangeType::Modified,
        }
    }
}

/// Configuration watcher for hot-reloading
pub struct ConfigWatcher<T> {
    _watcher: RecommendedWatcher,
    update_receiver: mpsc::Receiver<ConfigUpdate>,
    broadcast_sender: broadcast::Sender<ConfigUpdate>,
    config_loader: ConfigLoader,
    current_config: Option<T>,
    debounce_duration: Duration,
    last_reload: HashMap<PathBuf, Instant>,
}

impl<T> ConfigWatcher<T>
where
    T: DeserializeOwned + Serialize + Clone + Send + Default + 'static,
{
    /// Create a new configuration watcher
    pub fn new(
        config_paths: Vec<PathBuf>,
        config_loader: ConfigLoader,
        debounce_ms: Option<u64>,
    ) -> Result<Self, ConfigError> {
        let (tx, rx) = mpsc::channel(100);
        let (broadcast_tx, _) = broadcast::channel(100);
        
        let _broadcast_tx_clone = broadcast_tx.clone();
        
        // Create file system watcher
        let mut watcher = RecommendedWatcher::new(
            move |result: Result<Event, notify::Error>| {
                if let Ok(event) = result {
                    for path in &event.paths {
                        let update = ConfigUpdate {
                            file_path: path.clone(),
                            change_type: event.kind.into(),
                            timestamp: Instant::now(),
                            reload_success: false, // Will be updated after reload attempt
                            error_message: None,
                        };
                        
                        if tx.try_send(update).is_err() {
                            eprintln!("Warning: Config update channel is full");
                        }
                    }
                }
            },
            notify::Config::default(),
        ).map_err(|e| ConfigError::HotReload(format!("Failed to create watcher: {}", e)))?;
        
        // Watch all specified paths
        for path in &config_paths {
            if let Some(parent) = path.parent() {
                if parent.exists() {
                    watcher.watch(parent, RecursiveMode::NonRecursive)
                        .map_err(|e| ConfigError::HotReload(format!("Failed to watch {}: {}", parent.display(), e)))?;
                }
            }
        }
        
        Ok(Self {
            _watcher: watcher,
            update_receiver: rx,
            broadcast_sender: broadcast_tx,
            config_loader,
            current_config: None,
            debounce_duration: Duration::from_millis(debounce_ms.unwrap_or(500)),
            last_reload: HashMap::new(),
        })
    }
    
    /// Start the watcher and return a handle to receive updates
    pub fn start(mut self) -> (ConfigWatcherHandle, broadcast::Receiver<ConfigUpdate>) {
        let broadcast_receiver = self.broadcast_sender.subscribe();
        
        let handle = tokio::spawn(async move {
            self.run().await
        });
        
        (ConfigWatcherHandle { handle }, broadcast_receiver)
    }
    
    /// Main watcher loop
    async fn run(&mut self) {
        // Load initial configuration
        if let Err(e) = self.reload_config().await {
            eprintln!("Failed to load initial configuration: {}", e);
        }
        
        while let Some(update) = self.update_receiver.recv().await {
            // Debounce rapid file changes
            if self.should_debounce(&update.file_path, update.timestamp) {
                continue;
            }
            
            // Update last reload time
            self.last_reload.insert(update.file_path.clone(), update.timestamp);
            
            // Attempt to reload configuration
            let reload_result = self.reload_config().await;
            
            let final_update = ConfigUpdate {
                file_path: update.file_path,
                change_type: update.change_type,
                timestamp: update.timestamp,
                reload_success: reload_result.is_ok(),
                error_message: reload_result.err().map(|e| e.to_string()),
            };
            
            // Broadcast the update
            if let Err(e) = self.broadcast_sender.send(final_update) {
                eprintln!("Failed to broadcast config update: {}", e);
                break;
            }
        }
    }
    
    /// Check if we should debounce this file change
    fn should_debounce(&self, path: &Path, timestamp: Instant) -> bool {
        if let Some(&last_time) = self.last_reload.get(path) {
            timestamp.duration_since(last_time) < self.debounce_duration
        } else {
            false
        }
    }
    
    /// Reload configuration
    async fn reload_config(&mut self) -> Result<(), ConfigError> {
        // Load configuration on background thread to avoid blocking
        // Simplified reload - in real implementation would need proper async handling
        let config = self.config_loader.load_hierarchical::<T>()
            .map_err(|e| ConfigError::HotReload(format!("Config load error: {}", e)))?;
        
        self.current_config = Some(config);
        
        Ok(())
    }
    
    /// Get the current configuration (if available)
    pub fn current_config(&self) -> Option<&T> {
        self.current_config.as_ref()
    }
}

/// Handle for managing a configuration watcher
pub struct ConfigWatcherHandle {
    handle: tokio::task::JoinHandle<()>,
}

impl ConfigWatcherHandle {
    /// Stop the configuration watcher
    pub fn stop(self) {
        self.handle.abort();
    }
    
    /// Wait for the watcher to complete (usually doesn't happen unless there's an error)
    pub async fn wait(self) -> Result<(), tokio::task::JoinError> {
        self.handle.await
    }
}

/// Builder for creating configuration watchers
pub struct WatcherBuilder<T> {
    config_paths: Vec<PathBuf>,
    config_loader: Option<ConfigLoader>,
    debounce_ms: Option<u64>,
    _phantom: std::marker::PhantomData<T>,
}

impl<T> WatcherBuilder<T>
where
    T: DeserializeOwned + Serialize + Clone + Send + Default + 'static,
{
    /// Create a new watcher builder
    pub fn new() -> Self {
        Self {
            config_paths: Vec::new(),
            config_loader: None,
            debounce_ms: None,
            _phantom: std::marker::PhantomData,
        }
    }
    
    /// Add a configuration file to watch
    pub fn watch_file<P: AsRef<Path>>(mut self, path: P) -> Self {
        self.config_paths.push(path.as_ref().to_path_buf());
        self
    }
    
    /// Add multiple configuration files to watch
    pub fn watch_files<P: AsRef<Path>>(mut self, paths: Vec<P>) -> Self {
        for path in paths {
            self.config_paths.push(path.as_ref().to_path_buf());
        }
        self
    }
    
    /// Set the configuration loader
    pub fn loader(mut self, loader: ConfigLoader) -> Self {
        self.config_loader = Some(loader);
        self
    }
    
    /// Set debounce duration in milliseconds
    pub fn debounce_ms(mut self, ms: u64) -> Self {
        self.debounce_ms = Some(ms);
        self
    }
    
    /// Build the configuration watcher
    pub fn build(self) -> Result<ConfigWatcher<T>, ConfigError> {
        let loader = self.config_loader.ok_or_else(|| {
            ConfigError::HotReload("Configuration loader is required".to_string())
        })?;
        
        if self.config_paths.is_empty() {
            return Err(ConfigError::HotReload(
                "At least one configuration file path is required".to_string()
            ));
        }
        
        ConfigWatcher::new(self.config_paths, loader, self.debounce_ms)
    }
}

impl<T> Default for WatcherBuilder<T>
where
    T: DeserializeOwned + Serialize + Clone + Send + Default + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

/// Configuration change notification service
pub struct ConfigChangeNotifier {
    subscribers: Vec<broadcast::Sender<ConfigUpdate>>,
}

impl ConfigChangeNotifier {
    /// Create a new change notifier
    pub fn new() -> Self {
        Self {
            subscribers: Vec::new(),
        }
    }
    
    /// Subscribe to configuration changes
    pub fn subscribe(&mut self) -> broadcast::Receiver<ConfigUpdate> {
        let (tx, rx) = broadcast::channel(100);
        self.subscribers.push(tx);
        rx
    }
    
    /// Notify all subscribers of a configuration change
    pub async fn notify(&self, update: ConfigUpdate) {
        for subscriber in &self.subscribers {
            if let Err(e) = subscriber.send(update.clone()) {
                eprintln!("Failed to notify subscriber: {}", e);
            }
        }
    }
}

impl Default for ConfigChangeNotifier {
    fn default() -> Self {
        Self::new()
    }
}

/// Utility functions for configuration watching
pub mod utils {
    use super::*;
    
    /// Create a standard configuration watcher for a directory
    pub fn watch_config_directory<T, P>(
        config_dir: P,
        loader_config: LoaderConfig,
    ) -> Result<(ConfigWatcherHandle, broadcast::Receiver<ConfigUpdate>), ConfigError>
    where
        T: DeserializeOwned + Serialize + Clone + Send + Default + 'static,
        P: AsRef<Path>,
    {
        let config_loader = ConfigLoader::new(loader_config)?;
        
        // Find all config files in the directory
        let mut config_files = Vec::new();
        let config_dir = config_dir.as_ref();
        
        if config_dir.exists() && config_dir.is_dir() {
            for entry in std::fs::read_dir(config_dir)? {
                let entry = entry?;
                let path = entry.path();
                
                if path.is_file() {
                    if let Some(extension) = path.extension() {
                        if matches!(extension.to_str(), Some("toml") | Some("yaml") | Some("yml")) {
                            config_files.push(path);
                        }
                    }
                }
            }
        }
        
        let watcher = WatcherBuilder::<T>::new()
            .watch_files(config_files)
            .loader(config_loader)
            .debounce_ms(500)
            .build()?;
        
        Ok(watcher.start())
    }
    
    /// Watch a single configuration file
    pub fn watch_single_file<T, P>(
        file_path: P,
        config_loader: ConfigLoader,
    ) -> Result<(ConfigWatcherHandle, broadcast::Receiver<ConfigUpdate>), ConfigError>
    where
        T: DeserializeOwned + Serialize + Clone + Send + Default + 'static,
        P: AsRef<Path>,
    {
        let watcher = WatcherBuilder::<T>::new()
            .watch_file(file_path)
            .loader(config_loader)
            .debounce_ms(300)
            .build()?;
        
        Ok(watcher.start())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;
    use tokio::time::{sleep, Duration};
    
    #[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
    struct TestConfig {
        name: String,
        value: i32,
    }
    
    impl Default for TestConfig {
        fn default() -> Self {
            Self {
                name: "default".to_string(),
                value: 0,
            }
        }
    }
    
    #[tokio::test]
    async fn test_config_watcher_creation() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("test.toml");
        
        // Write initial config
        let initial_config = TestConfig {
            name: "initial".to_string(),
            value: 42,
        };
        let config_content = toml::to_string_pretty(&initial_config).unwrap();
        fs::write(&config_path, config_content).unwrap();
        
        // Create loader
        let loader_config = LoaderConfig::new(temp_dir.path())
            .validation(false);
        let config_loader = ConfigLoader::new(loader_config).unwrap();
        
        // Create watcher
        let watcher_result = WatcherBuilder::<TestConfig>::new()
            .watch_file(&config_path)
            .loader(config_loader)
            .debounce_ms(100)
            .build();
        
        assert!(watcher_result.is_ok());
    }
    
    #[tokio::test]
    async fn test_config_hot_reload() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("test.toml");
        
        // Write initial config
        let initial_config = TestConfig {
            name: "initial".to_string(),
            value: 42,
        };
        let config_content = toml::to_string_pretty(&initial_config).unwrap();
        fs::write(&config_path, config_content).unwrap();
        
        // Create loader and watcher
        let loader_config = LoaderConfig::new(temp_dir.path())
            .validation(false);
        let config_loader = ConfigLoader::new(loader_config).unwrap();
        
        let watcher = WatcherBuilder::<TestConfig>::new()
            .watch_file(&config_path)
            .loader(config_loader)
            .debounce_ms(100)
            .build()
            .unwrap();
        
        let (_handle, mut receiver) = watcher.start();
        
        // Allow watcher to initialize
        sleep(Duration::from_millis(200)).await;
        
        // Modify the configuration file
        let updated_config = TestConfig {
            name: "updated".to_string(),
            value: 100,
        };
        let updated_content = toml::to_string_pretty(&updated_config).unwrap();
        fs::write(&config_path, updated_content).unwrap();
        
        // Wait for and verify the update
        tokio::select! {
            update = receiver.recv() => {
                assert!(update.is_ok());
                let update = update.unwrap();
                assert_eq!(update.file_path, config_path);
                assert_eq!(update.change_type, ChangeType::Modified);
                // Note: We can't easily test reload_success without more complex setup
            },
            _ = sleep(Duration::from_secs(2)) => {
                panic!("Timeout waiting for config update");
            }
        }
    }
    
    #[tokio::test]
    async fn test_watcher_builder() {
        let temp_dir = TempDir::new().unwrap();
        let config1 = temp_dir.path().join("config1.toml");
        let config2 = temp_dir.path().join("config2.toml");
        
        // Create test files
        fs::write(&config1, "name = \"test1\"\nvalue = 1").unwrap();
        fs::write(&config2, "name = \"test2\"\nvalue = 2").unwrap();
        
        let loader_config = LoaderConfig::new(temp_dir.path())
            .validation(false);
        let config_loader = ConfigLoader::new(loader_config).unwrap();
        
        let watcher = WatcherBuilder::<TestConfig>::new()
            .watch_files(vec![&config1, &config2])
            .loader(config_loader)
            .debounce_ms(50)
            .build();
        
        assert!(watcher.is_ok());
    }
    
    #[test]
    fn test_change_type_conversion() {
        assert_eq!(ChangeType::from(EventKind::Create(notify::event::CreateKind::File)), ChangeType::Created);
        assert_eq!(ChangeType::from(EventKind::Modify(notify::event::ModifyKind::Data(notify::event::DataChange::Content))), ChangeType::Modified);
        assert_eq!(ChangeType::from(EventKind::Remove(notify::event::RemoveKind::File)), ChangeType::Deleted);
    }
    
    #[tokio::test]
    async fn test_config_change_notifier() {
        let mut notifier = ConfigChangeNotifier::new();
        let mut receiver1 = notifier.subscribe();
        let mut receiver2 = notifier.subscribe();
        
        let update = ConfigUpdate {
            file_path: PathBuf::from("test.toml"),
            change_type: ChangeType::Modified,
            timestamp: Instant::now(),
            reload_success: true,
            error_message: None,
        };
        
        notifier.notify(update.clone()).await;
        
        // Both receivers should get the update
        let received1 = receiver1.try_recv().unwrap();
        let received2 = receiver2.try_recv().unwrap();
        
        assert_eq!(received1.file_path, update.file_path);
        assert_eq!(received2.file_path, update.file_path);
    }
}