//! Lazy app split boundary (`#[rune::split("composer_guards")]`) shared by the rare composer
//! recovery, quota-limit, and deep-link UIs: `location_missing` (card/view/move
//! lifecycle and catalog recovery), `go_limit` (refusal decoding, tray view, and Go model reload),
//! `free_limit` (panel view), and `deep_links` (confirmation dialog and link drain natively).
//!
//! Lightweight slots (`LOCATION_MISSING`, `GO_LIMIT`, `FREE_LIMIT`, `LOOKUPS`)
//! and `O(1)` fast-path predicates stay eager in the main module so idle sessions never download this
//! chunk. On native desktop, [`eager_module`] returns the `OnceLock`-cached
//! `Copy` vtable synchronously with zero deferral.

#![deny(unsafe_code)]

pub(crate) mod location;
mod vtable;

use std::sync::OnceLock;

use opencode_kernel::Slot;
use rune::Waker;
use rune::split::{SplitSlot, slot};

use crate::App;
use crate::surfaces::split::LoadPhase;
pub(crate) use vtable::ComposerGuardsModule;

/// Per-window split slot and lazy coordination state (`0` new `App` fields).
pub(super) static COMPOSER_GUARDS_SPLIT: Slot<ComposerGuardsSplit> = Slot::new_untracked_mut();

/// Per-window loader slot and lazy coordination state stored in [`COMPOSER_GUARDS_SPLIT`].
pub(crate) struct ComposerGuardsSplit {
    #[allow(dead_code)]
    slot: SplitSlot<ComposerGuardsModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for ComposerGuardsSplit {
    fn default() -> Self {
        Self {
            slot: slot(load_composer_guards_module),
            phase: LoadPhase::Idle,
        }
    }
}

#[rune::split("composer_guards")]
pub(crate) async fn load_composer_guards_module() -> ComposerGuardsModule {
    vtable::build_module()
}

#[inline]
pub(crate) fn eager_module() -> ComposerGuardsModule {
    static MOD: OnceLock<ComposerGuardsModule> = OnceLock::new();
    *MOD.get_or_init(vtable::build_module)
}

/// Wires the window waker (and, on native desktop, a `jobs.poll`-backed `App::deliverer` wake so
/// chunk completion and retry deadlines run even while `location_missing.poll` is gated by
/// `SKIP_QUIET`).
pub(super) fn setup_waker(s: &mut App, w: Waker) {
    {
        rune::split::set_stale_build_waker(w.clone());
        let st = s.kernel.slots.get_or_default_mut_untracked(&COMPOSER_GUARDS_SPLIT);
        st.slot.set_waker(w);
        st.phase = LoadPhase::Initialized;
    }
}

