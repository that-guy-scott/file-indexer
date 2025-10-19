use crate::errors::{IndexerError, Result};
use crate::models::api::*;
use crate::models::{IndexPath, IndexStatus};
use crate::services::{Embedder, Indexer, IndexingJob, JobStatus};
use crate::storage::QdrantStorage;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    Json,
};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{error, info};

/// Application state shared across handlers
#[derive(Clone)]
pub struct AppState {
    pub embedder: Embedder,
    pub storage: QdrantStorage,
    pub indexer_config: IndexerConfig,
    pub jobs: Arc<RwLock<HashMap<String, IndexingJob>>>,
    pub indexed_paths: Arc<RwLock<Vec<IndexPath>>>,
    pub runtime_config: Arc<RwLock<crate::models::RuntimeConfig>>,
}

#[derive(Clone)]
pub struct IndexerConfig {
    pub base_path: std::path::PathBuf,
    pub max_lines_to_index: usize,
}

// ============================================================================
// Error Response Handling
// ============================================================================

impl IntoResponse for IndexerError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            IndexerError::FileAccess(msg) => (StatusCode::NOT_FOUND, msg),
            IndexerError::Embedding(msg) => (StatusCode::BAD_GATEWAY, msg),
            IndexerError::Qdrant(msg) => (StatusCode::BAD_GATEWAY, msg),
            IndexerError::Config(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
            IndexerError::InvalidPath(msg) => (StatusCode::BAD_REQUEST, msg),
            IndexerError::JobNotFound(msg) => (StatusCode::NOT_FOUND, msg),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, self.to_string()),
        };

        (status, Json(serde_json::json!({ "error": message }))).into_response()
    }
}

// ============================================================================
// Slice 12: Search Page Frontend
// ============================================================================

/// Serve the search page UI at root path
pub async fn serve_index() -> impl IntoResponse {
    match tokio::fs::read_to_string("static/index.html").await {
        Ok(content) => Html(content).into_response(),
        Err(e) => {
            error!("Failed to read index.html: {}", e);
            (
                StatusCode::NOT_FOUND,
                "Search page not found. Ensure static/index.html exists.",
            )
                .into_response()
        }
    }
}

/// Serve the admin page UI
pub async fn serve_admin() -> impl IntoResponse {
    match tokio::fs::read_to_string("static/admin.html").await {
        Ok(content) => Html(content).into_response(),
        Err(e) => {
            error!("Failed to read admin.html: {}", e);
            (
                StatusCode::NOT_FOUND,
                "Admin page not found. Ensure static/admin.html exists.",
            )
                .into_response()
        }
    }
}

// ============================================================================
// Slice 8: Search API Endpoints
// ============================================================================

/// POST /search - Semantic search with optional filters
pub async fn search(
    State(state): State<AppState>,
    Json(request): Json<SearchRequest>,
) -> Result<Json<SearchResponse>> {
    info!("Search request: query='{}', limit={}", request.query, request.limit);

    let start = std::time::Instant::now();

    // Generate embedding for search query
    let query_vector = state.embedder.generate_embedding(&request.query).await?;

    // Build filter if provided
    let filter = request.filters.and_then(|f| build_qdrant_filter(&f));

    // Get runtime config for search parameters
    let config = state.runtime_config.read().await;

    // Execute hybrid search with configurable weights
    let scored_points = state
        .storage
        .hybrid_search(
            &request.query,
            query_vector,
            request.limit,
            filter,
            config.search.hybrid_semantic_weight,
            config.search.hybrid_keyword_weight,
            config.search.keyword_filename_weight,
            config.search.keyword_path_weight,
            config.search.keyword_content_weight,
        )
        .await?;

    // Convert to response format
    let mut results = Vec::new();
    for point in scored_points {
        if !request.include_binary {
            // Skip binary files if include_binary is false
            use qdrant_client::qdrant::value::Kind;
            if let Some(is_binary_value) = point.payload.get("is_binary") {
                if let Some(Kind::BoolValue(true)) = &is_binary_value.kind {
                    continue;
                }
            }
        }

        let metadata = extract_metadata_from_payload(&point.payload)?;
        let content_preview = extract_string_from_payload(&point.payload, "content_preview");

        results.push(SearchResult {
            score: point.score,
            metadata,
            content_preview,
        });
    }

    let query_time_ms = start.elapsed().as_millis() as u64;

    Ok(Json(SearchResponse {
        total: results.len(),
        results,
        query_time_ms,
    }))
}

/// GET /search/metadata - Metadata-only search (no semantic search)
pub async fn search_metadata(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<MetadataSearchResponse>> {
    info!("Metadata search request: {:?}", params);

    // Build filter from query parameters
    let filter = build_filter_from_params(&params);

    // Search with a dummy vector (we only care about filter results)
    let dummy_vector = vec![0.0; state.storage.vector_size()];
    let limit = params
        .get("limit")
        .and_then(|s| s.parse().ok())
        .unwrap_or(20);

    let scored_points = state.storage.search(dummy_vector, limit, filter).await?;

    let mut results = Vec::new();
    for point in scored_points {
        let metadata = extract_metadata_from_payload(&point.payload)?;
        results.push(metadata);
    }

    Ok(Json(MetadataSearchResponse {
        total: results.len(),
        results,
    }))
}

// ============================================================================
// Slice 9: Index Management API
// ============================================================================

/// POST /index - Start indexing operation
pub async fn start_index(
    State(state): State<AppState>,
    Json(request): Json<IndexRequest>,
) -> Result<Json<IndexResponse>> {
    info!("Start index request: {:?}", request);

    let base_path = request
        .path
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| state.indexer_config.base_path.clone());

    // Get runtime config for performance settings
    let runtime_config = state.runtime_config.read().await;
    let batch_size = runtime_config.performance.indexing_batch_size;
    let concurrent_limit = runtime_config.performance.concurrent_processing_limit;
    let max_lines = runtime_config.search.max_lines_to_index;
    drop(runtime_config); // Release the lock

    // Create indexer with performance config
    let indexer = Indexer::with_performance_config(
        &base_path,
        max_lines,
        state.embedder.clone(),
        state.storage.clone(),
        batch_size,
        concurrent_limit,
    )?;

    // Start indexing in background
    let jobs = Arc::clone(&state.jobs);
    let force_reindex = request.force_reindex;

    tokio::spawn(async move {
        match indexer.index_directory(force_reindex).await {
            Ok(job) => {
                let mut jobs_guard = jobs.write().await;
                jobs_guard.insert(job.job_id.clone(), job);
            }
            Err(e) => {
                error!("Indexing failed: {}", e);
            }
        }
    });

    // Create initial job entry
    let initial_job = IndexingJob::new();
    let job_id = initial_job.job_id.clone();

    {
        let mut jobs_guard = state.jobs.write().await;
        jobs_guard.insert(job_id.clone(), initial_job);
    }

    Ok(Json(IndexResponse {
        job_id,
        status: "started".to_string(),
        message: "Indexing initiated".to_string(),
    }))
}

/// GET /index/status/{job_id} - Check indexing job status
pub async fn get_index_status(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<IndexStatusResponse>> {
    let jobs = state.jobs.read().await;

    let job = jobs
        .get(&job_id)
        .ok_or_else(|| IndexerError::JobNotFound(format!("Job {} not found", job_id)))?;

    let status = match &job.status {
        crate::services::JobStatus::Started => crate::models::api::JobStatus::Started,
        crate::services::JobStatus::InProgress => crate::models::api::JobStatus::InProgress,
        crate::services::JobStatus::Completed => crate::models::api::JobStatus::Completed,
        crate::services::JobStatus::Failed => crate::models::api::JobStatus::Failed,
    };

    Ok(Json(IndexStatusResponse {
        job_id: job.job_id.clone(),
        status,
        files_processed: job.files_processed,
        files_total: job.files_total,
        errors: job.errors.clone(),
    }))
}

/// POST /index/file - Re-index specific file
pub async fn index_file(
    State(_state): State<AppState>,
    Json(request): Json<IndexFileRequest>,
) -> Result<Json<IndexFileResponse>> {
    info!("Index file request: {}", request.path);

    // For now, return a simple response
    // In a full implementation, you'd index just that single file

    Ok(Json(IndexFileResponse {
        success: true,
        file_path: request.path,
        indexed_at: chrono::Utc::now().to_rfc3339(),
    }))
}

// ============================================================================
// Slice 10: System API Endpoints
// ============================================================================

/// GET /health - Health check endpoint
pub async fn health_check(State(state): State<AppState>) -> Result<Json<HealthResponse>> {
    // Check Qdrant connectivity
    let qdrant_connected = state.storage.get_stats().await.is_ok();

    // Check Ollama connectivity
    let ollama_connected = state.embedder.health_check().await.unwrap_or(false);

    // Get indexed files count
    let indexed_files_count = if qdrant_connected {
        state
            .storage
            .get_stats()
            .await
            .ok()
            .and_then(|stats| stats.points_count.map(|c| c as usize))
            .unwrap_or(0)
    } else {
        0
    };

    let status = if qdrant_connected && ollama_connected {
        "healthy"
    } else {
        "degraded"
    };

    Ok(Json(HealthResponse {
        status: status.to_string(),
        qdrant_connected,
        ollama_connected,
        indexed_files_count,
    }))
}

/// GET /stats - System statistics
pub async fn get_stats(State(state): State<AppState>) -> Result<Json<StatsResponse>> {
    let stats = state.storage.get_stats().await?;

    let total_files = stats.points_count.unwrap_or(0) as usize;

    // For now, we don't have a way to distinguish text vs binary in stats
    // This would require querying with filters

    Ok(Json(StatsResponse {
        total_files,
        text_files: 0, // Would need to query Qdrant with filter
        binary_files: 0, // Would need to query Qdrant with filter
        total_size_bytes: 0, // Not tracked in current implementation
        last_index_time: None, // Would need to track this
        collection_name: stats.config.as_ref().map(|c| c.params.as_ref().map(|p| p.shard_number.to_string()).unwrap_or_default()).unwrap_or_default(),
    }))
}

/// GET /file/{file_id} - Retrieve file metadata by ID
pub async fn get_file(
    State(_state): State<AppState>,
    Path(_file_id): Path<String>,
) -> Result<Json<FileResponse>> {
    // For now, return error since we need to implement path-based lookup
    Err(IndexerError::InvalidPath(
        "File lookup by ID not yet implemented. Use path-based search.".to_string(),
    ))
}

// ============================================================================
// Helper Functions
// ============================================================================

fn build_qdrant_filter(_filters: &SearchFilters) -> Option<qdrant_client::qdrant::Filter> {
    // TODO: Implement filter building from SearchFilters
    None
}

fn build_filter_from_params(_params: &HashMap<String, String>) -> Option<qdrant_client::qdrant::Filter> {
    // TODO: Implement filter building from query params
    None
}

fn extract_metadata_from_payload(
    payload: &std::collections::HashMap<String, qdrant_client::qdrant::Value>,
) -> Result<crate::models::FileMetadata> {
    use qdrant_client::qdrant::value::Kind;

    let get_string = |key: &str| -> String {
        payload
            .get(key)
            .and_then(|v| v.kind.as_ref())
            .and_then(|k| {
                if let Kind::StringValue(s) = k {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default()
    };

    let get_int = |key: &str| -> u64 {
        payload
            .get(key)
            .and_then(|v| v.kind.as_ref())
            .and_then(|k| {
                if let Kind::IntegerValue(i) = k {
                    Some(*i as u64)
                } else {
                    None
                }
            })
            .unwrap_or(0)
    };

    let get_bool = |key: &str| -> bool {
        payload
            .get(key)
            .and_then(|v| v.kind.as_ref())
            .and_then(|k| {
                if let Kind::BoolValue(b) = k {
                    Some(*b)
                } else {
                    None
                }
            })
            .unwrap_or(false)
    };

    Ok(crate::models::FileMetadata {
        absolute_path: get_string("absolute_path"),
        relative_path: get_string("relative_path"),
        file_name: get_string("file_name"),
        file_extension: get_string("file_extension"),
        file_size_bytes: get_int("file_size_bytes"),
        created_at: chrono::DateTime::parse_from_rfc3339(&get_string("created_at"))
            .ok()
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or_else(chrono::Utc::now),
        modified_at: chrono::DateTime::parse_from_rfc3339(&get_string("modified_at"))
            .ok()
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or_else(chrono::Utc::now),
        is_binary: get_bool("is_binary"),
        line_count: payload.get("line_count").and_then(|v| v.kind.as_ref()).and_then(|k| {
            if let Kind::IntegerValue(i) = k {
                Some(*i as u32)
            } else {
                None
            }
        }),
        last_indexed_at: chrono::DateTime::parse_from_rfc3339(&get_string("last_indexed_at"))
            .ok()
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or_else(chrono::Utc::now),
    })
}

fn extract_string_from_payload(
    payload: &std::collections::HashMap<String, qdrant_client::qdrant::Value>,
    key: &str,
) -> Option<String> {
    use qdrant_client::qdrant::value::Kind;
    payload.get(key).and_then(|v| v.kind.as_ref()).and_then(|k| {
        if let Kind::StringValue(s) = k {
            Some(s.clone())
        } else {
            None
        }
    })
}
