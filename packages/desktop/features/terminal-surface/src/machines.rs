//! Explicit terminal UI state machines: visual bell flash ([`Bell`]), phase-locked cursor blink
//! ([`CursorBlink`]), and pending keyboard focus claim
//! ([`FocusClaim`]).

#![forbid(unsafe_code)]

use std::time::Duration;

use rune::machine::Effects;

/// Visual bell flash along the top edge of the terminal pane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Bell {
    #[default]
    Quiet,
    Ringing {
        until: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BellEvent {
    Rang { now: f64 },
    Tick { now: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BellEffect {
    Wake(Duration),
    Expired,
}

impl Bell {
    pub fn is_ringing(self, now: f64) -> bool {
        matches!(self, Self::Ringing { until } if now < until)
    }

    pub fn expired(self, now: f64) -> bool {
        matches!(self, Self::Ringing { until } if now >= until)
    }

    pub fn step(&mut self, event: BellEvent) -> Effects<BellEffect> {
        match (*self, event) {
            (_, BellEvent::Rang { now }) => {
                *self = Self::Ringing { until: now + 0.14 };
                Effects::one(BellEffect::Wake(Duration::from_millis(145)))
            }
            (Self::Ringing { until }, BellEvent::Tick { now }) if now >= until => {
                *self = Self::Quiet;
                Effects::one(BellEffect::Expired)
            }
            _ => Effects::none(),
        }
    }
}

/// Seconds of terminal inactivity after which cursor blinking rests solid (matches Rune's `CaretBlink`).
pub const BLINK_IDLE_SECS: f64 = 60.0;

/// Phase-locked cursor blink: `epoch` anchors the 0.5 s cadence; the variant records the last
/// phase observed by polling so each half-period edge triggers one redraw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CursorBlink {
    Lit { epoch: f64 },
    Dim { epoch: f64 },
}

impl Default for CursorBlink {
    fn default() -> Self {
        Self::Lit { epoch: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BlinkEvent {
    Reset { now: f64 },
    Tick { now: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlinkEffect {
    Redraw,
    Wake(Duration),
}

impl CursorBlink {
    pub fn epoch(self) -> f64 {
        match self {
            Self::Lit { epoch } | Self::Dim { epoch } => epoch,
        }
    }

    pub fn is_resting(self, clock: f64) -> bool {
        (clock - self.epoch()).max(0.0) >= BLINK_IDLE_SECS
    }

    pub fn is_lit(self, clock: f64) -> bool {
        self.is_resting(clock) || ((clock - self.epoch()).max(0.0) % 1.0) < 0.5
    }

    pub fn next_edge(self, clock: f64) -> Duration {
        let dt = (clock - self.epoch()).max(0.0);
        Duration::from_secs_f64((0.5 - (dt % 0.5)).clamp(0.01, 0.5))
    }

    pub fn flips_at(self, now: f64) -> bool {
        self.is_lit(now) != matches!(self, Self::Lit { .. })
    }

    pub fn step(&mut self, event: BlinkEvent) -> Effects<BlinkEffect> {
        match event {
            BlinkEvent::Reset { now } => {
                *self = Self::Lit { epoch: now };
                Effects::none()
            }
            BlinkEvent::Tick { now } => {
                let epoch = self.epoch();
                let resting = self.is_resting(now);
                let next = if resting || self.is_lit(now) {
                    Self::Lit { epoch }
                } else {
                    Self::Dim { epoch }
                };
                let flipped = next != *self;
                *self = next;
                if resting {
                    return if flipped {
                        Effects::one(BlinkEffect::Redraw)
                    } else {
                        Effects::none()
                    };
                }
                let wake = self.next_edge(now);
                if flipped {
                    Effects::two(BlinkEffect::Redraw, BlinkEffect::Wake(wake))
                } else {
                    Effects::one(BlinkEffect::Wake(wake))
                }
            }
        }
    }
}

/// Pending keyboard-focus handoff to `grid::SCREEN_KEY` (`gui-plugins/src/terminal/focus-machine.ts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusClaim {
    #[default]
    Idle,
    Pending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusClaimEvent {
    Request,
    Poll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusClaimEffect {
    FocusScreen,
}

impl FocusClaim {
    pub fn is_pending(self) -> bool {
        matches!(self, Self::Pending)
    }

    pub fn step(&mut self, event: FocusClaimEvent) -> Effects<FocusClaimEffect> {
        match (*self, event) {
            (_, FocusClaimEvent::Request) => {
                *self = Self::Pending;
                Effects::none()
            }
            (Self::Pending, FocusClaimEvent::Poll) => {
                *self = Self::Idle;
                Effects::one(FocusClaimEffect::FocusScreen)
            }
            (Self::Idle, FocusClaimEvent::Poll) => Effects::none(),
        }
    }
}

/// Explicit keyboard-focus state for `grid::SCREEN_KEY` (driven by `on_focus_change` and
/// synced with `tx.focused()` during `poll_terminal`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenFocus {
    #[default]
    Unfocused,
    Focused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenFocusEvent {
    Changed { focused: bool },
}

impl ScreenFocus {
    #[inline]
    pub const fn is_focused(self) -> bool {
        matches!(self, Self::Focused)
    }

    #[inline]
    pub fn step(&mut self, event: ScreenFocusEvent) -> bool {
        let next = match event {
            ScreenFocusEvent::Changed { focused: true } => Self::Focused,
            ScreenFocusEvent::Changed { focused: false } => Self::Unfocused,
        };
        let changed = *self != next;
        *self = next;
        changed
    }
}
