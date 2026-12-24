//! Shared native desktop host adapter (`#[rune::split("session_overlays")]`) for
//! `view::tab_preview`, `todos`, `tool_open`, and `agent_rows`.
//!
//! Frame-0 state and `O(1)` fast paths stay eager in the app module: `Preview` / `TAB_PREVIEW_POPUP`,
//! `TODO_TICKS` / `Status` / `Todo` / `current`, `AGENT_ROWS` / `Live` / `Run` / `step_of` /
//! `step_of_summary`, `tool_open::relative`, and lightweight unloaded pill/button shells (so cached
//! timeline rows and `pills_region` never drop buttons or memoize empty counts across chunk load).
//! All `<App as TabPreviewHost>`, `<App as TodosHost>`, and `<App as AgentRowsHost>` coercions,
//! `opencode-feature-tab-preview` hover/card logic, `opencode-feature-timeline-extras` todo and
//! agent-row animations/transitions/polls/plan cache, and `tool_open`'s diff-anchor parsing,
//! snapshot destination resolution, file-actions popup, and side-pane opener sit behind this chunk.
//! On native desktop, [`eager_module`] returns the `Copy` vtable
//! synchronously in zero frames via `OnceLock`.

// deny instead of forbid: split expands #[rune::split] with #[allow(unsafe_code)].
#![deny(unsafe_code)]

mod vtable;

use std::sync::Arc;
use std::sync::OnceLock;

use opencode_feature_timeline_extras::todos::Todo;
use opencode_kernel::Slot;
use opencode_ui::palette::Pal;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, Transition, Tx, Waker, el};
use session_view::ChangedFile;
use vtable::SessionOverlaysModule;

use crate::pill_menu::PillMenu;
use crate::surfaces::split::LoadPhase;
use crate::tool_open::Target;
use crate::{App, Route};

/// Per-window split slot and deferred interaction state (`0` new `App` fields).
pub(super) static SESSION_OVERLAYS_SPLIT: Slot<SessionOverlaysSplit> = Slot::new_untracked_mut();


/// Per-window loader slot and lazy coordination state stored in [`SESSION_OVERLAYS_SPLIT`].
pub(super) struct SessionOverlaysSplit {
    #[allow(dead_code)]
    slot: SplitSlot<SessionOverlaysModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for SessionOverlaysSplit {
    fn default() -> Self {
        Self {
            slot: slot(loader::load_session_overlays_module),
            phase: LoadPhase::Idle,
        }
    }
}

mod loader {
    use super::vtable::{SessionOverlaysModule, build_module};

    #[rune::split("session_overlays")]
    pub(super) async fn load_session_overlays_module() -> SessionOverlaysModule {
        build_module()
    }
}

#[inline]
pub(crate) fn eager_module() -> SessionOverlaysModule {
    static MOD: OnceLock<SessionOverlaysModule> = OnceLock::new();
    *MOD.get_or_init(vtable::build_module)
}

/// Wires the window waker (and, on native desktop, a coalesced `App::deliverer` wake so chunk
/// completion and retry/timeout deadlines run even while `tab_preview.poll`,
/// `timeline_extras.todos`, and `timeline_extras.agent_rows` are gated by `SKIP_QUIET` /
/// `SKIP_TIMELINE_QUIET`).
pub(crate) fn setup_waker(s: &mut App, w: Waker) {
    {
        rune::split::set_stale_build_waker(w.clone());
        let st = s.kernel.slots.get_or_default_mut_untracked(&SESSION_OVERLAYS_SPLIT);
        st.slot.set_waker(w);
        st.phase = LoadPhase::Initialized;
    }
}

// ---------------------------------------------------------------------------------------------
// Tab preview

pub(crate) fn tab_preview_poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    {
        (eager_module().tp_poll)(s, now, tx)
    }
}

pub(crate) fn tab_preview_view(s: &App, p: &Arc<Pal>, cx: &mut Cx<App>) -> Option<El> {
    {
        (eager_module().tp_view)(s, p, cx)
    }
}

pub(crate) fn tab_preview_scroll_wheel(s: &mut App, tx: &mut Tx) {
    (eager_module().tp_scroll_wheel)(s, tx);
}

pub(crate) fn tab_preview_pointer_moved(s: &App, at: [f32; 2], tx: &mut Tx) {
    (eager_module().tp_pointer_moved)(s, at, tx);
}

pub(crate) fn tab_preview_pointer_pressed(s: &mut App, tx: &mut Tx) {
    (eager_module().tp_pointer_pressed)(s, tx);
}

pub(crate) fn tab_preview_hover(s: &mut App, id: &str, inside: bool, tx: &mut Tx) {
    (eager_module().tp_hover)(s, id, inside, tx);
}

pub(crate) fn tab_preview_hover_at(s: &mut App, id: &str, anchor: &str, inside: bool, tx: &mut Tx) {
    (eager_module().tp_hover_at)(s, id, anchor, inside, tx);
}

pub(crate) fn tab_preview_clear(s: &mut App, tx: &mut Tx) {
    (eager_module().tp_clear)(s, tx);
}

pub(crate) fn tab_previewed_tab(s: &App) -> Option<&str> {
    {
        (eager_module().tp_previewed_tab)(s)
    }
}

// ---------------------------------------------------------------------------------------------
// Todos

pub(super) fn todos_shown(s: &App, id: &str) -> Vec<Todo> {
    {
        (eager_module().todos_shown)(s, id)
    }
}

pub(super) fn todos_rest(s: &App, keep: &dyn Fn(&str) -> bool) {
    (eager_module().todos_rest)(s, keep);
}

pub(super) fn todos_close(s: &mut App) {
    (eager_module().todos_close)(s);
}


pub(super) fn todos_sync(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    {
        (eager_module().todos_sync)(s, now, tx)
    }
}

pub(super) fn todos_pill(s: &App, p: &Pal, id: &str) -> Option<El> {
    {
        (eager_module().todos_pill)(s, p, id)
    }
}

pub(super) fn todos_panel(s: &App, p: &Pal, id: &str) -> Option<El> {
    {
        (eager_module().todos_panel)(s, p, id)
    }
}

fn dismiss_todos_scrim() -> El {
    el().key("todo-dismiss")
        .a11y_hidden()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .transition(Transition::none())
        .on_background_press(|s: &mut App, tx: &mut Tx| {
            tx.instant();
            dismiss_todos(s);
        })
}

fn render_ready_todos_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    let p = &crate::palette::pal(s.dark(cx));
    if let Route::Session { id, .. } = &*s.route
        && let Some(panel) = super::panel(s, p, id)
    {
        vec![dismiss_todos_scrim(), panel]
    } else {
        Vec::new()
    }
}

pub(super) fn todos_overlay_is_open(s: &App) -> bool {
    {
        matches!(*s.route, Route::Session { .. }) && crate::pill_menu::is_open(s, PillMenu::Todos)
    }
}

pub(super) fn render_todos_overlay(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    {
        render_ready_todos_overlay(s, cx)
    }
}

pub(super) fn todos_escape_active(s: &App) -> bool {
    crate::pill_menu::is_open(s, PillMenu::Todos)
}

pub(super) fn dismiss_todos(s: &mut App) {
    crate::pill_menu::close(s, PillMenu::Todos);
}

// ---------------------------------------------------------------------------------------------
// Tool open

pub(crate) fn tool_step_target(s: &App, id: &str) -> Option<Target> {
    {
        (eager_module().tool_step_target)(s, id)
    }
}

pub(crate) fn press_tool_step(s: &mut App, id: &str, tx: &mut Tx) {
    (eager_module().tool_press_step)(s, id, tx);
}

pub(crate) fn open_tool_step(s: &mut App, step: &str, target: Target, tx: &mut Tx) {
    (eager_module().tool_open_step)(s, step, target, tx);
}

pub(crate) fn open_file_actions(
    s: &mut App,
    session: &str,
    anchor: &str,
    file: &ChangedFile,
    tx: &mut Tx,
) {
    (eager_module().tool_open_file_actions)(s, session, anchor, file, tx);
}

pub(crate) fn dismiss_tool_step(s: &mut App, tx: &mut Tx) -> bool {
    {
        (eager_module().tool_dismiss_step)(s, tx)
    }
}

pub(crate) fn has_pending_tool_open(s: &App) -> bool {
    {
        let _app = s;
        false
    }
}

pub(crate) fn cancel_pending_tool_open(s: &mut App, tx: &mut Tx) -> bool {
    {
        let _unused = (s, tx);
        false
    }
}

// ---------------------------------------------------------------------------------------------
// Agent rows

