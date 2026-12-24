//! Native desktop host adapter (`#[rune::split("plugin_inspector")]`) for the developer-only
//! Plugin Inspector modal.
//!
//! The modal UI, REPL evaluation, and effect runner live in `plugin_inspector` driven by the
//! shared `HookSplitDriver` (`HookMode::Retryable`, `StaleToast::Once`), keeping the app module
//! and the psychoscript module free of static edges into the inspector body. On native desktop,
//! every entrypoint dispatches synchronously in zero frames.

#![deny(unsafe_code)]

mod imp {
    use opencode_ui::palette::Pal;
    use rune::{Cx, El, KeyEvent, Tx, Waker};

    use super::super::{is_open_untracked, key_impl, open_impl, poll_impl, view_impl};
    use crate::App;

    #[inline]
    pub(in super::super) fn setup_waker(_app: &mut App, _waker: Waker) {}
    #[inline]
    pub(in super::super) fn open(app: &mut App, plugin_id: String, tx: &mut Tx) { open_impl(app, plugin_id, tx); }
    #[inline]
    pub(in super::super) fn cancel_pending(_app: &mut App) -> bool { false }
    #[inline]
    pub(in super::super) fn poll(app: &mut App, now: f64, tx: &mut Tx) -> bool { is_open_untracked(app) && poll_impl(app, now, tx) }
    #[inline]
    pub(in super::super) fn key(app: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool { key_impl(app, ev, tx) }
    #[inline]
    pub(in super::super) fn view(s: &App, p: &Pal, cx: &Cx<App>) -> Vec<El> { view_impl(s, p, cx) }
}

pub(super) use imp::{cancel_pending, key, open, poll, setup_waker, view};
