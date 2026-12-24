//! Native desktop host adapter (`#[rune::split("plugin_canvas")]`) for `ui.canvas` vector shape
//! building, SVG path caching, and pointer/wheel event wiring.
//!
//! `node_impl`, `trim_cache_impl`,
//! `PATH_CACHE`, and `canvas`-exclusive `rune::shape` builders live in the on-demand
//! `plugin_canvas` chunk driven by the shared `HookSplitDriver` (`HookMode::Retryable`,
//! `StaleToast::Once`). When no plugin renders a `ui.canvas` node, zero chunk fetches occur and
//! `trim_cache` returns `false` with zero static edges into `*_impl` or `PATH_CACHE`.
//!
//! The first unloaded `ui.canvas` render queues a single `App::later` pass (with reactive tracking
//! paused via `rune::tracked::Paused`) to drive `HookSplitSpec::poll` after `tick::setup` has
//! populated `App::waker`, so `ensure_waker` lazily attaches its coalesced `App::deliverer()`
//! waker with no scheduled poll system or edits to `plugin_host/feature.rs` or `engine.rs`
//! (matching `ui/dnd/split.rs`). When `plugin_canvas` finishes loading or transitions failure
//! state after a placeholder rendered, `invalidate_surfaces` bumps all plugin surface scopes,
//! touches `App::plugins`, and invalidates cached memos so the real canvas (or retry/reload card)
//! paints immediately. If all plugins stop or the engine is torn down before settling,
//! `cancel_unsettled` clears pending flags, disarms and resets `HookSplitDriver` (preserving
//! `Ready` and terminal `Failed { stale: true }`), and cancels `WAKE_KEY`. On native desktop,
//! every entrypoint dispatches synchronously in zero frames.

#![deny(unsafe_code)]

mod imp {
    use rune::El;
    use rune_psychoscript::NodeArgs;

    use super::super::{node_impl, trim_cache_impl};

    #[inline]
    pub(in super::super) fn node(a: &mut NodeArgs) -> Result<El, String> { node_impl(a) }
    #[inline]
    pub(in super::super) fn trim_cache(clear_all: bool) -> bool { trim_cache_impl(clear_all) }
}

pub(super) use imp::{node, trim_cache};
