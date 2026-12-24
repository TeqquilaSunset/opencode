//! Native desktop host adapter (`#[rune::split("inbox")]`) for `opencode-feature-inbox`.
//!
//! `QUEUE_OPS`, `QUEUE_DRAG`, `QUEUE_RUNS`, and `App::unsent` stay eagerly available
//! in the main module so idle reads remain `O(1)`. On native builds, all queue/outbox state
//! machines, views, receipt checks, rewrite jobs, and the `<App as QueueHost>` /
//! `<App as SendFailedHost>` vtables stay behind `#[rune::split("inbox")]`. On native desktop,
//!  `eager_module` returns the initialized `Copy` vtable synchronously in zero
//! frames.

use std::sync::OnceLock;

use opencode_feature_inbox::{queue::{ConfirmedEdit, Removed, machine}, send_failed::Sent};
use opencode_kernel::Slot;
use opencode_kit::{client::{Prompt, Write}, model::{Delivery, InboxItem, Message}, servers::ServerKey, wire_error::WireError};
use opencode_ui::palette::Pal;
use rune::split::{SplitSlot, slot};
use rune::{El, KeyEvent, Live, Tx, Waker};

use crate::App;
use crate::surfaces::split::LoadPhase;

/// Per-window split slot and load state for the `inbox` split chunk (`0` new `App` fields).
pub(crate) static INBOX_SPLIT: Slot<InboxSplit> = Slot::new_untracked_mut();

type SettleResult = Result<(), Option<WireError>>;
type QueueSettledFn = fn(&mut App, &str, u32, SettleResult, Option<&mut Tx>);
type EnqueueTarget = Option<(String, Live<f32>)>;

/// `Copy` vtable of plain function pointers returned across `#[rune::split("inbox")]`.
#[derive(Clone, Copy)]
pub(crate) struct InboxModule {
    apply_inbox: fn(&mut App, &str, &serde_json::Value, &str) -> bool,
    inbox_landed: fn(&mut App, &str, &serde_json::Value, &str) -> bool,
    inbox_listed: fn(&mut App, &str, &[serde_json::Value], u64),
    prompt_delivered: fn(&mut App, &str, &str) -> Option<InboxItem>,
    prompt_delivered_landed: fn(&mut App, &str, &str, bool),
    settle_inbox: fn(&mut App, &str, &[String]),
    admit_with: fn(&mut App, &str, Prompt, Delivery, bool) -> bool,
    first_queued: fn(&mut App, &str, &str, Vec<String>, bool),
    first_steerable: fn(&App, &str) -> Option<machine::Row>,
    steer_first: fn(&mut App, &str),
    steer_queued: fn(&mut App, &str, &str),
    queue_pending: fn(&mut App, &str, &str, &mut Tx),
    withdraw: fn(&mut App, &str, &str, &mut Tx),
    unwithdraw: fn(&mut App, &str, Removed),
    undo_queued: fn(&mut App, &str, &str),
    reorder_queued: fn(&mut App, &str, Vec<String>),
    queue_settled: QueueSettledFn,
    poll_timers: fn(&mut App, &mut Tx) -> bool,
    poll_timers_parked: fn(&mut App, &mut Tx) -> bool,
    rows: fn(&App, &str) -> Vec<machine::Row>,
    edit_queued: fn(&mut App, &str, &str) -> bool,
    confirm_edit: fn(&mut App, bool) -> ConfirmedEdit,
    key: fn(&mut App, &KeyEvent, &mut Tx) -> bool,
    park_edit: fn(&mut App, &str),
    resume_edit: fn(&mut App, &str),
    leave_edit: fn(&mut App, &str),
    leave_edits: fn(&mut App),
    leave_removed_queue: fn(&mut App, &str, &mut machine::Queue),
    send_failed: fn(&mut App, &str, &WireError) -> bool,
    check_sends: fn(&mut App),
    poll_sends: fn(&mut App) -> bool,
    judge_sends_by_page: fn(&mut App, &str, &[Message]) -> bool,
    judge_sends_by_inbox: fn(&mut App, &str, &[String]) -> bool,
    admitted_send: fn(&mut App, &str) -> bool,
    open_outbox: fn(&mut App),
    listen_outbox: fn(&App),
    show_outbox: fn(&mut App),
    enqueue_prepared: fn(&mut App, Sent, Write) -> bool,
    release_prepared: fn(&mut App, &str, Option<String>),
    enqueue_prompt: fn(&mut App, Sent, Write) -> bool,
    tick_outbox: fn(&mut App, &mut Tx) -> bool,
    pump_outbox: fn(&mut App) -> bool,
    restore_draft: fn(&mut App, Sent),
    retry_restored: fn(&mut App) -> bool,
    outbox_action: fn(&mut App, &str, &str),
    newest_send: fn(&App, Option<&str>) -> Option<String>,
    footer_version: fn(&App, &str) -> u64,
}

/// Per-window loader slot and split coordination state stored in [`INBOX_SPLIT`].
pub(crate) struct InboxSplit {
    #[allow(dead_code)]
    pub(crate) slot: SplitSlot<InboxModule>,
    #[allow(dead_code)]
    pub(crate) phase: LoadPhase,
}

impl Default for InboxSplit {
    fn default() -> Self {
        Self {
            slot: slot(loader::load_inbox_module), phase: LoadPhase::Idle,
        }
    }
}

// `#[rune::split]` splices the body block into `async move { $block }` for the native wrapper.
#[allow(unused_braces)]
mod loader {
    use super::{InboxModule, build_module};

    #[rune::split("inbox")]
    pub(super) async fn load_inbox_module() -> InboxModule { build_module() }
}

fn build_module() -> InboxModule {
    InboxModule {
        apply_inbox: |s, ty, data, sid| opencode_feature_inbox::queue::apply_inbox(s, ty, data, sid),
        inbox_landed: |s, ty, data, sid| opencode_feature_inbox::queue::inbox_landed(s, ty, data, sid),
        inbox_listed: |s, sid, rows, since| opencode_feature_inbox::queue::inbox_listed(s, sid, rows, since),
        prompt_delivered: |s, sid, id| opencode_feature_inbox::queue::prompt_delivered(s, sid, id),
        prompt_delivered_landed: |s, sid, id, had| opencode_feature_inbox::queue::prompt_delivered_landed(s, sid, id, had),
        settle_inbox: |s, sid, fetched| opencode_feature_inbox::queue::settle_inbox(s, sid, fetched),
        admit_with: |s, sid, prompt, delivery, first| opencode_feature_inbox::queue::admit_with(s, sid, prompt, delivery, first),
        first_queued: |s, sid, id, after, force| opencode_feature_inbox::queue::first_queued(s, sid, id, after, force),
        first_steerable: |s, sid| opencode_feature_inbox::queue::first_steerable(s, sid),
        steer_first: |s, sid| opencode_feature_inbox::queue::steer_first(s, sid),
        steer_queued: |s, sid, id| opencode_feature_inbox::queue::steer_queued(s, sid, id),
        queue_pending: |s, sid, id, tx| opencode_feature_inbox::queue::queue_pending(s, sid, id, tx),
        withdraw: |s, sid, id, tx| opencode_feature_inbox::queue::withdraw(s, sid, id, tx),
        unwithdraw: |s, sid, removed| opencode_feature_inbox::queue::unwithdraw(s, sid, removed),
        undo_queued: |s, sid, id| opencode_feature_inbox::queue::undo_queued(s, sid, id),
        reorder_queued: |s, sid, ids| opencode_feature_inbox::queue::reorder_queued(s, sid, ids),
        queue_settled: |s, sid, attempt, res, tx| opencode_feature_inbox::queue::queue_settled(s, sid, attempt, res, tx),
        poll_timers: |s, tx| opencode_feature_inbox::queue::poll_timers(s, tx),
        poll_timers_parked: |s, tx| opencode_feature_inbox::queue::poll_timers_parked(s, tx),
        rows: |s, sid| opencode_feature_inbox::queue::rows(s, sid),
        edit_queued: |s, sid, id| opencode_feature_inbox::queue::edit_queued(s, sid, id),
        confirm_edit: |s, alt| opencode_feature_inbox::queue::confirm_edit(s, alt),
        key: |s, ev, tx| opencode_feature_inbox::queue::key(s, ev, tx),
        park_edit: |s, sid| opencode_feature_inbox::queue::park_edit(s, sid),
        resume_edit: |s, sid| opencode_feature_inbox::queue::resume_edit(s, sid),
        leave_edit: |s, sid| opencode_feature_inbox::queue::leave_edit(s, sid),
        leave_edits: |s| opencode_feature_inbox::queue::leave_edits(s),
        leave_removed_queue: |s, sid, q| opencode_feature_inbox::queue::leave_removed_queue(s, sid, q),
        send_failed: |s, id, err| opencode_feature_inbox::send_failed::send_failed(s, id, err),
        check_sends: |s| opencode_feature_inbox::send_failed::check_sends(s),
        poll_sends: |s| opencode_feature_inbox::send_failed::poll_sends(s),
        judge_sends_by_page: |s, sid, msgs| opencode_feature_inbox::send_failed::judge_sends_by_page(s, sid, msgs),
        judge_sends_by_inbox: |s, sid, ids| opencode_feature_inbox::send_failed::judge_sends_by_inbox(s, sid, ids),
        admitted_send: |s, id| opencode_feature_inbox::send_failed::admitted_send(s, id),
        open_outbox: |s| opencode_feature_inbox::send_failed::open_outbox(s),
        listen_outbox: |s| opencode_feature_inbox::send_failed::listen_outbox(s),
        show_outbox: |s| opencode_feature_inbox::send_failed::show_outbox(s),
        enqueue_prepared: |s, sent, w| opencode_feature_inbox::send_failed::enqueue_prepared(s, sent, w),
        release_prepared: |s, id, dir| opencode_feature_inbox::send_failed::release_prepared(s, id, dir),
        enqueue_prompt: |s, sent, w| opencode_feature_inbox::send_failed::enqueue_prompt(s, sent, w),
        tick_outbox: |s, tx| opencode_feature_inbox::send_failed::tick_outbox(s, tx),
        pump_outbox: |s| opencode_feature_inbox::send_failed::pump_outbox(s),
        restore_draft: |s, sent| opencode_feature_inbox::send_failed::restore_draft(s, sent),
        retry_restored: |s| opencode_feature_inbox::send_failed::retry_restored(s),
        outbox_action: |s, id, action| opencode_feature_inbox::send_failed::outbox_action(s, id, action),
        newest_send: |s, before| opencode_feature_inbox::send_failed::newest_send(s, before),
        footer_version: |s, id| opencode_feature_inbox::send_failed::footer_version(s, id),
    }
}

#[inline]
fn eager_module() -> InboxModule {
    static MOD: OnceLock<InboxModule> = OnceLock::new();
    *MOD.get_or_init(build_module)
}

/// Attaches the window waker to the split loader (initializing eagerly on native desktop).
pub(super) fn set_waker(s: &mut App, waker: Waker) {
    {
        let _ = eager_module();
        let st = s.kernel.slots.get_or_default_mut_untracked(&INBOX_SPLIT);
        st.slot.set_waker(waker);
        st.phase = LoadPhase::Initialized;
    }
}

pub(super) fn poll_sends_tick(s: &mut App, tx: &mut Tx) -> bool {
    { let _ = tx; s.poll_sends() }
}

pub(super) fn cancel_for_server(s: &mut App, server: &ServerKey) {
    let _ = (s, server);
}

pub(super) fn cancel_for_sessions(s: &mut App, server: &ServerKey, ids: &[String]) {
    let _ = (s, server, ids);
}

macro_rules! dispatch {
    ($s:expr, $field:ident ( $($arg:expr),* $(,)? )) => {{
        (eager_module().$field)($($arg),*)
    }};
}

macro_rules! dispatch_ui {
    ($s:expr, $direct:expr) => {{ $direct }};
}

pub(super) fn rows(s: &App, sid: &str) -> Vec<machine::Row> { dispatch!(s, rows(s, sid)) }
pub(super) fn panel(s: &App, p: &Pal, sid: &str, busy: bool) -> El { dispatch_ui!(s, opencode_feature_inbox::queue::panel(s, p, sid, busy)) }
pub(super) fn dismiss_row(s: &App, sid: &str, tx: Option<&mut Tx>) { dispatch_ui!(s, opencode_feature_inbox::queue::dismiss_row(s, sid, tx)) }
pub(super) fn flush_descents(s: &mut App, tx: &mut Tx) -> bool { dispatch_ui!(s, opencode_feature_inbox::queue::flush_descents(s, tx)) }
pub(super) fn first_steerable(s: &App, sid: &str) -> Option<machine::Row> { dispatch!(s, first_steerable(s, sid)) }
pub(super) fn launch_row_steer(s: &App, sid: &str, from: &str, id: &str, target: &str, tx: &mut Tx) { dispatch_ui!(s, opencode_feature_inbox::queue::launch_row_steer(s, sid, from, id, target, tx)) }
pub(super) fn enqueue_target(s: &mut App, sid: &str, id: &str, tx: &mut Tx) -> EnqueueTarget { dispatch_ui!(s, opencode_feature_inbox::queue::view::enqueue_target(s, sid, id, tx)) }
pub(super) fn enqueue_card(s: &mut App, sid: &str, prompt: &str, file: &str, caption: impl Fn(&Pal) -> El + 'static, tx: &mut Tx) { dispatch_ui!(s, opencode_feature_inbox::queue::transfer::enqueue_card(s, sid, prompt, file, caption, tx)) }
pub(super) fn prompt_delivered(s: &mut App, sid: &str, id: &str) -> Option<InboxItem> { dispatch!(s, prompt_delivered(s, sid, id)) }
pub(super) fn prompt_delivered_landed(s: &mut App, sid: &str, id: &str, had: bool) { dispatch!(s, prompt_delivered_landed(s, sid, id, had)) }
pub(super) fn apply_inbox(s: &mut App, ty: &str, data: &serde_json::Value, sid: &str) -> bool { dispatch!(s, apply_inbox(s, ty, data, sid)) }
pub(super) fn inbox_landed(s: &mut App, ty: &str, data: &serde_json::Value, sid: &str) -> bool { dispatch!(s, inbox_landed(s, ty, data, sid)) }
pub(super) fn inbox_listed(s: &mut App, sid: &str, rows: &[serde_json::Value], since: u64) { dispatch!(s, inbox_listed(s, sid, rows, since)) }
pub(super) fn settle_inbox(s: &mut App, sid: &str, fetched: &[String]) { dispatch!(s, settle_inbox(s, sid, fetched)) }
pub(super) fn admit_with(s: &mut App, sid: &str, prompt: Prompt, delivery: Delivery, first: bool) -> bool { dispatch!(s, admit_with(s, sid, prompt, delivery, first)) }
pub(super) fn first_queued(s: &mut App, sid: &str, id: &str, after: Vec<String>, force: bool) { dispatch!(s, first_queued(s, sid, id, after, force)) }
pub(super) fn steer_first(s: &mut App, sid: &str) { dispatch!(s, steer_first(s, sid)) }
pub(super) fn steer_queued(s: &mut App, sid: &str, id: &str) { dispatch!(s, steer_queued(s, sid, id)) }
pub(super) fn queue_pending(s: &mut App, sid: &str, id: &str, tx: &mut Tx) { dispatch!(s, queue_pending(s, sid, id, tx)) }
pub(super) fn withdraw(s: &mut App, sid: &str, id: &str, tx: &mut Tx) { dispatch!(s, withdraw(s, sid, id, tx)) }
pub(super) fn unwithdraw(s: &mut App, sid: &str, removed: Removed) { dispatch!(s, unwithdraw(s, sid, removed)) }
pub(super) fn undo_queued(s: &mut App, sid: &str, id: &str) { dispatch!(s, undo_queued(s, sid, id)) }
pub(super) fn reorder_queued(s: &mut App, sid: &str, ids: Vec<String>) { dispatch!(s, reorder_queued(s, sid, ids)) }
pub(super) fn queue_settled(s: &mut App, sid: &str, attempt: u32, res: SettleResult, tx: Option<&mut Tx>) { dispatch!(s, queue_settled(s, sid, attempt, res, tx)) }
pub(super) fn poll_timers(s: &mut App, tx: &mut Tx) -> bool { dispatch!(s, poll_timers(s, tx)) }
pub(super) fn poll_timers_parked(s: &mut App, tx: &mut Tx) -> bool { dispatch!(s, poll_timers_parked(s, tx)) }
pub(super) fn edit_queued(s: &mut App, sid: &str, id: &str) -> bool { dispatch!(s, edit_queued(s, sid, id)) }
pub(super) fn confirm_edit(s: &mut App, alt: bool) -> ConfirmedEdit { dispatch!(s, confirm_edit(s, alt)) }
pub(super) fn key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool { dispatch!(s, key(s, ev, tx)) }
pub(super) fn park_edit(s: &mut App, sid: &str) { dispatch!(s, park_edit(s, sid)) }
pub(super) fn resume_edit(s: &mut App, sid: &str) { dispatch!(s, resume_edit(s, sid)) }
pub(super) fn leave_edit(s: &mut App, sid: &str) { dispatch!(s, leave_edit(s, sid)) }
pub(super) fn leave_edits(s: &mut App) { dispatch!(s, leave_edits(s)) }
pub(super) fn leave_removed_queue(s: &mut App, sid: &str, q: &mut machine::Queue) { dispatch!(s, leave_removed_queue(s, sid, q)) }
pub(crate) fn send_failed(s: &mut App, id: &str, err: &WireError) -> bool { dispatch!(s, send_failed(s, id, err)) }
pub(crate) fn check_sends(s: &mut App) { dispatch!(s, check_sends(s)) }
pub(crate) fn poll_sends(s: &mut App) -> bool { dispatch!(s, poll_sends(s)) }
pub(crate) fn judge_sends_by_page(s: &mut App, sid: &str, msgs: &[Message]) -> bool { dispatch!(s, judge_sends_by_page(s, sid, msgs)) }
pub(crate) fn judge_sends_by_inbox(s: &mut App, sid: &str, ids: &[String]) -> bool { dispatch!(s, judge_sends_by_inbox(s, sid, ids)) }
pub(crate) fn admitted_send(s: &mut App, id: &str) -> bool { dispatch!(s, admitted_send(s, id)) }
pub(crate) fn open_outbox(s: &mut App) { dispatch!(s, open_outbox(s)) }
pub(crate) fn listen_outbox(s: &App) { dispatch!(s, listen_outbox(s)) }
pub(crate) fn show_outbox(s: &mut App) { dispatch!(s, show_outbox(s)) }
pub(crate) fn enqueue_prepared(s: &mut App, sent: Sent, w: Write) -> bool { dispatch!(s, enqueue_prepared(s, sent, w)) }
pub(crate) fn release_prepared(s: &mut App, id: &str, dir: Option<String>) { dispatch!(s, release_prepared(s, id, dir)) }
pub(crate) fn enqueue_prompt(s: &mut App, sent: Sent, w: Write) -> bool { dispatch!(s, enqueue_prompt(s, sent, w)) }
pub(crate) fn tick_outbox(s: &mut App, tx: &mut Tx) -> bool { dispatch!(s, tick_outbox(s, tx)) }
pub(crate) fn pump_outbox(s: &mut App) -> bool { dispatch!(s, pump_outbox(s)) }
pub(crate) fn restore_draft(s: &mut App, sent: Sent) { dispatch!(s, restore_draft(s, sent)) }
pub(crate) fn retry_restored(s: &mut App) -> bool { dispatch!(s, retry_restored(s)) }
pub(crate) fn outbox_action(s: &mut App, id: &str, action: &str) { dispatch!(s, outbox_action(s, id, action)) }
pub(crate) fn newest_send(s: &App, before: Option<&str>) -> Option<String> { dispatch!(s, newest_send(s, before)) }
pub(crate) fn footer(s: &App, p: &Pal, id: &str) -> Option<El> { dispatch_ui!(s, opencode_feature_inbox::send_failed::footer(s, p, id)) }
pub(crate) fn footer_version(s: &App, id: &str) -> u64 { dispatch!(s, footer_version(s, id)) }

