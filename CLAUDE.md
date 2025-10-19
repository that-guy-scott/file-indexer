# File Indexer - Project Context for Claude

## CRITICAL: Read This First
**At the start of EVERY session, read `/home/owner/repo/file-indexer/docs/specs/master.spec.md`**
**At the start of EVERY session, read `/home/owner/repo/file-indexer/docs/interfaces.md`**
That file is the authoritative technical specification. This file is just a quick reference.

## What This Project Does
Rust-based file indexing system: scans directories, generates embeddings via Ollama, stores in Qdrant for semantic search.

## Project Structure
```
/home/owner/repo/file-indexer/
├── Cargo.toml, config.toml, .gitignore
├── docs/specs/master.spec.md    ← SOURCE OF TRUTH
└── src/
    ├── main.rs
    ├── config.rs
    ├── models/          # file_metadata.rs, api.rs
    ├── services/        # scanner, processor, embedder, indexer
    ├── storage/         # qdrant.rs
    └── api/             # handlers.rs, routes.rs
```

## Key Technical Decisions
- **Architecture**: Vertical slice architecture - develop as such
- **File ID**: SHA-256 hash of absolute path (idempotent updates)
- **Text Detection**: Extension whitelist + UTF-8 validation
- **Content Indexing**: First 100 lines only (configurable)
- **Binary Files**: Metadata only, no embedding (vector = None)
- **Concurrency**: Tokio parallel processing, batch Qdrant upserts (100/batch)

## Quick Config Reference
```toml
[indexer]
base_path = "/path/to/index"
max_lines_to_index = 100

[ollama]
host = "http://localhost:11434"
embedding_model = "nomic-embed-text"

[qdrant]
host = "http://localhost:6334"
collection_name = "file_index"
vector_size = 768
```

## API Endpoints
- **POST /index** → Start job, returns job_id
- **GET /index/status/{job_id}** → Job progress
- **POST /search** → Semantic + metadata filters
- **GET /health** → Qdrant + Ollama connectivity
- **GET /stats** → System statistics

**For complete details, see master.spec.md**
