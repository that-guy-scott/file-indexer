# File Indexer - Complete Code Interface Reference

**Purpose**: This document is a comprehensive interface map for Claude Code to quickly understand the complete project structure, all types, methods, and how components interact. Everything is documented here for instant reference.

**Last Updated**: 2025-10-18

---

## Table of Contents
1. [Module Dependency Graph](#module-dependency-graph)
2. [Data Models (models/)](#data-models)
3. [Error Types (errors.rs)](#error-types)
4. [Configuration (config.rs)](#configuration)
5. [Services Layer (services/)](#services-layer)
6. [Storage Layer (storage/)](#storage-layer)
7. [API Layer (api/)](#api-layer)
8. [Main Entry Point (main.rs)](#main-entry-point)
9. [Data Flow Pipeline](#data-flow-pipeline)
10. [Key Implementation Details](#key-implementation-details)

---

## Module Dependency Graph

```
┌─────────────────────────────────────────────────────────────┐
│                         main.rs                              │
│  - Initializes services, creates AppState, starts server    │
└────────────────────┬────────────────────────────────────────┘
                     │
          ┌──────────┴──────────┐
          ▼                     ▼
    ┌──────────┐          ┌──────────┐
    │ config.rs│          │ api/     │
    └──────────┘          │ routes.rs│
                          │ handlers │
                          └─────┬────┘
                                │
                    ┌───────────┼───────────┐
                    ▼           ▼           ▼
              ┌──────────┐ ┌─────────┐ ┌──────────┐
              │ services/│ │storage/ │ │ models/  │
              │ indexer  │ │ qdrant  │ │ api.rs   │
              └────┬─────┘ └─────────┘ └──────────┘
                   │
       ┌───────────┼───────────┐
       ▼           ▼           ▼
  ┌─────────┐ ┌─────────┐ ┌──────────┐
  │ scanner │ │processor│ │ embedder │
  └─────────┘ └─────────┘ └──────────┘
       │           │           │
       └───────────┼───────────┘
                   ▼
            ┌─────────────┐
            │ models/     │
            │file_metadata│
            └─────────────┘
                   │
                   ▼
            ┌──────────┐
            │ errors.rs│
            └──────────┘
```

**Dependencies Flow**:
- `main.rs` → Config, API, Services, Storage
- `api/handlers.rs` → Services (Indexer, Embedder), Storage (QdrantStorage), Models (API types)
- `services/indexer.rs` → Scanner, Processor, Embedder, Storage
- All modules → `errors.rs`, `models/file_metadata.rs`

---

## Data Models

### Module: `models/file_metadata.rs`

#### `FileMetadata` Struct
Core data structure representing file information.

```rust
pub struct FileMetadata {
    pub absolute_path: String,          // Canonical absolute path
    pub relative_path: String,          // Relative to base_path
    pub file_name: String,              // File name only (e.g., "test.txt")
    pub file_extension: String,         // Lowercase extension (e.g., "txt")
    pub file_size_bytes: u64,           // File size in bytes
    pub created_at: DateTime<Utc>,      // File creation timestamp
    pub modified_at: DateTime<Utc>,     // Last modification timestamp
    pub is_binary: bool,                // true = binary, false = text
    pub line_count: Option<u32>,        // Some(n) for text files, None for binary
    pub last_indexed_at: DateTime<Utc>,// When this file was last indexed
}
```

**Traits**: `Debug`, `Clone`, `Serialize`, `Deserialize`, `PartialEq`

**Methods**:
```rust
// Generate deterministic SHA-256 hash ID from path
pub fn generate_file_id(absolute_path: &str) -> String

// Get the file ID for this metadata instance
pub fn file_id(&self) -> String

// Extract lowercase extension from path
pub fn extract_extension(path: &Path) -> String

// Extract file name from path
pub fn extract_file_name(path: &Path) -> String
```

---

### Module: `models/api.rs`

All HTTP API request/response types.

#### Index Operations

```rust
// POST /index request
pub struct IndexRequest {
    pub path: Option<String>,           // Override base_path
    pub recursive: bool,                // Default: true
    pub force_reindex: bool,            // Default: false
}

// POST /index response
pub struct IndexResponse {
    pub job_id: String,                 // UUID for tracking
    pub status: String,                 // "started"
    pub message: String,                // Human-readable message
}

// GET /index/status/{job_id} response
pub struct IndexStatusResponse {
    pub job_id: String,
    pub status: JobStatus,              // Enum: Started | InProgress | Completed | Failed
    pub files_processed: usize,
    pub files_total: usize,
    pub errors: Vec<String>,
}

// Job status enum
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Started,
    InProgress,
    Completed,
    Failed,
}

// POST /index/file request
pub struct IndexFileRequest {
    pub path: String,
}

// POST /index/file response
pub struct IndexFileResponse {
    pub success: bool,
    pub file_path: String,
    pub indexed_at: String,             // ISO 8601 timestamp
}
```

#### Search Operations

```rust
// POST /search request
pub struct SearchRequest {
    pub query: String,                  // Search query text
    pub limit: usize,                   // Default: 10
    pub filters: Option<SearchFilters>,
    pub include_binary: bool,           // Default: false
}

// Search filters
pub struct SearchFilters {
    pub file_extension: Option<Vec<String>>,        // e.g., ["rs", "py"]
    pub modified_after: Option<String>,             // ISO 8601 timestamp
    pub path_pattern: Option<String>,               // e.g., "*/src/*"
}

// POST /search response
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub total: usize,
    pub query_time_ms: u64,
}

// Individual search result
pub struct SearchResult {
    pub score: f32,                     // Similarity score (0.0-1.0)
    pub metadata: FileMetadata,         // Full file metadata
    pub content_preview: Option<String>,// First N lines (text files only)
}

// GET /search/metadata response
pub struct MetadataSearchResponse {
    pub results: Vec<FileMetadata>,
    pub total: usize,
}
```

#### File Operations

```rust
// GET /file/{file_id} response
pub struct FileResponse {
    pub metadata: FileMetadata,
    pub content_preview: Option<String>,
}
```

#### System Operations

```rust
// GET /health response
pub struct HealthResponse {
    pub status: String,                 // "healthy" | "degraded"
    pub qdrant_connected: bool,
    pub ollama_connected: bool,
    pub indexed_files_count: usize,
}

// GET /stats response
pub struct StatsResponse {
    pub total_files: usize,
    pub text_files: usize,
    pub binary_files: usize,
    pub total_size_bytes: u64,
    pub last_index_time: Option<String>,
    pub collection_name: String,
}
```

**Helper Functions**:
```rust
fn default_true() -> bool { true }
fn default_limit() -> usize { 10 }
```

---

## Error Types

### Module: `errors.rs`

```rust
#[derive(Error, Debug)]
pub enum IndexerError {
    #[error("File access error: {0}")]
    FileAccess(String),

    #[error("Embedding generation error: {0}")]
    Embedding(String),

    #[error("Qdrant error: {0}")]
    Qdrant(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Invalid UTF-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),

    #[error("Job not found: {0}")]
    JobNotFound(String),

    #[error("Invalid path: {0}")]
    InvalidPath(String),
}

// Type alias for Result with IndexerError
pub type Result<T> = std::result::Result<T, IndexerError>;
```

**From Implementations**:
- `From<config::ConfigError>` → `IndexerError::Config`
- `From<std::io::Error>` → `IndexerError::Io`
- `From<reqwest::Error>` → `IndexerError::Http`
- `From<serde_json::Error>` → `IndexerError::Json`
- `From<std::string::FromUtf8Error>` → `IndexerError::Utf8`

**HTTP Status Code Mapping** (in `api/handlers.rs`):
- `FileAccess` → 404 NOT_FOUND
- `Embedding` → 502 BAD_GATEWAY
- `Qdrant` → 502 BAD_GATEWAY
- `Config` → 500 INTERNAL_SERVER_ERROR
- `InvalidPath` → 400 BAD_REQUEST
- `JobNotFound` → 404 NOT_FOUND
- Default → 500 INTERNAL_SERVER_ERROR

---

## Configuration

### Module: `config.rs`

```rust
// Main configuration struct
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub indexer: IndexerConfig,
    pub ollama: OllamaConfig,
    pub qdrant: QdrantConfig,
    pub server: ServerConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexerConfig {
    pub base_path: PathBuf,             // Directory to index
    pub max_lines_to_index: usize,      // Lines to read from text files (default: 100)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaConfig {
    pub host: String,                   // e.g., "http://localhost:11434"
    pub embedding_model: String,        // e.g., "qwen3-embedding:4b"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QdrantConfig {
    pub host: String,                   // e.g., "http://localhost:6334"
    pub collection_name: String,        // e.g., "file_index"
    pub vector_size: usize,             // e.g., 2560 for qwen3-embedding:4b
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,                   // e.g., "0.0.0.0"
    pub port: u16,                      // e.g., 8080
}
```

**Methods**:
```rust
impl Config {
    /// Load from config.toml with env var overrides (INDEXER_* prefix)
    pub fn load() -> Result<Self, config::ConfigError>
}
```

**Configuration Priority**:
1. Environment variables (e.g., `INDEXER_BASE_PATH`, `INDEXER_SERVER_PORT`)
2. `config.toml` file in working directory

---

## Services Layer

### Module: `services/scanner.rs`

Responsible for directory traversal and collecting file metadata.

#### `Scanner` Struct
```rust
#[derive(Debug)]
pub struct Scanner {
    base_path: PathBuf,                 // Private: base directory to scan
}
```

**Methods**:
```rust
impl Scanner {
    /// Create new scanner, validates path exists and is directory
    pub fn new<P: AsRef<Path>>(base_path: P) -> Result<Self>

    /// Scan directory tree, return all files found
    /// - Follows symlinks: false (avoids cycles)
    /// - Skips permission errors (logs warning)
    /// - Returns only files, not directories
    pub fn scan(&self) -> Vec<ScannedFile>

    /// Internal: collect metadata for single file
    fn collect_file_metadata(&self, entry: &walkdir::DirEntry) -> Result<ScannedFile>
}
```

#### `ScannedFile` Struct
Intermediate structure before processing (binary detection, content reading).

```rust
#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub absolute_path: String,          // Canonicalized absolute path
    pub relative_path: String,          // Relative to base_path
    pub file_name: String,              // File name only
    pub file_extension: String,         // Lowercase extension
    pub file_size_bytes: u64,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
}
```

**Key Behavior**:
- Uses `walkdir` crate for recursive traversal
- Canonicalizes paths (resolves `.`, `..`, symlinks)
- Extracts relative paths by stripping `base_path` prefix
- Handles timestamp conversion from system time to UTC

---

### Module: `services/processor.rs`

Determines if files are binary/text and reads content from text files.

#### Constants
```rust
const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "rs", "py", "js", "ts", "json", "yaml", "yml",
    "toml", "xml", "html", "css", "sh", "bash", "c", "cpp", "h",
    "java", "go", "rb", "php", "sql", "log", "csv", "ini", "env",
    "jsx", "tsx", "vue", "svelte", "astro", "dockerfile",
    "makefile", "cmake", "gradle", "maven"
];
```

#### `Processor` Struct
```rust
#[derive(Clone)]
pub struct Processor {
    max_lines_to_index: usize,          // Private: configurable limit
}
```

**Methods**:
```rust
impl Processor {
    pub fn new(max_lines_to_index: usize) -> Self

    /// Process file: determine binary/text, read content if text
    pub fn process(&self, scanned_file: &ScannedFile) -> Result<ProcessedFile>

    /// Binary detection strategy:
    /// 1. Check extension against TEXT_EXTENSIONS whitelist
    /// 2. If unknown, read first 8KB and attempt UTF-8 validation
    /// Returns: true = binary, false = text
    fn is_binary(&self, file_path: &str, extension: &str) -> Result<bool>

    /// Read first N lines from text file
    /// Returns: (content_preview, total_line_count)
    fn read_text_content(&self, file_path: &str) -> Result<(String, u32)>
}
```

#### `ProcessedFile` Struct
```rust
#[derive(Debug, Clone)]
pub struct ProcessedFile {
    pub scanned_file: ScannedFile,      // Original scan data
    pub is_binary: bool,
    pub content_preview: Option<String>,// Some(text) for text files, None for binary
    pub line_count: Option<u32>,        // Some(n) for text files, None for binary
}
```

**Key Behavior**:
- Extension whitelist checked first (fast path)
- UTF-8 validation on first 8KB for unknown extensions
- Content preview: joins first N lines with `\n`
- Always counts total lines (even if only reading first N)
- Read errors → treated as binary files

---

### Module: `services/embedder.rs`

Interfaces with Ollama API to generate vector embeddings.

#### Internal Types
```rust
// Ollama API request
#[derive(Debug, Serialize)]
struct EmbedRequest {
    model: String,
    input: String,
}

// Ollama API response
#[derive(Debug, Deserialize)]
struct EmbedResponse {
    embeddings: Vec<Vec<f32>>,
}
```

#### `Embedder` Struct
```rust
#[derive(Clone)]
pub struct Embedder {
    client: Client,                     // reqwest HTTP client
    host: String,                       // Ollama server URL
    model: String,                      // Embedding model name
    max_retries: usize,                 // Fixed at 3
}
```

**Methods**:
```rust
impl Embedder {
    pub fn new(host: String, model: String) -> Self

    /// Generate embedding with retry logic
    /// - Exponential backoff: 100ms * 2^attempt
    /// - Max retries: 3
    /// - Returns error if text is empty
    pub async fn generate_embedding(&self, text: &str) -> Result<Vec<f32>>

    /// Single embedding attempt (internal)
    async fn try_generate_embedding(&self, text: &str) -> Result<Vec<f32>>

    /// Check Ollama connectivity
    pub async fn health_check(&self) -> Result<bool>
}
```

**API Endpoints Used**:
- `POST {host}/api/embed` - Generate embeddings
- `GET {host}/api/version` - Health check

**Key Behavior**:
- Extracts first embedding from response array
- Retry delays: 100ms, 200ms, 400ms
- Returns `IndexerError::Embedding` on failure
- Validates non-empty text input

---

### Module: `services/indexer.rs`

Main orchestrator for the indexing pipeline.

#### `JobStatus` Enum
```rust
#[derive(Debug, Clone, PartialEq)]
pub enum JobStatus {
    Started,        // Job created, not yet processing
    InProgress,     // Currently processing files
    Completed,      // All files processed successfully
    Failed,         // Completed with errors
}
```

#### `IndexingJob` Struct
```rust
#[derive(Debug, Clone)]
pub struct IndexingJob {
    pub job_id: String,                 // UUID v4
    pub status: JobStatus,
    pub files_processed: usize,
    pub files_total: usize,
    pub errors: Vec<String>,
}
```

**Methods**:
```rust
impl IndexingJob {
    pub fn new() -> Self                // Creates with UUID, Started status
}

impl Default for IndexingJob {
    fn default() -> Self                // Calls new()
}
```

#### `Indexer` Struct
```rust
pub struct Indexer {
    scanner: Scanner,
    processor: Processor,
    embedder: Arc<Embedder>,
    storage: Arc<QdrantStorage>,
    batch_size: usize,                  // Fixed at 100
}
```

**Methods**:
```rust
impl Indexer {
    /// Create new indexer with dependencies
    pub fn new(
        base_path: impl AsRef<Path>,
        max_lines_to_index: usize,
        embedder: Embedder,
        storage: QdrantStorage,
    ) -> Result<Self>

    /// Main indexing pipeline
    /// - Scans directory
    /// - Processes files in parallel (10 concurrent)
    /// - Batches Qdrant upserts (100 files per batch)
    /// - Returns job with final status
    pub async fn index_directory(&self, force_reindex: bool) -> Result<IndexingJob>
}
```

**Helper Functions**:
```rust
/// Process single file through pipeline
/// Returns: (file_id, metadata, vector, content_preview)
async fn process_single_file(
    scanned_file: ScannedFile,
    processor: Processor,
    embedder: Arc<Embedder>,
    _force_reindex: bool,
) -> Result<(String, FileMetadata, Option<Vec<f32>>, Option<String>)>

/// Create FileMetadata from ScannedFile + ProcessedFile
fn create_file_metadata(
    scanned: &ScannedFile,
    processed: &ProcessedFile,
) -> FileMetadata
```

**Concurrency Model**:
- **Parallel processing**: 10 files simultaneously (Tokio semaphore)
- **Batch uploads**: Accumulate 100 points before Qdrant upsert
- **Shared state**: Mutex-protected job status and batch buffer
- **Task spawning**: Each file processed in separate Tokio task

**Processing Flow**:
1. Ensure Qdrant collection exists
2. Scan directory → get all files
3. For each file (in parallel):
   - Process (binary detection, content reading)
   - Generate embedding (text files only)
   - Add to batch
   - Flush batch if size >= 100
4. Flush final batch
5. Update job status (Completed or Failed)

---

## Storage Layer

### Module: `storage/qdrant.rs`

Manages Qdrant vector database operations.

#### Helper Functions
```rust
/// Generate deterministic UUID v5 from file path
/// Uses DNS namespace UUID as base
fn file_path_to_uuid(path: &str) -> Uuid

// DNS namespace constant
const NAMESPACE: Uuid = Uuid::from_bytes([
    0x6b, 0xa7, 0xb8, 0x10, 0x9d, 0xad, 0x11, 0xd1,
    0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30, 0xc8,
]);
```

#### `QdrantStorage` Struct
```rust
#[derive(Clone)]
pub struct QdrantStorage {
    client: Qdrant,                     // Qdrant client
    collection_name: String,
    vector_size: u64,
}
```

**Methods**:
```rust
impl QdrantStorage {
    /// Get vector size for this storage instance
    pub fn vector_size(&self) -> usize

    /// Connect to Qdrant server
    pub async fn new(host: &str, collection_name: String, vector_size: usize) -> Result<Self>

    /// Ensure collection exists, create if missing
    /// - Distance metric: Cosine
    /// - Vector size: configurable (e.g., 2560)
    pub async fn ensure_collection(&self) -> Result<()>

    /// Upsert single point (insert or update)
    pub async fn upsert_point(
        &self,
        file_id: &str,
        metadata: &FileMetadata,
        vector: Option<Vec<f32>>,
        content_preview: Option<String>,
    ) -> Result<()>

    /// Batch upsert multiple points
    /// - More efficient than individual upserts
    /// - Typical batch size: 100 files
    pub async fn upsert_points_batch(
        &self,
        points_data: Vec<(String, FileMetadata, Option<Vec<f32>>, Option<String>)>,
    ) -> Result<()>

    /// Retrieve point by file path (generates UUID internally)
    pub async fn get_point_by_path(&self, file_path: &str) -> Result<Option<RetrievedPoint>>

    /// Get point by SHA-256 file_id (deprecated, use get_point_by_path)
    pub async fn get_point(&self, _file_id: &str) -> Result<Option<RetrievedPoint>>

    /// Vector similarity search
    pub async fn search(
        &self,
        query_vector: Vec<f32>,
        limit: usize,
        filter: Option<Filter>,
    ) -> Result<Vec<ScoredPoint>>

    /// Get collection statistics
    pub async fn get_stats(&self) -> Result<CollectionInfo>

    /// Internal: Create PointStruct from file data
    fn create_point(
        &self,
        file_id: &str,
        metadata: &FileMetadata,
        vector: Option<Vec<f32>>,
        content_preview: Option<String>,
    ) -> Result<PointStruct>
}
```

**Qdrant Point Structure**:
```rust
PointStruct {
    id: String,                         // UUID v5 from absolute_path
    vector: Vec<f32>,                   // Embedding OR zero vector (binary files)
    payload: {
        "file_id": String,              // SHA-256 of absolute_path
        "absolute_path": String,
        "relative_path": String,
        "file_name": String,
        "file_extension": String,
        "file_size_bytes": i64,
        "created_at": String,           // ISO 8601 (RFC3339)
        "modified_at": String,          // ISO 8601
        "is_binary": bool,
        "line_count": i64,              // Optional (text files only)
        "last_indexed_at": String,      // ISO 8601
        "content_preview": String,      // Optional (text files only)
    }
}
```

**Key Behavior**:
- **Point ID**: UUID v5 from absolute path (deterministic, idempotent updates)
- **File ID**: SHA-256 hash stored in payload for reference
- **Zero vectors**: Binary files get `vec![0.0; vector_size]` (no semantic meaning)
- **Upsert semantics**: Same ID → update existing point
- **Distance metric**: Cosine similarity

---

## API Layer

### Module: `api/handlers.rs`

HTTP request handlers and application state.

#### Application State
```rust
#[derive(Clone)]
pub struct AppState {
    pub embedder: Embedder,
    pub storage: QdrantStorage,
    pub indexer_config: IndexerConfig,
    pub jobs: Arc<RwLock<HashMap<String, IndexingJob>>>,
}

#[derive(Clone)]
pub struct IndexerConfig {
    pub base_path: std::path::PathBuf,
    pub max_lines_to_index: usize,
}
```

#### Handler Functions

**Search Endpoints**:
```rust
/// POST /search - Semantic search with filters
pub async fn search(
    State(state): State<AppState>,
    Json(request): Json<SearchRequest>,
) -> Result<Json<SearchResponse>>

/// GET /search/metadata - Metadata-only search (no semantic)
pub async fn search_metadata(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<MetadataSearchResponse>>
```

**Index Management Endpoints**:
```rust
/// POST /index - Start indexing operation (background task)
pub async fn start_index(
    State(state): State<AppState>,
    Json(request): Json<IndexRequest>,
) -> Result<Json<IndexResponse>>

/// GET /index/status/{job_id} - Check job progress
pub async fn get_index_status(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<IndexStatusResponse>>

/// POST /index/file - Re-index single file (stub)
pub async fn index_file(
    State(_state): State<AppState>,
    Json(request): Json<IndexFileRequest>,
) -> Result<Json<IndexFileResponse>>
```

**System Endpoints**:
```rust
/// GET /health - Service health check
pub async fn health_check(
    State(state): State<AppState>
) -> Result<Json<HealthResponse>>

/// GET /stats - Collection statistics
pub async fn get_stats(
    State(state): State<AppState>
) -> Result<Json<StatsResponse>>

/// GET /file/{file_id} - Get file by ID (not implemented)
pub async fn get_file(
    State(_state): State<AppState>,
    Path(_file_id): Path<String>,
) -> Result<Json<FileResponse>>
```

#### Helper Functions
```rust
/// Build Qdrant filter from SearchFilters (TODO: not implemented)
fn build_qdrant_filter(_filters: &SearchFilters) -> Option<qdrant_client::qdrant::Filter>

/// Build filter from query params (TODO: not implemented)
fn build_filter_from_params(_params: &HashMap<String, String>) -> Option<qdrant_client::qdrant::Filter>

/// Extract FileMetadata from Qdrant payload
fn extract_metadata_from_payload(
    payload: &std::collections::HashMap<String, qdrant_client::qdrant::Value>,
) -> Result<FileMetadata>

/// Extract string value from Qdrant payload
fn extract_string_from_payload(
    payload: &std::collections::HashMap<String, qdrant_client::qdrant::Value>,
    key: &str,
) -> Option<String>
```

**Error Response Handling**:
```rust
impl IntoResponse for IndexerError {
    // Maps errors to HTTP status codes + JSON error response
    fn into_response(self) -> Response
}
```

---

### Module: `api/routes.rs`

HTTP route definitions.

```rust
/// Create Axum router with all endpoints + middleware
pub fn create_router(state: AppState) -> Router
```

**Route Mapping**:
```
POST   /search              → search()
GET    /search/metadata     → search_metadata()
POST   /index               → start_index()
GET    /index/status/:job_id → get_index_status()
POST   /index/file          → index_file()
GET    /health              → health_check()
GET    /stats               → get_stats()
GET    /file/:file_id       → get_file()
```

**Middleware**:
- `TraceLayer` - HTTP request/response logging (INFO level)
- State management via Axum's state system

---

## Main Entry Point

### Module: `main.rs`

```rust
#[tokio::main]
async fn main() -> Result<()>
```

**Startup Flow**:
1. **Initialize logging** (`setup_logging()`)
   - Uses `tracing-subscriber`
   - Default filter: `file_indexer=debug,tower_http=debug`
   - Can override with `RUST_LOG` env var

2. **Load configuration** (`Config::load()`)
   - Reads `config.toml`
   - Applies env var overrides
   - Logs all config values

3. **Initialize services**:
   ```rust
   let embedder = Embedder::new(host, model);
   let storage = QdrantStorage::new(host, collection, vector_size).await?;
   storage.ensure_collection().await?;
   ```

4. **Create application state**:
   ```rust
   let app_state = AppState {
       embedder,
       storage,
       indexer_config: IndexerConfig { base_path, max_lines },
       jobs: Arc::new(RwLock::new(HashMap::new())),
   };
   ```

5. **Build router**: `let app = create_router(app_state);`

6. **Start HTTP server**:
   ```rust
   let listener = TcpListener::bind(addr).await?;
   axum::serve(listener, app).await?;
   ```

**Logging Function**:
```rust
fn setup_logging() {
    // Configures tracing subscriber with env filter + fmt layer
}
```

---

## Data Flow Pipeline

### Complete Processing Flow

```
1. HTTP Request (POST /index)
   │
   ▼
2. API Handler (start_index)
   │
   ▼
3. Create Indexer
   │
   ▼
4. Scanner.scan()
   │ ┌─────────────────────────────┐
   │ │ walkdir recursive traversal │
   │ │ collect file metadata       │
   │ └─────────────────────────────┘
   │
   ▼
5. Parallel Processing (10 concurrent)
   │
   ├─► process_single_file()
   │   │
   │   ├─► Processor.process()
   │   │   │ ┌──────────────────────────┐
   │   │   │ │ Binary detection:        │
   │   │   │ │ 1. Extension whitelist   │
   │   │   │ │ 2. UTF-8 validation      │
   │   │   │ └──────────────────────────┘
   │   │   │
   │   │   ▼ (if text file)
   │   │   ┌──────────────────────────┐
   │   │   │ Read first N lines       │
   │   │   │ Count total lines        │
   │   │   └──────────────────────────┘
   │   │
   │   ├─► Embedder.generate_embedding() (text files only)
   │   │   │
   │   │   ├─► POST {ollama}/api/embed
   │   │   └─► Retry with backoff (up to 3x)
   │   │
   │   └─► Create (file_id, metadata, vector, preview)
   │
   ▼
6. Batch Accumulation
   │ ┌────────────────────────────┐
   │ │ Collect 100 files          │
   │ │ Mutex-protected buffer     │
   │ └────────────────────────────┘
   │
   ▼ (when batch full)
7. QdrantStorage.upsert_points_batch()
   │ ┌────────────────────────────┐
   │ │ Create PointStruct array   │
   │ │ UUID from path             │
   │ │ Vector or zero vector      │
   │ │ Payload with all metadata  │
   │ └────────────────────────────┘
   │
   ├─► Qdrant: Upsert points (idempotent)
   │
   ▼
8. Final Batch Flush
   │
   ▼
9. Update Job Status (Completed/Failed)
   │
   ▼
10. Return IndexingJob
```

### Search Flow

```
1. HTTP Request (POST /search)
   │
   ▼
2. API Handler (search)
   │
   ▼
3. Embedder.generate_embedding(query)
   │
   ├─► POST {ollama}/api/embed
   └─► Get query vector
   │
   ▼
4. QdrantStorage.search(vector, limit, filters)
   │
   ├─► Qdrant: Vector similarity search
   └─► Get ScoredPoint results
   │
   ▼
5. Convert to SearchResult
   │ ┌────────────────────────────┐
   │ │ Extract metadata from      │
   │ │ Qdrant payload             │
   │ │ Filter binary files if     │
   │ │ include_binary=false       │
   │ └────────────────────────────┘
   │
   ▼
6. Return SearchResponse
```

---

## Key Implementation Details

### File Identification Strategy

**Two ID Systems**:

1. **Qdrant Point ID** (primary key):
   - UUID v5 generated from absolute path
   - Deterministic (same path → same UUID)
   - Enables idempotent updates (re-indexing updates existing points)
   - Function: `file_path_to_uuid(path)` in `storage/qdrant.rs`

2. **File ID** (stored in payload):
   - SHA-256 hash of absolute path
   - Stored as `file_id` field in Qdrant payload
   - Function: `FileMetadata::generate_file_id(path)`
   - Returns 64-character hex string

**Why both?**
- UUID v5: Qdrant requires UUID/u64 for point IDs, enables upsert semantics
- SHA-256: Human-readable hash for API lookups and debugging

### Binary Detection Strategy

**Two-Phase Approach**:

1. **Extension Whitelist** (fast path):
   ```rust
   const TEXT_EXTENSIONS: &[&str] = &[
       "txt", "md", "rs", "py", "js", "ts", "json", ...
   ];
   ```
   - If extension in whitelist → text file
   - Covers ~30 common text formats

2. **UTF-8 Validation** (fallback):
   - Read first 8192 bytes (8KB)
   - Attempt `String::from_utf8(buffer)`
   - Valid UTF-8 → text file
   - Invalid UTF-8 → binary file

**Result**: `is_binary` field in `ProcessedFile` and `FileMetadata`

### Vector Handling

**Text Files**:
- Generate embedding via Ollama
- Store full vector (e.g., 2560 dimensions for qwen3-embedding:4b)
- Vector used for semantic search

**Binary Files**:
- No embedding generated (would be meaningless)
- Store zero vector: `vec![0.0; vector_size]`
- Still indexed for metadata search
- Filtered out of semantic search results unless `include_binary=true`

### Concurrency Model

**Parallel Processing**:
```rust
let semaphore = Arc::new(tokio::sync::Semaphore::new(10));
```
- 10 files processed simultaneously
- Prevents overwhelming Ollama API
- Each file in separate Tokio task

**Batch Uploads**:
```rust
const BATCH_SIZE: usize = 100;
```
- Accumulate 100 points before Qdrant upsert
- Reduces network overhead
- Mutex-protected shared batch buffer

**Job Tracking**:
```rust
jobs: Arc<RwLock<HashMap<String, IndexingJob>>>
```
- Shared state across async tasks
- Updates: `files_processed`, `errors`
- Read via `/index/status/{job_id}` endpoint

### Content Indexing Limits

**Line Limit**:
- Default: 100 lines (configurable via `max_lines_to_index`)
- `content_preview` contains only first N lines
- `line_count` contains total line count

**Why limit?**
- Embedding models have token limits
- Most relevant content typically at file start
- Reduces processing time and storage

**Large Files**:
- Line count still accurate (counts all lines)
- Preview truncated to first N lines
- Can re-index with higher limit if needed

### Idempotent Updates

**Re-indexing**:
- Same file path → same UUID → updates existing point
- No duplicate entries
- Metadata refreshed (timestamps, size, content)
- New embedding generated (if content changed)

**Force Reindex**:
- `force_reindex: true` in `/index` request
- Currently not implemented (TODO)
- Would skip change detection, regenerate all embeddings

### Error Handling Philosophy

**Non-Fatal Errors**:
- File permission errors → skip file, log warning
- Embedding generation failure → store metadata only (no vector)
- Individual file errors → accumulate in `job.errors`, continue processing

**Fatal Errors**:
- Qdrant connection failure → return error immediately
- Invalid configuration → fail at startup
- Batch upsert failure → mark job as Failed, but continue

**Result**: Robust indexing that completes even with partial failures

---

## Module Re-exports

### `lib.rs`
```rust
pub mod api;
pub mod config;
pub mod errors;
pub mod models;
pub mod services;
pub mod storage;

// Re-exported commonly used types
pub use config::Config;
pub use errors::{IndexerError, Result};
pub use models::FileMetadata;
```

### `models/mod.rs`
```rust
pub mod api;
pub mod file_metadata;

pub use api::*;
pub use file_metadata::FileMetadata;
```

### `services/mod.rs`
```rust
pub mod embedder;
pub mod indexer;
pub mod processor;
pub mod scanner;

pub use embedder::Embedder;
pub use indexer::{Indexer, IndexingJob, JobStatus};
pub use processor::{Processor, ProcessedFile};
pub use scanner::{Scanner, ScannedFile};
```

### `storage/mod.rs`
```rust
pub mod qdrant;

pub use qdrant::QdrantStorage;
```

### `api/mod.rs`
```rust
pub mod handlers;
pub mod routes;

pub use handlers::{AppState, IndexerConfig};
pub use routes::create_router;
```

---

## Quick Reference: Method Signatures

### Scanner
```rust
Scanner::new(base_path) -> Result<Scanner>
scanner.scan() -> Vec<ScannedFile>
```

### Processor
```rust
Processor::new(max_lines) -> Processor
processor.process(scanned_file) -> Result<ProcessedFile>
```

### Embedder
```rust
Embedder::new(host, model) -> Embedder
embedder.generate_embedding(text) -> Result<Vec<f32>>
embedder.health_check() -> Result<bool>
```

### Indexer
```rust
Indexer::new(base_path, max_lines, embedder, storage) -> Result<Indexer>
indexer.index_directory(force_reindex) -> Result<IndexingJob>
```

### QdrantStorage
```rust
QdrantStorage::new(host, collection, vector_size) -> Result<QdrantStorage>
storage.ensure_collection() -> Result<()>
storage.upsert_point(file_id, metadata, vector, preview) -> Result<()>
storage.upsert_points_batch(points_data) -> Result<()>
storage.get_point_by_path(file_path) -> Result<Option<RetrievedPoint>>
storage.search(query_vector, limit, filter) -> Result<Vec<ScoredPoint>>
storage.get_stats() -> Result<CollectionInfo>
storage.vector_size() -> usize
```

### FileMetadata
```rust
FileMetadata::generate_file_id(absolute_path) -> String
FileMetadata::extract_extension(path) -> String
FileMetadata::extract_file_name(path) -> String
metadata.file_id() -> String
```

### Config
```rust
Config::load() -> Result<Config, config::ConfigError>
```

---

**End of Interface Reference**

Last updated: 2025-10-18
