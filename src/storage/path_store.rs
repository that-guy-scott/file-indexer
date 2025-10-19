use crate::errors::Result;
use crate::models::IndexPath;
use std::path::Path;
use tracing::{debug, info, warn};

const PATHS_FILE: &str = "indexed_paths.json";

/// Save indexed paths to JSON file
pub fn save_paths(paths: &[IndexPath]) -> Result<()> {
    let json = serde_json::to_string_pretty(paths)
        .map_err(|e| crate::errors::IndexerError::Json(e))?;

    std::fs::write(PATHS_FILE, json)
        .map_err(|e| crate::errors::IndexerError::Io(e))?;

    debug!("Saved {} paths to {}", paths.len(), PATHS_FILE);
    Ok(())
}

/// Load indexed paths from JSON file
pub fn load_paths() -> Result<Vec<IndexPath>> {
    let path = Path::new(PATHS_FILE);

    if !path.exists() {
        info!("No {} file found, starting with empty paths", PATHS_FILE);
        return Ok(Vec::new());
    }

    let content = std::fs::read_to_string(path)
        .map_err(|e| crate::errors::IndexerError::Io(e))?;

    let paths: Vec<IndexPath> = serde_json::from_str(&content)
        .map_err(|e| {
            warn!("Failed to parse {}, starting fresh: {}", PATHS_FILE, e);
            // If parsing fails, backup the bad file and start fresh
            let _ = std::fs::rename(PATHS_FILE, format!("{}.backup", PATHS_FILE));
            return crate::errors::IndexerError::Json(e);
        })?;

    info!("Loaded {} paths from {}", paths.len(), PATHS_FILE);
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::IndexPath;
    use std::path::PathBuf;
    use tempfile::TempDir;

    #[test]
    fn test_save_and_load_paths() {
        let temp_dir = TempDir::new().unwrap();
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();

        // Create test paths
        let paths = vec![
            IndexPath::new(PathBuf::from("/test/path1"), "Test 1".to_string()),
            IndexPath::new(PathBuf::from("/test/path2"), "Test 2".to_string()),
        ];

        // Save
        save_paths(&paths).unwrap();

        // Verify file exists
        assert!(Path::new(PATHS_FILE).exists());

        // Load
        let loaded = load_paths().unwrap();

        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].label, "Test 1");
        assert_eq!(loaded[1].label, "Test 2");

        std::env::set_current_dir(original_dir).unwrap();
    }

    #[test]
    fn test_load_nonexistent_file() {
        let temp_dir = TempDir::new().unwrap();
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();

        let paths = load_paths().unwrap();
        assert_eq!(paths.len(), 0);

        std::env::set_current_dir(original_dir).unwrap();
    }

    #[test]
    fn test_save_empty_paths() {
        let temp_dir = TempDir::new().unwrap();
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();

        save_paths(&[]).unwrap();

        let loaded = load_paths().unwrap();
        assert_eq!(loaded.len(), 0);

        std::env::set_current_dir(original_dir).unwrap();
    }
}
