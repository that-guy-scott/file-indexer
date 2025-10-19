use crate::errors::{IndexerError, Result};
use crate::services::scanner::ScannedFile;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use tracing::{debug, warn};

/// Known text file extensions
const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "rs", "py", "js", "ts", "json", "yaml", "yml", "toml", "xml", "html", "css",
    "sh", "bash", "c", "cpp", "h", "java", "go", "rb", "php", "sql", "log", "csv", "ini", "env",
    "jsx", "tsx", "vue", "svelte", "astro", "dockerfile", "makefile", "cmake", "gradle", "maven",
];

/// Processor for determining file type and reading content
#[derive(Clone)]
pub struct Processor {
    max_lines_to_index: usize,
}

impl Processor {
    pub fn new(max_lines_to_index: usize) -> Self {
        Self {
            max_lines_to_index,
        }
    }

    /// Process a scanned file to determine if it's binary and read content if text
    pub fn process(&self, scanned_file: &ScannedFile) -> Result<ProcessedFile> {
        let is_binary = self.is_binary(&scanned_file.absolute_path, &scanned_file.file_extension)?;

        if is_binary {
            debug!(
                "File is binary: {} ({})",
                scanned_file.file_name, scanned_file.file_extension
            );
            Ok(ProcessedFile {
                scanned_file: scanned_file.clone(),
                is_binary: true,
                content_preview: None,
                line_count: None,
            })
        } else {
            debug!(
                "File is text: {} ({})",
                scanned_file.file_name, scanned_file.file_extension
            );
            let (content_preview, line_count) =
                self.read_text_content(&scanned_file.absolute_path)?;

            Ok(ProcessedFile {
                scanned_file: scanned_file.clone(),
                is_binary: false,
                content_preview: Some(content_preview),
                line_count: Some(line_count),
            })
        }
    }

    /// Determine if a file is binary
    fn is_binary(&self, file_path: &str, extension: &str) -> Result<bool> {
        // Check against whitelist first
        if TEXT_EXTENSIONS.contains(&extension) {
            return Ok(false);
        }

        // For unknown extensions, try UTF-8 validation on first 8KB
        let file = File::open(file_path)?;
        let mut reader = BufReader::new(file);
        let mut buffer = vec![0; 8192]; // 8KB

        let bytes_read = reader.read(&mut buffer)?;
        buffer.truncate(bytes_read);

        // Try to convert to UTF-8
        match String::from_utf8(buffer) {
            Ok(_) => Ok(false), // Valid UTF-8, treat as text
            Err(_) => Ok(true), // Invalid UTF-8, treat as binary
        }
    }

    /// Read text content from a file (first N lines)
    fn read_text_content(&self, file_path: &str) -> Result<(String, u32)> {
        let file = File::open(file_path)?;
        let reader = BufReader::new(file);

        let mut content_lines = Vec::new();
        let mut total_line_count = 0u32;

        for line in reader.lines() {
            total_line_count += 1;

            if content_lines.len() < self.max_lines_to_index {
                match line {
                    Ok(line_content) => {
                        content_lines.push(line_content);
                    }
                    Err(e) => {
                        warn!("Error reading line in {}: {}", file_path, e);
                        // If we encounter an error reading a line, treat as binary
                        return Err(IndexerError::FileAccess(format!(
                            "Error reading text file: {}",
                            e
                        )));
                    }
                }
            }
        }

        let content_preview = content_lines.join("\n");

        Ok((content_preview, total_line_count))
    }
}

/// Processed file with content information
#[derive(Debug, Clone)]
pub struct ProcessedFile {
    pub scanned_file: ScannedFile,
    pub is_binary: bool,
    pub content_preview: Option<String>,
    pub line_count: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use std::io::Write;
    use tempfile::TempDir;

    fn create_scanned_file(path: &str, extension: &str, name: &str) -> ScannedFile {
        ScannedFile {
            absolute_path: path.to_string(),
            relative_path: name.to_string(),
            file_name: name.to_string(),
            file_extension: extension.to_string(),
            file_size_bytes: 0,
            created_at: Utc::now(),
            modified_at: Utc::now(),
        }
    }

    #[test]
    fn test_processor_new() {
        let processor = Processor::new(100);
        assert_eq!(processor.max_lines_to_index, 100);
    }

    #[test]
    fn test_is_binary_known_text_extension() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        let mut file = File::create(&file_path).unwrap();
        writeln!(file, "fn main() {{}}").unwrap();

        let processor = Processor::new(100);
        let is_binary = processor
            .is_binary(&file_path.to_string_lossy(), "rs")
            .unwrap();

        assert!(!is_binary);
    }

    #[test]
    fn test_is_binary_utf8_valid() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.unknown");
        let mut file = File::create(&file_path).unwrap();
        writeln!(file, "This is valid UTF-8 text").unwrap();

        let processor = Processor::new(100);
        let is_binary = processor
            .is_binary(&file_path.to_string_lossy(), "unknown")
            .unwrap();

        assert!(!is_binary);
    }

    #[test]
    fn test_is_binary_invalid_utf8() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.bin");
        let mut file = File::create(&file_path).unwrap();
        // Write invalid UTF-8 bytes
        file.write_all(&[0xFF, 0xFE, 0x00, 0x00, 0xFF, 0xFF]).unwrap();

        let processor = Processor::new(100);
        let is_binary = processor
            .is_binary(&file_path.to_string_lossy(), "bin")
            .unwrap();

        assert!(is_binary);
    }

    #[test]
    fn test_read_text_content_simple() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        let mut file = File::create(&file_path).unwrap();
        writeln!(file, "Line 1").unwrap();
        writeln!(file, "Line 2").unwrap();
        writeln!(file, "Line 3").unwrap();

        let processor = Processor::new(100);
        let (content, line_count) = processor
            .read_text_content(&file_path.to_string_lossy())
            .unwrap();

        assert_eq!(line_count, 3);
        assert_eq!(content, "Line 1\nLine 2\nLine 3");
    }

    #[test]
    fn test_read_text_content_respects_max_lines() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        let mut file = File::create(&file_path).unwrap();
        for i in 1..=10 {
            writeln!(file, "Line {}", i).unwrap();
        }

        let processor = Processor::new(5); // Only read 5 lines
        let (content, line_count) = processor
            .read_text_content(&file_path.to_string_lossy())
            .unwrap();

        assert_eq!(line_count, 10); // Total lines
        let content_lines: Vec<_> = content.lines().collect();
        assert_eq!(content_lines.len(), 5); // Only 5 lines in preview
        assert_eq!(content_lines[0], "Line 1");
        assert_eq!(content_lines[4], "Line 5");
    }

    #[test]
    fn test_read_text_content_empty_file() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("empty.txt");
        File::create(&file_path).unwrap();

        let processor = Processor::new(100);
        let (content, line_count) = processor
            .read_text_content(&file_path.to_string_lossy())
            .unwrap();

        assert_eq!(line_count, 0);
        assert_eq!(content, "");
    }

    #[test]
    fn test_process_text_file() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.rs");
        let mut file = File::create(&file_path).unwrap();
        writeln!(file, "fn main() {{").unwrap();
        writeln!(file, "    println!(\"Hello\");").unwrap();
        writeln!(file, "}}").unwrap();

        let scanned = create_scanned_file(&file_path.to_string_lossy(), "rs", "test.rs");

        let processor = Processor::new(100);
        let processed = processor.process(&scanned).unwrap();

        assert!(!processed.is_binary);
        assert!(processed.content_preview.is_some());
        assert_eq!(processed.line_count, Some(3));

        let content = processed.content_preview.unwrap();
        assert!(content.contains("fn main()"));
    }

    #[test]
    fn test_process_binary_file() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("binary.bin");
        let mut file = File::create(&file_path).unwrap();
        file.write_all(&[0xFF, 0xFE, 0x00, 0x00, 0xFF, 0xFF]).unwrap();

        let scanned = create_scanned_file(&file_path.to_string_lossy(), "bin", "binary.bin");

        let processor = Processor::new(100);
        let processed = processor.process(&scanned).unwrap();

        assert!(processed.is_binary);
        assert!(processed.content_preview.is_none());
        assert!(processed.line_count.is_none());
    }

    #[test]
    fn test_process_all_text_extensions() {
        let temp_dir = TempDir::new().unwrap();

        let processor = Processor::new(100);

        // Test a few common extensions
        for ext in &["rs", "py", "js", "md", "toml", "json"] {
            let file_path = temp_dir.path().join(format!("test.{}", ext));
            let mut file = File::create(&file_path).unwrap();
            writeln!(file, "test content").unwrap();

            let scanned = create_scanned_file(
                &file_path.to_string_lossy(),
                ext,
                &format!("test.{}", ext),
            );

            let processed = processor.process(&scanned).unwrap();
            assert!(
                !processed.is_binary,
                "Extension {} should be detected as text",
                ext
            );
        }
    }

    #[test]
    fn test_process_large_file_line_count() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("large.txt");
        let mut file = File::create(&file_path).unwrap();

        // Write 200 lines
        for i in 1..=200 {
            writeln!(file, "Line {}", i).unwrap();
        }

        let scanned = create_scanned_file(&file_path.to_string_lossy(), "txt", "large.txt");

        let processor = Processor::new(50); // Only read 50 lines
        let processed = processor.process(&scanned).unwrap();

        assert!(!processed.is_binary);
        assert_eq!(processed.line_count, Some(200)); // Total lines

        let content = processed.content_preview.unwrap();
        let content_lines: Vec<_> = content.lines().collect();
        assert_eq!(content_lines.len(), 50); // Preview only has 50 lines
    }

    #[test]
    fn test_text_extensions_whitelist() {
        // Verify the whitelist contains expected extensions
        assert!(TEXT_EXTENSIONS.contains(&"rs"));
        assert!(TEXT_EXTENSIONS.contains(&"py"));
        assert!(TEXT_EXTENSIONS.contains(&"md"));
        assert!(TEXT_EXTENSIONS.contains(&"toml"));
        assert!(TEXT_EXTENSIONS.contains(&"json"));

        // Verify binary extensions are not in the list
        assert!(!TEXT_EXTENSIONS.contains(&"bin"));
        assert!(!TEXT_EXTENSIONS.contains(&"exe"));
        assert!(!TEXT_EXTENSIONS.contains(&"dll"));
    }
}
