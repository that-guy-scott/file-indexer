# File Indexer - Technical Specification

## Overview
A Rust-based file indexing system that scans directories, generates embeddings for text files, and stores metadata in Qdrant for semantic and metadata-based search.

---

## Architecture

### Components
1. **File Scanner** - Recursively scans directories and collects file information
2. **Content Processor** - Reads file content and determines text/binary classification
3. **Embedding Generator** - Interfaces with Ollama to generate embeddings
4. **Qdrant Client** - Manages storage and retrieval from Qdrant vector database
5. **REST API** - Exposes endpoints for indexing and search operations

---

## Data Model

### File Metadata Object
```rust
struct FileMetadata {
    absolute_path: String,
    relative_path: String,
    file_name: String,
    file_extension: String,
    file_size_bytes: u64,
    created_at: DateTime<Utc>,
    modified_at: DateTime<Utc>,
    is_binary: bool,
    line_count: Option<u32>,  // None for binary files
    last_indexed_at: DateTime<Utc>,
}
```

### Qdrant Point Structure
```rust
struct QdrantPoint {
    id: String,  // Hash of absolute_path
    vector: Option<Vec<f32>>,  // None for binary files
    payload: {
        absolute_path: String,
        relative_path: String,
        file_name: String,
        file_extension: String,
        file_size_bytes: u64,
        created_at: String,  // ISO 8601
        modified_at: String,  // ISO 8601
        is_binary: bool,
        line_count: Option<u32>,
        last_indexed_at: String,  // ISO 8601
        content_preview: Option<String>,  // First 100 lines for text files
    }
}
```

---

## Configuration

### Environment Variables / Config File
```toml
[indexer]
base_path = "/path/to/index"
max_lines_to_index = 100

[ollama]
host = "http://localhost:11434"
embedding_model = "nomic-embed-text"  # Configurable model name

[qdrant]
host = "http://localhost:6334"
collection_name = "file_index"
vector_size = 768  # Depends on embedding model

[server]
host = "0.0.0.0"
port = 8080
```

---

## Core Functionality

### 1. File Scanner
**Responsibilities:**
- Recursively traverse directory tree from configured base path
- Collect file metadata (paths, size, timestamps)
- Filter out inaccessible files (permissions issues)

**Implementation Notes:**
- Use `walkdir` crate for recursive directory traversal
- Handle symlinks appropriately (follow or skip - suggest skip to avoid cycles)
- Implement configurable ignore patterns (e.g., `.gitignore` style)

### 2. Binary Detection
**Strategy:**
- Maintain whitelist of known text extensions:
  ```rust
  const TEXT_EXTENSIONS: &[&str] = &[
      "txt", "md", "rs", "py", "js", "ts", "json", "yaml", "yml",
      "toml", "xml", "html", "css", "sh", "bash", "c", "cpp", "h",
      "java", "go", "rb", "php", "sql", "log", "csv", "ini", "env"
  ];
  ```
- For unknown extensions: attempt UTF-8 decoding on first 8KB
- If decoding fails → binary file

### 3. Content Processing
**For Text Files:**
- Read first 100 lines (configurable)
- Store content as `content_preview` in metadata
- Pass to embedding generator

**For Binary Files:**
- Skip content reading
- Store metadata only
- No embedding generated (vector = None)

### 4. Embedding Generation
**Integration with Ollama:**
- Use HTTP client to call Ollama API
- Endpoint: `POST /api/embeddings`
- Request format:
  ```json
  {
    "model": "{configured_model}",
    "prompt": "{first_100_lines}"
  }
  ```
- Handle rate limiting and retries
- Cache embeddings based on content hash (optional optimization)

### 5. Qdrant Storage
**Collection Setup:**
- Create collection on startup if not exists
- Configure vector size based on embedding model
- Use cosine similarity metric

**Point ID Strategy:**
- Generate deterministic ID from absolute file path (SHA-256 hash)
- Allows for idempotent updates during re-indexing

**Indexing Operation:**
- Upsert points (insert or update if exists)
- Atomic operation per file

---

## API Endpoints

### Index Operations

#### `POST /index`
Start indexing operation for configured base path
```json
Request: {
  "path": "/optional/override/path",
  "recursive": true,
  "force_reindex": false  // Re-index even if not modified
}

Response: {
  "job_id": "uuid",
  "status": "started",
  "message": "Indexing initiated"
}
```

#### `GET /index/status/{job_id}`
Check indexing job status
```json
Response: {
  "job_id": "uuid",
  "status": "in_progress",  // started, in_progress, completed, failed
  "files_processed": 150,
  "files_total": 500,
  "errors": []
}
```

#### `POST /index/file`
Re-index specific file
```json
Request: {
  "path": "/absolute/path/to/file.txt"
}

Response: {
  "success": true,
  "file_path": "/absolute/path/to/file.txt",
  "indexed_at": "2025-10-18T12:00:00Z"
}
```

### Search Operations

#### `POST /search`
Semantic search with optional metadata filters
```json
Request: {
  "query": "authentication implementation",
  "limit": 10,
  "filters": {
    "file_extension": ["rs", "py"],
    "modified_after": "2025-01-01T00:00:00Z",
    "path_pattern": "*/src/*"
  },
  "include_binary": false  // Exclude binary files from results
}

Response: {
  "results": [
    {
      "score": 0.85,
      "metadata": { /* FileMetadata object */ },
      "content_preview": "first 100 lines..."
    }
  ],
  "total": 10,
  "query_time_ms": 45
}
```

#### `GET /search/metadata`
Metadata-only search (no semantic search)
```json
Request Query Params:
  ?file_extension=rs&modified_after=2025-01-01&limit=20

Response: {
  "results": [
    { /* FileMetadata object */ }
  ],
  "total": 15
}
```

#### `GET /file/{file_id}`
Retrieve full file metadata by ID
```json
Response: {
  "metadata": { /* FileMetadata object */ },
  "content_preview": "first 100 lines..."
}
```

### System Operations

#### `GET /health`
Health check endpoint
```json
Response: {
  "status": "healthy",
  "qdrant_connected": true,
  "ollama_connected": true,
  "indexed_files_count": 1543
}
```

#### `GET /stats`
System statistics
```json
Response: {
  "total_files": 1543,
  "text_files": 1200,
  "binary_files": 343,
  "total_size_bytes": 52428800,
  "last_index_time": "2025-10-18T10:30:00Z",
  "collection_name": "file_index"
}
```

---

## Implementation Details

### Dependencies (Cargo.toml)
```toml
[dependencies]
tokio = { version = "1", features = ["full"] }
axum = "0.7"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
qdrant-client = "1"
reqwest = { version = "0.11", features = ["json"] }
walkdir = "2"
sha2 = "0.10"
chrono = { version = "0.4", features = ["serde"] }
config = "0.14"
tracing = "0.1"
tracing-subscriber = "0.3"
uuid = { version = "1", features = ["v4", "serde"] }
```

### Project Structure
```
src/
├── main.rs                 # Application entry point
├── config.rs               # Configuration management
├── models/
│   ├── mod.rs
│   ├── file_metadata.rs    # FileMetadata struct
│   └── api.rs              # API request/response models
├── services/
│   ├── mod.rs
│   ├── scanner.rs          # File scanning logic
│   ├── processor.rs        # Content processing
│   ├── embedder.rs         # Ollama integration
│   └── indexer.rs          # Main indexing orchestration
├── storage/
│   ├── mod.rs
│   └── qdrant.rs           # Qdrant client wrapper
└── api/
    ├── mod.rs
    ├── handlers.rs         # Route handlers
    └── routes.rs           # Route definitions
```

### Error Handling
- Use `Result<T, E>` throughout
- Define custom error types:
  ```rust
  enum IndexerError {
      FileAccessError(String),
      EmbeddingError(String),
      QdrantError(String),
      ConfigError(String),
  }
  ```
- Log errors with context using `tracing` crate
- Return appropriate HTTP status codes in API

### Performance Considerations
1. **Parallel Processing**: Use Tokio tasks to process multiple files concurrently
2. **Batch Qdrant Uploads**: Upsert points in batches (e.g., 100 at a time)
3. **Connection Pooling**: Reuse HTTP clients for Ollama and Qdrant
4. **Streaming**: For large directories, stream results rather than loading all into memory
5. **Caching**: Consider caching embeddings based on content hash to avoid re-embedding unchanged files

---

## Deployment

### Docker Compose Setup
```yaml
version: '3.8'
services:
  qdrant:
    image: qdrant/qdrant:latest
    ports:
      - "6333:6333"
      - "6334:6334"
    volumes:
      - ./qdrant_data:/qdrant/storage

  ollama:
    image: ollama/ollama:latest
    ports:
      - "11434:11434"
    volumes:
      - ./ollama_data:/root/.ollama

  file-indexer:
    build: .
    ports:
      - "8080:8080"
    environment:
      - INDEXER_BASE_PATH=/data
      - OLLAMA_HOST=http://ollama:11434
      - QDRANT_HOST=http://qdrant:6334
    volumes:
      - ./data:/data
    depends_on:
      - qdrant
      - ollama
```

---

## Future Enhancements
- Support for incremental indexing (watch mode)
- PDF and document parsing
- Multiple embedding models per collection
- Advanced query syntax (boolean operators)
- Snapshot/restore functionality
- Authentication and authorization
- Webhook notifications for indexing completion
- Metrics and monitoring (Prometheus integration)

---

## Testing Strategy
1. **Unit Tests**: Individual components (scanner, processor, embedder)
2. **Integration Tests**: End-to-end API tests with test Qdrant instance
3. **Performance Tests**: Benchmark with large directory trees
4. **Error Cases**: File permission errors, Ollama downtime, Qdrant connection loss
