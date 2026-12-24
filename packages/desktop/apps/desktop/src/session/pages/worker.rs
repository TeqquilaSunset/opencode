//! Page-fetch worker lanes: shares one process-wide elastic pool (`0..=2` `session-open-*`
//! foreground workers + `0..=1` `session-prefetch-*` background worker, retiring after 30 s idle
//! back to zero OS threads) across all connected servers, frees the raw JSON tree before decoding
//! scaled thumbnails, and collects the worker's mimalloc heap before parking.

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use opencode_kit::model::{Transcript, WireMessagePage};
use rune::Waker;
use rune::time::Instant;

use super::{DeliveredOutcome, DeliveredPage, ENTRIES, Fetch, FetchOpts, Job, Lane, LaneHealthEvent, MEMORY_BYTES, OwnedPage, Page, QueueEvent, QueueState, Shared, WorkerIo, bridge, now};

use super::SharedQueue;

/// Explicit scheduling state for a queued page-fetch job.
/// On native targets, transient foreground failures requeue with `Backoff` instead of sleeping on
/// a shared pool thread, so an unreachable remote server can never block healthy servers.
#[derive(Clone, Copy, Default)]
pub(super) enum RetryState {
    #[default]
    Ready,
    Backoff { not_before: Instant, attempt: u8 },
}

impl RetryState {
    fn is_ready(self, at: Instant) -> bool {
        match self { Self::Ready => true, Self::Backoff { not_before, .. } => at >= not_before }
    }

    fn next_delay(self, at: Instant) -> Option<Instant> {
        match self { Self::Backoff { not_before, .. } if not_before > at => Some(not_before), _ => None }
    }

    fn attempts(self) -> u8 {
        match self { Self::Ready => 0, Self::Backoff { attempt, .. } => attempt }
    }

    fn after_transient(self, at: Instant) -> Self {
        let attempt = self.attempts();
        Self::Backoff { not_before: at + backoff(u32::from(attempt)), attempt: attempt.saturating_add(1) }
    }
}

/// Maximum transient retry attempts for background `Lane::Resident` refreshes and reconnect bridges.
const MAX_BG_TRANSIENT_RETRIES: u8 = 3;

/// Selects the next ready job for `foreground`'s lane at priority `tier`:
/// - Foreground (`tier 0` -> `tier 1`): active routed session's newest page first (`P0`), then
///   most-recent explicit foreground open (`P1`).
/// - Background (`tier 0`..`tier 4`): active session's history/bridge reads first, then other
///   explicit history/bridge and resident refreshes (`P2`), then speculative prefetches (`P3`).
fn pick_job_tier(q: &super::Queue, foreground: bool, tier: u8, at: Instant) -> Option<usize> {
    let active = q.active_session.as_deref();
    let jobs = &q.jobs;
    if foreground {
        match tier {
            0 => jobs.iter().rposition(|j| j.retry.is_ready(at) && j.lane == Lane::Foreground && j.cursor.is_none() && active == Some(j.key.id.as_str())),
            1 => jobs.iter().rposition(|j| j.retry.is_ready(at) && j.lane == Lane::Foreground),
            _ => None,
        }
    } else {
        match tier {
            0 => jobs.iter().position(|j| j.retry.is_ready(at) && j.lane != Lane::Foreground && j.cursor.is_some() && !j.one && active == Some(j.key.id.as_str())),
            1 => jobs.iter().position(|j| j.retry.is_ready(at) && j.lane != Lane::Foreground && j.cursor.is_some() && active == Some(j.key.id.as_str())),
            2 => jobs.iter().position(|j| j.retry.is_ready(at) && j.lane != Lane::Foreground && j.cursor.is_some() && !j.one),
            3 => jobs.iter().position(|j| j.retry.is_ready(at) && j.lane != Lane::Foreground && (j.cursor.is_some() || j.lane == Lane::Resident)),
            4 => jobs.iter().rposition(|j| j.retry.is_ready(at) && j.lane != Lane::Foreground),
            _ => None,
        }
    }
}

mod pool;

/// Per-`Pages` abort-tag scope identifier natively (zero-sized no-op on native).
#[derive(Clone, Copy)]
pub(super) struct PoolId();

impl Default for PoolId {
    fn default() -> Self {
        Self()
    }
}

/// Aborts every in-flight `session-pages` HTTP fetch and wakes backoff pauses for `pool_id` natively.
pub(super) fn abort_pool(pool_id: PoolId) {
    let _ = pool_id;
}

/// Aborts every in-flight `session-pages` HTTP fetch and wakes backoff pauses for `(pool_id, epoch)` natively.
pub(super) fn abort_epoch(pool_id: PoolId, epoch: u64) {
    let _ = (pool_id, epoch);
}

/// Membership handle in the process-wide shared worker pool (no-op natively).
pub(super) struct PoolHandle(Option<u64>);

impl PoolHandle {
    #[cfg(feature = "frame-profile")]
    pub(super) fn none() -> Self { Self(None) }

    pub(super) fn register(shared: &Shared, io: &super::WorkerIo) -> Self {
        Self(Some(pool::register(Arc::downgrade(shared), io.clone())))
    }

    pub(super) fn notify(&self) {
        if self.0.is_some() { pool::notify(); }
    }
}

impl Drop for PoolHandle {
    fn drop(&mut self) {
        if let Some(id) = self.0.take() { pool::unregister(id); }
    }
}

fn stopped(q: &Shared) -> bool {
    let g = q.lock();
    matches!(&*g, QueueState::Stopped)
}

fn mark_answered(q: &Shared, epoch: u64) {
    let mut state = q.lock_mut();
    if matches!(&*state, QueueState::Running(inner) if inner.epoch == epoch) {
        state.step(QueueEvent::Health(LaneHealthEvent::Answered));
    }
}

/// Drops a trailing pagination cursor when a multi-message page returned fewer raw items than
/// requested (`raw_stubs_len < asked`), since the server already reached the start of the session.
pub(crate) fn effective_next_cursor(
    next_cursor: Option<String>,
    raw_stubs_len: usize,
    asked: usize,
    single_one: bool,
) -> Option<String> {
    if !single_one && asked > 0 && raw_stubs_len < asked {
        None
    } else {
        next_cursor
    }
}

/// Reads `job` from the server and hands each page to `out`; false when the pool stopped.
/// On native targets, a transient foreground failure requeues `job` with `RetryState::Backoff`
/// and returns immediately so shared pool threads never sleep during retries.
#[allow(clippy::too_many_arguments)]
pub(super) async fn read(q: &Shared, fetch: &Fetch, out: &Sender<DeliveredPage>, wake: &Waker, images: &rune::ImageCache, foreground: bool, mut job: Job) -> bool {
    if stopped(q) { return false; }
    let explicit_open = job.explicit_open();
    let publish = |job: &mut Job, wire: WireMessagePage, mut read: super::read::Read, asked: usize| {
        if stopped(q) { return; }
        let cursor = effective_next_cursor(wire.next_cursor, wire.stubs.len(), asked, job.one);
        let stubs = if job.one { Vec::new() } else { wire.stubs };
        let mut messages = wire.messages;
        // Shrink excess parser slack off the UI thread so initial adoption and merges never reallocate.
        messages.shrink_to_fit();
        let msg_count = messages.len();
        // Decode thumbnails eagerly only while this foreground job is still the active routed
        // session, never for speculative prefetches (`WARM` / hover) or tabs already left behind.
        let still_active = foreground && job.cursor.is_none() && {
            let guard = q.lock();
            match &*guard {
                QueueState::Running(inner) => inner.active_session.as_deref() == Some(job.key.id.as_str()),
                QueueState::Stopped => return,
            }
        };
        let prepared_imgs = if still_active { crate::attachments::prepare_images(&messages, images) } else { vec![] };
        read.inline_image_bytes = crate::attachments::inline_images(&messages).1;
        read.prepared = prepared_imgs.iter().map(|p| p.handle()).collect();
        read.thread = std::thread::current().name().unwrap_or("").to_owned();
        let wire_bytes = if read.bytes > 0 { read.bytes } else { read.inline_image_bytes + msg_count * 1024 };
        let img_weight: usize = prepared_imgs.iter().map(|p| p.weight()).sum();
        let history = job.cursor.is_some();
        // Pre-restamp and pre-build the `Send` `TranscriptIndex` off-UI for newest pages so
        // initial adoption moves `Vec<Message>` + `TranscriptIndex` into `App::transcripts` in O(1).
        let (messages, prepared_transcript) = if !history {
            match Transcript::prepare_page(job.key.id.clone(), messages) {
                Ok(t) => (Vec::new(), Some(t)),
                Err(m) => (m, None),
            }
        } else {
            (messages, None)
        };
        let owned = Box::new(OwnedPage {
            page: Page {
                epoch: job.epoch,
                explicit_open,
                key: job.key.clone(), messages, stubs, asked,
                cursor, history, read_of: bridge::ReadOf::of(job.cursor.as_deref(), job.one),
                bytes: wire_bytes + img_weight,
                images: prepared_imgs,
                read,
            },
            prepared: prepared_transcript,
        });
        let mut evicted = Vec::new();
        let outcome = {
            let mut state = q.lock_mut();
            let QueueState::Running(inner) = &mut *state else { return };
            // Clear active before waking the UI thread so an immediate re-enqueue cannot race.
            inner.active.remove(&job.active_key());
            if job.epoch == inner.epoch && !owned.page.history && super::ready::should_store(&inner.ready, &owned.page) {
                super::ready::insert_awaiting(
                    &mut inner.ready,
                    &inner.protected_tabs,
                    owned,
                    ENTRIES,
                    MEMORY_BYTES,
                    &mut evicted,
                )
            } else {
                DeliveredOutcome::Direct(owned)
            }
        };
        drop(evicted);
        let flight = job.flight.take();
        if out.send(((job.epoch, outcome), flight)).is_ok() { wake(); }
    };
    let mut effective_limit = job.limit.max(1);
    let first = foreground && job.cursor.is_none();
    if let Some((value, ..)) = job.preloaded.take() {
        mark_answered(q, job.epoch);
        if first { rune::marks::mark("session.read.received"); }
        let read = super::read::Read::default();
        publish(&mut job, value, read, effective_limit);
        return true;
    }
    let mut single_large = false;
    if first && matches!(job.retry, RetryState::Ready) { rune::marks::mark("session.read.sent"); }
    let answer = loop {
        if stopped(q) { return false; }
        let path = match &job.cursor {
            Some(message) if job.one => format!("/api/session/{}/message/{message}", job.key.id),
            Some(cursor) => format!("/api/session/{}/message?limit={effective_limit}&cursor={}", job.key.id, crate::switcher::encode(cursor)),
            None => format!("/api/session/{}/message?limit={effective_limit}&order=desc", job.key.id),
        };
        super::read::take_read();
        let fetched = fetch(&path, FetchOpts { explicit_open, single_message: single_large }).await;
        match fetched {
            Ok(value) => break Ok(value),
            Err(error) => {
                match &error.kind {
                    opencode_kit::wire_error::WireKind::TooLarge { limit: cap, length } => {
                        if !job.one && effective_limit > 1 { effective_limit = shrink_limit(effective_limit, *cap, *length); continue; }
                        if explicit_open && !single_large { single_large = true; continue; }
                    }
                    opencode_kit::wire_error::WireKind::PartialOutput { .. } if !job.one && effective_limit > 1 => {
                        effective_limit = (effective_limit / 2).max(1);
                        continue;
                    }
                    _ => {}
                }
                let bg_retry = !foreground && job.lane == Lane::Resident && job.retry.attempts() < MAX_BG_TRANSIENT_RETRIES;
                if (!foreground && !bg_retry) || !error.transient() || epoch_changed(q, job.epoch) { break Err(error); }
                eprintln!("opencode-rune: session read failed, retrying: {error}");
                {
                    enum Requeue { Requeued, Dropped, Obsolete(Job), Stopped }
                    let requeued = {
                        let mut state = q.lock_mut();
                        let at = now();
                        match &mut *state {
                            QueueState::Running(inner) if inner.epoch == job.epoch => {
                                inner.active.remove(&job.active_key());
                                let inactive_newest = foreground
                                    && job.cursor.is_none()
                                    && inner.active_session.as_deref() != Some(job.key.id.as_str());
                                // Do not retry a transient failure for a non-resident tab the reader already left.
                                if inactive_newest && !job.had_resident {
                                    forgive_if_no_fg(inner);
                                    Requeue::Dropped
                                } else {
                                    if inactive_newest {
                                        job.lane = Lane::Resident;
                                        forgive_if_no_fg(inner);
                                    } else if foreground {
                                        inner.health.step(LaneHealthEvent::TransientFailure(at));
                                    }
                                    job.limit = effective_limit;
                                    job.retry = job.retry.after_transient(at);
                                    if !inner.jobs.iter().any(|j| j.key.id == job.key.id && j.cursor == job.cursor && j.one == job.one) {
                                        inner.jobs.push_back(job);
                                    }
                                    Requeue::Requeued
                                }
                            }
                            QueueState::Running(_) => Requeue::Obsolete(job),
                            QueueState::Stopped => Requeue::Stopped,
                        }
                    };
                    match requeued {
                        Requeue::Requeued => { wake(); pool::notify(); return true; }
                        Requeue::Dropped => return true,
                        Requeue::Obsolete(returned) => { wake(); job = returned; break Err(error); }
                        Requeue::Stopped => return false,
                    }
                }
            }
        }
    };
    if answer.is_ok() { mark_answered(q, job.epoch); }
    match answer {
        Ok(value) => {
            if first { rune::marks::mark("session.read.received"); }
            let mut read = super::read::Read::default();
            if let Some(bytes) = super::read::take_read() {
                read.bytes = bytes;
            }
            publish(&mut job, value, read, effective_limit);
        }
        Err(error) => {
            {
                let mut state = q.lock_mut();
                if let QueueState::Running(inner) = &mut *state {
                    if job.epoch == inner.epoch && job.cursor.is_none() && !explicit_open {
                        inner.failed.insert(job.key.clone(), Instant::now() + Duration::from_secs(30));
                    }
                    inner.active.remove(&job.active_key());
                }
            }
            let read_of = bridge::ReadOf::of(job.cursor.as_deref(), job.one);
            let flight = job.flight.take();
            if out.send(((job.epoch, DeliveredOutcome::Err((job.key.clone(), read_of, explicit_open, error))), flight)).is_ok() { wake(); }
        }
    }
    true
}

/// Shrinks a message page limit after `TooLarge` so screenshot-heavy pages split under the 32 MiB
/// inline budget instead of failing the session load.
fn shrink_limit(current: usize, cap: u64, length: Option<u64>) -> usize {
    let half = (current / 2).max(1);
    match length {
        Some(len) if len > cap && cap > 0 => (((u128::from(current as u64) * u128::from(cap)) / (u128::from(len) * 2)) as usize).clamp(1, half),
        _ => half,
    }
}

/// 250 ms, 500 ms, 1 s, 2 s, then 4 s between transient foreground read retries.
fn backoff(attempt: u32) -> Duration { Duration::from_millis(250u64 << attempt.min(4)) }

fn epoch_changed(q: &Shared, epoch: u64) -> bool {
    let g = q.lock();
    !matches!(&*g, QueueState::Running(inner) if inner.epoch == epoch)
}

/// Cancels unstarted foreground newest-page jobs for left tabs, keeping preloaded boot pages and
/// promoted resident refreshes as `Lane::Resident`, and clears stale stall health when idle.
pub(super) fn cancel_inactive_fg(q: &mut super::Queue, active: Option<&str>) {
    let mut dropped = false;
    q.jobs.retain_mut(|j| {
        if j.lane != Lane::Foreground || j.cursor.is_some() || active == Some(j.key.id.as_str()) { return true; }
        if j.preloaded.is_some() || j.had_resident { j.lane = Lane::Resident; return true; }
        dropped = true;
        false
    });
    if dropped { forgive_if_no_fg(q); }
}

/// Clears `LaneHealth::Stalled` once cancelling or dropping an abandoned foreground retry leaves
/// zero foreground jobs queued or in flight.
fn forgive_if_no_fg(q: &mut super::Queue) {
    let queued = q.jobs.iter().any(|j| j.lane == Lane::Foreground);
    let active = q.active.iter().any(|(_, _, cursor, explicit)| cursor.is_none() && *explicit);
    if !queued && !active { q.health.step(LaneHealthEvent::Forgiven); }
}

impl super::Pages {
    /// Updates the currently routed session (`P0`), cancels unstarted foreground jobs for tabs
    /// the reader left, and aborts superseded in-flight foreground fetches natively so rapid
    /// tab switches never pile up abandoned downloads in the background.
    pub(crate) fn set_active(&self, id: Option<&str>) {
        {
            let mut last = self.last_active.borrow_mut();
            if last.as_deref() == id { return; }
            *last = id.map(Box::from);
        }
        let changed = self.with_queue_mut(None, |q| {
            if q.active_session.as_deref() == id { return None; }
            q.active_session = id.map(str::to_owned);
            cancel_inactive_fg(q, id);
            Some(q.pool_id)
        });
        if let Some(pool_id) = changed {
            let _ = pool_id;
            self.pool.notify();
        }
    }

    /// Lock-free check whether any pre-connect early read, queued/running worker job, or
    /// channel-buffered page result is still awaiting UI-thread adoption or disposal.
    #[inline]
    pub(crate) fn has_in_flight_work(&self) -> bool {
        self.shared.has_in_flight_pages()
            || self.early.as_ref().is_some_and(super::Early::is_in_flight)
    }

    /// How long the open lane has gone without an answer from the server, if it has.
    pub(crate) fn stalled_for(&self) -> Option<Duration> {
        if !self.shared.is_stalled() { return None; }
        self.with_queue(None, |q| q.health.stalled_for(now()))
    }

    /// Starts the silence over, as when the event stream comes back.
    pub(crate) fn forgive(&self) {
        {
            let mut guard = self.shared.lock_mut();
            guard.step(QueueEvent::Health(LaneHealthEvent::Forgiven));
            if let QueueState::Running(q) = &mut *guard { q.bump_epoch(); }
        }
        self.pool.notify();
    }
}

impl super::State {
    /// Lock-free O(1) check whether this server's `Pages` pool has any in-flight or unmerged page work.
    #[inline]
    pub(crate) fn has_in_flight_work(&self) -> bool {
        self.pool.as_ref().is_some_and(super::Pages::has_in_flight_work)
    }
}

