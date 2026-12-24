//! Shared `oc-preview://`, `workspace://`, and `artifact://` scheme recognition and
//! `artifact://` address/link parsing.

use crate::{contains_escaped_sep_or_nul, percent_decode, valid_windows_segment};

/// Display-only scheme for artifact previews (`artifact://<art_id>/<path>`).
const ARTIFACT_SCHEME: &str = "artifact";

const ARTIFACT_ROUTE: &str = "/api/experimental/artifacts/";

pub fn is_preview_scheme(input: &str) -> bool {
    let t = input.trim();
    t.len() >= 11 && t.as_bytes()[..11].eq_ignore_ascii_case(b"oc-preview:")
}

pub fn is_workspace_scheme(input: &str) -> bool {
    let t = input.trim();
    t.len() >= 10 && t.as_bytes()[..10].eq_ignore_ascii_case(b"workspace:")
}

pub fn is_artifact_scheme(input: &str) -> bool {
    let t = input.trim();
    t.len() >= 9 && t.as_bytes()[..9].eq_ignore_ascii_case(b"artifact:")
}

const UPPER_HEX: &[u8; 16] = b"0123456789ABCDEF";

#[inline]
fn push_encoded_segment(out: &mut String, seg: &str) {
    for b in seg.bytes() {
        if b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')')
        {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(UPPER_HEX[(b >> 4) as usize] as char);
            out.push(UPPER_HEX[(b & 0x0f) as usize] as char);
        }
    }
}

#[inline]
fn push_encoded_rel_path(out: &mut String, path: &str) {
    for (i, seg) in path.split('/').enumerate() {
        if i > 0 {
            out.push('/');
        }
        push_encoded_segment(out, seg);
    }
}

/// Encodes each path segment for URLs while preserving `/` separators.
fn encode_rel_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    push_encoded_rel_path(&mut out, path);
    out
}

/// Validates a portable workspace-relative path, rejecting drive letters, empty/dot segments,
/// backslashes, control characters, and (when `windows_rules` is true) Windows colons, trailing
/// dots/spaces, and DOS device names including superscript `COM¹..³`/`LPT¹..³`.
fn preview_path_valid(path: &str, windows_rules: bool) -> bool {
    if path.is_empty() {
        return false;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    path.split('/').all(|part| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && !part.chars().any(|c| c == '\\' || c.is_control())
            && (!windows_rules || valid_windows_segment(part))
    })
}

/// Parses an unnormalized `prefix`-based address `BEFORE` URL normalization so alternate
/// authorities, dot segments, trailing slashes, and encoded separators (`%2f`, `%5c`, `%00`) are
/// rejected.
fn parse_prefixed_path(address: &str, prefix: &str, windows_rules: bool) -> Option<String> {
    if address.len() < prefix.len() || !address.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes()) {
        return None;
    }
    let rest = &address[prefix.len()..];
    let encoded = rest.split(['?', '#']).next().unwrap_or(rest);
    if encoded.is_empty() || encoded.starts_with('/') || encoded.ends_with('/') || encoded.contains('\\') {
        return None;
    }
    if contains_escaped_sep_or_nul(encoded) {
        return None;
    }
    let decoded = percent_decode(encoded)?;
    preview_path_valid(&decoded, windows_rules).then_some(decoded)
}

/// Parsed artifact target (`artifact://<id>/<encoded_path>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactItem {
    pub id: String,
    /// Percent-encoded relative path inside the artifact (may be empty for root `/`).
    pub path: String,
}

fn parse_artifact_parts(value: &str) -> Option<ArtifactItem> {
    if value.chars().any(|c| matches!(c, '?' | '#') || c.is_whitespace() || (c as u32) <= 0x1f) {
        return None;
    }
    let (id, rest) = value.split_once('/')?;
    if !is_valid_artifact_id(id) {
        return None;
    }
    if rest.is_empty() {
        return Some(ArtifactItem { id: id.to_owned(), path: String::new() });
    }
    let decoded = parse_prefixed_path(rest, "", true)?;
    Some(ArtifactItem { id: id.to_owned(), path: encode_rel_path(&decoded) })
}

pub fn is_valid_artifact_id(id: &str) -> bool {
    let Some(suffix) = id.strip_prefix("art_") else { return false };
    !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_alphanumeric())
}

pub fn artifact_view_path(item: &ArtifactItem) -> String {
    format!("{ARTIFACT_ROUTE}{}/view/{}", item.id, item.path)
}

/// Parses `artifact://art_<id>/<path>`.
pub fn artifact_address(address: &str) -> Option<ArtifactItem> {
    let rest = address.strip_prefix("artifact://")?;
    parse_artifact_parts(rest)
}

/// Recognizes an artifact view link on `server_url` (or relative `/api/experimental/artifacts/...`)
/// and normalizes it to `artifact://<id>/<path>`.
pub fn artifact_link(href: &str, server_url: &str) -> Option<String> {
    let rest = if let Some(r) = href.strip_prefix(ARTIFACT_ROUTE) {
        r
    } else {
        let server_origin = crate::destination_origin(server_url)?;
        let href_origin = crate::destination_origin(href)?;
        if !server_origin.eq_ignore_ascii_case(&href_origin) {
            return None;
        }
        let server_after = server_url.trim().split_once("://")?.1;
        let server_path = server_after
            .find('/')
            .map(|i| server_after[i..].split(['?', '#']).next().unwrap_or(""))
            .unwrap_or("")
            .trim_end_matches('/');
        let href_after = href.trim().split_once("://")?.1;
        let href_path = href_after.find('/').map(|i| &href_after[i..])?;
        let prefix = format!("{server_path}{ARTIFACT_ROUTE}");
        href_path.strip_prefix(&prefix)?
    };
    let (id, tail) = rest.split_once("/view")?;
    let path = match tail {
        "" => "",
        s => s.strip_prefix('/')?,
    };
    let item = parse_artifact_parts(&format!("{id}/{path}"))?;
    Some(format!("{ARTIFACT_SCHEME}://{}/{}", item.id, item.path))
}
