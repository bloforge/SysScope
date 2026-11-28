//! The pages. Each one draws what `SysScopeApp` holds. Loading and empty states are explicit, so
//! a page never looks broken while it waits for a result.

use super::app::SysScopeApp;
use super::theme;
use super::widgets::{
    card, field_grid, field_row, format_bytes, format_uptime, group_note, line_graph, page_heading,
    pill, section, stat_card, usage_bar,
};
use crate::diagnostics::{Finding, Severity};
use crate::model::{Field, StartupLocation, Volume};
use crate::reports::Format;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use std::collections::VecDeque;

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

/// The sidebar groups, in order. Every page is in exactly one group.
pub const GROUPS: [(&str, &[Page]); 3] = [
    ("overview", &[Page::Dashboard]),
    (
        "inspect",
        &[Page::Hardware, Page::Storage, Page::Startup, Page::Drivers],
    ),
    ("tools", &[Page::Diagnostics, Page::Reports, Page::Settings]),
];

impl Page {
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

fn dashboard(app: &SysScopeApp, ui: &mut Ui) {
    page_heading(
        ui,
        "Dashboard",
        "Live numbers from this system. Nothing is changed.",
    );
    let state = &app.state;
    let live = state.live.as_ref();

    let cpu = match live.map(|live| &live.cpu_percent) {
        Some(Field::Available { value }) => format!("{value:.0}%"),
        Some(Field::Unavailable { reason }) => reason.clone(),
        Some(Field::Failed { error }) => format!("could not read: {error}"),
        None => "reading...".to_string(),
    };
    let cpu_fraction = live
        .and_then(|live| live.cpu_percent.value())
        .map(|value| value / 100.0);
    let (memory, memory_detail, memory_fraction) = match live {
        Some(live) => (
            format_bytes(live.memory.used_bytes),
            format!(
                "of {} total, including cache",
                format_bytes(live.memory.total_bytes)
            ),
            Some(share(live.memory.used_bytes, live.memory.total_bytes)),
        ),
        None => ("reading...".to_string(), String::new(), None),
    };
    let uptime = live
        .map(|live| format_uptime(live.uptime_secs))
        .unwrap_or_else(|| "reading...".to_string());

    ui.columns(4, |columns| {
        stat_card(
            &mut columns[0],
            "CPU",
            &cpu,
            "whole-system use",
            cpu_fraction,
        );
        stat_card(
            &mut columns[1],
            "Memory in use",
            &memory,
            &memory_detail,
            memory_fraction,
        );
        stat_card(
            &mut columns[2],
            "Uptime",
            &uptime,
            "since the last start",
            None,
        );
        stat_card(
            &mut columns[3],
            "Operating system",
            &state.os.name,
            &format!("version {}", state.os.version),
            None,
        );
    });

    ui.add_space(12.0);
    ui.columns(2, |columns| {
        graph(&mut columns[0], "CPU use", &state.cpu_history);
        graph(&mut columns[1], "Memory in use", &state.memory_history);
    });

    ui.add_space(12.0);
    section(ui, "Drives", |ui| match &state.volumes {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "drives"),
        Field::Available { value } => {
            for volume in value {
                volume_block(ui, volume);
                ui.add_space(10.0);
            }
        }
        other => group_note(ui, "drives", other, app.settings.show_unavailable),
    });
}

/// A titled card with the latest reading in its corner and the line graph under it.
fn graph(ui: &mut Ui, title: &str, history: &VecDeque<f32>) {
    let latest = match history.back() {
        Some(value) => format!("{value:.0}%"),
        None => "reading...".to_string(),
    };
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(15.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(latest).color(theme::MUTED));
            });
        });
        ui.add_space(10.0);
        line_graph(ui, history, 100.0, 120.0);
        if history.len() < 2 {
            ui.add_space(4.0);
            ui.label(
                RichText::new("the graph fills in after the first few readings.")
                    .color(theme::GREY)
                    .small(),
            );
        }
    });
}

/// A drive's letter, its file system, a bar for how full it is, and the free space.
fn volume_block(ui: &mut Ui, volume: &Volume) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(volume.mount.clone()).strong());
        ui.label(
            RichText::new(filesystem_text(&volume.filesystem))
                .color(theme::MUTED)
                .small(),
        );
        if volume.removable {
            pill(ui, "removable", theme::BLUE);
        }
    });
    let used = volume.total_bytes.saturating_sub(volume.available_bytes);
    usage_bar(ui, share(used, volume.total_bytes));
    ui.label(
        RichText::new(format!(
            "{} free of {}",
            format_bytes(volume.available_bytes),
            format_bytes(volume.total_bytes)
        ))
        .color(theme::GREY)
        .small(),
    );
}

fn filesystem_text(filesystem: &Field<String>) -> String {
    match filesystem {
        Field::Available { value } => value.clone(),
        Field::Unavailable { reason } => format!("file system not available ({reason})"),
        Field::Failed { error } => format!("could not read: {error}"),
    }
}

/// `used` as a fraction of `total`. Zero when the total is unknown.
fn share(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        used as f32 / total as f32
    }
}

fn loading(ui: &mut Ui, what: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(RichText::new(format!("reading {what}...")).color(theme::GREY));
    });
}

fn nothing_found(ui: &mut Ui, what: &str) {
    ui.label(RichText::new(format!("no {what} were found.")).color(theme::GREY));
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
    page_heading(
        ui,
        "Hardware",
        "What this computer is made of, as Windows reports it.",
    );
    reload_button(app, ui, Page::Hardware);
    let show_unavailable = app.settings.show_unavailable;
    let Some(hardware) = app.state.hardware.as_ref() else {
        loading(ui, "hardware");
        return;
    };

    section(ui, "Processor", |ui| match &hardware.cpu {
        Field::Available { value } => field_grid(ui, "hw_cpu", |ui| {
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
        }),
        other => group_note(ui, "processor", other, show_unavailable),
    });
    ui.add_space(12.0);

    section(ui, "Motherboard", |ui| match &hardware.motherboard {
        Field::Available { value } => field_grid(ui, "hw_board", |ui| {
            field_row(ui, "manufacturer", &value.manufacturer, show_unavailable);
            field_row(ui, "model", &value.product, show_unavailable);
            field_row(ui, "version", &value.version, show_unavailable);
        }),
        other => group_note(ui, "motherboard", other, show_unavailable),
    });
    ui.add_space(12.0);

    section(ui, "Memory modules", |ui| match &hardware.memory_modules {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "memory modules"),
        Field::Available { value } => {
            for (index, module) in value.iter().enumerate() {
                if index > 0 {
                    ui.add_space(12.0);
                }
                ui.label(RichText::new(slot_text(&module.slot)).color(theme::MUTED));
                field_grid(ui, &format!("hw_memory_{index}"), |ui| {
                    field_row(
                        ui,
                        "capacity",
                        &module.capacity_bytes.map_text(format_bytes),
                        show_unavailable,
                    );
                    field_row(ui, "manufacturer", &module.manufacturer, show_unavailable);
                    field_row(ui, "part number", &module.part_number, show_unavailable);
                    field_row(ui, "speed (MHz)", &module.speed_mhz, show_unavailable);
                });
            }
        }
        other => group_note(ui, "memory modules", other, show_unavailable),
    });
    ui.add_space(12.0);

    section(ui, "Graphics", |ui| match &hardware.gpus {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "graphics adapters"),
        Field::Available { value } => {
            for (index, gpu) in value.iter().enumerate() {
                if index > 0 {
                    ui.add_space(12.0);
                }
                field_grid(ui, &format!("hw_gpu_{index}"), |ui| {
                    field_row(ui, "name", &gpu.name, show_unavailable);
                    field_row(ui, "driver version", &gpu.driver_version, show_unavailable);
                });
            }
        }
        other => group_note(ui, "graphics", other, show_unavailable),
    });
    ui.add_space(12.0);

    section(ui, "Drives", |ui| match &hardware.drives {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "drives"),
        Field::Available { value } => {
            for (index, drive) in value.iter().enumerate() {
                if index > 0 {
                    ui.add_space(12.0);
                }
                field_grid(ui, &format!("hw_drive_{index}"), |ui| {
                    field_row(ui, "model", &drive.model, show_unavailable);
                    field_row(ui, "interface", &drive.interface, show_unavailable);
                    field_row(
                        ui,
                        "size",
                        &drive.size_bytes.map_text(format_bytes),
                        show_unavailable,
                    );
                    field_row(ui, "media", &drive.media_type, show_unavailable);
                });
            }
        }
        other => group_note(ui, "drives", other, show_unavailable),
    });
}

fn slot_text(slot: &Field<String>) -> String {
    match slot {
        Field::Available { value } => value.clone(),
        _ => "memory slot".to_string(),
    }
}

fn storage(app: &mut SysScopeApp, ui: &mut Ui) {
    page_heading(
        ui,
        "Storage",
        "Space, file systems, and what each drive reports about its own health.",
    );
    reload_button(app, ui, Page::Storage);
    let show_unavailable = app.settings.show_unavailable;

    section(ui, "Volumes", |ui| match &app.state.volumes {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "drives"),
        Field::Available { value } => {
            for volume in value {
                volume_block(ui, volume);
                ui.add_space(12.0);
            }
        }
        other => group_note(ui, "volumes", other, show_unavailable),
    });
    ui.add_space(12.0);

    section(ui, "Drive health", |ui| {
        ui.label(
            RichText::new(
                "Windows and the drive report these. A missing value means the drive or Windows didn't provide it.",
            )
            .color(theme::GREY)
            .small(),
        );
        ui.add_space(8.0);
        match &app.state.drive_health {
            None => loading(ui, "drive health"),
            Some(Field::Available { value }) if value.is_empty() => {
                nothing_found(ui, "drives with health data")
            }
            Some(Field::Available { value }) => {
                egui::Grid::new("drive_health")
                    .spacing([20.0, 10.0])
                    .show(ui, |ui| {
                        for drive in value {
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
                                Field::Failed { .. } => {
                                    pill(ui, "could not read prediction", theme::RED)
                                }
                            }
                            match &drive.health_status {
                                Field::Available { value } => pill(ui, value, theme::GREEN),
                                Field::Unavailable { .. } => {
                                    pill(ui, "health not available", theme::GREY)
                                }
                                Field::Failed { .. } => {
                                    pill(ui, "could not read health", theme::RED)
                                }
                            }
                            ui.end_row();
                        }
                    });
            }
            Some(other) => group_note(ui, "drive health", other, show_unavailable),
        }
    });
}

fn startup(app: &mut SysScopeApp, ui: &mut Ui) {
    page_heading(
        ui,
        "Startup",
        "Programs that start with Windows. Read only: nothing is turned off here.",
    );
    reload_button(app, ui, Page::Startup);
    let show_unavailable = app.settings.show_unavailable;
    match &app.state.startup {
        None => loading(ui, "startup entries"),
        Some(Field::Available { value }) if value.is_empty() => {
            nothing_found(ui, "startup entries")
        }
        Some(Field::Available { value }) => {
            section(ui, &format!("{} entries", value.len()), |ui| {
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    egui::Grid::new("startup_grid")
                        .striped(true)
                        .num_columns(3)
                        .spacing([24.0, 10.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("name").color(theme::MUTED).strong());
                            ui.label(RichText::new("where").color(theme::MUTED).strong());
                            ui.label(RichText::new("publisher").color(theme::MUTED).strong());
                            ui.end_row();
                            for entry in value {
                                // The command sits under the name, so long paths wrap instead of
                                // pushing the table wider than the window.
                                ui.vertical(|ui| {
                                    ui.set_max_width(300.0);
                                    ui.label(entry.name.clone());
                                    ui.label(
                                        RichText::new(entry.command.clone())
                                            .color(theme::GREY)
                                            .small(),
                                    );
                                });
                                ui.label(location_text(entry.location));
                                match &entry.publisher {
                                    Field::Available { value } => ui.label(value.clone()),
                                    Field::Unavailable { reason } => ui.label(
                                        RichText::new(reason.clone()).color(theme::GREY).small(),
                                    ),
                                    Field::Failed { error } => ui.label(
                                        RichText::new(error.clone()).color(theme::RED).small(),
                                    ),
                                };
                                ui.end_row();
                            }
                        });
                });
            });
        }
        Some(other) => group_note(ui, "startup entries", other, show_unavailable),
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
    page_heading(
        ui,
        "Drivers",
        "Drivers installed on this system, with the device each one serves.",
    );
    reload_button(app, ui, Page::Drivers);
    let show_unavailable = app.settings.show_unavailable;
    match &app.state.drivers {
        None => loading(ui, "drivers"),
        Some(Field::Available { value }) if value.is_empty() => nothing_found(ui, "drivers"),
        Some(Field::Available { value }) => {
            section(ui, &format!("{} drivers", value.len()), |ui| {
                egui::ScrollArea::both().max_height(460.0).show(ui, |ui| {
                    egui::Grid::new("driver_grid")
                        .striped(true)
                        .num_columns(2)
                        .spacing([32.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("device").color(theme::MUTED).strong());
                            ui.label(RichText::new("class").color(theme::MUTED).strong());
                            ui.end_row();
                            for driver in value {
                                let device = driver
                                    .device_name
                                    .clone()
                                    .unwrap_or_else(|| "no device name".to_string());
                                ui.vertical(|ui| {
                                    ui.set_max_width(440.0);
                                    ui.label(device);
                                    ui.label(
                                        RichText::new(format!(
                                            "{}, {}, {}",
                                            text_of(&driver.provider),
                                            text_of(&driver.version),
                                            text_of(&driver.date)
                                        ))
                                        .color(theme::GREY)
                                        .small(),
                                    );
                                });
                                ui.label(driver.device_class.clone().unwrap_or_default());
                                ui.end_row();
                            }
                        });
                });
            });
        }
        Some(other) => group_note(ui, "drivers", other, show_unavailable),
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
    page_heading(
        ui,
        "Diagnostics",
        "Checks run on what was read. Findings describe what was measured, not a cause.",
    );
    let busy = app.is_busy(Page::Diagnostics);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!busy, egui::Button::new("run diagnostics"))
            .clicked()
        {
            app.start_diagnosis();
        }
        if busy {
            loading(ui, "the whole system, this takes a little while");
        }
    });
    if let Some((area, error)) = &app.state.last_error {
        ui.label(RichText::new(format!("{area}: {error}")).color(theme::RED));
    }
    ui.add_space(12.0);

    match &app.state.findings {
        None => section(ui, "Results", |ui| {
            ui.label(
                RichText::new("press run diagnostics to check the system.").color(theme::GREY),
            );
        }),
        Some(findings) if findings.is_empty() => section(ui, "Results", |ui| {
            ui.label(
                RichText::new("no issues were found in the data that was read.")
                    .color(theme::GREEN),
            );
        }),
        Some(findings) => section(ui, "Results", |ui| {
            let problems = findings
                .iter()
                .any(|finding| finding.severity != Severity::Info);
            if !problems {
                ui.label(
                    RichText::new(
                        "no warnings or notices in the data that was read. the lines below are gaps, not problems.",
                    )
                    .color(theme::GREEN),
                );
                ui.add_space(6.0);
            }
            for finding in findings {
                finding_row(ui, finding);
            }
        }),
    }
}

fn finding_row(ui: &mut Ui, finding: &Finding) {
    let (text, color) = match finding.severity {
        Severity::Warning => ("warning", theme::RED),
        Severity::Notice => ("notice", theme::AMBER),
        Severity::Info => ("info", theme::GREY),
    };
    ui.horizontal_wrapped(|ui| {
        pill(ui, text, color);
        ui.label(
            RichText::new(finding.area.clone())
                .color(theme::MUTED)
                .small(),
        );
        ui.label(finding.message.clone());
    });
    ui.add_space(4.0);
}

fn reports(app: &mut SysScopeApp, ui: &mut Ui) {
    page_heading(
        ui,
        "Reports",
        "Save everything SysScope can read to a file. Nothing is sent anywhere.",
    );
    let busy = app.is_busy(Page::Reports);
    ui.columns(2, |columns| {
        section(&mut columns[0], "JSON", |ui| {
            ui.label(
                RichText::new(
                    "Every value SysScope read, with the status of each one. Made for other tools.",
                )
                .color(theme::MUTED),
            );
            ui.add_space(10.0);
            if ui
                .add_enabled(!busy, egui::Button::new("save JSON report"))
                .clicked()
            {
                app.start_report(Format::Json);
            }
        });
        section(&mut columns[1], "HTML", |ui| {
            ui.label(
                RichText::new("The same report as a page you can open in any browser.")
                    .color(theme::MUTED),
            );
            ui.add_space(10.0);
            if ui
                .add_enabled(!busy, egui::Button::new("save HTML report"))
                .clicked()
            {
                app.start_report(Format::Html);
            }
        });
    });
    ui.add_space(12.0);

    section(ui, "Last save", |ui| {
        if busy {
            loading(ui, "the whole system to write the report");
        }
        match &app.state.report_message {
            None => {
                ui.label(
                    RichText::new("reports are saved in Documents\\SysScope.").color(theme::GREY),
                );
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
    });
}

fn settings(app: &mut SysScopeApp, ui: &mut Ui) {
    page_heading(
        ui,
        "Settings",
        "Stored in your app data folder. Nothing is sent anywhere.",
    );
    section(ui, "Live readings", |ui| {
        ui.add(
            egui::Slider::new(&mut app.draft.refresh_secs, 1..=10)
                .text("seconds between live readings"),
        );
        ui.add(
            egui::Slider::new(&mut app.draft.history_len, 30..=600)
                .text("readings kept for the graphs"),
        );
    });
    ui.add_space(12.0);
    section(ui, "Display", |ui| {
        ui.checkbox(
            &mut app.draft.show_unavailable,
            "show the reason when a value is not available",
        );
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if ui.button("save").clicked() {
            app.save_settings();
        }
        if let Some(message) = &app.settings_message {
            ui.label(RichText::new(message).color(theme::MUTED));
        }
    });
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
