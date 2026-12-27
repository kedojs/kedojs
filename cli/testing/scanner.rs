#![allow(dead_code)]

use rayon::prelude::*;
use regex::Regex;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::{DirEntry, WalkDir};

/// Represents a file entry with metadata and content access
#[derive(Debug, Clone)]
pub struct FileEntry {
    /// Full path to the file
    path: PathBuf,
    /// File name only
    name: String,
    /// File extension (without the dot)
    extension: Option<String>,
    /// File size in bytes
    size: u64,
    /// Last modified timestamp (Unix timestamp)
    modified: u64,
    /// Whether this is a directory
    is_dir: bool,
    /// Cached file content (loaded lazily)
    content: Option<String>,
}

impl FileEntry {
    /// Create a new FileEntry from a path
    pub fn new(path: &Path) -> io::Result<Self> {
        let metadata = fs::metadata(path)?;
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        let extension = path
            .extension()
            .and_then(OsStr::to_str)
            .map(|s| s.to_string());

        let modified = metadata
            .modified()
            .unwrap_or(UNIX_EPOCH)
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        Ok(FileEntry {
            path: path.to_path_buf(),
            name,
            extension,
            size: metadata.len(),
            modified,
            is_dir: metadata.is_dir(),
            content: None,
        })
    }

    /// Get the file path
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Get the file name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get the file extension
    pub fn extension(&self) -> Option<&str> {
        self.extension.as_deref()
    }

    /// Get the file size in bytes
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Get the last modified timestamp
    pub fn modified(&self) -> u64 {
        self.modified
    }

    /// Check if this is a directory
    pub fn is_dir(&self) -> bool {
        self.is_dir
    }

    /// Check if this is a file
    pub fn is_file(&self) -> bool {
        !self.is_dir
    }

    /// Get the file content (loads and caches it if not already loaded)
    pub fn content(&mut self) -> io::Result<&str> {
        if self.content.is_none() {
            if self.is_file() {
                self.content = Some(fs::read_to_string(&self.path)?);
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Cannot read content of a directory",
                ));
            }
        }
        self.content.as_deref().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "file content was not loaded after a successful read",
            )
        })
    }

    /// Get the file content as lines
    pub fn lines(&mut self) -> io::Result<Vec<&str>> {
        let content = self.content()?;
        Ok(content.lines().collect())
    }

    /// Get the file path as a string
    pub fn path_string(&self) -> String {
        self.path.to_string_lossy().to_string()
    }

    /// Check if the file name matches a glob pattern
    pub fn matches_glob(&self, pattern: &str) -> bool {
        if let Ok(pattern) = glob::Pattern::new(pattern) {
            pattern.matches(&self.name)
        } else {
            false
        }
    }

    /// Check if the file path matches a glob pattern
    pub fn matches_path_glob(&self, pattern: &str) -> bool {
        if let Ok(pattern) = glob::Pattern::new(pattern) {
            pattern.matches_path(&self.path)
        } else {
            false
        }
    }
}

impl File for FileEntry {
    fn new(path: &Path) -> Self {
        FileEntry::new(path).unwrap_or_else(|_| {
            // Fallback for files that can't be read
            FileEntry {
                path: path.to_path_buf(),
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                extension: path
                    .extension()
                    .and_then(OsStr::to_str)
                    .map(|s| s.to_string()),
                size: 0,
                modified: 0,
                is_dir: path.is_dir(),
                content: None,
            }
        })
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn content(&self) -> &str {
        // This is a bit of a hack for the trait compatibility
        // In practice, you should use the mutable content() method
        ""
    }

    fn lines(&self) -> Vec<&str> {
        // This is a bit of a hack for the trait compatibility
        // In practice, you should use the mutable lines() method
        vec![]
    }
}

/// Legacy trait for file operations
pub trait File {
    fn new(path: &Path) -> Self;
    fn path(&self) -> &Path;
    fn content(&self) -> &str;
    fn lines(&self) -> Vec<&str>;
}

/// Trait for testing scanner
/// this is intended to be used for search test file
pub trait IFileScanner<FileType: File> {
    fn new(path: &Path) -> Self;
    fn scan(&self) -> Vec<FileType>;
}

/// Pattern matching types for file scanning
#[derive(Debug, Clone)]
pub enum Pattern {
    /// Match by file extension (e.g., "js", "ts")
    Extension(String),
    /// Match by glob pattern (e.g., "*_test.js", "**/*.rs")
    Glob(String),
    /// Match by regex pattern
    Regex(String),
    /// Match by exact filename
    ExactName(String),
    /// Match files that contain any of the patterns
    Any(Vec<Pattern>),
    /// Match files that match all of the patterns
    All(Vec<Pattern>),
}

impl Pattern {
    /// Create a new extension pattern
    pub fn extension(ext: &str) -> Self {
        Pattern::Extension(ext.to_string())
    }

    /// Create a new glob pattern
    pub fn glob(pattern: &str) -> Self {
        Pattern::Glob(pattern.to_string())
    }

    /// Create a new regex pattern
    pub fn regex(pattern: &str) -> Self {
        Pattern::Regex(pattern.to_string())
    }

    /// Create a new exact name pattern
    pub fn exact_name(name: &str) -> Self {
        Pattern::ExactName(name.to_string())
    }

    /// Create a pattern that matches any of the given patterns
    pub fn any(patterns: Vec<Pattern>) -> Self {
        Pattern::Any(patterns)
    }

    /// Create a pattern that matches all of the given patterns
    pub fn all(patterns: Vec<Pattern>) -> Self {
        Pattern::All(patterns)
    }

    /// Check if a file entry matches this pattern
    pub fn matches(&self, entry: &FileEntry) -> bool {
        match self {
            Pattern::Extension(ext) => {
                entry.extension().map(|e| e == ext).unwrap_or(false)
            }
            Pattern::Glob(pattern) => entry.matches_glob(pattern),
            Pattern::Regex(pattern) => {
                if let Ok(regex) = Regex::new(pattern) {
                    regex.is_match(entry.name())
                } else {
                    false
                }
            }
            Pattern::ExactName(name) => entry.name() == name,
            Pattern::Any(patterns) => patterns.iter().any(|p| p.matches(entry)),
            Pattern::All(patterns) => patterns.iter().all(|p| p.matches(entry)),
        }
    }
}

/// Configuration for FileScanner
#[derive(Debug, Clone)]
pub struct ScanConfig {
    /// Root directory to scan
    pub root_path: PathBuf,
    /// Pattern to match files against
    pub pattern: Option<Pattern>,
    /// File extension pattern to match (legacy support)
    pub file_extension: Option<String>,
    /// Maximum depth to scan (None for unlimited)
    pub max_depth: Option<usize>,
    /// Whether to follow symbolic links
    pub follow_links: bool,
    /// Whether to use parallel processing
    pub parallel: bool,
    /// Whether to include directories in results
    pub include_directories: bool,
    /// Minimum file size in bytes
    pub min_size: Option<u64>,
    /// Maximum file size in bytes
    pub max_size: Option<u64>,
}

impl ScanConfig {
    pub fn new<P: AsRef<Path>>(root_path: P) -> Self {
        Self {
            root_path: root_path.as_ref().to_path_buf(),
            pattern: None,
            file_extension: None,
            max_depth: None,
            follow_links: false,
            parallel: true,
            include_directories: false,
            min_size: None,
            max_size: None,
        }
    }

    /// Set the pattern for matching files
    pub fn with_pattern(mut self, pattern: Pattern) -> Self {
        self.pattern = Some(pattern);
        self
    }

    /// Set file extension pattern (legacy method)
    pub fn with_extension(mut self, ext: &str) -> Self {
        self.file_extension = Some(ext.to_string());
        self.pattern = Some(Pattern::extension(ext));
        self
    }

    /// Set glob pattern for matching files
    pub fn with_glob(mut self, pattern: &str) -> Self {
        self.pattern = Some(Pattern::glob(pattern));
        self
    }

    /// Set regex pattern for matching files
    pub fn with_regex(mut self, pattern: &str) -> Self {
        self.pattern = Some(Pattern::regex(pattern));
        self
    }

    /// Set exact filename to match
    pub fn with_exact_name(mut self, name: &str) -> Self {
        self.pattern = Some(Pattern::exact_name(name));
        self
    }

    pub fn with_max_depth(mut self, depth: usize) -> Self {
        self.max_depth = Some(depth);
        self
    }

    pub fn with_follow_links(mut self, follow: bool) -> Self {
        self.follow_links = follow;
        self
    }

    pub fn with_parallel(mut self, parallel: bool) -> Self {
        self.parallel = parallel;
        self
    }

    pub fn with_include_directories(mut self, include: bool) -> Self {
        self.include_directories = include;
        self
    }

    pub fn with_size_range(
        mut self,
        min_size: Option<u64>,
        max_size: Option<u64>,
    ) -> Self {
        self.min_size = min_size;
        self.max_size = max_size;
        self
    }
}

/// High-performance file scanner implementation
pub struct FileScanner {
    config: ScanConfig,
}

impl FileScanner {
    pub fn new(config: ScanConfig) -> Self {
        Self { config }
    }

    /// Check if a file matches the configured pattern
    fn matches_pattern(&self, entry: &DirEntry) -> bool {
        // Check if it's a file or directory based on configuration
        if entry.file_type().is_dir() && !self.config.include_directories {
            return false;
        }
        if entry.file_type().is_file() && self.config.include_directories {
            return false;
        }

        // Create a FileEntry for pattern matching
        if let Ok(file_entry) = FileEntry::new(entry.path()) {
            // Check size constraints
            if let Some(min_size) = self.config.min_size {
                if file_entry.size() < min_size {
                    return false;
                }
            }
            if let Some(max_size) = self.config.max_size {
                if file_entry.size() > max_size {
                    return false;
                }
            }

            // Check pattern matching
            if let Some(ref pattern) = self.config.pattern {
                pattern.matches(&file_entry)
            } else if let Some(ref ext) = self.config.file_extension {
                // Legacy extension matching
                entry
                    .path()
                    .extension()
                    .and_then(OsStr::to_str)
                    .map(|file_ext| file_ext == ext)
                    .unwrap_or(false)
            } else {
                true
            }
        } else {
            false
        }
    }

    /// Collect all matching file paths efficiently
    fn collect_paths(&self) -> Vec<PathBuf> {
        let mut walker =
            WalkDir::new(&self.config.root_path).follow_links(self.config.follow_links);

        if let Some(depth) = self.config.max_depth {
            walker = walker.max_depth(depth);
        }

        walker
            .into_iter()
            .filter_map(|entry| entry.ok())
            .filter(|entry| self.matches_pattern(entry))
            .map(|entry| entry.into_path())
            .collect()
    }

    /// Get the scan configuration
    pub fn config(&self) -> &ScanConfig {
        &self.config
    }

    /// Scan and return FileEntry objects instead of the generic File trait
    pub fn scan_entries(&self) -> Vec<FileEntry> {
        let paths = self.collect_paths();

        if self.config.parallel && paths.len() > 100 {
            // Use parallel processing for large numbers of files
            paths
                .into_par_iter()
                .filter_map(|path| FileEntry::new(&path).ok())
                .collect()
        } else {
            // Use sequential processing for smaller workloads
            paths
                .into_iter()
                .filter_map(|path| FileEntry::new(&path).ok())
                .collect()
        }
    }
}

impl<FileType: File + Send + Sync> IFileScanner<FileType> for FileScanner {
    fn new(path: &Path) -> Self {
        Self::new(ScanConfig::new(path))
    }

    fn scan(&self) -> Vec<FileType> {
        let paths = self.collect_paths();

        if self.config.parallel && paths.len() > 100 {
            // Use parallel processing for large numbers of files
            paths
                .into_par_iter()
                .map(|path| FileType::new(&path))
                .collect()
        } else {
            // Use sequential processing for smaller workloads
            paths.into_iter().map(|path| FileType::new(&path)).collect()
        }
    }
}

// Convenience functions for common patterns
impl FileScanner {
    /// Create a scanner for specific file extensions
    pub fn for_extensions<P: AsRef<Path>>(root_path: P, extensions: &[&str]) -> Self {
        let patterns: Vec<Pattern> = extensions
            .iter()
            .map(|ext| Pattern::extension(ext))
            .collect();

        let pattern = Pattern::any(patterns);

        Self::new(
            ScanConfig::new(root_path)
                .with_pattern(pattern)
                .with_parallel(true),
        )
    }

    /// Create a scanner for files matching a regex pattern
    pub fn for_regex<P: AsRef<Path>>(root_path: P, regex_pattern: &str) -> Self {
        Self::new(
            ScanConfig::new(root_path)
                .with_regex(regex_pattern)
                .with_parallel(true),
        )
    }

    /// Create a scanner for files matching a glob pattern
    pub fn for_glob<P: AsRef<Path>>(root_path: P, glob_pattern: &str) -> Self {
        Self::new(
            ScanConfig::new(root_path)
                .with_glob(glob_pattern)
                .with_parallel(true),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;
    use tempfile::TempDir;

    pub fn scan_with_complex_pattern(root_path: &Path) -> Vec<FileEntry> {
        // Find TypeScript files that are either test files or end with .spec.ts
        let pattern = Pattern::all(vec![
            Pattern::extension("ts"),
            Pattern::any(vec![
                Pattern::glob("*_test.ts"),
                Pattern::glob("*.test.ts"),
                Pattern::glob("*.spec.ts"),
            ]),
        ]);

        let config = ScanConfig::new(root_path)
            .with_pattern(pattern)
            .with_max_depth(5)
            .with_parallel(true);

        let scanner = FileScanner::new(config);
        scanner.scan_entries()
    }

    pub fn find_config_files(root_path: &Path) -> Vec<FileEntry> {
        let pattern = Pattern::any(vec![
            Pattern::exact_name("package.json"),
            Pattern::exact_name("Cargo.toml"),
            Pattern::exact_name("tsconfig.json"),
            Pattern::glob("*.config.js"),
            Pattern::glob("*.config.ts"),
            Pattern::glob(".*rc"),
        ]);

        let config = ScanConfig::new(root_path)
            .with_pattern(pattern)
            .with_max_depth(3);

        let scanner = FileScanner::new(config);
        scanner.scan_entries()
    }

    pub fn find_barrel_files(root_path: &Path) -> Vec<FileEntry> {
        let pattern = Pattern::any(vec![
            Pattern::exact_name("index.js"),
            Pattern::exact_name("index.ts"),
            Pattern::exact_name("mod.rs"),
        ]);

        let config = ScanConfig::new(root_path).with_pattern(pattern);
        let scanner = FileScanner::new(config);
        scanner.scan_entries()
    }

    #[test]
    fn test_complex_pattern_matching() {
        let temp_dir = TempDir::new().unwrap();

        // Create test files
        File::create(temp_dir.path().join("component_test.ts")).unwrap();
        File::create(temp_dir.path().join("utils.spec.ts")).unwrap();
        File::create(temp_dir.path().join("main.ts")).unwrap();
        File::create(temp_dir.path().join("config.js")).unwrap();

        let entries = scan_with_complex_pattern(temp_dir.path());
        assert_eq!(entries.len(), 2); // Should find the test and spec files
    }

    #[test]
    fn test_find_config_files() {
        let temp_dir = TempDir::new().unwrap();

        // Create config files
        File::create(temp_dir.path().join("package.json")).unwrap();
        File::create(temp_dir.path().join("webpack.config.js")).unwrap();
        File::create(temp_dir.path().join(".eslintrc")).unwrap();
        File::create(temp_dir.path().join("main.js")).unwrap();

        let entries = find_config_files(temp_dir.path());
        assert_eq!(entries.len(), 3); // Should find the config files
    }

    #[test]
    fn test_find_barrel_files() {
        let temp_dir = TempDir::new().unwrap();

        // Create subdirectories with barrel files
        fs::create_dir(temp_dir.path().join("module1")).unwrap();
        fs::create_dir(temp_dir.path().join("module2")).unwrap();

        File::create(temp_dir.path().join("module1/index.ts")).unwrap();
        File::create(temp_dir.path().join("module2/index.js")).unwrap();
        File::create(temp_dir.path().join("main.js")).unwrap();

        let entries = find_barrel_files(temp_dir.path());
        assert_eq!(entries.len(), 2); // Should find the index files
    }

    #[test]
    fn test_create_file_dont_panic() {
        // Create a temporary directory structure for testing
        let temp_dir = TempDir::new().unwrap();

        // Create some test files
        let test_dir = temp_dir.path().join("tests");
        fs::create_dir(&test_dir).unwrap();

        File::create(test_dir.join("component_test.js")).unwrap();
        File::create(test_dir.join("utils.test.ts")).unwrap();
        File::create(temp_dir.path().join("main.rs")).unwrap();
    }

    #[test]
    fn test_file_entry_creation() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.js");
        let mut file = File::create(&file_path).unwrap();
        writeln!(file, "console.log('hello');").unwrap();

        let entry = FileEntry::new(&file_path).unwrap();
        assert_eq!(entry.name(), "test.js");
        assert_eq!(entry.extension(), Some("js"));
        assert!(entry.is_file());
        assert!(!entry.is_dir());
    }

    #[test]
    fn test_pattern_matching() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("component_test.js");
        File::create(&test_file).unwrap();

        let entry = FileEntry::new(&test_file).unwrap();

        // Test extension pattern
        let ext_pattern = Pattern::extension("js");
        assert!(ext_pattern.matches(&entry));

        // Test glob pattern
        let glob_pattern = Pattern::glob("*_test.js");
        assert!(glob_pattern.matches(&entry));

        // Test regex pattern
        let regex_pattern = Pattern::regex(r".*_test\.js$");
        assert!(regex_pattern.matches(&entry));
    }

    #[test]
    fn test_scanner_with_patterns() {
        let temp_dir = TempDir::new().unwrap();

        // Create test files
        File::create(temp_dir.path().join("component_test.js")).unwrap();
        File::create(temp_dir.path().join("utils.test.ts")).unwrap();
        File::create(temp_dir.path().join("main.js")).unwrap();
        File::create(temp_dir.path().join("README.md")).unwrap();

        // Test extension scanner
        let scanner = FileScanner::for_extensions(temp_dir.path(), &["js", "ts"]);
        let entries = scanner.scan_entries();
        assert_eq!(entries.len(), 3); // Should find .js and .ts files
    }

    #[test]
    fn test_scanner_with_patterns_and_exclusions() {
        let temp_dir = TempDir::new().unwrap();

        // Create test files
        File::create(temp_dir.path().join("component_test.js")).unwrap();
        File::create(temp_dir.path().join("utils.test.ts")).unwrap();
        File::create(temp_dir.path().join("main.js")).unwrap();
        File::create(temp_dir.path().join("README.md")).unwrap();

        // Test extension scanner with exclusion
        let scanner = FileScanner::for_glob(temp_dir.path(), "*.md");
        let entries = scanner.scan_entries();
        assert_eq!(entries.len(), 1); // Should find .md
    }
}
