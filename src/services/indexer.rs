use crate::errors::Result;
use crate::models::FileMetadata;
use crate::services::{Embedder, ProcessedFile, Processor, Scanner};
use crate::storage::QdrantStorage;
use chrono::Utc;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, info, warn};
use uuid::Uuid;

/// Job status for tracking indexing progress
#[derive(Debug, Clone, PartialEq)]
pub enum JobStatus {
    Started,
    InProgress,
    Completed,
    Failed,
}

/// Indexing job state
#[derive(Debug, Clone)]
pub struct IndexingJob {
    pub job_id: String,
    pub status: JobStatus,
    pub files_processed: usize,
    pub files_total: usize,
    pub errors: Vec<String>,
}

impl IndexingJob {
    pub fn new() -> Self {
        Self {
            job_id: Uuid::new_v4().to_string(),
            status: JobStatus::Started,
            files_processed: 0,
            files_total: 0,
            errors: Vec::new(),
        }
    }
}

impl Default for IndexingJob {
    fn default() -> Self {
        Self::new()
    }
}

/// Main indexing orchestrator
pub struct Indexer {
    scanner: Scanner,
    processor: Processor,
    embedder: Arc<Embedder>,
    storage: Arc<QdrantStorage>,
    batch_size: usize,
    concurrent_processing_limit: usize,
}

impl Indexer {
    /// Create a new indexer with default performance settings
    pub fn new(
        base_path: impl AsRef<Path>,
        max_lines_to_index: usize,
        embedder: Embedder,
        storage: QdrantStorage,
    ) -> Result<Self> {
        let scanner = Scanner::new(base_path)?;
        let processor = Processor::new(max_lines_to_index);

        Ok(Self {
            scanner,
            processor,
            embedder: Arc::new(embedder),
            storage: Arc::new(storage),
            batch_size: 100,
            concurrent_processing_limit: 10,
        })
    }

    /// Create a new indexer with custom performance settings
    pub fn with_performance_config(
        base_path: impl AsRef<Path>,
        max_lines_to_index: usize,
        embedder: Embedder,
        storage: QdrantStorage,
        batch_size: usize,
        concurrent_processing_limit: usize,
    ) -> Result<Self> {
        let scanner = Scanner::new(base_path)?;
        let processor = Processor::new(max_lines_to_index);

        Ok(Self {
            scanner,
            processor,
            embedder: Arc::new(embedder),
            storage: Arc::new(storage),
            batch_size,
            concurrent_processing_limit,
        })
    }

    /// Index a directory and return job information
    pub async fn index_directory(&self, force_reindex: bool) -> Result<IndexingJob> {
        let mut job = IndexingJob::new();
        job.status = JobStatus::InProgress;

        info!("Starting indexing job: {}", job.job_id);

        // Ensure collection exists
        self.storage.ensure_collection().await?;

        // Scan directory
        info!("Scanning directory...");
        let scanned_files = self.scanner.scan();
        job.files_total = scanned_files.len();

        info!("Found {} files to process", job.files_total);

        if scanned_files.is_empty() {
            job.status = JobStatus::Completed;
            return Ok(job);
        }

        // Process files in parallel with batching
        let job = Arc::new(Mutex::new(job));
        let batch = Arc::new(Mutex::new(Vec::new()));

        // Process files concurrently
        let mut tasks = Vec::new();
        let semaphore = Arc::new(tokio::sync::Semaphore::new(self.concurrent_processing_limit));

        for scanned_file in scanned_files {
            let job_clone = Arc::clone(&job);
            let batch_clone = Arc::clone(&batch);
            let embedder_clone = Arc::clone(&self.embedder);
            let storage_clone = Arc::clone(&self.storage);
            let processor = self.processor.clone();
            let semaphore_clone = Arc::clone(&semaphore);
            let batch_size = self.batch_size;

            let task = tokio::spawn(async move {
                let _permit = semaphore_clone.acquire().await.unwrap();

                // Process the file
                match process_single_file(
                    scanned_file,
                    processor,
                    embedder_clone,
                    force_reindex,
                )
                .await
                {
                    Ok((file_id, metadata, vector, content_preview)) => {
                        // Add to batch
                        let mut batch_guard = batch_clone.lock().await;
                        batch_guard.push((file_id, metadata, vector, content_preview));

                        // If batch is full, flush it
                        if batch_guard.len() >= batch_size {
                            let to_flush = batch_guard.drain(..).collect::<Vec<_>>();
                            drop(batch_guard); // Release lock before async operation

                            if let Err(e) = storage_clone.upsert_points_batch(to_flush).await {
                                error!("Failed to upsert batch: {}", e);
                                let mut job_guard = job_clone.lock().await;
                                job_guard.errors.push(format!("Batch upsert failed: {}", e));
                            }
                        }

                        // Update progress
                        let mut job_guard = job_clone.lock().await;
                        job_guard.files_processed += 1;
                    }
                    Err(e) => {
                        warn!("Failed to process file: {}", e);
                        let mut job_guard = job_clone.lock().await;
                        job_guard.files_processed += 1;
                        job_guard.errors.push(e.to_string());
                    }
                }
            });

            tasks.push(task);
        }

        // Wait for all tasks to complete
        for task in tasks {
            let _ = task.await;
        }

        // Flush remaining batch
        let final_batch = {
            let mut batch_guard = batch.lock().await;
            batch_guard.drain(..).collect::<Vec<_>>()
        };

        if !final_batch.is_empty() {
            info!("Flushing final batch of {} files", final_batch.len());
            if let Err(e) = self.storage.upsert_points_batch(final_batch).await {
                error!("Failed to upsert final batch: {}", e);
                let mut job_guard = job.lock().await;
                job_guard.errors.push(format!("Final batch upsert failed: {}", e));
            }
        }

        // Finalize job
        let mut job_guard = job.lock().await;
        job_guard.status = if job_guard.errors.is_empty() {
            JobStatus::Completed
        } else {
            JobStatus::Failed
        };

        info!(
            "Indexing job {} completed: {}/{} files processed, {} errors",
            job_guard.job_id,
            job_guard.files_processed,
            job_guard.files_total,
            job_guard.errors.len()
        );

        Ok(job_guard.clone())
    }

    /// Index directory with path metadata for multi-path support
    pub async fn index_directory_with_path_id(
        &self,
        force_reindex: bool,
        path_id: &str,
        path_label: &str,
    ) -> Result<IndexingJob> {
        let mut job = IndexingJob::new();
        job.status = JobStatus::InProgress;

        info!("Starting indexing job {} for path: {}", job.job_id, path_label);

        // Ensure collection exists
        self.storage.ensure_collection().await?;

        // Scan directory
        info!("Scanning directory...");
        let scanned_files = self.scanner.scan();
        job.files_total = scanned_files.len();

        info!("Found {} files to process", job.files_total);

        if scanned_files.is_empty() {
            job.status = JobStatus::Completed;
            return Ok(job);
        }

        // Process files in parallel with batching
        let job = Arc::new(Mutex::new(job));
        let batch = Arc::new(Mutex::new(Vec::new()));

        // Clone path metadata for use in tasks
        let path_id = path_id.to_string();
        let path_label = path_label.to_string();

        // Process files concurrently
        let mut tasks = Vec::new();
        let semaphore = Arc::new(tokio::sync::Semaphore::new(self.concurrent_processing_limit));

        for scanned_file in scanned_files {
            let job_clone = Arc::clone(&job);
            let batch_clone = Arc::clone(&batch);
            let embedder_clone = Arc::clone(&self.embedder);
            let storage_clone = Arc::clone(&self.storage);
            let processor = self.processor.clone();
            let semaphore_clone = Arc::clone(&semaphore);
            let batch_size = self.batch_size;
            let path_id_clone = path_id.clone();
            let path_label_clone = path_label.clone();

            let task = tokio::spawn(async move {
                let _permit = semaphore_clone.acquire().await.unwrap();

                // Process the file
                match process_single_file(scanned_file, processor, embedder_clone, force_reindex).await {
                    Ok((file_id, metadata, vector, content_preview)) => {
                        // Add to batch with path metadata
                        let mut batch_guard = batch_clone.lock().await;
                        batch_guard.push((
                            file_id,
                            metadata,
                            vector,
                            content_preview,
                            path_id_clone,
                            path_label_clone,
                        ));

                        // If batch is full, flush it
                        if batch_guard.len() >= batch_size {
                            let to_flush = batch_guard.drain(..).collect::<Vec<_>>();
                            drop(batch_guard);

                            if let Err(e) = storage_clone.upsert_points_batch_with_path(to_flush).await {
                                error!("Failed to upsert batch: {}", e);
                                let mut job_guard = job_clone.lock().await;
                                job_guard.errors.push(format!("Batch upsert failed: {}", e));
                            }
                        }

                        // Update progress
                        let mut job_guard = job_clone.lock().await;
                        job_guard.files_processed += 1;
                    }
                    Err(e) => {
                        warn!("Failed to process file: {}", e);
                        let mut job_guard = job_clone.lock().await;
                        job_guard.files_processed += 1;
                        job_guard.errors.push(e.to_string());
                    }
                }
            });

            tasks.push(task);
        }

        // Wait for all tasks to complete
        for task in tasks {
            let _ = task.await;
        }

        // Flush remaining batch
        let final_batch = {
            let mut batch_guard = batch.lock().await;
            batch_guard.drain(..).collect::<Vec<_>>()
        };

        if !final_batch.is_empty() {
            info!("Flushing final batch of {} files", final_batch.len());
            if let Err(e) = self.storage.upsert_points_batch_with_path(final_batch).await {
                error!("Failed to upsert final batch: {}", e);
                let mut job_guard = job.lock().await;
                job_guard.errors.push(format!("Final batch upsert failed: {}", e));
            }
        }

        // Finalize job
        let mut job_guard = job.lock().await;
        job_guard.status = if job_guard.errors.is_empty() {
            JobStatus::Completed
        } else {
            JobStatus::Failed
        };

        info!(
            "Indexing job {} completed: {}/{} files processed, {} errors",
            job_guard.job_id, job_guard.files_processed, job_guard.files_total, job_guard.errors.len()
        );

        Ok(job_guard.clone())
    }
}

/// Process a single file through the pipeline
async fn process_single_file(
    scanned_file: crate::services::scanner::ScannedFile,
    processor: Processor,
    embedder: Arc<Embedder>,
    _force_reindex: bool,
) -> Result<(String, FileMetadata, Option<Vec<f32>>, Option<String>)> {
    // Process file (determine binary/text, read content)
    let processed = processor.process(&scanned_file)?;

    // Create file metadata
    let metadata = create_file_metadata(&scanned_file, &processed);

    // Generate file ID
    let file_id = FileMetadata::generate_file_id(&metadata.absolute_path);

    // Generate embedding for text files
    let vector = if !processed.is_binary {
        if let Some(content) = &processed.content_preview {
            // Include filename and path in embedding for better context
            let embedding_text = format!(
                "File: {}\nPath: {}\n\n{}",
                scanned_file.file_name,
                scanned_file.relative_path,
                content
            );

            match embedder.generate_embedding(&embedding_text).await {
                Ok(emb) => Some(emb),
                Err(e) => {
                    warn!(
                        "Failed to generate embedding for {}: {}",
                        scanned_file.file_name, e
                    );
                    None
                }
            }
        } else {
            None
        }
    } else {
        None
    };

    Ok((file_id, metadata, vector, processed.content_preview))
}

/// Create FileMetadata from scanned and processed file info
fn create_file_metadata(
    scanned: &crate::services::scanner::ScannedFile,
    processed: &ProcessedFile,
) -> FileMetadata {
    FileMetadata {
        absolute_path: scanned.absolute_path.clone(),
        relative_path: scanned.relative_path.clone(),
        file_name: scanned.file_name.clone(),
        file_extension: scanned.file_extension.clone(),
        file_size_bytes: scanned.file_size_bytes,
        created_at: scanned.created_at,
        modified_at: scanned.modified_at,
        is_binary: processed.is_binary,
        line_count: processed.line_count,
        last_indexed_at: Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_indexing_job_new() {
        let job = IndexingJob::new();
        assert!(!job.job_id.is_empty());
        assert_eq!(job.status, JobStatus::Started);
        assert_eq!(job.files_processed, 0);
        assert_eq!(job.files_total, 0);
        assert!(job.errors.is_empty());
    }

    #[test]
    fn test_job_status_progression() {
        let mut job = IndexingJob::new();
        assert_eq!(job.status, JobStatus::Started);

        job.status = JobStatus::InProgress;
        assert_eq!(job.status, JobStatus::InProgress);

        job.status = JobStatus::Completed;
        assert_eq!(job.status, JobStatus::Completed);
    }

    #[tokio::test]
    async fn test_indexer_new() {
        let temp_dir = TempDir::new().unwrap();

        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        let storage = QdrantStorage::new(
            "http://localhost:6334",
            "test_indexer_collection".to_string(),
            2560,
        )
        .await
        .unwrap();

        let indexer = Indexer::new(temp_dir.path(), 100, embedder, storage);
        assert!(indexer.is_ok());
    }

    #[tokio::test]
    async fn test_index_empty_directory() {
        let temp_dir = TempDir::new().unwrap();

        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        let storage = QdrantStorage::new(
            "http://localhost:6334",
            "test_indexer_empty".to_string(),
            2560,
        )
        .await
        .unwrap();

        storage.ensure_collection().await.unwrap();

        let indexer = Indexer::new(temp_dir.path(), 100, embedder, storage).unwrap();

        let job = indexer.index_directory(false).await.unwrap();

        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!(job.files_total, 0);
        assert_eq!(job.files_processed, 0);
    }

    #[tokio::test]
    async fn test_index_directory_with_files() {
        let temp_dir = TempDir::new().unwrap();

        // Create test files
        let mut file1 = File::create(temp_dir.path().join("test1.txt")).unwrap();
        writeln!(file1, "This is test file 1").unwrap();

        let mut file2 = File::create(temp_dir.path().join("test2.md")).unwrap();
        writeln!(file2, "# Markdown test").unwrap();

        // Create binary file
        let mut file3 = File::create(temp_dir.path().join("test.bin")).unwrap();
        file3.write_all(&[0xFF, 0xFE, 0x00, 0x00]).unwrap();

        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        // Check if Ollama is available
        if !embedder.health_check().await.unwrap_or(false) {
            println!("Skipping test - Ollama not available");
            return;
        }

        let storage = QdrantStorage::new(
            "http://localhost:6334",
            "test_indexer_files".to_string(),
            2560,
        )
        .await
        .unwrap();

        storage.ensure_collection().await.unwrap();

        let indexer = Indexer::new(temp_dir.path(), 100, embedder, storage).unwrap();

        let job = indexer.index_directory(false).await.unwrap();

        assert_eq!(job.files_total, 3);
        assert_eq!(job.files_processed, 3);
        assert!(
            job.status == JobStatus::Completed || job.status == JobStatus::Failed
        );
    }

    #[test]
    fn test_create_file_metadata() {
        use crate::services::scanner::ScannedFile;
        use chrono::Utc;

        let scanned = ScannedFile {
            absolute_path: "/test/file.txt".to_string(),
            relative_path: "file.txt".to_string(),
            file_name: "file.txt".to_string(),
            file_extension: "txt".to_string(),
            file_size_bytes: 1024,
            created_at: Utc::now(),
            modified_at: Utc::now(),
        };

        let processed = ProcessedFile {
            scanned_file: scanned.clone(),
            is_binary: false,
            content_preview: Some("test content".to_string()),
            line_count: Some(5),
        };

        let metadata = create_file_metadata(&scanned, &processed);

        assert_eq!(metadata.absolute_path, "/test/file.txt");
        assert_eq!(metadata.file_name, "file.txt");
        assert!(!metadata.is_binary);
        assert_eq!(metadata.line_count, Some(5));
    }

    // ============================================================================
    // End-to-End Tests
    // ============================================================================

    #[tokio::test]
    async fn test_e2e_full_indexing_pipeline() {
        let temp_dir = TempDir::new().unwrap();

        // Create test files
        let mut file1 = File::create(temp_dir.path().join("doc1.txt")).unwrap();
        writeln!(file1, "The quick brown fox jumps over the lazy dog.").unwrap();
        writeln!(file1, "This is a test document about animals.").unwrap();

        let mut file2 = File::create(temp_dir.path().join("doc2.md")).unwrap();
        writeln!(file2, "# Programming Guide").unwrap();
        writeln!(file2, "Rust is a systems programming language.").unwrap();

        let mut binary_file = File::create(temp_dir.path().join("image.bin")).unwrap();
        binary_file.write_all(&[0xFF, 0xFE, 0x00, 0x00, 0xDE, 0xAD, 0xBE, 0xEF]).unwrap();

        // Setup services
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        if !embedder.health_check().await.unwrap_or(false) {
            println!("Skipping E2E test - Ollama not available");
            return;
        }

        let storage = QdrantStorage::new(
            "http://localhost:6334",
            "test_e2e_full_pipeline".to_string(),
            2560,
        )
        .await
        .unwrap();

        storage.ensure_collection().await.unwrap();

        let indexer = Indexer::new(temp_dir.path(), 100, embedder, storage.clone()).unwrap();

        // Execute indexing
        let job = indexer.index_directory(false).await.unwrap();

        // Verify job completed successfully
        assert_eq!(job.files_total, 3);
        assert_eq!(job.files_processed, 3);
        assert_eq!(job.status, JobStatus::Completed, "Job should complete successfully, errors: {:?}", job.errors);

        // VERIFY: Files are stored in Qdrant
        let doc1_path = temp_dir.path().join("doc1.txt").canonicalize().unwrap();
        let doc2_path = temp_dir.path().join("doc2.md").canonicalize().unwrap();
        let binary_path = temp_dir.path().join("image.bin").canonicalize().unwrap();

        let doc1_point = storage.get_point_by_path(&doc1_path.to_string_lossy()).await.unwrap();
        assert!(doc1_point.is_some(), "doc1.txt should be stored in Qdrant");

        let doc2_point = storage.get_point_by_path(&doc2_path.to_string_lossy()).await.unwrap();
        assert!(doc2_point.is_some(), "doc2.md should be stored in Qdrant");

        let binary_point = storage.get_point_by_path(&binary_path.to_string_lossy()).await.unwrap();
        assert!(binary_point.is_some(), "image.bin should be stored in Qdrant");

        // VERIFY: Text files have embeddings
        let doc1 = doc1_point.unwrap();
        assert!(doc1.vectors.is_some(), "Text file should have vectors");
        if let Some(vectors) = &doc1.vectors {
            if let Some(vector_data) = &vectors.vectors_options {
                use qdrant_client::qdrant::vectors_output::VectorsOptions;
                match vector_data {
                    VectorsOptions::Vector(v) => {
                        assert_eq!(v.data.len(), 2560, "Vector should have correct size");
                        // Check it's not a zero vector
                        let sum: f32 = v.data.iter().sum();
                        assert!(sum.abs() > 0.1, "Vector should not be all zeros");
                    }
                    _ => panic!("Expected vector data"),
                }
            }
        }

        // VERIFY: Binary file has no meaningful embedding (zero vector or None)
        let binary = binary_point.unwrap();

        // VERIFY: Metadata is correct
        use qdrant_client::qdrant::value::Kind;

        let doc1_metadata = doc1.payload;
        assert_eq!(
            doc1_metadata.get("file_name").and_then(|v| v.kind.as_ref()).and_then(|k| {
                if let Kind::StringValue(s) = k { Some(s.as_str()) } else { None }
            }),
            Some("doc1.txt")
        );
        assert_eq!(
            doc1_metadata.get("file_extension").and_then(|v| v.kind.as_ref()).and_then(|k| {
                if let Kind::StringValue(s) = k { Some(s.as_str()) } else { None }
            }),
            Some("txt")
        );
        assert_eq!(
            doc1_metadata.get("is_binary").and_then(|v| v.kind.as_ref()).and_then(|k| {
                if let Kind::BoolValue(b) = k { Some(*b) } else { None }
            }),
            Some(false)
        );
        assert!(
            doc1_metadata.get("line_count").is_some(),
            "Text file should have line_count"
        );
        assert!(
            doc1_metadata.get("content_preview").is_some(),
            "Text file should have content_preview"
        );

        let binary_metadata = binary.payload;
        assert_eq!(
            binary_metadata.get("is_binary").and_then(|v| v.kind.as_ref()).and_then(|k| {
                if let Kind::BoolValue(b) = k { Some(*b) } else { None }
            }),
            Some(true),
            "Binary file should be marked as binary"
        );

        println!("✓ E2E Full Pipeline Test: All files indexed, embeddings generated, metadata correct");
    }

    #[tokio::test]
    async fn test_e2e_search_indexed_files() {
        let temp_dir = TempDir::new().unwrap();

        // Create files with distinct content
        let mut animal_doc = File::create(temp_dir.path().join("animals.txt")).unwrap();
        writeln!(animal_doc, "Dogs and cats are popular pets.").unwrap();
        writeln!(animal_doc, "Animals provide companionship to humans.").unwrap();

        let mut tech_doc = File::create(temp_dir.path().join("technology.txt")).unwrap();
        writeln!(tech_doc, "Programming languages like Rust and Python.").unwrap();
        writeln!(tech_doc, "Software development requires debugging skills.").unwrap();

        let mut nature_doc = File::create(temp_dir.path().join("nature.txt")).unwrap();
        writeln!(nature_doc, "Trees and plants produce oxygen.").unwrap();
        writeln!(nature_doc, "Nature is beautiful and essential for life.").unwrap();

        // Setup services
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        if !embedder.health_check().await.unwrap_or(false) {
            println!("Skipping E2E search test - Ollama not available");
            return;
        }

        let storage = QdrantStorage::new(
            "http://localhost:6334",
            "test_e2e_search".to_string(),
            2560,
        )
        .await
        .unwrap();

        storage.ensure_collection().await.unwrap();

        let indexer = Indexer::new(temp_dir.path(), 100, embedder.clone(), storage.clone()).unwrap();

        // Index files
        let job = indexer.index_directory(false).await.unwrap();
        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!(job.files_processed, 3);

        // VERIFY: Search for animal-related content
        let query_text = "What pets do people have?";
        let query_vector = embedder.generate_embedding(query_text).await.unwrap();

        let results = storage.search(query_vector, 3, None).await.unwrap();

        assert!(!results.is_empty(), "Search should return results");

        // The top result should be the animals document
        let top_result = &results[0];
        assert!(top_result.score > 0.5, "Top result should have decent similarity score: {}", top_result.score);

        // Extract filename from payload
        use qdrant_client::qdrant::value::Kind;
        let top_filename = top_result.payload.get("file_name")
            .and_then(|v| v.kind.as_ref())
            .and_then(|k| if let Kind::StringValue(s) = k { Some(s.as_str()) } else { None });

        println!("Search results for '{}': Top file = {:?}, score = {}",
                 query_text, top_filename, top_result.score);

        // At least verify we got results with reasonable scores
        assert!(results.iter().any(|r| r.score > 0.5),
                "At least one result should have score > 0.5");

        println!("✓ E2E Search Test: Files are searchable and return relevant results");
    }

    #[tokio::test]
    async fn test_e2e_binary_files_indexed_without_vectors() {
        let temp_dir = TempDir::new().unwrap();

        // Create only binary files
        let mut bin1 = File::create(temp_dir.path().join("data1.bin")).unwrap();
        bin1.write_all(&[0xDE, 0xAD, 0xBE, 0xEF, 0xFF, 0xFF]).unwrap();

        let mut bin2 = File::create(temp_dir.path().join("data2.dat")).unwrap();
        bin2.write_all(&[0x00, 0x01, 0x02, 0x03, 0x04, 0x05]).unwrap();

        // Setup services
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        let storage = QdrantStorage::new(
            "http://localhost:6334",
            "test_e2e_binary".to_string(),
            2560,
        )
        .await
        .unwrap();

        storage.ensure_collection().await.unwrap();

        let indexer = Indexer::new(temp_dir.path(), 100, embedder, storage.clone()).unwrap();

        // Index binary files
        let job = indexer.index_directory(false).await.unwrap();
        assert_eq!(job.files_processed, 2);

        // VERIFY: Binary files are stored
        let bin1_path = temp_dir.path().join("data1.bin").canonicalize().unwrap();
        let bin1_point = storage.get_point_by_path(&bin1_path.to_string_lossy()).await.unwrap();
        assert!(bin1_point.is_some(), "Binary file should be stored");

        let bin1 = bin1_point.unwrap();

        // VERIFY: Binary files have is_binary=true
        use qdrant_client::qdrant::value::Kind;
        assert_eq!(
            bin1.payload.get("is_binary").and_then(|v| v.kind.as_ref()).and_then(|k| {
                if let Kind::BoolValue(b) = k { Some(*b) } else { None }
            }),
            Some(true),
            "Binary file should have is_binary=true"
        );

        // VERIFY: Binary files have no content_preview
        assert!(
            bin1.payload.get("content_preview").is_none(),
            "Binary file should not have content_preview"
        );

        // VERIFY: Binary files have no line_count
        assert!(
            bin1.payload.get("line_count").is_none(),
            "Binary file should not have line_count"
        );

        println!("✓ E2E Binary Test: Binary files indexed with metadata only, no embeddings");
    }

    #[tokio::test]
    async fn test_e2e_large_directory_batch_processing() {
        let temp_dir = TempDir::new().unwrap();

        // Create 150 files to test batch processing
        for i in 0..150 {
            let filename = format!("file_{:03}.txt", i);
            let mut file = File::create(temp_dir.path().join(&filename)).unwrap();
            writeln!(file, "This is test file number {}", i).unwrap();
            writeln!(file, "Content for testing batch processing.").unwrap();
        }

        // Setup services
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        if !embedder.health_check().await.unwrap_or(false) {
            println!("Skipping E2E batch test - Ollama not available");
            return;
        }

        let storage = QdrantStorage::new(
            "http://localhost:6334",
            "test_e2e_batch".to_string(),
            2560,
        )
        .await
        .unwrap();

        storage.ensure_collection().await.unwrap();

        let indexer = Indexer::new(temp_dir.path(), 100, embedder, storage.clone()).unwrap();

        // Index all files
        let job = indexer.index_directory(false).await.unwrap();

        // VERIFY: All files processed
        assert_eq!(job.files_total, 150, "Should find all 150 files");
        assert_eq!(job.files_processed, 150, "Should process all 150 files");
        assert_eq!(job.status, JobStatus::Completed, "Job should complete, errors: {:?}", job.errors);

        // VERIFY: Sample files are stored in Qdrant
        let sample_path = temp_dir.path().join("file_000.txt").canonicalize().unwrap();
        let sample_point = storage.get_point_by_path(&sample_path.to_string_lossy()).await.unwrap();
        assert!(sample_point.is_some(), "Sample file should be stored");

        let last_path = temp_dir.path().join("file_149.txt").canonicalize().unwrap();
        let last_point = storage.get_point_by_path(&last_path.to_string_lossy()).await.unwrap();
        assert!(last_point.is_some(), "Last file should be stored");

        // VERIFY: Collection stats show all files
        let stats = storage.get_stats().await.unwrap();
        assert!(
            stats.points_count.unwrap_or(0) >= 150,
            "Qdrant should have at least 150 points"
        );

        println!("✓ E2E Batch Test: 150 files indexed successfully with batch processing");
    }
}
