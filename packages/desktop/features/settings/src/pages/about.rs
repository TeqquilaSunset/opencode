//! Settings › About (`settings/about/about.tsx`): the version (pressing it copies it), the
//! licence, the description, the trademark, the typefaces, the third-party notices, the tagline,
//! the MIT and globe marks and the copyright, centred in a 560 pt column.

pub mod notices;
#[cfg(target_arch = "wasm32")]
pub mod split_bridge;

#[cfg(not(debug_assertions))]
use std::sync::OnceLock;

use opencode_i18n::t;
use rune::{Cursor, El, Icon, TextStyle, Tx, col, el, icon, row, text};
use opencode_ui::focus::FocusExt;
use opencode_ui::palette::Pal;

pub use self::notices::NoticesState;
#[cfg(not(target_arch = "wasm32"))]
pub use self::notices::{close as close_notices, dialog as notices_dialog};
use crate::host::SettingsHost;

/// Closes the Third-party notices dialog if open (delegates through `split_bridge` on `wasm32`).
#[cfg(target_arch = "wasm32")]
pub fn close_notices(host: &mut dyn SettingsHost) {
    split_bridge::close_notices(host);
}

/// The Third-party notices modal dialog, while open (delegates through `split_bridge` on `wasm32`).
#[cfg(target_arch = "wasm32")]
pub fn notices_dialog<H: SettingsHost + 'static>(s: &H, p: &Pal, cx: &rune::Cx<H>) -> Vec<El> {
    split_bridge::notices_dialog(s, p, cx)
}

/// `.settings-about-content`: 13 on 20 at 440, -0.04 tracking.
const BODY: TextStyle = TextStyle::new(13.0, 440.0).lh(20.0).tracking(-0.04);

const LEGAL_NAME: &str = "about-legal";
const LEGAL_VIEW: f32 = 91.0;

#[cfg(debug_assertions)]
static LEGAL: Icon = Icon { name: LEGAL_NAME, view: LEGAL_VIEW, body: include_str!("../../assets/legal.svg.body") };

#[cfg(debug_assertions)]
fn legal_icon() -> Option<&'static Icon> {
    Some(&LEGAL)
}

#[cfg(not(debug_assertions))]
opencode_kit::pack_raw_deflate!(packed_legal, include_str!("../../assets/legal.svg.body").as_bytes());

#[cfg(not(debug_assertions))]
#[cold]
#[inline(never)]
fn decode_legal() -> Option<Icon> {
    let text = opencode_kit::json::decompress_raw_utf8_exact(&packed_legal::DATA, packed_legal::RAW_LEN)?;
    Some(Icon { name: LEGAL_NAME, view: LEGAL_VIEW, body: Box::leak(text.into_boxed_str()) })
}

#[cfg(not(debug_assertions))]
fn legal_icon() -> Option<&'static Icon> {
    static ICON: OnceLock<Option<Icon>> = OnceLock::new();
    ICON.get_or_init(decode_legal).as_ref()
}

fn copy_version(host: &mut dyn SettingsHost, value: &str, tx: &mut Tx) {
    tx.copy(value.to_owned());
    host.mark_copied("settings-about-version", tx);
}

fn open_notices(host: &mut dyn SettingsHost, tx: &mut Tx) {
    notices::open(host, tx);
}

pub fn view<H: SettingsHost + 'static>(s: &H, p: &Pal) -> El {
    #[cfg(target_arch = "wasm32")]
    {
        split_bridge::view(s, p)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        view_impl(s, p)
    }
}

fn view_impl<H: SettingsHost + 'static>(s: &H, p: &Pal) -> El {
    let info = s.about_info();
    let version = if info.version.is_empty() { crate::build_version().to_owned() } else { info.version };
    let label = t!("settings.about.version", version = version);
    let copied = s.is_copied("settings-about-version");
    let copy = label.clone();
    let version_button = row()
        .key("settings-about-version")
        .role("button")
        .label(if copied { t!("common.copied").to_owned() } else { format!("{label}, {}", t!("ui.message.copy")) })
        .help(if copied { t!("common.copied") } else { t!("ui.message.copy") })
        .help_above()
        .help_open(copied)
        .h(24.0)
        .my(-2.0)
        .px(6.0)
        .mx(-6.0)
        .radius(4.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .hover_group_focus()
        .hover(p.layer2)
        // The ring follows the hover fill, which reaches past the label (`settings.css`, opencode#65215).
        .focus_default(p)
        .on_press(move |s: &mut H, tx: &mut Tx| copy_version(s, &copy, tx))
        .child(text(label).font(BODY).color(p.muted).group_color(p.text));
    let notices_words = t!("settings.about.notices.title");
    let notices = row()
        .key(notices::TRIGGER_KEY)
        .role("button")
        .label_static(notices_words)
        .cursor(Cursor::Pointer)
        .focus_default(p)
        .hover_group_focus()
        .radius(4.0)
        .on_press(|s: &mut H, tx: &mut Tx| open_notices(s, tx))
        .child(
            col()
                .child(text(notices_words).font(BODY).color(p.muted).group_color(p.text))
                .child(
                    el()
                        .pin(Some(0.0), None, Some(0.0), Some(1.0))
                        .h(1.0)
                        .fill(p.text)
                        .group_opacity(0.0, 1.0),
                ),
        );
    build_about_page(p, [version_button, notices])
}

#[inline(never)]
fn build_about_page(p: &Pal, parts: [El; 2]) -> El {
    let [version_button, notices] = parts;
    let line = |key: &str, words: &str, faint: bool| {
        text(words.to_owned())
            .key(key.to_owned())
            .font(BODY)
            .color(if faint { p.faint } else { p.muted })
            .wrap()
            .align(rune::Align::Center)
    };
    let clipped = |key: &str, glyph: rune::IconSource, w: f32, h: f32| el().key(key.to_owned()).size(w, h).clip_soft(0.0).child(icon(glyph, w));
    let heading = el()
        .key("settings-about-heading")
        .absolute(0.0, 0.0).w(1.0).h(1.0).clip_soft(0.0)
        .role("heading").level(1).label_static(t!("settings.tab.about"))
        .child(text(t!("settings.tab.about")).color(rune::Color::TRANSPARENT).nowrap());
    let content = col()
        .key("settings-about-content")
        .child(heading)
        .w_full()
        .max_w(560.0)
        .min_h(462.0)
        .pt(80.0)
        .pb(80.0)
        .gap(24.0)
        .items_center()
        .child(col().key("settings-about-intro").items_center().gap(14.0).child(version_button).child(line("license", t!("settings.about.license"), false)))
        .child(
            col()
                .key("settings-about-details")
                .w_full()
                .items_center()
                .gap(16.0)
                .child(line("description", t!("settings.about.description"), false))
                .child(line("trademark", t!("settings.about.trademark"), false))
                .child(line("typeset", t!("settings.about.typeset"), false))
                .child(notices),
        )
        .child(line("tagline", t!("settings.about.tagline"), false))
        .children(legal_icon().map(|ic| clipped("settings-about-legal", ic.into(), 109.2, 19.2)))
        .child(
            col()
                .key("settings-about-copyright")
                .w_full()
                .items_center()
                .gap(12.0)
                .child(line("copyright", t!("settings.about.copyright"), false)),
        );
    col().key("settings-about").w_full().px(24.0).items_center().child(content)
}

/// Polls About's web state on `wasm32` (delegates through `split_bridge`).
#[cfg(target_arch = "wasm32")]
pub fn poll(s: &mut dyn SettingsHost, now: f64, tx: &mut Tx) -> bool {
    split_bridge::poll(s, now, tx)
}
