//! Native desktop host adapter (`#[rune::split("history")]`) for
//! `opencode-feature-history` (`Fork`, `Jump to message`, `Rewind`, and `MessageNav`).
//!
//! Lightweight state slots (`FORK`, `JUMP`, `MESSAGE_NAV`, `REWIND`), overlay ID constants,
//! `SavedDraft` / `UndoRewind`, and the synchronous user-bubble hover trigger / message context
//! menu stay in the main module (matching `CONNECT` and `SETTINGS_SCREEN`/`SETTINGS_PAGES` so existing
//! `StateSlots::get` / `untracked` / `version` readers across `shell/view`, `find`, `plugin_host`,
//! `type_to_compose`, and `slash` stay valid without cross-file churn). Modal views, keyboard
//! navigation, history loading, fork execution, and rewind rollback machines sit behind
//! `#[rune::split("history")]`. On native desktop, [`ready_module`]
//! returns the eagerly built `Copy` vtable synchronously in zero frames.

use std::sync::OnceLock;

use opencode_feature_history::fork::{self, ForkState};
use opencode_feature_history::message_nav::{self, JumpState, MessageNav};
use opencode_feature_history::rewind::{self, RewindState, UndoRewind};
use opencode_kernel::Slot;
use opencode_kit::model::SessionInfo;
use opencode_kit::wire_error::WireError;
use opencode_ui::popup::Menu;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, KeyEvent, Tx, Waker};
use serde_json::Value;
use session_view::palette::Pal;

use super::FORK;
use crate::App;
use crate::message_nav::{JUMP, MESSAGE_NAV};
use crate::rewind::REWIND;
use crate::surfaces::split::LoadPhase;

/// Per-window split slot and pending-request state for the `history` split chunk (`0` new `App` fields).
pub(crate) static HISTORY_SPLIT: Slot<HistorySplit> = Slot::new_untracked_mut();

/// Modal dialog overlays hosted inside the `history` split chunk.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HistoryOverlay { Fork, Jump }

/// `Copy` vtable of plain function pointers returned across `#[rune::split("history")]`.
#[derive(Clone, Copy)]
pub(crate) struct HistoryModule {
    pub(crate) init_state: fn(&mut App),
    pub(crate) fork_can_session: fn(&App) -> bool,
    pub(crate) fork_from: fn(&mut App, &str, &str, &mut Tx) -> bool,
    pub(crate) fork_open: fn(&mut App, &mut Tx) -> bool,
    pub(crate) fork_close: fn(&mut App, bool),
    pub(crate) fork_key: fn(&mut App, &KeyEvent, &mut Tx) -> bool,
    pub(crate) fork_settled: fn(&mut App, u32, Result<Option<SessionInfo>, WireError>, &mut Tx),
    pub(crate) fork_poll: fn(&mut App, &mut Tx) -> bool,
    pub(crate) fork_view: fn(&App, &Pal, &Cx<App>) -> [El; 2],
    pub(crate) nav_navigate: fn(&mut App, i32, &mut Tx),
    pub(crate) nav_jump_to: fn(&mut App, &str, &str, &mut Tx) -> bool,
    pub(crate) nav_poll: fn(&mut App, &mut Tx) -> bool,
    pub(crate) jump_open: fn(&mut App, &mut Tx) -> bool,
    pub(crate) jump_close: fn(&mut App, bool),
    pub(crate) jump_key: fn(&mut App, &KeyEvent, &mut Tx) -> bool,
    pub(crate) jump_poll: fn(&mut App, &mut Tx) -> bool,
    pub(crate) jump_view: fn(&App, &Pal, &Cx<App>) -> [El; 2],
    pub(crate) rewind_visible_user_ids: fn(&App, &str) -> Vec<String>,
    pub(crate) rewind_can_undo: fn(&App) -> bool,
    pub(crate) rewind_can_redo: fn(&App) -> bool,
    pub(crate) rewind_undo_last: fn(&mut App, &mut Tx) -> bool,
    pub(crate) rewind_redo_revert: fn(&mut App, &mut Tx) -> bool,
    pub(crate) rewind_undo_rewind: fn(&mut App, UndoRewind, &mut Tx),
    pub(crate) rewind_revert_settled: fn(&mut App, &str, u32, Result<(), WireError>),
    pub(crate) rewind_revert_timeouts: fn(&mut App, &mut Tx) -> bool,
    pub(crate) rewind_commit_staged: fn(&mut App, &str) -> bool,
    pub(crate) rewind_toggle_menu: fn(&mut App, &str, &str, &mut Tx),
    pub(crate) rewind_close_menu: fn(&mut App),
    pub(crate) rewind_landed: fn(&mut App, &str, &Value, &str) -> Option<Option<String>>,
    pub(crate) rewind_read_sessions: fn(&mut App),
    pub(crate) rewind_inbox_changed: fn(&mut App, &str),
    pub(crate) rewind_user_actions: fn(&App, &Pal, &str, &str) -> Option<El>,
    pub(crate) rewind_user_actions_version: fn(&App, &str, &str) -> u64,
    pub(crate) rewind_message_items: fn(&App, &str, &str, Menu) -> Option<Menu>,
    pub(crate) rewind_run_message_item: fn(&mut App, &str, &str, &str, &mut Tx),
    pub(crate) rewind_recall_on_limit: fn(&mut App, &str, &Value) -> bool,
    pub(crate) rewind_recall_recent_limit: fn(&mut App, &str) -> bool,
}

/// Per-window loader slot and pending request stored in [`HISTORY_SPLIT`].
pub(crate) struct HistorySplit {
    #[allow(dead_code)]
    slot: SplitSlot<HistoryModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for HistorySplit {
    fn default() -> Self {
        Self {
            slot: slot(loader::load_history_module),
            phase: LoadPhase::Idle,
        }
    }
}

impl HistorySplit {
    pub(crate) fn set_waker(&mut self, waker: Waker) { self.slot.set_waker(waker); }

}

// `#[rune::split]` splices the body block into `async move { $block }` for the native wrapper.
#[allow(unused_braces)]
mod loader {
    use super::{HistoryModule, build_module};

    #[rune::split("history")]
    pub(super) async fn load_history_module() -> HistoryModule {
        build_module()
    }
}

fn build_module() -> HistoryModule {
    HistoryModule {
        init_state: init_state_impl,
        fork_can_session: |s| fork::can_fork_session(s),
        fork_from: |s, sid, mid, tx| fork::fork_from(s, sid, mid, tx),
        fork_open: |s, tx| fork::open(s, tx),
        fork_close: |s, restore| fork::close(s, restore),
        fork_key: |s, ev, tx| fork::key(s, ev, tx),
        fork_settled: |s, attempt, res, tx| fork::settled(s, attempt, res, tx),
        fork_poll: |s, tx| fork::poll(s, tx),
        fork_view: fork::view::<App>,
        nav_navigate: message_nav::navigate::<App>,
        nav_jump_to: |s, sid, prompt, tx| message_nav::jump_to(s, sid, prompt, tx),
        nav_poll: |s, tx| message_nav::poll(s, tx),
        jump_open: |s, tx| message_nav::jump::open(s, tx),
        jump_close: |s, restore| message_nav::jump::close(s, restore),
        jump_key: |s, ev, tx| message_nav::jump::key(s, ev, tx),
        jump_poll: |s, tx| message_nav::jump::poll(s, tx),
        jump_view: message_nav::jump::view::<App>,
        rewind_visible_user_ids: |s, sid| rewind::visible_user_ids(s, sid),
        rewind_can_undo: |s| rewind::can_undo_session(s),
        rewind_can_redo: |s| rewind::can_redo_session(s),
        rewind_undo_last: |s, tx| rewind::undo_last(s, tx),
        rewind_redo_revert: |s, tx| rewind::redo_revert(s, tx),
        rewind_undo_rewind: |s, undo, tx| rewind::undo_rewind(s, undo, tx),
        rewind_revert_settled: |s, sid, attempt, res| rewind::revert_settled(s, sid, attempt, res),
        rewind_revert_timeouts: |s, tx| rewind::revert_timeouts(s, tx),
        rewind_commit_staged: |s, sid| rewind::commit_staged_revert(s, sid),
        rewind_toggle_menu: |s, sid, mid, tx| rewind::toggle_message_menu(s, sid, mid, tx),
        rewind_close_menu: |s| rewind::close_message_menu(s),
        rewind_landed: |s, ty, data, sid| rewind::landed(s, ty, data, sid),
        rewind_read_sessions: |s| rewind::read_sessions(s),
        rewind_inbox_changed: |s, sid| rewind::inbox_changed(s, sid),
        rewind_user_actions: rewind::user_actions::<App>,
        rewind_user_actions_version: |s, sid, id| rewind::user_actions_version(s, sid, id),
        rewind_message_items: |s, sid, mid, menu| rewind::message_items(s, sid, mid, menu),
        rewind_run_message_item: |s, sid, mid, id, tx| rewind::run_message_item(s, sid, mid, id, tx),
        rewind_recall_on_limit: |s, sid, data| rewind::limit_recall::recall_on_limit(s, sid, data),
        rewind_recall_recent_limit: |s, sid| rewind::limit_recall::recall_recent_limit(s, sid),
    }
}

fn ensure_slot<T: Default + 'static>(s: &mut App, handle: &'static Slot<T>) {
    if s.kernel.slots.try_untracked(handle).is_none() { s.kernel.slots.insert(handle, T::default()); }
}

fn init_state_impl(s: &mut App) {
    ensure_slot::<MessageNav>(s, &MESSAGE_NAV);
    ensure_slot::<JumpState>(s, &JUMP);
    ensure_slot::<ForkState>(s, &FORK);
    ensure_slot::<RewindState>(s, &REWIND);
}

#[inline]
fn eager_module() -> HistoryModule {
    static MOD: OnceLock<HistoryModule> = OnceLock::new();
    *MOD.get_or_init(build_module)
}

/// Synchronously initializes history slots on native desktop and unsplit `-Dev` builds.
pub(crate) fn init_eager(s: &mut App) {
    (eager_module().init_state)(s);
    s.kernel.slots.get_or_default_mut_untracked(&HISTORY_SPLIT).phase = LoadPhase::Initialized;
}

#[inline]
pub(crate) fn ready_module(_s: &App) -> Option<HistoryModule> { Some(eager_module()) }

pub(crate) fn unpack_if(s: &mut App, id: Option<String>) {
    if let Some(id) = id { s.unpack_all_cold(&id); }
}

fn render_ready_overlay(s: &App, cx: &Cx<App>, m: HistoryModule, which: HistoryOverlay) -> Vec<El> {
    match which {
        HistoryOverlay::Fork if s.kernel.slots.get(&FORK).is_open() => (m.fork_view)(s, &crate::palette::pal(s.dark(cx)), cx).into(),
        HistoryOverlay::Jump if s.kernel.slots.get(&JUMP).open() => (m.jump_view)(s, &crate::palette::pal(s.dark(cx)), cx).into(),
        HistoryOverlay::Fork | HistoryOverlay::Jump => Vec::new(),
    }
}

/// Renders the Fork or Jump dialog directly when loaded.
pub(crate) fn render_overlay(s: &App, cx: &Cx<App>, which: HistoryOverlay) -> Vec<El> {
    render_ready_overlay(s, cx, eager_module(), which)
}

/// Polls the lazy `history` loader slot on native desktop before checking revert timeouts.
///
/// Reuses the existing `"history.rewind"` schedule entry (`SKIP_QUIET`, not `SKIP_HISTORY_QUIET`)
/// so `tick::poll`'s `FAST_EXIT_KNOWN_UNFLAGGED` certification stays valid without new system IDs.
pub(crate) fn poll_rewind(s: &mut App, tx: &mut Tx) -> bool {
    (eager_module().rewind_revert_timeouts)(s, tx)
}
