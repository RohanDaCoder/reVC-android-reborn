//! Game-root-relative, case-insensitive path resolution.
//!
//! The engine opens data files through `CFileMgr`/`fcaseopen`, which on
//! Android resolves every path component against the game directory with
//! ASCII case-insensitive matching (`casepath` in `src/skel/crossplatform.cpp`).
//! Game data copied from a Windows DVD frequently has paths differing only
//! in case (`data\maps\back.IPL` vs `BACK.IPL`), so the port has to keep
//! that behavior. [`GameRoot`] reproduces it without the process-wide
//! working directory: every engine-style path is resolved against the root
//! that `CFileMgr::GetRootDirName()` reports.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{FileSource, LoadError};

/// The game directory all data-file paths resolve against.
#[derive(Debug, Clone)]
pub struct GameRoot {
    root: PathBuf,
}

impl GameRoot {
    /// Creates a root from the engine's `STORAGE_ROOT` value (the trailing
    /// slash `CFileMgr::Initialise` appends is fine).
    pub fn new(root: impl AsRef<Path>) -> Self {
        let mut root = root.as_ref().to_path_buf();
        while root.ends_with("/") && root.parent().is_some() {
            root.pop();
        }
        GameRoot { root }
    }

    /// The engine root as an absolute-ish path, for diagnostics.
    pub fn as_path(&self) -> &Path {
        &self.root
    }

    /// Resolves an engine-style path (`DATA\MAPS\back.IPL`) to the real,
    /// case-corrected filesystem path. Components that cannot be matched
    /// are passed through unchanged, exactly like `casepath`, so a missing
    /// file surfaces as an open error rather than a resolution error.
    pub fn resolve(&self, path: &str) -> PathBuf {
        let mut current = self.root.clone();
        for component in components(path) {
            if component == "." || component.is_empty() {
                continue;
            }
            current = match find_entry(&current, &component) {
                Some(found) => current.join(found),
                None => current.join(component),
            };
        }
        current
    }

    /// Reads a whole file; `read_file` with the error type the loaders use.
    pub fn read(&self, path: &str) -> Result<Vec<u8>, LoadError> {
        let real = self.resolve(path);
        match fs::read(&real) {
            Ok(bytes) => Ok(bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(LoadError::FileOpen {
                path: path.to_string(),
            }),
            Err(source) => Err(LoadError::Io {
                path: path.to_string(),
                source,
            }),
        }
    }
}

impl FileSource for GameRoot {
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>, LoadError> {
        GameRoot::read(self, path)
    }
}

/// Splits an engine-style path into components on both separators.
pub fn components(path: &str) -> impl Iterator<Item = String> {
    path.split(['\\', '/'])
        .filter(|c| !c.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>()
        .into_iter()
}

/// Normalizes an engine-style path for case-insensitive comparisons:
/// backslashes become forward slashes.
pub fn normalize(path: &str) -> String {
    path.replace('\\', "/")
}

/// Finds `name` inside `dir`, preferring the exact spelling and falling
/// back to an ASCII case-insensitive match (`casepath` behavior).
fn find_entry(dir: &Path, name: &str) -> Option<String> {
    let direct = dir.join(name);
    if direct.exists() {
        return Some(name.to_string());
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        if file_name.eq_ignore_ascii_case(name) {
            return Some(file_name.into_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, rel: &str, bytes: &[u8]) {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().expect("rel has a parent")).expect("mkdir");
        std::fs::write(path, bytes).expect("write");
    }

    #[test]
    fn resolves_exact_and_mixed_case() {
        let tmp = std::env::temp_dir().join("revc-loader-gamepath-1");
        std::fs::remove_dir_all(&tmp).ok();
        write(&tmp, "DATA/MAPS/back.IPL", b"inst\nend");
        let root = GameRoot::new(&tmp);
        assert!(root.read("DATA\\MAPS\\back.IPL").is_ok());
        assert!(
            root.read("data\\maps\\BACK.ipl").is_ok(),
            "case-insensitive"
        );
        assert!(root.read("DATA/MAPS/BACK.IPL").is_ok());
        assert!(root.read("DATA\\MAPS\\nope.IPL").is_err());
        assert_eq!(
            root.read("DATA\\MAPS\\nope.IPL").unwrap_err().to_string(),
            "failed to open DATA\\MAPS\\nope.IPL"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn case_corrects_directory_names() {
        let tmp = std::env::temp_dir().join("revc-loader-gamepath-2");
        std::fs::remove_dir_all(&tmp).ok();
        write(&tmp, "Data/Maps/littleha.IDE", b"objs\nend");
        let root = GameRoot::new(&tmp);
        assert!(root.read("DATA\\MAPS\\littleha.ide").is_ok());
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn leading_and_trailing_separators_and_dots() {
        let tmp = std::env::temp_dir().join("revc-loader-gamepath-3");
        std::fs::remove_dir_all(&tmp).ok();
        write(&tmp, "DATA/gta_vc.dat", b"IDE data\\x.ide");
        let root = GameRoot::new(&tmp);
        assert!(root.read("\\DATA\\gta_vc.dat").is_ok());
        assert!(root.read("./DATA/gta_vc.dat").is_ok());
        std::fs::remove_dir_all(&tmp).ok();
    }
}
