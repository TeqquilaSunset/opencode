//! Where a link clicked in the client goes: there is no embedded browser, a web link opens in
//! the system default browser, `mailto:` in the mail client, and an app-scheme link is copied.
//! Only a person's click opens the system browser; a plugin's or the agent's `Links:Open` does
//! not. Artifact links are refused when no preview surface can show them.

use browser_policy::{
    AppSchemeAction, AppSchemeSource, classify_app_link, destination_origin, is_file_scheme,
    is_http_with_credentials,
};
use opencode_i18n::t;
use opencode_kernel::AppFeedback;
use opencode_kit::servers::ServerKey;
use rune::Tx;

use crate::App;

/// `url` when the OS default browser can open it: a credential-free `http:` or `https:` page,
/// not `about:blank`, `chrome:`, `data:`, or embedded credentials.
pub(crate) fn external_url(url: &str) -> Option<&str> {
    destination_origin(url).map(|_| url.trim())
}

/// Whether `url` is a local/loopback/unspecified HTTP(S) address (`127.0.0.0/8`, `0.0.0.0/8`,
/// `localhost`, `*.localhost`, `[::1]`, `[::]`, IPv4-mapped IPv6, octal/hex/decimal forms).
pub(crate) fn is_local_or_loopback_http_url(url: &str) -> bool {
    let Some(origin) = destination_origin(url) else { return false };
    let Some((_, authority)) = origin.split_once("://") else { return false };
    let host = if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    browser_policy::is_local_or_loopback_host(host)
}

impl App {
    /// Resolves the canonical `ServerKey` that owns session `sid`, checking the checked-out
    /// server first (route, open non-draft tab, or loaded session), then `session_server_key`
    /// before falling back to `active`.
    pub fn server_for_session(&self, sid: Option<&str>) -> ServerKey {
        let active = crate::servers::runtime::active(self);
        if let Some(id) = sid {
            let on_active = matches!(&*self.route, crate::Route::Session { server, id: rid } if server == active && rid == id)
                || self.tabs.iter().any(|t| !t.is_draft() && t.server == *active && t.id == id)
                || self.session_untracked(id).is_some();
            if on_active {
                return active.clone();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(k) = crate::servers::runtime::session_server_key(self, id) {
                return k;
            }
        }
        active.clone()
    }

    /// Whether `url` clicked in session `sid` may be handed to the local OS default browser:
    /// refuses non-HTTP(S), credentialed URLs, and any local/loopback URL on a remote server.
    pub fn external_url_allowed_for_session(&self, sid: Option<&str>, url: &str) -> bool {
        let Some(clean) = external_url(url) else { return false };
        let remote = !crate::servers::runtime::is_local_sidecar(&self.server_for_session(sid));
        !(remote && is_local_or_loopback_http_url(clean))
    }

    /// Routes a web or app-scheme URL clicked by a person in session `sid`: web links open in
    /// the OS default browser, `mailto:` in the mail client, and app-scheme links are copied.
    pub fn route_web_or_app_link(&mut self, sid: Option<&str>, href: &str, tx: &mut Tx) {
        route(self, sid, href, true, false, tx);
    }

    /// Routes a web or app-scheme link initiated by a third-party plugin or tool call
    /// (`Links:Open`), refusing `artifact://` and same-server `/api/experimental/artifacts/...`
    /// preview grants and never handing a link to the system browser.
    pub fn route_plugin_web_or_app_link(&mut self, sid: Option<&str>, href: &str, agent: bool, tx: &mut Tx) {
        route(self, sid, href, false, agent, tx);
    }
}

/// Whether `url` names an artifact on the server owning session `sid`.
fn is_same_server_artifact_link(app: &App, sid: Option<&str>, url: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let key = app.server_for_session(sid);
        crate::servers::runtime::live_server_for_key(app, &key)
            .is_some_and(|srv| browser_policy::preview::artifact_link(url, &srv.base).is_some())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (app, sid, url);
        false
    }
}

/// Copies `text` to the clipboard and confirms it with a status toast.
fn copy_link_with_toast(app: &mut App, tx: &mut Tx, text: String) {
    tx.copy(text);
    app.toast_say(t!("common.copied").to_owned(), String::new());
}

/// Routes a clicked link `href` for session `sid`: web links go to the OS default browser only
/// for a person's click, `mailto:` opens the mail client, and app-scheme links are copied.
fn route(app: &mut App, sid: Option<&str>, href: &str, allow_artifacts: bool, agent: bool, tx: &mut Tx) {
    let trimmed = href.trim();
    if trimmed.is_empty()
        || is_file_scheme(trimmed)
        || browser_policy::preview::is_preview_scheme(trimmed)
        || browser_policy::preview::is_workspace_scheme(trimmed)
    {
        return;
    }
    if !allow_artifacts
        && (browser_policy::preview::is_artifact_scheme(trimmed)
            || is_same_server_artifact_link(app, sid, trimmed))
    {
        return;
    }
    if allow_artifacts
        && (browser_policy::preview::artifact_link(trimmed, "").is_some()
            || is_same_server_artifact_link(app, sid, trimmed))
    {
        app.toast_fail(t!("plugin.browser.failed.unavailable.title").to_owned(), String::new());
        return;
    }
    let is_http = trimmed.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("http://"))
        || trimmed.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    if is_http {
        if is_http_with_credentials(trimmed) {
            app.toast_fail(t!("plugin.browser.refused.credentials").to_owned(), String::new());
            return;
        }
        if destination_origin(trimmed).is_none() {
            return;
        }
        if agent || !app.live() {
            return;
        }
        if app.external_url_allowed_for_session(sid, trimmed) {
            crate::open_in::open_external(tx, trimmed);
        } else {
            app.toast_fail(t!("rune.browser.menu.pageUnavailable").to_owned(), String::new());
        }
        return;
    }
    if agent {
        return;
    }
    match classify_app_link(href, AppSchemeSource::Conversation) {
        Some(AppSchemeAction::Mail) => {
            if app.live() {
                crate::open_in::open_external(tx, href);
            }
        }
        Some(AppSchemeAction::Open) | Some(AppSchemeAction::Copy) => {
            copy_link_with_toast(app, tx, href.to_owned());
        }
        None => {}
    }
}
