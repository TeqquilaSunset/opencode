//! Per-window poll cadence core for OpenCode (Rune), decoupled behind [`host::TickCadenceHost`].
//!
//! - [`host`]: object-safe [`host::TickCadenceHost`] boundary and pure-data DTOs (`HostEpochs`,
//!   `BgPlanStatus`, and `WakerTarget`).
//! - [`cadence`]: `PollCadence`, `Gate`, `IdleGates`, `IdleActivity`, `WakeEffect`, `CadenceWake`,
//!   `CadenceCells`, `step_poll_cadence`, `apply_wake`, and wake-key / interval constants.
//! - [`background`]: parked background-server `ParkedReadiness`, `BgUiStamp`, `BgServerCadence`,
//!   and `step_bg_server_cadence`.
//! - [`cert`]: `PreambleCache`, `DockFaceSnap`, `ScaleKey`, `HistoryKey`, `wrap_waker`,
//!   `ensure_wrapped_inbox_wake`, `run_preamble`, and `CadenceCertState` clean-frame certification.
//! - [`inputs`]: `QuietStamp`, `SlashPollStamp`, and `str_hash`.
//! - `perf` (`perf-monitor` feature): `PerfPollClock` 4 Hz cadence and trailing-wake state machine.
//! - [`line_reveal`]: `hash_pair`, `LineRevealStamp`, and `LineRevealQuiet`.
//! - [`second_clock`]: demand-driven 1 Hz `SecondClock` and `SecondClockUpdate`.
//! - [`skip_flags`]: `SKIP_*` deferral bitmasks, `QUIET_DYNAMIC_CLEAR_MASK`, `system_skip_flags`,
//!   and `should_skip_system`.
//! - [`timeline`]: `TimelineStamp`, `TimelineQuiet`, `TimelineQuietInput`, and
//!   `step_timeline_quiet`.
//!
//! All 10 modules are referenced directly by the desktop host facade and adapter
//! (`tick_cadence.rs`, `tick_cadence/adapter.rs`, `adapter/cert.rs`) remaining in
//! `apps/desktop/src/shell/`.

#![forbid(unsafe_code)]

pub mod background;
pub mod cadence;
pub mod cert;
pub mod host;
pub mod inputs;
pub mod line_reveal;
#[cfg(feature = "perf-monitor")]
pub mod perf;
pub mod second_clock;
pub mod skip_flags;
pub mod timeline;
