//! Native desktop host adapter (`#[rune::split("plugin_chart")]`) for `ui.chart`
//! (`rune_kit::{BarChart, LineChart}`, sparkline rendering, series/range parsing, and hover
//! coalescing).
//!
//! `chart_impl`, `sparkline`,
//! `schedule_hover`, series/range parsing, and `rune_kit::{BarChart, LineChart}` live in the
//! on-demand `plugin_chart` chunk driven by the shared `HookSplitDriver`
//! (`HookMode::Retryable`, `StaleToast::Once`). When no plugin renders a `ui.chart` node, zero
//! chunk fetches occur with zero static edges into `chart_impl`, `BarChart`, or `LineChart`.
//!
//! The first unloaded `ui.chart` render queues a single `App::later` pass (with reactive tracking
//! paused via `rune::tracked::Paused`) to drive `HookSplitSpec::poll` after `tick::setup` has
//! populated `App::waker`, so `ensure_waker` lazily attaches its coalesced `App::deliverer()`
//! waker with no scheduled poll system or edits to `plugin_host/feature.rs` or `engine.rs`
//! (matching `ui/dnd/split.rs`). When `plugin_chart` finishes loading or transitions failure
//! state after a placeholder rendered, `invalidate_surfaces` bumps all plugin surface scopes,
//! touches `App::plugins`, and invalidates cached memos so the real chart (or retry/reload card)
//! paints immediately. If all plugins stop or the engine is torn down before settling,
//! `cancel_unsettled` clears pending flags, disarms and resets `HookSplitDriver` (preserving
//! `Ready` and terminal `Failed { stale: true }`), and cancels `WAKE_KEY`. On native desktop,
//! `chart` dispatches synchronously in zero frames.

#![deny(unsafe_code)]

mod imp {
    use rune::El;
    use rune_psychoscript::NodeArgs;

    use super::super::chart_impl;

    #[inline]
    pub(in super::super) fn chart(a: &mut NodeArgs) -> Result<El, String> { chart_impl(a) }
}

pub(super) use imp::chart;
