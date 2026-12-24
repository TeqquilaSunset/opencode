//! Native desktop host adapter (`#[rune::split("plugin_prompt")]`) for host
//! `Dialog:{Confirm,Alert,Prompt,Select}Async` modal dialogs.
//!
//! The modal state machine, option filter,
//! and view renderer live in the on-demand `plugin_prompt` chunk driven by the shared
//! `HookSplitDriver` (`HookMode::Retryable`, `StaleToast::Once`), keeping the app module and
//! the psychoscript module free of static edges into the dialog body. Pre-load requests buffer in FIFO
//! order inside a lazy per-window slot and resolve to their exact cancelled defaults on plugin
//! stop, dismiss, `Escape`, load failure, or slot drop. On native desktop,
//! every entrypoint dispatches synchronously in zero frames.

#![deny(unsafe_code)]

mod imp {
    use std::rc::Rc;

    use opencode_ui::palette::Pal;
    use rune::{Cx, El, KeyEvent, Tx, Waker};

    use super::super::{
        PromptDialogRequest, cancel_plugin_impl, dismiss_impl, is_open_untracked, key_impl,
        open_impl, render,
    };
    use crate::App;
    use crate::plugin_host::runtime::engine;

    #[inline]
    pub(in super::super) fn setup_waker(_app: &mut App, _waker: Waker) {}
    #[inline]
    pub(in super::super) fn needs_poll() -> bool { false }
    #[inline]
    pub(in super::super) fn poll(_app: &mut App, _tx: &mut Tx) -> bool { false }
    #[inline]
    pub(in super::super) fn open(app: &mut App, req: PromptDialogRequest, tx: &mut Tx) { open_impl(app, req, tx); }
    #[inline]
    pub(in super::super) fn dismiss(app: &mut App, tx: &mut Tx) {
        if engine::ready(app).is_some() { dismiss_impl(app, tx); }
    }
    #[inline]
    pub(in super::super) fn cancel_plugin(app: &mut App, plugin: &Rc<str>, tx: Option<&mut Tx>) {
        cancel_plugin_impl(app, plugin, tx);
    }
    #[inline]
    pub(in super::super) fn key(app: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
        engine::ready(app).is_some() && is_open_untracked(app) && key_impl(app, ev, tx)
    }
    #[inline]
    pub(in super::super) fn view(s: &App, p: &Pal, cx: &Cx<App>) -> Vec<El> { render::view(s, p, cx) }
}

pub(super) use imp::{cancel_plugin, dismiss, key, needs_poll, open, poll, setup_waker, view};
