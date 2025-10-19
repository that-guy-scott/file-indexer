use crate::errors::{IndexerError, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

/// Ollama API request for embeddings
#[derive(Debug, Serialize)]
struct EmbedRequest {
    model: String,
    input: String,
}

/// Ollama API response for embeddings
#[derive(Debug, Deserialize)]
struct EmbedResponse {
    embeddings: Vec<Vec<f32>>,
}

#[derive(Clone)]
pub struct Embedder {
    client: Client,
    host: String,
    model: String,
    max_retries: usize,
}

impl Embedder {
    /// Create a new embedder instance
    pub fn new(host: String, model: String) -> Self {
        Self {
            client: Client::new(),
            host,
            model,
            max_retries: 3,
        }
    }

    /// Generate embeddings for text content
    pub async fn generate_embedding(&self, text: &str) -> Result<Vec<f32>> {
        if text.is_empty() {
            return Err(IndexerError::Embedding(
                "Cannot generate embedding for empty text".to_string(),
            ));
        }

        let mut last_error = None;

        for attempt in 0..self.max_retries {
            match self.try_generate_embedding(text).await {
                Ok(embedding) => {
                    debug!(
                        "Generated embedding of size {} (attempt {})",
                        embedding.len(),
                        attempt + 1
                    );
                    return Ok(embedding);
                }
                Err(e) => {
                    warn!(
                        "Failed to generate embedding (attempt {}/{}): {}",
                        attempt + 1,
                        self.max_retries,
                        e
                    );
                    last_error = Some(e);

                    // Wait before retrying (exponential backoff)
                    if attempt < self.max_retries - 1 {
                        let wait_ms = 100 * (2_u64.pow(attempt as u32));
                        tokio::time::sleep(tokio::time::Duration::from_millis(wait_ms)).await;
                    }
                }
            }
        }

        Err(last_error.unwrap_or_else(|| {
            IndexerError::Embedding("Failed to generate embedding after retries".to_string())
        }))
    }

    /// Single attempt to generate embedding
    async fn try_generate_embedding(&self, text: &str) -> Result<Vec<f32>> {
        let url = format!("{}/api/embed", self.host);

        let request = EmbedRequest {
            model: self.model.clone(),
            input: text.to_string(),
        };

        let response = self
            .client
            .post(&url)
            .json(&request)
            .send()
            .await
            .map_err(|e| IndexerError::Embedding(format!("HTTP request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(IndexerError::Embedding(format!(
                "Ollama API returned error status: {}",
                response.status()
            )));
        }

        let embed_response: EmbedResponse = response
            .json()
            .await
            .map_err(|e| IndexerError::Embedding(format!("Failed to parse response: {}", e)))?;

        // Extract the first embedding (Ollama returns an array)
        embed_response
            .embeddings
            .into_iter()
            .next()
            .ok_or_else(|| IndexerError::Embedding("No embeddings in response".to_string()))
    }

    /// Check if Ollama is available
    pub async fn health_check(&self) -> Result<bool> {
        let url = format!("{}/api/version", self.host);

        match self.client.get(&url).send().await {
            Ok(response) => Ok(response.status().is_success()),
            Err(_) => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_embedder_new() {
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        assert_eq!(embedder.host, "http://localhost:11434");
        assert_eq!(embedder.model, "qwen3-embedding:4b");
        assert_eq!(embedder.max_retries, 3);
    }

    #[tokio::test]
    async fn test_health_check() {
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        let is_healthy = embedder.health_check().await.unwrap_or(false);

        if is_healthy {
            println!(" Ollama is available");
        } else {
            println!(" Ollama not available (This is OK if Ollama is not running)");
        }
    }

    #[tokio::test]
    async fn test_generate_embedding() {
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        // Check if Ollama is available first
        if !embedder.health_check().await.unwrap_or(false) {
            println!("Skipping test - Ollama not available");
            return;
        }

        let text = "This is a test document for embedding generation.";
        let result = embedder.generate_embedding(text).await;

        assert!(result.is_ok(), "Failed to generate embedding");

        let embedding = result.unwrap();
        assert_eq!(embedding.len(), 2560, "Embedding size should be 2560 for qwen3-embedding:4b");

        // Verify embeddings are normalized (roughly)
        let magnitude: f32 = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!(
            magnitude > 0.0 && magnitude < 2.0,
            "Embedding magnitude should be reasonable"
        );
    }

    #[tokio::test]
    async fn test_generate_embedding_empty_text() {
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        let result = embedder.generate_embedding("").await;
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), IndexerError::Embedding(_)));
    }

    #[tokio::test]
    async fn test_generate_embedding_long_text() {
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        if !embedder.health_check().await.unwrap_or(false) {
            println!("Skipping test - Ollama not available");
            return;
        }

        // Generate a longer text
        let text = "This is a longer test document. ".repeat(50);
        let result = embedder.generate_embedding(&text).await;

        assert!(result.is_ok(), "Should handle longer text");
        let embedding = result.unwrap();
        assert_eq!(embedding.len(), 2560);
    }

    #[tokio::test]
    async fn test_retry_logic_with_invalid_host() {
        let embedder = Embedder::new(
            "http://localhost:99999".to_string(), // Invalid port
            "qwen3-embedding:4b".to_string(),
        );

        let result = embedder.generate_embedding("test").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_multiple_embeddings_same_text() {
        let embedder = Embedder::new(
            "http://localhost:11434".to_string(),
            "qwen3-embedding:4b".to_string(),
        );

        if !embedder.health_check().await.unwrap_or(false) {
            println!("Skipping test - Ollama not available");
            return;
        }

        let text = "Consistent embedding test";

        let embedding1 = embedder.generate_embedding(text).await.unwrap();
        let embedding2 = embedder.generate_embedding(text).await.unwrap();

        // Embeddings should be identical for the same text
        assert_eq!(embedding1.len(), embedding2.len());

        // Check similarity (should be very close, if not identical)
        let dot_product: f32 = embedding1
            .iter()
            .zip(embedding2.iter())
            .map(|(a, b)| a * b)
            .sum();

        assert!(
            dot_product > 0.99,
            "Embeddings for same text should be nearly identical"
        );
    }
}
