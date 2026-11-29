//! Trims the memory that running programs are not using. Windows moves those pages out of RAM,
//! into the page file or the standby list. Nothing is closed. A program that needs one of those
//! pages again loads it back from disk, so its next use can be a little slower.

use super::cpu;
use sysinfo::{ProcessesToUpdate, System};

#[cfg(windows)]
use super::{PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA, ProcessHandle};
#[cfg(windows)]
use std::ffi::c_void;

/// What a trim did: how much memory "in use" dropped, and what happened to each program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryReport {
    pub used_before: u64,
    pub used_after: u64,
    pub trimmed: usize,
    /// Programs left alone on purpose, or that Windows would not let SysScope open.
    pub left_alone: usize,
    /// Programs SysScope could open, but Windows did not trim.
    pub failed: usize,
}

impl MemoryReport {
    /// Bytes that left "in use". Zero when the figure did not drop.
    pub fn freed(&self) -> u64 {
        self.used_before.saturating_sub(self.used_after)
    }
}

/// What happened to one program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Trimmed,
    /// Protected, or access was refused.
    Skipped,
    Failed,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Tally {
    trimmed: usize,
    skipped: usize,
    failed: usize,
}

impl Tally {
    fn add(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Trimmed => self.trimmed += 1,
            Outcome::Skipped => self.skipped += 1,
            Outcome::Failed => self.failed += 1,
        }
    }
}

/// Trims every program this user can open, except SysScope itself. Programs that Windows protects,
/// and programs owned by other users, are left alone and counted.
pub fn trim_working_sets() -> Result<MemoryReport, String> {
    let mut sys = System::new().map_err(|err| format!("could not read memory: {err}"))?;
    sys.refresh_memory();
    let used_before = sys.used_memory();
    let _ = sys.refresh_processes(ProcessesToUpdate::All, true);

    let own = std::process::id();
    let mut tally = Tally::default();
    for (pid, process) in sys.processes() {
        let id = pid.as_u32();
        // Pids 0 and 4 belong to the kernel and the system process. They are not programs.
        if id == own || id <= 4 {
            continue;
        }
        let outcome = if cpu::is_protected(&process.name().to_string_lossy()) {
            Outcome::Skipped
        } else {
            match trim_process(id) {
                Some(true) => Outcome::Trimmed,
                Some(false) => Outcome::Failed,
                None => Outcome::Skipped,
            }
        };
        tally.add(outcome);
    }

    sys.refresh_memory();
    Ok(MemoryReport {
        used_before,
        used_after: sys.used_memory(),
        trimmed: tally.trimmed,
        left_alone: tally.skipped,
        failed: tally.failed,
    })
}

/// Asks Windows to empty one process's working set. Needs query and set-quota access, which
/// Windows gives for the user's own programs. None when the program cannot be opened. Otherwise
/// true when it was trimmed and false when Windows refused.
#[cfg(windows)]
fn trim_process(pid: u32) -> Option<bool> {
    #[link(name = "psapi")]
    unsafe extern "system" {
        fn EmptyWorkingSet(process: *mut c_void) -> i32;
    }

    let handle = ProcessHandle::open(pid, PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA)?;
    // SAFETY: the handle is open with the access EmptyWorkingSet needs.
    Some(unsafe { EmptyWorkingSet(handle.raw()) } != 0)
}

#[cfg(not(windows))]
fn trim_process(_pid: u32) -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freed_is_the_drop_in_use() {
        let report = MemoryReport {
            used_before: 10,
            used_after: 4,
            trimmed: 1,
            left_alone: 0,
            failed: 0,
        };
        assert_eq!(report.freed(), 6);
    }

    #[test]
    fn a_rise_in_use_frees_nothing() {
        let report = MemoryReport {
            used_before: 4,
            used_after: 10,
            trimmed: 1,
            left_alone: 0,
            failed: 0,
        };
        assert_eq!(report.freed(), 0);
    }

    #[test]
    fn each_outcome_is_counted_on_its_own() {
        let mut tally = Tally::default();
        for outcome in [
            Outcome::Trimmed,
            Outcome::Skipped,
            Outcome::Failed,
            Outcome::Trimmed,
            Outcome::Skipped,
        ] {
            tally.add(outcome);
        }
        assert_eq!(
            tally,
            Tally {
                trimmed: 2,
                skipped: 2,
                failed: 1,
            }
        );
    }
}
