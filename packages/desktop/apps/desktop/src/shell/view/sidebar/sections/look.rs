//! Settled styling for side tab sections (#2707): 18 pt spacing between sections, faint neutral
//! wash and strong hairline ring on picked tab pills, and fixture scenes for adjacent sections and
//! multi-picked tabs.

use super::*;
use crate::shell::navigation::row::{Design, Shown};
use crate::tabs::sections::model::{Lines, SectionStyle};

/// Settled section style: 18 pt clear spacing around quiet section headers, and rows one or two lines
/// tall as Show on row asks (Recent's designs, `navigation/row/design.rs`).
pub(crate) fn section_style(s: &App) -> SectionStyle {
    let shown = shown(s);
    let lines = |under_project| if Design::of(shown, under_project, false).two_line() { Lines::Two } else { Lines::One };
    SectionStyle { loose: lines(false), grouped: lines(true) }
}

/// What the Show on row menu turns on, Server only while more than one server is connected.
pub(super) fn shown(s: &App) -> Shown {
    Shown::of(&s.settings.new_navigation, crate::servers::registry::visible(s).len())
}

/// Where a row stands in the list: `over` flies above the others (its section was just made);
/// `hidden` hides the in-list slot while the `SURFACE_POPOVER` drag/settle overlay draws it;
/// `bare` drops the project avatar under a project group's header, which already names it;
/// `moved`: it was in another section (or out of one) when the list last drew, outside a drag.
#[derive(Clone, Copy, Default)]
pub(super) struct Place {
    pub over: bool,
    pub hidden: bool,
    pub bare: bool,
    pub moved: bool,
}

/// A picked tab's neutral wash colour.
pub(super) fn pick_fill(p: &Pal) -> Color {
    p.text.alpha(if p.dark { 0.045 } else { 0.032 })
}

/// The ring on a picked pill: today's strong hairline.
pub(super) fn pill_ring(p: &Pal, picked: bool) -> Color {
    if !picked {
        Color::TRANSPARENT
    } else if p.forced {
        p.text
    } else {
        p.q.border_strong
    }
}

/// The wash behind a row's content.
pub(super) fn wash(color: Color) -> El {
    el().key("wash")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(6.0)
        .fill(color)
        .motion(Spring::NONE)
        .a11y_hidden()
}

/// Wraps a section tab pill (`role="tab"`) and its pinned trailing controls (`tail`, `acts`) as
/// siblings inside a presentational hover-group box so close/action buttons never nest inside
/// `role="tab"` while preserving exact geometry, fill, hover overlay, and focus-within reveal.
pub(super) fn tab_body(
    p: &Pal,
    row_h: f32,
    hover_bg: Color,
    tab: El,
    tail: Option<El>,
    acts: Option<El>,
) -> El {
    el().key("body")
        .role("none")
        .w_full()
        .h(row_h)
        .radius(6.0)
        .fill(p.bg_deep)
        .hover(hover_bg)
        .hover_group_focus()
        .child(tab)
        .children(tail)
        .children(acts)
}

/// Places a row's [`tab_body`] inside its keyed, transition- and `matched`-wired slot, leaving
/// `REACH` padding and any outer `marked_slot` muted-bell indicator outside the body wrapper.
pub(super) fn tab_slot(
    slot_key: &str,
    uid: &str,
    row_h: f32,
    place: Place,
    reduced_motion: bool,
    virtual_band: bool,
    body: El,
) -> El {
    let slot = super::apply_row_transition(
        el().key(slot_key).w_full().h(row_h + super::REACH * 2.0).py(super::REACH).motion(super::GLIDE),
        reduced_motion,
        virtual_band,
    );
    // A layout switch flies a tab between the titlebar's strip and the sidebar. A tab that just
    // moved within the list (into or out of a section) has no partner to fly from: it fades out
    // where it was and in where it lands (`row_motion`).
    let slot = if !place.moved {
        opencode_ui::virtual_key::with_stack_key_parts(&[crate::view::tab_strip::MATCHED, "-", uid], |k| slot.matched(k))
    } else {
        slot
    };
    slot.child(body)
}
