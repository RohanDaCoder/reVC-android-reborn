//! Port of the `CFileMgr::ReadLine` + `CFileLoader::LoadLine` pipeline.
//!
//! The original reads with `myfgets` (a CRLF-translating, 256-byte-capped
//! `fgets` clone) and then `LoadLine` rewrites every control byte and comma
//! to a space and skips leading spaces:
//!
//! ```cpp
//! for(i = 0; ms_line[i] != '\0'; i++)
//!         if(ms_line[i] < ' ' || ms_line[i] == ',')
//!                 ms_line[i] = ' ';
//! for(line = ms_line; *line <= ' ' && *line != '\0'; line++);
//! ```
//!
//! [`lines`] reproduces exactly that byte stream, including the two quirks
//! the engine's files rely on: a `\r\n` pair collapses to one newline, and a
//! line longer than 255 bytes is split into two lines instead of being
//! truncated.

/// Maximum characters per line, matching `CFileLoader::LoadLine`'s
/// `ms_line[256]` (255 characters plus the NUL that `myfgets` writes).
pub const MAX_LINE: usize = 255;

/// Normalizes one byte the way `LoadLine` does: control bytes and commas
/// become spaces.
fn normalize_byte(b: u8) -> u8 {
    if b < b' ' || b == b',' {
        b' '
    } else {
        b
    }
}

/// Iterates the normalized lines of a file's bytes.
///
/// Each item is the exact string `CFileLoader::LoadLine` would have returned
/// (leading spaces trimmed, control bytes and commas turned into spaces,
/// CRLF collapsed, lines split at 255 bytes).
pub struct LineIter<'a> {
    bytes: &'a [u8],
    pos: usize,
    done: bool,
}

/// Creates an iterator over the `LoadLine`-normalized lines of `bytes`.
pub fn lines(bytes: &[u8]) -> LineIter<'_> {
    LineIter {
        bytes,
        pos: 0,
        done: false,
    }
}

impl<'a> Iterator for LineIter<'a> {
    type Item = Vec<u8>;

    fn next(&mut self) -> Option<Vec<u8>> {
        if self.done {
            return None;
        }
        // Accumulate one line the way myfgets does: at most MAX_LINE
        // normalized bytes, stopping at a newline.
        let mut line: Vec<u8> = Vec::new();
        loop {
            if self.pos >= self.bytes.len() {
                self.done = true;
                // myfgets returns nil on EOF with nothing read.
                return if line.is_empty() { None } else { Some(line) };
            }
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'\n' {
                // LoadLine turns the newline itself into a trailing space.
                line.push(b' ');
                return Some(trim_start(&line));
            }
            if b == b'\r' && self.pos < self.bytes.len() && self.bytes[self.pos] == b'\n' {
                // Text-mode myfgetc collapses CRLF to a single newline.
                self.pos += 1;
                line.push(b' ');
                return Some(trim_start(&line));
            }
            line.push(normalize_byte(b));
            if line.len() == MAX_LINE {
                // myfgets's buffer is full: the remainder becomes the next
                // line. The split reproduces the engine's behavior on
                // over-long lines rather than truncating.
                return Some(trim_start(&line));
            }
        }
    }
}

/// `LoadLine`'s final step: skip leading spaces (everything <= ' ' is a
/// space after normalization).
fn trim_start(line: &[u8]) -> Vec<u8> {
    let mut start = 0;
    while start < line.len() && line[start] <= b' ' {
        start += 1;
    }
    line[start..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(bytes: &[u8]) -> Vec<Vec<u8>> {
        lines(bytes).collect()
    }

    #[test]
    fn plain_lines() {
        assert_eq!(all(b"one\ntwo\n"), vec![b"one ".to_vec(), b"two ".to_vec()]);
    }

    #[test]
    fn last_line_without_newline_is_emitted() {
        assert_eq!(all(b"abc"), vec![b"abc".to_vec()]);
        assert_eq!(all(b"abc\n"), vec![b"abc ".to_vec()]);
    }

    #[test]
    fn empty_input_yields_nothing() {
        assert!(all(b"").is_empty());
        // A lone newline yields one empty line, exactly like the C++ pair
        // of ReadLine returning a buffer and LoadLine returning "".
        assert_eq!(all(b"\n"), vec![Vec::<u8>::new()]);
    }

    #[test]
    fn crlf_collapses() {
        assert_eq!(all(b"a\r\nb\r\n"), vec![b"a ".to_vec(), b"b ".to_vec()]);
    }

    #[test]
    fn lone_cr_becomes_space() {
        assert_eq!(all(b"a\rb\n"), vec![b"a b ".to_vec()]);
    }

    #[test]
    fn control_bytes_and_commas_become_spaces() {
        assert_eq!(all(b"1,2\t3\x004\n"), vec![b"1 2 3 4 ".to_vec()]);
    }

    #[test]
    fn leading_spaces_are_trimmed() {
        assert_eq!(all(b"   abc\n"), vec![b"abc ".to_vec()]);
        assert_eq!(all(b" , ,x\n"), vec![b"x ".to_vec()]);
        // Whitespace-only lines come out empty, like LoadLine's result.
        assert_eq!(all(b"   \n"), vec![Vec::<u8>::new()]);
    }

    #[test]
    fn overlong_lines_split_at_255_bytes() {
        let mut bytes = vec![b'x'; 600];
        bytes.push(b'\n');
        let got = all(&bytes);
        assert_eq!(got.len(), 3);
        assert!(got[0].len() == MAX_LINE);
        assert!(got[1].len() == MAX_LINE);
        assert_eq!(got[2].len(), 600 - 2 * MAX_LINE + 1); // rest plus newline space
    }
}
