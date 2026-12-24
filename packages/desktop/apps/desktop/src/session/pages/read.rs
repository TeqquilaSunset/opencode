//! Per-page read accounting for the page cache: body size, inline image bytes, and the decoded
//! image handles kept alongside a page.

use std::cell::RefCell;

thread_local! {
    static READ: RefCell<Option<usize>> = const { RefCell::new(None) };
}

/// One page read, measured on the reader thread.
#[derive(Clone, Debug, Default)]
pub(crate) struct Read {
    pub(crate) bytes: usize,
    pub(crate) inline_image_bytes: usize,
    pub(crate) prepared: Vec<rune::Image>,
    pub(crate) thread: String,
}

/// The live reader's body size, for the page worker's `Read`. Shared across native and
/// `wasm32` because the session page worker uses `Read::bytes` to enforce the page cache byte
/// cap and reject or evict oversized pages.
pub(crate) fn note_read(bytes: usize) {
    READ.with(|r| *r.borrow_mut() = Some(bytes));
}

pub(crate) fn take_read() -> Option<usize> { READ.with(|r| r.borrow_mut().take()) }
