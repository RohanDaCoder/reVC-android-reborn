//! Port of `CFileLoader::LoadLevel` (gta_vc.dat / default.dat parsing).
//!
//! The original dispatches on fixed-prefix `strncmp` and then slices the
//! line at a fixed offset (`line + 10`, `line + 11`, ...). This port matches
//! on whole keyword tokens and takes the remainder of the line after the
//! keyword (and the unused slot number for `COLFILE`), which behaves
//! identically on well-formed files and does something sensible instead of
//! misaligned on files with doubled spaces (see PORTING.md).

use crate::error::{FileSource, LoadError};
use crate::lines;
use crate::records::LoaderSink;
use crate::{ide, ipl};

/// Loads a `.dat` level file and everything it references, driving `sink`.
///
/// This is the whole "files needed when New Game boots" pipeline: texture
/// dictionaries, collision, model files, IDEs and IPLs (the latter lazily
/// triggering `first_ipl`, the streaming/collision setup the original does
/// before the first scene).
pub fn load_level(
    files: &mut dyn FileSource,
    dat_path: &str,
    sink: &mut dyn LoaderSink,
) -> Result<(), LoadError> {
    sink.log(
        crate::records::LogLevel::Debug,
        &format!("Loading level {dat_path}"),
    );
    let bytes = files.read_file(dat_path)?;
    let mut objects_loaded = false;
    for line in lines::lines(&bytes) {
        // Lines arrive left-trimmed, like CFileLoader::LoadLine's result.
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        let tokens = crate::tokens::tokenize(&line);
        let Some(keyword) = tokens.first().copied() else {
            continue;
        };
        if keyword == b"EXIT" {
            break;
        }
        // Value = rest of the line after the keyword (and after the unused
        // COLFILE slot), preserving any spaces inside the path.
        let skip = if keyword == b"COLFILE" { 2 } else { 1 };
        let Some(value) = rest_after_tokens(&line, skip) else {
            continue;
        };
        if keyword == b"IMAGEPATH" {
            sink.image_path(value);
        } else if keyword == b"TEXDICTION" {
            sink.loading_file(value);
            sink.texdict(value);
        } else if keyword == b"COLFILE" {
            sink.loading_file(value);
            sink.colfile(value);
        } else if keyword == b"MODELFILE" {
            sink.loading_file(value);
            sink.modelfile(value);
        } else if keyword == b"HIERFILE" {
            sink.loading_file(value);
            sink.hierfile(value);
        } else if keyword == b"IDE" {
            sink.loading_file(value);
            ide::load_object_types(files, value, sink)?;
        } else if keyword == b"IPL" {
            if !objects_loaded {
                sink.first_ipl();
                objects_loaded = true;
            }
            sink.loading_file(value);
            ipl::load_scene(files, value, sink)?;
        } else if keyword == b"SPLASH" {
            sink.splash();
        } else if keyword == b"CDIMAGE" {
            sink.cdimage(value);
        } else {
            // The original silently ignored unknown lines; keep that.
        }
    }
    Ok(())
}

/// The line with its first `n` tokens removed. `None` when there are not
/// that many tokens (the original sliced at a fixed offset; on the
/// well-formed files this is the same position).
///
/// The value is trimmed of the trailing space the newline normalization
/// leaves behind — the original's `casepath` did the equivalent trim
/// ("linux doesn't handle filenames with spaces at the end nicely").
fn rest_after_tokens(line: &[u8], n: usize) -> Option<&[u8]> {
    let mut pos = 0;
    for _ in 0..n {
        while pos < line.len() && line[pos] == b' ' {
            pos += 1;
        }
        if pos == line.len() {
            return None;
        }
        while pos < line.len() && line[pos] != b' ' {
            pos += 1;
        }
    }
    while pos < line.len() && line[pos] == b' ' {
        pos += 1;
    }
    let mut end = line.len();
    while end > pos && line[end - 1] == b' ' {
        end -= 1;
    }
    Some(&line[pos..end])
}
