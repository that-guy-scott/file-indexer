use crate::api::admin;
use crate::api::handlers::*;
use axum::{
    routing::{delete, get, patch, post},
    Router,
};
use tower_http::{
    services::ServeDir,
    trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer},
};
use tracing::Level;

pub fn create_router(state: AppState) -> Router {
    Router::new()
        // Slice 12: Search Page Frontend - Serve UI at root
        .route("/", get(serve_index))
        .route("/admin.html", get(serve_admin))
        .nest_service("/static", ServeDir::new("static"))
        // Search endpoints (Slice 8)
        .route("/search", post(search))
        .route("/search/metadata", get(search_metadata))
        // Index management endpoints (Slice 9)
        .route("/index", post(start_index))
        .route("/index/status/:job_id", get(get_index_status))
        .route("/index/file", post(index_file))
        // System endpoints (Slice 10)
        .route("/health", get(health_check))
        .route("/stats", get(get_stats))
        .route("/file/:file_id", get(get_file))
        // Slice 13: Admin endpoints - Path management
        .route("/admin/paths", get(admin::list_paths))
        .route("/admin/paths", post(admin::add_path))
        .route("/admin/paths/:id/index", post(admin::index_path))
        .route("/admin/paths/:id/reset", patch(admin::reset_path_status))
        .route("/admin/paths/:id/gitignore", get(admin::get_gitignore))
        .route("/admin/paths/:id/gitignore", post(admin::add_gitignore_pattern))
        .route("/admin/qdrant/flush", delete(admin::flush_qdrant))
        // Admin endpoints - Runtime configuration
        .route("/admin/config", get(admin::get_runtime_config))
        .route("/admin/config", patch(admin::update_runtime_config))
        .with_state(state)
        // Slice 11: Add request/response logging middleware
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
}
