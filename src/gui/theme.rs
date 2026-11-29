//! Colours, type and the dark theme. Pure black ground, white type, white glow on the things that
//! matter, and one ramp of greys that every chart and bar draws from, so the data reads as light.

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke,
    TextStyle, ThemePreference,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Pure black. Everything sits on it.
pub const BLACK: Color32 = Color32::from_rgb(0, 0, 0);
/// Cards lift a hair off the black.
pub const CARD: Color32 = Color32::from_rgb(8, 8, 10);
/// The navigation pane and the top strip.
pub const SHELL: Color32 = Color32::from_rgb(3, 3, 4);

/// White at a given strength. Lines, fills, and hovers are all white, so they share one ink. The
/// named steps below are the ones the window uses.
pub const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

/// Alternate table rows.
pub const BAND: Color32 = white(6);
/// Navigation rows under the pointer.
pub const HOVER: Color32 = white(12);
/// Hairlines, plot grid lines, the tracks behind bars and gauges, and controls at rest.
pub const HAIR: Color32 = white(16);
/// The selected navigation row.
pub const SELECTED: Color32 = white(22);
/// The outline of cards and controls. Also the fill of a hovered control, and the glow of a
/// disabled primary button.
pub const EDGE: Color32 = white(30);
/// A control that is pressed or has keyboard focus, and the selection.
pub const PRESSED: Color32 = white(60);
/// The light on an accent: the glow behind the primary button, the top of a card, and the outline
/// of an unlit star.
pub const GLOW: Color32 = white(120);
/// The soft light washes behind the content. Both are white at a low strength; the second is fainter.
pub const WASH: Color32 = white(14);
pub const WASH_COOL: Color32 = white(10);
/// The window buttons when pressed and when hovered, and the seam line beside them.
pub const BUTTON_PRESS: Color32 = white(48);
pub const BUTTON_HOVER: Color32 = white(24);
pub const SEAM: Color32 = white(90);

pub const TEXT: Color32 = Color32::from_rgb(255, 255, 255);
/// Body text and the labels of fields.
pub const TEXT_SOFT: Color32 = white(196);
/// Captions, and the reason a value is missing.
pub const TEXT_FAINT: Color32 = white(120);

/// Statuses. Each one is also a word on screen, so colour is never the only cue.
pub const OK: Color32 = Color32::from_rgb(52, 211, 153);
pub const WARN: Color32 = Color32::from_rgb(251, 191, 36);
pub const BAD: Color32 = Color32::from_rgb(251, 113, 133);

/// The ramp every data visual and rule draws from: light grey at the low end, pure white at the
/// high end. The white end is what glows.
pub const RAMP: [Color32; 3] = [
    Color32::from_rgb(138, 138, 146),
    Color32::from_rgb(214, 214, 220),
    Color32::from_rgb(255, 255, 255),
];

/// Corner radii. Kept small: cards are 4, controls are 2.
pub const RADIUS_CARD: u8 = 4;
pub const RADIUS_CONTROL: u8 = 2;

/// Button labels, in both the primary and the secondary style, so the two sit side by side.
pub const BUTTON_SIZE: f32 = 14.0;

/// The heading font family. Titles and numbers use it.
const HEADING: &str = "heading";
/// The body font family. Everything else uses the proportional family.
const BODY: &str = "body";

/// The heading font: Bahnschrift, the DIN-style face Windows ships for its own dashboards.
pub fn heading_family() -> FontFamily {
    FontFamily::Name(HEADING.into())
}

/// `value` clamped to 0 to 1. NaN counts as 0, so a missing reading draws as empty.
pub fn unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// The ramp colour at `t`, from 0 (light grey) to 1 (white).
pub fn ramp(t: f32) -> Color32 {
    let last = RAMP.len() - 1;
    let position = unit(t) * last as f32;
    let index = (position.floor() as usize).min(last - 1);
    lerp(RAMP[index], RAMP[index + 1], position - index as f32)
}

/// A colour between `a` and `b`. `t` is 0 for `a` and 1 for `b`.
fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// The same colour with a different strength.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Black with the look of the window: white type, white glow, small corners, and a fine edge.
pub fn apply(ctx: &Context) {
    ctx.set_theme(ThemePreference::Dark);
    install_fonts(ctx);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BLACK;
    visuals.window_fill = CARD;
    visuals.window_stroke = Stroke::new(1.0, EDGE);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_CARD);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_CONTROL);
    visuals.extreme_bg_color = BLACK;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = TEXT;
    visuals.selection.bg_fill = PRESSED;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = CARD;
    widgets.noninteractive.weak_bg_fill = CARD;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, EDGE);
    widgets.inactive.weak_bg_fill = HAIR;
    widgets.inactive.bg_fill = HAIR;
    widgets.inactive.bg_stroke = Stroke::new(1.0, white(70));
    widgets.hovered.weak_bg_fill = EDGE;
    widgets.hovered.bg_fill = EDGE;
    widgets.hovered.bg_stroke = Stroke::new(1.0, white(170));
    widgets.active.weak_bg_fill = PRESSED;
    widgets.active.bg_fill = PRESSED;
    widgets.active.bg_stroke = Stroke::new(1.0, TEXT);
    for widget in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(RADIUS_CONTROL);
        widget.fg_stroke = Stroke::new(1.0, TEXT);
    }
    ctx.set_visuals(visuals);

    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(BUTTON_SIZE, FontFamily::Proportional),
        );
    });
}

/// Loads the window's fonts from Windows. Bahnschrift is for headings and numbers, Segoe UI
/// Variable is for body text, and Microsoft YaHei covers the other scripts. A missing file is
/// skipped, so the window still opens with egui's own font.
fn install_fonts(ctx: &Context) {
    let dir = std::env::var_os("WINDIR")
        .map(|windir| PathBuf::from(windir).join("Fonts"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"));
    let mut fonts = FontDefinitions::default();
    // egui always ships its proportional fonts, so this list is never empty.
    let defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let body = load(&mut fonts, &dir, "SegUIVar.ttf", BODY)
        .or_else(|| load(&mut fonts, &dir, "segoeui.ttf", BODY));
    let heading = load(&mut fonts, &dir, "bahnschrift.ttf", HEADING)
        .or_else(|| load(&mut fonts, &dir, "seguisb.ttf", HEADING));
    let yahei = load(&mut fonts, &dir, "msyh.ttc", "yahei");

    fonts.families.insert(
        FontFamily::Proportional,
        fallback_chain(body, &defaults, yahei.clone()),
    );
    fonts
        .families
        .insert(heading_family(), fallback_chain(heading, &defaults, yahei));
    ctx.set_fonts(fonts);
}

/// The fonts a family tries, in order: its own font when it loaded, then egui's defaults, then the
/// other-scripts font when it loaded. A missing glyph is never blank, and a family always has a font.
fn fallback_chain(
    own: Option<String>,
    defaults: &[String],
    other_scripts: Option<String>,
) -> Vec<String> {
    own.into_iter()
        .chain(defaults.iter().cloned())
        .chain(other_scripts)
        .collect()
}

/// Adds one font file under `name`, and returns the name when it loaded.
fn load(fonts: &mut FontDefinitions, dir: &Path, file: &str, name: &str) -> Option<String> {
    let bytes = std::fs::read(dir.join(file)).ok()?;
    fonts
        .font_data
        .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
    Some(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance of an opaque colour, from 0 (black) to 1 (white).
    fn luminance(rgb: [f32; 3]) -> f32 {
        let linear = |channel: f32| {
            let c = channel / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2])
    }

    /// The colour `text` shows as once it is drawn over `ground`. Colours are premultiplied, so
    /// the alpha is applied to what is already there.
    fn seen_on(text: Color32, ground: Color32) -> [f32; 3] {
        let keep = 1.0 - f32::from(text.a()) / 255.0;
        [
            f32::from(text.r()) + f32::from(ground.r()) * keep,
            f32::from(text.g()) + f32::from(ground.g()) * keep,
            f32::from(text.b()) + f32::from(ground.b()) * keep,
        ]
    }

    fn contrast(text: Color32, ground: Color32) -> f32 {
        let text_light = luminance(seen_on(text, ground));
        let ground_light = luminance([
            f32::from(ground.r()),
            f32::from(ground.g()),
            f32::from(ground.b()),
        ]);
        let (lighter, darker) = (text_light.max(ground_light), text_light.min(ground_light));
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn text_meets_body_text_contrast_on_every_ground() {
        for ground in [BLACK, CARD, SHELL] {
            for text in [TEXT, TEXT_SOFT, TEXT_FAINT, OK, WARN, BAD] {
                let ratio = contrast(text, ground);
                assert!(ratio >= 4.5, "{ratio:.2}:1 for {text:?} on {ground:?}");
            }
        }
    }

    #[test]
    fn ramp_runs_from_grey_to_white() {
        assert_eq!(ramp(0.0), RAMP[0]);
        assert_eq!(ramp(1.0), RAMP[RAMP.len() - 1]);
    }

    #[test]
    fn ramp_clamps_out_of_range_values_and_treats_nan_as_empty() {
        assert_eq!(ramp(-1.0), RAMP[0]);
        assert_eq!(ramp(2.0), RAMP[RAMP.len() - 1]);
        assert_eq!(ramp(f32::NAN), RAMP[0]);
    }

    #[test]
    fn unit_keeps_fractions_between_empty_and_full() {
        assert_eq!(unit(0.0), 0.0);
        assert_eq!(unit(0.25), 0.25);
        assert_eq!(unit(1.0), 1.0);
        assert_eq!(unit(-0.3), 0.0);
        assert_eq!(unit(1.7), 1.0);
        assert_eq!(unit(f32::INFINITY), 1.0);
        assert_eq!(unit(f32::NAN), 0.0);
    }

    #[test]
    fn a_family_keeps_egui_defaults_when_its_own_font_is_missing() {
        let defaults = ["Ubuntu-Light".to_string()];
        assert_eq!(fallback_chain(None, &defaults, None), ["Ubuntu-Light"]);
    }

    #[test]
    fn the_window_font_comes_first_and_the_other_scripts_font_last() {
        let defaults = ["Ubuntu-Light".to_string()];
        let chain = fallback_chain(Some("body".into()), &defaults, Some("yahei".into()));
        assert_eq!(chain, ["body", "Ubuntu-Light", "yahei"]);
    }
}
