//! Right-clicking in the timeline: an image's items (Copy Image, Save Image As…, Open in
//! Preview), which a host puts before a message's own (`TimelineHost::context_menu`).

use std::path::Path;

use rune::{ClipboardContent, ClipboardImage, El, FileDialogOptions, PointerPress, PopupItem, PopupMenu, Tx};

use super::Dragged;
use super::drag::save_file_name;
use crate::TimelineHost;

pub const COPY: &str = "image-copy";
pub const SAVE: &str = "image-save";
pub const OPEN: &str = "image-open";

/// What a right-click landed on: message `message` in `session`, an image, or an image in a
/// message (`image` and `message` both set).
#[derive(Clone, Debug, Default)]
pub struct MenuAt {
    pub session: Option<String>,
    pub message: Option<String>,
    pub image: Option<Dragged>,
}

/// The image items, in order, as `(id, title)`.
pub fn items() -> [(&'static str, &'static str); 3] {
    let open = if cfg!(target_os = "macos") {
        opencode_i18n::t!("rune.image.revealFinder")
    } else if cfg!(windows) {
        opencode_i18n::t!("rune.image.revealExplorer")
    } else {
        opencode_i18n::t!("rune.image.revealFolder")
    };
    [(COPY, opencode_i18n::t!("rune.image.copy")), (SAVE, opencode_i18n::t!("rune.image.save")), (OPEN, open)]
}

/// `e` opens the timeline's menu for `at` on a right-click, in the open session unless `at`
/// names one.
pub fn on<S: TimelineHost>(e: El, at: MenuAt) -> El {
    e.on_secondary_press(move |s: &mut S, press: PointerPress, tx: &mut Tx| {
        let mut at = at.clone();
        if at.session.is_none() {
            at.session = s.active_session_id().map(str::to_owned);
        }
        s.context_menu(at, press, tx)
    })
}

/// `e`, an image showing `d`, opens its menu on a right-click, with message `message`'s items
/// after its own when it sits in one.
pub fn on_image<S: TimelineHost>(e: El, d: Dragged, message: Option<&str>) -> El {
    on::<S>(e, MenuAt { session: None, message: message.map(str::to_owned), image: Some(d) })
}

/// `e`, message `message`'s face, opens its menu on a right-click.
pub fn on_message<S: TimelineHost>(e: El, session: &str, message: &str) -> El {
    let session = (!session.is_empty()).then(|| session.to_owned());
    on::<S>(e, MenuAt { session, message: Some(message.to_owned()), image: None })
}

/// A read-only host's menu: the image's items, at the pointer; nothing for a message alone.
pub fn open_default<S: TimelineHost>(s: &mut S, at: MenuAt, press: PointerPress, tx: &mut Tx) {
    {
        open_default_impl(s, at, press, tx);
    }
}

pub(super) fn open_default_impl<S: TimelineHost>(_s: &mut S, at: MenuAt, press: PointerPress, tx: &mut Tx) {
    let Some(d) = at.image else { return };
    let menu = items().into_iter().fold(PopupMenu::new(), |m, (id, title)| m.item(PopupItem::new(id, title)));
    tx.popup_menu(menu, press, move |s: &mut S, picked, tx| {
        if let Some(id) = picked {
            run_impl(s, &d, id, tx);
        }
    });
}

mod ops {
    use rune::{FileDialogOptions, Tx};

    use super::super::MediaStore;
    use crate::TimelineHost;

    pub(super) trait MenuOps: 'static {
        fn media_store(&self) -> &MediaStore;
        fn save_file(&self, options: FileDialogOptions, bytes: std::sync::Arc<[u8]>, tx: &mut Tx);
        fn open_file(&mut self, path: std::path::PathBuf);
    }

    const _: Option<&dyn MenuOps> = None;

    impl<S: TimelineHost> MenuOps for S {
        fn media_store(&self) -> &MediaStore { <S as TimelineHost>::media_store(self) }
        fn save_file(&self, options: FileDialogOptions, bytes: std::sync::Arc<[u8]>, tx: &mut Tx) {
            tx.save_file(options, move |_: &mut S, answer, _| {
                if let Ok(Some(path)) = answer {
                    super::write_saved_image(&path, &bytes);
                }
            });
        }
        fn open_file(&mut self, path: std::path::PathBuf) {
            <S as TimelineHost>::open_file(self, path);
        }
    }
}

#[inline(never)]
fn write_saved_image(path: &Path, bytes: &[u8]) {
    if let Err(e) = std::fs::write(path, bytes) {
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("save image: {e}\n")).ok();
    }
}

/// Runs image item `id` on `d`. False when `id` isn't an image item.
#[inline]
pub fn run<S: TimelineHost>(s: &mut S, d: &Dragged, id: &str, tx: &mut Tx) -> bool {
    {
        run_impl(s, d, id, tx)
    }
}

#[inline]
pub(super) fn run_impl<S: TimelineHost>(s: &mut S, d: &Dragged, id: &str, tx: &mut Tx) -> bool {
    run_inner(s, d, id, tx)
}

#[inline(never)]
fn run_inner(s: &mut dyn ops::MenuOps, d: &Dragged, id: &str, tx: &mut Tx) -> bool {
    match id {
        COPY => copy_image(s.media_store(), d, tx),
        SAVE => {
            let Some((bytes, hint)) = s.media_store().image_bytes(d) else { return true };
            let options = FileDialogOptions {
                title: opencode_i18n::t!("rune.image.save").trim_end_matches('\u{2026}').to_owned(),
                file_name: Some(save_file_name(&hint, &bytes)),
                ..Default::default()
            };
            s.save_file(options, bytes, tx);
        }
        OPEN => {
            if let Some(path) = s.media_store().image_file(d) {
                s.open_file(path);
            }
        }
        _ => return false,
    }
    true
}

#[inline(never)]
fn copy_image(store: &super::MediaStore, d: &Dragged, tx: &mut Tx) {
    if let Some(content) = clipboard_in(store, d) {
        tx.copy_rich(content);
        return;
    }
}

/// What Copy Image puts on the clipboard: the picture as PNG (macOS adds TIFF), and its file,
/// so Messages, Slack and Preview paste the image and Finder pastes the file.
#[inline]
pub fn clipboard<S: TimelineHost>(s: &S, d: &Dragged) -> Option<ClipboardContent> {
    {
        clipboard_in(s.media_store(), d)
    }
}

#[inline(never)]
pub(super) fn clipboard_in(store: &super::MediaStore, d: &Dragged) -> Option<ClipboardContent> {
    let (bytes, _) = store.image_bytes(d)?;
    let image = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ClipboardImage::from_png(bytes.to_vec())?
    } else {
        to_clipboard_image(&bytes)?
    };
    let content = ClipboardContent::new("").with_image(image);
    Some(match store.image_file(d) {
        Some(path) => content.with_files([path]),
        None => content,
    })
}

/// Transcodes non-PNG images to clipboard PNG through Rune's `ImageCache` (PNG inputs bypass this
/// path directly in `clipboard`). Opaque and fully transparent pixels round-trip bit-exactly;
/// semi-transparent non-PNG pixels (`alpha` in `1..=254`, e.g. translucent WebP/AVIF/ICO/SVG)
/// round-trip through `Image::to_rgba()`'s linear-premultiplied mip 0 (`±1` for `alpha >= 128`)
/// until Rune exposes a general full-aspect straight-alpha raster decoder.
fn to_clipboard_image(bytes: &[u8]) -> Option<ClipboardImage> {
    let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
    let limits = rune::ImageLimits::new()
        .with_max_side(8192)
        .with_max_alloc(256 * 1024 * 1024)
        .with_first_frame_only(true)
        .with_mips(false);
    let decoded = cache.load_with_limits(bytes, limits);
    decoded.wait().ok()?;
    let (w, h, rgba) = decoded.to_rgba()?;
    ClipboardImage::from_rgba(w, h, &rgba)
}

/// Safely reveals `path` in the file manager instead of executing it with the OS default handler.
/// Never invokes bare `explorer <path>` or `/usr/bin/open <path>`.
pub fn open_with_system(path: &Path) {
    let _ = reveal_with_system(path);
}

/// Shows `path` selected in the file manager through `browser_policy::reveal_in_file_manager`
/// (`SHOpenFolderAndSelectItems` on Windows, `/usr/bin/open -R --` on macOS, `xdg-open` parent
/// on Linux) after full local fixed-drive and no-reparse-point verification. Never touches UNC,
/// mapped drives, `subst`-to-UNC, symlinks/junctions, or autofs mounts.
pub fn reveal_with_system(path: &Path) -> bool {
    if rune::is_headless() {
        return false;
    }
    match harness_log::reveal(&path.to_string_lossy()) {
        Ok(_) => true,
        Err(e) => {
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("reveal {}: {e}\n", path.display())).ok();
            false
        }
    }
}

