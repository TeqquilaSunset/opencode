//! Lazy app split boundary (`#[rune::split("switcher")]`) for `opencode-feature-switcher`
//! (Search / Command Palette and session search index driver). The Project / Worktree switcher
//! (`Target::Project`, `opencode_feature_switcher::project`) and project-management / session-import
//! entrypoints (`ProjectsVtable`) live in `#[rune::split("project_switcher")]` via `project_split`,
//! and the Remote Server Directory Picker (`Target::RemotePicker`, `open_project_dialog`, and
//! `ProjectsJob::{Remote, Local}`) lives in `#[rune::split("remote_picker")]` via `remote_split`.
//!
//! `SessionSearch` (invalidation/version), `encode`, `parse_session_id`, `snippet_line_parts`,
//! overlay/command IDs, and mode/pick types stay in the main module. `SWITCHER`, `PROJECT_SWITCHER`,
//! `HOME_STATE`, and `REMOTE_PICKER` stay registered at startup (like `CONNECT` / `SETTINGS_*`)
//! for existing direct `StateSlots::get` readers; `PALETTE_COMMANDS_CACHE` and
//! `REMOTE_SEEDS_CACHE` insert lazily on chunk init, and no `dyn SwitcherHost` /
//! `dyn ProjectSwitcherHost` vtable is referenced from the main module. Native and unsplit `-Dev`
//! native builds return the eager `Copy` vtable synchronously in zero frames.

#![deny(unsafe_code)]

mod projects;

use std::sync::OnceLock;

use opencode_feature_switcher::project;
use opencode_feature_switcher::{Scope, SwitcherMode};
use opencode_kernel::Slot;
use opencode_kit::servers::ServerKey;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, KeyEvent, Tx, Waker};
use session_view::palette::Pal;

pub(crate) use projects::{
    before_open_project_dialog, clear_home_project, close_project, hide_project, import_session,
    open_file_dialog, open_folder_dialog, open_project_dialog, open_project_settings,
    open_settings_project, pick_remote_dir, poll_projects, spawn_projects_job, toggle_home_project,
};

use super::project_switcher::PROJECT_SWITCHER;
use super::switcher::SWITCHER;
use crate::App;
use crate::surfaces::split::LoadPhase;

/// Per-window split slot and pending open state for the `switcher` split chunk (`0` new `App` fields).
pub(crate) static SWITCHER_SPLIT: Slot<SwitcherSplit> = Slot::new_untracked_mut();

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target { Switcher, Project, RemotePicker }

pub(crate) enum ProjectAction<'a> {
    Toggle, Worktrees(&'a str), WorktreeDialog { project: &'a str, omit: String }, DrillWorktrees(&'a str), GitLocation(bool),
}

type FindSessionsFn = fn(&App, Scope, &str, usize) -> Vec<(i32, i64, Box<str>)>;

/// `Copy` vtable of plain function pointers returned across `#[rune::split("switcher")]`.
#[derive(Clone, Copy)]
pub(crate) struct SwitcherModule {
    init_state: fn(&mut App),
    open_now: fn(&mut App, Target),
    open_mode: fn(&mut App, SwitcherMode, &mut Tx),
    close: fn(&mut App, bool, Target),
    close_with_tx: fn(&mut App, bool, &mut Tx, Target),
    key: fn(&mut App, &KeyEvent, &mut Tx, Target) -> bool,
    render: fn(&App, &Pal, &Cx<App>, Target) -> Vec<El>,
    project_action: fn(&mut App, ProjectAction<'_>, &mut Tx),
    restore_replied: fn(&mut App, String, bool, &str, &mut Tx),
    poll: fn(&mut App, &mut Tx, bool) -> bool,
    poll_project: fn(&mut App) -> bool,
    poll_session_search: fn(&mut App, f64, &mut Tx) -> bool,
    rest_session_search: fn(&mut App),
    find_sessions: FindSessionsFn,
    session_search_building: fn(&App) -> bool,
    projects: projects::ProjectsVtable,
}

/// Per-window loader slot, deferred open request, and wake state stored in [`SWITCHER_SPLIT`].
pub(crate) struct SwitcherSplit {
    #[allow(dead_code)]
    slot: SplitSlot<SwitcherModule>,
    waker: Option<Waker>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for SwitcherSplit {
    fn default() -> Self {
        Self {
            slot: slot(load_switcher_module), waker: None, phase: LoadPhase::Idle,
        }
    }
}

#[rune::split("switcher")]
pub(crate) async fn load_switcher_module() -> SwitcherModule {
    build_module()
}

fn open_mode_impl(s: &mut App, mode: SwitcherMode, tx: &mut Tx) {
    match mode {
        SwitcherMode::All => opencode_feature_switcher::open_file_search(s, tx),
        SwitcherMode::Sessions => opencode_feature_switcher::open_session_search(s, tx),
        SwitcherMode::Commands => opencode_feature_switcher::open_command_search(s, tx),
        SwitcherMode::QuickOpen => opencode_feature_switcher::open_quick_open(s, tx),
        SwitcherMode::Archived => opencode_feature_switcher::open_archived_search(s, tx),
    }
}

fn project_action_impl(s: &mut App, action: ProjectAction<'_>, tx: &mut Tx) {
    match action {
        ProjectAction::Toggle => project::toggle(s, tx),
        ProjectAction::Worktrees(id) => project::open_worktrees(s, id, tx),
        ProjectAction::WorktreeDialog { project: id, omit } => project::open_worktree_dialog(s, id, omit, tx),
        ProjectAction::DrillWorktrees(id) => project::drill_worktrees(s, id, tx),
        ProjectAction::GitLocation(base) => project::open_git_location(s, base, tx),
    }
}

fn build_module() -> SwitcherModule {
    SwitcherModule {
        init_state: init_state_impl,
        open_now: |s, t| match t {
            Target::Switcher => opencode_feature_switcher::open(s),
            Target::Project => project::open(s),
            Target::RemotePicker => {}
        },
        open_mode: open_mode_impl,
        close: |s, r, t| match t {
            Target::Switcher => opencode_feature_switcher::close(s, r),
            Target::Project => project::close(s, r),
            Target::RemotePicker => {}
        },
        close_with_tx: |s, r, tx, t| match t {
            Target::Switcher => opencode_feature_switcher::close_with_tx(s, r, tx),
            Target::Project => project::close_with_tx(s, r, tx),
            Target::RemotePicker => {}
        },
        key: |s, ev, tx, t| match t {
            Target::Switcher => opencode_feature_switcher::key(s, ev, tx),
            Target::Project => project::key(s, ev, tx),
            Target::RemotePicker => false,
        },
        render: |s, p, cx, t| match t {
            Target::Switcher => opencode_feature_switcher::view(s, p, cx).into(),
            Target::Project => project::view(s, p, cx).into(),
            Target::RemotePicker => Vec::new(),
        },
        project_action: project_action_impl,
        restore_replied: |s, id, ok, why, tx| opencode_feature_switcher::restore_replied(s, id, ok, why, tx),
        poll: |s, tx, local| opencode_feature_switcher::poll(s, tx, local),
        poll_project: |s| project::poll(s),
        poll_session_search: |s, now, tx| opencode_feature_switcher::poll_session_search(s, now, tx),
        rest_session_search: |s| opencode_feature_switcher::rest_session_search(s),
        find_sessions: |s, scope, q, limit| opencode_feature_switcher::find_sessions(s, scope, q, limit),
        session_search_building: |s| opencode_feature_switcher::session_search_building(s),
        projects: projects::build_vtable(),
    }
}

fn init_state_impl(s: &mut App) {
    super::switcher::init_caches(s);
    if let Some(waker) = s.kernel.slots.try_untracked(&SWITCHER_SPLIT).and_then(|st| st.waker.clone()) {
        s.kernel.slots.get_mut(&SWITCHER).set_waker(waker);
    }
}

fn set_archived_on_impl(s: &mut App, active: &ServerKey, server: &ServerKey, id: &str, archived: Option<i64>) {
    opencode_feature_switcher::SwitcherHost::switcher_mut(s).set_archived_on(
        active,
        server,
        id,
        archived,
        crate::servers::runtime::same_peer_key,
    );
}

#[inline]
pub(super) fn eager_module() -> SwitcherModule { static MOD: OnceLock<SwitcherModule> = OnceLock::new(); *MOD.get_or_init(build_module) }

/// Wires the window waker (and, on native desktop, a `jobs.poll`-backed poll wake so chunk
/// completion and deadlines run even when `switcher.poll` is gated by `SKIP_SWITCHER_IDLE`).
pub(crate) fn setup_waker(s: &mut App, w: Waker) {
    rune::split::set_stale_build_waker(w.clone());
    {
        let st = s.kernel.slots.get_or_default_mut_untracked(&SWITCHER_SPLIT);
        st.waker = Some(w.clone());
        st.slot.set_waker(w);
        (eager_module().init_state)(s);
        s.kernel.slots.get_or_default_mut_untracked(&SWITCHER_SPLIT).phase = LoadPhase::Initialized;
    }
}

#[inline]
pub(crate) fn ready_module(_s: &App) -> Option<SwitcherModule> { Some(eager_module()) }

pub(super) fn direct_open(s: &App, target: Target) -> bool {
    match target {
        Target::Switcher => s.kernel.slots.get(&SWITCHER).is_open(),
        Target::Project => s.kernel.slots.get(&PROJECT_SWITCHER).is_open(),
        Target::RemotePicker => s.kernel.slots.get(&crate::projects::REMOTE_PICKER).is_open(),
    }
}

pub(crate) fn is_open(s: &App, target: Target) -> bool {
    direct_open(s, target)
}

pub(crate) fn render(s: &App, cx: &mut Cx<App>, target: Target) -> Vec<El> {
    if target == Target::RemotePicker {
        return if direct_open(s, target) {
            opencode_feature_projects::remote_picker::view::view::<App>(s, &crate::palette::pal(s.dark(cx)), cx)
        } else {
            Vec::new()
        };
    }
    if let Some(m) = ready_module(s) {
        return if direct_open(s, target) { (m.render)(s, &crate::palette::pal(s.dark(cx)), cx, target) } else { Vec::new() };
    }
    Vec::new()
}

pub(crate) fn dismiss(s: &mut App, tx: &mut Tx, target: Target) {
    tx.instant();
    if target == Target::RemotePicker {
        opencode_feature_projects::remote_picker::close(s, tx);
        return;
    }
    (eager_module().close_with_tx)(s, true, tx, target);
}

pub(crate) fn open_now(s: &mut App, target: Target) {
    if target == Target::RemotePicker { return; }
    (eager_module().open_now)(s, target);
}

pub(crate) fn open_mode(s: &mut App, mode: SwitcherMode, tx: &mut Tx) {
    (eager_module().open_mode)(s, mode, tx);
}

pub(crate) fn close(s: &mut App, restore: bool, target: Target) {
    if target == Target::RemotePicker {
        opencode_feature_projects::remote_picker::close(s, &mut Tx::default());
        return;
    }
    (eager_module().close)(s, restore, target);
}

pub(crate) fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx, target: Target) -> bool {
    if target == Target::RemotePicker {
        return opencode_feature_projects::remote_picker::overlay_key(s, ev, tx);
    }
    (eager_module().key)(s, ev, tx, target)
}

pub(crate) fn project_action(s: &mut App, action: ProjectAction<'_>, tx: &mut Tx) {
    (eager_module().project_action)(s, action, tx);
}

pub(crate) fn switcher_restore_replied(s: &mut App, id: String, ok: bool, why: &str, tx: &mut Tx) { if let Some(m) = ready_module(s) { (m.restore_replied)(s, id, ok, why, tx); } }

/// Updates cached search-session copies when an archive rollback runs; no-op while the split
/// `switcher` chunk is unloaded (`SWITCHER.loaded` and `SWITCHER.remotes` are still empty).
pub(crate) fn set_archived_on(s: &mut App, active: &ServerKey, server: &ServerKey, id: &str, archived: Option<i64>) {
    set_archived_on_impl(s, active, server, id, archived);
}

pub(crate) fn poll_switcher(s: &mut App, tx: &mut Tx, local_answers: bool) -> bool {
    (eager_module().poll)(s, tx, local_answers)
}

pub(crate) fn poll_session_search(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    (eager_module().poll_session_search)(s, now, tx)
}

pub(crate) fn rest_session_search(s: &mut App) { if let Some(m) = ready_module(s) { (m.rest_session_search)(s); } }

pub(crate) fn find_sessions(s: &App, scope: Scope, q: &str, limit: usize) -> Vec<(i32, i64, Box<str>)> {
    (eager_module().find_sessions)(s, scope, q, limit)
}

pub(crate) fn session_search_building(s: &App) -> bool {
    (eager_module().session_search_building)(s)
}

pub(crate) fn poll_project_switcher(s: &mut App) -> bool {
    ready_module(s).is_some_and(|m| (m.poll_project)(s))
}
