//! A browser page's sign-in to its server: the page (native's `index.html`) asks for the password,
//! may keep it on the device when the user says so, and signs out (`window.opencodeSignOut`).
//! A native window has none: its servers' credentials are the app's own.

/// Whether `url` is the server the page signed in to (its `?server=`).
pub(crate) fn is_page_server(url: &str) -> bool {
    can_sign_out() && crate::arg("--server").is_some_and(|server| server.trim_end_matches('/') == url.trim_end_matches('/'))
}

pub(crate) fn can_sign_out() -> bool {
    false
}

pub(crate) fn sign_out() {}

pub(crate) fn take_initial_pair_error() -> Option<String> {
    None
}
