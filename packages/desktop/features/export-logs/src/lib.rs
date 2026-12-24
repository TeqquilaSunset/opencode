//! Export Logs (`Help › Export Logs…`): writes a strictly anonymized `opencode-debug-<UTC>.zip`
//! into Downloads containing always-on structured diagnostics (`perf.json`, `system.json`,
//! `settings.json`, `plugins.json`, `servers.json`, `crash.json`), redacted
//! last-24h logs (`desktop/`, `server-N/`), and `manifest.json`, then reveals the archive in the
//! OS file manager with toast feedback.
//!
//! On native desktop, log archive export is unavailable, so the crate compiles as an empty
//! `#![forbid(unsafe_code)]` module with no native dependencies.

#![forbid(unsafe_code)]

mod archive;
mod crash;
mod diagnostics;
pub mod host;
mod native;
mod perf_export {
    pub(super) fn pacing_str(pacing: rune::Pacing) -> String {
        match pacing {
            rune::Pacing::Idle => "idle".to_owned(),
            rune::Pacing::DisplayLink => "display_link".to_owned(),
            rune::Pacing::Unpaced => "unpaced".to_owned(),
            rune::Pacing::Vsync => "vsync".to_owned(),
            rune::Pacing::Failed(code) => format!("failed({code})"),
            _ => "other".to_owned(),
        }
    }
}
mod perf_v1 {
    use serde_json::{Value, json};

    use super::host::{BuildInfo, ExportLogsHost, WindowSnapshot};

    pub(super) fn build_perf_pair(
        _host: &dyn ExportLogsHost,
        _iso: &str,
        _build: BuildInfo,
        _window: &WindowSnapshot,
    ) -> (Value, Value) {
        (json!({ "available": false }), json!({ "available": false }))
    }
}
mod redact;
mod trace_sanitize;
mod window;
mod zip;

pub use diagnostics::sanitize_safe_id;
pub use native::{ExportLogs, poll, start};
