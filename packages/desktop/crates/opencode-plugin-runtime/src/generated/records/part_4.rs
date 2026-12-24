//! Static property keys, field decoders, and directional encoders for bound contract records (part 4).
//! Generated from crates/opencode-plugin-spec/contract.json by `cargo run -p opencode-plugin-spec -- --write`. Do not edit.

#![forbid(unsafe_code)]
#![allow(dead_code, unused_imports)]

use std::collections::BTreeMap;

use opencode_plugin_spec as spec;
use rune_psychoscript::bridge::{HostCtx, Key, Val};
use rune_psychoscript::{Data, JsError, JsResult};

use crate::bindings::{EncodeData, EncodeVal};
use crate::js::record;

/// Static property keys for `WindowBounds` (zero dynamic key interning).
#[cfg(not(target_arch = "wasm32"))]
pub mod window_bounds {
    use rune_psychoscript::bridge::Key;
    pub const KEY_X: Key = Key::new("x");
    pub const KEY_Y: Key = Key::new("y");
    pub const KEY_WIDTH: Key = Key::new("width");
    pub const KEY_HEIGHT: Key = Key::new("height");
    pub const KEY_SCALE: Key = Key::new("scale");
}

#[cfg(not(target_arch = "wasm32"))]
impl EncodeVal for spec::WindowBounds {
    fn encode_val(self, ctx: &mut HostCtx<'_>) -> Val {
        let v_x = self.x.encode_val(ctx);
        let v_y = self.y.encode_val(ctx);
        let v_width = self.width.encode_val(ctx);
        let v_height = self.height.encode_val(ctx);
        let v_scale = self.scale.encode_val(ctx);
        record(ctx, 5, |out| {
            out.key_val(window_bounds::KEY_X, v_x);
            out.key_val(window_bounds::KEY_Y, v_y);
            out.key_val(window_bounds::KEY_WIDTH, v_width);
            out.key_val(window_bounds::KEY_HEIGHT, v_height);
            out.key_val(window_bounds::KEY_SCALE, v_scale);
        })
    }
}

/// Static property keys for `WindowInfo` (zero dynamic key interning).
#[cfg(not(target_arch = "wasm32"))]
pub mod window_info {
    use rune_psychoscript::bridge::Key;
    pub const KEY_ID: Key = Key::new("id");
    pub const KEY_TITLE: Key = Key::new("title");
    pub const KEY_OPEN: Key = Key::new("open");
    pub const KEY_FOCUSED: Key = Key::new("focused");
}

#[cfg(not(target_arch = "wasm32"))]
impl EncodeVal for spec::WindowInfo {
    fn encode_val(self, ctx: &mut HostCtx<'_>) -> Val {
        let v_id = self.id.encode_val(ctx);
        let v_title = self.title.encode_val(ctx);
        let v_open = self.open.encode_val(ctx);
        let v_focused = self.focused.encode_val(ctx);
        record(ctx, 4, |out| {
            out.key_val(window_info::KEY_ID, v_id);
            out.key_val(window_info::KEY_TITLE, v_title);
            out.key_val(window_info::KEY_OPEN, v_open);
            out.key_val(window_info::KEY_FOCUSED, v_focused);
        })
    }
}

/// Static property keys for `WriteFileResult` (zero dynamic key interning).
pub mod write_file_result {
    use rune_psychoscript::bridge::Key;
    pub const KEY_OK: Key = Key::new("ok");
    pub const KEY_ERROR: Key = Key::new("error");
}

impl EncodeData for spec::WriteFileResult {
    fn encode_data(self) -> Data {
        let mut out = BTreeMap::new();
        out.insert(write_file_result::KEY_OK.as_str().to_owned(), self.ok.encode_data());
        if let Some(v) = self.error { out.insert(write_file_result::KEY_ERROR.as_str().to_owned(), v.encode_data()); }
        Data::Map(out)
    }
}
