//! Shared helpers for desktop surface boundaries (`#[rune::split]`).

use std::collections::VecDeque;
use std::sync::Weak;

use opencode_i18n::t;
use opencode_kit::servers::ServerKey;
use rune::{PointerButton, Tx};
use crate::{App, Route, Source};

/// Maximum queued actions retained per split slot while its split chunk downloads.
pub(crate) const MAX_PENDING_ACTIONS: usize = 32;

/// Explicit coordination phase for loading and initializing a split split chunk.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum LoadPhase {
    #[default]
    Idle,
    /// Load requested by a caller; `retry` is consumed once when transitioning out of `Failed`.
    Requested { retry: bool },
    /// Module fetched and `init_state` has populated its state slots.
    Initialized,
    /// Latest load settled permanently failed (retryable only via explicit Retry or fresh user action).
    #[allow(dead_code)]
    Failed { stale: bool },
}

impl LoadPhase {
    #[inline]
    pub(crate) const fn is_requested(self) -> bool {
        matches!(self, Self::Requested { .. })
    }

    #[inline]
    pub(crate) const fn is_failed(self) -> bool {
        matches!(self, Self::Failed { .. })
    }
}

/// Captures server, connection generation, route, session, directory, and navigation index at
/// action enqueue time so deferred split replay never leaks into a different session or server.
#[derive(Clone)]
pub(crate) struct ActionOrigin {
    pub(crate) server: Option<ServerKey>,
    base: Option<String>,
    token: Weak<()>,
    route: Route,
    pub(crate) session: Option<String>,
    directory: Option<String>,
    target_session: Option<String>,
    target_known: bool,
    target_directory: Option<String>,
    nav_index: usize,
}

impl ActionOrigin {
    pub(crate) fn capture(app: &App) -> Self {
        Self::capture_for_session(app, None)
    }

    pub(crate) fn capture_for_session(app: &App, target_sid: Option<&str>) -> Self {
        let base = match rune::Tracked::untracked(&app.source) {
            Source::Live { server, .. } => Some(server.base.clone()),
            Source::Fixture => None,
        };
        let server = base.is_some().then(|| app.checkout.active_untracked().clone());
        let route = rune::Tracked::untracked(&app.route).clone();
        let session = match &route {
            Route::Session { id, .. } => Some(id.clone()),
            _ => None,
        };
        let dir_of = |sid: &str| {
            app.session_untracked(sid)
                .map(|i| i.directory.as_str().to_owned())
                .filter(|d| !d.is_empty())
        };
        let directory = session.as_deref().and_then(dir_of);
        let target_known = target_sid.is_some_and(|sid| app.session_untracked(sid).is_some());
        let target_directory = target_sid.and_then(dir_of);
        Self {
            server,
            base,
            token: app.server_jobs_token(),
            route,
            session,
            directory,
            target_session: target_sid.map(str::to_owned),
            target_known,
            target_directory,
            nav_index: app.nav.index(),
        }
    }

    /// True while the originating server checkout and live connection generation match `app`.
    pub(crate) fn matches_server(&self, app: &App) -> bool {
        if self.token.upgrade().is_none() {
            return false;
        }
        let cur_base = match rune::Tracked::untracked(&app.source) {
            Source::Live { server, .. } => Some(server.base.as_str()),
            Source::Fixture => None,
        };
        if cur_base.map(|s| s.trim_end_matches('/')) != self.base.as_deref().map(|s| s.trim_end_matches('/')) {
            return false;
        }
        match &self.server {
            Some(key) => {
                crate::servers::runtime::same_peer_key(key, app.checkout.active_untracked())
                    && !matches!(
                        rune::Tracked::untracked(&app.route),
                        Route::Session { server, .. } if !crate::servers::runtime::same_peer_key(server, key)
                    )
            }
            None => true,
        }
    }

    /// True when `matches_server` holds and an explicitly targeted session `sid` (even if not
    /// currently foreground) still exists and has not moved directories.
    pub(crate) fn matches_target_session(&self, app: &App, sid: &str) -> bool {
        if !self.matches_server(app) {
            return false;
        }
        let (known, orig_dir) = if self.target_session.as_deref() == Some(sid) {
            (self.target_known, self.target_directory.as_deref())
        } else if self.session.as_deref() == Some(sid) {
            (self.directory.is_some(), self.directory.as_deref())
        } else {
            (false, None)
        };
        if let Some(dir) = orig_dir {
            return app.session_untracked(sid).is_some_and(|i| i.directory.as_str() == dir);
        }
        if known {
            return app.session_untracked(sid).is_some();
        }
        true
    }

    /// True when the user is still on the exact same server, route, session, directory, and navigation step.
    pub(crate) fn matches_foreground(&self, app: &App) -> bool {
        if !self.matches_server(app) || app.settings_open() || app.nav.index() != self.nav_index {
            return false;
        }
        if rune::Tracked::untracked(&app.route) != &self.route {
            return false;
        }
        if let (Some(sid), Some(orig_dir)) = (self.session.as_deref(), self.directory.as_deref()) {
            return app.session_untracked(sid).is_some_and(|i| i.directory.as_str() == orig_dir);
        }
        true
    }

    /// True when this origin belongs to `key` (or its server token has already expired).
    pub(crate) fn belongs_to_server(&self, key: &ServerKey) -> bool {
        self.token.upgrade().is_none()
            || self.server.as_ref().is_some_and(|k| crate::servers::runtime::same_peer_key(k, key))
    }
}

/// Pushes `action` onto a bounded `VecDeque`, returning any evicted oldest entry.
pub(crate) fn push_bounded<T>(queue: &mut VecDeque<T>, action: T) -> Option<T> {
    let evicted = (queue.len() >= MAX_PENDING_ACTIONS).then(|| queue.pop_front()).flatten();
    queue.push_back(action);
    evicted
}

/// Handles raw UNC refusal, middle-clicks, and direct `http(s)`/`mailto` links synchronously
/// without downloading `workspace_code`. Returns `true` when the link was fully handled.
pub(crate) fn try_handle_immediate_link(
    s: &mut App,
    sid: Option<&str>,
    href: &str,
    tx: &mut Tx,
) -> bool {
    if browser_policy::is_raw_unc_href(href) {
        crate::status_toast::say(s, t!("rune.files.link.outside").to_owned(), href.trim().to_owned());
        return true;
    }
    let is_web = ["http:", "https:", "mailto:"]
        .iter()
        .any(|p| href.get(..p.len()).is_some_and(|h| h.eq_ignore_ascii_case(p)));
    if tx.button() == PointerButton::Middle {
        if is_web {
            s.route_web_or_app_link(sid, href, tx);
        }
        return true;
    }
    if is_web && !href.starts_with(opencode_ui::style::CODE_LINK) {
        if crate::plugin_host::open_link(s, href, tx) {
            return true;
        }
        s.route_web_or_app_link(sid, href, tx);
        return true;
    }
    false
}

/// Cancels pending foreground surface opens when navigating to another route.
pub(crate) fn on_navigation(s: &mut App) {
    crate::files::split::cancel_foreground_for_navigation(s);
    crate::terminal::split::cancel_pending_opens(s, "Terminal request cancelled: navigated away");
}

/// Cancels pending surface opens targeting the previous server when switching checkouts.
pub(crate) fn on_server_switch(s: &mut App) {
    crate::files::split::prune_stale_pending(s);
    crate::terminal::split::cancel_pending_opens(s, "Terminal request cancelled: server changed");
}

/// Cancels pending surface actions tied to a removed or torn-down server.
pub(crate) fn cancel_for_server(s: &mut App, key: &ServerKey) {
    crate::files::split::cancel_for_server(s, key);
    crate::terminal::split::cancel_for_server(s, key, "Terminal request cancelled: server removed");
}

pub(crate) fn reload_browser_page() -> bool {
    false
}