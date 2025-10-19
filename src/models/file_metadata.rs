use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileMetadata {
    pub absolute_path: String,
    pub relative_path: String,
    pub file_name: String,
    pub file_extension: String,
    pub file_size_bytes: u64,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    pub is_binary: bool,
    pub line_count: Option<u32>,
    pub last_indexed_at: DateTime<Utc>,
}

impl FileMetadata {
    /// Generate a deterministic file ID from the absolute path using SHA-256
    pub fn generate_file_id(absolute_path: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(absolute_path.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    /// Get the file ID for this metadata
    pub fn file_id(&self) -> String {
        Self::generate_file_id(&self.absolute_path)
    }

    /// Extract file extension from a path
    pub fn extract_extension(path: &Path) -> String {
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase()
    }

    /// Extract file name from a path
    pub fn extract_file_name(path: &Path) -> String {
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_generate_file_id_deterministic() {
        let path = "/home/user/test.txt";
        let id1 = FileMetadata::generate_file_id(path);
        let id2 = FileMetadata::generate_file_id(path);

        assert_eq!(id1, id2);
        assert_eq!(id1.len(), 64); // SHA-256 produces 64 hex characters
    }

    #[test]
    fn test_generate_file_id_different_paths() {
        let id1 = FileMetadata::generate_file_id("/home/user/test1.txt");
        let id2 = FileMetadata::generate_file_id("/home/user/test2.txt");

        assert_ne!(id1, id2);
    }

    #[test]
    fn test_file_metadata_file_id() {
        let metadata = FileMetadata {
            absolute_path: "/home/user/test.txt".to_string(),
            relative_path: "test.txt".to_string(),
            file_name: "test.txt".to_string(),
            file_extension: "txt".to_string(),
            file_size_bytes: 1024,
            created_at: Utc::now(),
            modified_at: Utc::now(),
            is_binary: false,
            line_count: Some(10),
            last_indexed_at: Utc::now(),
        };

        let id = metadata.file_id();
        assert_eq!(id, FileMetadata::generate_file_id(&metadata.absolute_path));
    }

    #[test]
    fn test_extract_extension() {
        let path = PathBuf::from("/home/user/test.TXT");
        assert_eq!(FileMetadata::extract_extension(&path), "txt");

        let path = PathBuf::from("/home/user/README");
        assert_eq!(FileMetadata::extract_extension(&path), "");

        let path = PathBuf::from("/home/user/archive.tar.gz");
        assert_eq!(FileMetadata::extract_extension(&path), "gz");
    }

    #[test]
    fn test_extract_file_name() {
        let path = PathBuf::from("/home/user/test.txt");
        assert_eq!(FileMetadata::extract_file_name(&path), "test.txt");

        let path = PathBuf::from("/home/user/");
        assert_eq!(FileMetadata::extract_file_name(&path), "user");

        let path = PathBuf::from(".");
        assert_eq!(FileMetadata::extract_file_name(&path), "");
    }

    #[test]
    fn test_serialize_deserialize() {
        let metadata = FileMetadata {
            absolute_path: "/home/user/test.txt".to_string(),
            relative_path: "test.txt".to_string(),
            file_name: "test.txt".to_string(),
            file_extension: "txt".to_string(),
            file_size_bytes: 1024,
            created_at: Utc::now(),
            modified_at: Utc::now(),
            is_binary: false,
            line_count: Some(10),
            last_indexed_at: Utc::now(),
        };

        let json = serde_json::to_string(&metadata).unwrap();
        let deserialized: FileMetadata = serde_json::from_str(&json).unwrap();

        assert_eq!(metadata, deserialized);
    }

    #[test]
    fn test_serialize_none_line_count() {
        let metadata = FileMetadata {
            absolute_path: "/home/user/binary.bin".to_string(),
            relative_path: "binary.bin".to_string(),
            file_name: "binary.bin".to_string(),
            file_extension: "bin".to_string(),
            file_size_bytes: 2048,
            created_at: Utc::now(),
            modified_at: Utc::now(),
            is_binary: true,
            line_count: None,
            last_indexed_at: Utc::now(),
        };

        let json = serde_json::to_string(&metadata).unwrap();
        let deserialized: FileMetadata = serde_json::from_str(&json).unwrap();

        assert_eq!(metadata, deserialized);
        assert!(deserialized.line_count.is_none());
    }
}
