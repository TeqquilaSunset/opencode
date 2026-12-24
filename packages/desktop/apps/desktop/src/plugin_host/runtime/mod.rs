//! Plugin runtime: VM loading, app halves, lifecycle, dormancy, hot reload, trust, memory, and sources.

pub mod app_half;
pub(crate) mod boot;
pub(crate) mod dormant;
mod dormant_sweep;
pub(crate) mod engine;
pub(crate) mod event_wakes;
mod first_screen;
pub(crate) mod hot;
pub(crate) mod lifecycle;
pub(crate) mod memory;
pub(crate) mod plugin;
pub(crate) mod poll_state;
#[cfg(not(disk_builtins))]
mod prebaked;
pub(crate) mod precompile;
mod redraw;
pub(crate) mod sidecar;
pub mod sources;
mod sources_host;
pub mod trust;
pub mod types;
pub(crate) mod vm;
