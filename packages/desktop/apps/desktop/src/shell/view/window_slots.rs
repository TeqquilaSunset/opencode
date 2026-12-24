//! Resolves global window edge slots (`window.bottom` and `window.right`) for both the main
//! shell and popped-out Settings windows.

use opencode_plugin_spec::SlotName;
use rune::{Cx, col, row};

use crate::App;
use crate::palette::Pal;
use crate::plugin_host::WindowSlotRender;

/// Whether a global right-edge slot (a running `window.right` plugin) currently narrows
/// `window-main`, so `shell()` keeps `window-main` measured before any side panel mounts.
pub(super) fn has_right_edge(s: &App) -> bool {
    crate::plugin_host::has_running_slot(s, SlotName::WindowRight)
}

/// Resolves both global edge slots (`window.bottom` and `window.right`), reading layout sizes
/// strictly when a running plugin occupies that edge (zero resize cost while closed/dormant).
/// Resolves the global `window.top` strip slot without reading layout sizes when dormant/empty.
pub fn resolve_window_top(s: &App, p: &Pal, cx: &mut Cx<App>, include_route_session: bool) -> WindowSlotRender {
    let want = crate::plugin_host::has_running_slot(s, SlotName::WindowTop);
    let dims = want.then(|| cx.layout_size("zoom")).flatten().map(|[w, h]| [w.round(), h.round()]);
    crate::plugin_host::window_slot(s, p, SlotName::WindowTop, include_route_session, dims, col().key("plugin-window-top").w_full())
}

pub fn resolve_window_slots(
    s: &App,
    p: &Pal,
    cx: &mut Cx<App>,
    include_route_session: bool,
    right_top: f32,
    right_foot: f32,
    titlebar_h: f32,
) -> (WindowSlotRender, WindowSlotRender) {
    let want_bottom = crate::plugin_host::has_running_slot(s, SlotName::WindowBottom);
    let want_right = has_right_edge(s);
    let zoom_sz = (want_bottom || want_right).then(|| cx.layout_size("zoom")).flatten();
    let bottom_dims = want_bottom
        .then_some(zoom_sz)
        .flatten()
        .map(|[w, h]| [w.round(), (h - titlebar_h - right_top - right_foot).max(0.0).round()]);
    let body_layout_sz = want_right.then(|| cx.layout_size("window-body")).flatten();
    let right_dims = if want_right {
        let body_sz = body_layout_sz
            .or_else(|| zoom_sz.map(|[w, h]| [w, (h - titlebar_h).max(0.0)]));
        body_sz.map(|[w, h]| [w.round(), (h - right_top - right_foot).max(0.0).round()])
    } else {
        None
    };
    let bottom_host = col().key("plugin-window-bottom").w_full();
    let right_host = row().key("plugin-window-right").h_full().pt(right_top).pb(right_foot);
    let bottom = crate::plugin_host::window_slot(
        s,
        p,
        SlotName::WindowBottom,
        include_route_session,
        bottom_dims,
        bottom_host,
    );
    let right = crate::plugin_host::window_slot(
        s,
        p,
        SlotName::WindowRight,
        include_route_session,
        right_dims,
        right_host,
    );
    (bottom, right)
}
