use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Runtime configuration for search behavior
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchConfig {
    /// Maximum number of lines to read and embed from each file
    pub max_lines_to_index: usize,

    /// Hybrid search weights
    pub hybrid_semantic_weight: f32,
    pub hybrid_keyword_weight: f32,

    /// Keyword scoring weights
    pub keyword_filename_weight: f32,
    pub keyword_path_weight: f32,
    pub keyword_content_weight: f32,

    /// Default search result limit
    pub default_search_limit: usize,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            max_lines_to_index: 100,
            hybrid_semantic_weight: 0.6,
            hybrid_keyword_weight: 0.4,
            keyword_filename_weight: 3.0,
            keyword_path_weight: 1.5,
            keyword_content_weight: 0.5,
            default_search_limit: 10,
        }
    }
}

/// Runtime configuration for performance tuning
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceConfig {
    /// Number of files to batch when upserting to Qdrant
    pub indexing_batch_size: usize,

    /// Maximum number of files to process concurrently
    pub concurrent_processing_limit: usize,

    /// Number of retry attempts for Ollama embedding generation
    pub ollama_retry_attempts: usize,
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            indexing_batch_size: 100,
            concurrent_processing_limit: 10,
            ollama_retry_attempts: 3,
        }
    }
}

/// Complete runtime configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeConfig {
    pub search: SearchConfig,
    pub performance: PerformanceConfig,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            search: SearchConfig::default(),
            performance: PerformanceConfig::default(),
        }
    }
}

impl RuntimeConfig {
    /// Load runtime config from file, or create default if not exists
    pub fn load_or_default<P: AsRef<Path>>(path: P) -> Self {
        match fs::read_to_string(&path) {
            Ok(content) => {
                toml::from_str(&content).unwrap_or_else(|e| {
                    eprintln!("Failed to parse runtime config: {}, using defaults", e);
                    Self::default()
                })
            }
            Err(_) => {
                // File doesn't exist, create default
                let config = Self::default();
                if let Err(e) = config.save(&path) {
                    eprintln!("Failed to save default runtime config: {}", e);
                }
                config
            }
        }
    }

    /// Save runtime config to file
    pub fn save<P: AsRef<Path>>(&self, path: P) -> std::io::Result<()> {
        let toml_string = toml::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(path, toml_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_default_config() {
        let config = RuntimeConfig::default();

        assert_eq!(config.search.max_lines_to_index, 100);
        assert_eq!(config.search.hybrid_semantic_weight, 0.6);
        assert_eq!(config.search.hybrid_keyword_weight, 0.4);
        assert_eq!(config.performance.indexing_batch_size, 100);
        assert_eq!(config.performance.concurrent_processing_limit, 10);
    }

    #[test]
    fn test_save_and_load() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("runtime_config.toml");

        let mut config = RuntimeConfig::default();
        config.search.max_lines_to_index = 200;
        config.performance.indexing_batch_size = 50;

        // Save
        config.save(&config_path).unwrap();

        // Load
        let loaded = RuntimeConfig::load_or_default(&config_path);

        assert_eq!(loaded.search.max_lines_to_index, 200);
        assert_eq!(loaded.performance.indexing_batch_size, 50);
    }

    #[test]
    fn test_load_nonexistent_creates_default() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("nonexistent.toml");

        let config = RuntimeConfig::load_or_default(&config_path);

        assert_eq!(config.search.max_lines_to_index, 100);
        assert!(config_path.exists()); // Should have created the file
    }
}
