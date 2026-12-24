//! Desktop host boundary for `opencode_pickers` overlays.
//!
//! Toolbar triggers (`opencode_pickers::view::triggers` and `presets::view::trigger`) stay
//! synchronous in the main module; the open overlay layer (`view::layer`), flyout hover polling
//! (`hover::poll`), and open-picker entrypoints sit behind `#[rune::split("pickers_overlay")]`
//! in [`split`]; the secondary Manage models modal sits behind `#[rune::split("picker_manage")]`
//! in `manage_split`.

#![deny(unsafe_code)]

pub(crate) mod split;

use opencode_kernel::{KernelBuilder, OverlayRegistration};

use crate::App;

/// Split-aware model-picker hover facade (no-op until `pickers_overlay` loads on native).
pub mod hover {
    use rune::Tx;

    use crate::App;

    /// Advances the model picker's effort-flyout hover machine when `pickers_overlay` is ready.
    pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
        super::split::poll_hover(s, now, tx)
    }
}

/// Registers the `"overlay.pickers"` overlay above `"narrow.sheet"` on `SURFACE_POPOVER`.
pub(crate) fn register_overlay(b: &mut KernelBuilder<App>) {
    let reg = OverlayRegistration::<App>::new(split::OVERLAY_ID)
        .with_render(crate::overlays::layer::SURFACE_POPOVER, split::render_layer)
        .with_is_open(split::is_overlay_open)
        .above("narrow.sheet");
    b.register_overlay(reg);
}

/// Registers the `pickers_overlay` split slot, setup waker, and hover/split poll systems.
pub(crate) fn register_systems(b: &mut KernelBuilder<App>) {
    b.register_slot(&split::PICKERS_SPLIT);
    b.add_setup("model_picker.split_waker", |s, w| {
        rune::split::set_stale_build_waker(w.clone());
        s.kernel.slots.get_or_default_mut_untracked(&split::PICKERS_SPLIT).set_waker(w);
        split::init_eager(s);
    });
    b.schedule(crate::tick::stage::DERIVE_TIMELINE, "model_picker.hover", hover::poll);
}
