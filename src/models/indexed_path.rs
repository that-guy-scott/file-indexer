use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

/// Represents a path that is being indexed
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IndexPath {
    /// Unique identifier for this indexed path
    pub id: String,

    /// Absolute path to the directory being indexed
    pub path: PathBuf,

    /// User-friendly label/name for this path
    pub label: String,

    /// When this path was last successfully indexed
    pub last_indexed: Option<DateTime<Utc>>,

    /// Number of files currently indexed from this path
    pub file_count: usize,

    /// Current status of this path
    pub status: IndexStatus,
}

/// Status of an indexed path
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "message")]
pub enum IndexStatus {
    /// Path is active and available for indexing
    Active,

    /// Path is currently being indexed
    Indexing,

    /// Path is temporarily paused/disabled
    Paused,

    /// Path has an error
    Error(String),
}

impl IndexPath {
    /// Create a new IndexPath with a generated ID
    pub fn new(path: PathBuf, label: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            path,
            label,
            last_indexed: None,
            file_count: 0,
            status: IndexStatus::Active,
        }
    }

    /// Check if this path is currently being indexed
    pub fn is_indexing(&self) -> bool {
        matches!(self.status, IndexStatus::Indexing)
    }

    /// Check if this path is active (can be indexed)
    pub fn is_active(&self) -> bool {
        matches!(self.status, IndexStatus::Active)
    }

    /// Mark this path as currently indexing
    pub fn set_indexing(&mut self) {
        self.status = IndexStatus::Indexing;
    }

    /// Mark this path as active
    pub fn set_active(&mut self) {
        self.status = IndexStatus::Active;
    }

    /// Mark this path as paused
    pub fn set_paused(&mut self) {
        self.status = IndexStatus::Paused;
    }

    /// Mark this path as having an error
    pub fn set_error(&mut self, message: String) {
        self.status = IndexStatus::Error(message);
    }

    /// Update the last indexed timestamp and file count
    pub fn update_index_completion(&mut self, file_count: usize) {
        self.last_indexed = Some(Utc::now());
        self.file_count = file_count;
        self.status = IndexStatus::Active;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_index_path() {
        let path = PathBuf::from("/test/path");
        let label = "Test Path".to_string();
        let index_path = IndexPath::new(path.clone(), label.clone());

        assert!(!index_path.id.is_empty());
        assert_eq!(index_path.path, path);
        assert_eq!(index_path.label, label);
        assert!(index_path.last_indexed.is_none());
        assert_eq!(index_path.file_count, 0);
        assert_eq!(index_path.status, IndexStatus::Active);
    }

    #[test]
    fn test_status_checks() {
        let mut index_path = IndexPath::new(PathBuf::from("/test"), "Test".to_string());

        assert!(index_path.is_active());
        assert!(!index_path.is_indexing());

        index_path.set_indexing();
        assert!(!index_path.is_active());
        assert!(index_path.is_indexing());

        index_path.set_paused();
        assert!(!index_path.is_active());
        assert!(!index_path.is_indexing());

        index_path.set_active();
        assert!(index_path.is_active());
    }

    #[test]
    fn test_update_index_completion() {
        let mut index_path = IndexPath::new(PathBuf::from("/test"), "Test".to_string());

        index_path.set_indexing();
        index_path.update_index_completion(100);

        assert_eq!(index_path.file_count, 100);
        assert!(index_path.last_indexed.is_some());
        assert!(index_path.is_active());
    }

    #[test]
    fn test_error_status() {
        let mut index_path = IndexPath::new(PathBuf::from("/test"), "Test".to_string());

        index_path.set_error("Test error".to_string());

        match index_path.status {
            IndexStatus::Error(msg) => assert_eq!(msg, "Test error"),
            _ => panic!("Expected Error status"),
        }
    }

    #[test]
    fn test_serialization() {
        let index_path = IndexPath::new(PathBuf::from("/test/path"), "Test Path".to_string());

        let json = serde_json::to_string(&index_path).unwrap();
        let deserialized: IndexPath = serde_json::from_str(&json).unwrap();

        assert_eq!(index_path, deserialized);
    }
}
