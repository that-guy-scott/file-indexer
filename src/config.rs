use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub indexer: IndexerConfig,
    pub ollama: OllamaConfig,
    pub qdrant: QdrantConfig,
    pub server: ServerConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexerConfig {
    pub base_path: PathBuf,
    pub max_lines_to_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaConfig {
    pub host: String,
    pub embedding_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QdrantConfig {
    pub host: String,
    pub collection_name: String,
    pub vector_size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

impl Config {
    /// Load configuration from config.toml with environment variable overrides
    pub fn load() -> Result<Self, config::ConfigError> {
        let config = config::Config::builder()
            // Start with config.toml
            .add_source(config::File::with_name("config").required(true))
            // Override with environment variables (e.g., INDEXER_BASE_PATH)
            .add_source(
                config::Environment::with_prefix("INDEXER")
                    .separator("_")
                    .try_parsing(true),
            )
            .build()?;

        config.try_deserialize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    #[serial]
    fn test_config_load_from_file() {
        // Clean up any lingering env vars from other tests
        std::env::remove_var("INDEXER_SERVER_PORT");

        // Create a temporary config file
        let config_content = r#"
[indexer]
base_path = "/test/path"
max_lines_to_index = 50

[ollama]
host = "http://localhost:11434"
embedding_model = "test-model"

[qdrant]
host = "http://localhost:6334"
collection_name = "test_collection"
vector_size = 768

[server]
host = "127.0.0.1"
port = 9090
"#;

        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("config.toml");
        fs::write(&config_path, config_content).unwrap();

        // Change to temp directory for test
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();

        let config = Config::load().unwrap();

        // Restore original directory
        std::env::set_current_dir(original_dir).unwrap();

        assert_eq!(config.indexer.base_path, PathBuf::from("/test/path"));
        assert_eq!(config.indexer.max_lines_to_index, 50);
        assert_eq!(config.ollama.host, "http://localhost:11434");
        assert_eq!(config.ollama.embedding_model, "test-model");
        assert_eq!(config.qdrant.collection_name, "test_collection");
        assert_eq!(config.qdrant.vector_size, 768);
        assert_eq!(config.server.port, 9090);
    }

    #[test]
    #[serial]
    fn test_config_env_override() {
        // Clean up at start in case of previous test failure
        std::env::remove_var("INDEXER_SERVER_PORT");

        let config_content = r#"
[indexer]
base_path = "/test/path"
max_lines_to_index = 50

[ollama]
host = "http://localhost:11434"
embedding_model = "test-model"

[qdrant]
host = "http://localhost:6334"
collection_name = "test_collection"
vector_size = 768

[server]
host = "127.0.0.1"
port = 9090
"#;

        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join("config.toml");
        fs::write(&config_path, config_content).unwrap();

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();

        // Set environment variable override
        std::env::set_var("INDEXER_SERVER_PORT", "7777");

        let config = Config::load().unwrap();

        // Clean up IMMEDIATELY after loading, before any assertions
        std::env::remove_var("INDEXER_SERVER_PORT");
        std::env::set_current_dir(original_dir).unwrap();

        assert_eq!(config.server.port, 7777); // Overridden by env var
        assert_eq!(config.indexer.max_lines_to_index, 50); // From file
    }

    #[test]
    fn test_missing_config_fails() {
        let temp_dir = TempDir::new().unwrap();
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();

        let result = Config::load();

        std::env::set_current_dir(original_dir).unwrap();

        assert!(result.is_err());
    }
}
