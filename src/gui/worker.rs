//! Background work for the window. The window never waits on any of it. Each job sends its
//! result back over a channel, and the job wakes the window when it's done. A job that panics
//! sends a failure back instead, so the window does not wait for a result that never comes.

use crate::collectors::{self, drivers, hardware, startup, storage, system};
use crate::diagnostics::{self, Finding};
use crate::model::{DriveHealth, Driver, Field, Hardware, Live, Snapshot, StartupEntry, Volume};
use crate::optimize::cpu::{self, Change, CpuBoost};
use crate::optimize::junk::{self, JunkReport, JunkScan};
use crate::optimize::memory::{self, MemoryReport};
use crate::optimize::startup as startup_toggle;
use crate::reports::{self, Format};
use eframe::egui;
use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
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
    /// Whether each of this user's Run entries is on. Errors show on the Startup page.
    StartupStates(Result<HashMap<String, bool>, String>),
    Drivers(Field<Vec<Driver>>),
    Diagnosis {
        snapshot: Box<Snapshot>,
        findings: Vec<Finding>,
    },
    Report(Result<PathBuf, String>),
    Memory(Result<MemoryReport, String>),
    CpuBoosted(Result<CpuBoost, String>),
    CpuRestored(usize),
    JunkScanned(JunkScan),
    JunkCleaned(JunkReport),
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

    /// False when the window has closed, so nothing will read the event.
    fn send(&self, event: Event) -> bool {
        let delivered = self.events.send(event).is_ok();
        self.ctx.request_repaint();
        delivered
    }
}

/// Runs a job on its own named thread. When the job panics, `on_panic` turns the message into the
/// event the window is waiting for.
fn spawn_job<F, P>(report: Reporter, area: &'static str, on_panic: P, job: F)
where
    F: FnOnce(&Reporter) + Send + 'static,
    P: FnOnce(String) -> Event + Send + 'static,
{
    let fallback = report.clone();
    let spawned = thread::Builder::new()
        .name(format!("sysscope {area}"))
        .spawn(move || {
            if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| job(&report))) {
                let error = format!("stopped unexpectedly: {}", panic_text(payload.as_ref()));
                report.send(on_panic(error));
            }
        });
    if let Err(err) = spawned {
        fallback.send(Event::Failed {
            area,
            error: format!("could not start: {err}"),
        });
    }
}

/// The event for a job that has no result type that can carry an error.
fn failed(area: &'static str) -> impl FnOnce(String) -> Event + Send + 'static {
    move |error| Event::Failed { area, error }
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(text) = payload.downcast_ref::<&str>() {
        text
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text
    } else {
        "no details were given"
    }
}

/// Reads live numbers about once a second, until the window closes. The interval is read on
/// each loop, so a change in settings takes effect without a restart.
pub fn start_live(report: Reporter, interval_secs: Arc<AtomicU64>) {
    spawn_job(report, "live", failed("live"), move |report| {
        sample_until_closed(report, &interval_secs);
    });
}

fn sample_until_closed(report: &Reporter, interval_secs: &AtomicU64) {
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
        if !report.send(Event::Live { live, volumes }) {
            return;
        }
        tick += 1;
        thread::sleep(Duration::from_secs(
            interval_secs.load(Ordering::Relaxed).max(1),
        ));
    }
}

pub fn load_hardware(report: Reporter) {
    spawn_job(report, "hardware", failed("hardware"), |report| {
        report.send(Event::Hardware(hardware::collect()));
    });
}

pub fn load_drive_health(report: Reporter) {
    spawn_job(
        report,
        "drive health",
        |error| Event::DriveHealth(Field::failed(error)),
        |report| {
            report.send(Event::DriveHealth(storage::collect().drive_health));
        },
    );
}

pub fn load_startup(report: Reporter) {
    let states = report.clone();
    spawn_job(
        report,
        "startup",
        |error| Event::Startup(Field::failed(error)),
        |report| {
            report.send(Event::Startup(startup::collect()));
        },
    );
    spawn_job(
        states,
        "startup switches",
        |error| Event::StartupStates(Err(error)),
        |report| {
            report.send(Event::StartupStates(startup_toggle::user_states()));
        },
    );
}

/// Turns one of this user's startup entries on or off, then reads the states again.
pub fn set_startup_enabled(report: Reporter, name: String, enabled: bool) {
    spawn_job(
        report,
        "startup switch",
        |error| Event::StartupStates(Err(error)),
        move |report| {
            let result = startup_toggle::set_enabled(&name, enabled)
                .and_then(|()| startup_toggle::user_states());
            report.send(Event::StartupStates(result));
        },
    );
}

pub fn load_drivers(report: Reporter) {
    spawn_job(
        report,
        "drivers",
        |error| Event::Drivers(Field::failed(error)),
        |report| {
            report.send(Event::Drivers(drivers::collect()));
        },
    );
}

/// Collects everything and runs the diagnostics. This is the slow one.
pub fn run_diagnosis(report: Reporter) {
    spawn_job(report, "diagnostics", failed("diagnostics"), |report| {
        match collectors::collect_snapshot() {
            Ok(snapshot) => {
                let findings = diagnostics::run(&snapshot);
                report.send(Event::Diagnosis {
                    snapshot: Box::new(snapshot),
                    findings,
                });
            }
            Err(err) => {
                report.send(Event::Failed {
                    area: "diagnostics",
                    error: format!("{err:#}"),
                });
            }
        }
    });
}

pub fn export_report(report: Reporter, format: Format, dir: PathBuf) {
    spawn_job(
        report,
        "report",
        |error| Event::Report(Err(error)),
        move |report| {
            let result = reports::export(format, &dir).map_err(|err| format!("{err:#}"));
            report.send(Event::Report(result));
        },
    );
}

/// Raises the app in front and lowers background programs.
pub fn boost_cpu(report: Reporter) {
    spawn_job(
        report,
        "cpu boost",
        |error| Event::CpuBoosted(Err(error)),
        |report| {
            let result = cpu::boost();
            let changes = result
                .as_ref()
                .map(|boost| boost.changes.clone())
                .unwrap_or_default();
            if !report.send(Event::CpuBoosted(result)) {
                // The window closed before the result arrived, so nothing else will undo the boost.
                cpu::restore(&changes);
            }
        },
    );
}

/// Puts back the priorities a CPU boost changed.
pub fn restore_cpu(report: Reporter, changes: Vec<Change>) {
    spawn_job(
        report,
        "cpu restore",
        failed("cpu restore"),
        move |report| {
            report.send(Event::CpuRestored(cpu::restore(&changes)));
        },
    );
}

/// Trims the memory of running programs. Nothing is closed.
pub fn trim_memory(report: Reporter) {
    spawn_job(
        report,
        "memory",
        |error| Event::Memory(Err(error)),
        |report| {
            report.send(Event::Memory(memory::trim_working_sets()));
        },
    );
}

/// Adds up the user's temp folder without changing it.
pub fn scan_junk(report: Reporter) {
    spawn_job(report, "junk scan", failed("junk scan"), |report| {
        report.send(Event::JunkScanned(junk::scan(&junk::temp_folder())));
    });
}

/// Removes what it can from the user's temp folder. Only ever runs after the person confirms.
pub fn clean_junk(report: Reporter) {
    spawn_job(report, "junk clean", failed("junk clean"), |report| {
        report.send(Event::JunkCleaned(junk::clean(&junk::temp_folder())));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn a_panicking_job_sends_its_failure_back() {
        let (tx, rx) = mpsc::channel();
        let report = Reporter::new(tx, egui::Context::default());
        spawn_job(
            report,
            "test",
            |error| Event::Failed {
                area: "test",
                error,
            },
            |_| panic!("boom"),
        );
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Event::Failed { area, error }) => {
                assert_eq!(area, "test");
                assert!(error.contains("boom"));
            }
            _ => panic!("expected a failure event"),
        }
    }

    #[test]
    fn sending_after_the_window_closes_says_so() {
        let (tx, rx) = mpsc::channel();
        drop(rx);
        let report = Reporter::new(tx, egui::Context::default());
        assert!(!report.send(Event::Failed {
            area: "test",
            error: String::new(),
        }));
    }
}
