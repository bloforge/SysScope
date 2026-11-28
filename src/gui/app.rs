//! The window: a sidebar with the pages, a top banner, and the state every page reads. Pages
//! only draw what this state holds. All slow work runs in `worker`.

use super::pages::{self, Page};
use super::theme;
use super::worker::{self, Event, Reporter};
use crate::collectors::system;
use crate::config::{self, Settings};
use crate::diagnostics::Finding;
use crate::model::{
    DriveHealth, Driver, Field, Hardware, Live, Os, Snapshot, StartupEntry, Volume,
};
use crate::reports::Format;
use eframe::egui::{self, Align2, RichText};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

const STAR_URL: &str = "https://github.com/bloforge/sysscope?utm_source=theactualapp";
const PROJECT_URL: &str = env!("CARGO_PKG_REPOSITORY");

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
    pub drivers: Option<Field<Vec<Driver>>>,
    pub findings: Option<Vec<Finding>>,
    pub last_snapshot: Option<Box<Snapshot>>,
    pub report_message: Option<Result<PathBuf, String>>,
    pub last_error: Option<(String, String)>,
    pub last_live: Option<Instant>,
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
                drivers: None,
                findings: None,
                last_snapshot: None,
                report_message: None,
                last_error: None,
                last_live: None,
            },
            page: Page::Dashboard,
            draft: settings.clone(),
            settings,
            settings_path,
            settings_message: None,
            show_about: false,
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

    pub fn is_busy(&self, page: Page) -> bool {
        match page {
            Page::Hardware => self.busy.hardware,
            Page::Storage => self.busy.drive_health,
            Page::Startup => self.busy.startup,
            Page::Drivers => self.busy.drivers,
            Page::Diagnostics => self.busy.diagnosis,
            Page::Reports => self.busy.report,
            _ => false,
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
                    self.state.last_live = Some(Instant::now());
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
                Event::Failed { area, error } => {
                    self.busy.diagnosis = false;
                    self.busy.report = false;
                    self.state.last_error = Some((area.to_string(), error));
                }
            }
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(16.0);
        ui.label(RichText::new("SysScope").size(20.0).strong());
        ui.label(
            RichText::new("read only, nothing is changed")
                .color(theme::GREY)
                .small(),
        );
        ui.add_space(22.0);
        for (group, group_pages) in pages::GROUPS {
            ui.label(
                RichText::new(group.to_uppercase())
                    .color(theme::GREY)
                    .size(11.0),
            );
            ui.add_space(4.0);
            for &page in group_pages {
                self.nav_item(ui, page);
            }
            ui.add_space(16.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            if ui.button("about").clicked() {
                self.show_about = true;
            }
            ui.add_space(10.0);
            self.status_line(ui);
        });
    }

    /// One row of the sidebar. The selected page gets a filled row and a blue edge.
    fn nav_item(&mut self, ui: &mut egui::Ui, page: Page) {
        let selected = self.page == page;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, 6.0, theme::SURFACE);
            let edge = egui::Rect::from_min_size(
                rect.left_top() + egui::vec2(0.0, 8.0),
                egui::vec2(3.0, rect.height() - 16.0),
            );
            painter.rect_filled(edge, 2.0, theme::BLUE);
        } else if response.hovered() {
            painter.rect_filled(rect, 6.0, theme::HOVER);
        }
        let color = if selected { theme::TEXT } else { theme::MUTED };
        painter.text(
            rect.left_center() + egui::vec2(14.0, 0.0),
            Align2::LEFT_CENTER,
            page.title(),
            egui::FontId::proportional(14.0),
            color,
        );
        if self.is_busy(page) {
            let spinner_at = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 16.0, rect.center().y),
                egui::vec2(12.0, 12.0),
            );
            egui::Spinner::new().size(12.0).paint_at(ui, spinner_at);
        }

        if response.clicked() {
            self.page = page;
            self.reload(page);
        }
    }

    fn status_line(&self, ui: &mut egui::Ui) {
        let live = self
            .state
            .last_live
            .map(|at| at.elapsed() < Duration::from_secs(4))
            .unwrap_or(false);
        let (text, color) = if live {
            ("live", theme::GREEN)
        } else {
            ("waiting for readings", theme::AMBER)
        };
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.5, color);
            ui.label(RichText::new(text).color(theme::MUTED).small());
        });
    }

    fn banner(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("please star the repo!")
                    .color(theme::AMBER)
                    .small(),
            );
            ui.hyperlink_to(RichText::new("repo").small(), STAR_URL);
        });
    }

    fn about(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        egui::Window::new("about")
            .open(&mut self.show_about)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.heading("SysScope");
                ui.label("Understand your system. Know what's happening.");
                ui.add_space(6.0);
                ui.label(format!("version {}", env!("CARGO_PKG_VERSION")));
                ui.label("license: GPL-3.0-or-later");
                ui.add_space(6.0);
                ui.hyperlink_to("source code and releases", PROJECT_URL);
                ui.add_space(8.0);
                ui.label(
                    RichText::new("read only. nothing on this system is changed.")
                        .color(theme::MUTED),
                );
                ui.label(
                    RichText::new("no telemetry, no accounts, no network connections.")
                        .color(theme::MUTED),
                );
                ui.label(
                    RichText::new("SysScope is not made by or affiliated with Microsoft.")
                        .color(theme::GREY),
                );
            });
    }
}

impl eframe::App for SysScopeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        // Wake up a few times a second, so results show even when the mouse is still.
        ui.ctx().request_repaint_after(Duration::from_millis(250));

        egui::Panel::top("banner").show(ui, |ui| self.banner(ui));
        egui::Panel::left("nav")
            .exact_size(200.0)
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(24, 16))
                    .show(ui, |ui| pages::show(self, ui));
            });
        });
        let ctx = ui.ctx().clone();
        self.about(&ctx);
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
