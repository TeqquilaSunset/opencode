//! Speech formatting helpers and the shared native desktop host adapter
//! (`#[rune::split("shell_assist")]`) for assistive live-region speech (`workspace/system/speech`)
//! and the off-by-default Snooze tabs lab (`shell/tabs/snooze`).
//!
//! The pure helpers (`DockStamp`, `current_dock_stamp`, `dock_request`, `join_queued`,
//! `permission_words`, `reply_summary`) compile on all targets and remain reachable only from
//! `speech`'s active-listening paths.

#![deny(unsafe_code)]

use opencode_kit::model::{Message, Part, Pending};
use rune::Tracked;

use super::Say;
use crate::App;

/// A finished reply's summary is cut here, in characters (trimmed to a word boundary).
const REPLY_MAX: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DockStamp {
    route: (u64, u64), pending: (u64, u64), sessions_lineage: (u64, u64), checkout: (u64, u64),
    settings: (u64, u64), question: (u64, u64), language: (u64, u64),
}

#[inline]
fn cell_tv<T>(t: &Tracked<T>) -> (u64, u64) { (Tracked::id(t), Tracked::version(t)) }

pub(super) fn current_dock_stamp(app: &App) -> DockStamp {
    let slots = &app.kernel.slots;
    DockStamp {
        route: cell_tv(&app.route),
        pending: cell_tv(&app.pending),
        sessions_lineage: crate::session_cost::sessions_lineage_version(app),
        checkout: cell_tv(app.checkout.tracked()),
        settings: cell_tv(&app.settings),
        question: slots.try_tracked(&crate::question::QUESTION).map_or((0, 0), cell_tv),
        language: cell_tv(&app.appearance_state.language),
    }
}

/// The request the open page's dock shows: its id, what a reader hears, and the key of what
/// takes focus.
pub(super) fn dock_request(app: &App) -> Option<(String, String, String)> {
    if let Some(Pending::Permission { id, session, action, resources, automation, .. }) = session_view::dock::permission::asked(app) {
        let base = match automation {
            Some(job) => {
                let target = [job.command.as_str(), job.code.as_str(), job.prompt.as_str()]
                    .into_iter()
                    .find(|s| !s.trim().is_empty())
                    .or_else(|| resources.first().map(String::as_str).filter(|s| !s.trim().is_empty()));
                let q = session_view::dock::permission::automation_question(&action);
                match target {
                    Some(t) => format!("{}: {q}. {t}", job.name),
                    None => format!("{}: {q}", job.name),
                }
            }
            None => permission_words(&action, resources.first().map(String::as_str)),
        };
        let words = match session_view::dock::permission::origin(app, &session) {
            Some(who) => format!("{who}: {base}"),
            None => base,
        };
        return Some((id, words, session_view::dock::permission::PERMISSION_FOCUS.to_owned()));
    }
    let form = session_view::dock::question::asking(app)?;
    let field = form.fields.first();
    let ask = field.map(|f| if f.description.is_empty() { f.title.as_str() } else { f.description.as_str() }).unwrap_or("");
    Some((form.id.clone(), format!("{}. {ask}", opencode_i18n::t!("notification.question.title")), session_view::dock::question::initial_focus(app)))
}

pub(super) fn join_queued(mut queued: Vec<Say>) -> String {
    queued.retain(|s| !s.words.trim().is_empty());
    if queued.len() <= 1 { return queued.pop().map_or_else(String::new, |s| s.words); }
    let cap: usize = queued.iter().map(|s| s.words.len()).sum::<usize>() + (queued.len() - 1) * 2;
    let mut out = String::with_capacity(cap);
    for (i, s) in queued.into_iter().enumerate() {
        if i > 0 { out.push_str(". "); }
        out.push_str(&s.words);
    }
    out
}

/// "Permission required. Run shell commands. git push origin main".
pub(super) fn permission_words(action: &str, target: Option<&str>) -> String {
    let title = opencode_i18n::t!("notification.permission.title");
    let what = session_view::dock::permission::description(action).unwrap_or_else(|| crate::turns::tool_title(action));
    let parts = [title, what, target.unwrap_or("")];
    let (mut cap, mut count) = (0usize, 0usize);
    for p in parts {
        if !p.is_empty() { cap += p.len(); count += 1; }
    }
    let mut out = String::with_capacity(cap + count.saturating_sub(1) * 2);
    for p in parts {
        if !p.is_empty() {
            if !out.is_empty() { out.push_str(". "); }
            out.push_str(p);
        }
    }
    out
}

/// Summary of the current turn's last assistant reply: joins its non-blank text parts without
/// Markdown emphasis marks and trims to a word boundary at [`REPLY_MAX`] characters.
pub(super) fn reply_summary(app: &App, sid: &str) -> Option<String> {
    let assistant = app.transcripts.get(sid)?.messages.iter().rev().take_while(|m| !matches!(m, Message::User { .. })).find_map(|m| match m {
        Message::Assistant(a) if a.parts.iter().any(|p| matches!(p, Part::Text { text } if !text.is_blank())) => Some(a),
        _ => None,
    })?;
    let (mut out, mut chars, mut truncated) = (String::new(), 0usize, false);
    'parts: for part in assistant.parts.iter() {
        let Part::Text { text } = part else { continue };
        if text.is_blank() { continue; }
        let (raw, mut in_fence) = (text.as_cow(), false);
        for line in raw.lines().map(str::trim) {
            if line.starts_with("```") || line.starts_with("~~~") { in_fence = !in_fence; continue; }
            if in_fence { continue; }
            let cleaned = line.trim_start_matches(['#', '*', '-', '>', ' ']);
            let mut wrote = false;
            for c in cleaned.chars() {
                if matches!(c, '*' | '`' | '_') { continue; }
                let need = usize::from(!wrote && !out.is_empty()) + 1;
                if chars + need > REPLY_MAX { truncated = true; break 'parts; }
                if !wrote && !out.is_empty() { out.push(' '); }
                out.push(c);
                chars += need;
                wrote = true;
            }
        }
    }
    if truncated {
        if let Some(cut) = out.rfind(char::is_whitespace) && out[..cut].chars().count() >= REPLY_MAX / 2 {
            out.truncate(cut);
        }
        let end = out.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':')).len();
        out.truncate(end);
        out.push('\u{2026}');
    }
    (!out.is_empty()).then_some(out)
}

