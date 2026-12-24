//! Tokenizing and number parsing that reproduce `sscanf` semantics on the
//! normalized lines.
//!
//! `sscanf` with `%d`/`%f`/`%x`/`%s` reads a prefix of the field and ignores
//! trailing garbage; the original loaders ignore the returned match count in
//! most places, so "the token parsed as far as it could" is the behavior to
//! keep. Missing fields that the original left uninitialized are turned
//! into zeros plus a warning by the callers (see PORTING.md).

/// Splits a normalized line into whitespace-separated tokens (`sscanf %s`
/// fields). Input is already normalized, so only spaces can separate.
pub fn tokenize(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&b| b == b' ')
        .filter(|t| !t.is_empty())
        .collect()
}

/// Parses an `sscanf %d`-style integer: an optional sign followed by digits.
/// Values outside `i32` wrap like the two's-complement truncation the
/// original produced in practice.
pub fn parse_i32(token: &[u8]) -> Option<i32> {
    scan_int(token, 10).map(|v| v as i32)
}

/// Parses an `sscanf %x`-style unsigned hex value. The optional `0x`/`0X`
/// prefix is accepted, matching `strtol`-family behavior.
pub fn parse_hex_u32(token: &[u8]) -> Option<u32> {
    let mut end = 0;
    if token.len() >= 2 && token[0] == b'0' && (token[1] | 0x20) == b'x' {
        end += 2;
    }
    let start = end;
    while end < token.len() && token[end].is_ascii_hexdigit() {
        end += 1;
    }
    if end == start {
        return None;
    }
    // Fold the digits ourselves; u64 handles every realistic field, and the
    // final cast keeps the original's truncation for absurd values.
    let mut acc: u64 = 0;
    for &b in &token[start..end] {
        let d = match b {
            b'0'..=b'9' => (b - b'0') as u64,
            _ => (b.to_ascii_lowercase() - b'a' + 10) as u64,
        };
        acc = acc.wrapping_mul(16).wrapping_add(d);
    }
    Some(acc as u32)
}

/// Parses an `sscanf %f`-style float: sign, digits, optional fraction and
/// exponent, or the `inf`/`nan` spellings.
pub fn parse_f32(token: &[u8]) -> Option<f32> {
    let end = scan_float_end(token)?;
    let text = std::str::from_utf8(&token[..end]).ok()?;
    text.parse::<f32>().ok()
}

/// Returns the end offset of a valid `sscanf %f` prefix, or `None`.
fn scan_float_end(token: &[u8]) -> Option<usize> {
    let mut i = 0;
    if matches!(token.first(), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    // inf / infinity / nan (any case), like scanf.
    let rest = &token[i..];
    for word in ["inf", "infinity", "nan"] {
        let word = word.as_bytes();
        if rest.len() >= word.len() && rest[..word.len()].eq_ignore_ascii_case(word) {
            return Some(token.len());
        }
    }
    let int_digits = take_digits(&mut i, token);
    let mut frac_digits = 0;
    if i < token.len() && token[i] == b'.' {
        i += 1;
        frac_digits = take_digits(&mut i, token);
    }
    if int_digits + frac_digits == 0 {
        return None;
    }
    if i < token.len() && (token[i] | 0x20) == b'e' {
        let mut j = i + 1;
        if matches!(token.get(j), Some(b'+') | Some(b'-')) {
            j += 1;
        }
        let exp_digits = take_digits(&mut j, token);
        if exp_digits > 0 {
            i = j;
        }
    }
    Some(i)
}

fn take_digits(i: &mut usize, token: &[u8]) -> usize {
    let start = *i;
    while *i < token.len() && token[*i].is_ascii_digit() {
        *i += 1;
    }
    *i - start
}

/// Parses a signed decimal `i64` prefix (the shared part of `%d`).
fn scan_int(token: &[u8], radix: u32) -> Option<i64> {
    let mut i = 0;
    let negative = matches!(token.first(), Some(b'-'));
    if matches!(token.first(), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let start = i;
    let mut acc: i128 = 0;
    while i < token.len() {
        let d = match (token[i] as char).to_digit(radix) {
            Some(d) => d as i128,
            None => break,
        };
        acc = acc * radix as i128 + d;
        if acc > i64::MAX as i128 + 1 {
            return None;
        }
        i += 1;
    }
    if i == start {
        return None;
    }
    let value = if negative { -acc } else { acc };
    Some(value as i64)
}

/// Finds the `n`th (0-based) double-quoted string in `line`, returning the
/// bytes between the quotes. The original scanned the line manually for
/// quoted 2d-effect light names; an unterminated quote made it run off the
/// end of the buffer. Here a missing quote is simply `None` and the caller
/// skips the record.
pub fn quoted(line: &[u8], n: usize) -> Option<&[u8]> {
    let mut rest = line;
    for i in 0..=n {
        let start = rest.iter().position(|&b| b == b'"')? + 1;
        let rel_end = rest[start..].iter().position(|&b| b == b'"')?;
        let field = &rest[start..start + rel_end];
        if i == n {
            return Some(field);
        }
        rest = &rest[start + rel_end + 1..];
    }
    None
}

/// The remainder of `line` starting at the byte after the `n`th quoted
/// string, i.e. where the original's trailing `sscanf` resumed.
pub fn after_quoted(line: &[u8], n: usize) -> &[u8] {
    let mut rest = line;
    for _ in 0..=n {
        let Some(start) = rest.iter().position(|&b| b == b'"') else {
            return &[];
        };
        let start = start + 1;
        let Some(rel_end) = rest[start..].iter().position(|&b| b == b'"') else {
            return &[];
        };
        let end = start + rel_end;
        rest = &rest[end + 1..];
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenize_splits_on_spaces_only() {
        let toks = tokenize(b" 12  abc 3.5 ");
        assert_eq!(
            toks,
            vec![b"12".as_slice(), b"abc".as_slice(), b"3.5".as_slice()]
        );
    }

    #[test]
    fn parse_i32_prefix_and_sign() {
        assert_eq!(parse_i32(b"123"), Some(123));
        assert_eq!(parse_i32(b"-7abc"), Some(-7));
        assert_eq!(parse_i32(b"+8"), Some(8));
        assert_eq!(parse_i32(b"x"), None);
        assert_eq!(parse_i32(b""), None);
        assert_eq!(
            parse_i32(b"2147483648"),
            Some(-2147483648),
            "wraps like the original"
        );
    }

    #[test]
    fn parse_hex_u32_variants() {
        assert_eq!(parse_hex_u32(b"1A"), Some(26));
        assert_eq!(parse_hex_u32(b"0x1f"), Some(31));
        assert_eq!(parse_hex_u32(b"FF00"), Some(0xFF00));
        assert_eq!(parse_hex_u32(b"zz"), None);
    }

    #[test]
    fn parse_f32_variants() {
        assert_eq!(parse_f32(b"1.5"), Some(1.5));
        assert_eq!(parse_f32(b".5"), Some(0.5));
        assert_eq!(parse_f32(b"1."), Some(1.0));
        assert_eq!(parse_f32(b"-2"), Some(-2.0));
        assert_eq!(parse_f32(b"1e3"), Some(1000.0));
        assert_eq!(parse_f32(b"2.5e-1"), Some(0.25));
        assert_eq!(parse_f32(b"3junk"), Some(3.0), "sscanf reads the prefix");
        assert_eq!(parse_f32(b"inf"), Some(f32::INFINITY));
        assert_eq!(parse_f32(b"-inf"), Some(f32::NEG_INFINITY));
        assert!(parse_f32(b"nan").unwrap().is_nan());
        assert_eq!(parse_f32(b"e5"), None);
        assert_eq!(parse_f32(b"x"), None);
    }

    #[test]
    fn quoted_fields() {
        let line = b"12 3 4 5 6 7 8 9 0 \"corona name\" \"shadow\" 1.0 2.0";
        assert_eq!(quoted(line, 0), Some(b"corona name".as_slice()));
        assert_eq!(quoted(line, 1), Some(b"shadow".as_slice()));
        assert_eq!(quoted(line, 2), None);
        assert!(after_quoted(line, 1).starts_with(b" 1.0 2.0"));
    }

    #[test]
    fn unterminated_quote_is_none() {
        assert_eq!(quoted(b"no quotes", 0), None);
        assert_eq!(quoted(b"\"open ended", 0), None);
    }
}
