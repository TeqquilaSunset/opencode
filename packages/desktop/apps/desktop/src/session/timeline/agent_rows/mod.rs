//! Desktop host adapter for `opencode-feature-timeline-extras::agent_rows`
//! (`features/timeline-extras`).
//!
//! `AGENT_ROWS`, `Live`, `Run`, `step_of`, `step_of_summary`, `active_server_scope`,
//! `route_matches_active_server`, and `O(1)` empty/root-session fast paths stay eager in
//! the app module. All `<App as AgentRowsHost>` coercions and live subagent step/clock
//! transitions sit behind `#[rune::split("session_overlays")]` in `crate::todos::split`.

#![deny(unsafe_code)]

use std::collections::HashSet;

pub use opencode_feature_timeline_extras::agent_rows::{
    AgentRowsHost, Live, Run, step_of, step_of_summary,
};
use opencode_kit::model::{SessionInfo, ToolStatus, Transcript};
use rune::Tx;
use serde_json::Value;

use crate::App;
use crate::todos::split;

pub(crate) static AGENT_ROWS: opencode_kernel::Slot<Live> = opencode_kernel::Slot::new();

pub(crate) fn active_server_scope(s: &App) -> &str {
    crate::servers::runtime::active(s).as_str()
}

pub(crate) fn route_matches_active_server(s: &App) -> bool {
    match rune::Tracked::untracked(&s.route) {
        crate::Route::Session { server, .. } => {
            crate::servers::runtime::same_peer_key(server, s.checkout.active_untracked())
        }
        _ => true,
    }
}

impl AgentRowsHost for App {
    fn agent_rows(&self) -> &Live {
        self.kernel.slots.get(&AGENT_ROWS)
    }

    fn agent_rows_mut(&mut self) -> &mut Live {
        self.kernel.slots.get_mut(&AGENT_ROWS)
    }

    fn server_scope(&self) -> &str {
        active_server_scope(self)
    }

    fn active_route_matches_server(&self) -> bool {
        route_matches_active_server(self)
    }

    fn session_info(&self, id: &str) -> Option<&SessionInfo> {
        App::session_untracked(self, id)
    }

    fn transcript(&self, id: &str) -> Option<&Transcript> {
        rune::Tracked::untracked(&self.transcripts).get(id)
    }

    fn running_sessions(&self) -> &HashSet<String> {
        &self.running
    }

    fn child_job_running(&self, child: &str) -> bool {
        self.running_jobs_untracked().any(|j| {
            matches!(&j.kind, opencode_kit::model::JobKind::Subagent { child_session_id, .. } if child_session_id == child)
        })
    }

    fn child_job_of(&self, parent: &str) -> Option<&str> {
        self.running_jobs_untracked().find_map(|j| match &j.kind {
            opencode_kit::model::JobKind::Subagent { child_session_id, .. } if j.session_id == parent => Some(child_session_id.as_str()),
            _ => None,
        })
    }

    fn session_view_visible(&self) -> bool {
        !self.settings_open()
    }

    fn shows_run_clock(&self) -> bool {
        rune::Tracked::untracked(&self.settings).timeline_tiles()
    }

    fn live_timer_mode(&self) -> Option<session_view::activity::tiles::SubagentTimer> {
        if !self.shows_run_clock() || crate::speech::listening(self) {
            return None;
        }
        let mode = session_view::activity::tiles::timer_of(rune::Tracked::untracked(&self.diag.knobs).as_ref());
        (mode != session_view::activity::tiles::SubagentTimer::Rolling).then_some(mode)
    }

    fn drawn_subagent_row_matching(
        &self,
        session: &str,
        is_running: &mut dyn FnMut(&str, Option<&str>, Option<&ToolStatus>) -> bool,
    ) -> Option<bool> {
        let transcript = rune::Tracked::untracked(&self.transcripts).get(session);
        rune::Tracked::untracked(&self.timeline_fx.ends)
            .recall
            .has_drawn_subagent_row_matching(session, transcript, is_running)
    }

    fn poll_stamp(&self) -> Option<[(u64, u64); 3]> {
        Some([
            (rune::Tracked::id(&self.running), rune::Tracked::version(&self.running)),
            (rune::Tracked::id(&self.route), rune::Tracked::version(&self.route)),
            crate::session_cost::sessions_structural_version(self),
        ])
    }
}

impl App {
    pub fn note_agent(&mut self, ty: &str, data: &Value, sid: &str) -> bool {
        {
            (split::eager_module().ar_note_agent)(self, ty, data, sid)
        }
    }

    pub(crate) fn forget_agent_steps(&mut self, child: &str) {
        {
            (split::eager_module().ar_forget_steps)(self, child);
        }
    }

    pub fn agent_run(&self, parent: &str, call: &str, child: Option<&str>, status: &ToolStatus) -> Run {
        {
            (split::eager_module().ar_agent_run)(self, parent, call, child, status)
        }
    }

    pub fn run_started(&self, child: &str, call: Option<i64>) -> i64 {
        {
            (split::eager_module().ar_run_started)(self, child, call)
        }
    }

    pub fn run_clock(&self) -> i64 {
        {
            (split::eager_module().ar_run_clock)(self)
        }
    }
}

pub fn has_shown_running_subagent_row(s: &App, active_id: &str) -> bool {
    {
        (split::eager_module().ar_has_shown_running)(s, active_id)
    }
}

pub fn has_drawn_running_subagent_row(s: &App, session: &str) -> bool {
    {
        (split::eager_module().ar_has_drawn_running)(s, session)
    }
}

pub fn wake_for_reentered_row(s: &App) {
    {
        (split::eager_module().ar_wake_for_reentered)(s);
    }
}

pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    {
        (split::eager_module().ar_poll)(s, tx)
    }
}
