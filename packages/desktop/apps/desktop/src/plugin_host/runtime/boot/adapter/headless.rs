//! Native headless first-screen plugin-boot gating and loaded-transcript code-block planning.
//!
//! Non-realtime headless runs drop `on_ready` (so `plugin_host::first_frame` never runs). Restrict
//! synchronous built-in startup to `first_screen::plan` for static native captures and queued
//! fixture playback scenes, and also include `CodeBlock` built-ins referenced by already-loaded
//! non-cold session transcripts (such as `--scene genui` and `--live --snap`, which populate
//! `app.transcripts` rather than `app.launch.cold_transcripts`) or queued active-session playback
//! events (such as `--scene genui-stream`).

#![forbid(unsafe_code)]

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};
use std::sync::OnceLock;

use opencode_feature_plugin_boot::host::FirstScreenPlan;
use opencode_kit::model::{Message, Part, ProseText};
use opencode_plugin_runtime::sources::Found;
use rune::Tracked;
use serde_json::Value;

use crate::App;
use crate::plugin_host::runtime::{dormant, first_screen, precompile, sources};

/// Whether a non-realtime native headless launch may use `first_screen::plan` instead of booting
/// every built-in synchronously before frame 0.
///
/// Keeps writable (`--harness-writes`), profiled (`--profile-plugins`), local override
/// (`--plugin-dir`), scripted (`--script`), inspect-socket, story-stage, and open
/// overlay/suggestion launches eager so unrecorded built-ins (or all built-ins
/// under `disk_builtins` / non-English locales) never stall mid-script input frames or stay hidden
/// on frame 0. Queued fixture playback stays eligible for planning; `extend_loaded_code_blocks`
/// also scans queued active-session text payloads within the remaining
/// `CODE_BLOCK_SCAN_BUDGET_BYTES` so streaming `CodeBlock` fences pre-plan before frame 0.
pub(super) fn can_plan(app: &App) -> bool {
    !(crate::harness_writes()
        || crate::flag("--profile-plugins")
        || crate::flag("--plugin-dir")
        || has_interactive_arg_or_env()
        || Tracked::untracked(&app.fixture_run.stage).is_some()
        || Tracked::untracked(&app.plugins).overlay.is_open()
        || app
            .kernel
            .slots
            .try_untracked(&crate::suggestions::SUGGEST)
            .is_some_and(|s| s.state.is_open()))
}

/// Process-immutable headless CLI and env flags scanned once across `RUNE_INSPECT_SOCKET` and
/// `std::env::args_os()`.
#[derive(Clone, Copy)]
struct HeadlessCliFlags {
    interactive: bool,
}

fn cli_flags() -> HeadlessCliFlags {
    static FLAGS: OnceLock<HeadlessCliFlags> = OnceLock::new();
    *FLAGS.get_or_init(|| {
        let mut interactive =
            std::env::var_os("RUNE_INSPECT_SOCKET").is_some_and(|v| !v.is_empty());
        for arg in std::env::args_os().skip(1) {
            let Some(flag) = arg.to_str() else {
                continue;
            };
            if matches!(flag, "--script" | "--inspect-socket")
                || flag.starts_with("--script=")
                || flag.starts_with("--inspect-socket=")
            {
                interactive = true;
            }
        }
        HeadlessCliFlags { interactive }
    })
}

fn has_interactive_arg_or_env() -> bool {
    cli_flags().interactive
}

/// Finalizes a native first-screen plugin plan: extends headless launches with loaded-transcript
/// `CodeBlock` built-ins.
pub(super) fn finalize_plan(
    app: &App,
    builtins: &[Found],
    mut plan: FirstScreenPlan,
) -> FirstScreenPlan {
    if crate::headless() {
        plan = extend_loaded_code_blocks(app, builtins, plan);
    }
    plan
}

/// Dispatches native `BootAction::PrecompileDormant(id)`.
pub(super) fn precompile_boot_target(app: &App, id: &str) {
    precompile::start(app, id, rune::time::now());
}

/// Maximum retained playback messages and delta groups during first-screen fence scanning.
const PLAYBACK_SCAN_MAX_ENTRIES: usize = 2_048;
/// Per-entry budget charge covering `Message`, `String`, and `BTreeMap` node overhead.
const PLAYBACK_SCAN_ENTRY_OVERHEAD: usize = 256;

enum PlaybackScan {
    Messages { messages: Vec<Message>, budget: usize },
    OverBudget,
}

/// Adds bundled `CodeBlock` built-ins whose languages appear in an already-loaded, non-cold active
/// session transcript or in queued active-session fixture playback events (within the shared
/// `CODE_BLOCK_SCAN_BUDGET_BYTES`) so single-frame captures and streaming playback scenes render
/// plugin code blocks on frame 0 without waiting for `Wait::Next`.
fn extend_loaded_code_blocks(
    app: &App,
    builtins: &[Found],
    mut plan: FirstScreenPlan,
) -> FirstScreenPlan {
    if app.settings_open() {
        return plan;
    }
    let crate::Route::Session { id: session, .. } = Tracked::untracked(&app.route) else {
        return plan;
    };
    let has_cold = Tracked::untracked(&app.launch)
        .cold_transcripts
        .contains_key(session.as_str());
    let messages: &[Message] = if has_cold {
        &[]
    } else {
        Tracked::untracked(&app.transcripts)
            .get(session.as_str())
            .map_or(&[], |t| t.messages.as_slice())
    };
    let playback = Tracked::untracked(&app.fixture_run.playback);
    if messages.is_empty() && playback.is_empty() {
        return plan;
    }
    let plugins = Tracked::untracked(&app.plugins);
    let mut playback_scan: Option<PlaybackScan> = None;
    for id in sources::builtin_ids() {
        if plan.full.contains(&id) || !sources::contributions(id).contains(&"CodeBlock") {
            continue;
        }
        let needed = match sources::code_languages(id) {
            Some(langs) => has_code_block(messages, playback, session, langs, &mut playback_scan),
            None => builtins.iter().find(|f| f.manifest.id == id).is_none_or(|found| {
                sources::files_hash(id, &found.origin, found.tier)
                    .and_then(|hash| plugins.dormant.kept(id, &hash))
                    .and_then(dormant::code_block_languages)
                    .is_none_or(|langs| {
                        has_code_block(messages, playback, session, &langs, &mut playback_scan)
                    })
            }),
        };
        if needed {
            plan.full.push(id);
            plan.app_only.retain(|(app_id, _)| *app_id != id);
        }
    }
    plan
}

fn has_code_block(
    messages: &[Message],
    playback: &VecDeque<(f64, String, Value)>,
    session: &str,
    langs: &[&str],
    cache: &mut Option<PlaybackScan>,
) -> bool {
    if langs.is_empty() {
        return false;
    }
    if first_screen::messages_have_code_block(
        messages,
        langs,
        first_screen::CODE_BLOCK_SCAN_BUDGET_BYTES,
    ) {
        return true;
    }
    if playback.is_empty() {
        return false;
    }
    let scan = cache.get_or_insert_with(|| {
        let remaining = remaining_code_block_budget(messages);
        collect_playback_code_blocks(playback, session, remaining)
    });
    match scan {
        PlaybackScan::Messages { messages, budget } => {
            first_screen::messages_have_code_block(messages, langs, *budget)
        }
        PlaybackScan::OverBudget => true,
    }
}

fn charge_part(remaining: &mut usize, part: &Part) {
    match part {
        Part::Text { text } => {
            if !text.is_settled() || text.may_have_fence() {
                *remaining = remaining.saturating_sub(text.len());
            }
        }
        Part::Reasoning { text, .. } => {
            if !text.is_settled() || text.may_have_fence() {
                *remaining = remaining.saturating_sub(text.len());
            }
        }
        Part::Tool(_) => {}
    }
}

fn remaining_code_block_budget(messages: &[Message]) -> usize {
    let mut remaining = first_screen::CODE_BLOCK_SCAN_BUDGET_BYTES;
    for msg in messages {
        match msg {
            Message::User { text, .. } => {
                if !text.is_settled() || text.may_have_fence() {
                    remaining = remaining.saturating_sub(text.len());
                }
            }
            Message::Assistant(a) => {
                for part in a.parts.iter() {
                    charge_part(&mut remaining, part);
                }
            }
            Message::Note { text, step, .. } => {
                for part in step.parts.iter() {
                    charge_part(&mut remaining, part);
                }
                remaining = remaining.saturating_sub(text.len());
            }
            Message::Compaction(_) | Message::Notice(_) => {}
        }
        if remaining == 0 {
            break;
        }
    }
    remaining
}

fn push_standalone(
    out: &mut Vec<Message>,
    remaining: &mut usize,
    entries: &mut usize,
    text: &str,
) -> bool {
    let cost = text.len().saturating_add(PLAYBACK_SCAN_ENTRY_OVERHEAD);
    if *entries >= PLAYBACK_SCAN_MAX_ENTRIES || cost > *remaining {
        return false;
    }
    *entries += 1;
    *remaining -= cost;
    out.push(Message::User { id: String::new(), text: ProseText::live(text.to_owned()) });
    true
}

/// Collects queued active-session text/markdown payloads up to `budget` bytes (charging
/// `PLAYBACK_SCAN_ENTRY_OVERHEAD` and capping total retained entries at `PLAYBACK_SCAN_MAX_ENTRIES`
/// before inserting), concatenating `session.{text,reasoning}.delta` chunks per
/// `(type, assistantMessageID, ordinal)` so fences split across deltas still match.
fn collect_playback_code_blocks(
    playback: &VecDeque<(f64, String, Value)>,
    session: &str,
    budget: usize,
) -> PlaybackScan {
    let mut remaining = budget;
    let mut entries: usize = 0;
    let mut parts: BTreeMap<(&str, &str, Option<u64>), String> = BTreeMap::new();
    let mut standalone: Vec<Message> = Vec::new();
    for (_, ty, data) in playback {
        if data.get("sessionID").and_then(Value::as_str) != Some(session) {
            continue;
        }
        match ty.as_str() {
            "session.text.delta" | "session.reasoning.delta" => {
                let Some(delta) =
                    data.get("delta").and_then(Value::as_str).filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let msg_id = data.get("assistantMessageID").and_then(Value::as_str).unwrap_or("");
                let ordinal = data.get("ordinal").and_then(Value::as_u64);
                match parts.entry((ty.as_str(), msg_id, ordinal)) {
                    Entry::Occupied(mut slot) => {
                        if delta.len() > remaining {
                            return PlaybackScan::OverBudget;
                        }
                        remaining -= delta.len();
                        slot.get_mut().push_str(delta);
                    }
                    Entry::Vacant(slot) => {
                        let cost = delta.len().saturating_add(PLAYBACK_SCAN_ENTRY_OVERHEAD);
                        if entries >= PLAYBACK_SCAN_MAX_ENTRIES || cost > remaining {
                            return PlaybackScan::OverBudget;
                        }
                        entries += 1;
                        remaining -= cost;
                        slot.insert(delta.to_owned());
                    }
                }
            }
            "session.text.ended" | "session.reasoning.ended" => {
                let Some(text) =
                    data.get("text").and_then(Value::as_str).filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let delta_ty = if ty == "session.text.ended" {
                    "session.text.delta"
                } else {
                    "session.reasoning.delta"
                };
                let msg_id = data.get("assistantMessageID").and_then(Value::as_str).unwrap_or("");
                let ordinal = data.get("ordinal").and_then(Value::as_u64);
                if parts.get(&(delta_ty, msg_id, ordinal)).is_some_and(|buf| buf.as_str() == text) {
                    continue;
                }
                if !push_standalone(&mut standalone, &mut remaining, &mut entries, text) {
                    return PlaybackScan::OverBudget;
                }
            }
            "session.prompted" | "session.user.message" => {
                let Some(text) =
                    data.get("text").and_then(Value::as_str).filter(|s| !s.is_empty())
                else {
                    continue;
                };
                if !push_standalone(&mut standalone, &mut remaining, &mut entries, text) {
                    return PlaybackScan::OverBudget;
                }
            }
            _ => {}
        }
    }
    standalone.extend(
        parts
            .into_values()
            .map(|text| Message::User { id: String::new(), text: ProseText::live(text) }),
    );
    PlaybackScan::Messages { messages: standalone, budget }
}
