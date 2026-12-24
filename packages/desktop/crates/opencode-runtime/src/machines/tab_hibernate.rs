//! Pure policy and explicit warmth / wake-phase state machines for idle completed-subagent and
//! (native-only) background-tab hibernation.

use opencode_kit::servers::ServerKey;

const SUBAGENT_IDLE_SECS: f64 = 30.0;
/// Bounded re-check cadence only for rare transient auxiliary holds outside `Fingerprint`
/// (`submit::Held`, `echoes`, `QUEUE_OPS`, `REWIND`, `FORK`, `SHELLS`, unsettled transcript).
pub const BUSY_RECHECK_SECS: f64 = 60.0;
/// Short grace when an observation finds an already-overdue session (e.g. a newly completed
/// subagent or, natively, a tab pushed out of the MRU buffer) so tab-switch click frames
/// never double-scan or evict synchronously.
pub const CLICK_EVICT_DEFER_SECS: f64 = 1.0;
pub const CLOCK_EPS: f64 = 1e-6;
const NAV_DELAY: f64 = 0.25;
const NAV_MAX_WAIT: f64 = 1.0;

pub type SessionKey = (ServerKey, String);

/// Eviction policy for a hibernation sweep (mutually exclusive modes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepPolicy {
    /// Normal foreground sweep: on native desktop, evicts only completed non-open-tab subagents
    /// after `SUBAGENT_IDLE_SECS`; natively, also preserves `WARM_BACKGROUND_TABS` MRU
    /// background tabs and respects `TAB_IDLE_SECS` cooling grace.
    Timed { apply_evict: bool },
}

impl SweepPolicy {
    pub fn apply_evict(self) -> bool {
        {
            let Self::Timed { apply_evict } = self;
            apply_evict
        }
    }

    /// Whether this sweep may hibernate open background session tabs.
    /// Always `false` on native desktop (open-tab residency invariant); `true` natively.
    pub fn evicts_open_tabs(self) -> bool {
        let _ = self;
        false
    }

    pub fn warm_budget(self) -> usize {
        {
            let _ = self;
            0
        }
    }

    pub fn immediate_idle(self) -> bool {
        {
            let _ = self;
            false
        }
    }
}

/// Idle session category determining its hibernation grace window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoolKind {
    Subagent,
}

impl CoolKind {
    pub fn grace_secs(self) -> f64 {
        match self {
            Self::Subagent => SUBAGENT_IDLE_SECS,
        }
    }
}

/// Explicit warmth state machine for one resident session tracked by this window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TabWarmth {
    Active,
    Busy { recheck: bool },
    Cooling { idle_since: f64, kind: CoolKind },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmthInput {
    Active,
    Busy { recheck: bool },
    Idle(CoolKind),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WarmthOutcome {
    Keep { state: TabWarmth, due: Option<f64> },
    Evict { idle_since: f64, kind: CoolKind },
}

pub fn step_warmth(
    prev: Option<TabWarmth>,
    input: WarmthInput,
    now: f64,
    immediate_idle: bool,
) -> WarmthOutcome {
    let since = match prev {
        Some(TabWarmth::Cooling { idle_since, .. }) => idle_since,
        Some(TabWarmth::Active | TabWarmth::Busy { .. }) | None => now,
    };
    match input {
        WarmthInput::Active => WarmthOutcome::Keep {
            state: TabWarmth::Active,
            due: None,
        },
        WarmthInput::Busy { recheck } => WarmthOutcome::Keep {
            state: TabWarmth::Busy { recheck },
            due: recheck.then_some(now + BUSY_RECHECK_SECS),
        },
        WarmthInput::Idle(kind) => {
            if immediate_idle {
                return WarmthOutcome::Evict {
                    idle_since: since,
                    kind,
                };
            }
            let due = since + kind.grace_secs();
            if now + CLOCK_EPS >= due {
                WarmthOutcome::Evict {
                    idle_since: since,
                    kind,
                }
            } else {
                WarmthOutcome::Keep {
                    state: TabWarmth::Cooling {
                        idle_since: since,
                        kind,
                    },
                    due: Some(due),
                }
            }
        }
    }
}

/// Explicit wake-timer state machine for tab and subagent hibernation sweeps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SweepPhase {
    #[default]
    Idle,
    Armed {
        due: f64,
    },
    ScanDue {
        due: f64,
        deadline: f64,
        /// One outstanding wake can serve an extended trailing deadline.
        armed: f64,
    },
}

pub enum PhaseEvent {
    Navigated { now: f64 },
    Observed { now: f64, next_due: Option<f64> },
    Tick { now: f64 },
    Swept { next_due: Option<f64> },
}

pub enum PhaseEffect {
    None,
    WakeAt(f64),
    RunSweep,
}

pub fn step_phase(phase: &mut SweepPhase, event: PhaseEvent) -> PhaseEffect {
    match (*phase, event) {
        (SweepPhase::ScanDue { deadline, .. }, PhaseEvent::Navigated { now })
            if now + CLOCK_EPS >= deadline =>
        {
            PhaseEffect::RunSweep
        }
        (previous, PhaseEvent::Navigated { now }) => {
            let (deadline, armed) = match previous {
                SweepPhase::ScanDue {
                    deadline, armed, ..
                } => (deadline, armed),
                _ => (now + NAV_MAX_WAIT, now),
            };
            let due = (now + NAV_DELAY).min(deadline);
            if armed > now + CLOCK_EPS && armed <= due {
                *phase = SweepPhase::ScanDue {
                    due,
                    deadline,
                    armed,
                };
                PhaseEffect::None
            } else {
                *phase = SweepPhase::ScanDue {
                    due,
                    deadline,
                    armed: due,
                };
                PhaseEffect::WakeAt(due)
            }
        }
        // While navigation is settling, the pending full scan owns the deadline. It
        // samples all servers, so a narrower observation cannot disarm or replace it.
        (
            SweepPhase::ScanDue {
                due,
                deadline,
                armed,
            },
            PhaseEvent::Tick { now } | PhaseEvent::Observed { now, .. },
        ) => {
            if now + CLOCK_EPS >= due {
                PhaseEffect::RunSweep
            } else if now + CLOCK_EPS >= armed {
                *phase = SweepPhase::ScanDue {
                    due,
                    deadline,
                    armed: due,
                };
                PhaseEffect::WakeAt(due)
            } else {
                PhaseEffect::None
            }
        }
        (_, PhaseEvent::Observed { next_due: None, .. })
        | (_, PhaseEvent::Swept { next_due: None }) => {
            *phase = SweepPhase::Idle;
            PhaseEffect::None
        }
        (
            SweepPhase::Idle,
            PhaseEvent::Observed {
                next_due: Some(d), ..
            },
        )
        | (_, PhaseEvent::Swept { next_due: Some(d) }) => {
            *phase = SweepPhase::Armed { due: d };
            PhaseEffect::WakeAt(d)
        }
        // Re-arm whenever a tighter deadline arrives OR the previously armed deadline was already spent.
        (
            SweepPhase::Armed { due },
            PhaseEvent::Observed {
                now,
                next_due: Some(d),
            },
        ) if d + CLOCK_EPS < due || due <= now + CLOCK_EPS => {
            *phase = SweepPhase::Armed { due: d };
            PhaseEffect::WakeAt(d)
        }
        (SweepPhase::Armed { due }, PhaseEvent::Tick { now }) if now + CLOCK_EPS >= due => {
            PhaseEffect::RunSweep
        }
        _ => PhaseEffect::None,
    }
}
