//! `Copy` vtable and builder returned across `#[rune::split("subagents")]`.
//!
//! Kept in its own submodule so [`super`] stays compact and so `<App as SubagentsHost>` vtable
//! construction plus native `CoreSubagentsOps` registration stay confined to `subagents`'s own
//! split loader (or eager `OnceLock` on native desktop).

#![deny(unsafe_code)]

use opencode_feature_subagents::shells::PollChange;
use opencode_feature_subagents::{Running, jobs, marks, reply, shells};
use opencode_kit::model::Message;
use rune::{El, Tx};
use serde_json::Value;
use session_view::activity::events::SubagentTarget;
use session_view::palette::Pal;

use crate::App;

/// `Copy` vtable of plain function pointers returned across `#[rune::split("subagents")]`.
#[derive(Clone, Copy)]
pub(in super::super) struct SubagentsModule {
    pub(in super::super) running_subagents: fn(&App, &str) -> Vec<Running>,
    pub(in super::super) resolve_target: for<'a> fn(&'a App, &str, SubagentTarget<'a>) -> Option<&'a str>,
    pub(in super::super) has_capsule: fn(&App, &str) -> bool,
    pub(in super::super) counts: fn(&App, &str) -> (usize, usize, usize),
    pub(in super::super) capsule: fn(&App, &Pal, &str) -> Option<El>,
    pub(super) panel: fn(&App, &Pal, &str) -> Option<El>,
    pub(in super::super) shells_set_open: fn(&mut App, bool),
    pub(in super::super) shells_list: fn(&mut App, &str),
    pub(in super::super) shells_forget_lists: fn(&mut App),
    pub(in super::super) shells_event: fn(&mut App, &str, &Value) -> bool,
    pub(in super::super) shells_poll: fn(&mut App, &mut Tx) -> PollChange,
    pub(in super::super) shells_sync_capsule: fn(&App, Option<&str>) -> bool,
    pub(in super::super) jobs_list_all: fn(&mut App),
    pub(in super::super) jobs_list: fn(&mut App, &str),
    pub(in super::super) jobs_reset: fn(&mut App),
    pub(in super::super) jobs_event: fn(&mut App, &str, &Value) -> bool,
    pub(in super::super) marks_event: fn(&mut App, &str, &Value, &str, &[String]) -> bool,
    pub(in super::super) marks_reset: fn(&mut App),
    pub(in super::super) marks_note_messages: fn(&mut App, &str, &[Message]) -> bool,
    pub(in super::super) marks_note_transcript: fn(&mut App, &str) -> bool,
    pub(in super::super) reply_status_line: fn(&App, &Pal, &str) -> Option<El>,
}

fn resolve_target_impl<'a>(s: &'a App, parent: &str, target: SubagentTarget<'a>) -> Option<&'a str> {
    opencode_feature_subagents::resolve_target(s, parent, target)
}

#[inline(never)]
pub(super) fn build_module() -> SubagentsModule {
    SubagentsModule {
        running_subagents: |s, id| opencode_feature_subagents::running_subagents(s, id),
        resolve_target: resolve_target_impl,
        has_capsule: |s, id| opencode_feature_subagents::has_capsule(s, id),
        counts: |s, id| opencode_feature_subagents::counts(s, id),
        capsule: opencode_feature_subagents::capsule::<App>,
        panel: opencode_feature_subagents::panel::<App>,
        shells_set_open: |s, open| shells::set_open(s, open),
        shells_list: |s, dir| shells::list(s, dir),
        shells_forget_lists: |s| shells::forget_lists(s),
        shells_event: |s, ty, data| shells::event(s, ty, data),
        shells_poll: |s, tx| shells::poll(s, tx),
        shells_sync_capsule: |s, active| shells::sync_capsule(s, active),
        jobs_list_all: |s| jobs::list_all(s),
        jobs_list: |s, sid| jobs::list(s, sid),
        jobs_reset: |s| jobs::reset(s),
        jobs_event: |s, ty, data| jobs::event(s, ty, data),
        marks_event: |s, ty, data, sid, deleted| marks::event(s, ty, data, sid, deleted),
        marks_reset: |s| marks::reset(s),
        marks_note_messages: |s, id, messages| marks::note_messages(s, id, messages),
        marks_note_transcript: |s, id| marks::note_transcript(s, id),
        reply_status_line: reply::status_line::<App>,
    }
}
