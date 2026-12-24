//! Retained background-shell lookup (bounded per-session TLS index), event-row disclosure
//! tracking, output precedence, and static `ConsoleOutput` rendering shared by [`super`] and
//! [`crate::activity::shell_event`].

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use opencode_kit::model::{Inbox, Message, Notice, NoticeKind, ShellFinished, Transcript};
use rune::{El, col, el, text};

use super::{
    Call, ConsoleFold, Part, RING, console_shell, exceeds_inline_console, follow, log, output,
    output_view_opt, section, section_text,
};
use crate::TimelineHost;
use crate::disclosure::Disclosures;
use crate::palette::Pal;
use crate::style::TOOL_CODE;

/// Compact stamp of a retained [`ShellFinished`] for O(1) memo invalidation.
pub(crate) type FinishedShellStamp = (usize, usize, Option<i64>, u8);

/// Outcome of resolving a shell's display/copy output without letting stale follower buffers
/// override a durable finished notice.
pub(crate) enum ResolvedShellOutput<'a> {
    /// Active live output (or fallback fetched output when no finished notice exists).
    Live(&'a str),
    /// Durable finished notice carrying a non-empty body.
    Finished(Arc<ShellFinished>),
    /// Shell is no longer running and its finished notice has no body; suppress stale buffers.
    FinishedEmpty,
    /// Neither live output nor a finished notice is available yet.
    None,
}

const MAX_INDEX_SESSIONS: usize = 4;

struct IndexEntry {
    source: u64,
    session: Box<str>,
    version: u64,
    structural_rev: u64,
    cold_count: usize,
    hot_len: usize,
    first_id: Box<str>,
    last_id: Box<str>,
    // SipHash because `shell_id` keys come from untrusted wire notices.
    by_shell: HashMap<Box<str>, Arc<ShellFinished>>,
}

impl IndexEntry {
    fn new(source: u64, session: &str, version: u64, t: &Transcript) -> Self {
        let mut by_shell = HashMap::new();
        scan_range(&t.messages, &mut by_shell);
        Self {
            source, session: Box::from(session), version,
            structural_rev: t.structural_rev(), cold_count: t.cold_message_count(),
            hot_len: t.messages.len(),
            first_id: Box::from(t.messages.first().map_or("", Message::id)),
            last_id: Box::from(t.messages.last().map_or("", Message::id)),
            by_shell,
        }
    }

    fn sync(&mut self, version: u64, t: &Transcript) {
        if self.version == version { return; }
        let (rev, cold, len) = (t.structural_rev(), t.cold_message_count(), t.messages.len());
        let same_prefix = self.structural_rev != 0
            && rev == self.structural_rev && cold == self.cold_count && len >= self.hot_len
            && (self.hot_len == 0
                || (!self.first_id.is_empty() && !self.last_id.is_empty()
                    && t.messages.first().is_some_and(|m| m.id() == &*self.first_id)
                    && t.messages.get(self.hot_len - 1).is_some_and(|m| m.id() == &*self.last_id)));
        let start = if same_prefix { self.hot_len } else {
            self.by_shell.clear();
            (self.structural_rev, self.cold_count) = (rev, cold);
            0
        };
        if let Some(tail) = t.messages.get(start..) && !tail.is_empty() { scan_range(tail, &mut self.by_shell); }
        self.version = version;
        if start == 0 || self.hot_len != len {
            self.hot_len = len;
            sync_anchor(&mut self.first_id, t.messages.first().map_or("", Message::id));
            sync_anchor(&mut self.last_id, t.messages.last().map_or("", Message::id));
        }
    }
}

thread_local! {
    static FINISHED_INDEX: RefCell<Vec<IndexEntry>> = const { RefCell::new(Vec::new()) };
    static INDEX_REST_HOOK: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn clear_on_rest() {
    let _ = FINISHED_INDEX.try_with(|cell| {
        if let Ok(mut list) = cell.try_borrow_mut() {
            list.clear();
            list.shrink_to_fit();
        }
    });
}

/// Approximate index-owned heap bytes (excluding `Arc<ShellFinished>` payloads owned by the
/// transcript and already accounted for by `Finished::heap_bytes`).
pub(super) fn cache_bytes() -> usize {
    FINISHED_INDEX
        .try_with(|cell| {
            let Ok(list) = cell.try_borrow() else { return 0 };
            list.capacity()
                .saturating_mul(std::mem::size_of::<IndexEntry>())
                .saturating_add(
                    list.iter()
                        .map(|e| {
                            e.session.len().saturating_add(e.first_id.len()).saturating_add(e.last_id.len())
                                .saturating_add(
                                    e.by_shell.capacity().saturating_mul(
                                        std::mem::size_of::<(Box<str>, Arc<ShellFinished>)>(),
                                    ),
                                )
                                .saturating_add(e.by_shell.keys().map(|k| k.len()).sum::<usize>())
                        })
                        .sum::<usize>(),
                )
        })
        .unwrap_or(0)
}

fn ensure_rest_hook() {
    INDEX_REST_HOOK.with(|done| {
        if !done.get() {
            done.set(true);
            rune::register_thread_rest_hook(clear_on_rest);
        }
    });
}

fn sync_anchor(slot: &mut Box<str>, next: &str) { if &**slot != next { *slot = Box::from(next); } }

fn scan_range(messages: &[Message], map: &mut HashMap<Box<str>, Arc<ShellFinished>>) {
    for m in messages {
        if let Message::Notice(Notice { kind: NoticeKind::Finished(fin), .. }) = m
            && !fin.subagent
            && let Some(id) = fin.shell.as_deref().filter(|id| !id.is_empty())
            && let Some(sr) = &fin.shell_result
        {
            map.insert(Box::from(id), Arc::clone(sr));
        }
    }
}

fn find_in_messages(messages: &[Message], shell_id: &str) -> Option<Arc<ShellFinished>> {
    messages.iter().rev().find_map(|m| match m {
        Message::Notice(Notice { kind: NoticeKind::Finished(fin), .. })
            if !fin.subagent && fin.shell.as_deref() == Some(shell_id) => fin.shell_result.clone(),
        _ => None,
    })
}

fn sync_and_lookup(
    source: u64, session: &str, version: u64, shell_id: &str, t: &Transcript,
) -> (Option<Arc<ShellFinished>>, bool) {
    FINISHED_INDEX.with(|cell| {
        let Ok(mut list) = cell.try_borrow_mut() else { return (find_in_messages(&t.messages, shell_id), false); };
        if let Some(pos) = list.iter().position(|e| e.source == source && &*e.session == session) {
            if pos > 0 { list[..=pos].rotate_right(1); }
            list[0].sync(version, t);
            return (list[0].by_shell.get(shell_id).cloned(), false);
        }
        let entry = IndexEntry::new(source, session, version, t);
        let found = entry.by_shell.get(shell_id).cloned();
        if list.len() >= MAX_INDEX_SESSIONS { list.pop(); }
        list.insert(0, entry);
        (found, true)
    })
}

fn find_in_inbox(inbox: &Inbox, shell_id: &str) -> Option<Arc<ShellFinished>> {
    inbox.waiting_notices().find_map(|n| match &n.kind {
        NoticeKind::Finished(fin) if !fin.subagent && fin.shell.as_deref() == Some(shell_id) => {
            fin.shell_result.clone()
        }
        _ => None,
    })
}

/// Returns the retained [`ShellFinished`] for `shell_id` in `session`'s transcript (via a bounded
/// per-`(source, session)` TLS index updated incrementally on tail appends) or waiting inbox.
pub(crate) fn lookup_finished<S: TimelineHost>(
    s: &S,
    session: &str,
    shell_id: &str,
) -> Option<Arc<ShellFinished>> {
    if shell_id.is_empty() || session.is_empty() {
        return None;
    }
    // Same `transcript_version` hits without inspecting the transcript. When `version` advances
    // (such as on streaming text deltas), `IndexEntry::sync` scans only `hot_len..` while
    // `structural_rev`, `cold_count`, and the non-empty `[0]` / `[hot_len - 1]` IDs hold; any
    // structural edit (`merge_from`, prepend, cold pack/unpack, revert, or in-place replacement)
    // clears and rebuilds `by_shell` in place.
    let from_transcript = match s.transcript_version(session) {
        Some(version) => {
            let source = s.transcript_source_id();
            let hit = FINISHED_INDEX.with(|cell| {
                let Ok(mut list) = cell.try_borrow_mut() else { return None };
                let pos = list.iter().position(|e| e.source == source && &*e.session == session && e.version == version)?;
                if pos > 0 { list[..=pos].rotate_right(1); }
                Some(list[0].by_shell.get(shell_id).cloned())
            });
            match hit {
                Some(found) => found,
                None => match s.with_transcript(session, |t| sync_and_lookup(source, session, version, shell_id, t)) {
                    Some((found, inserted)) => {
                        if inserted { ensure_rest_hook(); }
                        found
                    }
                    None => {
                        FINISHED_INDEX.with(|cell| {
                            if let Ok(mut list) = cell.try_borrow_mut() {
                                list.retain(|e| !(e.source == source && &*e.session == session));
                            }
                        });
                        None
                    }
                },
            }
        }
        None => s.with_transcript(session, |t| find_in_messages(&t.messages, shell_id)).flatten(),
    };
    from_transcript.or_else(|| s.inbox_for(session).and_then(|ib| find_in_inbox(ib, shell_id)))
}

/// Returns a compact stamp for `shell_id`'s retained [`ShellFinished`], or `None` when absent.
pub(crate) fn finished_stamp<S: TimelineHost>(
    s: &S,
    session: &str,
    shell_id: &str,
) -> Option<FinishedShellStamp> {
    let sr = lookup_finished(s, session, shell_id)?;
    let flags = u8::from(sr.signal.is_some())
        | (u8::from(sr.timeout) << 1)
        | (u8::from(sr.killed) << 2);
    Some((Arc::as_ptr(&sr) as usize, sr.body.as_deref().map_or(0, str::len), sr.exit, flags))
}

/// Resolves the output to show or copy for `shell_id`.
/// A [`ShellFinished`] (inline or indexed) is unconditionally authoritative so a transient stale
/// running bit or incomplete `Followers` `Kept`/`Missing` buffer never overrides a finished result.
/// Live `s.shell_output(id)` is read only when no [`ShellFinished`] exists yet.
pub(crate) fn resolve_output<'a, S: TimelineHost>(
    s: &'a S,
    session: Option<&str>,
    shell_id: Option<&str>,
    own_finished: Option<&Arc<ShellFinished>>,
) -> ResolvedShellOutput<'a> {
    let id = shell_id.filter(|id| !id.is_empty());
    let finished = own_finished
        .cloned()
        .or_else(|| id.zip(session).and_then(|(id, sid)| lookup_finished(s, sid, id)));
    if let Some(sr) = finished {
        return if sr.body.as_deref().is_some_and(|b| !b.is_empty()) {
            ResolvedShellOutput::Finished(sr)
        } else {
            ResolvedShellOutput::FinishedEmpty
        };
    }
    match id.and_then(|id| s.shell_output(id)).filter(|o| !o.is_empty()) {
        Some(live) => ResolvedShellOutput::Live(live),
        None => ResolvedShellOutput::None,
    }
}

/// Whether shell disclosure `k` is actually rendered (all collapsible ancestor disclosures are
/// open). Standalone `GroupKind::Work` rows have no outer `ContextGroup` toggle, so only
/// `grouped_view` items tagged `:g:sh:` require their outer `{group}` ancestor to be open.
pub(crate) fn item_key_visible(expanded: &Disclosures, k: &str) -> bool {
    if let Some((parent, rest)) = k.split_once(":item-") {
        if !expanded.contains(parent) {
            return false;
        }
        if rest.contains(":g:sh:")
            && let Some((outer, _)) = parent.split_once(":events:")
            && !expanded.contains(outer)
        {
            return false;
        }
        return true;
    }
    k.contains(":solo:sh:")
}

/// Zero-copy output handle for `console::shell`, cloning `Arc<str>` instead of copying up to
/// 256 KiB when displaying a retained `ShellFinished` body.
pub(super) enum SharedOutput<'a> {
    Borrowed(Cow<'a, str>, Option<Arc<str>>),
    Arc(Arc<str>),
}

impl SharedOutput<'_> {
    pub(super) const EMPTY: Self = Self::Borrowed(Cow::Borrowed(""), None);

    pub(super) fn as_str(&self) -> &str {
        match self {
            Self::Borrowed(s, _) => s,
            Self::Arc(a) => a,
        }
    }

    pub(super) fn arc(&self) -> Option<Arc<str>> {
        match self {
            Self::Borrowed(_, a) => a.clone(),
            Self::Arc(a) => Some(Arc::clone(a)),
        }
    }
}

/// Whether a visibly mounted shell disclosure for `c`'s exact `shell_id` is open and matches
/// the parent row's current rendered shape in the active session's projection (`:solo:sh:{id}`
/// only when rendered as a single-shell tile; `:item-{k}:…:sh:{id}` only when rendered as a
/// list item with all collapsible ancestors open). Bare `c-ev-{id}` headers never stream.
pub(super) fn event_open<S: TimelineHost>(s: &S, c: &Call) -> bool {
    let exp = s.expanded();
    if exp.none_touched() {
        return false;
    }
    let Some(shell_id) = c.summary().shell_id().filter(|id| !id.is_empty()) else {
        return false;
    };
    let Some(session) = s.active_session_id() else {
        return false;
    };
    event_open_impl(s, session, shell_id)
}

fn event_open_impl<S: TimelineHost>(s: &S, session: &str, shell_id: &str) -> bool {
    let exp = s.expanded();
    let tiles = s.timeline_tiles();
    exp.any_open_shell_key(shell_id, |k| {
        if !item_key_visible(exp, k) {
            return false;
        }
        if let Some((parent, _)) = k.split_once(":solo:sh:") {
            return tiles
                && crate::timeline::shell_event_row_shape(s, session, parent, false, shell_id, None)
                    == crate::timeline::ShellEventRowShape::Solo;
        }
        if let Some((parent, rest)) = k.split_once(":item-") {
            let Some(idx) = rest.split(':').next().and_then(|n| n.parse::<usize>().ok()) else {
                return false;
            };
            let nested = rest.contains(":g:sh:");
            return crate::timeline::shell_event_row_shape(s, session, parent, nested, shell_id, Some(idx))
                == crate::timeline::ShellEventRowShape::List;
        }
        false
    })
}

pub(super) fn current_output<'a, S: TimelineHost>(
    s: &'a S,
    session: Option<&str>,
    c: &Call<'a>,
) -> Cow<'a, str> {
    if let Some((id, _)) = follow(c, |_| false) {
        match resolve_output(s, session, Some(id), None) {
            ResolvedShellOutput::Live(live) => return Cow::Borrowed(live),
            ResolvedShellOutput::Finished(sr) => {
                return Cow::Owned(sr.body.as_deref().unwrap_or("").to_owned());
            }
            ResolvedShellOutput::FinishedEmpty => return Cow::Borrowed(""),
            ResolvedShellOutput::None => {}
        }
    }
    output(c)
}

pub(super) fn current_output_shared<'a, S: TimelineHost>(
    s: &'a S,
    session: Option<&str>,
    c: &Call<'a>,
) -> SharedOutput<'a> {
    let out = current_output_shared_inner(s, session, c);
    out
}

fn current_output_shared_inner<'a, S: TimelineHost>(
    s: &'a S,
    session: Option<&str>,
    c: &Call<'a>,
) -> SharedOutput<'a> {
    if let Some((id, _)) = follow(c, |_| false) {
        match resolve_output(s, session, Some(id), None) {
            ResolvedShellOutput::Live(live) => return SharedOutput::Borrowed(Cow::Borrowed(live), None),
            ResolvedShellOutput::Finished(sr) => {
                return match &sr.body {
                    Some(body) => SharedOutput::Arc(Arc::clone(body)),
                    None => SharedOutput::EMPTY,
                };
            }
            ResolvedShellOutput::FinishedEmpty => return SharedOutput::EMPTY,
            ResolvedShellOutput::None => {}
        }
    }
    SharedOutput::Borrowed(output(c), c.payload.output_arc(c.status))
}

pub(super) fn current_output_len<S: TimelineHost>(
    s: &S,
    session: Option<&str>,
    c: &Call<'_>,
) -> usize {
    if let Some((id, _)) = follow(c, |_| false) {
        match resolve_output(s, session, Some(id), None) {
            ResolvedShellOutput::Live(live) => return live.len(),
            ResolvedShellOutput::Finished(sr) => return sr.body.as_deref().map_or(0, str::len),
            ResolvedShellOutput::FinishedEmpty => return 0,
            ResolvedShellOutput::None => {}
        }
    }
    crate::tools::output_len(c)
}

struct ShellConsoleSpec<'a> {
    session: &'a str,
    card_id: &'a str,
    command: Option<&'a str>,
    body: Option<&'a str>,
    shared: Option<Arc<str>>,
    empty_label: Option<&'a str>,
}

/// Reuses [`super::console`]'s card, hairline border, `MAX_H`-capped scroll viewport, and
/// hover-reveal copy buttons for an expanded background shell event row (`ConsoleFold::Static`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn shell_console<S: TimelineHost>(
    s: &S,
    p: &Pal,
    session: &str,
    card_id: &str,
    command: Option<&str>,
    body: Option<&str>,
    shared: Option<Arc<str>>,
    empty_label: Option<&str>,
    copy_command: impl Fn(&mut S) -> Option<String> + 'static,
    copy_output: impl Fn(&mut S) -> Option<String> + 'static,
) -> El {
    let spec = ShellConsoleSpec { session, card_id, command, body, shared, empty_label };
    shell_console_impl(s, p, spec, copy_command, copy_output)
}

fn shell_console_impl<S: TimelineHost>(
    s: &S,
    p: &Pal,
    spec: ShellConsoleSpec<'_>,
    copy_command: impl Fn(&mut S) -> Option<String> + 'static,
    copy_output: impl Fn(&mut S) -> Option<String> + 'static,
) -> El {
    let mut stack = col().key("bash-body").w_full();
    let mut has_cmd = false;
    if let Some(cmd) = spec.command.filter(|c| !c.is_empty()) {
        has_cmd = true;
        let words = if exceeds_inline_console(cmd) {
            log::rows::<S>(p, cmd, TOOL_CODE, p.text, false, TOOL_CODE.line_px())
        } else {
            text(cmd.to_owned()).font(TOOL_CODE).color(p.text).wrap_anywhere()
        };
        let part = Part {
            name: "command",
            fill: p.bg_base,
            label: opencode_i18n::t!("ui.message.copy"),
            rule: false,
        };
        stack = stack.child(section(s, p, spec.card_id, part, words, copy_command));
    }
    if let Some(raw) = spec.body.filter(|b| !b.is_empty()) {
        let words = output_view_opt::<S>(p, spec.session, None, raw, spec.shared, true);
        let part = Part {
            name: "result",
            fill: p.layer1,
            label: opencode_i18n::t!("ui.message.copyOutput"),
            rule: has_cmd,
        };
        stack = stack.child(section(s, p, spec.card_id, part, words, copy_output));
    } else if let Some(note) = spec.empty_label.filter(|n| !n.is_empty()) {
        let rule_h = if has_cmd { crate::scroller::border_width(RING) } else { 0.0 };
        let words = text(note.to_owned()).font(TOOL_CODE).color(p.faint).wrap_anywhere();
        let mut sec = col().key("result").w_full().fill(p.layer1).child(section_text(p, words, rule_h));
        if has_cmd {
            sec = sec.child(el().key("rule").absolute(0.0, 0.0).w_full().h(rule_h).fill(p.border));
        }
        stack = stack.child(sec);
    }
    console_shell(p, stack, ConsoleFold::Static, false)
}

