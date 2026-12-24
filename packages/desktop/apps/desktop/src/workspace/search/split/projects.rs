//! `Copy` vtable and split dispatch entrypoints for `opencode-feature-projects` across
//! `#[rune::split("project_switcher")]` (project management and session import) and
//! `#[rune::split("remote_picker")]` (remote directory picker, project dialog, and
//! `ProjectsJob::{Remote, Local}`).
//!
//! On native desktop, every entrypoint resolves [`eager_module`] synchronously in zero frames.

#![deny(unsafe_code)]

use opencode_feature_projects::remote_picker::{OnCancel, OnPick};
use opencode_feature_projects::{FileDialogDone, FolderDialogDone, ProjectsJob};
use opencode_kit::servers::ServerKey;
use rune::{FileDialogOptions, Tx};

use super::{eager_module, ready_module};
use crate::App;

pub(super) type PickRemoteFn = fn(&mut App, &ServerKey, String, &mut Tx, OnPick, Option<OnCancel>);

/// Plain-function-pointer sub-vtable returned inside `ProjectSwitcherModule` on native desktop
/// (and inside the eager `SwitcherModule`).
#[derive(Clone, Copy)]
pub(super) struct ProjectsVtable {
    pub(super) pick_remote: PickRemoteFn,
    pub(super) open_project_dialog: fn(&mut App, bool, &mut Tx),
    pub(super) import_session: fn(&mut App, &str, &mut Tx),
    pub(super) hide_project: fn(&mut App, &str, &mut Tx),
    pub(super) close_project: fn(&mut App, &ServerKey, &str, &mut Tx),
    pub(super) open_project_settings: fn(&mut App, &ServerKey, &str, &mut Tx),
    pub(super) toggle_home_project: fn(&mut App, &str, &mut Tx),
    pub(super) clear_home_project: fn(&mut App, &mut Tx),
    pub(super) spawn_job: fn(&mut App, ProjectsJob),
    pub(super) open_folder_dialog: fn(FileDialogOptions, &mut Tx, FolderDialogDone),
    pub(super) open_file_dialog: fn(FileDialogOptions, &mut Tx, FileDialogDone),
    pub(super) before_open_project_dialog: fn(&mut App) -> bool,
    pub(super) open_settings_project: fn(&mut App, &str, &mut Tx),
}

pub(super) fn build_vtable() -> ProjectsVtable {
    ProjectsVtable {
        pick_remote: |s, server, title, tx, on_pick, on_cancel| {
            opencode_feature_projects::remote_picker::pick_settling(s, server, title, tx, on_pick, on_cancel);
        },
        open_project_dialog: |s, stay_in_settings, tx| {
            if stay_in_settings {
                opencode_feature_projects::open_project_dialog_in_settings(s, tx);
            } else {
                opencode_feature_projects::open_project_dialog(s, tx);
            }
        },
        import_session: |s, dir, tx| opencode_feature_projects::import::import_session(s, dir, tx),
        hide_project: crate::projects::hide_project_impl,
        close_project: crate::projects::close_project_impl,
        open_project_settings: crate::projects::open_project_settings_impl,
        toggle_home_project: |s, id, tx| opencode_feature_projects::toggle_home_project(s, id, tx),
        clear_home_project: |s, tx| opencode_feature_projects::clear_home_project(s, tx),
        spawn_job: crate::projects::spawn_job_impl,
        open_folder_dialog: crate::projects::open_folder_dialog_impl,
        open_file_dialog: crate::projects::open_file_dialog_impl,
        before_open_project_dialog: crate::projects::before_open_project_dialog_impl,
        open_settings_project: crate::projects::open_settings_project_impl,
    }
}

pub(crate) fn pick_remote_dir(
    s: &mut App,
    server: &ServerKey,
    title: String,
    on_pick: OnPick,
    on_cancel: Option<OnCancel>,
    tx: &mut Tx,
) {
    (eager_module().projects.pick_remote)(s, server, title, tx, on_pick, on_cancel);
}

pub(crate) fn open_project_dialog(s: &mut App, stay_in_settings: bool, tx: &mut Tx) {
    (eager_module().projects.open_project_dialog)(s, stay_in_settings, tx);
}

pub(crate) fn import_session(s: &mut App, directory: &str, tx: &mut Tx) {
    (eager_module().projects.import_session)(s, directory, tx);
}

pub(crate) fn hide_project(s: &mut App, id: &str, tx: &mut Tx) {
    (eager_module().projects.hide_project)(s, id, tx);
}

pub(crate) fn close_project(s: &mut App, server: &ServerKey, id: &str, tx: &mut Tx) {
    (eager_module().projects.close_project)(s, server, id, tx);
}

pub(crate) fn open_project_settings(s: &mut App, server: &ServerKey, id: &str, tx: &mut Tx) {
    (eager_module().projects.open_project_settings)(s, server, id, tx);
}

pub(crate) fn toggle_home_project(s: &mut App, id: &str, tx: &mut Tx) {
    (eager_module().projects.toggle_home_project)(s, id, tx);
}

pub(crate) fn clear_home_project(s: &mut App, tx: &mut Tx) {
    (eager_module().projects.clear_home_project)(s, tx);
}

pub(crate) fn spawn_projects_job(s: &mut App, job: ProjectsJob) {
    if let Some(m) = ready_module(s) {
        (m.projects.spawn_job)(s, job);
    }
}

pub(crate) fn open_folder_dialog(s: &mut App, options: FileDialogOptions, tx: &mut Tx, on_done: FolderDialogDone) {
    if let Some(m) = ready_module(s) {
        (m.projects.open_folder_dialog)(options, tx, on_done);
    } else {
        on_done(s, Ok(None), tx);
    }
}

pub(crate) fn open_file_dialog(s: &mut App, options: FileDialogOptions, tx: &mut Tx, on_done: FileDialogDone) {
    if let Some(m) = ready_module(s) {
        (m.projects.open_file_dialog)(options, tx, on_done);
    } else {
        on_done(s, Ok(None), tx);
    }
}

pub(crate) fn before_open_project_dialog(s: &mut App) -> bool {
    ready_module(s).is_some_and(|m| (m.projects.before_open_project_dialog)(s))
}

pub(crate) fn open_settings_project(s: &mut App, dir: &str, tx: &mut Tx) {
    if let Some(m) = ready_module(s) {
        (m.projects.open_settings_project)(s, dir, tx);
    }
}

pub(crate) fn poll_projects(_s: &mut App, _tx: &mut Tx) -> bool {
    false
}

