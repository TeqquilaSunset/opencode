//! Split-safe submodule facades (`unread`, `preferences`, `copy`, `generate_title`,
//! `rename_dialog`, `view`) re-exported from `session::menu` (and `session_menu_view`).
//!
//! Each entrypoint specializes `host` to `App` so callers outside `session/menu` keep their exact
//! call sites without forming a `SessionMenuHost` trait object on native desktop.

#![deny(unsafe_code)]

/// Split-safe facade for `opencode_feature_session_menu::unread`.
pub mod unread {
    pub use opencode_feature_session_menu::unread::current_generation;
    use opencode_kit::servers::ServerKey;

    use crate::App;

    pub fn poll(s: &mut App) -> bool {
        opencode_feature_session_menu::unread::poll(s)
    }

    pub fn ready(s: &App) -> bool {
        opencode_feature_session_menu::unread::ready(s)
    }

    pub fn manual(s: &App, server: &ServerKey, id: &str) -> bool {
        opencode_feature_session_menu::unread::manual(s, server, id)
    }

    pub fn set(s: &mut App, server: &ServerKey, root: &str, on: bool) {
        { opencode_feature_session_menu::unread::set(s, server, root, on); }
    }

    pub fn read(s: &mut App, id: &str) {
        { opencode_feature_session_menu::unread::read(s, id); }
    }
}

/// Split-safe facade for `opencode_feature_session_menu::preferences`.
pub mod preferences {
    pub use opencode_feature_session_menu::preferences::{
        Kind, current_generation, has_hidden, has_hidden_until_reply, hidden, hidden_at,
        hidden_until, muted, timed_hide_due,
    };
    use opencode_kit::servers::ServerKey;

    use crate::App;

    pub fn poll(s: &mut App) -> bool {
        opencode_feature_session_menu::preferences::poll(s)
    }

    pub fn silenced(s: &App, server: &ServerKey, id: &str) -> bool {
        opencode_feature_session_menu::preferences::silenced(s, server, id)
    }

    pub fn update(s: &mut App, kind: Kind, server: &ServerKey, id: &str, on: bool) {
        { opencode_feature_session_menu::preferences::update(s, kind, server, id, on); }
    }

    pub fn hide_until_reply(s: &mut App, server: &ServerKey, id: &str, active_ms: i64) {
        { opencode_feature_session_menu::preferences::hide_until_reply(s, server, id, active_ms); }
    }

    pub fn hide_until(s: &mut App, server: &ServerKey, id: &str, until_ms: i64) {
        { opencode_feature_session_menu::preferences::hide_until(s, server, id, until_ms); }
    }

    pub fn show_again(s: &mut App, server: &ServerKey, id: &str) {
        { opencode_feature_session_menu::preferences::show_again(s, server, id); }
    }

    pub fn show_expired(s: &mut App, now_ms: i64) -> bool {
        opencode_feature_session_menu::preferences::show_expired(s, now_ms)
    }

    pub fn forget(s: &mut App, server: &ServerKey, id: &str) {
        { opencode_feature_session_menu::preferences::forget(s, server, id); }
    }
}

/// Split-safe facade for `opencode_feature_session_menu::copy`.
pub mod copy {
    use opencode_feature_session_menu::Line;
    use opencode_kit::servers::ServerKey;

    use crate::App;

    pub fn submenu(s: &App, server: &ServerKey, id: &str) -> Option<Line> {
        super::super::copy_submenu(s, server, id)
    }
}

/// Split-safe facade for `opencode_feature_session_menu::export`: the two-item submenu is built
/// locally so the export implementation (Markdown rendering and export I/O) stays behind the
/// `session_menu` split chunk on native desktop.
pub mod export {
    use opencode_feature_session_menu::Line;
    use opencode_ui::popup::{self, Menu};

    pub fn submenu(enabled: bool) -> Line {
        let sub = Menu::new(opencode_i18n::t!("common.export"))
            .min_width(164.0)
            .item(popup::Item::new("export:json", opencode_i18n::t!("rune.session.exportJson")).enabled(enabled))
            .item(popup::Item::new("export:markdown", opencode_i18n::t!("rune.session.exportMarkdown")).enabled(enabled));
        Line::Sub { id: "export-menu".into(), title: opencode_i18n::t!("common.export").into(), enabled, menu: sub }
    }
}

/// Split-safe facade for `opencode_feature_session_menu::generate_title`.
pub mod generate_title {
    use opencode_kit::servers::ServerKey;

    use crate::App;

    pub fn regenerate(s: &mut App, server: &ServerKey, id: &str) {
        super::super::regenerate_title(s, server, id);
    }
}

/// Split-safe facade for `opencode_feature_session_menu::rename_dialog`.
pub mod rename_dialog {
    use opencode_feature_session_menu::Target;

    use crate::App;

    pub fn open(s: &mut App, t: &Target) {
        super::super::open_rename_dialog(s, t, None);
    }
}

/// Split-safe facade for `opencode_feature_session_menu::view` (re-exported as `session_menu_view`).
pub mod view {
    use opencode_feature_session_menu::Target;
    use rune::{El, TextStyle};
    use session_view::palette::Pal;

    use crate::App;

    pub fn field(s: &App, p: &Pal, target: &Target, style: TextStyle) -> Option<El> {
        super::super::view_field(s, p, target, style)
    }

}
