//! Error type for the loader, plus the [`FileSource`] abstraction the
//! parsers read files through (a game directory in production, an in-memory
//! map in tests).

use std::fmt;
use std::io;

/// Something went wrong while loading a data file.
///
/// Parse problems inside a file are *not* errors of this type: like the
/// original C++, a line that does not parse is skipped (with a logged
/// warning); only failures that stop the load surface here.
#[derive(Debug)]
pub enum LoadError {
    /// A file listed by the game data could not be opened. This is the
    /// equivalent of the original `OpenDataFileOrHalt` failure, which the
    /// engine turns into a visible error and a halt.
    FileOpen {
        /// Engine-style path that failed, e.g. `DATA\MAPS\back.ipl`.
        path: String,
    },
    /// The file was found but reading it failed.
    Io {
        /// Engine-style path that failed.
        path: String,
        /// Underlying error.
        source: io::Error,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::FileOpen { path } => write!(f, "failed to open {path}"),
            LoadError::Io { path, source } => write!(f, "failed to read {path}: {source}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::FileOpen { .. } => None,
            LoadError::Io { source, .. } => Some(source),
        }
    }
}

/// Where the loaders read game files from.
///
/// Paths are engine-style strings (`DATA\MAPS\littleha.IPL`) rooted at the
/// game directory, resolved case-insensitively like the engine's
/// `fcaseopen`.
pub trait FileSource {
    /// Reads a whole file relative to the game root.
    ///
    /// # Errors
    /// [`LoadError::FileOpen`] if the file is not there, [`LoadError::Io`]
    /// if reading fails.
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, LoadError>;
}

/// Reads engine-style paths out of a byte buffer; used when a parser is
/// handed file contents directly (tests).
impl FileSource for std::collections::BTreeMap<String, Vec<u8>> {
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, LoadError> {
        // Normalized lookup: separators and case-insensitive, like the real
        // game directory.
        let wanted = crate::gamepath::normalize(path);
        for (key, value) in self.iter() {
            if crate::gamepath::normalize(key).eq_ignore_ascii_case(&wanted) {
                return Ok(value.clone());
            }
        }
        Err(LoadError::FileOpen {
            path: path.to_string(),
        })
    }
}
