//! Shared host platform utilities for Rune apps (`opencode-desktop` and other embedder shells).
//!
//! Collects platform-facing primitives so feature crates depend on value types and standalone
//! helpers rather than reaching into `apps/desktop` globals:
//! - [`wall`]: process wall clock (`wall_ms`), with headless `--clock` support.
//! - [`host`]: [`PlatformPaths`] and [`PlatformInfo`] value descriptors.
//! - [`storage`]: process-wide [`StoragePort`] persistence callbacks.

#![forbid(unsafe_code)]

pub mod host;
pub mod storage;
pub mod wall;

pub use host::{PlatformInfo, PlatformPaths};
pub use storage::{DocLookup, StoragePort};
pub use wall::wall_ms;

#[doc(hidden)]
pub mod packed_sounds {
    include!(concat!(env!("OUT_DIR"), "/sounds_table.rs"));
}
