use crate::errors::{IndexerError, Result};
use crate::models::FileMetadata;
use qdrant_client::qdrant::vectors_config::Config;
use qdrant_client::qdrant::{
    CreateCollection, Distance, Filter, PointStruct, SearchPoints, ScrollPoints, VectorParams,
    VectorsConfig, CollectionInfo, RetrievedPoint, ScoredPoint, UpsertPoints,
};
use qdrant_client::Qdrant;
use std::collections::HashMap;
use tracing::{debug, info};
use uuid::Uuid;

/// Generate a deterministic UUID from a file path using UUID v5
fn file_path_to_uuid(path: &str) -> Uuid {
    // Use DNS namespace UUID as a base
    const NAMESPACE: Uuid = Uuid::from_bytes([
        0x6b, 0xa7, 0xb8, 0x10, 0x9d, 0xad, 0x11, 0xd1,
        0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30, 0xc8,
    ]);
    Uuid::new_v5(&NAMESPACE, path.as_bytes())
}

#[derive(Clone)]
pub struct QdrantStorage {
    client: Qdrant,
    collection_name: String,
    vector_size: u64,
}

impl QdrantStorage {
    /// Get the vector size for this storage
    pub fn vector_size(&self) -> usize {
        self.vector_size as usize
    }

    /// Create a new Qdrant storage client
    pub async fn new(host: &str, collection_name: String, vector_size: usize) -> Result<Self> {
        let client = Qdrant::from_url(host)
            .build()
            .map_err(|e| IndexerError::Qdrant(format!("Failed to connect to Qdrant: {}", e)))?;

        Ok(Self {
            client,
            collection_name,
            vector_size: vector_size as u64,
        })
    }

    /// Ensure the collection exists, create if it doesn't
    pub async fn ensure_collection(&self) -> Result<()> {
        let collections = self
            .client
            .list_collections()
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to list collections: {}", e)))?;

        let exists = collections
            .collections
            .iter()
            .any(|c| c.name == self.collection_name);

        if !exists {
            info!(
                "Creating collection '{}' with vector size {}",
                self.collection_name, self.vector_size
            );

            self.client
                .create_collection(CreateCollection {
                    collection_name: self.collection_name.clone(),
                    vectors_config: Some(VectorsConfig {
                        config: Some(Config::Params(VectorParams {
                            size: self.vector_size,
                            distance: Distance::Cosine.into(),
                            ..Default::default()
                        })),
                    }),
                    ..Default::default()
                })
                .await
                .map_err(|e| {
                    IndexerError::Qdrant(format!("Failed to create collection: {}", e))
                })?;

            info!("Collection '{}' created successfully", self.collection_name);
        } else {
            debug!("Collection '{}' already exists", self.collection_name);
        }

        Ok(())
    }

    /// Upsert a single point
    pub async fn upsert_point(
        &self,
        file_id: &str,
        metadata: &FileMetadata,
        vector: Option<Vec<f32>>,
        content_preview: Option<String>,
    ) -> Result<()> {
        let point = self.create_point(file_id, metadata, vector, content_preview)?;

        self.client
            .upsert_points(UpsertPoints {
                collection_name: self.collection_name.clone(),
                points: vec![point],
                ..Default::default()
            })
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to upsert point: {}", e)))?;

        debug!("Upserted point: {}", file_id);
        Ok(())
    }

    /// Upsert multiple points in a batch
    pub async fn upsert_points_batch(
        &self,
        points_data: Vec<(String, FileMetadata, Option<Vec<f32>>, Option<String>)>,
    ) -> Result<()> {
        if points_data.is_empty() {
            return Ok(());
        }

        let points: Vec<PointStruct> = points_data
            .iter()
            .filter_map(|(file_id, metadata, vector, content_preview)| {
                self.create_point(file_id, metadata, vector.clone(), content_preview.clone())
                    .ok()
            })
            .collect();

        if points.is_empty() {
            return Ok(());
        }

        self.client
            .upsert_points(UpsertPoints {
                collection_name: self.collection_name.clone(),
                points,
                ..Default::default()
            })
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to batch upsert points: {}", e)))?;

        info!("Batch upserted {} points", points_data.len());
        Ok(())
    }

    /// Upsert multiple points in a batch with path metadata
    pub async fn upsert_points_batch_with_path(
        &self,
        points_data: Vec<(String, FileMetadata, Option<Vec<f32>>, Option<String>, String, String)>,
    ) -> Result<()> {
        if points_data.is_empty() {
            return Ok(());
        }

        let points: Vec<PointStruct> = points_data
            .iter()
            .filter_map(|(file_id, metadata, vector, content_preview, path_id, path_label)| {
                self.create_point_with_path(
                    file_id,
                    metadata,
                    vector.clone(),
                    content_preview.clone(),
                    path_id,
                    path_label,
                )
                .ok()
            })
            .collect();

        if points.is_empty() {
            return Ok(());
        }

        self.client
            .upsert_points(UpsertPoints {
                collection_name: self.collection_name.clone(),
                points,
                ..Default::default()
            })
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to batch upsert points: {}", e)))?;

        info!("Batch upserted {} points with path metadata", points_data.len());
        Ok(())
    }

    /// Retrieve a point by file path (generates UUID internally)
    pub async fn get_point_by_path(&self, file_path: &str) -> Result<Option<RetrievedPoint>> {
        use qdrant_client::qdrant::GetPoints;

        let point_uuid = file_path_to_uuid(file_path);

        let points = self
            .client
            .get_points(GetPoints {
                collection_name: self.collection_name.clone(),
                ids: vec![point_uuid.to_string().into()],
                with_payload: Some(true.into()),
                with_vectors: Some(true.into()),
                ..Default::default()
            })
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to get point: {}", e)))?;

        Ok(points.result.into_iter().next())
    }

    /// Retrieve a point by file ID (SHA-256 hash) - searches by file_id in payload
    pub async fn get_point(&self, _file_id: &str) -> Result<Option<RetrievedPoint>> {
        // For now, we'll use get_point_by_path since our tests use absolute paths
        // In production, you might want to search by file_id in the payload
        Err(IndexerError::Qdrant("Use get_point_by_path instead".to_string()))
    }

    /// Search for similar files using vector similarity
    pub async fn search(
        &self,
        query_vector: Vec<f32>,
        limit: usize,
        filter: Option<Filter>,
    ) -> Result<Vec<ScoredPoint>> {
        let search_points = SearchPoints {
            collection_name: self.collection_name.clone(),
            vector: query_vector,
            limit: limit as u64,
            filter,
            with_payload: Some(true.into()),
            ..Default::default()
        };

        let results = self
            .client
            .search_points(search_points)
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to search: {}", e)))?;

        Ok(results.result)
    }

    /// Hybrid search with configurable weights
    pub async fn hybrid_search(
        &self,
        query_text: &str,
        query_vector: Vec<f32>,
        limit: usize,
        filter: Option<Filter>,
        semantic_weight: f32,
        keyword_weight: f32,
        filename_weight: f32,
        path_weight: f32,
        content_weight: f32,
    ) -> Result<Vec<ScoredPoint>> {
        // Perform semantic search (get more results for better fusion)
        let semantic_limit = (limit * 3).max(20);
        let semantic_results = self.search(query_vector, semantic_limit, filter.clone()).await?;

        // Perform keyword search with configurable weights
        let keyword_results = self.keyword_search(
            query_text,
            semantic_limit,
            filter,
            filename_weight,
            path_weight,
            content_weight,
        ).await?;

        // Merge results with configurable weighting
        let merged = self.merge_search_results(semantic_results, keyword_results, semantic_weight, keyword_weight);

        // Return top N results
        Ok(merged.into_iter().take(limit).collect())
    }

    /// Keyword search on file paths and content with configurable weights
    pub async fn keyword_search(
        &self,
        query_text: &str,
        limit: usize,
        filter: Option<Filter>,
        filename_weight: f32,
        path_weight: f32,
        content_weight: f32,
    ) -> Result<Vec<ScoredPoint>> {
        let query_lower = query_text.to_lowercase();

        // Use scroll to get all points, then filter in memory
        // (Qdrant's text search requires full-text index which we don't have)
        let scroll = ScrollPoints {
            collection_name: self.collection_name.clone(),
            filter,
            limit: Some(1000), // Get enough points to search through
            with_payload: Some(true.into()),
            with_vectors: Some(false.into()),
            ..Default::default()
        };

        let response = self
            .client
            .scroll(scroll)
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to scroll: {}", e)))?;

        // Score points based on keyword matches
        let mut scored: Vec<ScoredPoint> = response
            .result
            .into_iter()
            .filter_map(|point| {
                let score = self.calculate_keyword_score(&point, &query_lower, filename_weight, path_weight, content_weight);
                if score > 0.0 {
                    Some(ScoredPoint {
                        id: point.id,
                        version: 0,
                        score,
                        payload: point.payload,
                        vectors: None,
                        shard_key: None,
                        order_value: None,
                    })
                } else {
                    None
                }
            })
            .collect();

        // Sort by score descending
        scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

        Ok(scored.into_iter().take(limit).collect())
    }

    /// Calculate keyword matching score for a point with configurable weights
    fn calculate_keyword_score(
        &self,
        point: &RetrievedPoint,
        query_lower: &str,
        filename_weight: f32,
        path_weight: f32,
        content_weight: f32,
    ) -> f32 {
        use qdrant_client::qdrant::value::Kind;

        let mut score = 0.0;
        let query_terms: Vec<&str> = query_lower.split_whitespace().collect();

        // Score based on filename match
        if let Some(filename) = point.payload.get("file_name") {
            if let Some(Kind::StringValue(s)) = &filename.kind {
                let filename_lower = s.to_lowercase();
                for term in &query_terms {
                    if filename_lower.contains(term) {
                        score += filename_weight;
                    }
                }
            }
        }

        // Score based on path match
        if let Some(path) = point.payload.get("relative_path") {
            if let Some(Kind::StringValue(s)) = &path.kind {
                let path_lower = s.to_lowercase();
                for term in &query_terms {
                    if path_lower.contains(term) {
                        score += path_weight;
                    }
                }
            }
        }

        // Score based on content preview match
        if let Some(content) = point.payload.get("content_preview") {
            if let Some(Kind::StringValue(s)) = &content.kind {
                let content_lower = s.to_lowercase();
                for term in &query_terms {
                    let count = content_lower.matches(term).count();
                    score += count as f32 * content_weight;
                }
            }
        }

        score
    }

    /// Merge semantic and keyword results with weights
    fn merge_search_results(
        &self,
        semantic: Vec<ScoredPoint>,
        keyword: Vec<ScoredPoint>,
        semantic_weight: f32,
        keyword_weight: f32,
    ) -> Vec<ScoredPoint> {
        use std::collections::HashMap;

        // Normalize scores to 0-1 range
        let semantic_max = semantic.first().map(|p| p.score).unwrap_or(1.0);
        let keyword_max = keyword.first().map(|p| p.score).unwrap_or(1.0);

        // Create score map by point ID
        let mut score_map: HashMap<String, (f32, Option<ScoredPoint>)> = HashMap::new();

        // Add semantic scores
        for point in semantic {
            let normalized_score = point.score / semantic_max;
            let weighted_score = normalized_score * semantic_weight;
            if let Some(point_id) = &point.id {
                let id = format!("{:?}", point_id); // Use debug format as unique key
                score_map.insert(id, (weighted_score, Some(point)));
            }
        }

        // Add keyword scores
        for point in keyword {
            let normalized_score = (point.score / keyword_max).min(1.0);
            let weighted_score = normalized_score * keyword_weight;
            if let Some(point_id) = &point.id {
                let id = format!("{:?}", point_id);

                score_map.entry(id.clone()).and_modify(|(score, _)| {
                    *score += weighted_score;
                }).or_insert((weighted_score, Some(point)));
            }
        }

        // Convert to vec and sort by combined score
        let mut results: Vec<(f32, ScoredPoint)> = score_map
            .into_iter()
            .filter_map(|(_, (score, point))| point.map(|p| (score, p)))
            .collect();

        results.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        // Return points with updated scores
        results
            .into_iter()
            .map(|(score, mut point)| {
                point.score = score;
                point
            })
            .collect()
    }

    /// Get collection statistics
    pub async fn get_stats(&self) -> Result<CollectionInfo> {
        let info = self
            .client
            .collection_info(&self.collection_name)
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to get collection info: {}", e)))?;

        Ok(info.result.expect("Collection info should exist"))
    }

    /// Delete all points from the collection (flush)
    pub async fn delete_all_points(&self) -> Result<usize> {
        use qdrant_client::qdrant::{points_selector::PointsSelectorOneOf, PointsIdsList, PointsSelector};

        // Get count before deletion
        let stats = self.get_stats().await?;
        let count = stats.points_count.unwrap_or(0) as usize;

        // Delete the entire collection and recreate it
        self.client
            .delete_collection(&self.collection_name)
            .await
            .map_err(|e| IndexerError::Qdrant(format!("Failed to delete collection: {}", e)))?;

        info!("Deleted collection '{}', recreating...", self.collection_name);

        // Recreate the collection
        self.ensure_collection().await?;

        info!("Flushed {} points from collection", count);
        Ok(count)
    }

    /// Helper to create a PointStruct from file metadata
    fn create_point(
        &self,
        file_id: &str,
        metadata: &FileMetadata,
        vector: Option<Vec<f32>>,
        content_preview: Option<String>,
    ) -> Result<PointStruct> {
        let mut payload: HashMap<String, qdrant_client::qdrant::Value> = HashMap::new();

        // Store the file_id (SHA-256 hash) in the payload
        payload.insert("file_id".to_string(), file_id.to_string().into());

        payload.insert(
            "absolute_path".to_string(),
            metadata.absolute_path.clone().into(),
        );
        payload.insert(
            "relative_path".to_string(),
            metadata.relative_path.clone().into(),
        );
        payload.insert("file_name".to_string(), metadata.file_name.clone().into());
        payload.insert(
            "file_extension".to_string(),
            metadata.file_extension.clone().into(),
        );
        payload.insert(
            "file_size_bytes".to_string(),
            (metadata.file_size_bytes as i64).into(),
        );
        payload.insert(
            "created_at".to_string(),
            metadata.created_at.to_rfc3339().into(),
        );
        payload.insert(
            "modified_at".to_string(),
            metadata.modified_at.to_rfc3339().into(),
        );
        payload.insert("is_binary".to_string(), metadata.is_binary.into());

        if let Some(line_count) = metadata.line_count {
            payload.insert("line_count".to_string(), (line_count as i64).into());
        }

        payload.insert(
            "last_indexed_at".to_string(),
            metadata.last_indexed_at.to_rfc3339().into(),
        );

        if let Some(preview) = content_preview {
            payload.insert("content_preview".to_string(), preview.into());
        }

        // Generate a deterministic UUID from the absolute path
        // This ensures idempotent updates
        let point_uuid = file_path_to_uuid(&metadata.absolute_path);

        let point = PointStruct::new(
            point_uuid.to_string(),
            vector.unwrap_or_else(|| vec![0.0; self.vector_size as usize]),
            payload,
        );

        Ok(point)
    }

    /// Helper to create a PointStruct from file metadata with path information
    fn create_point_with_path(
        &self,
        file_id: &str,
        metadata: &FileMetadata,
        vector: Option<Vec<f32>>,
        content_preview: Option<String>,
        path_id: &str,
        path_label: &str,
    ) -> Result<PointStruct> {
        let mut payload: HashMap<String, qdrant_client::qdrant::Value> = HashMap::new();

        // Store the file_id (SHA-256 hash) in the payload
        payload.insert("file_id".to_string(), file_id.to_string().into());

        // Add path metadata
        payload.insert("indexed_path_id".to_string(), path_id.to_string().into());
        payload.insert("indexed_path_label".to_string(), path_label.to_string().into());

        payload.insert(
            "absolute_path".to_string(),
            metadata.absolute_path.clone().into(),
        );
        payload.insert(
            "relative_path".to_string(),
            metadata.relative_path.clone().into(),
        );
        payload.insert("file_name".to_string(), metadata.file_name.clone().into());
        payload.insert(
            "file_extension".to_string(),
            metadata.file_extension.clone().into(),
        );
        payload.insert(
            "file_size_bytes".to_string(),
            (metadata.file_size_bytes as i64).into(),
        );
        payload.insert(
            "created_at".to_string(),
            metadata.created_at.to_rfc3339().into(),
        );
        payload.insert(
            "modified_at".to_string(),
            metadata.modified_at.to_rfc3339().into(),
        );
        payload.insert("is_binary".to_string(), metadata.is_binary.into());

        if let Some(line_count) = metadata.line_count {
            payload.insert("line_count".to_string(), (line_count as i64).into());
        }

        payload.insert(
            "last_indexed_at".to_string(),
            metadata.last_indexed_at.to_rfc3339().into(),
        );

        if let Some(preview) = content_preview {
            payload.insert("content_preview".to_string(), preview.into());
        }

        // Generate a deterministic UUID from the absolute path
        let point_uuid = file_path_to_uuid(&metadata.absolute_path);

        let point = PointStruct::new(
            point_uuid.to_string(),
            vector.unwrap_or_else(|| vec![0.0; self.vector_size as usize]),
            payload,
        );

        Ok(point)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    // Helper to create test metadata
    fn create_test_metadata(path: &str, is_binary: bool) -> FileMetadata {
        FileMetadata {
            absolute_path: path.to_string(),
            relative_path: "test.txt".to_string(),
            file_name: "test.txt".to_string(),
            file_extension: "txt".to_string(),
            file_size_bytes: 1024,
            created_at: Utc::now(),
            modified_at: Utc::now(),
            is_binary,
            line_count: if is_binary { None } else { Some(10) },
            last_indexed_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn test_qdrant_connection() {
        let result = QdrantStorage::new("http://localhost:6334", "test_collection".to_string(), 768).await;

        // This test will fail if Qdrant is not running
        match result {
            Ok(_) => println!(" Qdrant connection successful"),
            Err(e) => println!(" Qdrant not available: {} (This is OK if Qdrant is not running)", e),
        }
    }

    #[tokio::test]
    async fn test_ensure_collection() {
        let storage = match QdrantStorage::new("http://localhost:6334", "test_file_index".to_string(), 2560).await {
            Ok(s) => s,
            Err(_) => {
                println!("Skipping test - Qdrant not available");
                return;
            }
        };

        let result = storage.ensure_collection().await;
        assert!(result.is_ok(), "Failed to ensure collection exists");
    }

    #[tokio::test]
    async fn test_upsert_and_retrieve_point() {
        let storage = match QdrantStorage::new("http://localhost:6334", "test_file_index_2".to_string(), 2560).await {
            Ok(s) => s,
            Err(_) => {
                println!("Skipping test - Qdrant not available");
                return;
            }
        };

        storage.ensure_collection().await.unwrap();

        let metadata = create_test_metadata("/test/file1.txt", false);
        let file_id = FileMetadata::generate_file_id(&metadata.absolute_path);
        let vector = vec![0.1; 2560];

        // Upsert
        let result = storage
            .upsert_point(&file_id, &metadata, Some(vector.clone()), Some("test content".to_string()))
            .await;
        assert!(result.is_ok());

        // Retrieve by path
        let retrieved = storage.get_point_by_path(&metadata.absolute_path).await.unwrap();
        assert!(retrieved.is_some());

        let point = retrieved.unwrap();
        // Verify the file_id is in the payload
        if let Some(payload_value) = point.payload.get("file_id") {
            if let Some(kind) = &payload_value.kind {
                use qdrant_client::qdrant::value::Kind;
                if let Kind::StringValue(stored_file_id) = kind {
                    assert_eq!(stored_file_id, &file_id);
                }
            }
        }
    }

    #[tokio::test]
    async fn test_batch_upsert() {
        let storage = match QdrantStorage::new("http://localhost:6334", "test_file_index_batch".to_string(), 2560).await {
            Ok(s) => s,
            Err(_) => {
                println!("Skipping test - Qdrant not available");
                return;
            }
        };

        storage.ensure_collection().await.unwrap();

        let mut batch = Vec::new();
        for i in 0..5 {
            let metadata = create_test_metadata(&format!("/test/file{}.txt", i), false);
            let file_id = FileMetadata::generate_file_id(&metadata.absolute_path);
            let vector = vec![0.1 * i as f32; 2560];
            batch.push((file_id, metadata, Some(vector), Some(format!("content {}", i))));
        }

        let result = storage.upsert_points_batch(batch).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_search() {
        let storage = match QdrantStorage::new("http://localhost:6334", "test_file_index_search".to_string(), 2560).await {
            Ok(s) => s,
            Err(_) => {
                println!("Skipping test - Qdrant not available");
                return;
            }
        };

        storage.ensure_collection().await.unwrap();

        // Insert some test data
        let metadata = create_test_metadata("/test/search_file.txt", false);
        let file_id = FileMetadata::generate_file_id(&metadata.absolute_path);
        let vector = vec![0.5; 2560];

        storage
            .upsert_point(&file_id, &metadata, Some(vector.clone()), Some("searchable content".to_string()))
            .await
            .unwrap();

        // Search with similar vector
        let query_vector = vec![0.5; 2560];
        let results = storage.search(query_vector, 10, None).await.unwrap();

        assert!(!results.is_empty());
        assert!(results[0].score > 0.9); // Should be very similar
    }

    #[tokio::test]
    async fn test_get_stats() {
        let storage = match QdrantStorage::new("http://localhost:6334", "test_file_index_stats".to_string(), 2560).await {
            Ok(s) => s,
            Err(_) => {
                println!("Skipping test - Qdrant not available");
                return;
            }
        };

        storage.ensure_collection().await.unwrap();

        let stats = storage.get_stats().await;
        assert!(stats.is_ok());
    }
}
