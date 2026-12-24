//! Panel provider dispatch over the Psychoscript plugin panels.

use opencode_feature_panels::{
    ClosedTabInfo, PanelLauncherDesc, PanelRegistration, PanelSessionCtx, PanelTabDesc,
    PanelViewCtx, SessionPane,
};
use rune::{El, Tx};
use session_view::palette::Pal;

use crate::App;

pub(super) fn providers(app: &App) -> Vec<PanelRegistration> {
    crate::plugin_host::panels::providers(app)
}

pub(super) fn list(app: &App, ctx: &PanelSessionCtx<'_>) -> Vec<PanelTabDesc> {
    crate::plugin_host::panels::list(app, ctx)
}

pub(super) fn render(app: &App, p: &Pal, ctx: &PanelViewCtx<'_>) -> El {
    crate::plugin_host::panels::render(app, p, ctx)
}

pub(super) fn wide(app: &App, plugin: &str) -> bool {
    crate::plugin_host::panels::wide(app, plugin)
}

pub(super) fn launchers(app: &App, ctx: &PanelSessionCtx<'_>) -> Vec<PanelLauncherDesc> {
    crate::plugin_host::panels::launchers(app, ctx)
}

pub(super) fn closed(app: &mut App, plugin: &str, session: &str, tab: &str, tx: &mut Tx) {
    crate::plugin_host::panels::closed(app, plugin, session, tab, tx);
}

pub(super) fn closed_info(app: &App, plugin: &str, session: &str, tab: &PanelTabDesc) -> ClosedTabInfo {
    crate::plugin_host::panels::closed_info(app, plugin, session, tab)
}

pub(super) fn restore(
    app: &mut App,
    plugin: &str,
    session: &str,
    tab: &str,
    data: Option<&str>,
    tx: &mut Tx,
) -> bool {
    crate::plugin_host::panels::restore(app, plugin, session, tab, data, tx)
}

pub(super) fn home_pane(app: &App, plugin: &str) -> Option<SessionPane> {
    crate::plugin_host::panels::home_pane(app, plugin)
}
