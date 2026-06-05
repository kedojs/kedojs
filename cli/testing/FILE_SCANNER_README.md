# Enhanced File Scanner

The Enhanced File Scanner is a high-performance, flexible file scanning library that provides advanced pattern matching, content analysis, and filtering capabilities for the KedoJS project.

## Features

### 🔍 **Advanced Pattern Matching**
- **Extension matching**: Match files by extension (e.g., `.js`, `.ts`, `.rs`)
- **Glob patterns**: Use wildcards like `*_test.js`, `**/*.rs`, `*.config.*`
- **Regex patterns**: Full regex support for complex filename matching
- **Exact name matching**: Match specific filenames exactly
- **Composite patterns**: Combine patterns with AND/OR logic

### 📁 **FileEntry Structure**
- Rich metadata including size, modification time, and file type
- Lazy content loading for memory efficiency
- Built-in glob and regex matching methods
- Line-by-line content access

### ⚡ **Performance Optimizations**
- Parallel processing for large file sets (configurable)
- Depth-limited scanning to avoid deep recursion
- Memory-efficient content loading (on-demand)
- Configurable file size filtering

### 🎯 **Specialized Scanners**
- Pre-built scanners for common use cases (test files, config files, etc.)
- Convenience methods for JavaScript/TypeScript projects
- Source file detection with test exclusion

## Quick Start

### Basic Usage

```rust
use crate::testing::scanner::{FileScanner, Pattern, ScanConfig};

// Scan for JavaScript test files
let scanner = FileScanner::for_js_tests("./tests");
let test_files = scanner.scan_entries();

// Scan for specific extensions
let scanner = FileScanner::for_extensions("./src", &["rs", "js", "ts"]);
let source_files = scanner.scan_entries();

// Custom glob pattern
let scanner = FileScanner::for_glob("./", "*.config.*");
let config_files = scanner.scan_entries();
```

### Advanced Pattern Matching

```rust
// Complex pattern: TypeScript files that are NOT test files
let pattern = Pattern::all(vec![
    Pattern::extension("ts"),
    Pattern::any(vec![
        Pattern::regex(r"^(?!.*\.test\.).*$"), // Not containing .test.
        Pattern::regex(r"^(?!.*_test\.).*$"),  // Not containing _test.
        Pattern::regex(r"^(?!.*\.spec\.).*$"), // Not containing .spec.
    ]),
]);

let config = ScanConfig::new("./src")
    .with_pattern(pattern)
    .with_max_depth(5)
    .with_parallel(true);

let scanner = FileScanner::new(config);
let ts_source_files = scanner.scan_entries();
```

### Working with File Content

```rust
let scanner = FileScanner::for_extensions("./src", &["js", "ts"]);
let mut files = scanner.scan_entries();

for file in &mut files {
    println!("File: {}", file.path().display());
    println!("Size: {} bytes", file.size());
    
    // Access file content (loaded lazily)
    match file.content() {
        Ok(content) => {
            let lines = content.lines().count();
            println!("Lines: {}", lines);
        }
        Err(e) => println!("Error reading: {}", e),
    }
    
    // Check patterns
    if file.matches_glob("*_test.*") {
        println!("This is a test file!");
    }
}
```

## API Reference

### FileEntry

The `FileEntry` struct represents a file with metadata and content access:

```rust
impl FileEntry {
    // Metadata access
    pub fn path(&self) -> &Path;
    pub fn name(&self) -> &str;
    pub fn extension(&self) -> Option<&str>;
    pub fn size(&self) -> u64;
    pub fn modified(&self) -> u64;
    pub fn is_dir(&self) -> bool;
    pub fn is_file(&self) -> bool;
    
    // Content access (mutable for lazy loading)
    pub fn content(&mut self) -> io::Result<&str>;
    pub fn lines(&mut self) -> io::Result<Vec<&str>>;
    
    // Pattern matching
    pub fn matches_glob(&self, pattern: &str) -> bool;
    pub fn matches_path_glob(&self, pattern: &str) -> bool;
}
```

### Pattern Types

The `Pattern` enum supports various matching strategies:

```rust
pub enum Pattern {
    Extension(String),     // Match by file extension
    Glob(String),         // Match by glob pattern
    Regex(String),        // Match by regex pattern
    ExactName(String),    // Match exact filename
    Any(Vec<Pattern>),    // Match any of the patterns (OR)
    All(Vec<Pattern>),    // Match all patterns (AND)
}
```

#### Pattern Creation Methods

```rust
impl Pattern {
    pub fn extension(ext: &str) -> Self;
    pub fn glob(pattern: &str) -> Self;
    pub fn regex(pattern: &str) -> Self;
    pub fn exact_name(name: &str) -> Self;
    pub fn any(patterns: Vec<Pattern>) -> Self;
    pub fn all(patterns: Vec<Pattern>) -> Self;
    pub fn matches(&self, entry: &FileEntry) -> bool;
}
```

### ScanConfig

Configure the scanning behavior:

```rust
impl ScanConfig {
    pub fn new<P: AsRef<Path>>(root_path: P) -> Self;
    
    // Pattern configuration
    pub fn with_pattern(self, pattern: Pattern) -> Self;
    pub fn with_extension(self, ext: &str) -> Self;
    pub fn with_glob(self, pattern: &str) -> Self;
    pub fn with_regex(self, pattern: &str) -> Self;
    pub fn with_exact_name(self, name: &str) -> Self;
    
    // Scanning behavior
    pub fn with_max_depth(self, depth: usize) -> Self;
    pub fn with_follow_links(self, follow: bool) -> Self;
    pub fn with_parallel(self, parallel: bool) -> Self;
    pub fn with_include_directories(self, include: bool) -> Self;
    
    // File filtering
    pub fn with_size_range(self, min: Option<u64>, max: Option<u64>) -> Self;
}
```

### FileScanner

The main scanner implementation:

```rust
impl FileScanner {
    pub fn new(config: ScanConfig) -> Self;
    pub fn scan_entries(&self) -> Vec<FileEntry>;
    
    // Convenience constructors
    pub fn for_js_tests<P: AsRef<Path>>(root_path: P) -> Self;
    pub fn for_extensions<P: AsRef<Path>>(root_path: P, extensions: &[&str]) -> Self;
    pub fn for_regex<P: AsRef<Path>>(root_path: P, regex_pattern: &str) -> Self;
    pub fn for_glob<P: AsRef<Path>>(root_path: P, glob_pattern: &str) -> Self;
}
```

## Common Patterns

### Test File Scanning

```rust
// Find all JavaScript test files
let scanner = FileScanner::for_js_tests("./tests");
let test_files = scanner.scan_entries();

// Custom test pattern
let pattern = Pattern::any(vec![
    Pattern::glob("*_test.js"),
    Pattern::glob("*.test.js"),
    Pattern::glob("*_spec.js"),
    Pattern::glob("*.spec.js"),
]);
```

### Configuration File Detection

```rust
let config_pattern = Pattern::any(vec![
    Pattern::exact_name("package.json"),
    Pattern::exact_name("Cargo.toml"),
    Pattern::exact_name("tsconfig.json"),
    Pattern::glob("*.config.js"),
    Pattern::glob("*.config.ts"),
    Pattern::glob(".*rc"),
]);

let scanner = FileScanner::new(
    ScanConfig::new("./")
        .with_pattern(config_pattern)
        .with_max_depth(3)
);
```

### Source File Analysis

```rust
// Find source files excluding tests
let source_pattern = Pattern::all(vec![
    Pattern::any(vec![
        Pattern::extension("js"),
        Pattern::extension("ts"),
        Pattern::extension("rs"),
    ]),
    Pattern::regex(r"^(?!.*test).*$"), // Exclude files with 'test' in name
]);
```

### Large File Detection

```rust
let config = ScanConfig::new("./")
    .with_size_range(Some(1024 * 1024), None) // Files > 1MB
    .with_parallel(true);

let scanner = FileScanner::new(config);
let large_files = scanner.scan_entries();
```

## Performance Considerations

### Parallel Processing
- Automatically enabled for file sets larger than 100 files
- Can be explicitly controlled via `with_parallel()`
- Best for large codebases with many files

### Memory Efficiency
- File content is loaded lazily (only when accessed)
- Use `scan_entries()` instead of loading all content upfront
- Consider filtering by size to avoid loading huge files

### Depth Limiting
- Use `with_max_depth()` to limit directory traversal
- Prevents excessive recursion in deep directory structures
- Improves performance for focused scans

## Examples

### Finding All Test Files in a Project

```rust
fn find_all_tests(project_root: &Path) -> Vec<FileEntry> {
    let pattern = Pattern::any(vec![
        // JavaScript/TypeScript tests
        Pattern::glob("*_test.js"),
        Pattern::glob("*.test.js"),
        Pattern::glob("*_test.ts"),
        Pattern::glob("*.test.ts"),
        Pattern::glob("*.spec.js"),
        Pattern::glob("*.spec.ts"),
        
        // Rust tests
        Pattern::regex(r".*test.*\.rs$"),
    ]);
    
    let config = ScanConfig::new(project_root)
        .with_pattern(pattern)
        .with_max_depth(8)
        .with_parallel(true);
    
    FileScanner::new(config).scan_entries()
}
```

### Content Analysis

```rust
fn analyze_source_files(project_root: &Path) {
    let scanner = FileScanner::for_extensions(project_root, &["js", "ts", "rs"]);
    let mut files = scanner.scan_entries();
    
    let mut total_lines = 0;
    let mut total_chars = 0;
    
    for file in &mut files {
        if let Ok(content) = file.content() {
            total_lines += content.lines().count();
            total_chars += content.len();
        }
    }
    
    println!("Total files: {}", files.len());
    println!("Total lines: {}", total_lines);
    println!("Total characters: {}", total_chars);
}
```

### Recently Modified Files

```rust
fn find_recently_modified(project_root: &Path, days: u64) -> Vec<FileEntry> {
    use std::time::{SystemTime, UNIX_EPOCH};
    
    let cutoff = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() - (days * 24 * 60 * 60);
    
    let scanner = FileScanner::new(ScanConfig::new(project_root));
    let files = scanner.scan_entries();
    
    files
        .into_iter()
        .filter(|file| file.modified() > cutoff)
        .collect()
}
```

## Integration with KedoJS

The file scanner is specifically designed for the KedoJS project and integrates with:

- **CLI testing framework**: Automatically discover test files
- **Bundler**: Find source files and dependencies
- **Development tools**: Locate configuration files
- **Performance monitoring**: Analyze codebase metrics

### Usage in CLI Commands

```rust
// In a CLI command implementation
let test_scanner = FileScanner::for_js_tests("./tests");
let test_files = test_scanner.scan_entries();

for test_file in test_files {
    // Run each test file
    run_test(test_file.path())?;
}
```

## Error Handling

The scanner gracefully handles various error conditions:

- **Permission denied**: Skips files that can't be accessed
- **Invalid paths**: Continues scanning other files
- **Large files**: Content loading is optional and can fail safely
- **Broken symlinks**: Can be configured to follow or ignore

```rust
// Safe file processing
for mut file in scanner.scan_entries() {
    match file.content() {
        Ok(content) => {
            // Process content
            process_file_content(content);
        }
        Err(e) => {
            eprintln!("Warning: Could not read {}: {}", file.path().display(), e);
            // Continue with other files
        }
    }
}
```

## Testing

The scanner includes comprehensive tests covering:

- Pattern matching accuracy
- Performance characteristics
- Error handling
- Content loading
- Integration scenarios

Run tests with:

```bash
cd cli && cargo test testing::scanner
```

## Dependencies

- `walkdir`: For directory traversal
- `rayon`: For parallel processing
- `regex`: For regex pattern matching
- `glob`: For glob pattern matching
- `tempfile`: For testing (dev dependency)

## Future Enhancements

Potential improvements and extensions:

- **Gitignore support**: Respect `.gitignore` patterns
- **Watch mode**: Monitor file system changes
- **Caching**: Cache file metadata for repeated scans
- **Filtering predicates**: Custom filter functions
- **Streaming results**: Process files as they're found
- **Plugin system**: Extensible pattern matching

## Contributing

When extending the file scanner:

1. Add comprehensive tests for new features
2. Update this documentation
3. Consider performance implications
4. Maintain backward compatibility with existing APIs
5. Follow the KedoJS coding conventions

---

For more examples and advanced usage, see the `scanner_examples.rs` and `scanner_demo.rs` files in this directory.