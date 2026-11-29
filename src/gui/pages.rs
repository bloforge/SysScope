//! The pages. Each one draws what `SysScopeApp` holds, and returns the change the person asked for
//! by pressing a button. The window applies that change after the page is drawn. Loading and empty
//! states are explicit, so a page never looks broken while it waits for a result.

use super::app::SysScopeApp;
use super::theme::{BAD, OK, TEXT, TEXT_SOFT, WARN};
use super::widgets::{
    caption, card, cell, column_widths, field_grid, field_row, format_bytes, format_uptime, gauge,
    group_note, heading_text, line_graph, note, page_heading, pill, primary_button,
    secondary_button, section, small_label, table_header, table_row, usage_bar,
};
use crate::diagnostics::{Finding, Severity};
use crate::model::{Field, Live, Os, StartupEntry, StartupLocation, Volume};
use crate::optimize::junk::{self, JunkReport};
use crate::optimize::memory::MemoryReport;
use crate::reports::Format;
use eframe::egui::{self, Align, Id, Layout, RichText, Ui};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Hardware,
    Storage,
    Startup,
    Drivers,
    Optimize,
    Diagnostics,
    Reports,
    Settings,
}

/// The sidebar groups, in order. Every page is in exactly one group.
pub const GROUPS: [(&str, &[Page]); 3] = [
    ("Overview", &[Page::Dashboard]),
    (
        "Inspect",
        &[Page::Hardware, Page::Storage, Page::Startup, Page::Drivers],
    ),
    (
        "Tools",
        &[
            Page::Optimize,
            Page::Diagnostics,
            Page::Reports,
            Page::Settings,
        ],
    ),
];

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Hardware => "Hardware",
            Page::Storage => "Storage",
            Page::Startup => "Startup",
            Page::Drivers => "Drivers",
            Page::Optimize => "Optimize",
            Page::Diagnostics => "Diagnostics",
            Page::Reports => "Reports",
            Page::Settings => "Settings",
        }
    }
}

/// A change a page asks for. Pages only describe it, and `apply` makes it happen, so no page holds
/// the app in two places at once.
pub enum Action {
    None,
    Reload(Page),
    TrimMemory,
    BoostCpu,
    RestoreCpu,
    ScanJunk,
    AskJunkClean,
    CancelJunkClean,
    CleanJunk,
    SetStartup(String, bool),
    OpenStartup,
    Diagnose,
    Report(Format),
    SaveSettings,
}

pub fn show(app: &mut SysScopeApp, ui: &mut Ui) {
    // Keep every page inside the visible width, so cards and graphs never run off the window.
    let visible = ui.clip_rect().width().min(ui.available_width());
    ui.set_max_width((visible - 24.0).max(200.0));
    let action = match app.page {
        Page::Dashboard => dashboard(app, ui),
        Page::Hardware => hardware(app, ui),
        Page::Storage => storage(app, ui),
        Page::Startup => startup(app, ui),
        Page::Drivers => drivers(app, ui),
        Page::Optimize => optimize(app, ui),
        Page::Diagnostics => diagnostics(app, ui),
        Page::Reports => reports(app, ui),
        Page::Settings => settings(app, ui),
    };
    apply(app, action);
}

fn apply(app: &mut SysScopeApp, action: Action) {
    match action {
        Action::None => {}
        Action::Reload(page) => app.reload(page),
        Action::TrimMemory => app.trim_memory(),
        Action::BoostCpu => app.boost_cpu(),
        Action::RestoreCpu => app.restore_cpu(),
        Action::ScanJunk => app.scan_junk(),
        Action::AskJunkClean => app.ask_junk_confirm(),
        Action::CancelJunkClean => app.cancel_junk_confirm(),
        Action::CleanJunk => app.clean_junk(),
        Action::SetStartup(name, enabled) => app.set_startup_enabled(name, enabled),
        Action::OpenStartup => {
            app.page = Page::Startup;
            app.reload(Page::Startup);
        }
        Action::Diagnose => app.start_diagnosis(),
        Action::Report(format) => app.start_report(format),
        Action::SaveSettings => app.save_settings(),
    }
}

/// Cards that sit in one row are drawn at the height of the tallest of them, so their edges line up.
/// Each card records how tall its contents are, and the row uses the tallest of those from the
/// previous frame. A change in contents therefore settles one frame later. The heights are kept for
/// as long as the app runs, so a row never shrinks below its tallest content in that layout.
struct CardRow {
    key: Id,
    target: f32,
}

impl CardRow {
    /// A row called `name` with `cards` cards. Use a different name for each layout of the same row.
    fn new(ui: &Ui, name: &str, cards: usize) -> Self {
        let key = ui.scope_id().with(name);
        let target = ui.ctx().data(|data| {
            (0..cards).fold(0.0_f32, |tallest, index| {
                tallest.max(data.get_temp::<f32>(key.with(index)).unwrap_or(0.0))
            })
        });
        Self { key, target }
    }

    /// Draws card `index` of the row.
    fn card(&self, ui: &mut Ui, index: usize, add: impl FnOnce(&mut Ui)) {
        let slot = self.key.with(index);
        let target = self.target;
        card(ui, |ui| {
            ui.set_min_height(target);
            add(ui);
            let used = ui.min_rect().height();
            ui.ctx().data_mut(|data| {
                data.insert_temp(slot, used);
            });
        });
    }
}

/// Keeps the first action that was pressed. Two boost cards can be drawn in one frame, and only one
/// press is ever acted on.
fn pick(first: Action, second: Action) -> Action {
    if matches!(first, Action::None) {
        second
    } else {
        first
    }
}

/// The memory boost and the CPU boost. Side by side on a wide window, one above the other on a
/// narrow one. In either layout the two cards are the same height.
fn boost_cards(app: &SysScopeApp, ui: &mut Ui) -> Action {
    let narrow = ui.available_width() < 800.0;
    let row = CardRow::new(
        ui,
        if narrow {
            "boosts_narrow"
        } else {
            "boosts_wide"
        },
        2,
    );
    if narrow {
        let memory = memory_boost_card(app, ui, &row, 0);
        ui.add_space(14.0);
        pick(memory, cpu_boost_card(app, ui, &row, 1))
    } else {
        let (memory, cpu) = ui.columns(2, |columns| {
            (
                memory_boost_card(app, &mut columns[0], &row, 0),
                cpu_boost_card(app, &mut columns[1], &row, 1),
            )
        });
        pick(memory, cpu)
    }
}

/// The height of a boost card's note, which runs up to three lines. Both cards use it, so their
/// buttons sit on the same line.
const BOOST_NOTE_HEIGHT: f32 = 54.0;

/// The memory trim: one button, and what the last trim did.
fn memory_boost_card(app: &SysScopeApp, ui: &mut Ui, row: &CardRow, index: usize) -> Action {
    let busy = app.is_memory_busy();
    let mut action = Action::None;
    row.card(ui, index, |ui| {
        ui.label(heading_text("Memory Boost", 16.0));
        ui.add_space(12.0);
        ui.scope(|ui| {
            ui.set_min_height(BOOST_NOTE_HEIGHT);
            ui.label(note(
                "Trims the memory that running programs are not using. Nothing is closed.",
            ));
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if primary_button(ui, "Boost Memory", !busy) {
                action = Action::TrimMemory;
            }
            if busy {
                working(ui);
            }
        });
        if let Some(report) = &app.state.memory_report {
            ui.add_space(12.0);
            memory_result(ui, report);
        }
    });
    action
}

/// The CPU boost: one button to start it and one to undo it, and what the boost is doing now.
fn cpu_boost_card(app: &SysScopeApp, ui: &mut Ui, row: &CardRow, index: usize) -> Action {
    let busy = app.is_cpu_busy();
    let active = app.state.cpu_active.is_active();
    let mut action = Action::None;
    row.card(ui, index, |ui| {
        ui.label(heading_text("CPU Boost", 16.0));
        ui.add_space(12.0);
        ui.scope(|ui| {
            ui.set_min_height(BOOST_NOTE_HEIGHT);
            ui.label(note(
                "Gives the app you are using more processor time. That app goes to above normal, and background programs drop to below normal. Undo puts every priority back. Nothing is closed.",
            ));
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if active {
                if secondary_button(ui, "Undo CPU Boost", !busy) {
                    action = Action::RestoreCpu;
                }
            } else if primary_button(ui, "Boost CPU", !busy) {
                action = Action::BoostCpu;
            }
            if busy {
                working(ui);
            }
        });
        if active {
            ui.add_space(10.0);
            pill(ui, "Boost On", OK);
        }
        if let Some(message) = &app.state.cpu_message {
            ui.add_space(12.0);
            ui.label(note(message.clone()));
        }
    });
    action
}

fn dashboard(app: &SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Dashboard",
        "Live numbers from this machine. Nothing changes until you press a button.",
    );
    let state = &app.state;
    let live = state.live.as_ref();
    let show = app.settings.show_unavailable;

    // Four tiles across on a wide window, two across on a narrow one, so nothing is squeezed.
    let narrow = ui.available_width() < 800.0;
    if narrow {
        let top = CardRow::new(ui, "tiles_narrow_top", 2);
        ui.columns(2, |columns| {
            top.card(&mut columns[0], 0, |ui| cpu_tile(ui, live, show));
            top.card(&mut columns[1], 1, |ui| memory_tile(ui, live));
        });
        ui.add_space(14.0);
        let bottom = CardRow::new(ui, "tiles_narrow_bottom", 2);
        ui.columns(2, |columns| {
            bottom.card(&mut columns[0], 0, |ui| uptime_tile(ui, live));
            bottom.card(&mut columns[1], 1, |ui| os_tile(ui, &state.os));
        });
    } else {
        let row = CardRow::new(ui, "tiles_wide", 4);
        ui.columns(4, |columns| {
            row.card(&mut columns[0], 0, |ui| cpu_tile(ui, live, show));
            row.card(&mut columns[1], 1, |ui| memory_tile(ui, live));
            row.card(&mut columns[2], 2, |ui| uptime_tile(ui, live));
            row.card(&mut columns[3], 3, |ui| os_tile(ui, &state.os));
        });
    }

    ui.add_space(14.0);
    if narrow {
        let graphs = CardRow::new(ui, "graphs_narrow", 2);
        graph(ui, &graphs, 0, "CPU Use", &state.cpu_history);
        ui.add_space(14.0);
        graph(ui, &graphs, 1, "Memory in Use", &state.memory_history);
    } else {
        let graphs = CardRow::new(ui, "graphs_wide", 2);
        ui.columns(2, |columns| {
            graph(&mut columns[0], &graphs, 0, "CPU Use", &state.cpu_history);
            graph(
                &mut columns[1],
                &graphs,
                1,
                "Memory in Use",
                &state.memory_history,
            );
        });
    }

    ui.add_space(14.0);
    let action = boost_cards(app, ui);

    ui.add_space(14.0);
    section(ui, "Drives", |ui| match &state.volumes {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "drives"),
        Field::Available { value } => {
            for volume in value {
                volume_block(ui, volume, show);
                ui.add_space(14.0);
            }
        }
        other => group_note(ui, "Drives", other, show),
    });
    action
}

fn cpu_tile(ui: &mut Ui, live: Option<&Live>, show_unavailable: bool) {
    let (fraction, text, detail) = match live.map(|live| &live.cpu_percent) {
        Some(Field::Available { value }) => (
            *value / 100.0,
            format!("{value:.0}%"),
            caption("Whole-system use"),
        ),
        Some(Field::Unavailable { reason }) => (
            0.0,
            "...".to_string(),
            caption(sentence(&unavailable_text(reason, show_unavailable))),
        ),
        Some(Field::Failed { error }) => (
            0.0,
            "...".to_string(),
            RichText::new(format!("Could not read: {error}"))
                .size(12.0)
                .color(BAD),
        ),
        None => (0.0, "...".to_string(), caption("Reading...")),
    };
    ui.vertical_centered(|ui| {
        ui.label(small_label("CPU"));
        ui.add_space(12.0);
        gauge(ui, fraction, 132.0, &text);
        ui.add_space(12.0);
        ui.label(detail);
    });
}

fn memory_tile(ui: &mut Ui, live: Option<&Live>) {
    let (fraction, text, detail) = match live {
        Some(live) => {
            let fraction = share(live.memory.used_bytes, live.memory.total_bytes);
            (
                fraction,
                format!("{:.0}%", fraction * 100.0),
                format!(
                    "{} of {}",
                    format_bytes(live.memory.used_bytes),
                    format_bytes(live.memory.total_bytes)
                ),
            )
        }
        None => (0.0, "...".to_string(), "Reading...".to_string()),
    };
    ui.vertical_centered(|ui| {
        ui.label(small_label("Memory in Use"));
        ui.add_space(12.0);
        gauge(ui, fraction, 132.0, &text);
        ui.add_space(12.0);
        ui.label(caption(detail));
        ui.label(caption(
            "Cached memory counts as in use, and Windows can free some of it.",
        ));
    });
}

fn uptime_tile(ui: &mut Ui, live: Option<&Live>) {
    let uptime = live.map_or_else(
        || "Reading...".to_string(),
        |live| format_uptime(live.uptime_secs),
    );
    ui.label(small_label("Uptime"));
    ui.add_space(14.0);
    ui.label(heading_text(uptime, 30.0));
    ui.add_space(10.0);
    ui.label(caption("Since the last start"));
}

fn os_tile(ui: &mut Ui, os: &Os) {
    ui.label(small_label("Operating System"));
    ui.add_space(14.0);
    ui.label(heading_text(os.name.clone(), 26.0));
    ui.add_space(10.0);
    ui.label(caption(format!("Version {}", os.version)));
}

/// A titled card with the latest reading beside the title and the line graph under it.
fn graph(ui: &mut Ui, row: &CardRow, index: usize, title: &str, history: &VecDeque<f32>) {
    let latest = match history.back() {
        Some(value) => format!("{value:.0}%"),
        None => "...".to_string(),
    };
    row.card(ui, index, |ui| {
        ui.horizontal(|ui| {
            ui.label(heading_text(title, 16.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(heading_text(latest, 22.0));
            });
        });
        ui.add_space(12.0);
        line_graph(ui, history, 100.0, 150.0);
        if history.len() < 2 {
            ui.add_space(6.0);
            ui.label(caption("The graph fills in after the first few readings."));
        }
    });
}

/// What a memory trim did, in plain words: how much left "in use", and what it did not touch.
fn memory_result(ui: &mut Ui, result: &Result<MemoryReport, String>) {
    let report = match result {
        Ok(report) => report,
        Err(error) => {
            ui.label(RichText::new(format!("Could not trim memory: {error}")).color(BAD));
            return;
        }
    };
    if report.freed() == 0 {
        ui.label(heading_text("Nothing to Free", 20.0));
        ui.label(note(
            "Windows had already moved what the programs were not using out of RAM.",
        ));
    } else {
        ui.label(heading_text(
            format!("Freed {}", format_bytes(report.freed())),
            24.0,
        ));
        ui.label(note(format!(
            "Used memory went from {} to {}.",
            format_bytes(report.used_before),
            format_bytes(report.used_after)
        )));
    }
    ui.label(caption(trim_counts_text(
        report.trimmed,
        report.failed,
        report.left_alone,
    )));
}

/// The counts under a memory trim: what was trimmed, what Windows would not trim, and what was left
/// alone.
fn trim_counts_text(trimmed: usize, failed: usize, left_alone: usize) -> String {
    format!(
        "{} trimmed. {} could not be trimmed. {} left alone because Windows protects them, another user owns them, or SysScope could not open them. Nothing was closed.",
        counted(trimmed as u64, "program", "programs"),
        counted(failed as u64, "program", "programs"),
        counted(left_alone as u64, "program", "programs"),
    )
}

/// A drive's letter, its file system, a tag when it is removable, a bar for how full it is, and the
/// free space.
fn volume_block(ui: &mut Ui, volume: &Volume, show_unavailable: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label(heading_text(volume.mount.clone(), 18.0));
        ui.label(caption(filesystem_text(
            &volume.filesystem,
            show_unavailable,
        )));
        if volume.removable {
            pill(ui, "Removable", TEXT_SOFT);
        }
    });
    ui.add_space(8.0);
    let used = volume.total_bytes.saturating_sub(volume.available_bytes);
    usage_bar(ui, share(used, volume.total_bytes));
    ui.add_space(8.0);
    ui.label(note(format!(
        "{} free of {}",
        format_bytes(volume.available_bytes),
        format_bytes(volume.total_bytes)
    )));
}

fn filesystem_text(filesystem: &Field<String>, show_unavailable: bool) -> String {
    match filesystem {
        Field::Available { value } => value.clone(),
        Field::Unavailable { reason } => {
            if show_unavailable {
                format!("File system not available ({reason})")
            } else {
                "File system not available".to_string()
            }
        }
        Field::Failed { error } => format!("Could not read: {error}"),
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

/// The text for a value that is not available: its reason when the Settings option asks for reasons.
fn unavailable_text(reason: &str, show_unavailable: bool) -> String {
    if show_unavailable {
        reason.to_string()
    } else {
        "not available".to_string()
    }
}

/// The text with its first letter capital, for a reason or a note that starts a sentence.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A count with the right word after it: "1 File", "3 Files".
fn counted(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// A reason under a value, when the Settings option asks for reasons. Nothing is drawn otherwise.
fn reason_line(ui: &mut Ui, reason: &str, show_unavailable: bool) {
    if show_unavailable {
        ui.label(caption(sentence(reason)));
    }
}

fn loading(ui: &mut Ui, what: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(note(format!("Reading {what}...")));
    });
}

fn working(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(note("Working..."));
    });
}

fn nothing_found(ui: &mut Ui, what: &str) {
    ui.label(note(format!("No {what} were found.")));
}

/// The refresh control of a page that reads the system again when pressed.
fn reload_button(app: &SysScopeApp, ui: &mut Ui, page: Page) -> Action {
    let busy = app.is_busy(page);
    if secondary_button(ui, "Refresh", !busy) {
        Action::Reload(page)
    } else {
        Action::None
    }
}

/// Maps a value that is shown as text, keeping its status. Missing and failed values stay as they
/// are, so the page can still tell them apart.
fn as_text<T>(field: &Field<T>, to_text: impl Fn(&T) -> String) -> Field<String> {
    match field {
        Field::Available { value } => Field::available(to_text(value)),
        Field::Unavailable { reason } => Field::unavailable(reason.clone()),
        Field::Failed { error } => Field::failed(error.clone()),
    }
}

fn hardware(app: &SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Hardware",
        "What this computer is made of, as Windows reports it.",
    );
    let action = reload_button(app, ui, Page::Hardware);
    ui.add_space(4.0);
    let show = app.settings.show_unavailable;
    let Some(hardware) = app.state.hardware.as_ref() else {
        loading(ui, "hardware");
        return action;
    };

    section(ui, "Processor", |ui| match &hardware.cpu {
        Field::Available { value } => field_grid(ui, "hw_cpu", |ui| {
            field_row(ui, "Name", &value.name, show);
            field_row(ui, "Physical Cores", &value.physical_cores, show);
            field_row(ui, "Logical Processors", &value.logical_cores, show);
        }),
        other => group_note(ui, "Processor", other, show),
    });
    ui.add_space(14.0);

    section(ui, "Motherboard", |ui| match &hardware.motherboard {
        Field::Available { value } => field_grid(ui, "hw_board", |ui| {
            field_row(ui, "Manufacturer", &value.manufacturer, show);
            field_row(ui, "Model", &value.product, show);
            field_row(ui, "Version", &value.version, show);
        }),
        other => group_note(ui, "Motherboard", other, show),
    });
    ui.add_space(14.0);

    section(ui, "Memory Modules", |ui| match &hardware.memory_modules {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "memory modules"),
        Field::Available { value } => {
            for (index, module) in value.iter().enumerate() {
                if index > 0 {
                    ui.add_space(16.0);
                }
                ui.label(heading_text(slot_text(&module.slot), 14.0).color(TEXT_SOFT));
                field_grid(ui, &format!("hw_memory_{index}"), |ui| {
                    field_row(
                        ui,
                        "Capacity",
                        &as_text(&module.capacity_bytes, |bytes| format_bytes(*bytes)),
                        show,
                    );
                    field_row(ui, "Manufacturer", &module.manufacturer, show);
                    field_row(ui, "Part Number", &module.part_number, show);
                    field_row(ui, "Speed (MHz)", &module.speed_mhz, show);
                });
            }
        }
        other => group_note(ui, "Memory modules", other, show),
    });
    ui.add_space(14.0);

    section(ui, "Graphics", |ui| match &hardware.gpus {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "graphics adapters"),
        Field::Available { value } => {
            for (index, gpu) in value.iter().enumerate() {
                if index > 0 {
                    ui.add_space(16.0);
                }
                field_grid(ui, &format!("hw_gpu_{index}"), |ui| {
                    field_row(ui, "Name", &gpu.name, show);
                    field_row(ui, "Driver Version", &gpu.driver_version, show);
                });
            }
        }
        other => group_note(ui, "Graphics", other, show),
    });
    ui.add_space(14.0);

    section(ui, "Drives", |ui| match &hardware.drives {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "drives"),
        Field::Available { value } => {
            for (index, drive) in value.iter().enumerate() {
                if index > 0 {
                    ui.add_space(16.0);
                }
                field_grid(ui, &format!("hw_drive_{index}"), |ui| {
                    field_row(ui, "Model", &drive.model, show);
                    field_row(ui, "Interface", &drive.interface, show);
                    field_row(
                        ui,
                        "Size",
                        &as_text(&drive.size_bytes, |bytes| format_bytes(*bytes)),
                        show,
                    );
                    field_row(ui, "Media Type", &drive.media_type, show);
                });
            }
        }
        other => group_note(ui, "Drives", other, show),
    });
    action
}

fn slot_text(slot: &Field<String>) -> String {
    match slot {
        Field::Available { value } => value.clone(),
        _ => "Memory Slot".to_string(),
    }
}

fn storage(app: &SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Storage",
        "Space, file systems, and what each drive reports about its own health.",
    );
    let action = reload_button(app, ui, Page::Storage);
    ui.add_space(4.0);
    let show = app.settings.show_unavailable;

    section(ui, "Volumes", |ui| match &app.state.volumes {
        Field::Available { value } if value.is_empty() => nothing_found(ui, "drives"),
        Field::Available { value } => {
            for volume in value {
                volume_block(ui, volume, show);
                ui.add_space(16.0);
            }
        }
        other => group_note(ui, "Volumes", other, show),
    });
    ui.add_space(14.0);

    section(ui, "Drive Health", |ui| {
        ui.label(note(
            "Windows and the drive report these. A missing value means the drive or Windows did not provide it.",
        ));
        ui.add_space(10.0);
        match &app.state.drive_health {
            None => loading(ui, "drive health"),
            Some(Field::Available { value }) if value.is_empty() => {
                nothing_found(ui, "drives with health data")
            }
            Some(Field::Available { value }) => {
                let widths = column_widths(ui.available_width(), &[0.4, 0.32, 0.28]);
                table_header(ui, &widths, &["Drive", "Failure Prediction", "Health"]);
                for (index, drive) in value.iter().enumerate() {
                    table_row(ui, &widths, index % 2 == 1, |ui, widths| {
                        cell(ui, widths[0], |ui| {
                            ui.label(heading_text(drive.model.clone(), 15.0));
                        });
                        cell(ui, widths[1], |ui| {
                            prediction_cell(ui, &drive.predicts_failure, show);
                        });
                        cell(ui, widths[2], |ui| {
                            health_cell(ui, &drive.health_status, show)
                        });
                    });
                }
            }
            Some(other) => group_note(ui, "Drive health", other, show),
        }
    });
    action
}

fn prediction_cell(ui: &mut Ui, prediction: &Field<bool>, show_unavailable: bool) {
    match prediction {
        Field::Available { value: true } => pill(ui, "Drive Predicts a Failure", BAD),
        Field::Available { value: false } => pill(ui, "No Failure Predicted", OK),
        Field::Unavailable { reason } => {
            pill(ui, "Failure Prediction Not Available", TEXT_SOFT);
            reason_line(ui, reason, show_unavailable);
        }
        Field::Failed { error } => {
            pill(ui, "Could Not Read Prediction", BAD);
            reason_line(ui, error, show_unavailable);
        }
    }
}

fn health_cell(ui: &mut Ui, health: &Field<String>, show_unavailable: bool) {
    match health {
        Field::Available { value } => pill(ui, value, OK),
        Field::Unavailable { reason } => {
            pill(ui, "Health Not Available", TEXT_SOFT);
            reason_line(ui, reason, show_unavailable);
        }
        Field::Failed { error } => {
            pill(ui, "Could Not Read Health", BAD);
            reason_line(ui, error, show_unavailable);
        }
    }
}

/// What the switch in a startup row can do.
#[derive(Debug, PartialEq, Eq)]
enum Switch {
    /// Shows a switch that is on or off, and can be pressed.
    Toggle(bool),
    /// Shows why this entry cannot be switched here.
    Fixed(&'static str),
}

fn switch_for(
    entry: &StartupEntry,
    states: Option<&Result<HashMap<String, bool>, String>>,
) -> Switch {
    match entry.location {
        StartupLocation::RegistryCurrentUser => match states {
            Some(Ok(map)) => match map.get(&entry.name) {
                Some(enabled) => Switch::Toggle(*enabled),
                None => Switch::Fixed("Runs once, then removed"),
            },
            Some(Err(_)) => Switch::Fixed("Switch state could not be read"),
            None => Switch::Fixed("Reading switch state"),
        },
        StartupLocation::RegistryLocalMachine => Switch::Fixed("Needs an administrator"),
        StartupLocation::StartupFolderCurrentUser | StartupLocation::StartupFolderAllUsers => {
            Switch::Fixed("Startup folder items are not switched here")
        }
    }
}

fn startup(app: &SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Startup",
        "Programs that start when you sign in. Switch one off and Windows will not start it. Switch it back on any time.",
    );
    let mut action = reload_button(app, ui, Page::Startup);
    ui.add_space(4.0);
    let show = app.settings.show_unavailable;
    let states = app.state.startup_states.as_ref();
    match &app.state.startup {
        None => loading(ui, "startup entries"),
        Some(Field::Available { value }) if value.is_empty() => {
            nothing_found(ui, "startup entries")
        }
        Some(Field::Available { value }) => {
            section(ui, &counted(value.len() as u64, "Entry", "Entries"), |ui| {
                if let Some(Err(error)) = states {
                    ui.label(RichText::new(format!("Switches unavailable: {error}")).color(BAD));
                    ui.add_space(8.0);
                }
                let widths = column_widths(ui.available_width(), &[0.36, 0.18, 0.26, 0.20]);
                table_header(
                    ui,
                    &widths,
                    &["Name", "Where", "Publisher", "Starts at Sign-In"],
                );
                for (index, entry) in value.iter().enumerate() {
                    let switch = switch_for(entry, states);
                    table_row(ui, &widths, index % 2 == 1, |ui, widths| {
                        // The command sits under the name, so long paths wrap inside their cell.
                        cell(ui, widths[0], |ui| {
                            ui.label(entry.name.clone());
                            ui.label(caption(entry.command.clone()));
                        });
                        cell(ui, widths[1], |ui| {
                            ui.label(location_text(entry.location));
                        });
                        cell(ui, widths[2], |ui| match &entry.publisher {
                            Field::Available { value } => {
                                ui.label(value.clone());
                            }
                            Field::Unavailable { reason } => {
                                ui.label(caption(sentence(&unavailable_text(reason, show))));
                            }
                            Field::Failed { error } => {
                                ui.label(
                                    RichText::new(format!("Could not read: {error}")).color(BAD),
                                );
                            }
                        });
                        cell(ui, widths[3], |ui| match switch {
                            Switch::Toggle(enabled) => {
                                let pressed = if enabled {
                                    primary_button(ui, "On", true)
                                } else {
                                    secondary_button(ui, "Off", true)
                                };
                                if pressed {
                                    action = Action::SetStartup(entry.name.clone(), !enabled);
                                }
                            }
                            Switch::Fixed(text) => {
                                ui.label(caption(text));
                            }
                        });
                    });
                }
            });
        }
        Some(other) => group_note(ui, "Startup entries", other, show),
    }
    action
}

fn location_text(location: StartupLocation) -> &'static str {
    match location {
        StartupLocation::RegistryCurrentUser => "Registry, This User",
        StartupLocation::RegistryLocalMachine => "Registry, All Users",
        StartupLocation::StartupFolderCurrentUser => "Startup Folder, This User",
        StartupLocation::StartupFolderAllUsers => "Startup Folder, All Users",
    }
}

fn drivers(app: &SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Drivers",
        "Drivers installed on this system, with the device each one serves.",
    );
    let action = reload_button(app, ui, Page::Drivers);
    ui.add_space(4.0);
    let show = app.settings.show_unavailable;
    match &app.state.drivers {
        None => loading(ui, "drivers"),
        Some(Field::Available { value }) if value.is_empty() => nothing_found(ui, "drivers"),
        Some(Field::Available { value }) => {
            section(
                ui,
                &counted(value.len() as u64, "Driver", "Drivers"),
                |ui| {
                    let widths = column_widths(ui.available_width(), &[0.7, 0.3]);
                    table_header(ui, &widths, &["Device", "Class"]);
                    // The header stays put; only the rows scroll.
                    egui::ScrollArea::vertical()
                        .max_height(480.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for (index, driver) in value.iter().enumerate() {
                                table_row(ui, &widths, index % 2 == 1, |ui, widths| {
                                    cell(ui, widths[0], |ui| {
                                        let device = driver
                                            .device_name
                                            .clone()
                                            .unwrap_or_else(|| "No device name".to_string());
                                        ui.label(device);
                                        ui.label(caption(format!(
                                            "{}, {}, {}",
                                            text_of(&driver.provider, show),
                                            text_of(&driver.version, show),
                                            text_of(&driver.date, show)
                                        )));
                                    });
                                    cell(ui, widths[1], |ui| match &driver.device_class {
                                        Some(class) => {
                                            ui.label(class.clone());
                                        }
                                        None => {
                                            ui.label(caption("Not available"));
                                        }
                                    });
                                });
                            }
                        });
                },
            );
        }
        Some(other) => group_note(ui, "Drivers", other, show),
    }
    action
}

fn text_of(field: &Field<String>, show_unavailable: bool) -> String {
    match field {
        Field::Available { value } => value.clone(),
        Field::Unavailable { reason } => unavailable_text(reason, show_unavailable),
        Field::Failed { .. } => "could not read".to_string(),
    }
}

/// The memory boost, the CPU boost, the junk cleanup and the startup switches. Each one is a button,
/// and the cleanup needs a second press before it removes anything.
fn optimize(app: &SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Optimize",
        "Changes you ask for, one button at a time. Each one says what it touches, and nothing runs on its own.",
    );
    let busy = app.is_junk_busy();
    let mut action = boost_cards(app, ui);
    ui.add_space(14.0);

    section(ui, "Junk Files", |ui| {
        ui.label(note(
            "Empties your temp folder of files that programs left behind. Only files inside that folder are touched. Files that cannot be removed, such as files Windows has in use, are skipped.",
        ));
        ui.add_space(6.0);
        ui.label(caption(junk::temp_folder().display().to_string()));
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            if secondary_button(ui, "Scan", !busy) {
                action = Action::ScanJunk;
            }
            if let Some(scan) = &app.state.junk_scan {
                ui.label(heading_text(
                    format!(
                        "{}, {}",
                        counted(scan.files, "File", "Files"),
                        format_bytes(scan.bytes)
                    ),
                    16.0,
                ));
            }
        });
        if busy {
            working(ui);
        }

        match &app.state.junk_scan {
            None => {
                ui.add_space(8.0);
                ui.label(caption(
                    "Scan counts the files first. A scan deletes nothing.",
                ));
            }
            Some(scan) if app.junk_confirm => {
                ui.add_space(12.0);
                ui.label(
                    RichText::new(format!(
                        "This permanently deletes the {} ({}) that the scan found in your temp folder. Files that cannot be removed, such as files Windows has in use, are skipped. Nothing else is touched.",
                        counted(scan.files, "file", "files"),
                        format_bytes(scan.bytes)
                    ))
                    .color(WARN),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Confirm Clean", !busy) {
                        action = Action::CleanJunk;
                    }
                    if secondary_button(ui, "Cancel", true) {
                        action = Action::CancelJunkClean;
                    }
                });
            }
            Some(scan) if scan.files == 0 => {
                ui.add_space(12.0);
                ui.label(note("The temp folder has no files to clean."));
            }
            Some(_) => {
                ui.add_space(12.0);
                if secondary_button(ui, "Clean", !busy) {
                    action = Action::AskJunkClean;
                }
                ui.add_space(6.0);
                ui.label(caption(
                    "Clean asks you to confirm before anything is deleted.",
                ));
            }
        }

        if let Some(report) = &app.state.junk_report {
            let (headline, detail) = junk_result(report);
            ui.add_space(16.0);
            ui.label(heading_text(headline, 20.0));
            ui.label(note(detail));
        }
    });
    ui.add_space(14.0);

    section(ui, "Startup Programs", |ui| {
        ui.label(note(
            "Switch programs off on the Startup page. Each switch only changes whether Windows starts that program, and it can be switched back on.",
        ));
        ui.add_space(12.0);
        if secondary_button(ui, "Open Startup", true) {
            action = Action::OpenStartup;
        }
    });
    action
}

/// The headline and the detail under the result of a clean.
fn junk_result(report: &JunkReport) -> (String, String) {
    let headline = if report.removed_files == 0 {
        "Nothing Was Removed".to_string()
    } else {
        format!("Removed {}", counted(report.removed_files, "File", "Files"))
    };
    let freed = format!("Freed {}.", format_bytes(report.freed_bytes));
    let detail = if report.locked == 0 {
        freed
    } else {
        format!(
            "{freed} Skipped {} that could not be removed, such as files Windows had in use.",
            counted(report.locked, "file", "files")
        )
    };
    (headline, detail)
}

fn diagnostics(app: &SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Diagnostics",
        "Checks run on what was read. Findings describe what was measured, not a cause.",
    );
    let busy = app.is_busy(Page::Diagnostics);
    let mut action = Action::None;
    ui.horizontal(|ui| {
        if primary_button(ui, "Run Diagnostics", !busy) {
            action = Action::Diagnose;
        }
        if busy {
            loading(ui, "the whole system, this takes a little while");
        }
    });
    if let Some((area, error)) = &app.state.last_error {
        ui.label(RichText::new(format!("{area}: {error}")).color(BAD));
    }
    ui.add_space(14.0);

    match &app.state.findings {
        None => section(ui, "Results", |ui| {
            ui.label(note("Press Run Diagnostics to check the system."));
        }),
        Some(findings) if findings.is_empty() => section(ui, "Results", |ui| {
            ui.label(RichText::new("No issues were found in the data that was read.").color(OK));
        }),
        Some(findings) => section(ui, "Results", |ui| {
            let problems = findings
                .iter()
                .any(|finding| finding.severity != Severity::Info);
            if !problems {
                ui.label(
                    RichText::new(
                        "No warnings or notices in the data that was read. The lines below are gaps, not problems.",
                    )
                    .color(OK),
                );
                ui.add_space(8.0);
            }
            for finding in findings {
                finding_row(ui, finding);
            }
        }),
    }
    action
}

fn finding_row(ui: &mut Ui, finding: &Finding) {
    let (text, color) = match finding.severity {
        Severity::Warning => ("Warning", BAD),
        Severity::Notice => ("Notice", WARN),
        Severity::Info => ("Info", TEXT_SOFT),
    };
    ui.horizontal_wrapped(|ui| {
        pill(ui, text, color);
        ui.label(caption(finding.area.clone()));
        ui.label(RichText::new(finding.message.clone()).color(TEXT));
    });
    ui.add_space(6.0);
}

fn reports(app: &SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Reports",
        "Save everything SysScope can read to a file. Nothing is sent anywhere.",
    );
    let busy = app.is_busy(Page::Reports);
    let mut action = Action::None;
    ui.columns(2, |columns| {
        section(&mut columns[0], "JSON", |ui| {
            ui.label(note(
                "Every value read, with its status. Made for other tools.",
            ));
            ui.add_space(14.0);
            if primary_button(ui, "Save JSON Report", !busy) {
                action = Action::Report(Format::Json);
            }
        });
        section(&mut columns[1], "HTML", |ui| {
            ui.label(note(
                "The same report as a page you can open in any browser.",
            ));
            ui.add_space(14.0);
            if primary_button(ui, "Save HTML Report", !busy) {
                action = Action::Report(Format::Html);
            }
        });
    });
    ui.add_space(14.0);

    section(ui, "Last Save", |ui| {
        if busy {
            loading(ui, "the whole system to write the report");
        }
        match &app.state.report_message {
            None => {
                ui.label(note("Reports are saved in Documents\\SysScope."));
            }
            Some(Ok(path)) => {
                ui.label(RichText::new(format!("Saved {}", path.display())).color(OK));
            }
            Some(Err(error)) => {
                ui.label(RichText::new(format!("Could not save the report: {error}")).color(BAD));
            }
        }
        ui.add_space(10.0);
        ui.label(caption(
            "Reports leave out serial numbers and host names. Your user folder path is written as %USERPROFILE%.",
        ));
    });
    action
}

fn settings(app: &mut SysScopeApp, ui: &mut Ui) -> Action {
    page_heading(
        ui,
        "Settings",
        "Stored in your app data folder. Nothing is sent anywhere.",
    );
    section(ui, "Live Readings", |ui| {
        ui.add(
            egui::Slider::new(&mut app.draft.refresh_secs, 1..=10)
                .text("Seconds Between Live Readings"),
        );
        ui.add(
            egui::Slider::new(&mut app.draft.history_len, 30..=600)
                .text("Readings Kept for the Graphs"),
        );
    });
    ui.add_space(14.0);
    section(ui, "Display", |ui| {
        ui.checkbox(
            &mut app.draft.show_unavailable,
            "Show the Reason When a Value Is Not Available",
        );
    });
    ui.add_space(14.0);
    let mut action = Action::None;
    ui.horizontal(|ui| {
        if primary_button(ui, "Save", true) {
            action = Action::SaveSettings;
        }
        if let Some(message) = &app.settings_message {
            ui.label(note(message.clone()));
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(location: StartupLocation, name: &str) -> StartupEntry {
        StartupEntry {
            name: name.to_string(),
            location,
            command: String::new(),
            program_path: None,
            publisher: Field::available("Example".to_string()),
        }
    }

    #[test]
    fn every_page_is_in_exactly_one_group() {
        let pages = [
            Page::Dashboard,
            Page::Hardware,
            Page::Storage,
            Page::Startup,
            Page::Drivers,
            Page::Optimize,
            Page::Diagnostics,
            Page::Reports,
            Page::Settings,
        ];
        for page in pages {
            let count = GROUPS
                .iter()
                .flat_map(|(_, members)| members.iter())
                .filter(|member| **member == page)
                .count();
            assert_eq!(count, 1, "{} is in {count} groups", page.title());
        }
    }

    #[test]
    fn share_is_zero_when_the_total_is_unknown() {
        assert_eq!(share(5, 0), 0.0);
        assert_eq!(share(1, 4), 0.25);
    }

    #[test]
    fn the_first_pressed_action_wins() {
        assert!(matches!(
            pick(Action::None, Action::TrimMemory),
            Action::TrimMemory
        ));
        assert!(matches!(
            pick(Action::BoostCpu, Action::TrimMemory),
            Action::BoostCpu
        ));
        assert!(matches!(pick(Action::None, Action::None), Action::None));
    }

    #[test]
    fn a_sentence_starts_with_a_capital() {
        assert_eq!(
            sentence("waiting for a second reading"),
            "Waiting for a second reading"
        );
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn counts_use_the_singular_for_one() {
        assert_eq!(counted(1, "File", "Files"), "1 File");
        assert_eq!(counted(0, "File", "Files"), "0 Files");
        assert_eq!(counted(3, "File", "Files"), "3 Files");
    }

    #[test]
    fn missing_values_show_the_reason_only_when_asked() {
        assert_eq!(unavailable_text("no reason", true), "no reason");
        assert_eq!(unavailable_text("no reason", false), "not available");
    }

    #[test]
    fn as_text_keeps_missing_and_failed_values_apart() {
        assert_eq!(
            as_text(&Field::available(2_u64), |n| format!("{n} GB")),
            Field::available("2 GB".to_string())
        );
        assert_eq!(
            as_text(&Field::<u64>::unavailable("none"), |n| format!("{n}")),
            Field::unavailable("none")
        );
        assert_eq!(
            as_text(&Field::<u64>::failed("boom"), |n| format!("{n}")),
            Field::failed("boom")
        );
    }

    #[test]
    fn filesystem_text_shows_the_reason_when_asked() {
        let missing = Field::unavailable("no filesystem reported");
        assert_eq!(
            filesystem_text(&missing, true),
            "File system not available (no filesystem reported)"
        );
        assert_eq!(
            filesystem_text(&missing, false),
            "File system not available"
        );
        assert_eq!(
            filesystem_text(&Field::available("NTFS".to_string()), true),
            "NTFS"
        );
        assert_eq!(
            filesystem_text(&Field::failed("boom"), false),
            "Could not read: boom"
        );
    }

    #[test]
    fn a_run_entry_has_a_switch_only_when_its_state_is_known() {
        let mut states = HashMap::new();
        states.insert("OneDrive".to_string(), false);
        let known = Ok(states);
        let run = entry(StartupLocation::RegistryCurrentUser, "OneDrive");
        assert_eq!(switch_for(&run, Some(&known)), Switch::Toggle(false));

        let runs_once = entry(StartupLocation::RegistryCurrentUser, "Setup");
        assert_eq!(
            switch_for(&runs_once, Some(&known)),
            Switch::Fixed("Runs once, then removed")
        );
        assert_eq!(
            switch_for(&run, Some(&Err("denied".to_string()))),
            Switch::Fixed("Switch state could not be read")
        );
        assert_eq!(
            switch_for(&run, None),
            Switch::Fixed("Reading switch state")
        );
    }

    #[test]
    fn entries_that_cannot_be_switched_here_say_why() {
        let all_users = entry(StartupLocation::RegistryLocalMachine, "Tool");
        assert_eq!(
            switch_for(&all_users, None),
            Switch::Fixed("Needs an administrator")
        );
        let folder = entry(StartupLocation::StartupFolderCurrentUser, "Shortcut");
        assert_eq!(
            switch_for(&folder, None),
            Switch::Fixed("Startup folder items are not switched here")
        );
    }

    #[test]
    fn each_startup_location_has_its_own_label() {
        let labels = [
            location_text(StartupLocation::RegistryCurrentUser),
            location_text(StartupLocation::RegistryLocalMachine),
            location_text(StartupLocation::StartupFolderCurrentUser),
            location_text(StartupLocation::StartupFolderAllUsers),
        ];
        for (index, label) in labels.iter().enumerate() {
            assert!(!labels[..index].contains(label), "{label} is repeated");
        }
    }

    #[test]
    fn a_clean_that_removed_nothing_says_so() {
        let report = JunkReport {
            removed_files: 0,
            freed_bytes: 0,
            locked: 0,
        };
        let (headline, detail) = junk_result(&report);
        assert_eq!(headline, "Nothing Was Removed");
        assert_eq!(detail, "Freed 0 MB.");
    }

    #[test]
    fn a_clean_reports_what_it_skipped() {
        let report = JunkReport {
            removed_files: 4,
            freed_bytes: 3 * 1024 * 1024,
            locked: 1,
        };
        let (headline, detail) = junk_result(&report);
        assert_eq!(headline, "Removed 4 Files");
        assert_eq!(
            detail,
            "Freed 3 MB. Skipped 1 file that could not be removed, such as files Windows had in use."
        );
    }

    #[test]
    fn a_failed_filesystem_says_it_could_not_be_read() {
        let volume = Volume {
            mount: "D:\\".to_string(),
            filesystem: Field::failed("boom"),
            total_bytes: 10,
            available_bytes: 5,
            removable: false,
        };
        assert_eq!(
            filesystem_text(&volume.filesystem, false),
            "Could not read: boom"
        );
    }

    #[test]
    fn the_memory_trim_counts_name_each_group() {
        assert_eq!(
            trim_counts_text(1, 0, 2),
            "1 program trimmed. 0 programs could not be trimmed. 2 programs left alone because Windows protects them, another user owns them, or SysScope could not open them. Nothing was closed."
        );
    }

    #[test]
    fn slot_text_falls_back_to_a_title() {
        assert_eq!(slot_text(&Field::unavailable("x")), "Memory Slot");
        assert_eq!(slot_text(&Field::available("DIMM 1".to_string())), "DIMM 1");
    }
}
