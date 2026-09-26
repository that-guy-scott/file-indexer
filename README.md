# File Indexer

Search local source files by meaning and metadata. This Rust application scans directories, embeds text through Ollama, stores vectors and file metadata in Qdrant, and exposes a search interface and an administration page.

The problem: useful implementation details are often scattered across repositories and folders. This project brings directory scanning, indexing jobs, search and operational controls into one application.

![Search interface](screenshots/img.png)

## What is implemented

- Directory scanning with `.gitignore` support and file metadata extraction.
- Text previews and embeddings; binary files receive metadata rather than text embeddings.
- Batched Qdrant writes and configurable concurrency.
- Semantic/keyword search, metadata filters, indexing jobs and health endpoints.
- A browser interface for search and an admin interface for indexed paths and runtime settings.

```text
Local directories -> scanner -> text preview -> Ollama embeddings
                                      |                |
                                      +---- Qdrant ----+
                                               |
                                     Axum API + browser UI
```

This is a local development tool. The API has no authentication layer, and admin operations can change indexed paths and delete indexed data. Bind it to loopback and use a dedicated Qdrant collection. It is not a hosted, multi-user search service.

## Run from source

Requirements: a current stable Rust toolchain, Qdrant with its gRPC endpoint available, and Ollama with an embedding model installed. Run the commands from the repository root so the configuration and static assets can be found.

```bash
git clone https://github.com/that-guy-scott/file-indexer.git
cd file-indexer
```

Use an isolated Qdrant instance for development. The supplied Compose file can start its Qdrant service:

```bash
docker compose up -d qdrant
```

Install the model named in your configuration. The checked-in example uses:

```bash
ollama pull qwen3-embedding:4b
```

Edit `config.toml` for your environment:

```toml
[indexer]
base_path = "/absolute/path/to/a/small/test-directory"
max_lines_to_index = 100

[ollama]
host = "http://localhost:11434"
embedding_model = "qwen3-embedding:4b"

[qdrant]
host = "http://localhost:6334"
collection_name = "file_index_demo"
vector_size = 2560

[server]
host = "127.0.0.1"
port = 8080
```

The vector size must match the embedding model. Use a new collection when changing dimensions. Review `indexed_paths.json` before starting: it contains persisted admin paths from earlier runs. `runtime_config.toml` contains the search and indexing settings used by the running application; the admin UI can update them.

```bash
cargo run --locked
```

Open [search](http://localhost:8080/) or [administration](http://localhost:8080/admin.html). Add a small, non-sensitive directory in the admin UI and start indexing it. Files are read with the operating-system permissions of the server process; ignored files are not a confidentiality boundary.

## API examples

With the application running:

```bash
curl http://localhost:8080/health
curl http://localhost:8080/stats
curl -X POST http://localhost:8080/search \
  -H 'Content-Type: application/json' \
  -d '{"query":"authentication middleware","limit":5}'
```

Index management includes `POST /index`, `GET /index/status/:job_id` and `POST /index/file`. See [route definitions](src/api/routes.rs) and [request/response types](src/models/api.rs) for the complete interface.

## Scope and limitations

- Text indexing uses a configurable preview, initially 100 lines, rather than the complete contents of every file. Results can miss information outside that preview.
- Files are identified by their absolute path. Moving a file changes its identity; this is not a content-addressed deduplication system.
- Search quality depends on the embedding model, previews and runtime weights. No reproducible latency or throughput benchmark is published here.
- The checked-in Docker app recipe is a development artifact: it uses an older Rust image, does not copy the browser assets, and its environment overrides need review. Use the source workflow above; the full Compose stack is not presented as a verified deployment.
- Persisted paths and configuration are local state. Review them before indexing a new machine.

## Development and verification

```bash
cargo test --locked --lib --no-run
cargo test --locked --lib config::tests -- --test-threads=1
cargo test --locked --lib models:: -- --test-threads=1
cargo test --locked --lib services::processor::tests -- --test-threads=1
cargo test --locked --lib services::scanner::tests -- --test-threads=1
```

Service and pipeline tests require Ollama and Qdrant and can create or delete test collections. Some return early when services are unavailable; a passing summary alone does not establish an end-to-end run. Do not run them against a production database.

The implementation is organized under [services](src/services), [storage](src/storage), [API](src/api), and [static UI assets](static). See [verification notes](docs/verification.md) for the checks performed during the portfolio cleanup.
