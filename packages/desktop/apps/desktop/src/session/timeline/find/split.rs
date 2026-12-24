//! Native desktop host adapter (`#[rune::split("find")]`) for `opencode-feature-find`.
//!
//! `FIND: Slot<Find>` remains eagerly registered in the main module at `State::Closed` so existing
//! direct `StateSlots` readers and per-row highlight accessors stay untouched and `O(1)` while
//! Find is closed. All interactive Find logic, indexing/matching workers, `bar`,
//! `preview_overlay`, and `impl FindHost for App` stay behind `#[rune::split("find")]`. On native
//! desktop and native desktop, [`ready_module`] returns the eagerly initialized `Copy`
//! vtable synchronously in zero frames.

use std::sync::OnceLock;

use opencode_feature_find::Find;
use opencode_kernel::Slot;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, KeyEvent, Tx, Waker};
use session_view::palette::Pal;

use super::FIND;
use crate::App;
use crate::surfaces::split::LoadPhase;

/// Per-window split slot and load state for the `find` split chunk (`0` new `App` fields).
pub(crate) static FIND_SPLIT: Slot<FindSplit> = Slot::new_untracked_mut();

/// `Copy` vtable of plain function pointers returned across `#[rune::split("find")]`.
#[derive(Clone, Copy)]
pub(crate) struct FindModule {
    init_state: fn(&mut App, Option<Waker>),
    is_focused: fn(&App) -> bool,
    is_open: fn(&App) -> bool,
    open: fn(&mut App, &mut Tx),
    open_at: fn(&mut App, &str, &str, &mut Tx),
    open_from_menu: fn(&mut App, &mut Tx),
    close: fn(&mut App, &mut Tx),
    step: fn(&mut App, i32, &mut Tx),
    poll: fn(&mut App, &mut Tx) -> bool,
    shortcut: fn(&mut App, &KeyEvent, &mut Tx) -> bool,
    dismiss_key: fn(&mut App, &KeyEvent, &mut Tx),
    bar: fn(&App, &Pal) -> Option<El>,
    preview_overlay: fn(&App, &Pal) -> Option<El>,
}

/// Per-window loader slot and pending Find open stored in [`FIND_SPLIT`].
pub(crate) struct FindSplit {
    #[allow(dead_code)]
    slot: SplitSlot<FindModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for FindSplit {
    fn default() -> Self {
        Self {
            slot: slot(load_find_module),
            phase: LoadPhase::Idle,
        }
    }
}

impl FindSplit {
}

#[rune::split("find")]
pub(crate) async fn load_find_module() -> FindModule {
    build_module()
}

fn build_module() -> FindModule {
    FindModule {
        init_state: init_state_impl,
        is_focused: |s| opencode_feature_find::is_focused(s),
        is_open: |s| s.kernel.slots.get(&FIND).is_open(),
        open: |s, tx| opencode_feature_find::open(s, tx),
        open_at: |s, query, message, tx| opencode_feature_find::open_at(s, query, message, tx),
        open_from_menu: |s, tx| opencode_feature_find::open_from_menu(s, tx),
        close: |s, tx| opencode_feature_find::close(s, tx),
        step: |s, delta, tx| opencode_feature_find::step(s, delta, tx),
        poll: |s, tx| opencode_feature_find::poll(s, tx),
        shortcut: |s, ev, tx| opencode_feature_find::shortcut(s, ev, tx),
        dismiss_key: |s, ev, tx| {
            opencode_feature_find::dismiss_key(s, ev, tx);
        },
        bar: opencode_feature_find::bar::<App>,
        preview_overlay: opencode_feature_find::preview_overlay::<App>,
    }
}

fn init_state_impl(s: &mut App, waker: Option<Waker>) {
    if s.kernel.slots.try_untracked(&FIND).is_none() {
        s.kernel.slots.insert(&FIND, Find::default());
    }
    if let Some(w) = waker {
        opencode_feature_find::setup(s, w);
    }
}

#[inline]
fn eager_module() -> FindModule {
    static MOD: OnceLock<FindModule> = OnceLock::new();
    *MOD.get_or_init(build_module)
}

fn init_eager(s: &mut App, waker: Waker) {
    (eager_module().init_state)(s, Some(waker));
    s.kernel.slots.get_or_default_mut_untracked(&FIND_SPLIT).phase = LoadPhase::Initialized;
}

/// Attaches the window waker to the split loader (and immediately to `FIND` when already ready).
pub(crate) fn set_waker(s: &mut App, waker: Waker) {
    {
        s.kernel.slots.get_or_default_mut_untracked(&FIND_SPLIT).slot.set_waker(waker.clone());
        init_eager(s, waker);
    }
}

#[inline]
fn ready_module(_s: &App) -> Option<FindModule> {
    Some(eager_module())
}

/// Returns `true` when `find.split` has no active load, retry timer, or pending/stale origin.
#[inline]
pub(crate) fn is_idle(_s: &App) -> bool { true }

/// Returns `true` on native while a foreground Find open is actively waiting on chunk load.
#[inline]
pub(crate) fn is_loading_pending(_s: &App) -> bool { false }

/// Tick handler for `"find.poll"` (`O(1)` `false` until the `find` chunk is initialized).
pub(crate) fn poll_find(s: &mut App, tx: &mut Tx) -> bool {
    ready_module(s).is_some_and(|m| (m.poll)(s, tx))
}

pub(crate) fn bar(s: &App, p: &Pal) -> Option<El> {
    {
        (eager_module().bar)(s, p)
    }
}

pub(crate) fn preview_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    ready_module(s)
        .and_then(|m| (m.preview_overlay)(s, &crate::palette::pal(s.dark(cx))))
        .into_iter()
        .collect()
}

pub(crate) fn is_open(s: &App) -> bool {
    {
        (eager_module().is_open)(s)
    }
}

pub(crate) fn is_input_focused(s: &App) -> bool {
    ready_module(s).is_some_and(|m| (m.is_focused)(s))
}

pub(crate) fn open(s: &mut App, tx: &mut Tx) {
    (eager_module().open)(s, tx);
}

pub(crate) fn open_at(s: &mut App, query: &str, message: &str, tx: &mut Tx) {
    (eager_module().open_at)(s, query, message, tx);
}

pub(crate) fn open_from_menu(s: &mut App, tx: &mut Tx) {
    (eager_module().open_from_menu)(s, tx);
}

pub(crate) fn close(s: &mut App, tx: &mut Tx) {
    (eager_module().close)(s, tx);
}

pub(crate) fn step(s: &mut App, delta: i32, tx: &mut Tx) {
    if let Some(m) = ready_module(s) {
        (m.step)(s, delta, tx);
    }
}

/// Consumes `Enter` (outside `Alt`/`Logo`) and plain printable text while a pending Find load is
/// in flight so keys cannot edit or submit the composer before `find-input` mounts.
#[inline]
pub(crate) fn swallow_loading_key(_s: &App, _ev: &KeyEvent, _tx: &Tx) -> bool { false }

pub(crate) fn shortcut(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    {
        (eager_module().shortcut)(s, ev, tx)
    }
}

pub(crate) fn dismiss_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) {
    (eager_module().dismiss_key)(s, ev, tx);
}
