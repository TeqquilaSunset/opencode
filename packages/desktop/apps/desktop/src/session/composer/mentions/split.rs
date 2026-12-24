//! Lazy app split boundary (`#[rune::split("mentions")]`) for `opencode-feature-mentions`
//! (`@` context popover, bare-`@` empty-query rows, wire/badge encoding, and session chip context
//! menu). Live search, the session index, `fuzzysort`/`query`, `/cd` directory completion, and
//! `search_unicode` live behind `#[rune::split("mentions_search")]` in [`search_split`].
//!
//! Lightweight state slots (`MENTIONS`, `SESSION_REFS`), `query`/`active`, `mention_title`,
//! `bubble_text`, `session_ref_of`, `open_mentioned`, `echo_wire_mentions`, and the unloaded
//! `mention_wire`/`echo_mentions`/`resolve_skill_id` fallbacks stay in the main module with zero
//! `dyn MentionsHost` vtable references. On native desktop, [`ready_module`]
//! returns the eagerly built `Copy` vtable synchronously in zero frames.

#![deny(unsafe_code)]

use std::rc::Rc;
use std::sync::OnceLock;

use opencode_feature_mentions::{Item, Wire, directory};
use opencode_kernel::Slot;
use opencode_kit::servers::ServerKey;
use rune::split::{SplitSlot, slot};
use rune::{Cx, El, PointerPress, Tx, Waker};

use crate::App;
use crate::palette::Pal;
use crate::suggestions::SUGGEST;
use crate::surfaces::split::LoadPhase;

/// Per-window split slot and deferred open state (`0` new `App` fields).
pub(super) static MENTIONS_SPLIT: Slot<MentionsSplit> = Slot::new_untracked_mut();

/// `Copy` vtable of plain function pointers returned across `#[rune::split("mentions")]`.
#[derive(Clone, Copy)]
pub(super) struct MentionsModule {
    pub(super) resolve_skill_id_for: for<'a> fn(&'a App, &ServerKey, &str, &str) -> Option<&'a str>,
    pub(super) mention_items_shared: fn(&App) -> Rc<[Item]>,
    pub(super) mention_items: fn(&App) -> Vec<Item>,
    pub(super) pick: fn(&mut App, &str),
    pub(super) sync_search: fn(&mut App, &mut Tx),
    pub(super) poll: fn(&mut App, &mut Tx) -> bool,
    pub(super) mention_wire: fn(&App) -> Wire,
    pub(super) echo_mentions: fn(&App, &str),
    pub(super) open_session_chip_menu: fn(&mut App, &str, PointerPress, &mut Tx),
    view: fn(&App, &Pal, &Cx<App>) -> Option<El>,
    pub(super) directory_sync: fn(&mut App, Option<&str>, &mut Tx),
    pub(super) directory_poll: fn(&mut App, &mut Tx) -> bool,
    pub(super) directory_paths: fn(&App) -> Vec<String>,
    pub(super) directory_stale: fn(&App, &str) -> bool,
    pub(super) directory_close: fn(&mut App),
}

/// Per-window loader slot and lazy coordination state stored in [`MENTIONS_SPLIT`].
pub(super) struct MentionsSplit {
    #[allow(dead_code)]
    slot: SplitSlot<MentionsModule>,
    #[allow(dead_code)]
    phase: LoadPhase,
}

impl Default for MentionsSplit {
    fn default() -> Self {
        Self {
            slot: slot(loader::load_mentions_module),
            phase: LoadPhase::Idle,
        }
    }
}

// `#[rune::split]` splices the body block into `async move { $block }` for the native wrapper.
#[allow(unused_braces)]
mod loader {
    use super::{MentionsModule, build_module};

    #[rune::split("mentions")]
    pub(super) async fn load_mentions_module() -> MentionsModule {
        build_module()
    }
}

fn resolve_skill_id_for_impl<'a>(s: &'a App, server: &ServerKey, dir: &str, name_or_id: &str) -> Option<&'a str> {
    opencode_feature_mentions::resolve_skill_id_for(s, server, dir, name_or_id)
}

fn build_module() -> MentionsModule {
    MentionsModule {
        resolve_skill_id_for: resolve_skill_id_for_impl,
        mention_items_shared: |s| opencode_feature_mentions::mention_items_shared(s),
        mention_items: |s| opencode_feature_mentions::mention_items(s),
        pick: |s, key| opencode_feature_mentions::pick(s, key),
        sync_search: |s, tx| opencode_feature_mentions::sync_search(s, tx),
        poll: |s, tx| opencode_feature_mentions::poll(s, tx),
        mention_wire: |s| opencode_feature_mentions::mention_wire(s),
        echo_mentions: |s, id| opencode_feature_mentions::echo_mentions(s, id),
        open_session_chip_menu: |s, id, press, tx| opencode_feature_mentions::open_session_chip_menu(s, id, press, tx),
        view: opencode_feature_mentions::view::<App>,
        directory_sync: |s, query, tx| directory::sync(s, query, tx),
        directory_poll: |s, tx| directory::poll(s, tx),
        directory_paths: |s| directory::paths(s),
        directory_stale: |s, query| directory::stale(s, query),
        directory_close: |s| directory::close(s),
    }
}

#[inline]
pub(super) fn eager_module() -> MentionsModule {
    static MOD: OnceLock<MentionsModule> = OnceLock::new();
    *MOD.get_or_init(build_module)
}

#[inline]
pub(super) fn ready_module(_s: &App) -> Option<MentionsModule> { Some(eager_module()) }

/// Wires the window waker (and, on native desktop, a `jobs.poll`-backed `App::deliverer` wake so
/// chunk completion and deadlines run even when `mentions.poll` is gated by `SKIP_MENTIONS_IDLE`,
/// `SKIP_TIMELINE_QUIET`, or `SKIP_DRAG`).
pub(super) fn setup_waker(s: &mut App, w: Waker) {
    {
        rune::split::set_stale_build_waker(w.clone());
        s.kernel.slots.get_mut(&super::MENTIONS).set_waker(w.clone());
        let st = s.kernel.slots.get_or_default_mut_untracked(&MENTIONS_SPLIT);
        st.slot.set_waker(w);
        st.phase = LoadPhase::Initialized;
    }
}

fn render_ready_overlay(s: &App, cx: &Cx<App>, m: MentionsModule) -> Vec<El> {
    let p = &crate::palette::pal(s.dark(cx));
    (m.view)(s, p, cx).into_iter().collect()
}

pub(super) fn is_open(s: &App) -> bool {
    s.kernel.slots.get(&SUGGEST).state.context().is_some()
}

pub(super) fn render_overlay(s: &App, cx: &Cx<App>) -> Vec<El> {
    render_ready_overlay(s, cx, eager_module())
}

