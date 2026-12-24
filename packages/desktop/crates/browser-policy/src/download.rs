//! Download filename sanitization and bidi-control stripping.

/// Maximum character count for a sanitized download filename (preserving the trailing extension).
pub const MAX_DOWNLOAD_NAME_CHARS: usize = 120;

/// Returns `true` for Unicode bidirectional formatting controls and BOM/ZWNBSP that can spoof
/// filenames (for example `invoice_\u{202E}fdp.exe`).
pub fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// Sanitizes an untrusted download filename (`suggested_name`) for safe UI display and cross-OS
/// filesystem storage:
/// - Bounds input scanning before allocating,
/// - Strips Unicode bidi overrides/isolates/marks (`U+202A..=U+202E`, `U+2066..=U+2069`,
///   `U+200E`, `U+200F`, `U+061C`, `U+FEFF`),
/// - Replaces filesystem-unsafe characters (`< > : " / \ | ? *`) and control characters with `_`,
/// - Drops leading spaces and trailing dots/spaces,
/// - Preserves at most the trailing `MAX_DOWNLOAD_NAME_CHARS` (120) characters (keeping the real
///   extension intact),
/// - Replaces empty, `"."`, or `".."` with `"file"`,
/// - Prefixes `_` onto Windows reserved device names (`CON`, `NUL.txt`, `COM1`, `COM¹`, etc.).
pub fn sanitize_download_name(raw: &str) -> String {
    // Bound work on hostile multi-megabyte `Content-Disposition` filenames while keeping the tail
    // (where the extension lives).
    let bounded = tail_bytes(raw, 4096);
    let mut cleaned = String::with_capacity(bounded.len());
    if bounded.is_ascii() {
        for b in bounded.bytes() {
            let out_b = if matches!(b, b'<' | b'>' | b':' | b'"' | b'/' | b'\\' | b'|' | b'?' | b'*')
                || b.is_ascii_control()
            {
                b'_'
            } else {
                b
            };
            cleaned.push(char::from(out_b));
        }
    } else {
        for c in bounded.chars() {
            if is_bidi_control(c) {
                continue;
            }
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                cleaned.push('_');
            } else {
                cleaned.push(c);
            }
        }
    }
    let trimmed = cleaned.trim_start_matches(' ').trim_end_matches(['.', ' ']);
    let tail = tail_chars(trimmed, MAX_DOWNLOAD_NAME_CHARS)
        .trim_start_matches(' ')
        .trim_end_matches(['.', ' ']);
    if tail.is_empty() || tail == "." || tail == ".." {
        return "file".to_owned();
    }
    let stem = tail.split('.').next().unwrap_or_default().trim_end();
    if crate::is_windows_device_name(stem) {
        let mut out = String::with_capacity(tail.len() + 1);
        out.push('_');
        let at_limit = if tail.is_ascii() {
            tail.len() >= MAX_DOWNLOAD_NAME_CHARS
        } else {
            tail.chars().nth(MAX_DOWNLOAD_NAME_CHARS - 1).is_some()
        };
        if at_limit {
            // Drop the first character after prefixing `_` (e.g. `CON...exe` -> `_ON...exe`)
            // so the trailing extension is never truncated.
            if let Some(first) = tail.chars().next() {
                out.push_str(&tail[first.len_utf8()..]);
            }
        } else {
            out.push_str(tail);
        }
        let keep = out.trim_end_matches(['.', ' ']).len();
        out.truncate(keep);
        return out;
    }
    if tail.len() == cleaned.len() {
        cleaned
    } else {
        tail.to_owned()
    }
}

fn tail_chars(s: &str, max_chars: usize) -> &str {
    if max_chars == 0 {
        return "";
    }
    if s.is_ascii() {
        return &s[s.len().saturating_sub(max_chars)..];
    }
    match s.char_indices().rev().nth(max_chars - 1) {
        Some((idx, _)) => &s[idx..],
        None => s,
    }
}

fn tail_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut start = s.len() - max_bytes;
    while start < s.len() && !s.is_char_boundary(start) {
        start += 1;
    }
    &s[start..]
}
