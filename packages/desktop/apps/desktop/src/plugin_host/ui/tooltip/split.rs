//! Native desktop host adapter (`#[rune::split("plugin_tooltip")]`) for rich
//! `ui.tooltip(props, { trigger, content })` host nodes, the [`super::step`] visibility machine,
//! and the floating `PLUGIN_TOP` tooltip card overlay.
//!
//! `node_impl`, `overlay_body`,
//! `on_key_body`, `poll_body`, `clear_plugin_impl`, `dep_version_impl`, `slot_version_any_impl`,
//! `step`, and `build_card` live in the on-demand `plugin_tooltip` chunk driven by the shared
//! `HookSplitDriver` (`HookMode::Retryable`, `StaleToast::Once`). When no plugin renders an
//! enabled `ui.tooltip` with content, zero chunk fetches occur, `overlay_impl` returns empty,
//! `on_key_impl` and `poll_impl` return `false`, `clear_plugin` is a no-op, and `dep_version` /
//! `slot_version_any` return `0` with zero static edges into the split implementation.
//!
//! While unloaded, `node` consumes tooltip-owned props so Rune's trailing prop pass does not apply
//! them onto the bare trigger, renders `trigger` directly (never replacing it with a loading box),
//! and queues a single `App::later` pass (with reactive tracking paused via
//! `rune::tracked::Paused`) to drive `HookSplitSpec::poll` after `tick::setup` populates
//! `App::waker`. `ensure_waker` lazily attaches its coalesced `App::deliverer()` waker with no
//! scheduled poll system or edits to `plugin_host/feature.rs` or `engine.rs` (matching
//! `ui/widgets/split.rs` and `ui/canvas/split.rs`). When `plugin_tooltip` finishes loading after a
//! deferred render, `install_hooks` touches `TOOLTIP` and invalidates plugin surfaces so the live
//! tooltip anchor and overlay activate immediately. Enabled unloaded tooltips with content
//! chain a passive zero-capture `BoolHandler` observer directly onto `trigger` across all
//! unloaded states (no `el().child(...)` wrapper, preserving layout and any existing hover
//! handler) so transient load failures keep rendering `trigger` cleanly without spinning
//! retries under a stationary pointer and retry only after a genuine new pointer enter;
//! stale-build failures remain terminal (`StaleToast::Once`). If all plugins stop or the engine is torn down
//! before settling, `cancel_unsettled` clears pending flags, disarms and resets `HookSplitDriver`
//! (preserving `Ready` and terminal `Failed { stale: true }`), and cancels `WAKE_KEY`. On native
//! desktop, every entrypoint dispatches synchronously in zero frames.

#![deny(unsafe_code)]

mod imp {
    use rune::{El, KeyEvent, Tx};
    use rune_psychoscript::NodeArgs;

    use super::super::{
        clear_plugin_impl, dep_version_impl, node_impl, on_key_body, overlay_body, poll_body,
        slot_version_any_impl,
    };
    use crate::App;
    use crate::palette::Pal;

    #[inline]
    pub(in super::super) fn node(a: &mut NodeArgs) -> Result<El, String> { node_impl(a) }
    #[inline]
    pub(in super::super) fn overlay(app: &App, p: &Pal) -> Vec<El> { overlay_body(app, p) }
    #[inline]
    pub(in super::super) fn on_key(app: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
        on_key_body(app, ev, tx)
    }
    #[inline]
    pub(in super::super) fn poll(app: &mut App, tx: &mut Tx) -> bool { poll_body(app, tx) }
    #[inline]
    pub(in super::super) fn clear_plugin(app: &mut App, id: &str) { clear_plugin_impl(app, id); }
    #[inline]
    pub(in super::super) fn dep_version(app: &App, key: &str) -> u64 { dep_version_impl(app, key) }
    #[inline]
    pub(in super::super) fn slot_version_any(app: &App, prefixes: &[&str]) -> u64 {
        slot_version_any_impl(app, prefixes)
    }
}

pub(super) use imp::{clear_plugin, dep_version, node, on_key, overlay, poll, slot_version_any};
