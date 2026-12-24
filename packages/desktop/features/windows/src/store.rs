//! What each window keeps across launches, in the rows Desktop keeps it in
//! (`packages/desktop/src/main/windows`, `storage/state.ts`): the open windows' ids (`windowIds`
//! in `opencode.settings`), each window's tabs, page, closed tabs and panes (one row per key of
//! `opencode.window.<id>.dat`), each draft its own document, and the window's frame
//! (`window_state`). All of it lives in the app's database (`super::host::WindowsStorage`).

#![forbid(unsafe_code)]

use opencode_kit::json::lenient::StrictIgnored;
use serde_json::Value;

use super::host;

pub use opencode_storage::WindowFrame as Frame;

/// The window ids saved at the last quit, in the order they opened; none when no list was
/// ever saved (a fresh profile).
pub fn saved_ids() -> Option<Vec<String>> {
    host::storage_window_ids()
}

pub fn save_ids(ids: &[String]) {
    host::storage_save_window_ids(ids);
}

/// A new window's id (Desktop's `randomUUID`).
pub fn new_id() -> String {
    let id = opencode_kit::client::session_id();
    id.strip_prefix("ses_").unwrap_or(&id).to_owned()
}


/// The windows a launch opens, in order, and whether the profile is new (no list was ever
/// saved): the ids saved at the last quit, else one new id.
///
/// A list saved EMPTY is a profile that lost its windows. The builds of 23 to 25 Nov 2026 wrote
/// it when the last window closed by its close button or Alt+F4 (the quit hook wrote the list
/// after the close hook had taken the window off it), and every launch after one opened a new
/// window and left the last one's rows where they were. Such a launch takes back the window
/// made last that has tabs ([`orphaned`]); the others are kept as closed windows, to reopen
/// (`reopen::keep_orphans`), so none stays in the boot record. A profile whose list is not empty
/// may hold lost windows too (its last quit kept the list): `reopen::sweep_lost` takes those
/// once the first frame is up.
pub fn launch_ids() -> (Vec<String>, bool) {
    let saved = saved_ids();
    let fresh = saved.is_none();
    host::onboarding_init(!fresh);
    // Taken, not cloned: `ids` only grows from the saved list, so a changed length is a changed
    // list.
    let mut ids = saved.unwrap_or_default();
    let before = ids.len();
    if !fresh && ids.is_empty() {
        let mut left = orphaned();
        if let Some(at) = left.iter().position(|(_, tabs)| *tabs > 0) {
            ids.push(left.remove(at).0);
            rune::marks::mark("window.adopted");
        }
        if !left.is_empty() {
            super::reopen_impl::keep_orphans(left.into_iter().map(|(id, _)| id).collect(), opencode_platform::wall_ms());
        }
    }
    if ids.is_empty() {
        ids.push(new_id());
    }
    if fresh || ids.len() != before {
        save_ids(&ids);
    }
    (ids, fresh)
}

/// Every window the boot packet has rows for, with how many tabs each holds, the one made last
/// first: an id of ours starts with its time, newest first ([`new_id`]), and one imported from
/// Desktop (a UUID) is older than any of ours. Only asked when the saved list is empty, so each
/// is a window no launch opened again: the one made last is the last run's.
fn orphaned() -> Vec<(String, usize)> {
    let Some(boot) = host::storage_boot_packet() else { return Vec::new() };
    let mut names = boot.window_namespaces();
    names.sort_unstable();
    names.dedup();
    let mut windows: Vec<(String, usize)> = names
        .into_iter()
        .filter_map(|name| {
            let id = name.strip_prefix("opencode.window.")?.strip_suffix(".dat")?;
            let tabs = boot.state(name, "tabs").and_then(count_json_array).unwrap_or(0);
            // Snoozed tabs are the window's tabs too, away for a while.
            let snoozed = boot.state(name, host::snooze_row_key()).map_or(0, host::snooze_count_row);
            Some((id.to_owned(), tabs + snoozed))
        })
        .collect();
    windows.sort_by_key(|(id, _)| !ours(id));
    windows
}

/// Counts elements of a top-level JSON array without allocating a `Vec<Value>`, returning `None`
/// on invalid JSON or non-array input.
pub(super) fn count_json_array(raw: &str) -> Option<usize> {
    struct ArrayLen(usize);
    impl<'de> serde::de::Deserialize<'de> for ArrayLen {
        fn deserialize<D: serde::de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> serde::de::Visitor<'de> for V {
                type Value = ArrayLen;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("a JSON array")
                }
                fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                    let mut n = 0usize;
                    while seq.next_element::<StrictIgnored>()?.is_some() {
                        n += 1;
                    }
                    Ok(ArrayLen(n))
                }
            }
            d.deserialize_seq(V)
        }
    }
    serde_json::from_str::<ArrayLen>(raw).ok().map(|a| a.0)
}

/// Whether this app made window id `id` ([`new_id`]: 12 hex digits of its time, newest first,
/// then 14 more characters). One imported from Desktop is a UUID.
pub(super) fn ours(id: &str) -> bool {
    id.len() == 26 && id.as_bytes()[..12].iter().all(u8::is_ascii_hexdigit)
}

/// Whether window `id` was made before the id `mark` was: ours sort newest first, and an
/// imported one is older than any of ours.
pub(super) fn made_before(id: &str, mark: &str) -> bool {
    !ours(id) || id > mark
}

/// Sets `key` of window `id`'s namespace (`Null` removes it), serializing JSON off the UI thread.
/// An unchanged value writes nothing.
pub fn save(id: &str, key: &str, value: &Value) {
    if id.is_empty() {
        return;
    }
    let ns = opencode_storage::window_namespace(id);
    match value {
        Value::Null => host::storage_delete(&ns, key),
        v => host::storage_set_json_owned(&ns, key, v.clone()),
    }
}

/// Owned variant of [`save`] avoiding a `Value` clone when the caller already built `value`.
pub fn save_owned(id: &str, key: &str, value: Value) {
    if id.is_empty() {
        return;
    }
    let ns = opencode_storage::window_namespace(id);
    match value {
        Value::Null => host::storage_delete(&ns, key),
        v => host::storage_set_json_owned(&ns, key, v),
    }
}

/// Window `id` closed while others stay open: its rows go (Desktop's `registry.closed`).
pub fn forget(id: &str) {
    host::storage_forget_window(id);
}

const LOGICAL_FRAME_KEY: &str = "rune.frameLogical";
const SETTINGS_LOGICAL_FRAME_KEY: &str = "rune.settingsFrameLogical";

fn logical_frame_slot(id: &str) -> (String, &'static str) {
    if id == super::registry::SETTINGS_WINDOW_ID {
        ("opencode.settings".to_owned(), SETTINGS_LOGICAL_FRAME_KEY)
    } else {
        (opencode_storage::window_namespace(id), LOGICAL_FRAME_KEY)
    }
}

pub fn load_frame(id: &str) -> Option<Frame> {
    host::storage_frame(id)
}

/// Loads window `id`'s frame for `displays`, converting once from Electron logical DIPs when
/// seeded from Official Desktop, then fitting it onto the connected displays.
pub fn load_frame_for(id: &str, displays: &[rune::Display]) -> Option<Frame> {
    let frame = load_frame(id)?;
    if displays.is_empty() {
        if let (Some(x), Some(y)) = (frame.x, frame.y)
            && super::placement::is_win32_iconic_position(x, y)
        {
            return Some(Frame { x: None, y: None, display: None, ..frame });
        }
        return Some(frame);
    }
    let (ns, key) = logical_frame_slot(id);
    let frame = if host::storage_text(&ns, key).as_deref() == Some("true") {
        let physical = super::placement::from_logical(frame, displays);
        save_frame(id, physical);
        physical
    } else {
        frame
    };
    super::placement::fit(frame, displays)
}

/// The key of a window's layout reads in its namespace.
const LAYOUT: &str = "rune.layout";

/// What window `id`'s view last read from layout (`rune::App::layout_seed`): its next launch's
/// first view is given these rects, so the first frame builds the view once, not twice.
/// `OPENCODE_RUNE_LAYOUT_SEED=off` gives it none (a bench's arm).
pub fn load_layout(id: &str) -> Option<rune::LayoutSeed> {
    if id.is_empty() || rune::env::var("OPENCODE_RUNE_LAYOUT_SEED").is_some_and(|v| v == "off") {
        return None;
    }
    let raw = host::storage_text(&opencode_storage::window_namespace(id), LAYOUT)?;
    parse_layout_seed(&raw)
}

fn parse_layout_seed(raw: &str) -> Option<rune::LayoutSeed> {
    use opencode_kit::json::lenient::{
        KeyStr, StrictLenientF64, lenient_arms, strict_drain_map, strict_drain_seq,
    };
    use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

    fn read_quad<'de, A: SeqAccess<'de>>(mut seq: A) -> Result<Option<[f32; 4]>, A::Error> {
        let mut out = [0.0f32; 4];
        let mut ok = true;
        for slot in &mut out {
            match seq.next_element::<StrictLenientF64>()? {
                Some(StrictLenientF64(Some(v))) => *slot = v as f32,
                Some(StrictLenientF64(None)) => ok = false,
                None => return Ok(None),
            }
        }
        while seq.next_element::<StrictIgnored>()?.is_some() {
            ok = false;
        }
        Ok(ok.then_some(out))
    }

    struct StrictRect4(Option<[f32; 4]>);
    impl<'de> Deserialize<'de> for StrictRect4 {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> Visitor<'de> for V {
                lenient_arms!(StrictRect4, StrictRect4(None));
                fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                    Ok(StrictRect4(read_quad(seq)?))
                }
                fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                    strict_drain_map(map)?;
                    Ok(StrictRect4(None))
                }
            }
            d.deserialize_any(V)
        }
    }

    struct StrictOptRect4(Option<Option<[f32; 4]>>);
    impl<'de> Deserialize<'de> for StrictOptRect4 {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> Visitor<'de> for V {
                type Value = StrictOptRect4;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("null or 4-float rect")
                }
                fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                    Ok(StrictOptRect4(Some(None)))
                }
                fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                    Ok(StrictOptRect4(Some(None)))
                }
                fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
                    Ok(StrictOptRect4(None))
                }
                fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
                    Ok(StrictOptRect4(None))
                }
                fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
                    Ok(StrictOptRect4(None))
                }
                fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
                    Ok(StrictOptRect4(None))
                }
                fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
                    Ok(StrictOptRect4(None))
                }
                fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                    Ok(StrictOptRect4(read_quad(seq)?.map(Some)))
                }
                fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                    strict_drain_map(map)?;
                    Ok(StrictOptRect4(None))
                }
            }
            d.deserialize_any(V)
        }
    }

    struct StrictRectsMap(Option<Vec<(String, Option<[f32; 4]>)>>);
    impl<'de> Deserialize<'de> for StrictRectsMap {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> Visitor<'de> for V {
                lenient_arms!(StrictRectsMap, StrictRectsMap(None));
                fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                    strict_drain_seq(seq)?;
                    Ok(StrictRectsMap(None))
                }
                fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                    let mut entries: Vec<(String, Option<Option<[f32; 4]>>)> =
                        Vec::with_capacity(map.size_hint().unwrap_or(0));
                    while let Some(key) = map.next_key::<String>()? {
                        let rect = map.next_value::<StrictOptRect4>()?.0;
                        if let Some((_, slot)) = entries.iter_mut().find(|(k, _)| *k == key) {
                            *slot = rect;
                        } else {
                            entries.push((key, rect));
                        }
                    }
                    let out = entries
                        .into_iter()
                        .map(|(k, v)| Some((k, v?)))
                        .collect::<Option<Vec<_>>>();
                    Ok(StrictRectsMap(out))
                }
            }
            d.deserialize_any(V)
        }
    }

    struct RootV;
    impl<'de> Visitor<'de> for RootV {
        lenient_arms!(Option<rune::LayoutSeed>, None);
        fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
            strict_drain_seq(seq)?;
            Ok(None)
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut view = None;
            let mut rects = None;
            while let Some(KeyStr(key)) = map.next_key::<KeyStr<'de>>()? {
                match &*key {
                    "view" => view = map.next_value::<StrictRect4>()?.0,
                    "rects" => rects = map.next_value::<StrictRectsMap>()?.0,
                    _ => {
                        map.next_value::<StrictIgnored>()?;
                    }
                }
            }
            let Some([w, h, scale, zoom]) = view else {
                return Ok(None);
            };
            let Some(rects) = rects else {
                return Ok(None);
            };
            Ok(Some(rune::LayoutSeed { viewport: [w, h], scale, zoom, rects }))
        }
    }

    let mut de = serde_json::Deserializer::from_str(raw);
    match de.deserialize_any(RootV) {
        Ok(seed) if de.end().is_ok() => seed,
        _ => None,
    }
}
/// The `rune.layout` row [`load_layout`] reads, written straight from the seed: no `Value` tree,
/// no cloned keys. `rects` keeps the seed's order (unique keys, sorted by Rune). Numbers go out
/// widened to `f64`, as a `Value` holds them, so the row's text is what it was.
#[derive(serde::Serialize)]
struct LayoutRow<'a> {
    view: [f64; 4],
    #[serde(serialize_with = "rects_map")]
    rects: &'a [(String, Option<[f32; 4]>)],
}

fn rects_map<S: serde::Serializer>(
    rects: &&[(String, Option<[f32; 4]>)],
    s: S,
) -> Result<S::Ok, S::Error> {
    s.collect_map(
        rects
            .iter()
            .map(|(key, rect)| (key, rect.map(|r| r.map(f64::from)))),
    )
}

/// Rune hands them over as the window rests, closes or quits, when they changed.
pub fn save_layout(id: &str, seed: &rune::LayoutSeed) {
    if id.is_empty() {
        return;
    }
    let row = LayoutRow {
        view: [seed.viewport[0], seed.viewport[1], seed.scale, seed.zoom].map(f64::from),
        rects: &seed.rects,
    };
    if let Ok(text) = serde_json::to_string(&row) {
        host::storage_set(&opencode_storage::window_namespace(id), LAYOUT, text);
    }
}

/// Written behind, as the window settles after a move and as it closes.
pub fn save_frame(id: &str, frame: Frame) {
    host::storage_set_frame(id, frame);
    let (ns, key) = logical_frame_slot(id);
    if host::storage_text(&ns, key).is_some() {
        host::storage_delete(&ns, key);
    }
}

#[cfg(target_os = "linux")]
const APPEARANCE: &str = "rune.appearance";

/// The desktop's light or dark and reduced motion as the last run saw them
/// (`rune::last_appearance`). Linux asks the desktop portal for them over D-Bus, and a window's
/// first frame draws with these instead of waiting for its answer (a portal that never
/// answered held the first frame for 100 ms).
#[cfg(target_os = "linux")]
pub fn load_appearance() -> Option<rune::Appearance> {
    let raw = host::storage_text("opencode.global.dat", APPEARANCE)?;
    parse_appearance(&raw)
}

#[cfg(target_os = "linux")]
fn parse_appearance(raw: &str) -> Option<rune::Appearance> {
    use opencode_kit::json::lenient::{KeyStr, StrictLenientBool, lenient_arms, strict_drain_seq};
    use serde::de::{Deserializer, MapAccess, SeqAccess, Visitor};

    struct RootV;
    impl<'de> Visitor<'de> for RootV {
        lenient_arms!(Option<rune::Appearance>, None);
        fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
            strict_drain_seq(seq)?;
            Ok(None)
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut dark: Option<Option<bool>> = None;
            let mut reduced_motion: Option<bool> = None;
            while let Some(KeyStr(key)) = map.next_key::<KeyStr<'de>>()? {
                match &*key {
                    "dark" => dark = Some(map.next_value::<StrictLenientBool>()?.0),
                    "reducedMotion" => reduced_motion = map.next_value::<StrictLenientBool>()?.0,
                    _ => {
                        map.next_value::<StrictIgnored>()?;
                    }
                }
            }
            Ok(match (dark, reduced_motion) {
                (Some(dark), Some(reduced_motion)) => Some(rune::Appearance { dark, reduced_motion }),
                _ => None,
            })
        }
    }

    let mut de = serde_json::Deserializer::from_str(raw);
    match de.deserialize_any(RootV) {
        Ok(appearance) if de.end().is_ok() => appearance,
        _ => None,
    }
}
/// Rune hands over each answer of the portal's that isn't what it last had, on its own thread.
#[cfg(target_os = "linux")]
pub fn save_appearance(seen: rune::Appearance) {
    host::storage_set_json_owned("opencode.global.dat", APPEARANCE, serde_json::json!({ "dark": seen.dark, "reducedMotion": seen.reduced_motion }));
}
