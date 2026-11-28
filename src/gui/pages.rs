//! The pages. Each one draws what `SysScopeApp` holds. Loading and empty states are explicit, so
//! a page never looks broken while it waits for a result.

use super::app::SysScopeApp;
use super::theme;
use super::widgets::{self, field_row, format_bytes, format_uptime, line_graph, pill, stat_card};
use crate::diagnostics::Severity;
use crate::model::{Field, StartupLocation};
use crate::reports::Format;
use eframe::egui::{self, RichText, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Hardware,
    Storage,
    Startup,
    Drivers,
    Diagnostics,
    Reports,
    Settings,
}

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Dashboard,
        Page::Hardware,
        Page::Storage,
        Page::Startup,
        Page::Drivers,
        Page::Diagnostics,
        Page::Reports,
        Page::Settings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Hardware => "Hardware",
            Page::Storage => "Storage",
            Page::Startup => "Startup",
            Page::Drivers => "Drivers",
            Page::Diagnostics => "Diagnostics",
            Page::Reports => "Reports",
            Page::Settings => "Settings",
        }
    }
}

pub fn show(app: &mut SysScopeApp, ui: &mut Ui) {
    // Keep every page inside the visible width, so cards and graphs never run off the window.
    let visible = ui.clip_rect().width().min(ui.available_width());
    ui.set_max_width((visible - 24.0).max(200.0));
    match app.page {
        Page::Dashboard => dashboard(app, ui),
        Page::Hardware => hardware(app, ui),
        Page::Storage => storage(app, ui),
        Page::Startup => startup(app, ui),
        Page::Drivers => drivers(app, ui),
        Page::Diagnostics => diagnostics(app, ui),
        Page::Reports => reports(app, ui),
        Page::Settings => settings(app, ui),
    }
}

fn heading(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(title).size(22.0).strong());
    ui.label(RichText::new(subtitle).color(theme::GREY));
    ui.add_space(12.0);
}

fn dashboard(app: &SysScopeApp, ui: &mut Ui) {
    heading(
        ui,
        "Dashboard",
        "Live numbers from this system. Nothing is changed.",
    );
    let state = &app.state;

    let cpu = match &state.live {
        Some(live) => match &live.cpu_percent {
            Field::Available { value } => format!("{value:.0}%"),
            Field::Unavailable { reason } => reason.clone(),
            Field::Failed { error } => format!("could not read: {error}"),
        },
        None => "reading...".to_string(),
    };
    let memory = match &state.live {
        Some(live) => format!(
            "{} of {}",
            format_bytes(live.memory.used_bytes),
            format_bytes(live.memory.total_bytes)
        ),
        None => "reading...".to_string(),
    };
    let uptime = state
        .live
        .as_ref()
        .map(|live| format_uptime(live.uptime_secs))
        .unwrap_or_else(|| "reading...".to_string());

    egui::Grid::new("dashboard_cards")
        .spacing([12.0, 12.0])
        .show(ui, |ui| {
            stat_card(ui, "CPU", &cpu, "whole-system use");
            stat_card(
                ui,
                "Memory in use",
                &memory,
                "cached memory counts as in use",
            );
            ui.end_row();
            stat_card(ui, "Uptime", &uptime, "time since the last start");
            stat_card(
                ui,
                "Operating system",
                &state.os.name,
                &format!("version {}", state.os.version),
            );
            ui.end_row();
        });

    ui.add_space(16.0);
    ui.label(RichText::new("CPU use").strong());
    line_graph(ui, &state.cpu_history, 100.0, 120.0);
    ui.add_space(8.0);
    ui.label(RichText::new("Memory in use").strong());
    line_graph(ui, &state.memory_history, 100.0, 120.0);
    if state.cpu_history.is_empty() {
        ui.label(
            RichText::new("the graphs fill in after the first few readings.").color(theme::GREY),
        );
    }

    ui.add_space(16.0);
    ui.label(RichText::new("Drives").strong());
    match &state.volumes {
        Field::Available { value } => {
            for volume in value {
                let used = volume.total_bytes.saturating_sub(volume.available_bytes);
                let fraction = if volume.total_bytes == 0 {
                    0.0
                } else {
                    used as f32 / volume.total_bytes as f32
                };
                ui.horizontal(|ui| {
                    ui.label(volume.mount.to_string());
                    ui.add(egui::ProgressBar::new(fraction).desired_width(260.0));
                    ui.label(
                        RichText::new(format!(
                            "{} free of {}",
                            format_bytes(volume.available_bytes),
                            format_bytes(volume.total_bytes)
                        ))
                        .color(theme::MUTED),
                    );
                });
            }
        }
        Field::Unavailable { reason } => {
            ui.label(RichText::new(format!("not available: {reason}")).color(theme::GREY));
        }
        Field::Failed { error } => {
            ui.label(RichText::new(format!("could not read drives: {error}")).color(theme::RED));
        }
    }
}

fn loading(ui: &mut Ui, what: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(RichText::new(format!("reading {what}...")).color(theme::GREY));
    });
}

fn reload_button(app: &mut SysScopeApp, ui: &mut Ui, page: Page) {
    let busy = app.is_busy(page);
    if ui
        .add_enabled(!busy, egui::Button::new("refresh"))
        .clicked()
    {
        app.reload(page);
    }
}

fn hardware(app: &mut SysScopeApp, ui: &mut Ui) {
    heading(
        ui,
        "Hardware",
        "What this computer is made of, as Windows reports it.",
    );
    reload_button(app, ui, super::pages::Page::Hardware);
    let show_unavailable = app.settings.show_unavailable;
    let Some(hardware) = app.state.hardware.clone() else {
        loading(ui, "hardware");
        return;
    };

    ui.label(RichText::new("Processor").strong());
    match &hardware.cpu {
        Field::Available { value } => {
            field_row(ui, "name", &value.name, show_unavailable);
            field_row(
                ui,
                "physical cores",
                &value.physical_cores,
                show_unavailable,
            );
            field_row(
                ui,
                "logical processors",
                &value.logical_cores,
                show_unavailable,
            );
        }
        other => field_row(ui, "processor", &other.as_text(), show_unavailable),
    }
    ui.add_space(10.0);

    ui.label(RichText::new("Motherboard").strong());
    match &hardware.motherboard {
        Field::Available { value } => {
            field_row(ui, "manufacturer", &value.manufacturer, show_unavailable);
            field_row(ui, "model", &value.product, show_unavailable);
            field_row(ui, "version", &value.version, show_unavailable);
        }
        other => field_row(ui, "motherboard", &other.as_text(), show_unavailable),
    }
    ui.add_space(10.0);

    ui.label(RichText::new("Memory modules").strong());
    match &hardware.memory_modules {
        Field::Available { value } => {
            for module in value {
                ui.label(RichText::new(slot_text(&module.slot)).color(theme::MUTED));
                field_row(
                    ui,
                    "capacity",
                    &module.capacity_bytes.map_text(format_bytes),
                    show_unavailable,
                );
                field_row(ui, "manufacturer", &module.manufacturer, show_unavailable);
                field_row(ui, "part number", &module.part_number, show_unavailable);
                field_row(ui, "speed (MHz)", &module.speed_mhz, show_unavailable);
            }
        }
        other => field_row(ui, "memory", &other.as_text(), show_unavailable),
    }
    ui.add_space(10.0);

    ui.label(RichText::new("Graphics").strong());
    match &hardware.gpus {
        Field::Available { value } => {
            for gpu in value {
                field_row(ui, "name", &gpu.name, show_unavailable);
                field_row(ui, "driver version", &gpu.driver_version, show_unavailable);
            }
        }
        other => field_row(ui, "graphics", &other.as_text(), show_unavailable),
    }
    ui.add_space(10.0);

    ui.label(RichText::new("Drives").strong());
    match &hardware.drives {
        Field::Available { value } => {
            for drive in value {
                field_row(ui, "model", &drive.model, show_unavailable);
                field_row(ui, "interface", &drive.interface, show_unavailable);
                field_row(
                    ui,
                    "size",
                    &drive.size_bytes.map_text(format_bytes),
                    show_unavailable,
                );
                field_row(ui, "media", &drive.media_type, show_unavailable);
                ui.add_space(4.0);
            }
        }
        other => field_row(ui, "drives", &other.as_text(), show_unavailable),
    }
}

fn slot_text(slot: &Field<String>) -> String {
    match slot {
        Field::Available { value } => value.clone(),
        _ => "memory slot".to_string(),
    }
}

fn storage(app: &mut SysScopeApp, ui: &mut Ui) {
    heading(
        ui,
        "Storage",
        "Space, file systems, and what each drive reports about its own health.",
    );
    reload_button(app, ui, Page::Storage);
    let show_unavailable = app.settings.show_unavailable;

    ui.label(RichText::new("Volumes").strong());
    match &app.state.volumes {
        Field::Available { value } => {
            for volume in value {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(volume.mount.clone()).strong());
                    let filesystem = match &volume.filesystem {
                        Field::Available { value } => value.clone(),
                        Field::Unavailable { reason } => {
                            format!("file system not available ({reason})")
                        }
                        Field::Failed { error } => format!("could not read: {error}"),
                    };
                    ui.label(RichText::new(filesystem).color(theme::MUTED));
                    if volume.removable {
                        pill(ui, "removable", theme::BLUE);
                    }
                });
                let used = volume.total_bytes.saturating_sub(volume.available_bytes);
                let fraction = if volume.total_bytes == 0 {
                    0.0
                } else {
                    used as f32 / volume.total_bytes as f32
                };
                ui.add(
                    egui::ProgressBar::new(fraction)
                        .desired_width(420.0)
                        .text(format!(
                            "{} free of {}",
                            format_bytes(volume.available_bytes),
                            format_bytes(volume.total_bytes)
                        )),
                );
                ui.add_space(6.0);
            }
        }
        other => field_row(ui, "volumes", &other.as_text(), show_unavailable),
    }

    ui.add_space(16.0);
    ui.label(RichText::new("Drive health").strong());
    ui.label(
        RichText::new("Windows and the drive report these. A missing value means the drive or Windows didn't provide it.")
            .color(theme::GREY)
            .small(),
    );
    match &app.state.drive_health {
        None => loading(ui, "drive health"),
        Some(Field::Available { value }) => {
            for drive in value {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(drive.model.clone()).strong());
                    match &drive.predicts_failure {
                        Field::Available { value: true } => {
                            pill(ui, "drive predicts a failure", theme::RED)
                        }
                        Field::Available { value: false } => {
                            pill(ui, "no failure predicted", theme::GREEN)
                        }
                        Field::Unavailable { .. } => {
                            pill(ui, "failure prediction not available", theme::GREY)
                        }
                        Field::Failed { .. } => pill(ui, "could not read prediction", theme::RED),
                    }
                    match &drive.health_status {
                        Field::Available { value } => pill(ui, value, theme::GREEN),
                        Field::Unavailable { .. } => pill(ui, "health not available", theme::GREY),
                        Field::Failed { .. } => pill(ui, "could not read health", theme::RED),
                    }
                });
            }
        }
        Some(Field::Unavailable { reason }) => {
            ui.label(RichText::new(format!("not available: {reason}")).color(theme::GREY));
        }
        Some(Field::Failed { error }) => {
            ui.label(
                RichText::new(format!("could not read drive health: {error}")).color(theme::RED),
            );
        }
    }
}

fn startup(app: &mut SysScopeApp, ui: &mut Ui) {
    heading(
        ui,
        "Startup",
        "Programs that start with Windows. Read only: nothing is turned off here.",
    );
    reload_button(app, ui, Page::Startup);
    match &app.state.startup {
        None => loading(ui, "startup entries"),
        Some(Field::Unavailable { reason }) => {
            ui.label(RichText::new(format!("not available: {reason}")).color(theme::GREY));
        }
        Some(Field::Failed { error }) => {
            ui.label(
                RichText::new(format!("could not read startup entries: {error}")).color(theme::RED),
            );
        }
        Some(Field::Available { value }) if value.is_empty() => {
            ui.label(RichText::new("no startup entries were found.").color(theme::GREY));
        }
        Some(Field::Available { value }) => {
            egui::Grid::new("startup_grid")
                .striped(true)
                .num_columns(4)
                .show(ui, |ui| {
                    ui.label(RichText::new("name").strong());
                    ui.label(RichText::new("where").strong());
                    ui.label(RichText::new("publisher").strong());
                    ui.label(RichText::new("command").strong());
                    ui.end_row();
                    for entry in value {
                        ui.label(entry.name.clone());
                        ui.label(location_text(entry.location));
                        match &entry.publisher {
                            Field::Available { value } => ui.label(value.clone()),
                            Field::Unavailable { reason } => {
                                ui.label(RichText::new(reason.clone()).color(theme::GREY).small())
                            }
                            Field::Failed { error } => {
                                ui.label(RichText::new(error.clone()).color(theme::RED).small())
                            }
                        };
                        ui.label(
                            RichText::new(entry.command.clone())
                                .color(theme::MUTED)
                                .small(),
                        );
                        ui.end_row();
                    }
                });
        }
    }
}

fn location_text(location: StartupLocation) -> &'static str {
    match location {
        StartupLocation::RegistryCurrentUser => "registry, this user",
        StartupLocation::RegistryLocalMachine => "registry, all users",
        StartupLocation::StartupFolderCurrentUser => "startup folder, this user",
        StartupLocation::StartupFolderAllUsers => "startup folder, all users",
    }
}

fn drivers(app: &mut SysScopeApp, ui: &mut Ui) {
    heading(
        ui,
        "Drivers",
        "Drivers installed on this system, with the device each one serves.",
    );
    reload_button(app, ui, Page::Drivers);
    match &app.state.drivers {
        None => loading(ui, "drivers"),
        Some(Field::Unavailable { reason }) => {
            ui.label(RichText::new(format!("not available: {reason}")).color(theme::GREY));
        }
        Some(Field::Failed { error }) => {
            ui.label(RichText::new(format!("could not read drivers: {error}")).color(theme::RED));
        }
        Some(Field::Available { value }) => {
            ui.label(RichText::new(format!("{} drivers", value.len())).color(theme::GREY));
            egui::ScrollArea::vertical()
                .max_height(480.0)
                .show(ui, |ui| {
                    egui::Grid::new("driver_grid")
                        .striped(true)
                        .num_columns(5)
                        .show(ui, |ui| {
                            ui.label(RichText::new("device").strong());
                            ui.label(RichText::new("provider").strong());
                            ui.label(RichText::new("version").strong());
                            ui.label(RichText::new("date").strong());
                            ui.label(RichText::new("class").strong());
                            ui.end_row();
                            for driver in value {
                                ui.label(
                                    driver
                                        .device_name
                                        .clone()
                                        .unwrap_or_else(|| "no device name".to_string()),
                                );
                                ui.label(text_of(&driver.provider));
                                ui.label(text_of(&driver.version));
                                ui.label(text_of(&driver.date));
                                ui.label(driver.device_class.clone().unwrap_or_default());
                                ui.end_row();
                            }
                        });
                });
        }
    }
}

fn text_of(field: &Field<String>) -> String {
    match field {
        Field::Available { value } => value.clone(),
        Field::Unavailable { .. } => "not reported".to_string(),
        Field::Failed { .. } => "could not read".to_string(),
    }
}

fn diagnostics(app: &mut SysScopeApp, ui: &mut Ui) {
    heading(
        ui,
        "Diagnostics",
        "Checks run on what was read. Findings describe what was measured, not a cause.",
    );
    let busy = app.is_busy(Page::Diagnostics);
    if ui
        .add_enabled(!busy, egui::Button::new("run diagnostics"))
        .clicked()
    {
        app.start_diagnosis();
    }
    if busy {
        loading(ui, "the whole system, this takes a little while");
    }
    if let Some((area, error)) = &app.state.last_error {
        ui.label(RichText::new(format!("{area}: {error}")).color(theme::RED));
    }
    ui.add_space(8.0);
    match &app.state.findings {
        None => {
            ui.label(
                RichText::new("press run diagnostics to check the system.").color(theme::GREY),
            );
        }
        Some(findings) if findings.is_empty() => {
            ui.label(
                RichText::new("no issues were found in the data that was read.")
                    .color(theme::GREEN),
            );
        }
        Some(findings) => {
            let problems = findings
                .iter()
                .any(|finding| finding.severity != Severity::Info);
            if !problems {
                ui.label(RichText::new("no warnings or notices in the data that was read. the lines below are gaps, not problems.").color(theme::GREEN));
                ui.add_space(6.0);
            }
            for finding in findings {
                ui.horizontal(|ui| {
                    let (text, color) = match finding.severity {
                        Severity::Warning => ("warning", theme::RED),
                        Severity::Notice => ("notice", theme::AMBER),
                        Severity::Info => ("info", theme::GREY),
                    };
                    pill(ui, text, color);
                    ui.label(
                        RichText::new(finding.area.clone())
                            .color(theme::MUTED)
                            .small(),
                    );
                    ui.label(finding.message.clone());
                });
            }
        }
    }
}

fn reports(app: &mut SysScopeApp, ui: &mut Ui) {
    heading(
        ui,
        "Reports",
        "Save everything SysScope can read to a file. Nothing is sent anywhere.",
    );
    let busy = app.is_busy(Page::Reports);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!busy, egui::Button::new("save JSON report"))
            .clicked()
        {
            app.start_report(Format::Json);
        }
        if ui
            .add_enabled(!busy, egui::Button::new("save HTML report"))
            .clicked()
        {
            app.start_report(Format::Html);
        }
    });
    if busy {
        loading(ui, "the whole system to write the report");
    }
    ui.add_space(8.0);
    match &app.state.report_message {
        None => {
            ui.label(RichText::new("reports are saved in Documents\\SysScope.").color(theme::GREY));
        }
        Some(Ok(path)) => {
            ui.label(RichText::new(format!("saved {}", path.display())).color(theme::GREEN));
        }
        Some(Err(error)) => {
            ui.label(
                RichText::new(format!("could not save the report: {error}")).color(theme::RED),
            );
        }
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new("Reports leave out serial numbers and host names. Your user folder path is written as %USERPROFILE%.")
            .color(theme::GREY)
            .small(),
    );
}

fn settings(app: &mut SysScopeApp, ui: &mut Ui) {
    heading(
        ui,
        "Settings",
        "Stored in your app data folder. Nothing is sent anywhere.",
    );
    ui.add(
        egui::Slider::new(&mut app.draft.refresh_secs, 1..=10)
            .text("seconds between live readings"),
    );
    ui.add(
        egui::Slider::new(&mut app.draft.history_len, 30..=600)
            .text("readings kept for the graphs"),
    );
    ui.checkbox(
        &mut app.draft.show_unavailable,
        "show the reason when a value is not available",
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button("save").clicked() {
            app.save_settings();
        }
        if let Some(message) = &app.settings_message {
            ui.label(RichText::new(message).color(theme::MUTED));
        }
    });
}

trait AsText {
    fn as_text(&self) -> Field<String>;
}

impl<T> AsText for Field<T> {
    fn as_text(&self) -> Field<String> {
        match self {
            Field::Available { .. } => Field::unavailable("not shown"),
            Field::Unavailable { reason } => Field::unavailable(reason.clone()),
            Field::Failed { error } => Field::failed(error.clone()),
        }
    }
}

trait MapText<T> {
    fn map_text(&self, f: impl Fn(T) -> String) -> Field<String>;
}

impl MapText<u64> for Field<u64> {
    fn map_text(&self, f: impl Fn(u64) -> String) -> Field<String> {
        match self {
            Field::Available { value } => Field::available(f(*value)),
            Field::Unavailable { reason } => Field::unavailable(reason.clone()),
            Field::Failed { error } => Field::failed(error.clone()),
        }
    }
}

impl MapText<u32> for Field<u32> {
    fn map_text(&self, f: impl Fn(u32) -> String) -> Field<String> {
        match self {
            Field::Available { value } => Field::available(f(*value)),
            Field::Unavailable { reason } => Field::unavailable(reason.clone()),
            Field::Failed { error } => Field::failed(error.clone()),
        }
    }
}

impl MapText<usize> for Field<usize> {
    fn map_text(&self, f: impl Fn(usize) -> String) -> Field<String> {
        match self {
            Field::Available { value } => Field::available(f(*value)),
            Field::Unavailable { reason } => Field::unavailable(reason.clone()),
            Field::Failed { error } => Field::failed(error.clone()),
        }
    }
}

/// Keeps `pill` in use on pages that don't otherwise need it.
#[allow(dead_code)]
fn _unused(ui: &mut Ui) {
    let _ = widgets::format_uptime;
    pill(ui, "", theme::GREY);
}
