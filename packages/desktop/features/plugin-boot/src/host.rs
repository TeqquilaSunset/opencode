//! Object-safe host boundary and pure-data DTOs for staged plugin boot, on-demand deferred
//! adoption, native single-flight pacing, and parent plugin-root watching.
//!
//! All boot policy and state transitions operate on `&dyn PluginBootHost` /
//! `&mut dyn PluginBootHost` with zero dependency on the host window struct, slot store, sibling
//! feature crates, or wall-clock APIs.

#![forbid(unsafe_code)]

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use opencode_plugin_runtime::boot::Boot;
use opencode_plugin_runtime::dormant::{Record, Wait};
use opencode_plugin_runtime::machines::{LifeEvent, Trust};
use opencode_plugin_runtime::sources::{Found, Origin, Tier};
use opencode_plugin_spec::Channel;
use opencode_plugin_spec::Manifest;
use rune::{KeyEvent, Tx, Waker};

use super::deferred::BootSliceQueue;
use super::watch_core::PluginRootWatcher;

/// Type-erased compiled plugin bundle handle forwarded during batch adoption.
pub type ErasedCompiled = Arc<dyn Any + Send + Sync>;

/// Whether a read of plugin host state subscribes reactive tracking or bypasses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadMode {
    Tracked,
    Untracked,
}

/// Narrow lifecycle classification of a plugin slot in the window's plugin list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginLifeKind {
    Loading,
    Dormant,
    ErroredNoScript,
    Refused,
    Other,
}

/// Lightweight snapshot of one plugin entry returned by [`PluginBootHost::plugin_entry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PluginEntry {
    pub index: usize,
    pub tier: Tier,
    pub running: bool,
    pub listed: bool,
    pub kind: PluginLifeKind,
}

/// Borrowed view yielded by [`PluginBootHost::visit_plugins`] without heap allocation.
#[derive(Clone, Copy)]
pub struct PluginVisit<'a> {
    pub id: &'a str,
    pub tier: Tier,
    pub refused: bool,
    pub has_stores: bool,
    pub dir: Option<&'a Path>,
}

/// First-screen built-in partition returned by [`PluginBootHost::plan_first_screen`].
pub struct FirstScreenPlan {
    pub full: Vec<&'static str>,
    pub app_only: Vec<(&'static str, Record)>,
}

/// Snapshot of window-visible plugin surfaces across `start_deferred_app_half`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppHalfStamp {
    pub window_slots: u64,
    pub titlebar: u64,
    pub server_contrib: u64,
    pub pending_requests: usize,
    pub dialog_open: bool,
    pub overlay_open: bool,
    pub asked: bool,
}

/// Payload passed to [`BootAction::CommitAdopted`] after tier, trust, and initial-event policy.
pub struct AdoptedPlugin {
    pub found: Found,
    pub trust: Trust,
    pub precompiled: Option<ErasedCompiled>,
    pub replaces: Option<usize>,
    pub first: LifeEvent,
    pub record: Option<Record>,
}

/// Prepared compilation inputs for one plugin in native pipelined batch adoption.
pub struct CompileJob {
    pub sources: rune_psychoscript::Sources,
    pub prev: Option<rune_psychoscript::Compiled>,
    pub embedded: bool,
}

/// Function pointer compiling one prepared [`CompileJob`].
pub type CompileSourcesFn = fn(
    &rune_psychoscript::Sources,
    bool,
    Option<&rune_psychoscript::Compiled>,
) -> Option<rune_psychoscript::Compiled>;

/// Plain `Send + Sync` hooks invoked by scoped native compiler worker threads.
#[derive(Clone, Copy)]
pub struct CompileHooks {
    pub prepare: fn(&str, &Origin, &str) -> CompileJob,
    pub compile: CompileSourcesFn,
    pub box_compiled: fn(rune_psychoscript::Compiled) -> ErasedCompiled,
    pub tag_thread: fn(),
}

/// Snapshot of immutable host filters passed to the native initial folder-scan worker so eligible
/// discovered plugins precompile off the UI thread without touching thread-local host state.
pub struct FolderScanFilter {
    pub channel: Channel,
    pub disabled: BTreeSet<String>,
    pub trusted: BTreeMap<String, String>,
    pub existing: Vec<(String, Tier)>,
}

/// Which off-thread plugin folder scan to enqueue and deliver back to the window thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderScan {
    /// Initial post-first-frame scan completing with `BootEvent::FoldersLoaded`.
    Initial,
    /// Hot-reload parent-root rescan (invalidating cached local plugin options first).
    RootWatcher,
}

/// Which discovered plugin collection to load via [`PluginBootHost::load_found`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundQuery<'a> {
    Builtins,
    BuiltinById(&'a str),
    FoldersSync,
}

/// Read-only boolean flags and predicates evaluated lazily by [`PluginBootHost::query`].
#[derive(Clone, Copy)]
pub enum HostQuery<'a> {
    NoPlugins,
    PluginsEager,
    PluginIndex,
    HotEnabled,
    Headless,
    Realtime,
    CanPlanHeadless,
    Narrow,
    SettingsOpen,
    SwitcherOpen,
    AnyPickerOpen,
    HasTerminalTab,
    DebugBarShown,
    StoresAnswerAll,
    StorageReady,
    WantPills,
    EngineReady,
    ActiveSessionShowsLaunchers,
    RunsHere(&'a Manifest),
    IsBuiltinId(&'a str),
    IsDisabled {
        id: &'a str,
        mode: ReadMode,
    },
    BuiltinHasAnyContribution {
        id: &'a str,
        kinds: &'a [&'a str],
    },
    BuiltinHasSignal {
        id: &'a str,
        signal: &'a str,
    },
    HasListedCommand(&'a str),
    HasKernelCommand(&'a str),
    HasListedMenuItem(&'a str),
    HasListedMcpTool(&'a str),
    HasListedMobileMore,
    IsLazyStoreNamespace(&'a str),
    AppHalfRuns(&'a str),
    StoreAnswersFor(&'a str),
    ShowsLaunchers(&'a str),
    IsSleptQuiet(&'a str),
    PluginDirMatches {
        index: usize,
        dir: Option<&'a Path>,
    },
    IsTrustDeferred {
        id: &'a str,
        tier: Tier,
        dir: Option<&'a Path>,
        hash: &'a str,
    },
}

/// Borrowed string lookups evaluated by [`PluginBootHost::text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextQuery<'a> {
    TrustedHash { id: &'a str, mode: ReadMode },
    ActiveSessionId,
    ActiveNarrowPanelOwner,
}

/// Owned string-list lookups evaluated by [`PluginBootHost::string_list`].
#[derive(Clone, Copy)]
pub enum StringListQuery<'a> {
    VisibleTabPlugins(&'a str),
    MatchingCommandOverrides { ev: &'a KeyEvent, tx: &'a Tx },
    DormantRouteSlots,
    DormantAppHalves,
}

/// Void host side effects dispatched by [`PluginBootHost::run`].
pub enum BootAction<'a> {
    SyncWakerFromWindow,
    InstallWaker(Waker),
    BeginStores,
    JoinStorageForHeadless,
    ReadOwnVersion,
    EnsureDormantRead,
    BootAppHalves(Vec<(&'static str, Record)>),
    StartDormantAppHalves,
    PrecompileDormant(&'a str),
    WakeSettings,
    WakeMobileTabOwners,
    WakeWindow,
    MarkEngineExplicit,
    MarkPollDirty,
    OnLaterDrained,
    QueueLaterSlice,
    RemovePlugin(usize),
    PrintContribIndex,
    MigratePairingKeepScreenActive(&'a str),
    BumpAsleepWait {
        id: &'a str,
        wait: Wait,
    },
    DriveLoad(usize),
    SetFolderWatcher(Option<Vec<(String, PathBuf)>>),
    CommitAdopted(Box<AdoptedPlugin>),
    LoadStoresForLater(Vec<String>),
    EnsureEngineReady(&'a mut Tx),
    NotifyOpenPicker(&'a mut Tx),
}

/// Boolean-returning host side effects dispatched by [`PluginBootHost::run_bool`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolAction<'a> {
    RefreshRecords,
    NeedStorage,
    WakeUse(&'a str),
    SleepRecorded(&'a str),
    StartDormantAppHalf(&'a str),
}

/// Non-generic, object-safe per-window host boundary for staged plugin boot.
pub trait PluginBootHost {
    /// Borrows the window's `Boot` state machine with the requested tracking discipline.
    fn boot(&self, mode: ReadMode) -> &Boot;

    /// Mutably borrows the window's `Boot` state machine (marking reactive state dirty).
    fn boot_mut(&mut self) -> &mut Boot;

    /// Evaluates one boolean flag or predicate lazily without eager reads.
    fn query(&self, query: HostQuery<'_>) -> bool;

    /// Evaluates one borrowed string lookup.
    fn text(&self, query: TextQuery<'_>) -> Option<&str>;

    /// Looks up plugin `id` in the window's plugin list with the requested tracking discipline.
    fn plugin_entry(&self, id: &str, mode: ReadMode) -> Option<PluginEntry>;

    /// Visits every plugin in the window's plugin list (tracked) in tier order.
    fn visit_plugins(&self, visit: &mut dyn FnMut(PluginVisit<'_>));

    /// Untracked interior-mutable queue of view-requested dormant wake targets.
    fn asked_untracked(&self) -> &RefCell<Vec<(String, Wait)>>;

    /// Loads discovered built-in or on-disk plugin descriptors synchronously.
    fn load_found(&self, query: FoundQuery<'_>) -> Vec<Found>;

    /// Evaluates one owned string-list lookup (visible tabs, matching shortcut overrides, slots).
    fn string_list(&self, query: StringListQuery<'_>) -> Vec<String>;

    /// Captures the untracked window-visible plugin surface stamp around an app-half start.
    fn app_half_visible_stamp(&self) -> AppHalfStamp;

    /// Computes which built-in plugins start before the first frame vs. app-half-only.
    fn plan_first_screen(&self, builtins: &[Found]) -> FirstScreenPlan;

    /// Looks up the cached dormant contribution record for `(id, origin, tier)` if up to date.
    fn take_dormant_record(&mut self, id: &str, origin: &Origin, tier: Tier) -> Option<Record>;

    /// Starts `found`'s deferred app half using `entry` when the script engine is already ready.
    fn start_deferred_app_half(&self, found: &Found, entry: &str);

    /// Runs a void host side effect.
    fn run(&mut self, action: BootAction<'_>);

    /// Runs a boolean-returning host side effect.
    fn run_bool(&mut self, action: BoolAction<'_>) -> bool;

    /// Schedules an off-thread plugin folder scan and delivers the result back to this window.
    fn spawn_folder_scan(&self, scan: FolderScan);

    /// Untracked read of the per-window parent plugin-root watcher slot.
    fn root_watcher_untracked(&self) -> Option<&PluginRootWatcher>;

    /// Mutable borrow of the per-window parent plugin-root watcher slot.
    fn root_watcher_mut(&mut self) -> Option<&mut PluginRootWatcher>;

    /// Returns candidate parent plugin scan roots together with the cloned plugin waker.
    fn root_watch_config(&self) -> (Vec<(Tier, PathBuf)>, Option<Waker>);

    /// Returns `Send + Sync` compilation hooks for scoped native batch-boot workers.
    fn compile_hooks(&self) -> CompileHooks;

    /// Untracked read of the per-window deferred boot-slice queue (when initialized).
    fn boot_slice_untracked(&self) -> Option<&BootSliceQueue>;

    /// Untracked mutable borrow of the per-window deferred boot-slice queue (initializing on use).
    fn boot_slice_mut(&mut self) -> &mut BootSliceQueue;

}

const _: Option<&dyn PluginBootHost> = None;
