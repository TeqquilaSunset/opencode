//! The flat new-session OpenCode wordmark.

use opencode_ui::palette::Pal;
use rune::{El, el, row};

/// The new-session wordmark (`new-session/view.tsx:105-113`): its box spans 80% of up to 720 pt at
/// the logo's 234:42; the logo inside is 78x14 whole-point pitches, `max(3, round(box / 78))`, its
/// origin rounded in the panel (`fitStage`). `width` and `height` are the panel's, from the last
/// layout; `top` is the box's top in the panel.
pub(super) fn wordmark(p: &Pal, width: f32, top: Option<f32>) -> El {
    let width = f64::from(if width > 0.0 { width } else { 1280.0 });
    let span = 0.8 * (width - 48.0).min(720.0);
    let content = (width - 48.0).min(880.0);
    let bx = 24.0 + (width - 48.0 - content) / 2.0 + (content - span) / 2.0;
    let by = f64::from(top.unwrap_or(0.0));
    let bw = span;
    let bh = span * 42.0 / 234.0;
    let pitch = (bw / 78.0).round().max(3.0);
    let sx = (bx + (bw - pitch * 78.0) / 2.0).round();
    let sy = (by + (bh - pitch * 14.0) / 2.0).round();
    let k = (pitch / 3.0) as f32;
    let at = [(sx - bx) as f32, (sy - by) as f32];
    let (stem, weak) = letter_colors(p);
    let (stem, weak) = (stem.alpha(stem.a * 0.16), weak.alpha(weak.a * 0.16));
    let still = logo_at(k, stem, weak).key("wordmark").absolute(at[0], at[1]);
    let boxed =
        el().key("wordmark-box").w(bw as f32).h(bh as f32).instant_changes().child(still);
    row().key("wordmark-row").w_full().justify_center().child(boxed)
}

fn logo_at(k: f32, stem: rune::Color, weak: rune::Color) -> El {
    const RECTS: [(f32, f32, f32, f32, bool); 40] = [
        (0., 6., 24., 6., false), (0., 12., 6., 24., false), (18., 12., 6., 24., false), (6., 30., 12., 6., false), (6., 18., 12., 12., true),
        (30., 6., 24., 6., false), (30., 12., 6., 30., false), (48., 12., 6., 24., false), (36., 30., 12., 6., false), (36., 18., 12., 12., true),
        (60., 6., 24., 6., false), (60., 12., 6., 24., false), (78., 12., 6., 12., false), (66., 18., 12., 6., false), (66., 30., 18., 6., false), (66., 24., 18., 6., true),
        (90., 6., 18., 6., false), (90., 12., 6., 24., false), (108., 12., 6., 24., false), (96., 18., 12., 18., true),
        (120., 6., 24., 6., false), (120., 12., 6., 18., false), (120., 30., 24., 6., false), (126., 18., 18., 12., true),
        (150., 6., 24., 6., false), (150., 12., 6., 24., false), (168., 12., 6., 24., false), (156., 30., 12., 6., false), (156., 18., 12., 12., true),
        (180., 6., 18., 6., false), (198., 0., 6., 36., false), (180., 12., 6., 24., false), (186., 30., 12., 6., false), (186., 18., 12., 12., true),
        (210., 6., 24., 6., false), (210., 12., 6., 24., false), (228., 12., 6., 12., false), (216., 18., 12., 6., false), (216., 30., 18., 6., false), (216., 24., 18., 6., true),
    ];
    let mut logo = el().size(78.0 * 3.0 * k, 14.0 * 3.0 * k).dir(rune::Direction::Ltr);
    for (x, y, w, h, counter) in RECTS {
        logo = logo.child(
            el().absolute(x * k, y * k).size(w * k, h * k).fill(if counter { weak } else { stem }),
        );
    }
    logo
}

fn letter_colors(p: &Pal) -> (rune::Color, rune::Color) {
    let hex = |h: &str| rune::color::hex(h).unwrap_or(rune::Color::BLACK);
    match (p.theme, p.dark) {
        (0, true) => (hex("#7e7e7e"), hex("#343434")),
        (0, false) => (hex("#8f8f8f"), hex("#8f8f8f").alpha(0.3)),
        (_, _) => (p.standard.icon, p.standard.icon.alpha(0.3)),
    }
}
