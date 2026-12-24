//! Explicit state machines for incremental cold-chunk packing (`TabIdle`, `DriverState`,
//! `PackJobState`, `Driver`) and narrow structural fingerprints.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use opencode_kit::model::{ColdChunk, Transcript};
use opencode_kit::servers::ServerKey;
use rune::time::Instant;
use rustc_hash::FxHashMap;

use super::UNPACK_GRACE;
use super::host::{ColdPackReadiness, Fingerprint, ParkedFingerprint};


/// Per-session idle and post-unpack grace state tracked by [`Driver`].
#[derive(Clone, Copy, Debug)]
pub(super) enum TabIdle {
    Active { idle_since: Instant, grace_until: Option<Instant> },
    Cooling { since: Instant, grace_until: Option<Instant> },
}

impl TabIdle {
    fn grace_until(self) -> Option<Instant> {
        match self {
            Self::Active { grace_until, .. } | Self::Cooling { grace_until, .. } => grace_until,
        }
    }

    fn note_unpacked(prev: Option<Self>, at: Instant, is_active: bool) -> Self {
        let until = at + UNPACK_GRACE;
        let merged = prev.and_then(Self::grace_until).map_or(until, |g| g.max(until));
        match prev {
            Some(Self::Active { idle_since, .. }) if is_active => {
                Self::Active { idle_since: idle_since.max(at), grace_until: Some(merged) }
            }
            Some(Self::Cooling { since, .. }) if !is_active => {
                Self::Cooling { since, grace_until: Some(merged) }
            }
            _ if is_active => Self::Active { idle_since: at, grace_until: Some(merged) },
            _ => Self::Cooling { since: at, grace_until: Some(merged) },
        }
    }
}

/// Explicit state machine uniting cooldown timer, wake cancellation, and verified fingerprints
/// so illegal combinations (e.g. `Armed` without a fingerprint or `CancelPending` while `Armed`)
/// cannot be represented.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum DriverState {
    #[default]
    Dirty,
    /// Reset outside `poll` (`rest`) while a keyed wake was armed; must cancel `wake_key` next poll.
    CancelPending,
    Settled { fp: Fingerprint, parked_fp: ParkedFingerprint },
    Armed { due: Instant, fp: Fingerprint, parked_fp: ParkedFingerprint },
}

pub(super) enum DriverEvent {
    ResetAfterRest,
    ClearCancel,
    Completed { next_due: Option<Instant>, fp: Fingerprint, parked_fp: ParkedFingerprint },
}

pub(super) enum DriverEffect {
    None,
    WakeAfter(Duration),
    CancelWake,
}

/// Pure state transition for [`DriverState`] (never reads a clock internally).
pub(super) fn step_driver(state: &mut DriverState, event: DriverEvent, now: Instant) -> DriverEffect {
    match (*state, event) {
        (DriverState::Armed { .. } | DriverState::CancelPending, DriverEvent::ResetAfterRest) => {
            *state = DriverState::CancelPending;
            DriverEffect::None
        }
        (DriverState::Dirty | DriverState::Settled { .. }, DriverEvent::ResetAfterRest) => {
            *state = DriverState::Dirty;
            DriverEffect::None
        }
        (DriverState::CancelPending, DriverEvent::ClearCancel) => {
            *state = DriverState::Dirty;
            DriverEffect::CancelWake
        }
        (_, DriverEvent::ClearCancel) => DriverEffect::None,
        (DriverState::Armed { .. } | DriverState::CancelPending, DriverEvent::Completed { next_due: None, fp, parked_fp }) => {
            *state = DriverState::Settled { fp, parked_fp };
            DriverEffect::CancelWake
        }
        (_, DriverEvent::Completed { next_due: None, fp, parked_fp }) => {
            *state = DriverState::Settled { fp, parked_fp };
            DriverEffect::None
        }
        (_, DriverEvent::Completed { next_due: Some(due), fp, parked_fp }) => {
            *state = DriverState::Armed { due, fp, parked_fp };
            DriverEffect::WakeAfter(due.saturating_duration_since(now))
        }
    }
}

/// Parameters required to start an off-UI compression job.
pub(super) struct PackJobStart {
    pub(super) server: ServerKey,
    pub(super) session: String,
    pub(super) count: usize,
    pub(super) first_id: String,
    pub(super) last_id: String,
    pub(super) own_ver: u64,
    pub(super) cushion: usize,
    pub(super) is_active: bool,
    pub(super) rx: Receiver<ColdChunk>,
}

pub(super) struct CompletedPackJob {
    pub(super) server: ServerKey,
    pub(super) session: String,
    pub(super) count: usize,
    pub(super) first_id: String,
    pub(super) last_id: String,
    pub(super) own_ver: u64,
    pub(super) cushion: usize,
    pub(super) is_active: bool,
    pub(super) chunk: Option<ColdChunk>,
}

/// Explicit state machine for the single in-flight off-UI zstd compression job per server.
#[derive(Default)]
pub(super) enum PackJobState {
    #[default]
    Idle,
    Compressing {
        server: ServerKey,
        session: String,
        count: usize,
        first_id: String,
        last_id: String,
        own_ver: u64,
        cushion: usize,
        is_active: bool,
        rx: Receiver<ColdChunk>,
        peeked: RefCell<Option<ColdChunk>>,
    },
}

pub(super) enum PackJobEvent {
    Start(PackJobStart),
    TakeReady,
}

pub(super) enum PackJobEffect {
    None,
    Completed(CompletedPackJob),
}

impl PackJobState {
    #[inline]
    pub(super) fn is_compressing(&self) -> bool {
        matches!(self, Self::Compressing { .. })
    }

    /// O(1) non-destructive readiness check (peeks at most 1 finished chunk into `peeked`; also
    /// returns `true` if the worker channel disconnected so `poll_cold_pack` resets to `Idle`).
    pub(super) fn has_ready(&self) -> bool {
        match self {
            Self::Idle => false,
            Self::Compressing { rx, peeked, .. } => {
                if peeked.borrow().is_some() {
                    return true;
                }
                match rx.try_recv() {
                    Ok(chunk) => {
                        *peeked.borrow_mut() = Some(chunk);
                        true
                    }
                    Err(TryRecvError::Empty) => false,
                    Err(TryRecvError::Disconnected) => true,
                }
            }
        }
    }

    /// Cancels an in-flight compression job when `should_cancel` matches its session ID.
    #[inline]
    fn cancel_if(&mut self, should_cancel: impl Fn(&str) -> bool) {
        if let Self::Compressing { session, .. } = self && should_cancel(session) {
            *self = Self::Idle;
        }
    }

    /// Pure transition function for [`PackJobState`].
    pub(super) fn step(&mut self, event: PackJobEvent) -> PackJobEffect {
        match event {
            PackJobEvent::Start(job) => {
                *self = Self::Compressing {
                    server: job.server,
                    session: job.session,
                    count: job.count,
                    first_id: job.first_id,
                    last_id: job.last_id,
                    own_ver: job.own_ver,
                    cushion: job.cushion,
                    is_active: job.is_active,
                    rx: job.rx,
                    peeked: RefCell::new(None),
                };
                PackJobEffect::None
            }
            PackJobEvent::TakeReady => {
                if !self.has_ready() {
                    return PackJobEffect::None;
                }
                match std::mem::take(self) {
                    Self::Idle => PackJobEffect::None,
                    Self::Compressing {
                        server, session, count, first_id, last_id, own_ver, cushion, is_active, rx, peeked,
                    } => {
                        let chunk = peeked.into_inner().or_else(|| rx.try_recv().ok());
                        PackJobEffect::Completed(CompletedPackJob {
                            server, session, count, first_id, last_id, own_ver, cushion, is_active, chunk,
                        })
                    }
                }
            }
        }
    }
}

/// State hosted inside `session::pages::State` driving incremental 1-chunk-per-poll packing.
#[derive(Default)]
pub struct Driver {
    pub(super) state: DriverState,
    pub(super) job: PackJobState,
    pub(super) idle: FxHashMap<String, TabIdle>,
}

impl Driver {
    /// Called from `pages::State::rest` (no `tx` available): prunes evicted sessions and defers
    /// cancelling this server's `cold_pack_wake_key` to the next poll if currently armed.
    pub fn retain(&mut self, keep: &dyn Fn(&str) -> bool) {
        if !self.idle.is_empty() {
            self.idle.retain(|id, _| keep(id));
        }
        self.job.cancel_if(|id| !keep(id));
        step_driver(&mut self.state, DriverEvent::ResetAfterRest, Instant::now());
    }

    pub fn forget(&mut self, id: &str) {
        self.idle.remove(id);
        self.job.cancel_if(|s| s == id);
    }

    /// True while an off-UI compression job is in flight or holds an undrained completed chunk.
    #[inline]
    pub fn is_compressing(&self) -> bool {
        self.job.is_compressing()
    }

    /// True when an early-return calm guard (`tx.input_waiting()`, `opening`, `trace::held`)
    /// deferred a finished compression job or pending wake cancel that must be retried shortly.
    #[inline]
    pub(super) fn needs_deferred_retry(&self) -> bool {
        self.job.has_ready() || matches!(self.state, DriverState::CancelPending)
    }

    /// Non-swapping tri-state readiness probe for a parked server half (zero `Instant::now()`
    /// syscall; caller supplies `now_inst` once per poll).
    pub fn readiness(
        &self,
        pfp: ParkedFingerprint,
        now_inst: Instant,
    ) -> ColdPackReadiness {
        if self.job.is_compressing() {
            return if self.job.has_ready() { ColdPackReadiness::ReadyNow } else { ColdPackReadiness::Idle };
        }
        match self.state {
            DriverState::CancelPending => ColdPackReadiness::ReadyNow,
            DriverState::Dirty => {
                if pfp.transcripts_len == 0 && self.idle.is_empty() {
                    ColdPackReadiness::Idle
                } else {
                    ColdPackReadiness::ReadyNow
                }
            }
            DriverState::Settled { parked_fp, .. } => {
                if parked_fp != pfp { ColdPackReadiness::ReadyNow } else { ColdPackReadiness::Idle }
            }
            DriverState::Armed { due, parked_fp, .. } => {
                if parked_fp != pfp {
                    ColdPackReadiness::ReadyNow
                } else {
                    ColdPackReadiness::from_instant_due(due, now_inst)
                }
            }
        }
    }

    pub(super) fn note_unpacked(&mut self, id: String, at: Instant, is_active: bool) {
        match self.idle.entry(id) {
            Entry::Occupied(mut e) => {
                *e.get_mut() = TabIdle::note_unpacked(Some(*e.get()), at, is_active);
            }
            Entry::Vacant(v) => {
                v.insert(TabIdle::note_unpacked(None, at, is_active));
            }
        }
    }

    pub(super) fn sync_idle(
        &mut self,
        transcripts: &HashMap<String, Transcript>,
        active: Option<&str>,
        active_busy: bool,
        now: Instant,
    ) {
        if transcripts.is_empty() {
            if !self.idle.is_empty() {
                self.idle.clear();
            }
            return;
        }
        for id in transcripts.keys() {
            let is_active = active == Some(id.as_str());
            if let Some(slot) = self.idle.get_mut(id) {
                let prev = *slot;
                let grace = prev.grace_until().filter(|&g| now < g);
                *slot = if is_active {
                    let idle_since = match prev {
                        TabIdle::Active { idle_since, .. } if !active_busy => idle_since,
                        _ => now,
                    };
                    TabIdle::Active { idle_since, grace_until: grace }
                } else {
                    let since = match prev {
                        TabIdle::Cooling { since, .. } => since,
                        _ => now,
                    };
                    TabIdle::Cooling { since, grace_until: grace }
                };
            } else {
                let next = if is_active {
                    TabIdle::Active { idle_since: now, grace_until: None }
                } else {
                    TabIdle::Cooling { since: now, grace_until: None }
                };
                self.idle.insert(id.clone(), next);
            }
        }
        // Every key in `transcripts` is now in `self.idle`, so stale keys exist iff `self.idle`
        // is strictly larger; skip scanning buckets and probing `transcripts` when none exist.
        if self.idle.len() > transcripts.len() {
            self.idle.retain(|id, _| transcripts.contains_key(id));
        }
    }

    /// Read-only check returning `Some(now)` only when the driver needs to run, avoiding both
    /// `borrow_mut()` and `Instant::now()` on steady-state `Settled` frames.
    pub(super) fn poll_now(&self, fp: Fingerprint) -> Option<Instant> {
        if self.job.is_compressing() {
            return self.job.has_ready().then(Instant::now);
        }
        match self.state {
            DriverState::CancelPending => Some(Instant::now()),
            DriverState::Dirty => {
                (fp.transcripts_len > 0 || !self.idle.is_empty()).then(Instant::now)
            }
            DriverState::Settled { fp: last, .. } => (last != fp).then(Instant::now),
            DriverState::Armed { due, fp: last, .. } => {
                if last != fp {
                    Some(Instant::now())
                } else {
                    let now = Instant::now();
                    (now >= due).then_some(now)
                }
            }
        }
    }

}
