//! Native desktop host adapter (`#[rune::split("workspace_tools")]`) for
//! `opencode-feature-workspace-tools` (`new_worktree` and `home_search`) and the Home
//! project/session-history browser overlay (`shell/view/home/browse`).
//!
//! `fulltext` was already compiled out of native in `#73926`, and `rune_mcp` remains eager.
//! Lightweight state slots (`NEW_WORKTREE`, `HOME_SEARCH`, `FULLTEXT`), `TriggerBranch`,
//! `has_listed_worktree`, `project_sessions.affects`, synchronous empty-query and closed-browser
//! fast paths, and `start_write` stay in the main module with zero `dyn NewWorktreeHost` or
//! `dyn HomeSearchHost` vtable references. On native desktop,
//! [`eager_module`] returns the initialized `Copy` vtable synchronously in zero frames.

#![deny(unsafe_code)]

mod vtable;

use std::sync::OnceLock;

use opencode_kernel::Slot;
use rune::Waker;
use rune::split::{SplitSlot, slot};

use crate::App;
use crate::surfaces::split::LoadPhase;
use vtable::WorkspaceToolsModule;

/// Per-window split slot and lazy coordination state (`0` new `App` fields).
pub(super) static WORKSPACE_TOOLS_SPLIT: Slot<WorkspaceToolsSplit> = Slot::new_untracked_mut();

/// Per-window loader slot and lazy coordination state stored in [`WORKSPACE_TOOLS_SPLIT`].
pub(crate) struct WorkspaceToolsSplit {
    #[allow(dead_code)]
    slot: SplitSlot<WorkspaceToolsModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for WorkspaceToolsSplit {
    fn default() -> Self {
        Self {
            slot: slot(load_workspace_tools_module),
            phase: LoadPhase::Idle,
        }
    }
}

#[rune::split("workspace_tools")]
pub(crate) async fn load_workspace_tools_module() -> WorkspaceToolsModule {
    vtable::build_module()
}

#[inline]
pub(crate) fn eager_module() -> WorkspaceToolsModule {
    static MOD: OnceLock<WorkspaceToolsModule> = OnceLock::new();
    *MOD.get_or_init(vtable::build_module)
}

/// Wires the window waker (and, on native desktop, a `jobs.poll`-backed `App::deliverer` wake so
/// chunk completion and deadlines run even when `workspace_tools.home_search` and
/// `workspace_tools.branch_picker` are gated by `SKIP_HOME_IDLE` / `SKIP_BRANCH_PICKER_IDLE`).
pub(super) fn setup_waker(s: &mut App, w: Waker) {
    rune::split::set_stale_build_waker(w.clone());
    {
        let st = s.kernel.slots.get_or_default_mut_untracked(&WORKSPACE_TOOLS_SPLIT);
        st.slot.set_waker(w);
        st.phase = LoadPhase::Initialized;
    }
}
