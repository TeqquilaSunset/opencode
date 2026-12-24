//! Object-safe host boundary and pure-data DTOs for `Export Logs`.
//!
//! All state transitions, diagnostic snapshot assembly, and archive orchestration operate through
//! `&dyn ExportLogsHost` / `&mut dyn ExportLogsHost` (UI thread) and [`WorkerHooks`] (background
//! export thread) so the movable modules stay free of shell state, desktop-crate paths, and sibling
//! `features/*` types.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use opencode_plugin_spec::ConsoleLine;
use opencode_servers::ServerConn;
use opencode_servers::health::Health;
use rune::{Waker, WindowHandle};
use serde_json::Value;

use super::ExportLogs;

/// Static build and window identity stamped into exported diagnostics and `manifest.json`.
#[derive(Clone, Copy, Debug)]
pub struct BuildInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub channel: &'static str,
    pub commit: Option<&'static str>,
}

/// Host directories resolved when starting an export archive.
#[derive(Clone, Debug)]
pub struct ExportPaths {
    pub downloads: PathBuf,
    pub data_dir: Option<PathBuf>,
    pub logs_dir: Option<PathBuf>,
    pub home: String,
}

/// Privacy-safe summary of the previous process exit record (`last-exit.bin`).
///
/// Raw PIDs and `session_hash` are stripped at the host boundary before export serialization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviousExit {
    Clean,
    Interrupted {
        seq: u64,
        recorded_at_ms: Option<u64>,
    },
    Ended {
        reason: &'static str,
        flag_kind: &'static str,
        code: u32,
        is_os_exception: bool,
        requested_bytes: u64,
        avail_commit_bytes: Option<u64>,
        seq: u64,
        consecutive: u32,
        opened_home: bool,
        recorded_at_ms: Option<u64>,
    },
}

/// `Send + 'static` build identity and stateless host callbacks executed on the worker thread.
#[derive(Clone, Copy)]
pub struct WorkerHooks {
    pub build: BuildInfo,
    pub last_exit_record_bytes: u64,
    pub decode_last_exit: fn(&[u8]) -> Option<PreviousExit>,
    pub format_utc_iso: fn(u64, &mut [u8; 20]) -> usize,
    pub suppress_reveal: fn() -> bool,
}

/// Read-only snapshot of the current window's native handle, display rate, scale, and count.
pub struct WindowSnapshot {
    pub handle: Option<WindowHandle>,
    pub display_hz: Option<f64>,
    pub window_scale: f32,
    pub window_count: usize,
}

/// Privacy-safe settings projection (`settings.json` payload plus system preference tags).
#[derive(Clone, Debug)]
pub struct SettingsSnapshot {
    pub json: Value,
    pub theme: String,
    pub text_renderer: &'static str,
    pub scheme: &'static str,
    pub reduce_motion: &'static str,
    pub screen_reader: &'static str,
}

/// Privacy-safe summary of a single installed plugin for `plugins.json`.
#[derive(Clone, Debug)]
pub struct PluginEntry {
    pub id: String,
    pub version: String,
    pub tier: &'static str,
    pub status: &'static str,
    pub enabled: bool,
    pub has_error: bool,
    pub failed_slots_count: usize,
    pub memory_bytes: usize,
}

/// Read-only snapshot of plugin host state and recent console entries.
#[derive(Clone, Debug)]
pub struct PluginsSnapshot {
    pub dark: bool,
    pub installed: Vec<PluginEntry>,
    pub console_lines: Vec<ConsoleLine>,
}

/// Read-only projection of a registered server entry and its cached runtime status.
#[derive(Clone, Debug)]
pub struct ServerEntry {
    pub conn: ServerConn,
    pub signed_out: bool,
    pub health: Option<Health>,
}

/// Read-only snapshot of registered servers, local sidecar flags, and cached CLI version.
#[derive(Clone, Debug)]
pub struct ServersSnapshot {
    pub entries: Vec<ServerEntry>,
    pub local_server_disabled: bool,
    pub sidecar_managed: bool,
    pub cached_cli_version: Option<String>,
}

/// Object-safe host boundary for native `Export Logs` orchestration and diagnostic capture.
pub trait ExportLogsHost {
    fn state_untracked(&self) -> &ExportLogs;
    fn state_mut(&mut self) -> &mut ExportLogs;

    fn export_paths(&self) -> Option<ExportPaths>;
    fn now_ms(&self) -> i64;
    fn format_iso(&self, ms: f64) -> String;
    fn waker(&self) -> Option<Waker>;
    fn worker_hooks(&self) -> WorkerHooks;

    fn window_snapshot(&self) -> WindowSnapshot;
    fn settings_snapshot(&self) -> SettingsSnapshot;
    fn plugins_snapshot(&self) -> PluginsSnapshot;
    fn servers_snapshot(&self) -> ServersSnapshot;
    fn previous_exit(&self) -> Option<PreviousExit>;

    fn toast_waiting(&mut self, title: &str) -> u64;
    fn toast_dismiss(&mut self, id: u64);
    fn toast_fail(&mut self, title: &str, description: &str);
    fn toast_fail_error(&mut self, title: &str, error: &str);
    fn toast_done(&mut self, title: &str, reveal_label: &str, path: PathBuf);
}
