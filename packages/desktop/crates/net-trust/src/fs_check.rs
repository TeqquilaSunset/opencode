//! Symlink and Windows reparse-point detection for local filesystem paths.

use std::path::Path;

fn meta_is_reparse_or_symlink(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        meta.file_type().is_symlink() || meta.file_attributes() & 0x0400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

/// True when `path` itself is a symlink or (on Windows) any reparse point such as a junction.
pub fn is_reparse_or_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| meta_is_reparse_or_symlink(&m))
}
