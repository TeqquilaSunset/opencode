//! Native desktop host adapter (`#[rune::split("plugin_dnd")]`) for active plugin drag-and-drop
//! pointer/key handling and the `PLUGIN_TOP` ghost overlay.
//!
//! `ghost::overlay`, drop-zone picking,
//! pointer/key dispatch, and effect execution live in the on-demand `plugin_dnd` chunk driven by
//! `HookSplitDriver` (`HookMode::Retryable`, `StaleToast::Once`). Because `on_drag` receives
//! `&mut App` and `&mut Tx` after `tick::setup` populates `App::waker`, the first `Phase::Down`
//! drives `HookSplitSpec::poll` directly, lazily attaching its coalesced `App::deliverer()` waker
//! via `ensure_waker` with no scheduled poll system or `setup` hook. Because `HookSplitDriver`'s
//! inner `SplitSlot` is private, `drive_poll` gates `HookSplitSpec::poll` on a live pending drag
//! so cancelled drags never trigger automatic retry fetches or failure toasts, and resets an
//! active `DRIVER` back to `HookSplitDriver::default()` (preserving `Failed` / `stale` state) so
//! a later `Phase::Down` gets a fresh 15 s `SplitSlot` deadline without hitting a stale timeout
//! (while Rune's `SplitLoader` deduplicates already-completed or in-flight chunk fetches).
//! On native desktop, every entrypoint dispatches synchronously.

#![deny(unsafe_code)]

mod imp {
    use rune::{El, Tx};

    use super::super::{
        DragInput, DragItem, clear_plugin_drag_impl, ghost, handle_drag_impl, on_key_drag_impl,
    };
    use crate::App;
    use crate::palette::Pal;

    #[inline]
    pub(in super::super) fn overlay(app: &App, p: &Pal) -> Vec<El> { ghost::overlay(app, p) }
    #[inline]
    pub(in super::super) fn on_drag(app: &mut App, item: &DragItem, input: DragInput, tx: &mut Tx) { handle_drag_impl(app, item, input, tx); }
    #[inline]
    pub(in super::super) fn on_key(app: &mut App, tx: &mut Tx) -> bool { on_key_drag_impl(app, tx) }
    #[inline]
    pub(in super::super) fn clear_plugin(app: &mut App, plugin: &str) { clear_plugin_drag_impl(app, plugin); }
}

pub(super) use imp::{clear_plugin, on_drag, on_key, overlay};
