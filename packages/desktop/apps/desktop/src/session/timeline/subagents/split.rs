//! Lazy app split boundary (`#[rune::split("subagents")]`) for `opencode-feature-subagents`
//! (activity popover, shell/job polling and wire requests, failure marks, and reply status bar).
//!
//! Lightweight state slots (`SHELLS`, `WORKING_JOBS`, `ACTIVITY_CLOCK`, `SUBAGENT_FAILURES`),
//! `CAPSULE_FILL`/`CAPSULE_RING`, `activity::summary`/`Panel`, `chip` (via `chip_with_knobs`),
//! and trivial synchronous `App` predicates stay in the main module with zero `dyn SubagentsHost`
//! vtable references. On native desktop, [`ready_module`] returns
//! the eagerly built `Copy` vtable synchronously in zero frames.

#![deny(unsafe_code)]

mod core_ops;

use std::sync::OnceLock;

use opencode_kernel::Slot;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, Transition, Tx, Waker, el};

pub(super) use self::core_ops::SubagentsModule;
use self::core_ops::build_module;

use super::SHELLS;
use crate::surfaces::split::LoadPhase;
use crate::{App, Route};

/// Per-window split slot and deferred hydration/open state (`0` new `App` fields).
pub(super) static SUBAGENTS_SPLIT: Slot<SubagentsSplit> = Slot::new_untracked_mut();

/// Per-window loader slot and lazy state stored in [`SUBAGENTS_SPLIT`].
pub(super) struct SubagentsSplit {
    #[allow(dead_code)]
    slot: SplitSlot<SubagentsModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for SubagentsSplit {
    fn default() -> Self {
        Self {
            slot: slot(loader::load_subagents_module),
            phase: LoadPhase::Idle,
        }
    }
}

// `#[rune::split]` splices the body block into `async move { $block }` for the native wrapper.
#[allow(unused_braces)]
mod loader {
    use super::{SubagentsModule, build_module};

    #[rune::split("subagents")]
    pub(super) async fn load_subagents_module() -> SubagentsModule { build_module() }
}

#[inline]
pub(super) fn eager_module() -> SubagentsModule {
    static MOD: OnceLock<SubagentsModule> = OnceLock::new();
    *MOD.get_or_init(build_module)
}

#[inline]
pub(super) fn ready_module(_s: &App) -> Option<SubagentsModule> { Some(eager_module()) }

/// Wires the window waker (and, on native desktop, a `jobs.poll`-backed `App::deliverer` wake so
/// chunk completion and deadlines run even when `subagents.shells` is gated by `SKIP_TIMELINE_QUIET`).
pub(super) fn setup_waker(s: &mut App, w: Waker) {
    {
        rune::split::set_stale_build_waker(w.clone());
        let st = s.kernel.slots.get_or_default_mut_untracked(&SUBAGENTS_SPLIT);
        st.slot.set_waker(w);
        st.phase = LoadPhase::Initialized;
    }
}

fn dismiss_scrim() -> El {
    el().key("activity-dismiss").a11y_hidden().absolute(0.0, 0.0).w_full().h_full()
        .transition(Transition::none())
        .on_background_press(|s: &mut App, tx: &mut Tx| { tx.instant(); dismiss(s, false, tx); })
}

fn render_ready_overlay(s: &App, cx: &Cx<App>, m: SubagentsModule) -> Vec<El> {
    let p = &crate::palette::pal(s.dark(cx));
    if let Route::Session { id, server } = &*s.route
        && crate::servers::runtime::same_peer_key(server, crate::servers::runtime::active(s))
        && let Some(panel) = (m.panel)(s, p, id)
    {
        vec![dismiss_scrim(), panel]
    } else {
        Vec::new()
    }
}

pub(super) fn is_open(s: &App) -> bool {
    s.kernel.slots.get(&SHELLS).activity.is_open()
}

pub(super) fn render_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    render_ready_overlay(s, cx, eager_module())
}

pub(super) fn dismiss(s: &mut App, restore_focus: bool, tx: &mut Tx) {
    { let _ = (restore_focus, tx); (eager_module().shells_set_open)(s, false); }
}

