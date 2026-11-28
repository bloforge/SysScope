//! Colours and the dark theme. One palette for the whole window, so every page looks the same.

use eframe::egui::{self, Color32, Context, CornerRadius, Stroke, ThemePreference};

pub const BASE: Color32 = Color32::from_rgb(30, 30, 46);
pub const MANTLE: Color32 = Color32::from_rgb(24, 24, 37);
pub const SURFACE: Color32 = Color32::from_rgb(49, 50, 68);
pub const HOVER: Color32 = Color32::from_rgb(42, 43, 60);
pub const RAISED: Color32 = Color32::from_rgb(69, 71, 90);
pub const LIFT: Color32 = Color32::from_rgb(84, 86, 108);
pub const BORDER: Color32 = Color32::from_rgb(62, 64, 84);
pub const TEXT: Color32 = Color32::from_rgb(205, 214, 244);
pub const MUTED: Color32 = Color32::from_rgb(166, 173, 200);
pub const GREY: Color32 = Color32::from_rgb(127, 132, 156);
pub const BLUE: Color32 = Color32::from_rgb(137, 180, 250);
pub const GREEN: Color32 = Color32::from_rgb(166, 227, 161);
pub const AMBER: Color32 = Color32::from_rgb(249, 226, 175);
pub const RED: Color32 = Color32::from_rgb(243, 139, 168);

/// The dark look for every widget: rounded corners, quiet outlines, and even padding.
pub fn apply(ctx: &Context) {
    ctx.set_theme(ThemePreference::Dark);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BASE;
    visuals.window_fill = SURFACE;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.extreme_bg_color = MANTLE;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = BLUE;
    visuals.selection.bg_fill = BLUE.linear_multiply(0.35);

    let widgets = &mut visuals.widgets;
    widgets.inactive.weak_bg_fill = RAISED;
    widgets.inactive.bg_fill = RAISED;
    widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    widgets.hovered.weak_bg_fill = LIFT;
    widgets.hovered.bg_fill = LIFT;
    widgets.hovered.bg_stroke = Stroke::new(1.0, GREY);
    widgets.active.weak_bg_fill = LIFT;
    widgets.active.bg_fill = LIFT;
    widgets.active.bg_stroke = Stroke::new(1.0, BLUE);
    for widget in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(6);
    }
    ctx.set_visuals(visuals);

    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
}
