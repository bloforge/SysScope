//! Pieces the pages share: cards, headings, stat cards, usage bars, status pills, field rows, and
//! the line graph. The pages build their layout from these, so every page keeps the same rhythm.

use super::theme;
use crate::model::Field;
use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::VecDeque;
use std::fmt::Display;

/// A rounded panel. Every block on a page sits in one of these.
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(10.0)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

/// A card with a title line above its contents.
pub fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    card(ui, |ui| {
        ui.label(RichText::new(title).size(15.0).strong());
        ui.add_space(10.0);
        add(ui);
    });
}

/// The page title and the line under it that says what the page is for.
pub fn page_heading(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(24.0).strong());
    ui.label(RichText::new(subtitle).color(theme::MUTED));
    ui.add_space(16.0);
}

/// Two columns, a label and a value, for the fields of one item. Put `field_row` lines inside it.
pub fn field_grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([28.0, 6.0])
        .show(ui, add);
}

/// A small card with one number, an optional bar for a percentage, and a line of detail.
pub fn stat_card(ui: &mut Ui, title: &str, value: &str, detail: &str, fraction: Option<f32>) {
    card(ui, |ui| {
        ui.set_min_height(100.0);
        ui.label(RichText::new(title).color(theme::MUTED).small());
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(22.0).strong());
        if let Some(fraction) = fraction {
            ui.add_space(8.0);
            usage_bar(ui, fraction);
        }
        ui.add_space(6.0);
        ui.label(RichText::new(detail).color(theme::GREY).small());
    });
}

/// A thin bar for how full something is.
pub fn usage_bar(ui: &mut Ui, fraction: f32) {
    let fraction = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, theme::MANTLE);
    let filled = Rect::from_min_size(rect.min, Vec2::new(rect.width() * fraction, rect.height()));
    painter.rect_filled(filled, 4.0, usage_color(fraction));
}

/// Blue while there is room, amber from 80 percent, red from 90.
fn usage_color(fraction: f32) -> Color32 {
    if fraction >= 0.9 {
        theme::RED
    } else if fraction >= 0.8 {
        theme::AMBER
    } else {
        theme::BLUE
    }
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

/// One label and its value, as a line of a `field_grid`. An unavailable value shows its reason
/// when `show_unavailable` is on. A failed read shows in red, as a problem. Missing data is never
/// drawn as an error.
pub fn field_row<T: Display>(ui: &mut Ui, label: &str, field: &Field<T>, show_unavailable: bool) {
    ui.label(RichText::new(label).color(theme::MUTED));
    match field {
        Field::Available { value } => {
            ui.label(value.to_string());
        }
        Field::Unavailable { reason } => {
            let text = if show_unavailable {
                format!("not available: {reason}")
            } else {
                "not available".to_string()
            };
            ui.label(RichText::new(text).color(theme::GREY).italics());
        }
        Field::Failed { error } => {
            ui.label(RichText::new(format!("could not read: {error}")).color(theme::RED));
        }
    }
    ui.end_row();
}

/// What a group shows in place of its values when they are missing or failed. Nothing is drawn
/// when the values are there.
pub fn group_note<T>(ui: &mut Ui, label: &str, field: &Field<T>, show_unavailable: bool) {
    match field {
        Field::Available { .. } => {}
        Field::Unavailable { reason } => {
            let text = if show_unavailable {
                format!("{label}: not available, {reason}")
            } else {
                format!("{label}: not available")
            };
            ui.label(RichText::new(text).color(theme::GREY));
        }
        Field::Failed { error } => {
            ui.label(RichText::new(format!("{label}: could not read, {error}")).color(theme::RED));
        }
    }
}

/// A line graph of the recent readings, from 0 up to `max`.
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
        if let Some(last) = points.last() {
            painter.circle_filled(*last, 3.5, theme::BLUE);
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
