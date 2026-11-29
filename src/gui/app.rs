//! The window: a sidebar with the pages, a top banner, and the state every page reads. Pages only
//! draw what this state holds. All slow work runs in `worker`.

use super::native;
use super::pages::{self, Page};
use super::theme::{
    self, BLACK, BUTTON_HOVER, BUTTON_PRESS, HOVER, SEAM, SELECTED, SHELL, TEXT, TEXT_SOFT, WASH,
    WASH_COOL,
};
use super::widgets::{
    caption, glow_rect, gradient, heading_text, note, primary_button, radial_glow,
    secondary_button, small_label, star_button,
};
use super::worker::{self, Event, Reporter};
use crate::collectors::system;
use crate::config::{self, Settings};
use crate::diagnostics::Finding;
use crate::feedback;
use crate::model::{
    DriveHealth, Driver, Field, Hardware, Live, Os, Snapshot, StartupEntry, Volume,
};
use crate::optimize::cpu::{self, CpuBoost};
use crate::optimize::junk::{JunkReport, JunkScan};
use crate::optimize::memory::MemoryReport;
use crate::reports::Format;
use eframe::egui::{self, Align2, Color32, FontId, Frame, Margin, Rect, RichText, Sense, Vec2};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const STAR_URL: &str = "https://github.com/bloforge/sysscope";
const PROJECT_URL: &str = env!("CARGO_PKG_REPOSITORY");
/// The thin rule above the title bar, and the title bar itself.
const RULE_HEIGHT: f32 = 2.0;
const TITLE_BAR_HEIGHT: f32 = 40.0;
const WINDOW_BUTTON_SIZE: Vec2 = Vec2::new(46.0, 40.0);

/// Everything the pages show. A page that hasn't loaded yet shows its own loading state.
pub struct State {
    pub live: Option<Live>,
    pub cpu_history: VecDeque<f32>,
    pub memory_history: VecDeque<f32>,
    pub volumes: Field<Vec<Volume>>,
    pub os: Os,
    pub hardware: Option<Hardware>,
    pub drive_health: Option<Field<Vec<DriveHealth>>>,
    pub startup: Option<Field<Vec<StartupEntry>>>,
    /// Whether each of this user's Run entries is on, or why the states could not be read.
    pub startup_states: Option<Result<HashMap<String, bool>, String>>,
    pub drivers: Option<Field<Vec<Driver>>>,
    pub findings: Option<Vec<Finding>>,
    pub last_snapshot: Option<Box<Snapshot>>,
    pub report_message: Option<Result<PathBuf, String>>,
    pub last_error: Option<(String, String)>,
    pub memory_report: Option<Result<MemoryReport, String>>,
    pub junk_scan: Option<JunkScan>,
    pub junk_report: Option<JunkReport>,
    /// The CPU boost in effect, if any. Its priorities are put back on Undo or when the window closes.
    pub cpu_active: CpuBoost,
    pub cpu_message: Option<String>,
}

pub struct SysScopeApp {
    pub state: State,
    pub page: Page,
    pub settings: Settings,
    pub settings_path: PathBuf,
    /// Settings edited on the settings page, applied when saved.
    pub draft: Settings,
    pub settings_message: Option<String>,
    pub show_about: bool,
    /// True once the person has pressed "clean" once. A second press is what removes files.
    pub junk_confirm: bool,
    /// The stars picked on the first-run note, from 0 (none picked) to 5.
    pub welcome_stars: u8,
    /// Where the window was before it was maximized. Set while the window is maximized.
    pub restore_rect: Option<egui::Rect>,
    pub interval: Arc<AtomicU64>,
    events: Receiver<Event>,
    reporter: Reporter,
    busy: BusyFlags,
}

#[derive(Default)]
pub struct BusyFlags {
    pub hardware: bool,
    pub drive_health: bool,
    pub startup: bool,
    pub drivers: bool,
    pub diagnosis: bool,
    pub report: bool,
    pub memory: bool,
    pub junk: bool,
    pub cpu: bool,
}

impl BusyFlags {
    /// A job that fails with no result of its own still has to free its flag, or its button and
    /// the sidebar spinner stay on until the window is restarted. The names are the worker's.
    fn clear_failed(&mut self, area: &str) {
        match area {
            "hardware" => self.hardware = false,
            "diagnostics" => self.diagnosis = false,
            "junk scan" | "junk clean" => self.junk = false,
            "cpu restore" => self.cpu = false,
            _ => {}
        }
    }
}

impl SysScopeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let settings_path = config::default_path();
        let settings = config::load(&settings_path);
        let (tx, rx) = mpsc::channel();
        let reporter = Reporter::new(tx, cc.egui_ctx.clone());
        let interval = Arc::new(AtomicU64::new(settings.refresh_secs));
        worker::start_live(reporter.clone(), interval.clone());

        let mut app = Self {
            state: State {
                live: None,
                cpu_history: VecDeque::new(),
                memory_history: VecDeque::new(),
                volumes: Field::unavailable("reading the drives"),
                os: system::os(),
                hardware: None,
                drive_health: None,
                startup: None,
                startup_states: None,
                drivers: None,
                findings: None,
                last_snapshot: None,
                report_message: None,
                last_error: None,
                memory_report: None,
                junk_scan: None,
                junk_report: None,
                cpu_active: CpuBoost::default(),
                cpu_message: None,
            },
            page: Page::Dashboard,
            draft: settings.clone(),
            settings,
            settings_path,
            settings_message: None,
            show_about: false,
            junk_confirm: false,
            welcome_stars: 0,
            restore_rect: None,
            interval,
            events: rx,
            reporter,
            busy: BusyFlags::default(),
        };
        app.load_inspectors();
        app
    }

    /// Starts the background reads for the inspector pages.
    fn load_inspectors(&mut self) {
        self.busy.hardware = true;
        worker::load_hardware(self.reporter.clone());
        self.busy.drive_health = true;
        worker::load_drive_health(self.reporter.clone());
        self.busy.startup = true;
        worker::load_startup(self.reporter.clone());
        self.busy.drivers = true;
        worker::load_drivers(self.reporter.clone());
    }

    pub fn start_diagnosis(&mut self) {
        if !self.busy.diagnosis {
            self.busy.diagnosis = true;
            worker::run_diagnosis(self.reporter.clone());
        }
    }

    pub fn start_report(&mut self, format: Format) {
        if !self.busy.report {
            self.busy.report = true;
            let dir = report_dir();
            worker::export_report(self.reporter.clone(), format, dir);
        }
    }

    /// Trims the memory of running programs. Nothing is closed.
    pub fn trim_memory(&mut self) {
        if !self.busy.memory {
            self.busy.memory = true;
            worker::trim_memory(self.reporter.clone());
        }
    }

    /// Adds up the temp folder. A scan removes nothing.
    pub fn scan_junk(&mut self) {
        if !self.busy.junk {
            self.busy.junk = true;
            self.junk_confirm = false;
            worker::scan_junk(self.reporter.clone());
        }
    }

    pub fn ask_junk_confirm(&mut self) {
        self.junk_confirm = true;
    }

    pub fn cancel_junk_confirm(&mut self) {
        self.junk_confirm = false;
    }

    /// Empties the temp folder. Only called after the person has pressed confirm.
    pub fn clean_junk(&mut self) {
        if !self.busy.junk {
            self.busy.junk = true;
            self.junk_confirm = false;
            worker::clean_junk(self.reporter.clone());
        }
    }

    /// Raises the app in front and lowers background programs. Does nothing while a boost is on.
    pub fn boost_cpu(&mut self) {
        if !self.busy.cpu && !self.state.cpu_active.is_active() {
            self.busy.cpu = true;
            worker::boost_cpu(self.reporter.clone());
        }
    }

    /// Puts back every priority the CPU boost changed.
    pub fn restore_cpu(&mut self) {
        if !self.busy.cpu && self.state.cpu_active.is_active() {
            self.busy.cpu = true;
            let changes = self.state.cpu_active.changes.clone();
            worker::restore_cpu(self.reporter.clone(), changes);
        }
    }

    /// Marks the first-run note as answered, so it does not come back.
    fn finish_welcome(&mut self) {
        self.settings.welcomed = true;
        self.draft.welcomed = true;
        if let Err(err) = config::save(&self.settings_path, &self.settings) {
            self.settings_message = Some(format!("could not save: {err:#}"));
        }
    }

    /// Turns one of this user's startup entries on or off.
    pub fn set_startup_enabled(&mut self, name: String, enabled: bool) {
        worker::set_startup_enabled(self.reporter.clone(), name, enabled);
    }

    pub fn reload(&mut self, page: Page) {
        match page {
            Page::Hardware if !self.busy.hardware => {
                self.busy.hardware = true;
                self.state.hardware = None;
                worker::load_hardware(self.reporter.clone());
            }
            Page::Storage if !self.busy.drive_health => {
                self.busy.drive_health = true;
                self.state.drive_health = None;
                worker::load_drive_health(self.reporter.clone());
            }
            Page::Startup if !self.busy.startup => {
                self.busy.startup = true;
                self.state.startup = None;
                worker::load_startup(self.reporter.clone());
            }
            Page::Drivers if !self.busy.drivers => {
                self.busy.drivers = true;
                self.state.drivers = None;
                worker::load_drivers(self.reporter.clone());
            }
            _ => {}
        }
    }

    /// True while a memory trim is running. Each Optimize card asks about its own job.
    pub fn is_memory_busy(&self) -> bool {
        self.busy.memory
    }

    pub fn is_cpu_busy(&self) -> bool {
        self.busy.cpu
    }

    pub fn is_junk_busy(&self) -> bool {
        self.busy.junk
    }

    pub fn is_busy(&self, page: Page) -> bool {
        match page {
            Page::Hardware => self.busy.hardware,
            Page::Storage => self.busy.drive_health,
            Page::Startup => self.busy.startup,
            Page::Drivers => self.busy.drivers,
            Page::Diagnostics => self.busy.diagnosis,
            Page::Reports => self.busy.report,
            Page::Optimize => self.busy.memory || self.busy.junk || self.busy.cpu,
            Page::Dashboard | Page::Settings => false,
        }
    }

    pub fn save_settings(&mut self) {
        let clamped = self.draft.clone().clamped();
        match config::save(&self.settings_path, &clamped) {
            Ok(()) => {
                self.interval
                    .store(clamped.refresh_secs, std::sync::atomic::Ordering::Relaxed);
                self.settings = clamped.clone();
                self.draft = clamped;
                self.settings_message = Some("saved".to_string());
            }
            Err(err) => self.settings_message = Some(format!("could not save: {err:#}")),
        }
    }

    fn poll(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Live { live, volumes } => {
                    push_limited(
                        &mut self.state.cpu_history,
                        live.cpu_percent.value().copied(),
                        self.settings.history_len,
                    );
                    push_limited(
                        &mut self.state.memory_history,
                        Some(percent(live.memory.used_bytes, live.memory.total_bytes)),
                        self.settings.history_len,
                    );
                    if let Some(volumes) = volumes {
                        self.state.volumes = volumes;
                    }
                    self.state.live = Some(live);
                }
                Event::Hardware(hardware) => {
                    self.busy.hardware = false;
                    self.state.hardware = Some(hardware);
                }
                Event::DriveHealth(health) => {
                    self.busy.drive_health = false;
                    self.state.drive_health = Some(health);
                }
                Event::Startup(entries) => {
                    self.busy.startup = false;
                    self.state.startup = Some(entries);
                }
                Event::StartupStates(states) => {
                    self.state.startup_states = Some(states);
                }
                Event::Drivers(drivers) => {
                    self.busy.drivers = false;
                    self.state.drivers = Some(drivers);
                }
                Event::Diagnosis { snapshot, findings } => {
                    self.busy.diagnosis = false;
                    self.state.findings = Some(findings);
                    self.state.last_snapshot = Some(snapshot);
                }
                Event::Report(result) => {
                    self.busy.report = false;
                    self.state.report_message = Some(result);
                }
                Event::Memory(report) => {
                    self.busy.memory = false;
                    self.state.memory_report = Some(report);
                }
                Event::JunkScanned(scan) => {
                    self.busy.junk = false;
                    self.state.junk_scan = Some(scan);
                }
                Event::JunkCleaned(report) => {
                    self.busy.junk = false;
                    self.state.junk_report = Some(report);
                    // The folder has changed, so the last scan no longer describes it.
                    self.state.junk_scan = None;
                }
                Event::CpuBoosted(result) => {
                    self.busy.cpu = false;
                    match result {
                        Ok(boost) if boost.is_active() => {
                            self.state.cpu_message = Some(match &boost.raised {
                                Some(name) => format!(
                                    "raised {name} to above normal, and lowered {} background programs to below normal.",
                                    boost.lowered
                                ),
                                None => format!(
                                    "lowered {} background programs to below normal. No app in front was raised.",
                                    boost.lowered
                                ),
                            });
                            self.state.cpu_active = boost;
                        }
                        Ok(_) => {
                            self.state.cpu_message = Some(
                                "nothing could be boosted. Windows protects those programs."
                                    .to_string(),
                            );
                        }
                        Err(error) => {
                            self.state.cpu_message = Some(format!("could not boost: {error}"))
                        }
                    }
                }
                Event::CpuRestored(count) => {
                    self.busy.cpu = false;
                    let total = self.state.cpu_active.changes.len();
                    self.state.cpu_active = CpuBoost::default();
                    self.state.cpu_message = Some(format!(
                        "priorities put back for {count} of {total} programs. Programs that had already closed were skipped. Nothing was closed."
                    ));
                }
                Event::Failed { area, error } => {
                    self.busy.clear_failed(area);
                    self.state.last_error = Some((area.to_string(), error));
                }
            }
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        // On a short window the whole pane scrolls, so every page and About stays reachable.
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(16.0);
                ui.label(heading_text("SysScope", 24.0));
                ui.label(caption("changes only on a click"));
                ui.add_space(20.0);
                for (group, group_pages) in pages::GROUPS {
                    ui.label(small_label(group));
                    ui.add_space(6.0);
                    for &page in group_pages {
                        self.nav_item(ui, page);
                    }
                    ui.add_space(12.0);
                }
                ui.add_space(8.0);
                if secondary_button(ui, "About", true) {
                    self.show_about = true;
                }
                ui.add_space(12.0);
            });
    }

    /// One row of the sidebar. The selected page gets a lit row and a glowing white edge.
    fn nav_item(&mut self, ui: &mut egui::Ui, page: Page) {
        let selected = self.page == page;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, f32::from(theme::RADIUS_CONTROL), SELECTED);
            let bar = Rect::from_min_size(
                rect.left_top() + Vec2::new(0.0, 9.0),
                Vec2::new(3.0, rect.height() - 18.0),
            );
            glow_rect(painter, bar, 1.5, TEXT);
        } else if response.hovered() {
            painter.rect_filled(rect, f32::from(theme::RADIUS_CONTROL), HOVER);
        }
        let color = if selected { TEXT } else { TEXT_SOFT };
        painter.text(
            rect.left_center() + Vec2::new(18.0, 0.0),
            Align2::LEFT_CENTER,
            page.title(),
            FontId::proportional(14.0),
            color,
        );
        if self.is_busy(page) {
            let spinner_at = Rect::from_center_size(
                egui::pos2(rect.right() - 16.0, rect.center().y),
                Vec2::splat(12.0),
            );
            egui::Spinner::new().size(12.0).paint_at(ui, spinner_at);
        }

        if response.clicked() {
            self.page = page;
            self.reload(page);
        }
    }

    /// Fills the work area of the monitor the window is on, or puts the window back where it was.
    fn toggle_maximized(&mut self, ctx: &egui::Context) {
        if self.restore_rect.is_some() {
            self.restore_window(ctx);
        } else {
            self.maximize(ctx);
        }
    }

    /// Fills the work area, which is the desktop without the taskbar, of the monitor that holds most
    /// of the window. The window's own rectangle is kept, so restore can put it back exactly.
    fn maximize(&mut self, ctx: &egui::Context) {
        let Some(outer) = ctx.input(|input| input.viewport().outer_rect) else {
            return;
        };
        let scale = ctx.pixels_per_point();
        let window = [outer.left(), outer.top(), outer.right(), outer.bottom()].map(|v| v * scale);
        let Some([left, top, right, bottom]) = native::work_area(window) else {
            return;
        };
        self.restore_rect = Some(outer);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            left / scale,
            top / scale,
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            (right - left) / scale,
            (bottom - top) / scale,
        )));
    }

    fn restore_window(&mut self, ctx: &egui::Context) {
        let Some(rect) = self.restore_rect.take() else {
            return;
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(rect.min));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(rect.size()));
    }

    /// The window's own title bar: the name, the star link, and the minimize, maximize and close
    /// buttons. Dragging the bar moves the window, and a double click maximizes it.
    fn titlebar(&mut self, ui: &mut egui::Ui) {
        let bar = ui.max_rect();
        let maximized = self.restore_rect.is_some();
        // The window buttons sit at the right end, with the spacing between them. The drag area stops
        // short of them, because egui would otherwise start a window drag from a press on a button.
        let buttons_width = 3.0 * WINDOW_BUTTON_SIZE.x + 2.0 * ui.spacing().item_spacing.x;
        let drag_area = Rect::from_min_max(
            bar.left_top(),
            egui::pos2(bar.right() - buttons_width, bar.bottom()),
        );
        // Added first, so the links and buttons drawn after it take their own clicks.
        let drag = ui.interact(
            drag_area,
            ui.scope_id().with("titlebar"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            // A maximized window comes back to its own size when it is dragged, as Windows does.
            if maximized {
                self.restore_window(ui.ctx());
            }
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            self.toggle_maximized(ui.ctx());
        }
        ui.horizontal_centered(|ui| {
            ui.add_space(14.0);
            ui.label(heading_text("SysScope", 15.0));
            ui.add_space(12.0);
            ui.label(note("please star the repo!"));
            ui.hyperlink_to(RichText::new("repo").size(13.0).color(TEXT), STAR_URL);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if window_button(ui, WindowButton::Close) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                let maximize_kind = if maximized {
                    WindowButton::Restore
                } else {
                    WindowButton::Maximize
                };
                if window_button(ui, maximize_kind) {
                    self.toggle_maximized(ui.ctx());
                }
                if window_button(ui, WindowButton::Minimize) {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            });
        });
    }

    /// The first-run note. It fills the whole window until the person dismisses it or sends a
    /// rating. Nothing is sent until they press send, and that opens a page they submit themselves.
    fn welcome(&mut self, ui: &mut egui::Ui) {
        // Centred when the window is tall. On a short one the note scrolls, so nothing is cut off.
        let top = ((ui.available_height() - 380.0) / 2.0).max(16.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| self.welcome_card(ui, top));
    }

    fn welcome_card(&mut self, ui: &mut egui::Ui, top: f32) {
        ui.add_space(top);
        ui.vertical_centered(|ui| {
            Frame::new()
                .fill(theme::CARD)
                .stroke(egui::Stroke::new(1.0, theme::EDGE))
                .corner_radius(theme::RADIUS_CARD)
                .inner_margin(Margin::symmetric(36, 30))
                .show(ui, |ui| {
                    ui.set_width(480.0);
                    ui.vertical_centered(|ui| {
                        ui.label(heading_text("Feedback", 34.0));
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            for index in 1..=feedback::MAX_STARS {
                                if star_button(ui, index <= self.welcome_stars).clicked() {
                                    self.welcome_stars = index;
                                }
                            }
                        });
                        ui.add_space(18.0);
                        ui.label(
                            RichText::new(
                                "please star the repo if you like the project and want to show support.",
                            )
                            .size(15.0)
                            .color(TEXT),
                        );
                        ui.add_space(6.0);
                        ui.label(note(
                            "Pick a rating, then send it. Sending opens a new issue in your browser with the rating filled in. You press submit there. Nothing is sent before that.",
                        ));
                        ui.add_space(22.0);
                        ui.horizontal(|ui| {
                            if secondary_button(ui, "Star the Repo", true) {
                                ui.ctx()
                                    .open_url(egui::OpenUrl::new_tab(STAR_URL));
                            }
                            if primary_button(ui, "Send Feedback", self.welcome_stars > 0) {
                                let url = feedback::issue_url(
                                    PROJECT_URL,
                                    self.welcome_stars,
                                    env!("CARGO_PKG_VERSION"),
                                );
                                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                                self.finish_welcome();
                            }
                            if secondary_button(ui, "Dismiss", true) {
                                self.finish_welcome();
                            }
                        });
                    });
                });
        });
    }

    fn about(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        egui::Window::new("About")
            .open(&mut self.show_about)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(heading_text("SysScope", 24.0));
                ui.label(RichText::new("Understand your system. Know what's happening.").color(TEXT));
                ui.add_space(6.0);
                ui.label(caption(format!("version {}", env!("CARGO_PKG_VERSION"))));
                ui.label(caption("license: GPL-3.0-or-later"));
                ui.add_space(6.0);
                ui.hyperlink_to("source code and releases", PROJECT_URL);
                ui.add_space(10.0);
                ui.label(note(
                    "Only reads by default. Changes things only when you press a button, and each button says what it touches.",
                ));
                ui.label(note("no telemetry, no accounts, no network connections."));
                ui.label(note(
                    "Links and feedback open your browser only when you click them. Feedback is sent only when you submit that page.",
                ));
                ui.add_space(6.0);
                ui.label(caption("SysScope is not made by or affiliated with Microsoft."));
            });
    }
}

impl eframe::App for SysScopeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        // Wake up a few times a second, so results show even when the mouse is still.
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        let maximized = self.restore_rect.is_some();
        // Registered before the panels, so any control or scroll bar drawn over an edge keeps its clicks.
        resize_handles(ui, maximized);

        // The navigation pane narrows on small windows, so the page keeps its room.
        let nav_width = if ui.available_width() < 1000.0 {
            196.0
        } else {
            224.0
        };
        egui::Panel::top("rule")
            .exact_size(RULE_HEIGHT)
            .frame(Frame::new().fill(BLACK))
            .show(ui, |ui| {
                let rule = ui.max_rect();
                gradient(ui.painter(), rule, &theme::RAMP, false);
            });
        egui::Panel::top("titlebar")
            .exact_size(TITLE_BAR_HEIGHT)
            .frame(Frame::new().fill(SHELL))
            .show(ui, |ui| self.titlebar(ui));
        if self.settings.welcomed {
            egui::Panel::left("nav")
                .exact_size(nav_width)
                .frame(
                    Frame::new()
                        .fill(SHELL)
                        .inner_margin(Margin::symmetric(14, 0)),
                )
                .show(ui, |ui| self.sidebar(ui));
            egui::CentralPanel::default()
                .frame(Frame::new().fill(BLACK))
                .show(ui, |ui| {
                    // Two faint washes of white, so the black is never flat.
                    let area = ui.max_rect();
                    radial_glow(ui.painter(), area.left_top(), area.width() * 0.55, WASH);
                    radial_glow(
                        ui.painter(),
                        area.right_top(),
                        area.width() * 0.4,
                        WASH_COOL,
                    );
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            Frame::new()
                                .inner_margin(Margin::symmetric(28, 22))
                                .show(ui, |ui| pages::show(self, ui));
                        });
                });
        } else {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(BLACK))
                .show(ui, |ui| self.welcome(ui));
        }
        let ctx = ui.ctx().clone();
        self.about(&ctx);
        resize_grip(ui, maximized);
    }
}

#[derive(Clone, Copy)]
enum WindowButton {
    Minimize,
    Maximize,
    /// Two overlapping squares, shown in place of Maximize while the window fills the work area.
    Restore,
    Close,
}

/// One of the three window buttons. Returns true when it is clicked.
fn window_button(ui: &mut egui::Ui, kind: WindowButton) -> bool {
    let (rect, response) = ui.allocate_exact_size(WINDOW_BUTTON_SIZE, Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = response.hovered();
    let pressed = hovered && response.is_pointer_button_down_on();
    let (fill, ink) = match (kind, hovered, pressed) {
        // Close turns white on hover, the one strong change in the bar, and greys when pressed.
        (WindowButton::Close, _, true) => (theme::RAMP[1], BLACK),
        (WindowButton::Close, true, false) => (TEXT, BLACK),
        (_, _, true) => (BUTTON_PRESS, TEXT),
        (_, true, false) => (BUTTON_HOVER, TEXT),
        (_, false, false) => (Color32::TRANSPARENT, TEXT_SOFT),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    let centre = rect.center();
    let stroke = egui::Stroke::new(1.2, ink);
    match kind {
        WindowButton::Minimize => {
            painter.line_segment(
                [centre + Vec2::new(-5.0, 0.0), centre + Vec2::new(5.0, 0.0)],
                stroke,
            );
        }
        WindowButton::Maximize => {
            painter.rect_stroke(
                Rect::from_center_size(centre, Vec2::splat(10.0)),
                0.0,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        WindowButton::Restore => {
            // Only the edges of the back square that the front square does not cover are drawn.
            let point = |x: f32, y: f32| centre + Vec2::new(x, y);
            painter.line_segment([point(-3.0, -5.0), point(5.0, -5.0)], stroke);
            painter.line_segment([point(5.0, -5.0), point(5.0, 3.0)], stroke);
            painter.line_segment([point(5.0, 3.0), point(3.0, 3.0)], stroke);
            painter.line_segment([point(-3.0, -5.0), point(-3.0, -3.0)], stroke);
            painter.rect_stroke(
                Rect::from_min_max(point(-5.0, -3.0), point(3.0, 5.0)),
                0.0,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        WindowButton::Close => {
            painter.line_segment(
                [centre + Vec2::new(-5.0, -5.0), centre + Vec2::new(5.0, 5.0)],
                stroke,
            );
            painter.line_segment(
                [centre + Vec2::new(-5.0, 5.0), centre + Vec2::new(5.0, -5.0)],
                stroke,
            );
        }
    }
    response.clicked()
}

/// The right edge, the bottom edge, and the corner between them, since the window has no system
/// frame. Each one is a thin strip inside the window, with the resize direction and its cursor.
fn resize_areas(area: Rect) -> [(Rect, egui::ResizeDirection, egui::CursorIcon); 3] {
    let edge = 6.0;
    let corner = 16.0;
    // The right edge starts under the title bar, so it never meets the window buttons.
    let below_title_bar = area.top() + RULE_HEIGHT + TITLE_BAR_HEIGHT;
    [
        (
            Rect::from_min_max(
                egui::pos2(area.right() - edge, below_title_bar),
                egui::pos2(area.right(), area.bottom() - corner),
            ),
            egui::ResizeDirection::East,
            egui::CursorIcon::ResizeHorizontal,
        ),
        (
            Rect::from_min_max(
                egui::pos2(area.left() + corner, area.bottom() - edge),
                egui::pos2(area.right() - corner, area.bottom()),
            ),
            egui::ResizeDirection::South,
            egui::CursorIcon::ResizeVertical,
        ),
        (
            Rect::from_min_max(
                egui::pos2(area.right() - corner, area.bottom() - corner),
                area.right_bottom(),
            ),
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeNwSe,
        ),
    ]
}

/// Makes the edges and the corner start a resize. Nothing resizes while the window is maximized.
fn resize_handles(ui: &mut egui::Ui, maximized: bool) {
    if maximized {
        return;
    }
    for (index, (rect, direction, cursor)) in resize_areas(ui.max_rect()).into_iter().enumerate() {
        let response = ui.interact(rect, ui.scope_id().with(("resize", index)), Sense::drag());
        if response.hovered() {
            ui.ctx().set_cursor_icon(cursor);
        }
        if response.drag_started() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }
}

/// A small grip in the bottom right corner. Drawn last, so the panels do not cover it.
fn resize_grip(ui: &egui::Ui, maximized: bool) {
    if maximized {
        return;
    }
    let area = ui.max_rect();
    let painter = ui.painter();
    for offset in [4.0, 9.0] {
        painter.line_segment(
            [
                area.right_bottom() - Vec2::new(offset, 2.0),
                area.right_bottom() - Vec2::new(2.0, offset),
            ],
            egui::Stroke::new(1.0, SEAM),
        );
    }
}

impl Drop for SysScopeApp {
    /// A boost must not outlive the window. Background programs go back to normal on close.
    fn drop(&mut self) {
        if self.state.cpu_active.is_active() {
            cpu::restore(&self.state.cpu_active.changes);
        }
    }
}

fn push_limited(history: &mut VecDeque<f32>, value: Option<f32>, limit: usize) {
    if let Some(value) = value {
        history.push_back(value);
        while history.len() > limit {
            history.pop_front();
        }
    }
}

fn percent(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (used as f64 / total as f64 * 100.0) as f32
    }
}

/// Reports go to `Documents\SysScope` in the user's profile, which is easy to find and open.
fn report_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Documents").join("SysScope")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_job_frees_its_own_busy_flag() {
        let mut busy = BusyFlags {
            hardware: true,
            diagnosis: true,
            junk: true,
            cpu: true,
            ..Default::default()
        };
        busy.clear_failed("hardware");
        busy.clear_failed("diagnostics");
        busy.clear_failed("junk clean");
        busy.clear_failed("cpu restore");
        assert!(!busy.hardware && !busy.diagnosis && !busy.junk && !busy.cpu);
    }

    #[test]
    fn an_unknown_failure_leaves_the_flags_alone() {
        let mut busy = BusyFlags {
            memory: true,
            ..Default::default()
        };
        busy.clear_failed("live");
        assert!(busy.memory);
    }

    #[test]
    fn history_keeps_only_the_newest_readings() {
        let mut history = VecDeque::new();
        for value in [1.0, 2.0, 3.0, 4.0] {
            push_limited(&mut history, Some(value), 3);
        }
        push_limited(&mut history, None, 3);
        assert_eq!(history, VecDeque::from([2.0, 3.0, 4.0]));
    }

    #[test]
    fn percent_of_an_empty_total_is_zero() {
        assert_eq!(percent(5, 0), 0.0);
        assert_eq!(percent(50, 200), 25.0);
    }
}
