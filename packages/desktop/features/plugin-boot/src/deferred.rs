//! Post-first-frame deferred plugin startup (`start_one_later`, `run_later_slice`, and
//! `spawn_read_folders`).
//!
//! On native targets, consecutive deferred steps are coalesced inside [`LATER_TURN_BUDGET`] (driven
//! by the explicit [`LaterTurn`] state machine) while yielding immediately whenever user input is
//! waiting. Steps whose changes stay off-screen (background `app_half` starts, bundled plugins that
//! immediately sleep via `dormant_sweep::sleep_recorded` with no static visible contribution,
//! OS-filtered/disabled built-ins, and empty folder scans) mark `tx.live_only()` so
//! `jobs::drain_window_jobs` skips redundant root commits and redraws.

#![forbid(unsafe_code)]

use std::collections::{HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};

use opencode_plugin_runtime::boot::BootEvent;
use opencode_plugin_runtime::machines::Trust;
use opencode_plugin_runtime::sources::Origin;
use opencode_plugin_runtime::sources::{Found, Tier};
use rune::Tx;

use super::core::{adopt_one, is_headless_sync};
use super::core::{adopt, folders_read, runs_here};
use super::host::{CompileHooks, ErasedCompiled, FolderScanFilter};
use super::host::{
    BoolAction, BootAction, FolderScan, HostQuery, PluginBootHost, PluginLifeKind, ReadMode,
    TextQuery,
};
use super::later::adopt_later_id;

/// Explicit single-flight schedule state for native `BootAction::QueueLaterSlice` delivery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SliceSchedule {
    #[default]
    Idle,
    Queued,
}

/// One queued native post-first-frame boot unit drained in FIFO order across turns (at most one
/// active plugin per turn) before stepping `boot.later()`.
pub(super) enum BootSliceItem {
    AppHalf(String),
    WakeUse(String),
    AdoptAndWake(String),
    AdoptLater(String),
    WakeSettings,
    NotifyOpenPicker,
    FolderEntry {
        found: Found,
        precompiled: Option<ErasedCompiled>,
    },
    FinishFolders,
}

/// Per-window FIFO queue for sliced native `finish_start_later` wakes and off-UI initial folder
/// adoption, stored inside `opencode_kernel::StateSlots` (zero `App` fields).
#[derive(Default)]
pub struct BootSliceQueue {
    items: VecDeque<BootSliceItem>,
    schedule: SliceSchedule,
}

/// Maximum wall time one native deferred-boot turn spends stepping `boot.later()` before yielding
/// back to the event loop, coalescing quiet record-and-sleep steps while keeping input responsive.
const LATER_TURN_BUDGET: std::time::Duration = std::time::Duration::from_millis(3);

/// Outcome of a single deferred post-first-frame boot step in [`step_one_later`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepOutcome {
    /// `boot.later()` was empty; nothing ran.
    Empty,
    /// Started a background `app_half` or recorded-and-slept (or skipped) a bundled plugin with
    /// no visible change on the active screen.
    Quiet,
    /// Changed (or may have changed) a visible surface and warrants a UI commit.
    Visible,
}

/// Visibility accumulated across a single native deferred-boot turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TurnCommit {
    /// Every step in the turn stayed off-screen (`Tx::live_only()` eligible).
    Quiet,
    /// At least one step changed a visible surface (`Tx::instant()` required).
    Visible,
}

/// Why a native deferred-boot turn finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TurnEnd {
    /// `boot.later()` is empty.
    Drained,
    /// Remaining plugins wait for the next turn via the host's next-turn queue.
    Yielded,
}

/// Explicit state machine for one native deferred-boot turn ([`run_later_slice`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaterTurn {
    Running(TurnCommit),
    Done { commit: TurnCommit, end: TurnEnd },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaterTurnEvent {
    Step {
        outcome: StepOutcome,
        has_more: bool,
        over_budget: bool,
        input_waiting: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaterTurnEffect {
    Continue,
    Finish { commit: TurnCommit, end: TurnEnd },
}

fn step_later_turn(state: &mut LaterTurn, event: LaterTurnEvent) -> LaterTurnEffect {
    let LaterTurnEvent::Step {
        outcome,
        has_more,
        over_budget,
        input_waiting,
    } = event;
    let prev = match *state {
        LaterTurn::Running(prev) => prev,
        LaterTurn::Done { commit, end } => return LaterTurnEffect::Finish { commit, end },
    };
    let commit = match (prev, outcome) {
        (TurnCommit::Visible, _) | (_, StepOutcome::Visible) => TurnCommit::Visible,
        _ => TurnCommit::Quiet,
    };
    if !has_more {
        *state = LaterTurn::Done {
            commit,
            end: TurnEnd::Drained,
        };
        LaterTurnEffect::Finish {
            commit,
            end: TurnEnd::Drained,
        }
    } else if matches!(outcome, StepOutcome::Empty | StepOutcome::Visible)
        || over_budget
        || input_waiting
    {
        *state = LaterTurn::Done {
            commit,
            end: TurnEnd::Yielded,
        };
        LaterTurnEffect::Finish {
            commit,
            end: TurnEnd::Yielded,
        }
    } else {
        *state = LaterTurn::Running(commit);
        LaterTurnEffect::Continue
    }
}

/// Advances deferred post-first-frame boot by one piece: starts the front plugin's `app_half`
/// first when needed, otherwise pops and adopts the front plugin (putting newly-recorded bundled
/// built-ins straight to sleep and persisting partial records immediately natively).
fn step_one_later(host: &mut dyn PluginBootHost, tx: &mut Tx) -> StepOutcome {
    let app_entry = {
        let ro: &dyn PluginBootHost = &*host;
        let Some(first) = ro.boot(ReadMode::Untracked).later().first() else {
            return StepOutcome::Empty;
        };
        first.manifest.app.as_deref().and_then(|entry| {
            let id = first.manifest.id.as_str();
            let saved = || {
                ro.text(TextQuery::TrustedHash { id, mode: ReadMode::Untracked })
                    .map(str::to_owned)
            };
            (first.error.is_none()
                && runs_here(ro, &first.manifest)
                && !ro.query(HostQuery::IsDisabled { id, mode: ReadMode::Untracked })
                && id != "opencode"
                && !(matches!(first.tier, Tier::User | Tier::Package)
                    && ro.query(HostQuery::IsBuiltinId(id)))
                && Trust::at_launch(
                    first.tier.needs_trust(),
                    first.hash.as_deref().unwrap_or_default(),
                    saved().as_ref(),
                )
                .allows()
                && !ro.query(HostQuery::AppHalfRuns(id))
                && ro.query(HostQuery::StoreAnswersFor(id))
                && (true
                    || ro.query(HostQuery::EngineReady)))
            .then(|| (entry.to_owned(), first.manifest.id.clone()))
        })
    };
    if let Some((entry, id)) = app_entry {
        host.run(BootAction::MigratePairingKeepScreenActive(&id));
        let before = host.app_half_visible_stamp();
        host.run(BootAction::EnsureEngineReady(tx));
        let ro: &dyn PluginBootHost = &*host;
        if let Some(first) = ro.boot(ReadMode::Untracked).later().first() {
            ro.start_deferred_app_half(first, &entry);
        }
        return if host.app_half_visible_stamp() == before {
            StepOutcome::Quiet
        } else {
            StepOutcome::Visible
        };
    }
    let Some(found) = host.boot_mut().pop_front_later() else {
        return StepOutcome::Empty;
    };
    let (id, bundled) = (found.manifest.id.clone(), found.tier == Tier::Bundled);
    adopt(host, vec![found]);
    if bundled {
        let slept = host.run_bool(BoolAction::SleepRecorded(&id));
        let hidden = slept
            || host
                .plugin_entry(&id, ReadMode::Untracked)
                .is_none_or(|e| !e.listed);
        if hidden && host.query(HostQuery::IsSleptQuiet(&id)) {
            return StepOutcome::Quiet;
        }
    }
    StepOutcome::Visible
}

fn has_pending_later_work(host: &dyn PluginBootHost) -> bool {
    host.boot_slice_untracked().is_some_and(|q| !q.items.is_empty())
        || !host.boot(ReadMode::Untracked).later().is_empty()
}

pub(super) fn schedule_later_slice(host: &mut dyn PluginBootHost) {
    let q = host.boot_slice_mut();
    if q.schedule == SliceSchedule::Queued {
        return;
    }
    q.schedule = SliceSchedule::Queued;
    host.run(BootAction::QueueLaterSlice);
}

pub(super) fn enqueue_slice_items(host: &mut dyn PluginBootHost, batch: Vec<BootSliceItem>) {
    if !batch.is_empty() {
        host.boot_slice_mut().items.extend(batch);
        schedule_later_slice(host);
    }
}

/// Opportunistically kicks off speculative off-thread precompiles (capped at `MAX_IN_FLIGHT`)
/// for the next queued `BootSliceQueue` and `boot.later()` targets between boot slices.
pub(super) fn warm_next_slice_targets(host: &mut dyn PluginBootHost) {
    if host.query(HostQuery::Headless) {
        return;
    }
    const WARM_LOOKAHEAD: usize = 4;
    let mut next_ids: Vec<String> = Vec::with_capacity(WARM_LOOKAHEAD);
    if let Some(q) = host.boot_slice_untracked() {
        for item in &q.items {
            if next_ids.len() >= WARM_LOOKAHEAD {
                break;
            }
            let id = match item {
                BootSliceItem::AppHalf(id)
                | BootSliceItem::WakeUse(id)
                | BootSliceItem::AdoptAndWake(id)
                | BootSliceItem::AdoptLater(id) => id,
                BootSliceItem::WakeSettings
                | BootSliceItem::NotifyOpenPicker
                | BootSliceItem::FolderEntry { .. }
                | BootSliceItem::FinishFolders => continue,
            };
            if !next_ids.iter().any(|seen| seen == id) {
                next_ids.push(id.clone());
            }
        }
    }
    if next_ids.len() < WARM_LOOKAHEAD {
        for f in host.boot(ReadMode::Untracked).later() {
            if next_ids.len() >= WARM_LOOKAHEAD {
                break;
            }
            let id = &f.manifest.id;
            if !next_ids.iter().any(|seen| seen == id) {
                next_ids.push(id.clone());
            }
        }
    }
    for id in &next_ids {
        host.run(BootAction::PrecompileDormant(id));
    }
}

fn pop_front_slice_item(host: &mut dyn PluginBootHost) -> Option<BootSliceItem> {
    if host.boot_slice_untracked().is_none_or(|q| q.items.is_empty()) {
        return None;
    }
    let q = host.boot_slice_mut();
    let item = q.items.pop_front();
    if q.items.is_empty() && q.items.capacity() > 0 {
        q.items.shrink_to_fit();
    }
    item
}

fn wake_dormant_step(host: &mut dyn PluginBootHost, id: &str) -> StepOutcome {
    if !host
        .plugin_entry(id, ReadMode::Untracked)
        .is_some_and(|e| e.kind == PluginLifeKind::Dormant)
    {
        return StepOutcome::Empty;
    }
    let _ = host.run_bool(BoolAction::WakeUse(id));
    match host.plugin_entry(id, ReadMode::Untracked).map(|e| e.kind) {
        Some(PluginLifeKind::Dormant) => StepOutcome::Empty,
        Some(PluginLifeKind::Loading) => StepOutcome::Quiet,
        _ => StepOutcome::Visible,
    }
}

fn loading_or_visible(host: &dyn PluginBootHost, id: &str) -> StepOutcome {
    if host
        .plugin_entry(id, ReadMode::Untracked)
        .is_some_and(|e| e.kind == PluginLifeKind::Loading)
    {
        StepOutcome::Quiet
    } else {
        StepOutcome::Visible
    }
}

fn step_one_slice_item(
    host: &mut dyn PluginBootHost,
    item: BootSliceItem,
    tx: &mut Tx,
) -> StepOutcome {
    match item {
        BootSliceItem::AppHalf(id) => {
            let before = host.app_half_visible_stamp();
            if !host.run_bool(BoolAction::StartDormantAppHalf(&id)) {
                return StepOutcome::Empty;
            }
            if host.app_half_visible_stamp() == before {
                StepOutcome::Quiet
            } else {
                StepOutcome::Visible
            }
        }
        BootSliceItem::WakeUse(id) => wake_dormant_step(host, &id),
        BootSliceItem::AdoptAndWake(id) => {
            let adopted = adopt_later_id(host, &id);
            let woke = wake_dormant_step(host, &id);
            if woke != StepOutcome::Empty {
                woke
            } else if adopted {
                loading_or_visible(host, &id)
            } else {
                StepOutcome::Empty
            }
        }
        BootSliceItem::AdoptLater(id) => {
            if !host.query(HostQuery::SwitcherOpen) || !adopt_later_id(host, &id) {
                StepOutcome::Empty
            } else {
                loading_or_visible(host, &id)
            }
        }
        BootSliceItem::WakeSettings => {
            if !host.query(HostQuery::SettingsOpen) {
                return StepOutcome::Empty;
            }
            host.run(BootAction::WakeSettings);
            StepOutcome::Visible
        }
        BootSliceItem::NotifyOpenPicker => {
            if !host.query(HostQuery::AnyPickerOpen) {
                return StepOutcome::Empty;
            }
            host.run(BootAction::NotifyOpenPicker(tx));
            StepOutcome::Visible
        }
        BootSliceItem::FolderEntry { found, precompiled } => {
            let id = found.manifest.id.clone();
            adopt_one(host, found, None, precompiled);
            loading_or_visible(host, &id)
        }
        BootSliceItem::FinishFolders => {
            finish_folders_now(host);
            StepOutcome::Visible
        }
    }
}

/// Runs deferred native plugin boot steps: first drains queued wake/app-half/folder items (at most
/// one active plugin per turn, skipping already-satisfied no-ops inside [`LATER_TURN_BUDGET`]),
/// then drains `boot.later()` (yielding after one visible plugin, when [`LATER_TURN_BUDGET`]
/// elapses, or when user input is waiting) and re-queuing [`start_one_later`] if work remains.
pub(super) fn run_later_slice(host: &mut dyn PluginBootHost, tx: &mut Tx) -> TurnCommit {
    if host
        .boot_slice_untracked()
        .is_some_and(|q| q.schedule == SliceSchedule::Queued)
    {
        host.boot_slice_mut().schedule = SliceSchedule::Idle;
    }
    if !has_pending_later_work(host) {
        return TurnCommit::Quiet;
    }
    // The user's input waiting for this frame goes first: the start waits a turn, so the
    // input's frame comes without it.
    if tx.input_waiting() {
        schedule_later_slice(host);
        return TurnCommit::Quiet;
    }
    let started = rune::time::Instant::now();
    let mut commit = TurnCommit::Quiet;
    while let Some(item) = pop_front_slice_item(host) {
        let outcome = step_one_slice_item(host, item, tx);
        if outcome == StepOutcome::Visible {
            commit = TurnCommit::Visible;
        }
        if outcome != StepOutcome::Empty {
            // Finalize a completed folder scan right after its last `FolderEntry` so
            // `BootEvent::FoldersLoaded` does not wait an extra idle turn.
            if host
                .boot_slice_untracked()
                .and_then(|q| q.items.front())
                .is_some_and(|next| matches!(next, BootSliceItem::FinishFolders))
            {
                let _ = pop_front_slice_item(host);
                finish_folders_now(host);
                commit = TurnCommit::Visible;
            }
            if has_pending_later_work(host) {
                warm_next_slice_targets(host);
                schedule_later_slice(host);
            } else {
                host.run(BootAction::OnLaterDrained);
            }
            return commit;
        }
        if has_pending_later_work(host)
            && (started.elapsed() >= LATER_TURN_BUDGET || tx.input_waiting())
        {
            warm_next_slice_targets(host);
            schedule_later_slice(host);
            return commit;
        }
    }
    if host.boot(ReadMode::Untracked).later().is_empty() {
        host.run(BootAction::OnLaterDrained);
        return commit;
    }
    let mut state = LaterTurn::Running(commit);
    loop {
        let outcome = step_one_later(host, tx);
        let has_more = has_pending_later_work(host);
        match step_later_turn(
            &mut state,
            LaterTurnEvent::Step {
                outcome,
                has_more,
                over_budget: started.elapsed() >= LATER_TURN_BUDGET,
                input_waiting: tx.input_waiting(),
            },
        ) {
            LaterTurnEffect::Continue => {}
            LaterTurnEffect::Finish { commit, end } => {
                match end {
                    TurnEnd::Yielded => {
                        warm_next_slice_targets(host);
                        schedule_later_slice(host);
                    }
                    TurnEnd::Drained => host.run(BootAction::OnLaterDrained),
                }
                return commit;
            }
        }
    }
}

/// Starts deferred built-ins within [`LATER_TURN_BUDGET`] and queues the remainder for the next
/// turn. Marks `tx.live_only()` when every step stayed off-screen so silent turns skip redundant
/// root commits and redraws (`jobs::drain_window_jobs`).
pub fn start_one_later(host: &mut dyn PluginBootHost, tx: &mut Tx) {
    match run_later_slice(host, tx) {
        TurnCommit::Visible => tx.instant(),
        TurnCommit::Quiet if !host.query(HostQuery::Headless) => tx.live_only(),
        TurnCommit::Quiet => {}
    }
}

pub(super) fn spawn_read_folders(host: &dyn PluginBootHost) {
    host.spawn_folder_scan(FolderScan::Initial);
}

fn finish_folders_now(host: &mut dyn PluginBootHost) {
    folders_read(host);
    host.boot_mut().step(BootEvent::FoldersLoaded);
    host.run(BootAction::MarkPollDirty);
}

fn should_precompile_scanned(
    f: &Found,
    filter: &FolderScanFilter,
    is_builtin: &impl Fn(&str) -> bool,
    seen_ids: &mut HashSet<String>,
) -> bool {
    let id = f.manifest.id.as_str();
    if !seen_ids.insert(id.to_owned()) {
        return false;
    }
    let shadows = matches!(f.tier, Tier::User | Tier::Package) && is_builtin(id);
    let existing = filter.existing.iter().find(|(eid, _)| eid == id).map(|(_, t)| *t);
    if existing.is_some_and(|t| t <= f.tier) && !shadows {
        return false;
    }
    let trust = Trust::at_launch(
        f.tier.needs_trust(),
        f.hash.as_deref().unwrap_or_default(),
        filter.trusted.get(id),
    );
    f.error.is_none()
        && !shadows
        && id != "opencode"
        && opencode_plugin_runtime::boot::runs_here(&f.manifest, filter.channel)
        && !filter.disabled.contains(id)
        && trust.allows()
}

fn compile_scanned_entry(f: &Found, hooks: CompileHooks) -> Option<ErasedCompiled> {
    let id = f.manifest.id.as_str();
    let folder = f
        .origin
        .dir()
        .and_then(|d| d.file_name())
        .map_or_else(|| id.to_owned(), |n| n.to_string_lossy().into_owned());
    let sources = f.origin.own_scripts(&folder, &f.manifest.entry);
    let embedded = matches!(f.origin, Origin::Embedded { .. });
    catch_unwind(AssertUnwindSafe(|| (hooks.compile)(&sources, embedded, None)))
        .ok()
        .flatten()
        .map(hooks.box_compiled)
}

/// Precompiles eligible discovered folder plugins on the background scan worker (catching panics
/// per entry without executing scripts) while preserving exact `found` order. Authoritative tier,
/// shadow, disabled, and trust checks still run on the UI thread in `adopt_one`.
pub fn precompile_scanned_folders(
    found: Vec<Found>,
    filter: Option<&FolderScanFilter>,
    is_builtin: impl Fn(&str) -> bool,
    hooks: CompileHooks,
) -> Vec<(Found, Option<ErasedCompiled>)> {
    let Some(filter) = filter.filter(|_| !found.is_empty()) else {
        return found.into_iter().map(|f| (f, None)).collect();
    };
    let mut seen_ids = HashSet::with_capacity(found.len());
    found
        .into_iter()
        .map(|f| {
            let compiled = should_precompile_scanned(&f, filter, &is_builtin, &mut seen_ids)
                .then(|| compile_scanned_entry(&f, hooks))
                .flatten();
            (f, compiled)
        })
        .collect()
}

/// Applies the completed initial post-first-frame folder scan on the window thread.
pub fn finish_read_folders(host: &mut dyn PluginBootHost, found: Vec<Found>, tx: &mut Tx) {
    {
        let entries = found.into_iter().map(|f| (f, None)).collect();
        finish_read_folders_precompiled(host, entries, tx);
    }
}

/// Applies a completed native initial folder scan whose eligible entries may already be
/// precompiled off-thread. On live and realtime windows, adopts one entry per `QueueLaterSlice`
/// turn in exact `found` order and fires `BootEvent::FoldersLoaded` only after the final entry.
pub fn finish_read_folders_precompiled(
    host: &mut dyn PluginBootHost,
    entries: Vec<(Found, Option<ErasedCompiled>)>,
    tx: &mut Tx,
) {
    if entries.is_empty() {
        finish_folders_now(host);
        if !host.query(HostQuery::Headless) {
            tx.live_only();
        } else {
            tx.instant();
        }
        return;
    }
    if is_headless_sync(host) {
        if entries.iter().any(|(_, pre)| pre.is_some()) {
            for (found, precompiled) in entries {
                adopt_one(host, found, None, precompiled);
            }
        } else {
            adopt(host, entries.into_iter().map(|(f, _)| f).collect());
        }
        finish_folders_now(host);
        tx.instant();
        return;
    }
    let mut batch = Vec::with_capacity(entries.len() + 1);
    for (found, precompiled) in entries {
        batch.push(BootSliceItem::FolderEntry { found, precompiled });
    }
    batch.push(BootSliceItem::FinishFolders);
    enqueue_slice_items(host, batch);
    if !host.query(HostQuery::Headless) {
        tx.live_only();
    }
}
