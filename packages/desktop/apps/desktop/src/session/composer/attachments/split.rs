//! Lazy app split boundary (`#[rune::split("composer_input")]`) for
//! `opencode-feature-composer-input` slash commands and suggestion/history views. Binary
//! attachments, uploads, file handles, and drag-and-drop overlay rendering live in their own
//! `#[rune::split("composer_attachments")]` chunk via `attach_split`.
//!
//! Lightweight state slots (`SUGGEST`, `SHIFT_HELD`, `ALT_HELD`), `Attach`, `Slash`, `Dropzone`,
//! synchronous drag-drop eligibility checks (`accepts_attachments`, `accepts_drop`), inert empty
//! `drop-layer` rendering, `slash_query`/`slash_active`/`directory_active`, and `session_view`
//! attachment helpers remain in the main module with zero `dyn *Host` vtable references. On native
//! desktop and native desktop, [`eager_module`] returns the initialized `Copy` vtable
//! synchronously in zero frames.

#![deny(unsafe_code)]

mod vtable;

use std::sync::OnceLock;

use opencode_kernel::Slot;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, Waker};

use crate::App;
use crate::surfaces::split::LoadPhase;
pub(crate) use vtable::ComposerInputModule;

/// Per-window split slot and lazy coordination state (`0` new `App` fields).
pub(super) static COMPOSER_INPUT_SPLIT: Slot<ComposerInputSplit> = Slot::new_untracked_mut();

/// Per-window loader slot and lazy coordination state stored in [`COMPOSER_INPUT_SPLIT`].
pub(crate) struct ComposerInputSplit {
    #[allow(dead_code)]
    slot: SplitSlot<ComposerInputModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for ComposerInputSplit {
    fn default() -> Self {
        Self {
            slot: slot(load_composer_input_module),
            phase: LoadPhase::Idle,
        }
    }
}

#[rune::split("composer_input")]
pub(crate) async fn load_composer_input_module() -> ComposerInputModule {
    vtable::build_module()
}

#[inline]
pub(crate) fn eager_module() -> ComposerInputModule {
    static MOD: OnceLock<ComposerInputModule> = OnceLock::new();
    *MOD.get_or_init(vtable::build_module)
}

/// Wires the window waker (and, on native desktop, a `jobs.poll`-backed `App::deliverer` wake so
/// chunk completion and deadlines run even when composer systems are gated by `SKIP_QUIET`,
/// `SKIP_DROPZONE_QUIET`, or `SKIP_SLASH_IDLE`).
pub(super) fn setup_waker(s: &mut App, w: Waker) {
    rune::split::set_stale_build_waker(w.clone());
    {
        let st = s.kernel.slots.get_or_default_mut_untracked(&COMPOSER_INPUT_SPLIT);
        st.slot.set_waker(w);
        st.phase = LoadPhase::Initialized;
    }
}

pub(super) fn render_slash_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    let p = &crate::palette::pal(s.dark(cx));
    crate::slash::commands_view(s, p, cx).into_iter().collect()
}

pub(super) fn render_directory_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    let p = &crate::palette::pal(s.dark(cx));
    {
        (eager_module().directory_view)(s, p, cx).into_iter().collect()
    }
}

pub(super) fn render_history_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    let p = &crate::palette::pal(s.dark(cx));
    crate::suggestions::history::view(s, p, cx).into_iter().collect()
}

