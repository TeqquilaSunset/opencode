use super::*;
use super::list::Fold;
use crate::odometer::odometer;

// ---------------------------------------------------------------------------------------------
// An automation's sessions in a day group (`list.rs`): one quiet row, "Flow · 12 running ·
// 400 done", that opens to their rows. Every fold opens and shuts together, remembered.

/// The chevron's turn, as the inbox's Working header's.
const TURN: Spring = Spring::new(0.15, 0.0);

/// `f`'s row in day group `day`, and its sessions' rows (`rows`) under it while open.
pub(super) fn view(p: &Pal, day: &str, f: &Fold<'_>, open: bool, rows: Vec<El>, tier: Tier) -> El {
    let key = ["fold-", day, "-", f.name].concat();
    let dot = || text("·").font(UI).color(p.faint);
    let mut words = row().key("words").grow(1.0).shrink().min_w(0.0).gap(6.0).center_y().child(text(f.name).font(UI_MED).color(p.muted));
    if f.running > 0 {
        let label = t!("rune.home.automation.running", count = f.running);
        words = words.child(dot()).child(odometer([key.as_str(), "-running"].concat(), label, f.running as f64, UI, p.muted));
    }
    let done = f.total - f.running;
    if done > 0 {
        let label = t!("rune.home.automation.done", count = done);
        let done_key = [key.as_str(), "-done"].concat();
        let done_ink = if p.dark { p.faint } else { p.muted };
        let done_el = if f.running > 0 {
            odometer(done_key, label, done as f64, UI, done_ink)
        } else {
            text(label).key(done_key).font(UI.features("\"tnum\"")).color(done_ink).transition(rune::Transition::none())
        };
        words = words.child(dot()).child(done_el);
    }
    let head = row()
        .key("fold-head")
        .role("button")
        .label(f.name)
        .expanded(open)
        .focusable(true)
        .w_full()
        .h(40.0)
        .pl(if tier == Tier::Narrow { 6.0 } else { 12.0 })
        .pr(12.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .focus_inset(p)
        .hover_group()
        .hover(p.hover)
        .press(p.pressed)
        .on_press(|s: &mut App, _: &mut Tx| s.toggle_home_automations())
        .child(
            el().key("chevron-box").size(16.0, 16.0).center().child(
                icon(&ic::FILL_TRIANGLE_DOWN, 14.0)
                    .key("chevron")
                    .color(p.icon_muted)
                    .group_color(p.icon)
                    .icon_rotation(if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 })
                    .motion(TURN),
            ),
        )
        .child(words);
    let mut fold = col().key(key).w_full().gap(1.0).child(head);
    if open {
        fold = fold.child(col().key("fold-rows").role("list").w_full().gap(1.0).clip_soft(0.0).children(rows));
    }
    fold
}
