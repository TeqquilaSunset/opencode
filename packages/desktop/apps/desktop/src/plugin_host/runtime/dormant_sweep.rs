//! Desktop facade re-exporting `opencode_feature_plugin_dormancy::dormant_sweep`.

#![forbid(unsafe_code)]

pub(super) use opencode_feature_plugin_dormancy::dormant_sweep::{
    note_in_use, record_matches_active_settings_page,
    route_on_non_ready_server_cover, wake_settings,
};
pub(super) use opencode_feature_plugin_dormancy::dormant_sweep::{
    poll_active_sleep, sleep_unused,
};

/// Sleeps bundled plugin `id` right after booting it solely to capture a fresh dormant record.
pub(super) fn sleep_recorded(app: &mut crate::App, id: &str) -> bool {
    opencode_feature_plugin_dormancy::dormant_sweep::sleep_recorded(app, id)
}

