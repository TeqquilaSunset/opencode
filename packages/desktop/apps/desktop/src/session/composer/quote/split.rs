//! Desktop host adapter for `opencode-feature-annotations::quote` (timeline/Markdown/terminal
//! quote toolbar, composer comment cards, and floating quote-comment editor): calls
//! `opencode_feature_annotations::quote` directly with zero indirection.

#![deny(unsafe_code)]

use opencode_feature_annotations::quote;
use opencode_feature_annotations::quote::comment::Anchor;
use opencode_feature_annotations::quote::{SelectionUpdate, SendResult};
use rune::{Cx, El, Mods, SelectionChange, TextMark, Tx, Waker};
use serde_json::Value;
use session_view::palette::Pal;

use crate::App;

pub(crate) fn setup_waker(s: &mut App, w: Waker) {
    quote::setup(s, w);
}

pub(crate) fn is_editor_open(s: &App) -> bool {
    s.kernel.slots.get(&super::QUOTE).comment.key().is_some()
}

pub(crate) fn is_toolbar_open(s: &App) -> bool {
    s.kernel.slots.get(&super::QUOTE).offered()
}

pub(crate) fn is_escape_open(s: &App) -> bool {
    s.kernel.slots.get(&super::QUOTE).offered()
}

pub(crate) fn render_editor_overlay(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    quote::editor::view::<App>(s, &crate::palette::pal(s.dark(cx)), cx).into_iter().collect()
}
pub(crate) fn render_toolbar_overlay(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    quote::toolbar::<App>(s, &crate::palette::pal(s.dark(cx)), cx).into_iter().collect()
}
pub(super) fn chips(s: &App, p: &Pal) -> Vec<El> {
    quote::cards::chips::<App>(s, p)
}
pub(super) fn editor_modifiers(s: &mut App, mods: Mods, tx: &mut Tx) -> bool {
    quote::editor::modifiers(s, mods, tx)
}
pub(super) fn can_quote(s: &App, selected: &str) -> bool {
    quote::can_quote(s, selected)
}
pub(super) fn can_quote_active_markdown(s: &App) -> bool {
    quote::can_quote_active_markdown(s)
}
pub(super) fn dismiss(s: &mut App, tx: &mut Tx) -> bool {
    quote::dismiss(s, tx)
}
pub(super) fn markdown_selection_changed(s: &mut App, sid: &str, path: &str, scroll_key: &str, up: SelectionUpdate<'_>, tx: &mut Tx) {
    quote::markdown_selection_changed(s, sid, path, scroll_key, up, tx);
}
pub(super) fn marks(s: &App) -> Vec<TextMark> {
    quote::marks(s)
}

/// Polls `composer_quote` and drives `quote::poll`.
pub(super) fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    quote::poll(s, now, tx)
}
pub(super) fn quote_active_markdown(s: &mut App, tx: &mut Tx) -> bool {
    quote::quote_active_markdown(s, tx)
}
pub(super) fn quote_selected(s: &mut App, selected: &str, tx: &mut Tx) {
    quote::quote_selected(s, selected, tx);
}
pub(super) fn quote_selected_from(s: &mut App, selected: &str, src: Value, comment: bool, anchor: Option<Anchor>, tx: &mut Tx) {
    quote::quote_selected_from(s, selected, src, comment, anchor, tx);
}
pub(super) fn selected_in(s: &App, message: &str) -> Option<String> {
    quote::selected_in(s, message)
}
pub(super) fn selection_changed(s: &mut App, change: &SelectionChange, tx: &mut Tx) {
    quote::selection_changed(s, change, tx);
}
pub(super) fn send_result(s: &mut App, id: &str, result: SendResult) {
    quote::send_result(s, id, result);
}
pub(super) fn typed(s: &mut App, tx: &mut Tx) {
    quote::typed(s, tx);
}
