//! Build-script entrypoint for the workspace `terminal` crate (`build.rs` via `#[path]`,
//! supplying `rune-sha` so the shared build script keeps zero `anomalyco/rune` git dependency).

#![forbid(unsafe_code)]

#[allow(dead_code, unused_imports)]
#[path = "../build.rs"]
mod terminal_build;

pub(crate) fn sha256_reader(mut reader: impl std::io::Read) -> std::io::Result<[u8; 32]> {
    let mut hasher = rune_sha::Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize())
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(terminal_wasm_guest)");
    println!("cargo:rerun-if-changed=build_support/entry.rs");
    terminal_build::run(false, "");
}
