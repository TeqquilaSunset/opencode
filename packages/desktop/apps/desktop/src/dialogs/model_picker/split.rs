//! Native desktop host adapter (`#[rune::split("pickers_overlay")]`) for
//! `opencode-pickers` overlay rendering, flyout hover polling, and open-picker entrypoints.
//!
//! Frame-0 composer toolbar triggers (`opencode_pickers::view::triggers`,
//! `opencode_pickers::view::model_trigger`, `opencode_pickers::presets::view::trigger`) stay
//! synchronous in the main module. On native desktop, `eager_module`
//! returns the `OnceLock`-cached `Copy` vtable synchronously in zero frames.

use std::sync::OnceLock;

use opencode_kernel::Slot;
use opencode_pickers::{hover, view};
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, Tx, Waker};
use session_view::palette::Pal;

use crate::App;
use crate::surfaces::split::LoadPhase;


/// Overlay registration id shared with `subagents` stacking and the overlay stack.
pub(super) const OVERLAY_ID: &str = "overlay.pickers";

/// Per-window split slot and pending open state for `pickers_overlay` (`0` new `App` fields).
pub(super) static PICKERS_SPLIT: Slot<PickersSplit> = Slot::new_untracked_mut();

/// `Copy` vtable of plain function pointers returned across `#[rune::split("pickers_overlay")]`.
#[derive(Clone, Copy)]
pub(crate) struct PickersOverlayModule {
    view_layer: fn(&App, &Pal) -> Vec<El>,
    hover_poll: fn(&mut App, f64, &mut Tx) -> bool,
}

/// Per-window loader slot and pending open state stored in [`PICKERS_SPLIT`].
pub(super) struct PickersSplit {
    #[allow(dead_code)]
    slot: SplitSlot<PickersOverlayModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for PickersSplit {
    fn default() -> Self {
        Self {
            slot: slot(load_pickers_overlay_module),
            phase: LoadPhase::Idle,
        }
    }
}

impl PickersSplit {
    pub(super) fn set_waker(&mut self, waker: Waker) {
        self.slot.set_waker(waker);
    }

}

#[rune::split("pickers_overlay")]
pub(crate) async fn load_pickers_overlay_module() -> PickersOverlayModule {
    build_module()
}

fn build_module() -> PickersOverlayModule {
    PickersOverlayModule {
        view_layer: view::layer::<App>,
        hover_poll: hover::poll::<App>,
    }
}

#[inline]
fn eager_module() -> PickersOverlayModule {
    static MOD: OnceLock<PickersOverlayModule> = OnceLock::new();
    *MOD.get_or_init(build_module)
}

/// Marks the picker overlay slot initialized synchronously on native builds.
pub(super) fn init_eager(s: &mut App) {
    eager_module();
    s.kernel.slots.get_or_default_mut_untracked(&PICKERS_SPLIT).phase = LoadPhase::Initialized;
}

/// Returns `true` when `model_picker.split` has no in-flight load, retry backoff timer, deadline,
/// pending open, failure banner, or direct unloaded picker waiting to start a fetch.
#[inline]
pub(crate) fn is_idle(_s: &App) -> bool { true }

/// Tick handler for `"model_picker.hover"`.
pub(super) fn poll_hover(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    {
        (eager_module().hover_poll)(s, now, tx)
    }
}

/// Returns `true` while a picker overlay, manage dialog, or unloaded split placeholder is open.
pub(super) fn is_overlay_open(s: &App) -> bool {
    let pk = &s.composer_ext.pickers;
    if pk.open().is_some() || pk.manage.is_some() {
        return true;
    }
    {
        false
    }
}

/// Renders the open picker overlay directly when ready.
pub(super) fn render_layer(s: &App, cx: &mut Cx<App>) -> Vec<El> {
    let p = &crate::palette::pal(s.dark(cx));
    {
        (eager_module().view_layer)(s, p)
    }
}

