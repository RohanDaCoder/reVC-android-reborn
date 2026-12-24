//! Port of `src/core/IniFile.cpp` - the `gta3.ini` reader.
//!
//! The original reads the first two lines of `gta3.ini`, `sscanf("%f")`s
//! the ped and car multipliers out of them, and clamps each to
//! [0.5, 3.0]. A missing file leaves the previous values in place; so
//! does a line that carries no number. The clamp only runs on a line
//! that parsed, exactly like the original.

use crate::error::FileSource;
use crate::lines;
use crate::tokens;

/// Reads the multipliers from `gta3.ini`.
///
/// `current` are the values to keep when the file or a line provides
/// nothing (the engine's persistent statics); the result carries the
/// parsed-and-clamped values.
pub fn load_ini(files: &mut dyn FileSource, current: (f32, f32)) -> (f32, f32) {
    let Ok(bytes) = files.read_file("gta3.ini") else {
        return current;
    };
    let mut values = current;
    for (index, line) in lines::lines(&bytes).take(2).enumerate() {
        // sscanf("%f", &v): the first number on the line, if any. A line
        // without one leaves the value untouched, and empty lines still
        // consume their slot.
        let Some(v) = tokens::tokenize(&line)
            .first()
            .and_then(|t| tokens::parse_f32(t))
        else {
            continue;
        };
        // PedNumberMultiplier = Min(3.0f, Max(0.5f, v)); like the
        // engine's macros, clamp keeps a NaN input as NaN.
        let clamped = v.clamp(0.5, 3.0);
        if index == 0 {
            values.0 = clamped;
        } else {
            values.1 = clamped;
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn files(pairs: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.as_bytes().to_vec()))
            .collect()
    }

    #[test]
    fn reads_and_clamps_both_lines() {
        let mut map = files(&[("gta3.ini", "1.2\n0.8\n")]);
        let got = load_ini(&mut map, (0.6, 0.6));
        assert_eq!(got, (1.2, 0.8));
    }

    #[test]
    fn clamps_to_the_engine_range() {
        let mut map = files(&[("gta3.ini", "9.9\n0.1\n")]);
        let got = load_ini(&mut map, (0.6, 0.6));
        assert_eq!(got, (3.0, 0.5));
    }

    #[test]
    fn missing_file_keeps_the_current_values() {
        let mut map = files(&[]);
        let got = load_ini(&mut map, (0.6, 1.4));
        assert_eq!(got, (0.6, 1.4));
    }

    #[test]
    fn unparsable_or_empty_lines_keep_the_previous_value() {
        let mut map = files(&[("gta3.ini", "not a number\n1.5\n")]);
        let got = load_ini(&mut map, (0.6, 0.6));
        assert_eq!(got, (0.6, 1.5));

        let mut map = files(&[("gta3.ini", "\n1.5\n")]);
        let got = load_ini(&mut map, (0.6, 0.6));
        assert_eq!(got, (0.6, 1.5), "an empty first line consumes its slot");
    }

    #[test]
    fn only_the_first_two_lines_count() {
        let mut map = files(&[("gta3.ini", "1.0\n2.0\n3.0\n")]);
        let got = load_ini(&mut map, (0.6, 0.6));
        assert_eq!(got, (1.0, 2.0));
    }
}
