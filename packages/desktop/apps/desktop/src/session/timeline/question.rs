//! Desktop host adapter for `opencode-feature-timeline-extras::question`
//! (`features/timeline-extras`).

pub use opencode_feature_timeline_extras::question::*;

use rune::{KeyEvent, Transition, Tx};
use rune_knobs::Knobs;

use crate::App;

pub(crate) static QUESTION: opencode_kernel::Slot<Dock> = opencode_kernel::Slot::new();

impl QuestionHost for App {
    fn question_dock(&self) -> &Dock {
        self.kernel.slots.get(&QUESTION)
    }

    fn question_dock_mut(&mut self) -> &mut Dock {
        self.kernel.slots.get_mut(&QUESTION)
    }

    fn knobs(&self) -> &Knobs {
        &self.diag.knobs
    }

    fn question_shown(&self) -> bool {
        session_view::dock::question::asking(self).is_some()
    }

    fn question_id(&self) -> Option<String> {
        session_view::dock::question::id(self)
    }

    fn question_takes_text(&self) -> bool {
        session_view::dock::question::takes_text(self)
    }

    fn question_type(&mut self, text: &str) {
        session_view::dock::question::type_text(self, text);
    }

    fn question_last(&mut self) {
        session_view::dock::question::go_last(self);
    }

    fn question_leave_field(&mut self) {
        session_view::dock::question::leave_field(self);
    }

    fn dock_morph(&mut self, tx: &mut Tx) {
        session_view::dock::morph(self, tx);
    }

    fn question_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        session_view::dock::question_key(self, ev, tx)
    }
}

impl App {
    pub fn question_shown(&self) -> bool {
        opencode_feature_timeline_extras::question::shown(self)
    }

    pub fn question_id(&self) -> Option<String> {
        opencode_feature_timeline_extras::question::id(self)
    }

    pub fn question_takes_text(&self) -> bool {
        opencode_feature_timeline_extras::question::takes_text(self)
    }

    pub fn question_type(&mut self, text: &str) {
        opencode_feature_timeline_extras::question::type_text(self, text);
    }

    pub fn question_last(&mut self) {
        opencode_feature_timeline_extras::question::go_last(self);
    }

    pub fn question_leave_field(&mut self) {
        opencode_feature_timeline_extras::question::leave_field(self);
    }

    pub fn morph(&mut self, tx: &mut Tx) {
        opencode_feature_timeline_extras::question::morph(self, tx);
    }

    pub fn question_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        opencode_feature_timeline_extras::question::key(self, ev, tx)
    }

    /// Whether the current route belongs to the active server peer (or is not a live session).
    pub(crate) fn on_active_peer(&self) -> bool {
        !matches!(
            &*self.route,
            crate::Route::Session { server, .. }
                if self.live()
                    && !crate::servers::runtime::same_peer_key(
                        server,
                        crate::servers::runtime::active(self),
                    )
        )
    }

    /// Moves focus onto the active dock (question or permission) or prompt composer when
    /// eligible. Skips a busy question form (whose dock handler would blur to nothing).
    pub(crate) fn focus_session_entry(
        &mut self,
        can_compose: bool,
        ring: bool,
        tx: &mut Tx,
    ) -> SessionEntryFocus {
        use session_view::dock::DockHost as _;

        let on_active = self.on_active_peer();
        let dock_req = on_active.then(|| self.dock_request()).flatten();
        let dock_shown = dock_req.is_some();
        let dock_busy_form = matches!(
            dock_req,
            Some(opencode_kit::model::Pending::Form { id, .. }) if self.dock_busy(id)
        );
        let eligible = crate::auto_focus_composer(tx)
            && (dock_shown || (can_compose && self.has_composer()));
        if !eligible {
            return SessionEntryFocus::Skipped;
        }
        blur_competing_fields(self);
        if dock_shown {
            if dock_busy_form {
                return SessionEntryFocus::Skipped;
            }
            session_view::dock::focus(self, tx);
            return SessionEntryFocus::Focused;
        }
        if let crate::Route::Session { id, .. } = &*rune::Tracked::untracked(&self.route)
            && crate::speech::system_screen_reader_active(self, tx)
        {
            let heading = if self.session_untracked(id).is_some_and(|s| s.parent.is_some()) { "title" } else { "title-heading" };
            if rune::Tracked::untracked(&self.composer).focused {
                self.composer.focused = false;
            }
            tx.focus_when_shown(heading, false);
            return SessionEntryFocus::Focused;
        }
        if !rune::Tracked::untracked(&self.composer).focused {
            self.composer.focused = true;
        }
        if tx.focused() != Some("prompt") || ring != tx.focus_visible() {
            tx.focus("prompt", ring);
        }
        SessionEntryFocus::Focused
    }

    /// Moves focus onto the opened session or draft's active dock (question or permission) or
    /// prompt composer, leaving roving keyboard focus in a `tablist` untouched when requested.
    pub(crate) fn focus_opened_entry(&mut self, can_compose: bool, keep_tablist_focus: bool, tx: &mut Tx) {
        if keep_tablist_focus {
            if rune::Tracked::untracked(&self.composer).focused {
                self.composer.focused = false;
            }
            return;
        }
        if self.focus_session_entry(can_compose, tx.focus_visible(), tx) == SessionEntryFocus::Skipped {
            if rune::Tracked::untracked(&self.composer).focused {
                self.composer.focused = false;
            }
            if tx.focused() == Some("prompt") {
                tx.blur();
            }
        }
    }
}

/// Outcome of [`App::focus_session_entry`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionEntryFocus {
    Focused,
    Skipped,
}

fn blur_competing_fields(app: &mut App) {
    if rune::Tracked::untracked(&app.search).focused {
        app.search.focused = false;
    }
    if app.kernel.slots.untracked(&crate::find::FIND).input.focused {
        app.kernel.slots.get_mut(&crate::find::FIND).input.focused = false;
    }
    crate::panels::blur_side_focus(app);
    if app.kernel.slots.untracked(&crate::panels::SIDE).active_pane_focus
        != crate::panels::SessionPane::Side
    {
        app.kernel.slots.get_mut(&crate::panels::SIDE).active_pane_focus =
            crate::panels::SessionPane::Side;
    }
    crate::plugin_host::blur_fields(app);
}

pub fn face_transition(s: &App) -> Transition {
    opencode_feature_timeline_extras::question::face_transition(s)
}

/// Advances or submits an armed single-select confirmation beat once its 120 ms hold elapses.
pub fn poll_confirm(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    s.kernel
        .slots
        .try_untracked(&QUESTION)
        .is_some_and(|d| d.confirm_armed())
        && session_view::dock::question::poll(s, now, tx)
}
