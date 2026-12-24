//! Hash-verified pre-baked English dormant contribution records for native embedded built-in
//! plugins (mirroring `psbc_web::seed_prebaked` on `wasm32`).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use opencode_plugin_runtime::dormant::{Record, parse_records};
#[cfg(target_os = "macos")]
use serde_json::Value;

/// Pre-baked English `dormant::Record`s (`dormant::VERSION == 4`) for bundled desktop plugins.
/// Entries are accepted only when `locale == "en"` and `record.hash` matches
/// `sources::embedded_hash(id)`; stale entries fall back to recording once in deferred boot
/// automatically.
#[cfg(debug_assertions)]
const PREBAKED_EN: &str = include_str!("prebaked_en.json");

#[cfg(not(debug_assertions))]
opencode_kit::pack_raw_deflate!(packed, include_str!("prebaked_en.json").as_bytes());

#[cfg(debug_assertions)]
fn load_records() -> BTreeMap<String, Record> {
    parse_records(PREBAKED_EN)
}

#[cfg(not(debug_assertions))]
#[cold]
#[inline(never)]
fn load_records() -> BTreeMap<String, Record> {
    opencode_kit::json::decompress_raw_utf8_exact(&packed::DATA, packed::RAW_LEN)
        .map_or_else(BTreeMap::new, |raw| parse_records(&raw))
}

/// Seeds missing or stale bundled plugin entries from `prebaked_en.json` when the active UI locale
/// is English, the built-in resolves to `Origin::Embedded` (skipping repo-folder built-ins in debug
/// builds so their SHA-256 records stay intact), and each entry's hash matches the compiled
/// build's `HASHES` table. Returns
/// `found` without inflating or parsing `prebaked_en.json` when every eligible embedded built-in
/// already matches. Leaves `found` `None` if no stored records existed and nothing matched.
pub(super) fn seed(mut found: Option<BTreeMap<String, Record>>) -> Option<BTreeMap<String, Record>> {
    if opencode_i18n::locale().id() != "en" || found.as_ref().is_some_and(all_current) {
        return found;
    }
    let prebaked = load_records();
    if prebaked.is_empty() {
        return found;
    }
    #[cfg(debug_assertions)]
    let repo_ids = super::sources::repo_builtin_ids();
    for (id, rec) in prebaked {
        #[cfg(debug_assertions)]
        if repo_ids.contains(id.as_str()) {
            continue;
        }
        let Some(embedded) = super::sources::embedded_hash(&id) else {
            continue;
        };
        if rec.locale != "en" || embedded != rec.hash.as_str() {
            continue;
        }
        let needs_seed = found
            .as_ref()
            .and_then(|map| map.get(&id))
            .is_none_or(|cur| cur.hash.as_str() != embedded || cur.locale != "en");
        if needs_seed {
            #[cfg(target_os = "macos")]
            let rec = apply_platform_binds(&id, rec);
            found.get_or_insert_default().insert(id, rec);
        }
    }
    found
}

/// Returns `true` when `map` already holds a matching English record for every eligible embedded
/// built-in, letting warm launches skip parsing `prebaked_en.json` with zero heap allocations.
fn all_current(map: &BTreeMap<String, Record>) -> bool {
    super::sources::builtin_ids().all(|id| {
        let Some(embedded) = super::sources::embedded_hash(id) else {
            return true;
        };
        let Some(cur) = map.get(id) else {
            return false;
        };
        cur.locale == "en" && cur.hash.as_str() == embedded
    })
}

/// Applies macOS-specific default keybinds (`App.Platform === "macos"` in
/// `plugins/file/init.js` and `plugins/review/init.js`) over the cross-platform base entries in
/// `prebaked_en.json`.
#[cfg(target_os = "macos")]
fn apply_platform_binds(id: &str, mut rec: Record) -> Record {
    let overrides: &[(&str, &str)] = match id {
        "file" => &[("file.browse", "ctrl+mod+p")],
        "review" => &[("review.open", "ctrl+mod+r")],
        _ => return rec,
    };
    if let Some(commands) = rec.window.get_mut("commands") {
        for entry in commands {
            if let Some(&(_, bind)) = overrides.iter().find(|&&(key, _)| entry.key == key)
                && let Some(obj) = entry.spec.as_object_mut()
            {
                obj.insert("bind".to_owned(), Value::String(bind.to_owned()));
            }
        }
    }
    rec
}
