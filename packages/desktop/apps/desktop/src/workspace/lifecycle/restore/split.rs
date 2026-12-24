//! Native desktop host adapter (`#[rune::split("restore_snapshots")]`) for
//! `opencode-feature-restore`'s offline transcript copies (`copies.rs`), binary session preview
//! encoder (`preview.rs`, `preview/previews.rs`), and debounced draft undo history (`undo.rs`),
//! plus the `App` snapshot-dispatch methods and `restore.persist` tick coordinator.
//!
//! Native desktop builds bypass the split slot via [`eager`]; `RESTORE_SNAPSHOTS_SPLIT` stays
//! unallocated and zero timers are armed while idle, and loading starts only on active demand
//! (missing-transcript `ask_copy`, settled preview/copy, stored/edited draft undo history after
//! storage readiness, meaningful timeline-place changes, or `trim_restore`).

#![deny(unsafe_code)]

use std::sync::atomic::Ordering;

use opencode_feature_restore::{RestoreHost, persist};
use opencode_kernel::KernelBuilder;
use opencode_storage::FlushReason;
use rune::{Tracked, Tx};

use self::eager as imp;
use super::{CleanPersistTick, DeferMode, InPersistTickGuard, RESTORE, SIDE_PERSIST, ScrollDeferEvent, urgent_persist_ver};
use crate::{App, Route};

pub(super) fn register(builder: &mut KernelBuilder<App>) { imp::register(builder); }
pub(super) fn note_flushed(s: &App, force: bool) { imp::note_flushed(s, force); }

/// Scheduled `restore.persist` system body (`stage::PERSIST_FLUSH`).
pub(super) fn poll_persist(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    if !s.persists() { return false; }
    let is_settings = s.window.is_settings();
    let mut changed = s.tell_storage_notice();
    if !is_settings && !s.kernel.slots.untracked(&RESTORE).hydrated() { imp::note_unhydrated(); changed |= s.hydrate_restore(); }
    changed |= crate::crash_notice::poll(s);
    let (cache, r) = (s.kernel.slots.untracked(&SIDE_PERSIST), s.kernel.slots.untracked(&RESTORE));
    let focused = Tracked::untracked(&s.window).focused;
    let blur_flush = !is_settings && cache.prev_focused.replace(focused) && !focused && r.has_pending_draft_debounce();
    let cur_urgent = urgent_persist_ver(s);
    let urgent_changed = cache.last_urgent.get() != Some(cur_urgent);
    if !changed && !blur_flush && !urgent_changed
        && let Some(c) = cache.clean_tick.get()
        && c.is_settings == is_settings && now.is_finite() && now < c.next_due_clock
        && c.tracked_epoch == rune::tracked::current_mutation_epoch() && c.checkout_ver == s.checkout.version()
        && !cache.has_async_work(c.async_outcome_gen) && !cache.hot.is_aborted() && !cache.rest.is_aborted()
        && (is_settings || r.hydrated()) && !persist::has_pending_restore_blobs(r)
    { let _ran = cache.step_scroll_defer(ScrollDeferEvent::Flush { has_tx: true }, Some(tx)); return false; }
    let urgent_pending = urgent_changed || r.has_pending_draft_debounce() || r.has_pending_route_draft_debounce();
    let missing_transcript = !is_settings && matches!(Tracked::untracked(&s.route), Route::Session { id, .. } if !Tracked::untracked(&s.transcripts).contains_key(id));
    let can_defer = !changed && !blur_flush && !rune::quitting() && crate::tick::can_throttle(s)
        && (crate::tick::is_persist_frame_busy() || crate::tick::is_scroll_or_drag_active())
        && (is_settings || r.hydrated()) && !persist::has_pending_restore_blobs(r) && !missing_transcript;
    let mode = if !can_defer {
        DeferMode::None
    } else if urgent_pending {
        DeferMode::Urgent
    } else {
        DeferMode::Normal
    };
    if !cache.step_scroll_defer(ScrollDeferEvent::Poll { now, mode }, Some(tx)) { return false; }
    let outcome_before = cache.async_outcome_gen.load(Ordering::Acquire);
    if blur_flush { s.kernel.slots.untracked(&SIDE_PERSIST).clean_tick.set(None); persist::poll_restore_side(s, false); imp::note_flushed(s, false); }
    { let _guard = InPersistTickGuard::enter(); changed |= imp::poll_persist_tick_side(s, now, tx, is_settings); }
    let (post_urgent, cache) = (urgent_persist_ver(s), s.kernel.slots.untracked(&SIDE_PERSIST));
    cache.last_urgent.set(Some(post_urgent));
    let next_clean = (!changed && !cache.has_async_work(outcome_before))
        .then(|| imp::clean_tick_next_due(s, now, is_settings)).flatten()
        .map(|next_due_clock| CleanPersistTick { tracked_epoch: rune::tracked::current_mutation_epoch(), checkout_ver: s.checkout.version(), async_outcome_gen: outcome_before, next_due_clock, is_settings });
    cache.clean_tick.set(next_clean);
    changed
}

impl App {
    pub fn save_on_close(&mut self) {
        if self.window.is_settings() {
            <App as RestoreHost>::before_close(self);
            <App as RestoreHost>::after_close(self);
            <App as RestoreHost>::storage_flush(self, FlushReason::Close, false);
            return;
        }
        self.flush_launch_saved();
        imp::save_on_close(self);
    }
    pub fn save_on_quit(&mut self) {
        if self.window.is_settings() { <App as RestoreHost>::after_quit(self); return; }
        self.flush_launch_saved();
        imp::save_on_quit(self);
    }
    pub(crate) fn arm_composer_draft_persist(&mut self, tx: &mut Tx) {
        if !crate::attended() || Tracked::untracked(&self.window).is_settings() || !matches!(*Tracked::untracked(&self.source), crate::Source::Live { .. }) { return; }
        let now = tx.clock();
        let flush = {
            let (v, r, srv) = (urgent_persist_ver(self), self.kernel.slots.untracked(&RESTORE), self.checkout.active_untracked());
            persist::arm_draft_persist(r, (v.composer, v.attach, v.quote, v.add_menu), (v.parked_drafts, v.tabs, v.route, v.checkout), srv, now, tx)
        };
        imp::arm_undo_settle(self, now, tx);
        if flush { let _paused = rune::tracked::Paused::new(); persist::flush_pending_active_draft(self); }
    }
    pub(crate) fn poll_places(&mut self, now: f64, tx: &mut Tx) -> bool { imp::poll_places(self, now, tx) }
    pub(crate) fn poll_preview(&mut self, now: bool) { imp::poll_preview(self, now); }
    pub(crate) fn poll_undo(&mut self, now: f64, tx: &mut Tx) { imp::poll_undo(self, now, tx); }
}

mod eager {
    use opencode_feature_restore::{persist, preview, undo};
    use opencode_kernel::KernelBuilder;
    use rune::{Tracked, Tx};
    use super::RESTORE;
    use crate::App;
    #[inline] pub(super) fn register(_builder: &mut KernelBuilder<App>) {}
    #[inline] pub(super) fn note_flushed(_s: &App, _force: bool) {}
    #[inline] pub(super) fn note_unhydrated() {}
    #[inline] pub(super) fn clean_tick_next_due(s: &App, now: f64, is_settings: bool) -> Option<f64> { persist::clean_tick_next_due(s, now, is_settings) }
    #[inline] pub(super) fn save_on_close(s: &mut App) { opencode_feature_restore::save_on_close(s); }
    #[inline] pub(super) fn save_on_quit(s: &mut App) { opencode_feature_restore::save_on_quit(s); }
    #[inline] pub(super) fn arm_undo_settle(s: &mut App, now: f64, tx: &mut Tx) {
        let (r, win, srv) = (s.kernel.slots.untracked(&RESTORE), &Tracked::untracked(&s.window).id, s.checkout.active_untracked());
        undo::arm_undo_settle(r, win, srv, Tracked::untracked(&s.composer), Tracked::version(&s.composer), now, tx);
    }
    #[inline] pub(super) fn poll_places(s: &mut App, now: f64, tx: &mut Tx) -> bool { opencode_feature_restore::poll_places(s, now, tx) }
    #[inline] pub(super) fn poll_preview(s: &mut App, now: bool) { preview::poll_preview_side(s, now); }
    #[inline] pub(super) fn poll_undo(s: &mut App, now: f64, tx: &mut Tx) { undo::poll_undo(s, now, tx); }
    #[inline] pub(super) fn poll_persist_tick_side(s: &mut App, now: f64, tx: &mut Tx, is_settings: bool) -> bool { persist::poll_persist_tick_side(s, now, tx, is_settings) }
}

