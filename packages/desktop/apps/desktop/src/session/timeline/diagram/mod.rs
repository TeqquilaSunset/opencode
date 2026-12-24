//! Desktop adapter for [`session_view::diagram`], routing the diagram, image viewer, and tool
//! details fullscreen lightboxes behind `#[rune::split("media_lightbox")]` on native desktop.

#![deny(unsafe_code)]

pub use session_view::diagram::Diagrams;
pub use session_view::diagram::{key, open_file, poll, prepare, view};

