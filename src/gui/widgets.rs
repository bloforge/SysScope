//! Small pieces the pages share: stat cards, status pills, field rows, and the line graph.

use super::theme;
use crate::model::Field;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::VecDeque;
use std::fmt::Display;

/// A card with a title, a large value, and a line of detail under it.
pub fn stat_card(ui: &mut Ui, title: &str, value: &str, detail: &str) {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .corner_radius(8.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_min_width(170.0);
            ui.label(RichText::new(title).color(theme::MUTED).small());
            ui.label(RichText::new(value).size(22.0).strong());
            ui.label(RichText::new(detail).color(theme::GREY).small());
        });
}

/// A short coloured label, such as "healthy" or "not available".
pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.linear_multiply(0.18))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).small());
        });
}

/// A label and its value. An unavailable value shows as muted text with the reason. A failed
/// read shows in red, as a problem. Missing data is never drawn as an error.
pub fn field_row<T: Display>(ui: &mut Ui, label: &str, field: &Field<T>, show_unavailable: bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(theme::MUTED));
        match field {
            Field::Available { value } => {
                ui.label(value.to_string());
            }
            Field::Unavailable { reason } => {
                if show_unavailable {
                    ui.label(
                        RichText::new(format!("not available: {reason}"))
                            .color(theme::GREY)
                            .italics(),
                    );
                } else {
                    ui.label(RichText::new("not available").color(theme::GREY));
                }
            }
            Field::Failed { error } => {
                ui.label(RichText::new(format!("could not read: {error}")).color(theme::RED));
            }
        }
    });
}

/// A line graph of the last readings, with the newest value named above it.
pub fn line_graph(ui: &mut Ui, values: &VecDeque<f32>, max: f32, height: f32) {
    let width = ui.available_width().max(200.0);
    let (response, painter) = ui.allocate_painter(Vec2::new(width, height), Sense::hover());
    let rect = response.rect;
    painter.rect_filled(rect, 6.0, theme::MANTLE);

    for step in 1..4 {
        let y = rect.top() + rect.height() * step as f32 / 4.0;
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0, theme::SURFACE),
        );
    }

    if values.len() >= 2 {
        let count = values.len();
        let points: Vec<egui::Pos2> = values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let x = rect.left() + rect.width() * index as f32 / (count - 1) as f32;
                let fraction = (value / max).clamp(0.0, 1.0);
                let y = rect.bottom() - rect.height() * fraction;
                egui::pos2(x, y)
            })
            .collect();
        for pair in points.windows(2) {
            painter.line_segment([pair[0], pair[1]], Stroke::new(2.0, theme::BLUE));
        }
    }
}

/// Bytes as GB or MB, for people reading the window rather than a file.
pub fn format_bytes(bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= GIB {
        format!("{:.1} GB", value / GIB)
    } else {
        format!("{:.0} MB", value / MIB)
    }
}

/// Seconds as days, hours, and minutes.
pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let minutes = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days} d {hours} h")
    } else {
        format!("{hours} h {minutes} min")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_shown_in_gb_or_mb() {
        assert_eq!(format_bytes(8 * 1024 * 1024 * 1024), "8.0 GB");
        assert_eq!(format_bytes(512 * 1024 * 1024), "512 MB");
    }

    #[test]
    fn uptime_shows_days_or_hours() {
        assert_eq!(format_uptime(90_000), "1 d 1 h");
        assert_eq!(format_uptime(3_900), "1 h 5 min");
    }
}
