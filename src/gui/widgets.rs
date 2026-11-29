//! The pieces the pages share: cards, headings, gradients, gauges, graphs, buttons, pills, field
//! rows and tables. Every data visual draws from one white-to-grey ramp, and every accent glows white.

use super::theme::{
    self, BAD, BLACK, BUTTON_SIZE, CARD, EDGE, GLOW, HAIR, PRESSED, RADIUS_CARD, RADIUS_CONTROL,
    RAMP, TEXT, TEXT_FAINT, TEXT_SOFT, with_alpha,
};
use crate::model::Field;
use eframe::egui::epaint::RectShape;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Margin, Mesh, Painter, Pos2, Rect,
    RichText, Sense, Shadow, Shape, Stroke, Ui, Vec2,
};
use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::fmt::Display;

/// Text in the heading font: Bahnschrift, for titles and numbers.
pub fn heading_text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, theme::heading_family()))
}

/// A small heading for a group, a stat, or a column. The text is shown as it is written.
pub fn small_label(text: &str) -> RichText {
    RichText::new(text)
        .font(FontId::new(13.0, theme::heading_family()))
        .color(TEXT_SOFT)
}

/// Secondary text: a note under a heading, or the line that explains a control.
pub fn note(text: impl Into<String>) -> RichText {
    RichText::new(text).size(13.0).color(TEXT_SOFT)
}

/// The smallest text: details under a value, and paths.
pub fn caption(text: impl Into<String>) -> RichText {
    RichText::new(text).size(12.0).color(TEXT_FAINT)
}

/// Fills `rect` with colours that run across it (or down it when `vertical`). Each colour is one
/// stop, spaced evenly, so a gradient can use as many colours as it needs.
pub fn gradient(painter: &Painter, rect: Rect, colors: &[Color32], vertical: bool) {
    let stops = colors.len().saturating_sub(1);
    if stops == 0 {
        if let Some(color) = colors.first() {
            painter.rect_filled(rect, 0.0, *color);
        }
        return;
    }
    let mut mesh = Mesh::default();
    for (index, color) in colors.iter().enumerate() {
        let t = index as f32 / stops as f32;
        let (a, b) = if vertical {
            let y = rect.top() + rect.height() * t;
            (Pos2::new(rect.left(), y), Pos2::new(rect.right(), y))
        } else {
            let x = rect.left() + rect.width() * t;
            (Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom()))
        };
        mesh.colored_vertex(a, *color);
        mesh.colored_vertex(b, *color);
    }
    for index in 0..stops {
        let a = (2 * index) as u32;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    painter.add(Shape::mesh(mesh));
}

/// The painter that glows are drawn with. Blur spreads past the shape it softens, so this painter
/// clips to the whole content area rather than to the caller's clip. Otherwise a glow is cut off
/// at the edge of a scroll area or a graph.
fn glow_layer(painter: &Painter) -> Painter {
    painter.ctx().layer_painter(painter.layer_id())
}

/// A real glow around a point. The renderer blurs the disc, so its edge fades out smoothly. The
/// solid point is drawn on top, so it reads as lit.
pub fn glow_dot(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let disc = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    glow_layer(painter).add(RectShape::filled(disc, radius, color).with_blur_width(radius * 4.0));
    painter.circle_filled(center, radius, color);
}

/// A real glow around a rectangle, for the selected nav row's edge and the status light.
pub fn glow_rect(painter: &Painter, rect: Rect, rounding: f32, color: Color32) {
    // Blur spreads a thin shape thin, so the source is a wider rectangle behind the bar. Two passes:
    // a soft halo, and a tighter one that keeps the edge bright.
    let glow = glow_layer(painter);
    let wide = rect.expand(3.0);
    glow.add(RectShape::filled(wide, 0.0, color).with_blur_width(14.0));
    glow.add(RectShape::filled(rect.expand(1.0), 0.0, color).with_blur_width(5.0));
    painter.rect_filled(rect, rounding, color);
}

/// A light, fading wash behind a point. Used once, behind the page, so the black is never flat.
pub fn radial_glow(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    const SEGMENTS: usize = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for index in 0..=SEGMENTS {
        let angle = TAU * index as f32 / SEGMENTS as f32;
        let edge = center + Vec2::new(angle.cos(), angle.sin()) * radius;
        mesh.colored_vertex(edge, with_alpha(color, 0));
    }
    for index in 0..SEGMENTS {
        mesh.add_triangle(0, index as u32 + 1, index as u32 + 2);
    }
    painter.add(Shape::mesh(mesh));
}

/// A rounded panel with a thin highlight along its top edge, so it reads as lifted off the black.
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let response = Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, EDGE))
        .corner_radius(RADIUS_CARD)
        .inner_margin(18.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
        .response;
    let rect = response.rect;
    let sheen = Rect::from_min_size(
        rect.left_top() + Vec2::new(1.0, 1.0),
        Vec2::new(rect.width() - 2.0, 1.0),
    );
    gradient(
        ui.painter(),
        sheen,
        &[Color32::TRANSPARENT, GLOW, Color32::TRANSPARENT],
        false,
    );
}

/// A card with a title line above its contents.
pub fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    card(ui, |ui| {
        ui.label(heading_text(title, 16.0));
        ui.add_space(12.0);
        add(ui);
    });
}

/// The page title, a short white rule under it, and the line that says what the page is for.
pub fn page_heading(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(heading_text(title, 34.0));
    let (rule, _) = ui.allocate_exact_size(Vec2::new(72.0, 3.0), Sense::hover());
    gradient(ui.painter(), rule, &RAMP, false);
    ui.add_space(10.0);
    ui.label(RichText::new(subtitle).size(14.0).color(TEXT_SOFT));
    ui.add_space(22.0);
}

/// Two columns, a label and a value, for the fields of one item. Put `field_row` lines inside it.
/// The label column has the same width in every grid, so values line up down the page.
pub fn field_grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(label_column_width(ui.available_width()))
        .spacing([24.0, 9.0])
        .show(ui, add);
}

/// The width of a field grid's label column: 176 px when the card has room for it, and 40% of the
/// card when it does not, so a narrow card never overflows.
fn label_column_width(available: f32) -> f32 {
    (available * 0.4).min(176.0)
}

/// One label and its value, as a line of a `field_grid`. An unavailable value shows its reason
/// when `show_unavailable` is on. A failed read shows in red, as a problem. Missing data is never
/// drawn as an error.
pub fn field_row<T: Display>(ui: &mut Ui, label: &str, field: &Field<T>, show_unavailable: bool) {
    ui.label(RichText::new(label).color(TEXT_SOFT));
    match field {
        Field::Available { value } => {
            ui.label(RichText::new(value.to_string()).color(TEXT));
        }
        Field::Unavailable { reason } => {
            let text = if show_unavailable {
                format!("not available: {reason}")
            } else {
                "not available".to_string()
            };
            ui.label(RichText::new(text).color(TEXT_FAINT).italics());
        }
        Field::Failed { error } => {
            ui.label(RichText::new(format!("could not read: {error}")).color(BAD));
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
            ui.label(RichText::new(text).color(TEXT_FAINT));
        }
        Field::Failed { error } => {
            ui.label(RichText::new(format!("{label}: could not read, {error}")).color(BAD));
        }
    }
}

/// A bar that fills with the grey-to-white ramp up to `fraction`, and a glowing tip where it ends.
pub fn usage_bar(ui: &mut Ui, fraction: f32) {
    let fraction = theme::unit(fraction);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 1.0, HAIR);
    let filled = Rect::from_min_size(rect.min, Vec2::new(rect.width() * fraction, rect.height()));
    if fraction > 0.0 {
        let stops: Vec<Color32> = (0..=8)
            .map(|step| theme::ramp(fraction * step as f32 / 8.0))
            .collect();
        gradient(painter, filled, &stops, false);
        glow_dot(
            painter,
            Pos2::new(filled.right(), rect.center().y),
            2.2,
            TEXT,
        );
    }
}

/// A ring that sweeps the ramp up to `fraction`, with the number in its middle.
pub fn gauge(ui: &mut Ui, fraction: f32, diameter: f32, centre_text: &str) {
    let fraction = theme::unit(fraction);
    // A gauge shrinks to fit a narrow tile instead of running past its edge.
    let diameter = diameter.min(ui.available_width());
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    let painter = ui.painter();
    let centre = rect.center();
    let outer = diameter * 0.5 - 6.0;
    let inner = outer - (diameter * 0.075).max(7.0);
    let start = 135f32.to_radians();
    let sweep = 270f32.to_radians();

    arc(painter, centre, outer, inner, start, sweep, 90, |_| HAIR);
    if fraction > 0.0 {
        let span = sweep * fraction;
        let segments = ((90.0 * fraction).ceil() as usize).max(2);
        arc(
            painter,
            centre,
            outer,
            inner,
            start,
            span,
            segments,
            theme::ramp,
        );
        let tip_angle = start + span;
        let tip = centre + Vec2::new(tip_angle.cos(), tip_angle.sin()) * (outer + inner) * 0.5;
        glow_dot(painter, tip, (outer - inner) * 0.32, TEXT);
    }
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        centre_text,
        FontId::new(diameter * 0.22, theme::heading_family()),
        TEXT,
    );
}

/// A thick arc drawn as a strip of quads. `colour_at` gives the colour for each step, from 0 at the
/// start of the arc to 1 at its end.
#[allow(clippy::too_many_arguments)]
fn arc(
    painter: &Painter,
    centre: Pos2,
    outer: f32,
    inner: f32,
    start: f32,
    sweep: f32,
    segments: usize,
    colour_at: impl Fn(f32) -> Color32,
) {
    let mut mesh = Mesh::default();
    for index in 0..=segments {
        let t = index as f32 / segments as f32;
        let angle = start + sweep * t;
        let dir = Vec2::new(angle.cos(), angle.sin());
        let colour = colour_at(t);
        mesh.colored_vertex(centre + dir * outer, colour);
        mesh.colored_vertex(centre + dir * inner, colour);
    }
    for index in 0..segments {
        let a = (2 * index) as u32;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    painter.add(Shape::mesh(mesh));
}

/// How far a reading sits up a graph, from 0 at the bottom to 1 at `max`. A reading the graph
/// cannot place, such as NaN or a `max` that is not above zero, sits at the bottom.
fn reading_fraction(value: f32, max: f32) -> f32 {
    if max > 0.0 {
        theme::unit(value / max)
    } else {
        0.0
    }
}

/// Opacity of the fill under a line graph.
const AREA_ALPHA: u8 = 90;

/// A line graph of the recent readings, from 0 up to `max`. The line takes its colour from the
/// ramp at each reading, and the area under it fades to nothing.
pub fn line_graph(ui: &mut Ui, values: &VecDeque<f32>, max: f32, height: f32) {
    let width = ui.available_width();
    let (response, painter) = ui.allocate_painter(Vec2::new(width, height), Sense::hover());
    let rect = response.rect;
    painter.rect_filled(rect, f32::from(RADIUS_CONTROL), BLACK);

    for step in 1..4 {
        let y = rect.top() + rect.height() * step as f32 / 4.0;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, HAIR),
        );
    }

    if values.len() < 2 {
        return;
    }
    let count = values.len();
    let points: Vec<(Pos2, Color32)> = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let x = rect.left() + rect.width() * index as f32 / (count - 1) as f32;
            let fraction = reading_fraction(*value, max);
            let y = rect.bottom() - rect.height() * fraction;
            (Pos2::new(x, y), theme::ramp(fraction))
        })
        .collect();

    let mut area = Mesh::default();
    for pair in points.windows(2) {
        let (a, colour_a) = pair[0];
        let (b, colour_b) = pair[1];
        let base = area.vertices.len() as u32;
        area.colored_vertex(a, with_alpha(colour_a, AREA_ALPHA));
        area.colored_vertex(b, with_alpha(colour_b, AREA_ALPHA));
        area.colored_vertex(Pos2::new(b.x, rect.bottom()), with_alpha(colour_b, 0));
        area.colored_vertex(Pos2::new(a.x, rect.bottom()), with_alpha(colour_a, 0));
        area.add_triangle(base, base + 1, base + 2);
        area.add_triangle(base, base + 2, base + 3);
    }
    painter.add(Shape::mesh(area));

    for pair in points.windows(2) {
        let (a, _) = pair[0];
        let (b, colour_b) = pair[1];
        painter.line_segment([a, b], Stroke::new(2.0, colour_b));
    }
    if let Some((last, _)) = points.last() {
        glow_dot(&painter, *last, 2.8, TEXT);
    }
}

/// How strongly a pill fills and outlines itself, as alpha over its colour.
const PILL_FILL: u8 = 26;
const PILL_EDGE: u8 = 120;

/// A small outlined tag. Its colour is the status it names.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(with_alpha(color, PILL_FILL))
        .stroke(Stroke::new(1.0, with_alpha(color, PILL_EDGE)))
        .corner_radius(RADIUS_CONTROL)
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.5).color(color));
        });
}

/// The main action of a page: solid white with a white glow, so it is the first thing the eye
/// finds. It goes grey when it is hovered, and darker still when it is pressed or has keyboard
/// focus. Returns true when it is clicked.
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    let label = heading_text(text, BUTTON_SIZE).color(BLACK);
    // The glow sits behind the button, so its place is reserved now and filled in once the
    // button's rect is known.
    let glow = ui.painter().add(Shape::Noop);
    let response = ui
        .scope(|ui| {
            // Disabled and resting buttons are white, so the fill is set on every look the button
            // can be drawn with.
            let widgets = &mut ui.visuals_mut().widgets;
            for (look, fill) in [
                (&mut widgets.noninteractive, TEXT),
                (&mut widgets.inactive, TEXT),
                (&mut widgets.hovered, RAMP[1]),
                (&mut widgets.active, RAMP[0]),
            ] {
                look.weak_bg_fill = fill;
                look.bg_fill = fill;
            }
            ui.add_enabled(enabled, egui::Button::new(label).stroke(Stroke::NONE))
        })
        .inner;
    let shadow = Shadow {
        offset: [0, 0],
        blur: 24,
        spread: 0,
        color: if enabled { GLOW } else { EDGE },
    };
    ui.ctx()
        .layer_painter(ui.layer_id())
        .set(glow, shadow.as_shape(response.rect, RADIUS_CONTROL));
    response.clicked()
}

/// A quiet control: black with a white edge. Its label is the button text style, the same size as
/// the primary button's. Returns true when it is clicked.
pub fn secondary_button(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, egui::Button::new(text)).clicked()
}

/// Splits `total` width into columns by their shares, so every row of a table lines up.
pub fn column_widths(total: f32, shares: &[f32]) -> Vec<f32> {
    shares.iter().map(|share| total * share).collect()
}

/// One row of a table, across the full width of its card. `widths` come from `column_widths`.
/// A shaded row gets a faint band, so a line is easy to follow across the card.
pub fn table_row(ui: &mut Ui, widths: &[f32], shaded: bool, cells: impl FnOnce(&mut Ui, &[f32])) {
    let band = ui.painter().add(Shape::Noop);
    let row = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            cells(ui, widths);
        })
        .response
        .rect;
    if shaded {
        ui.painter()
            .set(band, Shape::rect_filled(row, 2.0, theme::BAND));
    }
}

/// The room either side of a table cell's text.
const CELL_PAD: i8 = 12;

/// One cell of a table row, `width` wide, with room around its text.
pub fn cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::LEFT), |ui| {
        Frame::new()
            .inner_margin(Margin::symmetric(CELL_PAD, 9))
            .show(ui, |ui| {
                ui.set_width((width - 2.0 * f32::from(CELL_PAD)).max(0.0));
                add(ui);
            });
    });
}

/// The column names above a table, with a hairline under them.
pub fn table_header(ui: &mut Ui, widths: &[f32], labels: &[&str]) {
    table_row(ui, widths, false, |ui, widths| {
        for (width, label) in widths.iter().zip(labels) {
            cell(ui, *width, |ui| {
                ui.label(small_label(label));
            });
        }
    });
    let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, HAIR);
}

/// One of the five feedback stars. A lit star is filled white and glows. An unlit one is an outline
/// and takes the same hover and focus looks as the buttons. Returns the response, so the caller can
/// tell when it was clicked.
pub fn star_button(ui: &mut Ui, lit: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
    let painter = ui.painter();
    let centre = rect.center();
    let points: Vec<Pos2> = (0..10)
        .map(|index| {
            let angle = -TAU / 4.0 + TAU * index as f32 / 10.0;
            let radius = if index % 2 == 0 { 19.0 } else { 8.5 };
            centre + Vec2::new(angle.cos(), angle.sin()) * radius
        })
        .collect();
    let focused = response.has_focus();
    if lit {
        let halo = Rect::from_center_size(centre, Vec2::splat(24.0));
        glow_layer(painter).add(RectShape::filled(halo, 12.0, TEXT).with_blur_width(22.0));
        fill_star(painter, centre, &points, TEXT);
    } else {
        let fill = if focused || response.is_pointer_button_down_on() {
            PRESSED
        } else if response.hovered() {
            EDGE
        } else {
            HAIR
        };
        fill_star(painter, centre, &points, fill);
        painter.add(Shape::closed_line(points, Stroke::new(1.2, GLOW)));
    }
    if focused {
        painter.circle_stroke(centre, 23.0, Stroke::new(1.0, TEXT));
    }
    response
}

/// Fills a star-shaped outline. A star seen from its centre is safe to fan into triangles.
fn fill_star(painter: &Painter, centre: Pos2, points: &[Pos2], color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, color);
    for point in points {
        mesh.colored_vertex(*point, color);
    }
    let count = points.len() as u32;
    for index in 0..count {
        mesh.add_triangle(0, index + 1, (index + 1) % count + 1);
    }
    painter.add(Shape::mesh(mesh));
}

/// Bytes as GB or MB, for people reading the window rather than a file. A value that would round
/// to 1024 MB is shown in GB instead.
pub fn format_bytes(bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    let mib = bytes as f64 / MIB;
    if mib.round() >= 1024.0 {
        format!("{:.1} GB", bytes as f64 / GIB)
    } else {
        format!("{mib:.0} MB")
    }
}

/// Seconds as days and hours, hours and minutes, or minutes alone. Once there are days, the minutes
/// are left out.
pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let minutes = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days} d {hours} h")
    } else if hours > 0 {
        format!("{hours} h {minutes} min")
    } else {
        format!("{minutes} min")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, FontDefinitions, FontFamily, RawInput};

    const MIB: u64 = 1024 * 1024;
    const GIB: u64 = 1024 * MIB;

    #[test]
    fn bytes_are_shown_in_gb_or_mb() {
        assert_eq!(format_bytes(8 * GIB), "8.0 GB");
        assert_eq!(format_bytes(512 * MIB), "512 MB");
    }

    #[test]
    fn zero_bytes_are_zero_mb() {
        assert_eq!(format_bytes(0), "0 MB");
    }

    #[test]
    fn a_value_that_would_round_to_1024_mb_is_shown_in_gb() {
        assert_eq!(format_bytes(GIB - 1), "1.0 GB");
        assert_eq!(format_bytes(1023 * MIB), "1023 MB");
    }

    #[test]
    fn very_large_byte_counts_stay_in_gb_without_overflow() {
        assert_eq!(format_bytes(u64::MAX), "17179869184.0 GB");
    }

    #[test]
    fn uptime_shows_days_or_hours() {
        assert_eq!(format_uptime(90_000), "1 d 1 h");
        assert_eq!(format_uptime(3_900), "1 h 5 min");
    }

    #[test]
    fn uptime_under_an_hour_shows_minutes_only() {
        assert_eq!(format_uptime(0), "0 min");
        assert_eq!(format_uptime(1), "0 min");
        assert_eq!(format_uptime(60), "1 min");
        assert_eq!(format_uptime(3_599), "59 min");
    }

    #[test]
    fn uptime_of_several_days_drops_the_minutes() {
        assert_eq!(format_uptime(3 * 86_400 + 5 * 3_600 + 42 * 60), "3 d 5 h");
    }

    #[test]
    fn uptime_at_the_largest_value_does_not_overflow() {
        assert_eq!(format_uptime(u64::MAX), "213503982334601 d 7 h");
    }

    #[test]
    fn the_label_column_is_capped_and_shrinks_in_a_narrow_card() {
        assert_eq!(label_column_width(1000.0), 176.0);
        assert_eq!(label_column_width(300.0), 120.0);
        assert_eq!(label_column_width(0.0), 0.0);
    }

    #[test]
    fn columns_split_the_width_by_share() {
        assert_eq!(
            column_widths(200.0, &[0.5, 0.25, 0.25]),
            vec![100.0, 50.0, 50.0]
        );
    }

    #[test]
    fn a_reading_sits_up_the_graph_by_its_share_of_the_maximum() {
        assert_eq!(reading_fraction(50.0, 100.0), 0.5);
        assert_eq!(reading_fraction(250.0, 100.0), 1.0);
        assert_eq!(reading_fraction(-5.0, 100.0), 0.0);
        assert_eq!(reading_fraction(f32::NAN, 100.0), 0.0);
    }

    #[test]
    fn a_graph_with_no_usable_maximum_draws_its_readings_at_the_bottom() {
        assert_eq!(reading_fraction(50.0, 0.0), 0.0);
        assert_eq!(reading_fraction(50.0, -1.0), 0.0);
        assert_eq!(reading_fraction(50.0, f32::NAN), 0.0);
    }

    /// A context with the heading font bound to egui's own font, so the test needs no Windows fonts.
    fn test_context() -> Context {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        let defaults = fonts.families[&FontFamily::Proportional].clone();
        fonts.families.insert(theme::heading_family(), defaults);
        ctx.set_fonts(fonts);
        ctx
    }

    #[test]
    fn gauges_bars_graphs_and_buttons_draw_at_the_edges_of_their_ranges() {
        let ctx = test_context();
        let empty = VecDeque::new();
        let bad_readings = VecDeque::from([f32::NAN, -5.0, 0.0, 200.0]);
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            for fraction in [0.0, 1.0, f32::NAN, -0.5, 2.0] {
                gauge(ui, fraction, 132.0, "0%");
                usage_bar(ui, fraction);
            }
            line_graph(ui, &empty, 100.0, 150.0);
            line_graph(ui, &bad_readings, 100.0, 150.0);
            line_graph(ui, &bad_readings, 0.0, 150.0);
            primary_button(ui, "boost cpu", true);
            primary_button(ui, "boost cpu", false);
            secondary_button(ui, "undo", true);
            star_button(ui, false);
            star_button(ui, true);
        });
        // The textures are not uploaded anywhere in a test, so they are dropped here on purpose.
        output.textures_delta.clear();
    }
}
