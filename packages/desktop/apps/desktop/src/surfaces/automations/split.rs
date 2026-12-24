//! Native desktop host adapter (`#[rune::split("automations")]`) for
//! `opencode-feature-automations`.
//!
//! Lightweight constants (`CLOCK`, `DELETE_OVERLAY_ID`, `edit::OVERLAY_ID`) and
//! `format::pending_trigger_label` remain in the main module. On native desktop, `AUTOMATIONS`
//! is inserted into `StateSlots` only once this chunk loads so `State`, `State::default`, and its
//! drop glue stay out of the app module. On native desktop,
//! [`ready_module`] returns the eagerly built `Copy` vtable synchronously in zero frames.

use std::sync::OnceLock;

use opencode_feature_automations::{State, cancel_delete, delete_dialog, edit, source, view};
use opencode_kernel::Slot;
use opencode_kit::servers::ServerKey;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, Tx, Waker};
use session_view::palette::Pal;


use super::adapter::AUTOMATIONS;
use crate::App;
use crate::surfaces::split::LoadPhase;

/// Per-window split slot and load state for the `automations` split chunk (`0` new `App` fields).
pub(crate) static AUTOMATIONS_SPLIT: Slot<AutomationsSplit> = Slot::new_untracked_mut();

/// `Copy` vtable of plain function pointers returned across `#[rune::split("automations")]`.
#[derive(Clone, Copy)]
pub(crate) struct AutomationsModule {
    init_state: fn(&mut App),
    poll_source: fn(&mut App, f64, &mut Tx) -> bool,
    render_page: fn(&App, &Pal, [f32; 2]) -> El,
    render_delete_dialog: fn(&App, &Pal, &Cx<App>) -> Vec<El>,
    render_edit_dialog: fn(&App, &Pal, &Cx<App>) -> Vec<El>,
    cancel_delete: fn(&mut App, &mut Tx),
    close_edit: fn(&mut App, &mut Tx),
    delete_modal_open: fn(&App) -> bool,
    edit_modal_open: fn(&App) -> bool,
    toggle: fn(&mut App, &mut Tx),
    open: fn(&mut App, &mut Tx),
    open_by_id: fn(&mut App, &str, &mut Tx),
    forget_server: fn(&mut App, &ServerKey, bool),
    invalidate_commands: fn(&mut App, &ServerKey, Option<&str>, bool),
}

/// Per-window loader slot and pending selection stored in [`AUTOMATIONS_SPLIT`].
pub(crate) struct AutomationsSplit {
    #[allow(dead_code)]
    slot: SplitSlot<AutomationsModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for AutomationsSplit {
    fn default() -> Self {
        Self {
            slot: slot(load_automations_module),
            phase: LoadPhase::Idle,
        }
    }
}

impl AutomationsSplit {
    pub(crate) fn set_waker(&mut self, waker: Waker) {
        self.slot.set_waker(waker);
    }

}

#[rune::split("automations")]
pub(crate) async fn load_automations_module() -> AutomationsModule {
    build_module()
}

fn build_module() -> AutomationsModule {
    AutomationsModule {
        init_state: init_state_impl,
        poll_source: |s, now, tx| source::poll(s, now, tx),
        render_page: view::page::<App>,
        render_delete_dialog: delete_dialog::view::<App>,
        render_edit_dialog: edit::view::<App>,
        cancel_delete: |s, tx| {
            cancel_delete(s, tx);
        },
        close_edit: |s, tx| {
            edit::close(s, tx);
        },
        delete_modal_open: |s| opencode_feature_automations::delete_modal_open(s),
        edit_modal_open: |s| opencode_feature_automations::edit_modal_open(s),
        toggle: |s, tx| opencode_feature_automations::toggle(s, tx),
        open: |s, tx| opencode_feature_automations::open(s, tx),
        open_by_id: |s, id, tx| opencode_feature_automations::open_by_id(s, id, tx),
        forget_server: |s, server, permanent| source::forget_server(s, server, permanent),
        invalidate_commands: |s, server, dir, refresh| {
            source::invalidate_commands(s, server, dir, refresh);
        },
    }
}

fn init_state_impl(s: &mut App) {
    if s.kernel.slots.try_untracked(&AUTOMATIONS).is_none() {
        s.kernel.slots.insert(&AUTOMATIONS, State::default());
    }
}

#[inline]
fn eager_module() -> AutomationsModule {
    static MOD: OnceLock<AutomationsModule> = OnceLock::new();
    *MOD.get_or_init(build_module)
}

/// Synchronously initializes `AUTOMATIONS` state on native desktop and unsplit `-Dev` builds.
pub(crate) fn init_eager(s: &mut App) {
    (eager_module().init_state)(s);
    s.kernel
        .slots
        .get_or_default_mut_untracked(&AUTOMATIONS_SPLIT)
        .phase = LoadPhase::Initialized;
}

#[inline]
pub(crate) fn ready_module(_s: &App) -> Option<AutomationsModule> {
    Some(eager_module())
}

/// Combined tick handler for `"automations.poll"`.
pub(crate) fn poll_system(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    {
        (eager_module().poll_source)(s, now, tx)
    }
}

/// Renders the Automations screen directly on native.
pub(crate) fn render_page(s: &App, p: &Pal, panel_sz: [f32; 2]) -> El {
    {
        (eager_module().render_page)(s, p, panel_sz)
    }
}

pub(crate) fn render_delete_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    ready_module(s).map_or_else(Vec::new, |m| {
        (m.render_delete_dialog)(s, &crate::palette::pal(s.dark(cx)), cx)
    })
}

pub(crate) fn render_edit_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    ready_module(s).map_or_else(Vec::new, |m| {
        (m.render_edit_dialog)(s, &crate::palette::pal(s.dark(cx)), cx)
    })
}

pub(crate) fn dismiss_delete_overlay(s: &mut App, tx: &mut Tx) {
    if let Some(m) = ready_module(s) {
        (m.cancel_delete)(s, tx);
    }
}

pub(crate) fn dismiss_edit_overlay(s: &mut App, tx: &mut Tx) {
    if let Some(m) = ready_module(s) {
        (m.close_edit)(s, tx);
    }
}

pub(crate) fn delete_modal_open(s: &App) -> bool {
    ready_module(s).is_some_and(|m| (m.delete_modal_open)(s))
}

pub(crate) fn edit_modal_open(s: &App) -> bool {
    ready_module(s).is_some_and(|m| (m.edit_modal_open)(s))
}

pub(crate) fn toggle(s: &mut App, tx: &mut Tx) {
    (eager_module().toggle)(s, tx);
}

pub(crate) fn open(s: &mut App, tx: &mut Tx) {
    (eager_module().open)(s, tx);
}

pub(crate) fn open_by_id(s: &mut App, id: &str, tx: &mut Tx) {
    (eager_module().open_by_id)(s, id, tx);
}

pub(crate) fn forget_server(s: &mut App, server: &ServerKey, permanent: bool) {
    (eager_module().forget_server)(s, server, permanent);
}

pub(crate) fn invalidate_commands(
    s: &mut App,
    server: &ServerKey,
    directory: Option<&str>,
    refresh_list: bool,
) {
    if let Some(m) = ready_module(s) {
        (m.invalidate_commands)(s, server, directory, refresh_list);
    }
}

