//! Safe `Copy` function-pointer table and single-source-of-truth dispatch wrappers separating the
//! lazy `inbox_rewrite` WebAssembly chunk from `inbox`-owned core queue and `send_failed` helpers.
//!
//! `opencode-feature-inbox` has no `build.rs` check-cfg for native builds, so `CoreQueueHooks`
//! is gated strictly on `#[cfg(target_arch = "native")]`. Native builds call each underlying
//! `inbox` helper directly; native builds dispatch through `CORE_HOOKS` registered once by
//! `inbox` (and eagerly before Frame 0 on native desktop), returning a safe no-op, `None`, or
//! empty value without panicking if ever invoked before registration.

#![forbid(unsafe_code)]

use opencode_kit::model::{Delivery, InboxItem, InboxRead};
use rune::machine::Attempt;

use super::QueueHost;
use super::edit::Draft;
use super::machine::{AdmittedPose, Effect, Event, Operation, Row};
use super::run::Listing;
use crate::send_failed::SendFailedHost;

fn activate_operation_impl(host: &dyn QueueHost, session: &str, operation: Operation) -> Operation {
    super::machine::activate(operation, &super::edit::base_rows(host, session))
}

fn is_acting_impl(host: &dyn QueueHost, session: &str, id: &str) -> bool {
    host.queue_ops().get(session).is_some_and(|q| q.acting(id))
}

fn bump_edit_gen_impl(host: &mut dyn QueueHost, session: String, id: &str) {
    host.queue_ops_mut().entry(session).or_default().bump_edit_gen(id);
}

fn note_admitted_pose_impl(host: &mut dyn QueueHost, session: &str, attempt: Attempt, pose: AdmittedPose) {
    if let Some(q) = host.queue_ops_mut().get_mut(session) {
        q.note_admitted_pose(attempt, pose);
    }
}

fn running_steered_edit_id_impl(host: &dyn QueueHost, session: &str, attempt: Attempt) -> Option<String> {
    host.queue_ops()
        .get(session)
        .and_then(|q| q.running())
        .and_then(|(a, o)| match o {
            Operation::Edit(e) if a == attempt && e.delivery == Delivery::Steer => Some(e.moved_id.clone()),
            _ => None,
        })
}

fn begin_background_read_impl(host: &mut dyn QueueHost, session: &str) -> Option<InboxRead> {
    Some(host.inboxes_mut().entry(session.to_owned()).or_default().begin_background_read())
}

#[inline]
pub(super) fn step_queue(host: &mut dyn QueueHost, session: &str, event: Event) {
    super::step_queue(host, session, event);
}

#[inline]
pub(super) fn apply_draft_effect(host: &mut dyn QueueHost, session: &str, effect: Effect) -> Option<Effect> {
    {
        super::edit::apply_draft_effect(host, session, effect)
    }
}

#[inline]
pub(super) fn sync_queue(host: &mut dyn QueueHost, session: &str, show: Option<String>) {
    super::sync_queue(host, session, show);
}

#[inline]
pub(super) fn reconcile(host: &mut dyn QueueHost, session: &str) {
    super::transfer::reconcile(host, session);
}

#[inline]
pub(super) fn rows(host: &dyn QueueHost, session: &str) -> Vec<Row> {
    {
        super::edit::rows(host, session)
    }
}

#[inline]
pub(super) fn activate_operation(host: &dyn QueueHost, session: &str, operation: Operation) -> Operation {
    {
        activate_operation_impl(host, session, operation)
    }
}

#[inline]
pub(super) fn composer_draft(host: &dyn QueueHost) -> Draft {
    {
        super::edit::composer_draft(host)
    }
}

#[inline]
pub(super) fn is_acting(host: &dyn QueueHost, session: &str, id: &str) -> bool {
    {
        is_acting_impl(host, session, id)
    }
}

#[inline]
pub(super) fn bump_edit_gen(host: &mut dyn QueueHost, session: String, id: &str) {
    bump_edit_gen_impl(host, session, id);
}

#[inline]
pub(super) fn note_admitted_pose(host: &mut dyn QueueHost, session: &str, attempt: Attempt, pose: AdmittedPose) {
    note_admitted_pose_impl(host, session, attempt, pose);
}

#[inline]
pub(super) fn running_steered_edit_id(host: &dyn QueueHost, session: &str, attempt: Attempt) -> Option<String> {
    {
        running_steered_edit_id_impl(host, session, attempt)
    }
}

#[inline]
pub(super) fn item_role(host: &dyn QueueHost, session: &str, id: &str) -> Option<Delivery> {
    {
        super::run::item_role(host, session, id)
    }
}

#[inline]
pub(super) fn retire_cancelled(host: &mut dyn QueueHost, session: &str, hidden: &[String]) {
    super::run::retire_cancelled(host, session, hidden);
}

#[inline]
pub(super) fn apply_listing(listed: Listing, host: &mut dyn QueueHost, session: &str) -> bool {
    {
        listed.apply(host, session)
    }
}

#[inline]
pub(super) fn begin_background_read(host: &mut dyn QueueHost, session: &str) -> Option<InboxRead> {
    {
        begin_background_read_impl(host, session)
    }
}

#[inline]
pub(super) fn put_back(host: &mut dyn QueueHost, session: &str, item: InboxItem, at: usize) {
    super::restore::put_back(host, session, item, at);
}

#[inline]
pub(super) fn retire_restores(host: &mut dyn SendFailedHost) -> bool {
    {
        super::restore::retire_restores(host)
    }
}

#[inline]
pub(super) fn pump_outbox(host: &mut dyn SendFailedHost) -> bool {
    {
        crate::send_failed::pump_outbox(host)
    }
}

