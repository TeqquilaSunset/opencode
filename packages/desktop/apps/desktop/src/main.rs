//! Thin native binary entrypoint for OpenCode (Rune) Desktop.
//!
//! All shared application logic lives in [`opencode_desktop`] (`src/lib.rs`) so both the native
//! desktop binary and `wasm32` compile the same library target without manifest duplication.

/// Counts each thread's allocations for the frame diagnostics and the benchmarks, over the OS
/// system heap:
/// - Windows: `SegmentHeap` via `<heapType>SegmentHeap</heapType>` in
///   `apps/desktop/assets/windows/app.manifest` (#2685). Both `apps/desktop/build.rs` (standalone
///   `opencode-desktop.exe`) and `apps/desktop-thin/build.rs` (packaged `opencode-desktop.exe`
///   hosting `opencode-desktop.dll`) embed that manifest, so every Windows desktop entrypoint gets
///   `SegmentHeap` (`sig=0xddeeddee`) and decommits individual 4 KiB pages.
/// - macOS: `libmalloc` / `xzone_malloc`, unifying Rust with AppKit/CoreText/Metal on one heap
///   with 16 KiB `MADV_FREE_REUSABLE` scavenging instead of pinning whole 64 KiB / 512 KiB / 4 MiB
///   mimalloc slices.
///
/// Escape hatch: `mimalloc` stays enabled for Linux in `apps/desktop/Cargo.toml`; to use it on
/// Windows or macOS, re-add `mimalloc` for the target there (and in
/// `apps/desktop-library/Cargo.toml` on Windows) and swap `std::alloc::System` back to
/// `mimalloc::MiMalloc`.
#[cfg(any(target_os = "windows", target_os = "macos"))]
#[global_allocator]
static ALLOC: procwatch::alloc::Counting<opencode_desktop::OomGuard<std::alloc::System>> =
    procwatch::alloc::Counting::new(opencode_desktop::OomGuard(std::alloc::System));

/// Counts each thread's allocations for the frame diagnostics and the benchmarks, over mimalloc
/// on Linux (Windows uses `SegmentHeap` and macOS uses `libmalloc` / `xzone_malloc`).
#[cfg(all(
    not(target_arch = "wasm32"),
    not(any(target_os = "windows", target_os = "macos")),
))]
#[global_allocator]
static ALLOC: procwatch::alloc::Counting<opencode_desktop::OomGuard<mimalloc::MiMalloc>> =
    procwatch::alloc::Counting::new(opencode_desktop::OomGuard(mimalloc::MiMalloc));

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    opencode_desktop::run_native();
}

#[cfg(target_arch = "wasm32")]
fn main() {}
