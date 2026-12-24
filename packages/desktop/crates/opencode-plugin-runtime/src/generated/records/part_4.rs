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

/// Static property keys for `WindowInfo` (zero dynamic key interning).
pub mod window_info {
    use rune_psychoscript::bridge::Key;
    pub const KEY_ID: Key = Key::new("id");
    pub const KEY_TITLE: Key = Key::new("title");
    pub const KEY_OPEN: Key = Key::new("open");
    pub const KEY_FOCUSED: Key = Key::new("focused");
}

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
