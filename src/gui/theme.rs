//! Colours and the dark theme. One palette for the whole window, so every page looks the same.

use eframe::egui::{self, Color32, Context};

pub const BASE: Color32 = Color32::from_rgb(30, 30, 46);
pub const MANTLE: Color32 = Color32::from_rgb(24, 24, 37);
pub const SURFACE: Color32 = Color32::from_rgb(49, 50, 68);
pub const TEXT: Color32 = Color32::from_rgb(205, 214, 244);
pub const MUTED: Color32 = Color32::from_rgb(166, 173, 200);
pub const GREY: Color32 = Color32::from_rgb(127, 132, 156);
pub const BLUE: Color32 = Color32::from_rgb(137, 180, 250);
pub const GREEN: Color32 = Color32::from_rgb(166, 227, 161);
pub const AMBER: Color32 = Color32::from_rgb(249, 226, 175);
pub const RED: Color32 = Color32::from_rgb(243, 139, 168);

pub fn apply(ctx: &Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BASE;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = MANTLE;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = BLUE.linear_multiply(0.35);
    ctx.set_visuals(visuals);
}
