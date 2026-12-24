//! Plain-function-pointer vtable and `#[rune::split("annotations")]` boundary payload for
//! `opencode-feature-annotations::line_comments`, plus the split-native shadowing `Notes`
//! wrapper that keeps `impl LineNotes<App>` for upstream `host::Notes` out of `workspace_code`
//! and the main module. Text-selection quote adapters live in `#[rune::split("composer_quote")]`.

#![deny(unsafe_code)]


use opencode_feature_annotations::line_comments::{self, Discarded, Range, Spot, machine, selection};
use opencode_feature_annotations::quote::comment::{Config, FieldEvent};
use opencode_kit::model::CommentOrigin;
use opencode_kit::servers::ServerKey;
use rune::{Cx, El, Mods, Tx, Waker};
use session_view::palette::Pal;

use crate::App;

/// Packed input for `add_comment_with_id` so internal helpers stay within the 7-parameter cap.
pub(crate) struct AddCommentArgs {
    pub(crate) server: ServerKey,
    pub(crate) sid: String,
    pub(crate) id: String,
    pub(crate) file: String,
    pub(crate) selection: Range,
    pub(crate) comment: String,
    pub(crate) origin: Option<CommentOrigin>,
}

/// `Copy` vtable of plain function pointers returned across `#[rune::split("annotations")]`.
#[derive(Clone, Copy)]
pub(crate) struct AnnotationsModule {
    pub(super) init_state: fn(&mut App, Option<Waker>),
    pub(super) lc_add_with_id: fn(&mut App, AddCommentArgs, &mut Tx),
    pub(super) lc_update_by_id: fn(&mut App, &ServerKey, &str, &str, String) -> bool,
    pub(super) lc_set_focused: fn(&mut App, &ServerKey, &str, Option<&str>, &mut Tx),
    pub(super) lc_remove: fn(&mut App, &ServerKey, &str, &str),
    pub(super) lc_clear: fn(&mut App, &ServerKey, &str),
    pub(super) lc_open_card: fn(&mut App, u64, &mut Tx),
    pub(super) lc_remove_card: fn(&mut App, u64),
    pub(super) lc_restore_discarded: fn(&mut App, Discarded, &mut Tx),
    pub(super) lc_event: fn(&mut App, &Spot, machine::Event, &mut Tx),
    pub(super) lc_field: fn(&mut App, &Spot, FieldEvent, &mut Tx) -> bool,
    pub(super) lc_config: fn(&App, &Spot) -> Config,
    pub(super) lc_modifiers: fn(&mut App, Mods, &mut Tx) -> bool,
    pub(super) lc_poll: fn(&mut App, &mut Tx) -> bool,
    pub(super) lc_poll_saved: fn(&mut App) -> bool,
    pub(super) lc_selection_dispatch: fn(&mut App, selection::Event, &mut Tx) -> bool,
    pub(super) lc_selection_toolbar: fn(&App, &Pal, &mut Cx<App>) -> Option<El>,
}

fn init_state_impl(s: &mut App, waker: Option<Waker>) {
    if let Some(w) = waker {
        line_comments::setup(s, w);
    }
}

fn add_comment_impl(s: &mut App, a: AddCommentArgs, tx: &mut Tx) {
    line_comments::add_comment_with_id(s, &a.server, &a.sid, a.id, a.file, a.selection, a.comment, a.origin, tx);
}

pub(super) fn build_module() -> AnnotationsModule {
    AnnotationsModule {
        init_state: init_state_impl,
        lc_add_with_id: add_comment_impl,
        lc_update_by_id: |s, srv, sid, id, c| line_comments::update_comment_by_id(s, srv, sid, id, c),
        lc_set_focused: |s, srv, sid, id, tx| line_comments::set_focused_comment(s, srv, sid, id, tx),
        lc_remove: |s, srv, sid, id| line_comments::remove_line_comment(s, srv, sid, id),
        lc_clear: |s, srv, sid| line_comments::clear_line_comments(s, srv, sid),
        lc_open_card: |s, key, tx| line_comments::open_line_comment_card(s, key, tx),
        lc_remove_card: |s, key| line_comments::remove_line_comment_card(s, key),
        lc_restore_discarded: |s, d, tx| line_comments::restore_discarded_comment(s, d, tx),
        lc_event: |s, spot, ev, tx| line_comments::line_comment(s, spot, ev, tx),
        lc_field: |s, spot, ev, tx| line_comments::line_comment_field(s, spot, ev, tx),
        lc_config: |s, spot| line_comments::line_comment_config(s, spot),
        lc_modifiers: |s, mods, tx| line_comments::modifiers(s, mods, tx),
        lc_poll: |s, tx| line_comments::poll(s, tx),
        lc_poll_saved: |s| line_comments::poll_saved(s),
        lc_selection_dispatch: |s, ev, tx| selection::dispatch(s, ev, tx),
        lc_selection_toolbar: selection::toolbar::<App>,
    }
}

