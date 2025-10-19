use crate::errors::{IndexerError, Result};
use crate::models::FileMetadata;
use chrono::{DateTime, Utc};
use ignore::WalkBuilder;
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{debug, warn};

#[derive(Debug)]
pub struct Scanner {
    base_path: PathBuf,
}

impl Scanner {
    pub fn new<P: AsRef<Path>>(base_path: P) -> Result<Self> {
        let base_path = base_path.as_ref().to_path_buf();

        if !base_path.exists() {
            return Err(IndexerError::InvalidPath(format!(
                "Base path does not exist: {}",
                base_path.display()
            )));
        }

        if !base_path.is_dir() {
            return Err(IndexerError::InvalidPath(format!(
                "Base path is not a directory: {}",
                base_path.display()
            )));
        }

        Ok(Self { base_path })
    }

    /// Scan the directory tree and collect file metadata
    /// Respects .gitignore files and skips ignored paths
    pub fn scan(&self) -> Vec<ScannedFile> {
        let mut files = Vec::new();

        debug!("Starting scan of: {}", self.base_path.display());

        // Build walker with .gitignore support
        let walker = WalkBuilder::new(&self.base_path)
            .follow_links(false) // Don't follow symlinks to avoid cycles
            .git_ignore(true) // Respect .gitignore files
            .git_exclude(true) // Respect .git/info/exclude
            .git_global(false) // Skip global gitignore (optional)
            .build();

        for result in walker {
            match result {
                Ok(entry) => {
                    // Only process files, not directories
                    if entry.file_type().map_or(false, |ft| ft.is_file()) {
                        match self.collect_file_metadata_from_direntry(&entry) {
                            Ok(scanned_file) => {
                                files.push(scanned_file);
                            }
                            Err(e) => {
                                warn!(
                                    "Failed to collect metadata for {}: {}",
                                    entry.path().display(),
                                    e
                                );
                            }
                        }
                    }
                }
                Err(e) => {
                    // Handle ignore errors (permission issues, etc.)
                    warn!("Error walking directory: {}", e);
                }
            }
        }

        debug!("Scan complete. Found {} files", files.len());
        files
    }

    /// Collect metadata from ignore::DirEntry
    fn collect_file_metadata_from_direntry(&self, entry: &ignore::DirEntry) -> Result<ScannedFile> {
        let path = entry.path();
        let metadata = fs::metadata(path)?;

        let absolute_path = fs::canonicalize(path)?;
        let relative_path = path
            .strip_prefix(&self.base_path)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| path.to_string_lossy().to_string());

        let file_name = FileMetadata::extract_file_name(path);
        let file_extension = FileMetadata::extract_extension(path);

        let created_at = metadata
            .created()
            .ok()
            .and_then(|st| DateTime::from_timestamp(
                st.duration_since(std::time::UNIX_EPOCH)
                    .ok()?
                    .as_secs() as i64,
                0,
            ))
            .unwrap_or_else(Utc::now);

        let modified_at = metadata
            .modified()
            .ok()
            .and_then(|st| DateTime::from_timestamp(
                st.duration_since(std::time::UNIX_EPOCH)
                    .ok()?
                    .as_secs() as i64,
                0,
            ))
            .unwrap_or_else(Utc::now);

        Ok(ScannedFile {
            absolute_path: absolute_path.to_string_lossy().to_string(),
            relative_path,
            file_name,
            file_extension,
            file_size_bytes: metadata.len(),
            created_at,
            modified_at,
        })
    }

    /// Collect metadata for a single file (legacy, for tests)
    #[allow(dead_code)]
    fn collect_file_metadata(&self, entry: &walkdir::DirEntry) -> Result<ScannedFile> {
        let path = entry.path();
        let metadata = fs::metadata(path)?;

        let absolute_path = fs::canonicalize(path)?;
        let relative_path = path
            .strip_prefix(&self.base_path)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| path.to_string_lossy().to_string());

        let file_name = FileMetadata::extract_file_name(path);
        let file_extension = FileMetadata::extract_extension(path);

        let created_at = metadata
            .created()
            .ok()
            .and_then(|st| DateTime::from_timestamp(
                st.duration_since(std::time::UNIX_EPOCH)
                    .ok()?
                    .as_secs() as i64,
                0,
            ))
            .unwrap_or_else(Utc::now);

        let modified_at = metadata
            .modified()
            .ok()
            .and_then(|st| DateTime::from_timestamp(
                st.duration_since(std::time::UNIX_EPOCH)
                    .ok()?
                    .as_secs() as i64,
                0,
            ))
            .unwrap_or_else(Utc::now);

        Ok(ScannedFile {
            absolute_path: absolute_path.to_string_lossy().to_string(),
            relative_path,
            file_name,
            file_extension,
            file_size_bytes: metadata.len(),
            created_at,
            modified_at,
        })
    }
}

/// Intermediate structure for scanned files (before processing)
#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub absolute_path: String,
    pub relative_path: String,
    pub file_name: String,
    pub file_extension: String,
    pub file_size_bytes: u64,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_scanner_new_valid_path() {
        let temp_dir = TempDir::new().unwrap();
        let scanner = Scanner::new(temp_dir.path());
        assert!(scanner.is_ok());
    }

    #[test]
    fn test_scanner_new_invalid_path() {
        let scanner = Scanner::new("/nonexistent/path");
        assert!(scanner.is_err());
        assert!(matches!(scanner.unwrap_err(), IndexerError::InvalidPath(_)));
    }

    #[test]
    fn test_scanner_new_file_not_directory() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        File::create(&file_path).unwrap();

        let scanner = Scanner::new(&file_path);
        assert!(scanner.is_err());
        assert!(matches!(scanner.unwrap_err(), IndexerError::InvalidPath(_)));
    }

    #[test]
    fn test_scan_empty_directory() {
        let temp_dir = TempDir::new().unwrap();
        let scanner = Scanner::new(temp_dir.path()).unwrap();

        let files = scanner.scan();
        assert_eq!(files.len(), 0);
    }

    #[test]
    fn test_scan_single_file() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        let mut file = File::create(&file_path).unwrap();
        writeln!(file, "test content").unwrap();

        let scanner = Scanner::new(temp_dir.path()).unwrap();
        let files = scanner.scan();

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file_name, "test.txt");
        assert_eq!(files[0].file_extension, "txt");
        assert!(files[0].file_size_bytes > 0);
    }

    #[test]
    fn test_scan_nested_directories() {
        let temp_dir = TempDir::new().unwrap();

        // Create nested structure
        let sub_dir = temp_dir.path().join("subdir");
        fs::create_dir(&sub_dir).unwrap();

        File::create(temp_dir.path().join("file1.txt")).unwrap();
        File::create(sub_dir.join("file2.rs")).unwrap();
        File::create(sub_dir.join("file3.md")).unwrap();

        let scanner = Scanner::new(temp_dir.path()).unwrap();
        let files = scanner.scan();

        assert_eq!(files.len(), 3);

        // Check that we have all expected files
        let file_names: Vec<_> = files.iter().map(|f| f.file_name.as_str()).collect();
        assert!(file_names.contains(&"file1.txt"));
        assert!(file_names.contains(&"file2.rs"));
        assert!(file_names.contains(&"file3.md"));
    }

    #[test]
    fn test_scan_relative_paths() {
        let temp_dir = TempDir::new().unwrap();
        let sub_dir = temp_dir.path().join("subdir");
        fs::create_dir(&sub_dir).unwrap();

        File::create(temp_dir.path().join("root.txt")).unwrap();
        File::create(sub_dir.join("nested.txt")).unwrap();

        let scanner = Scanner::new(temp_dir.path()).unwrap();
        let files = scanner.scan();

        // Find the nested file
        let nested = files.iter().find(|f| f.file_name == "nested.txt").unwrap();

        // Relative path should be subdir/nested.txt (or subdir\nested.txt on Windows)
        assert!(nested.relative_path.contains("subdir"));
        assert!(nested.relative_path.contains("nested.txt"));

        // Find the root file
        let root = files.iter().find(|f| f.file_name == "root.txt").unwrap();
        assert_eq!(root.relative_path, "root.txt");
    }

    #[test]
    fn test_scan_file_extensions() {
        let temp_dir = TempDir::new().unwrap();

        File::create(temp_dir.path().join("test.TXT")).unwrap();
        File::create(temp_dir.path().join("README")).unwrap();
        File::create(temp_dir.path().join("archive.tar.gz")).unwrap();

        let scanner = Scanner::new(temp_dir.path()).unwrap();
        let files = scanner.scan();

        assert_eq!(files.len(), 3);

        let txt_file = files.iter().find(|f| f.file_name == "test.TXT").unwrap();
        assert_eq!(txt_file.file_extension, "txt"); // Lowercase

        let readme = files.iter().find(|f| f.file_name == "README").unwrap();
        assert_eq!(readme.file_extension, "");

        let archive = files.iter().find(|f| f.file_name == "archive.tar.gz").unwrap();
        assert_eq!(archive.file_extension, "gz");
    }

    #[test]
    fn test_scan_metadata_timestamps() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        File::create(&file_path).unwrap();

        let scanner = Scanner::new(temp_dir.path()).unwrap();
        let files = scanner.scan();

        assert_eq!(files.len(), 1);

        // Timestamps should be recent (within last minute)
        let now = Utc::now();
        let file_modified = files[0].modified_at;
        let diff = (now - file_modified).num_seconds().abs();
        assert!(diff < 60, "Modified timestamp should be recent");
    }

    #[test]
    fn test_symlinks_skipped() {
        let temp_dir = TempDir::new().unwrap();

        // Create a real file
        let real_file = temp_dir.path().join("real.txt");
        File::create(&real_file).unwrap();

        // Create a symlink (only on Unix systems)
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let link_path = temp_dir.path().join("link.txt");
            symlink(&real_file, &link_path).ok(); // Ignore errors if symlink fails

            let scanner = Scanner::new(temp_dir.path()).unwrap();
            let files = scanner.scan();

            // Should find the real file, symlink behavior depends on follow_links(false)
            // With follow_links(false), walkdir still reports symlinks but we skip them
            // by checking is_file() which returns false for symlinks
            assert!(files.len() >= 1);
            assert!(files.iter().any(|f| f.file_name == "real.txt"));
        }

        #[cfg(not(unix))]
        {
            // On non-Unix, just verify the real file is found
            let scanner = Scanner::new(temp_dir.path()).unwrap();
            let files = scanner.scan();
            assert_eq!(files.len(), 1);
            assert_eq!(files[0].file_name, "real.txt");
        }
    }

    #[test]
    fn test_gitignore_respected() {
        let temp_dir = TempDir::new().unwrap();

        // Create .git directory (required for .gitignore to be respected)
        fs::create_dir(temp_dir.path().join(".git")).unwrap();

        // Create .gitignore file
        let gitignore_path = temp_dir.path().join(".gitignore");
        let mut gitignore = File::create(&gitignore_path).unwrap();
        writeln!(gitignore, "*.log").unwrap();
        writeln!(gitignore, "ignored/").unwrap();
        writeln!(gitignore, "temp_*").unwrap();

        // Create files that should be ignored
        File::create(temp_dir.path().join("error.log")).unwrap();
        File::create(temp_dir.path().join("debug.log")).unwrap();
        File::create(temp_dir.path().join("temp_file.txt")).unwrap();

        // Create directory that should be ignored
        let ignored_dir = temp_dir.path().join("ignored");
        fs::create_dir(&ignored_dir).unwrap();
        File::create(ignored_dir.join("should_not_appear.txt")).unwrap();

        // Create files that should NOT be ignored
        File::create(temp_dir.path().join("main.rs")).unwrap();
        File::create(temp_dir.path().join("README.md")).unwrap();
        File::create(temp_dir.path().join("config.toml")).unwrap();

        let scanner = Scanner::new(temp_dir.path()).unwrap();
        let files = scanner.scan();

        // Should find 3 files: main.rs, README.md, config.toml
        // Should NOT find: *.log files, temp_*, .gitignore, or anything in ignored/
        assert_eq!(files.len(), 3, "Expected 3 files, found {}", files.len());

        let file_names: Vec<_> = files.iter().map(|f| f.file_name.as_str()).collect();

        // Verify included files
        assert!(file_names.contains(&"main.rs"));
        assert!(file_names.contains(&"README.md"));
        assert!(file_names.contains(&"config.toml"));

        // Verify excluded files
        assert!(!file_names.contains(&"error.log"));
        assert!(!file_names.contains(&"debug.log"));
        assert!(!file_names.contains(&"temp_file.txt"));
        assert!(!file_names.contains(&"should_not_appear.txt"));
    }

    #[test]
    fn test_nested_gitignore() {
        let temp_dir = TempDir::new().unwrap();

        // Create .git directory (required for .gitignore to be respected)
        fs::create_dir(temp_dir.path().join(".git")).unwrap();

        // Create root .gitignore
        let root_gitignore = temp_dir.path().join(".gitignore");
        let mut root_ignore = File::create(&root_gitignore).unwrap();
        writeln!(root_ignore, "*.log").unwrap();

        // Create subdirectory with its own .gitignore
        let sub_dir = temp_dir.path().join("subdir");
        fs::create_dir(&sub_dir).unwrap();
        let sub_gitignore = sub_dir.join(".gitignore");
        let mut sub_ignore = File::create(&sub_gitignore).unwrap();
        writeln!(sub_ignore, "*.tmp").unwrap();

        // Create files
        File::create(temp_dir.path().join("root.txt")).unwrap();
        File::create(temp_dir.path().join("root.log")).unwrap(); // Ignored by root
        File::create(sub_dir.join("sub.txt")).unwrap();
        File::create(sub_dir.join("sub.log")).unwrap(); // Ignored by root
        File::create(sub_dir.join("sub.tmp")).unwrap(); // Ignored by subdir

        let scanner = Scanner::new(temp_dir.path()).unwrap();
        let files = scanner.scan();

        let file_names: Vec<_> = files.iter().map(|f| f.file_name.as_str()).collect();

        // Should include
        assert!(file_names.contains(&"root.txt"));
        assert!(file_names.contains(&"sub.txt"));

        // .gitignore files themselves are typically not indexed
        // so we don't check for them

        // Should exclude
        assert!(!file_names.contains(&"root.log"));
        assert!(!file_names.contains(&"sub.log"));
        assert!(!file_names.contains(&"sub.tmp"));
    }
}
