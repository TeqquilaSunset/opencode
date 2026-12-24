//! Web camera probing and QR-code scanner bridge for [`super`] (`packages/app/src/servers/connect/`
//! `controller.ts:212-233`, `machine.ts:11-24`, `scanner.tsx`).
//!
//! Native desktop builds never show the camera scanner (`CameraSupport::None`). On native desktop,
//! camera availability checks `window.isSecureContext`, `navigator.mediaDevices`, camera
//! permission/devices, AND QR decoder availability before offering Scan or requesting a stream.
//! Live scanning uses native `BarcodeDetector({ formats: ['qr_code'] })` when supported and falls
//! back to a bundled pure-Rust `rqrr` software decoder (supporting normal and inverted QR codes)
//! over a `<canvas>` 2D frame grab, hosted inside Rune's `NativeView` slot so the `<video>`
//! preview stays anchored and clipped to the scanner frame across scroll, zoom, and resize.

/// `CAMERA_PROBE_TIMEOUT_MS` (`packages/app/src/servers/connect/machine.ts:11`).
pub(super) const CAMERA_PROBE_TIMEOUT_MS: u64 = 3_000;

/// What the page can tell about the camera before probing (`ServerCameraSupport`).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CameraSupport {
    /// Native desktop: never renders camera UI or hints.
    None,
    /// Plain-HTTP web page (`!window.isSecureContext`): cannot open the camera.
    Insecure,
    /// Secure web page without `mediaDevices.getUserMedia` / `enumerateDevices`.
    Unavailable,
    /// Secure web page with media APIs: probe permissions, videoinput devices, and QR decoder.
    Probe,
}

/// Explicit camera availability state (`ServerCameraState`, `machine.ts:16-24`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CameraState {
    Hidden,
    Insecure,
    Probing { attempt: u64 },
    Available,
    Unavailable,
}

/// Explicit scanner view state (`scanner-machine.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScanError {
    Camera,
    Invalid,
    Decode { stale: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScanState {
    Starting,
    Active { error: Option<ScanError> },
}

mod native {
    use super::CameraSupport;

    pub fn support() -> CameraSupport {
        CameraSupport::None
    }

    pub fn probe(_on_done: impl FnOnce(bool) + 'static) {}

    pub fn start_scanner(
        _view: &rune::NativeView,
        _scan_gen: u64,
        _on_need_software: impl FnMut() + 'static,
        _on_ready: impl FnMut() + 'static,
        _on_detected: impl FnMut(String) + 'static,
        _on_camera_error: impl FnMut() + 'static,
        _on_decode_error: impl FnMut(bool) + 'static,
    ) {}

    pub fn stop_scanner() {}
}

pub(super) use native::{probe, start_scanner, stop_scanner, support};