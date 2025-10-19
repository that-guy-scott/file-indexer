use file_indexer::{Config, Result};
use file_indexer::api::{create_router, AppState, IndexerConfig};
use file_indexer::models::RuntimeConfig;
use file_indexer::services::Embedder;
use file_indexer::storage::{path_store, QdrantStorage};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing/logging
    setup_logging();

    info!("Starting file-indexer application");

    // Load configuration
    let config = match Config::load() {
        Ok(cfg) => {
            info!("Configuration loaded successfully");
            info!("Base path: {}", cfg.indexer.base_path.display());
            info!("Ollama host: {}", cfg.ollama.host);
            info!("Ollama model: {}", cfg.ollama.embedding_model);
            info!("Qdrant host: {}", cfg.qdrant.host);
            info!("Server will listen on {}:{}", cfg.server.host, cfg.server.port);
            cfg
        }
        Err(e) => {
            error!("Failed to load configuration: {}", e);
            return Err(e.into());
        }
    };

    // Initialize services
    info!("Initializing services...");

    let embedder = Embedder::new(config.ollama.host.clone(), config.ollama.embedding_model.clone());

    let storage = QdrantStorage::new(
        &config.qdrant.host,
        config.qdrant.collection_name.clone(),
        config.qdrant.vector_size,
    )
    .await?;

    // Ensure Qdrant collection exists
    info!("Ensuring Qdrant collection exists...");
    storage.ensure_collection().await?;

    // Load indexed paths from file
    info!("Loading indexed paths...");
    let paths = path_store::load_paths().unwrap_or_else(|e| {
        error!("Failed to load paths, starting with empty list: {}", e);
        Vec::new()
    });
    info!("Loaded {} indexed paths", paths.len());

    // Load runtime configuration
    info!("Loading runtime configuration...");
    let runtime_config = RuntimeConfig::load_or_default("runtime_config.toml");
    info!("Runtime configuration loaded:");
    info!("  Max lines to index: {}", runtime_config.search.max_lines_to_index);
    info!("  Hybrid search: {}% semantic / {}% keyword",
        (runtime_config.search.hybrid_semantic_weight * 100.0) as u8,
        (runtime_config.search.hybrid_keyword_weight * 100.0) as u8);
    info!("  Batch size: {}", runtime_config.performance.indexing_batch_size);

    // Create application state
    let app_state = AppState {
        embedder,
        storage,
        indexer_config: IndexerConfig {
            base_path: config.indexer.base_path.clone(),
            max_lines_to_index: config.indexer.max_lines_to_index,
        },
        jobs: Arc::new(RwLock::new(HashMap::new())),
        indexed_paths: Arc::new(RwLock::new(paths)),
        runtime_config: Arc::new(RwLock::new(runtime_config)),
    };

    // Create router with all routes
    let app = create_router(app_state);

    // Start HTTP server
    let addr = format!("{}:{}", config.server.host, config.server.port);
    let listener = tokio::net::TcpListener::bind(&addr).await.map_err(|e| {
        file_indexer::IndexerError::Config(format!("Failed to bind to {}: {}", addr, e))
    })?;

    info!("Server listening on {}", addr);
    info!("API endpoints:");
    info!("  POST   /search - Semantic search");
    info!("  GET    /search/metadata - Metadata search");
    info!("  POST   /index - Start indexing");
    info!("  GET    /index/status/:job_id - Check job status");
    info!("  POST   /index/file - Index single file");
    info!("  GET    /health - Health check");
    info!("  GET    /stats - System statistics");
    info!("  GET    /file/:file_id - Get file metadata");

    axum::serve(listener, app).await.map_err(|e| {
        file_indexer::IndexerError::Config(format!("Server error: {}", e))
    })?;

    Ok(())
}

fn setup_logging() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "file_indexer=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logging_setup() {
        // Just verify the function doesn't panic
        setup_logging();
    }
}
