use super::file_metadata::FileMetadata;
use serde::{Deserialize, Serialize};

// ============================================================================
// Index Operations
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default = "default_true")]
    pub recursive: bool,
    #[serde(default)]
    pub force_reindex: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexResponse {
    pub job_id: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexStatusResponse {
    pub job_id: String,
    pub status: JobStatus,
    pub files_processed: usize,
    pub files_total: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Started,
    InProgress,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexFileRequest {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexFileResponse {
    pub success: bool,
    pub file_path: String,
    pub indexed_at: String,
}

// ============================================================================
// Search Operations
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchRequest {
    pub query: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<SearchFilters>,
    #[serde(default)]
    pub include_binary: bool,
}

fn default_limit() -> usize {
    10
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchFilters {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_extension: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified_after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_pattern: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub total: usize,
    pub query_time_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub score: f32,
    pub metadata: FileMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataSearchResponse {
    pub results: Vec<FileMetadata>,
    pub total: usize,
}

// ============================================================================
// File Operations
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileResponse {
    pub metadata: FileMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_preview: Option<String>,
}

// ============================================================================
// System Operations
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub qdrant_connected: bool,
    pub ollama_connected: bool,
    pub indexed_files_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsResponse {
    pub total_files: usize,
    pub text_files: usize,
    pub binary_files: usize,
    pub total_size_bytes: u64,
    pub last_index_time: Option<String>,
    pub collection_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn test_index_request_defaults() {
        let json = r#"{"path": "/test"}"#;
        let req: IndexRequest = serde_json::from_str(json).unwrap();

        assert_eq!(req.path, Some("/test".to_string()));
        assert!(req.recursive);
        assert!(!req.force_reindex);
    }

    #[test]
    fn test_index_request_full() {
        let req = IndexRequest {
            path: Some("/test".to_string()),
            recursive: false,
            force_reindex: true,
        };

        let json = serde_json::to_string(&req).unwrap();
        let deserialized: IndexRequest = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.path, Some("/test".to_string()));
        assert!(!deserialized.recursive);
        assert!(deserialized.force_reindex);
    }

    #[test]
    fn test_job_status_serialization() {
        let status = JobStatus::InProgress;
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, r#""in_progress""#);

        let deserialized: JobStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, JobStatus::InProgress);
    }

    #[test]
    fn test_search_request_defaults() {
        let json = r#"{"query": "test query"}"#;
        let req: SearchRequest = serde_json::from_str(json).unwrap();

        assert_eq!(req.query, "test query");
        assert_eq!(req.limit, 10);
        assert!(req.filters.is_none());
        assert!(!req.include_binary);
    }

    #[test]
    fn test_search_request_with_filters() {
        let req = SearchRequest {
            query: "test".to_string(),
            limit: 20,
            filters: Some(SearchFilters {
                file_extension: Some(vec!["rs".to_string(), "toml".to_string()]),
                modified_after: Some("2025-01-01T00:00:00Z".to_string()),
                path_pattern: Some("*/src/*".to_string()),
            }),
            include_binary: false,
        };

        let json = serde_json::to_string(&req).unwrap();
        let deserialized: SearchRequest = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.query, "test");
        assert_eq!(deserialized.limit, 20);
        assert!(deserialized.filters.is_some());

        let filters = deserialized.filters.unwrap();
        assert_eq!(filters.file_extension.unwrap(), vec!["rs", "toml"]);
        assert_eq!(
            filters.modified_after.unwrap(),
            "2025-01-01T00:00:00Z"
        );
        assert_eq!(filters.path_pattern.unwrap(), "*/src/*");
    }

    #[test]
    fn test_search_result_serialization() {
        let result = SearchResult {
            score: 0.95,
            metadata: FileMetadata {
                absolute_path: "/test/file.rs".to_string(),
                relative_path: "file.rs".to_string(),
                file_name: "file.rs".to_string(),
                file_extension: "rs".to_string(),
                file_size_bytes: 1024,
                created_at: Utc::now(),
                modified_at: Utc::now(),
                is_binary: false,
                line_count: Some(50),
                last_indexed_at: Utc::now(),
            },
            content_preview: Some("fn main() {}".to_string()),
        };

        let json = serde_json::to_string(&result).unwrap();
        let deserialized: SearchResult = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.score, 0.95);
        assert_eq!(deserialized.metadata.file_name, "file.rs");
        assert_eq!(deserialized.content_preview, Some("fn main() {}".to_string()));
    }

    #[test]
    fn test_health_response_serialization() {
        let health = HealthResponse {
            status: "healthy".to_string(),
            qdrant_connected: true,
            ollama_connected: true,
            indexed_files_count: 100,
        };

        let json = serde_json::to_string(&health).unwrap();
        let deserialized: HealthResponse = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.status, "healthy");
        assert!(deserialized.qdrant_connected);
        assert!(deserialized.ollama_connected);
        assert_eq!(deserialized.indexed_files_count, 100);
    }

    #[test]
    fn test_stats_response_serialization() {
        let stats = StatsResponse {
            total_files: 1000,
            text_files: 800,
            binary_files: 200,
            total_size_bytes: 1024000,
            last_index_time: Some("2025-10-18T12:00:00Z".to_string()),
            collection_name: "file_index".to_string(),
        };

        let json = serde_json::to_string(&stats).unwrap();
        let deserialized: StatsResponse = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.total_files, 1000);
        assert_eq!(deserialized.text_files, 800);
        assert_eq!(deserialized.binary_files, 200);
        assert_eq!(deserialized.total_size_bytes, 1024000);
        assert_eq!(
            deserialized.last_index_time,
            Some("2025-10-18T12:00:00Z".to_string())
        );
        assert_eq!(deserialized.collection_name, "file_index");
    }

    #[test]
    fn test_file_response_without_preview() {
        let response = FileResponse {
            metadata: FileMetadata {
                absolute_path: "/test/binary.bin".to_string(),
                relative_path: "binary.bin".to_string(),
                file_name: "binary.bin".to_string(),
                file_extension: "bin".to_string(),
                file_size_bytes: 2048,
                created_at: Utc::now(),
                modified_at: Utc::now(),
                is_binary: true,
                line_count: None,
                last_indexed_at: Utc::now(),
            },
            content_preview: None,
        };

        let json = serde_json::to_string(&response).unwrap();
        let deserialized: FileResponse = serde_json::from_str(&json).unwrap();

        assert!(deserialized.content_preview.is_none());
        assert!(deserialized.metadata.is_binary);
    }
}
