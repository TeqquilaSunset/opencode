//! Desktop host adapter for `opencode-feature-history::rewind` (`features/history`).
//!
//! `SavedDraft`, `UndoRewind`, `Entry`, `RewindState`, and the synchronous user-bubble hover
//! trigger stay in the main module; rewind/undo/redo rollback logic and limit-recall sit behind
//! `#[rune::split("history")]` in `crate::fork::split`.

pub use opencode_feature_history::rewind::{Entry, RewindState, SavedDraft, UndoRewind};

use opencode_feature_history::rewind::{self, RewindHost};
use opencode_kit::client::Write;
use opencode_kit::model::{Inbox, SessionInfo, Transcript};
use opencode_kit::servers::ServerKey;
use opencode_kit::wire_error::WireError;
use opencode_ui::popup::Menu;
use rune::{El, Tx};
use serde_json::Value;
use session_view::palette::Pal;

use crate::fork::split;
use crate::App;

pub(crate) static REWIND: opencode_kernel::Slot<RewindState> = opencode_kernel::Slot::new();

/// Split-aware limit-recall facade (defers to the `history` chunk only on matching refusals).
pub mod limit_recall {
    use serde_json::Value;
    use crate::App;
    use crate::fork::split;

    pub fn recall_on_limit(s: &mut App, session: &str, data: &Value) -> bool {
        if let Some(m) = split::ready_module(s) { return (m.rewind_recall_on_limit)(s, session, data); }
        false
    }

    pub fn recall_recent_limit(s: &mut App, session: &str) -> bool {
        if let Some(m) = split::ready_module(s) { return (m.rewind_recall_recent_limit)(s, session); }
        false
    }
}

pub fn user_actions(s: &App, p: &Pal, session: &str, id: &str) -> Option<El> {
    if let Some(m) = split::ready_module(s) { return (m.rewind_user_actions)(s, p, session, id); }
    None
}

pub fn user_actions_version(s: &App, session: &str, id: &str) -> u64 {
    if let Some(m) = split::ready_module(s) { return (m.rewind_user_actions_version)(s, session, id); }
    0
}

pub fn message_items(s: &App, session: &str, mid: &str, menu: Menu) -> Option<Menu> {
    if let Some(m) = split::ready_module(s) { return (m.rewind_message_items)(s, session, mid, menu); }
    None
}

pub fn run_message_item(s: &mut App, sid: &str, mid: &str, id: &str, tx: &mut Tx) {
    if let Some(m) = split::ready_module(s) { (m.rewind_run_message_item)(s, sid, mid, id, tx); return; }
}

pub fn inbox_changed(s: &mut App, sid: &str) {
    if let Some(m) = split::ready_module(s) { (m.rewind_inbox_changed)(s, sid); }
}

pub fn read_sessions(s: &mut App) {
    if let Some(m) = split::ready_module(s) { (m.rewind_read_sessions)(s); }
}

pub fn reported(ty: &str, data: &Value) -> Option<Option<String>> {
    rewind::reported(ty, data)
}

pub fn landed(s: &mut App, ty: &str, data: &Value, sid: &str) -> Option<Option<String>> {
    split::ready_module(s).and_then(|m| (m.rewind_landed)(s, ty, data, sid))
}

impl RewindHost for App {
    fn assistive(&self) -> bool { crate::speech::listening(self) }
    fn rewind(&self) -> &RewindState { self.kernel.slots.get(&REWIND) }
    fn rewind_mut(&mut self) -> &mut RewindState { self.kernel.slots.get_mut(&REWIND) }
    fn session(&self, session: &str) -> Option<&SessionInfo> { App::session(self, session) }

    fn set_session_revert(&mut self, session: &str, revert: Option<String>) {
        if let Some(boundary) = revert.as_deref() { self.unpack_cold_for_revert(session, boundary); }
        if let Some(info) = self.sessions.iter_mut().find(|i| i.id == session) { info.set_revert(revert); }
    }

    fn transcript(&self, session: &str) -> Option<&Transcript> { self.transcripts.get(session) }
    fn truncate_transcript(&mut self, session: &str, keep: usize) { self.truncate_transcript_inner(session, keep); }
    fn inbox(&self, session: &str) -> Option<&Inbox> { self.inboxes.get(session) }
    fn inbox_mut(&mut self, session: &str) -> Option<&mut Inbox> { self.inboxes.get_mut(session) }
    fn rewind_server(&self) -> &str { crate::servers::runtime::active(self).as_str() }

    fn with_rewind_server(&mut self, server: &str, f: &mut dyn FnMut(&mut dyn RewindHost)) -> bool {
        let key = ServerKey::new(server);
        crate::servers::runtime::with_server(self, &key, |s| f(s)).is_some()
    }

    fn owns_draft(&self, session: &str) -> bool { self.owns_session_draft(session) }
    fn capture_draft(&self, session: &str) -> SavedDraft { App::capture_draft(self, session) }

    fn apply_draft(&mut self, session: &str, draft: SavedDraft) {
        if !self.owns_session_draft(session) { return; }
        // Leave any open queue edit first so `Queue` doesn't stay `Editing` over the rewound
        // prompt (which would also make `capture_draft` read `edit.stash` on rollback), without
        // letting a stashed shell mode undo `exit_shell`.
        if let Some(
            crate::queue::machine::State::Editing { edit }
            | crate::queue::machine::State::EditingWhileMutating { edit, .. },
        ) = crate::queue::QueueHost::queue_ops_mut(self).get_mut(session).map(|q| &mut q.state) {
            edit.stash.shell = false;
        }
        self.leave_session_queue_edit_local(session);
        App::apply_draft(self, session, draft);
    }

    fn exit_shell(&mut self) { App::exit_shell(self); }
    fn mention_title(&self, session_id: &str) -> Option<String> { App::mention_title(self, session_id) }
    fn resolve_skill_id(&self, name_or_id: &str) -> Option<&str> { crate::mentions::resolve_skill_id(self, name_or_id) }

    fn stop_running_family(&mut self, session: &str) -> Vec<String> {
        let root = self.root_of(session).to_owned();
        let stopped: Vec<String> = self.running.iter().filter(|s| self.root_of(s) == root).cloned().collect();
        for sid in &stopped { self.running.remove(sid); }
        stopped
    }

    fn restore_running(&mut self, sessions: Vec<String>) {
        for sid in sessions { self.running.insert(sid); }
    }

    fn send_write(&mut self, write: Write) -> bool { App::write(self, write) }
    fn status_text(&self) -> &str { &self.diag.status }
    fn format_wire_error(&self, err: &WireError) -> String { crate::errors::said(self, "", err) }
    fn touch_peer(&mut self) { crate::windows::peer::touch(self); }
    fn toast_rewound(&mut self, undo: UndoRewind) -> u64 { crate::status_toast::rewound(self, undo) }
    fn toast_dismiss_id(&mut self, id: u64) { crate::status_toast::dismiss_id(self, id); }
    fn dismiss_rewound_toast(&mut self, session: &str) { self.dismiss_rewound_toast_inner(session); }
    fn popup_open_at(&self, anchor: &str) -> bool { self.popup.open_at(anchor) }
    fn dismiss_popup(&mut self, tx: &mut Tx) { crate::popup::dismiss(self, tx); }

    fn open_message_popup(&mut self, menu: Menu, anchor: String, session: String, message_id: String, tx: &mut Tx) {
        let menu = crate::popup::context::append_plugin_message_items(self, &session, &message_id, menu);
        let has_slot = crate::plugin_host::has_slot(self, opencode_plugin_spec::SlotName::SessionMessageMenu);
        if has_slot { crate::popup::context::snapshot_message_menu(self, &session, &message_id); }
        let on_pick = move |s: &mut App, picked: Option<&str>, tx: &mut Tx| {
            crate::popup::context::clear_message_menu_snapshot(s);
            if let Some(id) = picked && crate::popup::context::run_plugin_message_item(s, &session, &message_id, id, tx) {
                rewind::close_message_menu(s);
                return;
            }
            rewind::on_message_menu_picked(s, &session, &message_id, picked, tx);
        };
        if has_slot { crate::popup::open_drawn(self, menu, anchor, tx, on_pick); } else { crate::popup::open(self, menu, anchor, tx, on_pick); }
    }

    fn queue_pending(&mut self, session: &str, message_id: &str, tx: &mut Tx) { App::queue_pending(self, session, message_id, tx); }
    fn withdraw_pending(&mut self, session: &str, message_id: &str, tx: &mut Tx) { App::withdraw(self, session, message_id, tx); }
    fn fork_from_message(&mut self, session: &str, message_id: &str, tx: &mut Tx) { let _started = App::fork_from(self, session, message_id, tx); }
}

impl App {
    fn truncate_transcript_inner(&mut self, session: &str, keep: usize) {
        if rune::Tracked::untracked(&self.transcripts).get(session).is_none_or(|t| keep >= t.messages.len()) { return; }
        self.transcript_edits.edit(&mut self.transcripts, session, |t| {
            t.messages.truncate(keep);
            t.bump_structural_rev();
            // Match `session.revert.committed` (`transcript.rs`) and `bridge.rs` with `Some(0)`
            // so monotonic per-session caches (such as `stamps.rs`) cannot retain stale tail data
            // when a truncate and append land before the next read; sibling sessions stay warm.
            (Some(0), ())
        });
    }

    fn dismiss_rewound_toast_inner(&mut self, session: &str) {
        let server = crate::servers::runtime::active(self).as_str();
        if let Some(e) = self.toast.current()
            && matches!(
                &e.action,
                Some(crate::status_toast::ToastAction::Custom(crate::status_toast::DesktopToastAction::UndoRewind(u)))
                    if u.server == server && u.session == session
            )
        {
            crate::status_toast::dismiss(self);
        }
    }

    /// Whether `session`'s window-wide composer or parked draft slot belongs to the currently
    /// checked-out server, so same-ID sessions on another server cannot read or overwrite it.
    fn owns_session_draft(&self, session: &str) -> bool {
        use crate::servers::runtime::same_peer_key;
        if session.starts_with("draft_") { return true; }
        let active = crate::servers::runtime::active(self);
        let r = self.kernel.slots.get(&crate::restore::RESTORE);
        if self.composer_holds(session) {
            let shown_server = if r.shown.is_some() { r.shown_server() } else { None };
            return match shown_server {
                Some(sv) => same_peer_key(sv, active),
                None => matches!(&*self.route, crate::Route::Session { server, id } if id == session && same_peer_key(server, active)),
            };
        }
        match r.draft_owner(session) {
            Some(owner) => same_peer_key(owner, active),
            None => {
                !r.drafts.contains_key(session)
                    && !r.parked.get(session).is_some_and(|p| !p.is_empty())
                    && !r.has_any_draft_blobs(session)
                    && !self.tabs.iter().any(|t| !t.is_draft() && t.id == session && !same_peer_key(&t.server, active))
                    && !matches!(&*self.route, crate::Route::Session { server, id } if id == session && !same_peer_key(server, active))
            }
        }
    }

    /// Captures `session`'s current composer draft, attachments and quotes.
    pub fn capture_draft(&self, session: &str) -> SavedDraft {
        if !self.owns_session_draft(session) { return SavedDraft::default(); }
        if let Some((stash, context, _)) = self.active_queue_edit_stash(session) {
            let dehydrated = self.kernel.slots.get(&crate::restore::RESTORE).draft_stub_files(session);
            return SavedDraft {
                entry: Entry { text: stash.entry.text, pills: stash.entry.pills },
                caret: stash.caret, files: stash.files, dehydrated, paths: stash.paths, context, quotes: stash.quotes,
            };
        }
        if self.composer_holds(session) {
            let dehydrated = self.kernel.slots.get(&crate::restore::RESTORE).draft_stub_files(session);
            return SavedDraft {
                entry: Entry::of(&self.composer),
                caret: self.composer.range().1.min(self.composer.text.len()),
                files: self.composer_ext.attach.files.clone(), dehydrated,
                paths: self.composer_ext.attach.paths.clone(), context: self.composer_ext.attach.context.clone(),
                quotes: self.kernel.slots.get(&crate::quote::QUOTE).quotes(),
            };
        }
        let r = self.kernel.slots.get(&crate::restore::RESTORE);
        let text = r.draft_text_owned(session).unwrap_or_default();
        let parked = r.parked.get(session).cloned().unwrap_or_default();
        let caret = parked.caret.filter(|&c| text.is_char_boundary(c)).unwrap_or(text.len());
        let mut ordered = parked.files;
        for (slot, stub) in r.draft_stub_files(session) {
            let idx = slot.min(ordered.len());
            ordered.insert(idx, crate::restore::ParkedFile::Dehydrated(stub));
        }
        let mut files = Vec::new();
        let mut dehydrated = Vec::new();
        for (slot, pf) in ordered.into_iter().enumerate() {
            match pf {
                crate::restore::ParkedFile::Loaded { attachment, .. } => files.push(attachment),
                crate::restore::ParkedFile::Dehydrated(d) => dehydrated.push((slot, d)),
            }
        }
        SavedDraft { entry: Entry { text, pills: parked.pills }, caret, files, dehydrated, paths: parked.paths, context: parked.context, quotes: parked.quotes }
    }

    /// Replaces `session`'s composer draft, attachments and quotes (now if open, or for when it opens).
    pub fn apply_draft(&mut self, session: &str, draft: SavedDraft) {
        if !self.owns_session_draft(session) { return; }
        if self.composer_holds(session) { return self.write_composer_draft(session, draft); }
        self.cancel_draft_blobs(session);
        let parked = crate::restore::Parked::from_parts_with_dehydrated(
            draft.entry.pills, Some(draft.caret), draft.files, draft.dehydrated, draft.paths, draft.context, draft.quotes,
        );
        if !session.starts_with("draft_") {
            let server = crate::servers::runtime::active(self).clone();
            let r = self.kernel.slots.get_mut(&crate::restore::RESTORE);
            if r.draft_owner(session).is_none() { r.set_draft_owner(session.to_owned(), server); }
        }
        self.park_draft(session.to_owned(), draft.entry.text, parked);
    }

    fn write_composer_draft(&mut self, session: &str, draft: SavedDraft) {
        self.cancel_draft_blobs(session);
        let focused = self.composer.focused || self.has_composer();
        draft.entry.put(&mut self.composer, draft.caret.min(draft.entry.text.len()));
        self.composer.focused = focused;
        self.composer_ext.attach.files = draft.files;
        self.composer_ext.attach.paths = draft.paths;
        self.composer_ext.attach.context = draft.context;
        let _cleared = self.kernel.slots.get_mut(&crate::quote::QUOTE).take();
        for q in draft.quotes { self.kernel.slots.get_mut(&crate::quote::QUOTE).push(q); }
        if !draft.dehydrated.is_empty() { crate::restore::hydrate_draft_files(self, session, draft.dehydrated); }
    }

    pub fn visible_user_ids(&self, session: &str) -> Vec<String> {
        split::ready_module(self).map_or_else(Vec::new, |m| (m.rewind_visible_user_ids)(self, session))
    }

    pub fn can_undo_session(&self) -> bool {
        if let Some(m) = split::ready_module(self) { return (m.rewind_can_undo)(self); }
        false
    }

    pub fn can_redo_session(&self) -> bool {
        if let Some(m) = split::ready_module(self) { return (m.rewind_can_redo)(self); }
        false
    }

    pub fn undo_last(&mut self, tx: &mut Tx) -> bool {
        if let Some(m) = split::ready_module(self) {
            let id = self.active_session_id().map(str::to_owned);
            split::unpack_if(self, id);
            return (m.rewind_undo_last)(self, tx);
        }
        false
    }

    pub fn redo_revert(&mut self, tx: &mut Tx) -> bool {
        if let Some(m) = split::ready_module(self) {
            let id = self.active_session_id().map(str::to_owned);
            split::unpack_if(self, id);
            return (m.rewind_redo_revert)(self, tx);
        }
        false
    }

    pub fn undo_rewind(&mut self, undo: UndoRewind, tx: &mut Tx) {
        if let Some(m) = split::ready_module(self) { (m.rewind_undo_rewind)(self, undo, tx); return; }
    }

    pub(crate) fn revert_settled(&mut self, session: &str, attempt: u32, result: Result<(), WireError>) {
        if let Some(m) = split::ready_module(self) { (m.rewind_revert_settled)(self, session, attempt, result); }
    }

    pub(crate) fn commit_staged_revert(&mut self, session: &str) -> bool {
        let boundary = self.session(session).and_then(|i| i.revert().map(str::to_owned));
        if let Some(b) = boundary.as_deref() { self.unpack_cold_for_revert(session, b); }
        let committed = match split::ready_module(self) {
            Some(m) => (m.rewind_commit_staged)(self, session),
            None => commit_staged_unloaded(self, session, boundary.as_deref()),
        };
        if committed {
            self.pages.invalidate_cursors(session);
        }
        committed
    }

    pub fn toggle_message_menu(&mut self, session: &str, message_id: &str, tx: &mut Tx) {
        if let Some(m) = split::ready_module(self) { (m.rewind_toggle_menu)(self, session, message_id, tx); return; }
    }

    pub fn close_message_menu(&mut self) {
        if let Some(m) = split::ready_module(self) { (m.rewind_close_menu)(self); return; }
    }
}

fn commit_staged_unloaded(_s: &mut App, _session: &str, _boundary: Option<&str>) -> bool { false }

