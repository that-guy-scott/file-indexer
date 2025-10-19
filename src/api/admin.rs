use crate::errors::{IndexerError, Result};
use crate::models::{IndexPath, IndexStatus};
use crate::services::Indexer;
use crate::storage::path_store;
use crate::api::handlers::AppState;
use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tracing::{error, info, warn};
use tokio::fs;

// ============================================================================
// Admin API Request/Response Types
// ============================================================================

#[derive(Debug, Deserialize, Serialize)]
pub struct AddPathRequest {
    pub path: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
pub struct AddPathResponse {
    pub id: String,
    pub path: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
pub struct PathListResponse {
    pub paths: Vec<PathInfo>,
}

#[derive(Debug, Serialize)]
pub struct PathInfo {
    pub id: String,
    pub path: String,
    pub label: String,
    pub status: IndexStatus,
    pub file_count: usize,
    pub last_indexed: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct IndexPathResponse {
    pub success: bool,
    pub message: String,
    pub job_id: Option<String>,
}

// ============================================================================
// Admin API Handlers
// ============================================================================

/// GET /admin/paths - List all indexed paths
pub async fn list_paths(State(state): State<AppState>) -> Result<Json<PathListResponse>> {
    let paths = state.indexed_paths.read().await;

    let path_infos: Vec<PathInfo> = paths
        .iter()
        .map(|p| PathInfo {
            id: p.id.clone(),
            path: p.path.display().to_string(),
            label: p.label.clone(),
            status: p.status.clone(),
            file_count: p.file_count,
            last_indexed: p.last_indexed.map(|dt| dt.to_rfc3339()),
        })
        .collect();

    Ok(Json(PathListResponse {
        paths: path_infos,
    }))
}

/// POST /admin/paths - Add a new path to index
pub async fn add_path(
    State(state): State<AppState>,
    Json(request): Json<AddPathRequest>,
) -> Result<impl IntoResponse> {
    info!("Adding new path: {} ({})", request.path, request.label);

    // Validate path exists and is a directory
    let path = PathBuf::from(&request.path);
    if !path.exists() {
        return Err(IndexerError::InvalidPath(format!(
            "Path does not exist: {}",
            request.path
        )));
    }

    if !path.is_dir() {
        return Err(IndexerError::InvalidPath(format!(
            "Path is not a directory: {}",
            request.path
        )));
    }

    // Create new IndexPath
    let index_path = IndexPath::new(path.clone(), request.label.clone());
    let response = AddPathResponse {
        id: index_path.id.clone(),
        path: request.path.clone(),
        label: request.label.clone(),
    };

    // Add to state
    let mut paths = state.indexed_paths.write().await;
    paths.push(index_path);

    // Save to file
    if let Err(e) = path_store::save_paths(&paths) {
        warn!("Failed to save paths to file: {}", e);
    }

    info!("Path added successfully: {}", response.id);
    Ok((StatusCode::CREATED, Json(response)))
}

/// POST /admin/paths/{id}/index - Trigger indexing for a specific path
pub async fn index_path(
    AxumPath(path_id): AxumPath<String>,
    State(state): State<AppState>,
) -> Result<Json<IndexPathResponse>> {
    info!("Indexing path: {}", path_id);

    // Find the path
    let mut paths = state.indexed_paths.write().await;
    let index_path = paths
        .iter_mut()
        .find(|p| p.id == path_id)
        .ok_or_else(|| IndexerError::InvalidPath(format!("Path not found: {}", path_id)))?;

    // Check if already indexing
    if index_path.is_indexing() {
        return Ok(Json(IndexPathResponse {
            success: false,
            message: "Path is already being indexed".to_string(),
            job_id: None,
        }));
    }

    // Mark as indexing
    let path = index_path.path.clone();
    let path_label = index_path.label.clone();
    index_path.set_indexing();

    // Release the lock before starting the indexing process
    drop(paths);

    // Spawn indexing task in background
    let state_clone = state.clone();
    let path_id_clone = path_id.clone();
    tokio::spawn(async move {
        info!("Starting background indexing for path: {}", path_id_clone);

        // Create indexer for this specific path
        match Indexer::new(
            &path,
            state_clone.indexer_config.max_lines_to_index,
            state_clone.embedder.clone(),
            state_clone.storage.clone(),
        ) {
            Ok(indexer) => {
                // Index the directory
                match indexer.index_directory_with_path_id(false, &path_id_clone, &path_label).await {
                    Ok(job) => {
                        info!(
                            "Indexing completed for path {}: {} files processed",
                            path_id_clone, job.files_processed
                        );

                        // Update path status
                        let mut paths = state_clone.indexed_paths.write().await;
                        if let Some(index_path) = paths.iter_mut().find(|p| p.id == path_id_clone) {
                            index_path.update_index_completion(job.files_processed);
                        }

                        // Save to file
                        if let Err(e) = path_store::save_paths(&paths) {
                            warn!("Failed to save paths after indexing: {}", e);
                        }
                    }
                    Err(e) => {
                        error!("Indexing failed for path {}: {}", path_id_clone, e);

                        // Update path status to error
                        let mut paths = state_clone.indexed_paths.write().await;
                        if let Some(index_path) = paths.iter_mut().find(|p| p.id == path_id_clone) {
                            index_path.set_error(e.to_string());
                        }

                        // Save to file
                        if let Err(e) = path_store::save_paths(&paths) {
                            warn!("Failed to save paths after error: {}", e);
                        }
                    }
                }
            }
            Err(e) => {
                error!("Failed to create indexer for path {}: {}", path_id_clone, e);

                // Update path status to error
                let mut paths = state_clone.indexed_paths.write().await;
                if let Some(index_path) = paths.iter_mut().find(|p| p.id == path_id_clone) {
                    index_path.set_error(e.to_string());
                }

                // Save to file
                if let Err(e) = path_store::save_paths(&paths) {
                    warn!("Failed to save paths after indexer creation error: {}", e);
                }
            }
        }
    });

    Ok(Json(IndexPathResponse {
        success: true,
        message: format!("Indexing started for path: {}", path_id),
        job_id: Some(path_id),
    }))
}

/// DELETE /admin/qdrant/flush - Delete all points from Qdrant
pub async fn flush_qdrant(State(state): State<AppState>) -> Result<impl IntoResponse> {
    info!("Flushing all data from Qdrant");

    // Delete all points
    let count = state.storage.delete_all_points().await?;

    // Reset file counts for all paths
    let mut paths = state.indexed_paths.write().await;
    for path in paths.iter_mut() {
        path.file_count = 0;
        path.last_indexed = None;
    }

    info!("Qdrant flushed successfully: {} points deleted", count);

    #[derive(Serialize)]
    struct FlushResponse {
        success: bool,
        message: String,
        points_deleted: usize,
    }

    Ok(Json(FlushResponse {
        success: true,
        message: format!("Successfully deleted {} points from Qdrant", count),
        points_deleted: count,
    }))
}

/// GET /admin/paths/{id}/gitignore - Get .gitignore patterns for a path
pub async fn get_gitignore(
    AxumPath(path_id): AxumPath<String>,
    State(state): State<AppState>,
) -> Result<impl IntoResponse> {
    // Find the path
    let paths = state.indexed_paths.read().await;
    let index_path = paths
        .iter()
        .find(|p| p.id == path_id)
        .ok_or_else(|| IndexerError::InvalidPath(format!("Path not found: {}", path_id)))?;

    let gitignore_path = index_path.path.join(".gitignore");

    // Read .gitignore file
    let patterns = if gitignore_path.exists() {
        let content = fs::read_to_string(&gitignore_path)
            .await
            .map_err(|e| IndexerError::FileAccess(format!("Failed to read .gitignore: {}", e)))?;

        // Parse into lines, filter out comments and empty lines
        content
            .lines()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| line.to_string())
            .collect()
    } else {
        Vec::new()
    };

    #[derive(Serialize)]
    struct GitignoreResponse {
        patterns: Vec<String>,
        path: String,
    }

    Ok(Json(GitignoreResponse {
        patterns,
        path: gitignore_path.display().to_string(),
    }))
}

/// POST /admin/paths/{id}/gitignore - Add pattern to .gitignore
pub async fn add_gitignore_pattern(
    AxumPath(path_id): AxumPath<String>,
    State(state): State<AppState>,
    Json(request): Json<AddGitignoreRequest>,
) -> Result<impl IntoResponse> {
    // Find the path
    let paths = state.indexed_paths.read().await;
    let index_path = paths
        .iter()
        .find(|p| p.id == path_id)
        .ok_or_else(|| IndexerError::InvalidPath(format!("Path not found: {}", path_id)))?;

    let gitignore_path = index_path.path.join(".gitignore");

    // Append pattern to .gitignore
    let pattern = request.pattern.trim();
    if pattern.is_empty() {
        return Err(IndexerError::InvalidPath("Pattern cannot be empty".to_string()));
    }

    let mut content = if gitignore_path.exists() {
        fs::read_to_string(&gitignore_path)
            .await
            .map_err(|e| IndexerError::FileAccess(format!("Failed to read .gitignore: {}", e)))?
    } else {
        String::new()
    };

    // Add newline if file doesn't end with one
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }

    content.push_str(pattern);
    content.push('\n');

    fs::write(&gitignore_path, content)
        .await
        .map_err(|e| IndexerError::FileAccess(format!("Failed to write .gitignore: {}", e)))?;

    info!("Added pattern '{}' to .gitignore at {}", pattern, gitignore_path.display());

    #[derive(Serialize)]
    struct AddGitignoreResponse {
        success: bool,
        pattern: String,
    }

    Ok(Json(AddGitignoreResponse {
        success: true,
        pattern: pattern.to_string(),
    }))
}

#[derive(Deserialize)]
pub struct AddGitignoreRequest {
    pub pattern: String,
}

/// PATCH /admin/paths/{id}/reset - Reset a stuck path back to Active status
pub async fn reset_path_status(
    AxumPath(path_id): AxumPath<String>,
    State(state): State<AppState>,
) -> Result<impl IntoResponse> {
    info!("Resetting status for path: {}", path_id);

    let mut paths = state.indexed_paths.write().await;
    let index_path = paths
        .iter_mut()
        .find(|p| p.id == path_id)
        .ok_or_else(|| IndexerError::InvalidPath(format!("Path not found: {}", path_id)))?;

    index_path.set_active();

    // Save to file
    if let Err(e) = path_store::save_paths(&paths) {
        warn!("Failed to save paths after reset: {}", e);
    }

    info!("Path status reset to Active: {}", path_id);

    #[derive(Serialize)]
    struct ResetResponse {
        success: bool,
        message: String,
    }

    Ok(Json(ResetResponse {
        success: true,
        message: "Path status reset to Active".to_string(),
    }))
}
