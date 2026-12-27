use std::io;

use kedo_core::asyncify;

/// Directory-entry metadata returned by `StdFileSystem::read_dir_evt`.
///
/// Paths are converted with `to_string_lossy`, so this type is suitable for the
/// current JavaScript-facing string API but does not preserve non-UTF-8 paths
/// losslessly.
pub struct FsDirEntry {
    /// Parent directory path for the entry.
    pub parent_path: String,
    /// File name without the parent path.
    pub name: String,
    /// Whether the entry metadata reports a directory.
    pub is_dir: bool,
    /// Whether the entry metadata reports a regular file.
    pub is_file: bool,
    /// Whether the entry metadata reports a symbolic link.
    pub is_symlink: bool,
}

/// Filesystem facade used by the KedoJS native filesystem ops.
///
/// The `*_evt` methods perform blocking standard-library filesystem calls on
/// the caller thread. The `*_async_evt` methods clone their path/data inputs
/// and dispatch the blocking work through `kedo_core::asyncify`, returning the
/// original `io::Result` shape to the native callback layer.
pub struct StdFileSystem;

impl StdFileSystem {
    /// Read a UTF-8 text file synchronously.
    ///
    /// # Errors
    ///
    /// Returns the underlying `io::Error` for missing files, permissions,
    /// invalid UTF-8, and other filesystem failures.
    pub fn read_file_evt(path: &str) -> io::Result<String> {
        let contents = std::fs::read_to_string(path)?;
        Ok(contents)
    }

    /// Read a UTF-8 text file on the runtime blocking worker path.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `read_file_evt`.
    pub async fn read_file_async_evt(path: &str) -> io::Result<String> {
        let path = path.to_owned();
        let contents = asyncify(move || Self::read_file_evt(&path)).await?;
        Ok(contents)
    }

    /// Write UTF-8 text to a file synchronously, creating or truncating it.
    ///
    /// # Errors
    ///
    /// Returns the underlying `io::Error` from `std::fs::write`.
    pub fn write_file_evt(path: &str, data: &str) -> io::Result<()> {
        std::fs::write(path, data)?;
        Ok(())
    }

    /// Write UTF-8 text to a file on the runtime blocking worker path.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `write_file_evt`.
    pub async fn write_file_async_evt(path: &str, data: &str) -> io::Result<()> {
        let path = path.to_owned();
        let data = data.to_owned();
        asyncify(move || Self::write_file_evt(&path, &data)).await?;
        Ok(())
    }

    /// Read directory entries synchronously.
    ///
    /// # Errors
    ///
    /// Returns the underlying `io::Error` for directory iteration or metadata
    /// failures.
    pub fn read_dir_evt(path: &str) -> io::Result<Vec<FsDirEntry>> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            let is_dir = metadata.is_dir();
            let is_file = metadata.is_file();
            let is_symlink = metadata.file_type().is_symlink();

            let parent_path = entry
                .path()
                .parent()
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::NotFound, "parent path not found")
                })?
                .to_string_lossy()
                .to_string();
            let name = entry.file_name().to_string_lossy().to_string();

            entries.push(FsDirEntry {
                name,
                parent_path,
                is_dir,
                is_file,
                is_symlink,
            });
        }

        Ok(entries)
    }

    /// Read directory entries on the runtime blocking worker path.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `read_dir_evt`.
    pub async fn read_dir_async_evt(path: &str) -> io::Result<Vec<FsDirEntry>> {
        let path = path.to_owned();
        let entries = asyncify(move || Self::read_dir_evt(&path)).await?;
        Ok(entries)
    }

    /// Remove a file, directory, or symlink synchronously.
    ///
    /// Directories require `recursive` unless they are empty. Symlink removal is
    /// currently supported on Unix through `remove_file`; non-Unix platforms
    /// report an unsupported symlink removal error.
    ///
    /// # Errors
    ///
    /// Returns the underlying `io::Error` for metadata and removal failures.
    pub fn remove_evt(path: &str, recursive: bool) -> io::Result<()> {
        // check type of file
        let metadata = std::fs::metadata(path)?;
        let file_type = metadata.file_type();

        if file_type.is_dir() {
            if recursive {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_dir(path)?;
            }
        } else if metadata.file_type().is_symlink() {
            // support remove of non unix-like system
            #[cfg(not(unix))]
            {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "symlink removal is not supported on this platform",
                ));
            }

            #[cfg(unix)]
            {
                std::fs::remove_file(path)?;
            }
        } else {
            std::fs::remove_file(path)?;
        }

        Ok(())
    }

    /// Remove a path on the runtime blocking worker path.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `remove_evt`.
    pub async fn remove_async_evt(path: &str, recursive: bool) -> io::Result<()> {
        let path = path.to_owned();
        asyncify(move || Self::remove_evt(&path, recursive)).await?;
        Ok(())
    }
}
