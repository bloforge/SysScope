//! Background work for the window. The window never waits on any of it. Each job sends its
//! result back over a channel, and the job wakes the window when it's done.

use crate::collectors::{self, hardware, startup, storage, system};
use crate::diagnostics::{self, Finding};
use crate::model::{DriveHealth, Driver, Field, Hardware, Live, Snapshot, StartupEntry, Volume};
use crate::reports::{self, Format};
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

pub enum Event {
    Live {
        live: Live,
        volumes: Option<Field<Vec<Volume>>>,
    },
    Hardware(Hardware),
    DriveHealth(Field<Vec<DriveHealth>>),
    Startup(Field<Vec<StartupEntry>>),
    Drivers(Field<Vec<Driver>>),
    Diagnosis {
        snapshot: Box<Snapshot>,
        findings: Vec<Finding>,
    },
    Report(Result<PathBuf, String>),
    Failed {
        area: &'static str,
        error: String,
    },
}

/// Sends events to the window and asks egui to draw a frame for each one.
#[derive(Clone)]
pub struct Reporter {
    events: Sender<Event>,
    ctx: egui::Context,
}

impl Reporter {
    pub fn new(events: Sender<Event>, ctx: egui::Context) -> Self {
        Self { events, ctx }
    }

    fn send(&self, event: Event) {
        let _ = self.events.send(event);
        self.ctx.request_repaint();
    }
}

/// Reads live numbers about once a second, until the window closes. The interval is read on
/// each loop, so a change in settings takes effect without a restart.
pub fn start_live(report: Reporter, interval_secs: Arc<AtomicU64>) {
    thread::spawn(move || {
        let mut sampler = match system::LiveSampler::new() {
            Ok(sampler) => sampler,
            Err(err) => {
                report.send(Event::Failed {
                    area: "live",
                    error: format!("{err:#}"),
                });
                return;
            }
        };
        let mut tick: u64 = 0;
        loop {
            let live = sampler.sample();
            // Drive space changes slowly, so it's read every fifth tick.
            let volumes = tick.is_multiple_of(5).then(|| sampler.volumes());
            report.send(Event::Live { live, volumes });
            tick += 1;
            thread::sleep(Duration::from_secs(
                interval_secs.load(Ordering::Relaxed).max(1),
            ));
        }
    });
}

pub fn load_hardware(report: Reporter) {
    thread::spawn(move || report.send(Event::Hardware(hardware::collect())));
}

pub fn load_drive_health(report: Reporter) {
    thread::spawn(move || report.send(Event::DriveHealth(storage::collect().drive_health)));
}

pub fn load_startup(report: Reporter) {
    thread::spawn(move || report.send(Event::Startup(startup::collect())));
}

pub fn load_drivers(report: Reporter) {
    thread::spawn(move || report.send(Event::Drivers(crate::collectors::drivers::collect())));
}

/// Collects everything and runs the diagnostics. This is the slow one.
pub fn run_diagnosis(report: Reporter) {
    thread::spawn(move || match collectors::collect_snapshot() {
        Ok(snapshot) => {
            let findings = diagnostics::run(&snapshot);
            report.send(Event::Diagnosis {
                snapshot: Box::new(snapshot),
                findings,
            });
        }
        Err(err) => report.send(Event::Failed {
            area: "diagnostics",
            error: format!("{err:#}"),
        }),
    });
}

pub fn export_report(report: Reporter, format: Format, dir: PathBuf) {
    thread::spawn(move || {
        let result = reports::export(format, &dir).map_err(|err| format!("{err:#}"));
        report.send(Event::Report(result));
    });
}
