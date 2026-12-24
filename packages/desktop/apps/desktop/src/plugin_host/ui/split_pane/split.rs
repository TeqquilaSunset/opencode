//! Native desktop host adapter (`#[rune::split("plugin_split_pane")]`) for `ui.splitPane`
//! (`SplitLive` drag handles, `SplitDragState` transitions, pointer drag / keyboard resize
//! handlers, and the repo's sole call to `rune_kit::headless::split_drag::step_key`).
//!
//! `node_impl`, `dep_version_inner`,
//! `clear_plugin_impl`, `SplitPaneRuntime` interaction methods, and `split_drag::step_key` live in
//! the on-demand `plugin_split_pane` chunk driven by the shared `HookSplitDriver`
//! (`HookMode::Retryable`, `StaleToast::Once`). When no plugin renders a `ui.splitPane` node, zero
//! chunk fetches occur, `dep_version_impl` returns `0`, and `clear_plugin` is a no-op with zero
//! static edges into `node_impl`, `dep_version_inner`, `clear_plugin_impl`, or `step_key`.
//!
//! The first unloaded `ui.splitPane` render queues a single `App::later` pass (with reactive
//! tracking paused via `rune::tracked::Paused`) to drive `HookSplitSpec::poll` after `tick::setup`
//! has populated `App::waker`, so `ensure_waker` lazily attaches its coalesced `App::deliverer()`
//! waker with no scheduled poll system or edits to `plugin_host/feature.rs` or `engine.rs`
//! (matching `ui/canvas/split.rs` and `ui/widgets/split.rs`). When `plugin_split_pane` finishes
//! loading or transitions failure state after a placeholder rendered, `invalidate_surfaces` bumps
//! all plugin surface scopes, touches `App::plugins`, and invalidates cached memos so the real
//! split pane (or retry/reload card) paints immediately. If all plugins stop or the engine is torn
//! down before settling, `cancel_unsettled` clears pending flags, disarms and resets
//! `HookSplitDriver` (preserving `Ready` and terminal `Failed { stale: true }`), and cancels
//! `WAKE_KEY`. On native desktop, every entrypoint dispatches synchronously
//! in zero frames.

#![deny(unsafe_code)]

mod imp {
    use rune::El;
    use rune_psychoscript::NodeArgs;

    use super::super::{clear_plugin_impl, dep_version_inner, node_impl};
    use crate::App;

    #[inline]
    pub(in super::super) fn node(a: &mut NodeArgs) -> Result<El, String> { node_impl(a) }
    #[inline]
    pub(in super::super) fn dep_version(app: &App, full_key: &str) -> u64 { dep_version_inner(app, full_key) }
    #[inline]
    pub(in super::super) fn clear_plugin(app: &mut App, plugin: &str) { clear_plugin_impl(app, plugin); }
}

pub(super) use imp::{clear_plugin, dep_version, node};
