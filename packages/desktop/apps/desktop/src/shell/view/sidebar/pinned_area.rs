//! Tabs mode's pinned area (`packages/app/src/shell/titlebar/pinned-area.tsx`, `pinned-area.css`,
//! #64668): loose pinned sessions and accordion-collapsible colored pin groups, rendered vertically
//! in side tabs and horizontally as icon-only pinned tabs in top tabs.
//!
//! The vertical/horizontal view builders, group chrome, and context menus in [`split`] sit
//! behind `#[rune::split("pinned_tabs")]`, while [`SESSIONS_STACK`], [`SHORTCUT_LIMIT`],
//! [`has_visible_items`], and [`take_shortcut_uids`] stay eager so Frame 0 with zero visible pins
//! triggers no chunk load and preserves reactive subscriptions. While visible pins wait on the
//! chunk (or after a retryable/stale load failure), [`vertical`], [`vertical_with_nav`], and
//! [`horizontal`] return a compact placeholder or retry/reload control instead of `None` so side
//! tabs never show a false empty state or strand pinned navigation.

#![deny(unsafe_code)]

mod split;

use rune::{El, Icon};

use crate::App;
use crate::palette::Pal;
use crate::tabs::pins::{self, PinColor, PinItem};

macro_rules! split_call {
    ($fn:ident $(, $arg:expr)*) => {
        split::$fn($($arg),*)
    };
}

/// `sessions-stack` (`packages/ui/src/icons/catalog.ts:393`): Home's glyph in every layout
/// (`packages/app/src/shell/titlebar/titlebar.tsx:427,438`, `opencode#66594`).
pub(crate) static SESSIONS_STACK: Icon = Icon {
    name: "sessions-stack",
    view: 16.0,
    body: r#"<path d="M3.5 3.5H12.5M1.5 5.5V12.5H14.5V5.5H12.5H3.5H1.5Z" stroke-linecap="round" stroke-linejoin="round" stroke="currentColor"/>"#,
};

/// Maximum number of keyboard-shortcut badges (`⌘1–9`) resolved for pinned sessions.
pub(crate) const SHORTCUT_LIMIT: usize = 9;

/// Allocation-free check matching [`pins::visible_items`]: whether any pinned item is visible
/// (subscribes to `PINS`, server visibility, and Recent's hide preferences identically).
pub(crate) fn has_visible_items(s: &App) -> bool {
    pins::state(s).doc.items.iter().any(|item| match item {
        PinItem::Session(r) => pins::ref_visible(s, r),
        PinItem::Group(g) => g.sessions.iter().any(|r| pins::ref_visible(s, r)),
    })
}

/// Writes up to [`SHORTCUT_LIMIT`] non-closing UIDs from `order` into `out`, filtering before
/// truncating so a pending close in the top 9 promotes the next item identically to
/// `App::nav_order().iter().take(9)`.
pub(crate) fn take_shortcut_uids<'a>(s: &App, order: &'a [String], out: &mut [&'a str; SHORTCUT_LIMIT]) -> usize {
    let _ = s.kernel.slots.get(&crate::tabs::strip_motion::STRIP_MOTION);
    let mut len = 0;
    for uid in order {
        if !crate::tabs::strip_motion::closing_uid(s, uid) {
            out[len] = uid.as_str();
            len += 1;
            if len == out.len() {
                break;
            }
        }
    }
    len
}

/// 10×10 rounded-2 colored square (`[data-slot="pinned-group-rect"]`).
pub(crate) fn group_square(c: PinColor, dark: bool) -> El {
    split_call!(group_square, c, dark)
}

/// Vertical `PinnedArea` for side tabs, with a divider below it when `divider`.
pub(crate) fn vertical(s: &App, p: &Pal, divider: bool) -> Option<El> {
    if !has_visible_items(s) {
        return None;
    }
    split_call!(vertical, s, p, divider)
}

/// Vertical `PinnedArea` using a caller-supplied `nav_order` (only the first `SHORTCUT_LIMIT`
/// non-closing UIDs are inspected, and only while shortcut hints are active).
pub(crate) fn vertical_with_nav(s: &App, p: &Pal, divider: bool, nav_order: &[&str]) -> Option<El> {
    if !has_visible_items(s) {
        return None;
    }
    split_call!(vertical_with_nav, s, p, divider, nav_order)
}

/// Horizontal `PinnedArea` for top tabs (`pinned-area.tsx`, `orientation="horizontal"`):
/// leading divider, icon-only pinned sessions and outlined groups, trailing divider.
pub(crate) fn horizontal(s: &App, p: &Pal) -> Option<El> {
    if !has_visible_items(s) {
        return None;
    }
    split_call!(horizontal, s, p)
}

/// A header's chevron that shows immediately with the pointer over the header's row or with the
/// keyboard's focus on its toggle (the ancestor keyed `toggle`), and always where the pointer
/// cannot hover (`pinned-area.tsx:376`, `recent-sessions.tsx:1222-1225`, opencode#66265).
/// It rotates over 150 ms when toggled.
pub(super) fn group_chevron(p: &Pal, open: bool, toggle: &str) -> El {
    split_call!(group_chevron, p, open, toggle)
}

