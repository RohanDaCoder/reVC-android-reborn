//! Rust port of reVC's data-file loading layer.
//!
//! This crate reimplements the text-file half of `CFileMgr` / `CFileLoader`
//! (see `src/core/FileMgr.cpp`, `src/core/FileLoader.cpp` in the engine):
//!
//! * `gamepath` — game-root-relative, case-insensitive path resolution
//!   (the Android `fcaseopen`/`casepath` behavior),
//! * `lines` — the `CFileMgr::ReadLine` + `CFileLoader::LoadLine` semantics,
//! * `datfile` — `CFileLoader::LoadLevel` (gta_vc.dat / default.dat),
//! * `ide` — `CFileLoader::LoadObjectTypes` (IDE files),
//! * `ipl` — `CFileLoader::LoadScene` (IPL files, e.g. `back.ipl`),
//! * `inifile` — `CIniFile::LoadIniFile`'s parse half (`gta3.ini`),
//! * `ffi` — the C ABI the engine links against.
//!
//! The parsers produce typed records and hand them to a [`records::LoaderSink`];
//! engine-side work (model infos, entities, zones) stays in C++ behind that
//! sink. The port keeps the original's observable behavior, including its
//! quirks; deviations are listed in `rust/PORTING.md`.

pub mod datfile;
pub mod error;
pub mod ffi;
pub mod gamepath;
pub mod ide;
pub mod inifile;
pub mod ipl;
pub mod lines;
pub mod records;
pub mod tokens;

pub use datfile::load_level;
pub use error::{FileSource, LoadError};
pub use gamepath::GameRoot;
