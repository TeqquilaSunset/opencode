//! Lazy app split boundary (`#[rune::split("annotations")]`) for
//! `opencode-feature-annotations::line_comments` (code/diff line comments and selection toolbar).
//! Timeline/Markdown/terminal quoting lives in `#[rune::split("composer_quote")]` via
//! `crate::quote::split`.
//!
//! `LINE_COMMENTS` and lightweight synchronous predicates/types stay in the main module with zero
//! `dyn LineCommentsHost` vtable references. On native desktop,
//! [`eager_module`] returns the initialized `Copy` vtable synchronously in zero frames.

#![deny(unsafe_code)]

pub(crate) mod vtable;

use std::sync::OnceLock;

use opencode_feature_annotations::line_comments::{Discarded, Range, Spot, machine, selection};
use opencode_feature_annotations::quote::comment::{Config, FieldEvent};
use opencode_kernel::Slot;
use opencode_kit::servers::ServerKey;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, KeyEvent, Mods, Tx, Waker};

use super::LINE_COMMENTS;
use crate::App;
use crate::surfaces::split::LoadPhase;
use vtable::{AddCommentArgs, AnnotationsModule};

/// Per-window split slot and lazy state for the `annotations` split chunk (`0` new `App` fields).
pub(crate) static ANNOTATIONS_SPLIT: Slot<AnnotationsSplit> = Slot::new_untracked_mut();

/// Per-window loader slot and lazy state stored in [`ANNOTATIONS_SPLIT`].
pub(crate) struct AnnotationsSplit {
    #[allow(dead_code)]
    pub(crate) slot: SplitSlot<AnnotationsModule>,
    #[allow(dead_code)]
    pub(crate) phase: LoadPhase,
}

impl Default for AnnotationsSplit {
    fn default() -> Self {
        Self {
            slot: slot(loader::load_annotations_module),
            phase: LoadPhase::Idle,
        }
    }
}

// `#[rune::split]` splices the body block into `async move { $block }` for the native wrapper.
#[allow(unused_braces)]
mod loader {
    use super::vtable::{AnnotationsModule, build_module};

    #[rune::split("annotations")]
    pub(super) async fn load_annotations_module() -> AnnotationsModule { build_module() }
}

#[inline]
pub(crate) fn eager_module() -> AnnotationsModule {
    static MOD: OnceLock<AnnotationsModule> = OnceLock::new();
    *MOD.get_or_init(vtable::build_module)
}

/// Wires the window waker for both `annotations` and `composer_quote` (and, on native desktop,
/// a `jobs.poll`-backed `App::deliverer` wake so chunk completion and deadlines run even while
/// `line_comments.poll` and `quote.poll` are gated by `SKIP_QUIET`).
pub(super) fn setup_waker(s: &mut App, w: Waker) {
    rune::split::set_stale_build_waker(w.clone());
    crate::quote::split::setup_waker(s, w.clone());
    {
        s.kernel.slots.get_or_default_mut_untracked(&ANNOTATIONS_SPLIT).slot.set_waker(w.clone());
        (eager_module().init_state)(s, Some(w));
        s.kernel.slots.get_or_default_mut_untracked(&ANNOTATIONS_SPLIT).phase = LoadPhase::Initialized;
    }
}

pub(super) fn is_quote_editor_open(s: &App) -> bool {
    crate::quote::split::is_editor_open(s)
}

/// Returns `true` on native desktop while an explicit loading, retry, or stale-build popover is
/// shown so type-to-compose and focus restoration do not route keys into the composer behind it.
#[inline]
pub(crate) fn is_pending_modal_open(_s: &App) -> bool { false }

/// Consumes `Enter`, plain printable text, `Backspace`, and `Delete` while a pending annotations
/// or quote loading/retry/reload popover is open so keys cannot edit or submit the composer.
#[inline]
pub(crate) fn swallow_pending_key(_s: &App, _ev: &KeyEvent, _tx: &Tx) -> bool { false }

pub(crate) fn has_pending_comment(_s: &App, _srv: &ServerKey, _sid: &str, _id: &str) -> bool { false }
pub(crate) fn pending_focused_comment(_s: &App, _srv: &ServerKey, _sid: &str) -> Option<Option<String>> { None }
pub(crate) fn pending_comments_for(_s: &App, _srv: &ServerKey, _sid: &str) -> Vec<(String, String, Range, String)> { Vec::new() }
pub(crate) fn pending_comments_version(_s: &App, _srv: &ServerKey, _sid: &str) -> u64 { 0 }

pub(super) fn render_quote_editor_overlay(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    crate::quote::split::render_editor_overlay(s, cx)
}

pub(super) fn is_quote_toolbar_open(s: &App) -> bool { crate::quote::split::is_toolbar_open(s) }

pub(super) fn is_line_comment_toolbar_open(s: &App) -> bool {
    matches!(s.kernel.slots.get(&LINE_COMMENTS).selection, selection::State::Shown(_))
}

pub(super) fn render_quote_toolbar_overlay(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    crate::quote::split::render_toolbar_overlay(s, cx)
}

pub(super) fn render_line_comment_toolbar_overlay(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    (eager_module().lc_selection_toolbar)(s, &crate::palette::pal(s.dark(cx)), cx).into_iter().collect()
}

pub(super) fn is_quote_escape_open(s: &App) -> bool {
    crate::quote::split::is_escape_open(s)
}

pub(super) fn is_comment_selection_escape_open(s: &App) -> bool {
    let loaded = || matches!(s.kernel.slots.get(&LINE_COMMENTS).selection, selection::State::Settling { .. } | selection::State::Shown(_));
    loaded()
}

#[inline]
pub(super) fn saved_checked_empty(s: &App) -> bool {
    { let _unused = s; false }
}

pub(super) fn add_comment_with_id(s: &mut App, args: AddCommentArgs, tx: &mut Tx) {
    (eager_module().lc_add_with_id)(s, args, tx);
}
pub(super) fn update_comment_by_id(s: &mut App, srv: &ServerKey, sid: &str, id: &str, c: String) -> bool {
    (eager_module().lc_update_by_id)(s, srv, sid, id, c)
}
pub(super) fn set_focused_comment(s: &mut App, srv: &ServerKey, sid: &str, id: Option<&str>, tx: &mut Tx) {
    (eager_module().lc_set_focused)(s, srv, sid, id, tx);
}
pub(super) fn remove_line_comment(s: &mut App, srv: &ServerKey, sid: &str, id: &str) {
    (eager_module().lc_remove)(s, srv, sid, id);
}
pub(super) fn clear_line_comments(s: &mut App, srv: &ServerKey, sid: &str) {
    (eager_module().lc_clear)(s, srv, sid);
}
pub(super) fn open_line_comment_card(s: &mut App, key: u64, tx: &mut Tx) {
    (eager_module().lc_open_card)(s, key, tx);
}
pub(super) fn remove_line_comment_card(s: &mut App, key: u64) {
    (eager_module().lc_remove_card)(s, key);
}
pub(super) fn restore_discarded_comment(s: &mut App, d: Discarded, tx: &mut Tx) {
    (eager_module().lc_restore_discarded)(s, d, tx);
}
pub(super) fn line_comment(s: &mut App, spot: &Spot, event: machine::Event, tx: &mut Tx) {
    (eager_module().lc_event)(s, spot, event, tx);
}
pub(super) fn line_comment_field(s: &mut App, spot: &Spot, event: FieldEvent, tx: &mut Tx) -> bool {
    (eager_module().lc_field)(s, spot, event, tx)
}
pub(super) fn line_comment_config(s: &App, spot: &Spot) -> Config {
    (eager_module().lc_config)(s, spot)
}
pub(super) fn line_comments_modifiers(s: &mut App, mods: Mods, tx: &mut Tx) -> bool {
    (eager_module().lc_modifiers)(s, mods, tx)
}
pub(super) fn poll_line_comments(s: &mut App, tx: &mut Tx) -> bool {
    (eager_module().lc_poll)(s, tx)
}
pub(super) fn poll_saved(s: &mut App) -> bool {
    (eager_module().lc_poll_saved)(s)
}
pub(super) fn selection_dispatch(s: &mut App, event: selection::Event, tx: &mut Tx) -> bool {
    (eager_module().lc_selection_dispatch)(s, event, tx)
}

