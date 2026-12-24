//! Bounded pending-action queue and deferred enqueue wrappers for `workspace_code`.

use std::rc::Rc;

use opencode_feature_files::ReplyFileClick;
use opencode_feature_review::{Anchor, ChangeMode};
use rune::{Mods, PointerButton, Tx};
use rune_kit::diff::DiffMode;

use super::{enqueue, focus_pending_custom_diff, ready_module};
use crate::App;
use crate::surfaces::review;
use crate::surfaces::split::{ActionOrigin, try_handle_immediate_link};

#[allow(dead_code)]
pub(super) enum PendingWorkspaceAction {
    EnsureWorkspaceFiles { origin: ActionOrigin, sid: String },
    RefreshWorkspaceTree { origin: ActionOrigin, sid: String, force: bool },
    ToggleWorkspaceDir { origin: ActionOrigin, dir_path: String },
    EnsureFileLoaded { origin: ActionOrigin, sid: String, path: String },
    ReloadFile { origin: ActionOrigin, sid: String, path: String },
    ReadFile { origin: ActionOrigin, sid: String, path: String, force: bool },
    OpenFile { origin: ActionOrigin, path: String, preview: bool, lines: Option<(u32, u32)> },
    OpenFileForSession { origin: ActionOrigin, sid: String, path: String, preview: bool, lines: Option<(u32, u32)>, steal_focus: bool },
    OpenFileViewer { origin: ActionOrigin, sid: String, path: String, preview: bool, lines: Option<(u32, u32)>, steal_focus: bool },
    OpenFileSource { origin: ActionOrigin, sid: String, path: String, preview: bool, lines: Option<(u32, u32)>, steal_focus: bool },
    OpenFileOrPage { origin: ActionOrigin, path: String, preview: bool },
    ShowHtmlSource { origin: ActionOrigin, sid: String, path: String },
    SubmitFilesFilter { origin: ActionOrigin },
    RequestSidebarFileSearch { origin: ActionOrigin },
    RequestFileSearch { origin: ActionOrigin, sid: String, query: String },
    OpenReplyLink { origin: ActionOrigin, href: String, button: PointerButton, mods: Mods },
    ClickReplyLink { origin: ActionOrigin, url: String, click: ReplyFileClick, button: PointerButton, mods: Mods },
    OpenLink { origin: ActionOrigin, sid: String, from: Option<String>, href: String, button: PointerButton, mods: Mods },
    OnOpenPicker { origin: ActionOrigin, sid: String, query: String, focused: bool },
    ShowReview { origin: ActionOrigin, sid: String },
    OpenReview { origin: ActionOrigin, sid: String },
    PrepareRoute { origin: ActionOrigin, sid: String },
    EnsureSessionReview { origin: ActionOrigin, sid: String },
    RefreshReviewOnOpen { origin: ActionOrigin, sid: String },
    SetSessionChangeMode { origin: ActionOrigin, sid: String, mode: ChangeMode, wait_for_listing: bool },
    OpenReviewForSession { origin: ActionOrigin, sid: String, mode: Option<ChangeMode>, view: Option<DiffMode>, path: Option<String>, line: Option<u32> },
    OpenChange { origin: ActionOrigin, sid: String, path: String, anchor: Option<Anchor> },
    ExpandReviewDir { origin: ActionOrigin, sid: String, path: String, open: bool },
    DiffFocus { origin: ActionOrigin, sid: String, path: String },
    DiffRetry { origin: ActionOrigin, sid: String },
    TreeExpandWorkspace { origin: ActionOrigin, sid: String, path: String, open: bool },
    TreeReveal { origin: ActionOrigin, sid: String, path: String, workspace: bool },
    CustomDiffFocus { plugin: String, id: u64, path: String },
    LoadScriptFile { origin: ActionOrigin, session: String, path: String },
    EnterReplyFullscreen { origin: ActionOrigin, name: String, clip: Rc<dyn AsRef<rune::Player>> },
    OpenFilterMatchReview { origin: ActionOrigin, sid: String, path: String },
}

impl PendingWorkspaceAction {
    pub(super) fn origin(&self) -> Option<&ActionOrigin> {
        use PendingWorkspaceAction as A;
        match self {
            A::CustomDiffFocus { .. } => None,
            A::EnsureWorkspaceFiles { origin, .. }
            | A::RefreshWorkspaceTree { origin, .. }
            | A::ToggleWorkspaceDir { origin, .. }
            | A::EnsureFileLoaded { origin, .. }
            | A::ReloadFile { origin, .. }
            | A::ReadFile { origin, .. }
            | A::OpenFile { origin, .. }
            | A::OpenFileForSession { origin, .. }
            | A::OpenFileViewer { origin, .. }
            | A::OpenFileSource { origin, .. }
            | A::OpenFileOrPage { origin, .. }
            | A::ShowHtmlSource { origin, .. }
            | A::SubmitFilesFilter { origin }
            | A::RequestSidebarFileSearch { origin }
            | A::RequestFileSearch { origin, .. }
            | A::OpenReplyLink { origin, .. }
            | A::ClickReplyLink { origin, .. }
            | A::OpenLink { origin, .. }
            | A::OnOpenPicker { origin, .. }
            | A::ShowReview { origin, .. }
            | A::OpenReview { origin, .. }
            | A::PrepareRoute { origin, .. }
            | A::EnsureSessionReview { origin, .. }
            | A::RefreshReviewOnOpen { origin, .. }
            | A::SetSessionChangeMode { origin, .. }
            | A::OpenReviewForSession { origin, .. }
            | A::OpenChange { origin, .. }
            | A::ExpandReviewDir { origin, .. }
            | A::DiffFocus { origin, .. }
            | A::DiffRetry { origin, .. }
            | A::TreeExpandWorkspace { origin, .. }
            | A::TreeReveal { origin, .. }
            | A::LoadScriptFile { origin, .. }
            | A::EnterReplyFullscreen { origin, .. }
            | A::OpenFilterMatchReview { origin, .. } => Some(origin),
        }
    }

    pub(super) fn is_foreground(&self) -> bool {
        use PendingWorkspaceAction as A;
        matches!(
            self,
            A::ToggleWorkspaceDir { .. }
                | A::OpenFile { .. }
                | A::OpenFileOrPage { .. }
                | A::SubmitFilesFilter { .. }
                | A::RequestSidebarFileSearch { .. }
                | A::OpenReplyLink { .. }
                | A::ClickReplyLink { .. }
                | A::OpenLink { .. }
                | A::OnOpenPicker { .. }
                | A::ShowReview { .. }
                | A::OpenReview { .. }
                | A::OpenChange { .. }
                | A::EnterReplyFullscreen { .. }
                | A::OpenFilterMatchReview { .. }
        )
    }

    pub(super) fn is_foreground_open(&self) -> bool {
        self.is_foreground() || matches!(self, Self::DiffFocus { .. })
    }

    pub(super) fn is_review_open(&self) -> bool {
        use PendingWorkspaceAction as A;
        matches!(
            self,
            A::ShowReview { .. }
                | A::OpenReview { .. }
                | A::OpenReviewForSession { .. }
                | A::OpenChange { .. }
                | A::DiffFocus { .. }
                | A::OpenFilterMatchReview { .. }
        )
    }

    pub(super) fn matches_file_close(&self, closed: Option<&str>) -> bool {
        use PendingWorkspaceAction as A;
        match (self, closed) {
            (
                A::OpenFile { path, .. }
                | A::OpenFileForSession { path, .. }
                | A::OpenFileViewer { path, .. }
                | A::OpenFileSource { path, .. }
                | A::OpenFileOrPage { path, .. }
                | A::EnsureFileLoaded { path, .. }
                | A::ReloadFile { path, .. }
                | A::ShowHtmlSource { path, .. },
                Some(p),
            ) => path == p,
            (
                A::OpenFile { .. }
                | A::OpenFileOrPage { .. }
                | A::OnOpenPicker { .. }
                | A::SubmitFilesFilter { .. }
                | A::OpenReplyLink { .. }
                | A::ClickReplyLink { .. }
                | A::OpenLink { .. },
                None,
            ) => true,
            _ => false,
        }
    }

}

macro_rules! defer_action {
    ($retry:expr, $fn_name:ident ($($arg:ident : $ty:ty),*) => |$m:ident, $s:ident| $call:expr; $variant:expr) => {
        pub(crate) fn $fn_name($s: &mut App, $($arg: $ty),*) {
            if let Some($m) = ready_module($s) {
                $call;
                return;
            }
            let origin = ActionOrigin::capture($s);
            enqueue($s, Some($variant(origin)), $retry, None);
        }
    };
    (sid $retry:expr, $fn_name:ident ($sid:ident : &str $(, $arg:ident : $ty:ty)*) => |$m:ident, $s:ident| $call:expr; $variant:expr) => {
        pub(crate) fn $fn_name($s: &mut App, $sid: &str $(, $arg: $ty)*) {
            if let Some($m) = ready_module($s) {
                $call;
                return;
            }
            let origin = ActionOrigin::capture_for_session($s, Some($sid));
            enqueue($s, Some($variant(origin)), $retry, None);
        }
    };
    (tx $retry:expr, $fn_name:ident ($($arg:ident : $ty:ty),*) => |$m:ident, $s:ident, $tx:ident| $call:expr; $variant:expr) => {
        pub(crate) fn $fn_name($s: &mut App, $($arg: $ty,)* $tx: &mut Tx) {
            if let Some($m) = ready_module($s) {
                $call;
                return;
            }
            let origin = ActionOrigin::capture($s);
            enqueue($s, Some($variant(origin)), $retry, Some($tx));
        }
    };
    (tx sid $retry:expr, $fn_name:ident ($sid:ident : &str $(, $arg:ident : $ty:ty)*) => |$m:ident, $s:ident, $tx:ident| $call:expr; $variant:expr) => {
        pub(crate) fn $fn_name($s: &mut App, $sid: &str $(, $arg: $ty)*, $tx: &mut Tx) {
            if let Some($m) = ready_module($s) {
                $call;
                return;
            }
            let origin = ActionOrigin::capture_for_session($s, Some($sid));
            enqueue($s, Some($variant(origin)), $retry, Some($tx));
        }
    };
}

use PendingWorkspaceAction as PA;
defer_action!(sid false, ensure_workspace_files(sid: &str) => |m, s| (m.ensure_workspace_files)(s, sid); |origin| PA::EnsureWorkspaceFiles { origin, sid: sid.to_owned() });
defer_action!(sid true, refresh_workspace_tree(sid: &str, force: bool) => |m, s| (m.refresh_workspace_tree)(s, sid, force); |origin| PA::RefreshWorkspaceTree { origin, sid: sid.to_owned(), force });
defer_action!(false, toggle_workspace_dir(dir_path: &str) => |m, s| (m.toggle_workspace_dir)(s, dir_path); |origin| PA::ToggleWorkspaceDir { origin, dir_path: dir_path.to_owned() });
defer_action!(sid false, ensure_file_loaded(sid: &str, path: &str) => |m, s| (m.ensure_file_loaded)(s, sid, path); |origin| PA::EnsureFileLoaded { origin, sid: sid.to_owned(), path: path.to_owned() });
defer_action!(sid true, reload_file(sid: &str, path: &str) => |m, s| (m.reload_file)(s, sid, path); |origin| PA::ReloadFile { origin, sid: sid.to_owned(), path: path.to_owned() });
defer_action!(sid false, read_file(sid: &str, path: &str, force: bool) => |m, s| (m.read_file)(s, sid, path, force); |origin| PA::ReadFile { origin, sid: sid.to_owned(), path: path.to_owned(), force });
defer_action!(tx true, open_file_at(path: &str, preview: bool, lines: Option<(u32, u32)>) => |m, s, tx| (m.open_file_at)(s, path, preview, lines, tx); |origin| PA::OpenFile { origin, path: path.to_owned(), preview, lines });
defer_action!(tx sid true, open_file_for_session(sid: &str, path: &str, preview: bool, lines: Option<(u32, u32)>, steal_focus: bool) => |m, s, tx| (m.open_file_for_session)(s, sid, path, preview, lines, steal_focus, tx); |origin| PA::OpenFileForSession { origin, sid: sid.to_owned(), path: path.to_owned(), preview, lines, steal_focus });
defer_action!(tx sid true, open_file_viewer(sid: &str, path: &str, preview: bool, lines: Option<(u32, u32)>, steal_focus: bool) => |m, s, tx| (m.open_file_viewer)(s, sid, path, preview, lines, steal_focus, tx); |origin| PA::OpenFileViewer { origin, sid: sid.to_owned(), path: path.to_owned(), preview, lines, steal_focus });
defer_action!(tx sid true, open_file_source(sid: &str, path: &str, preview: bool, lines: Option<(u32, u32)>, steal_focus: bool) => |m, s, tx| (m.open_file_source)(s, sid, path, preview, lines, steal_focus, tx); |origin| PA::OpenFileSource { origin, sid: sid.to_owned(), path: path.to_owned(), preview, lines, steal_focus });
defer_action!(tx true, open_file_or_page(path: &str, preview: bool) => |m, s, tx| (m.open_file_or_page)(s, path, preview, tx); |origin| PA::OpenFileOrPage { origin, path: path.to_owned(), preview });
defer_action!(sid false, show_html_source(sid: &str, path: &str) => |m, s| (m.show_html_source)(s, sid, path); |origin| PA::ShowHtmlSource { origin, sid: sid.to_owned(), path: path.to_owned() });
defer_action!(tx true, submit_files_filter() => |m, s, tx| (m.submit_files_filter)(s, tx); |origin| PA::SubmitFilesFilter { origin });
defer_action!(false, request_sidebar_file_search() => |m, s| (m.request_sidebar_file_search)(s); |origin| PA::RequestSidebarFileSearch { origin });
defer_action!(sid false, request_file_search(sid: &str, query: &str) => |m, s| (m.request_file_search)(s, sid, query); |origin| PA::RequestFileSearch { origin, sid: sid.to_owned(), query: query.to_owned() });
defer_action!(sid false, on_open_picker(sid: &str, query: String, focused: bool) => |m, s| (m.files_on_open_picker)(s, sid, query, focused); |origin| PA::OnOpenPicker { origin, sid: sid.to_owned(), query, focused });
defer_action!(tx sid true, show_review(sid: &str) => |m, s, tx| (m.show_review)(s, sid, tx); |origin| PA::ShowReview { origin, sid: sid.to_owned() });
defer_action!(sid true, open_review(sid: &str) => |m, s| (m.open_review)(s, sid); |origin| PA::OpenReview { origin, sid: sid.to_owned() });
defer_action!(sid false, prepare_route(sid: &str) => |m, s| (m.prepare_route)(s, sid); |origin| PA::PrepareRoute { origin, sid: sid.to_owned() });
defer_action!(sid true, ensure_session_review(sid: &str) => |m, s| (m.ensure_session_review)(s, sid); |origin| PA::EnsureSessionReview { origin, sid: sid.to_owned() });
defer_action!(sid false, ensure_session_review_bg(sid: &str) => |m, s| (m.ensure_session_review)(s, sid); |origin| PA::EnsureSessionReview { origin, sid: sid.to_owned() });
defer_action!(sid true, refresh_review_on_open(sid: &str) => |m, s| (m.refresh_review_on_open)(s, sid); |origin| PA::RefreshReviewOnOpen { origin, sid: sid.to_owned() });
defer_action!(sid true, set_session_change_mode(sid: &str, mode: ChangeMode, wait_for_listing: bool) => |m, s| (m.set_session_change_mode)(s, sid, mode, wait_for_listing); |origin| PA::SetSessionChangeMode { origin, sid: sid.to_owned(), mode, wait_for_listing });
defer_action!(sid false, set_session_change_mode_bg(sid: &str, mode: ChangeMode, wait_for_listing: bool) => |m, s| (m.set_session_change_mode)(s, sid, mode, wait_for_listing); |origin| PA::SetSessionChangeMode { origin, sid: sid.to_owned(), mode, wait_for_listing });
defer_action!(tx sid true, open_review_for_session(sid: &str, mode: Option<ChangeMode>, view: Option<DiffMode>, path: Option<&str>, line: Option<u32>) => |m, s, tx| (m.open_review_for_session)(s, sid, mode, view, path, line, tx); |origin| PA::OpenReviewForSession { origin, sid: sid.to_owned(), mode, view, path: path.map(str::to_owned), line });
defer_action!(sid false, expand_review_dir(sid: &str, path: &str, open: bool) => |m, s| (m.expand_review_dir)(s, sid, path, open); |origin| PA::ExpandReviewDir { origin, sid: sid.to_owned(), path: path.to_owned(), open });
defer_action!(tx sid true, diff_focus(sid: &str, path: &str) => |m, s, tx| (m.diff_focus)(s, sid, path, tx); |origin| PA::DiffFocus { origin, sid: sid.to_owned(), path: path.to_owned() });
defer_action!(sid true, diff_retry(sid: &str) => |m, s| (m.diff_retry)(s, sid); |origin| PA::DiffRetry { origin, sid: sid.to_owned() });
defer_action!(sid false, tree_expand_workspace(sid: &str, path: &str, open: bool) => |m, s| (m.tree_expand_workspace)(s, sid, path, open); |origin| PA::TreeExpandWorkspace { origin, sid: sid.to_owned(), path: path.to_owned(), open });
defer_action!(tx sid false, tree_reveal(sid: &str, path: &str, workspace: bool) => |m, s, tx| (m.tree_reveal)(s, sid, path, workspace, tx); |origin| PA::TreeReveal { origin, sid: sid.to_owned(), path: path.to_owned(), workspace });
defer_action!(sid false, load_script_file(session: &str, dir: Option<&str>, path: &str) => |m, s| (m.script_file_load)(s, session, dir, path); |origin| PA::LoadScriptFile { origin, session: session.to_owned(), path: path.to_owned() });
defer_action!(tx true, enter_reply_fullscreen(name: &str, clip: Rc<dyn AsRef<rune::Player>>) => |m, s, tx| (m.enter_reply_fullscreen)(s, name, clip, tx); |origin| PA::EnterReplyFullscreen { origin, name: name.to_owned(), clip });
defer_action!(tx true, filter_open_review(sid: &str, path: &str) => |m, s, tx| (m.filter_open_review)(s, sid, path, tx); |origin| PA::OpenFilterMatchReview { origin, sid: sid.to_owned(), path: path.to_owned() });

pub(crate) fn open_reply_link(s: &mut App, href: &str, tx: &mut Tx) {
    if let Some(m) = ready_module(s) { (m.open_reply_link)(s, href, tx); return; }
    let sid = opencode_kernel::AppEnv::active_session_id(s).map(str::to_owned);
    if try_handle_immediate_link(s, sid.as_deref(), href, tx) { return; }
    let origin = ActionOrigin::capture(s);
    enqueue(s, Some(PA::OpenReplyLink { origin, href: href.to_owned(), button: tx.button(), mods: tx.mods() }), true, Some(tx));
}

pub(crate) fn click_reply_link(s: &mut App, url: &str, click: ReplyFileClick, tx: &mut Tx) {
    if let Some(m) = ready_module(s) { (m.click_reply_link)(s, url, click, tx); return; }
    let sid = opencode_kernel::AppEnv::active_session_id(s).map(str::to_owned);
    if try_handle_immediate_link(s, sid.as_deref(), url, tx) { return; }
    let origin = ActionOrigin::capture(s);
    enqueue(s, Some(PA::ClickReplyLink { origin, url: url.to_owned(), click, button: tx.button(), mods: tx.mods() }), true, Some(tx));
}

pub(crate) fn open_link(s: &mut App, sid: &str, from: Option<&str>, href: &str, tx: &mut Tx) {
    if let Some(m) = ready_module(s) { (m.open_link)(s, sid, from, href, tx); return; }
    if try_handle_immediate_link(s, Some(sid), href, tx) { return; }
    let origin = ActionOrigin::capture(s);
    enqueue(s, Some(PA::OpenLink { origin, sid: sid.to_owned(), from: from.map(str::to_owned), href: href.to_owned(), button: tx.button(), mods: tx.mods() }), true, Some(tx));
}

pub(crate) fn custom_diff_focus(s: &mut App, plugin: &str, id: u64, path: &str) {
    if super::is_failed_custom_diff(s, plugin, id) { return; }
    if let Some(m) = ready_module(s) { (m.custom_diff_focus)(s, plugin, id, path); return; }
    if focus_pending_custom_diff(s, plugin, id, path) { return; }
    enqueue(s, Some(PA::CustomDiffFocus { plugin: plugin.to_owned(), id, path: path.to_owned() }), false, None);
}

pub(crate) fn open_change(s: &mut App, sid: &str, path: &str, anchor: Option<&Anchor>, tx: &mut Tx) -> String {
    if let Some(m) = ready_module(s) { return (m.open_change)(s, sid, path, anchor, tx); }
    s.show_pane_tab(tx, |s| s.show_side_tab(sid, review::REVIEW_KEY, None));
    let origin = ActionOrigin::capture(s);
    enqueue(s, Some(PA::OpenChange { origin, sid: sid.to_owned(), path: path.to_owned(), anchor: anchor.cloned() }), true, Some(tx));
    review::REVIEW_KEY.to_owned()
}