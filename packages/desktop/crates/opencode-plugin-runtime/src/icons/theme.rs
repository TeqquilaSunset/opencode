#![forbid(unsafe_code)]
//! Static theme and fallback icon resolution for [`super::resolve`].
//!
//! On native desktop, keeps a small Frame-0 match table of host-chrome and dormant built-in plugin
//! icons eager while deferring the full `rune_theme_opencode::icons::ALL` map behind a one-shot
//! hook (`register_theme_icon_lookup`) and an on-miss waker (`register_theme_icon_waker`).

use std::collections::HashMap;
use std::sync::OnceLock;

use rune::Icon;
use rune_theme_opencode::icons as ic;

/// Desktop's `clock` icon (`packages/ui/src/icons/catalog.ts`), as the Automations page draws it.
pub static CLOCK_ICON: Icon = Icon {
    name: "clock",
    view: 16.0,
    body: r#"<path d="M14.5 8C14.5 11.5899 11.5899 14.5 8 14.5C4.41015 14.5 1.5 11.5899 1.5 8C1.5 4.41015 4.41015 1.5 8 1.5C11.5899 1.5 14.5 4.41015 14.5 8Z" stroke="currentColor"/><path d="M8 4.5V8L10.5 9.75" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Desktop's `terminal` icon (`additional-icons.ts`): a prompt in a box.
pub static TERMINAL_ICON: Icon = Icon {
    name: "terminal-tab",
    view: 20.0,
    body: r#"<path d="M6.5 8L8.64286 10L6.5 12M10.9286 12H13.5M2 18H18V2H2V18Z" stroke="currentColor" stroke-linecap="square" fill="none"/>"#,
};


/// Looks up `name` across the full `rune_theme_opencode::icons::ALL` catalog, indexing it on
/// first use.
pub fn lookup_all_theme_icons(name: &str) -> Option<&'static Icon> {
    static BY_NAME: OnceLock<HashMap<&'static str, &'static Icon>> = OnceLock::new();
    BY_NAME.get_or_init(|| ic::ALL.iter().rev().map(|i| (i.name, *i)).collect()).get(name).copied()
}

/// Desktop's theme icon named `name`.
pub(super) fn theme_icon(name: &str) -> Option<&'static Icon> { lookup_all_theme_icons(name) }

/// Fallback icon lookup for standard panel icon names (matching `opencode-feature-panels`'s
/// `icon_by_name`).
pub fn panel_icon(name: &str) -> &'static Icon {
    match name {
        "globe" => &ic::GLOBE,
        // Desktop's `terminal` icon: the prompt in its box, as the terminal tabs draw it.
        "terminal" => &TERMINAL_ICON,
        "console" => &ic::CONSOLE,
        "review" => &ic::REVIEW,
        "code" => &ic::CODE_LINES,
        "file-tree" => &ic::FILE_TREE,
        "clock" => &CLOCK_ICON,
        _ => &ic::FOLDER,
    }
}
