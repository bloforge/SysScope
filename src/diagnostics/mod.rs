//! Diagnostics turn a snapshot into findings. Each rule looks at one part of the snapshot and
//! gives at most one finding for it.

pub mod gaps;
#[cfg(test)]
pub(crate) mod sample;

use crate::model::{DriveHealth, Field, Memory, Snapshot, StartupEntry, Volume};
use serde::{Deserialize, Serialize};

const VOLUME_FULL_PERCENT: u64 = 90;
const VOLUME_BUSY_PERCENT: u64 = 80;
const MEMORY_LOW_PERCENT: u64 = 10;
const LONG_UPTIME_DAYS: u64 = 14;
const SECS_PER_DAY: u64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Notice,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    pub area: String,
    pub message: String,
}

/// The most serious findings come first.
pub fn run(snapshot: &Snapshot) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    if let Some(volumes) = snapshot.storage.volumes.value() {
        found.extend(volumes.iter().filter_map(volume_finding));
    }
    if let Some(drives) = snapshot.storage.drive_health.value() {
        found.extend(
            drives
                .iter()
                .flat_map(|drive| {
                    [
                        predicted_failure_finding(drive),
                        health_status_finding(drive),
                    ]
                })
                .flatten(),
        );
    }
    if let Some(entries) = snapshot.startup.value() {
        found.extend(entries.iter().filter_map(missing_program_finding));
    }
    found.extend(memory_finding(&snapshot.memory));
    found.extend(uptime_finding(snapshot.uptime_secs));
    found.extend(gaps::findings(&gaps::read(snapshot)));
    found.sort_by_key(|finding| std::cmp::Reverse(finding.severity));
    found
}

/// Used space as a whole percent, or None when the volume reports no size.
pub fn used_percent(volume: &Volume) -> Option<u64> {
    if volume.total_bytes == 0 {
        return None;
    }
    let used = volume.total_bytes.saturating_sub(volume.available_bytes);
    Some(used.saturating_mul(100) / volume.total_bytes)
}

/// The reason the startup collector gives when an entry's program file is missing.
const MISSING_PROGRAM: &str = "the program file was not found";

/// A startup entry that points at a file that isn't there. Often a leftover from an uninstalled
/// program, but the file path may also be one the collector couldn't read correctly.
fn missing_program_finding(entry: &StartupEntry) -> Option<Finding> {
    match &entry.publisher {
        Field::Unavailable { reason } if reason == MISSING_PROGRAM => Some(Finding {
            severity: Severity::Notice,
            area: "startup".to_string(),
            message: format!(
                "startup entry {} points to a file that was not found, it may be left over from an uninstalled program",
                entry.name
            ),
        }),
        _ => None,
    }
}

fn volume_finding(volume: &Volume) -> Option<Finding> {
    let percent = used_percent(volume)?;
    let severity = if percent >= VOLUME_FULL_PERCENT {
        Severity::Warning
    } else if percent >= VOLUME_BUSY_PERCENT {
        Severity::Notice
    } else {
        return None;
    };
    let message = format!("drive {} is {percent} percent full", volume.mount);
    Some(finding(severity, "storage.volumes", message))
}

fn predicted_failure_finding(drive: &DriveHealth) -> Option<Finding> {
    if drive.predicts_failure.value() != Some(&true) {
        return None;
    }
    let message = format!(
        "drive {} reports that its own health data predicts a failure",
        drive.model
    );
    Some(finding(Severity::Warning, "storage.drive_health", message))
}

fn health_status_finding(drive: &DriveHealth) -> Option<Finding> {
    let status = drive
        .health_status
        .value()
        .filter(|status| status.as_str() != "Healthy")?;
    let message = format!("windows reports drive {} as {status}", drive.model);
    Some(finding(Severity::Notice, "storage.drive_health", message))
}

fn memory_finding(memory: &Memory) -> Option<Finding> {
    let low = memory.available_bytes.saturating_mul(100)
        < memory.total_bytes.saturating_mul(MEMORY_LOW_PERCENT);
    low.then(|| {
        let message = format!("less than {MEMORY_LOW_PERCENT} percent of memory is available");
        finding(Severity::Notice, "memory", message)
    })
}

fn uptime_finding(uptime_secs: u64) -> Option<Finding> {
    let days = uptime_secs / SECS_PER_DAY;
    (days >= LONG_UPTIME_DAYS).then(|| {
        let message = format!(
            "the system has been running for {days} days. a restart can finish pending updates."
        );
        finding(Severity::Notice, "system.uptime", message)
    })
}

fn finding(severity: Severity, area: &str, message: String) -> Finding {
    Finding {
        severity,
        area: area.to_string(),
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::sample;
    use crate::model::Field;

    fn volume(total_bytes: u64, available_bytes: u64) -> Volume {
        Volume {
            mount: "C:\\".into(),
            filesystem: Field::available("NTFS".into()),
            total_bytes,
            available_bytes,
            removable: false,
        }
    }

    fn drive(predicts_failure: bool, status: &str) -> DriveHealth {
        DriveHealth {
            model: "Test Drive".into(),
            health_status: Field::available(status.into()),
            predicts_failure: Field::available(predicts_failure),
        }
    }

    #[test]
    fn volume_at_ninety_one_percent_is_warning() {
        let found = volume_finding(&volume(100, 9)).unwrap();
        assert_eq!(found.severity, Severity::Warning);
        assert_eq!(found.message, "drive C:\\ is 91 percent full");
        assert_eq!(
            volume_finding(&volume(100, 10)).unwrap().severity,
            Severity::Warning
        );
    }

    #[test]
    fn volume_between_eighty_and_ninety_is_notice() {
        assert_eq!(
            volume_finding(&volume(100, 15)).unwrap().severity,
            Severity::Notice
        );
        assert!(volume_finding(&volume(100, 21)).is_none());
    }

    #[test]
    fn memory_under_ten_percent_free_is_notice() {
        let low = Memory {
            total_bytes: 100,
            used_bytes: 91,
            available_bytes: 9,
        };
        let enough = Memory {
            total_bytes: 100,
            used_bytes: 90,
            available_bytes: 10,
        };
        assert_eq!(memory_finding(&low).unwrap().severity, Severity::Notice);
        assert!(memory_finding(&enough).is_none());
    }

    #[test]
    fn uptime_notice_starts_at_fourteen_days() {
        assert!(uptime_finding(14 * SECS_PER_DAY - 1).is_none());
        let found = uptime_finding(14 * SECS_PER_DAY).unwrap();
        assert_eq!(found.severity, Severity::Notice);
        assert_eq!(
            found.message,
            "the system has been running for 14 days. a restart can finish pending updates."
        );
    }

    #[test]
    fn predicted_failure_names_the_drive() {
        let found = predicted_failure_finding(&drive(true, "Healthy")).unwrap();
        assert_eq!(found.severity, Severity::Warning);
        assert_eq!(
            found.message,
            "drive Test Drive reports that its own health data predicts a failure"
        );
        assert!(predicted_failure_finding(&drive(false, "Healthy")).is_none());
    }

    #[test]
    fn health_status_other_than_healthy_is_notice() {
        let found = health_status_finding(&drive(false, "Degraded")).unwrap();
        assert_eq!(found.severity, Severity::Notice);
        assert_eq!(
            found.message,
            "windows reports drive Test Drive as Degraded"
        );
        assert!(health_status_finding(&drive(false, "Healthy")).is_none());
    }

    #[test]
    fn healthy_snapshot_has_no_findings() {
        assert!(run(&sample::snapshot()).is_empty());
    }
}

#[cfg(test)]
mod startup_rule_tests {
    use super::*;
    use crate::diagnostics::sample;
    use crate::model::{Field, StartupEntry, StartupLocation};

    fn entry(name: &str, publisher: Field<String>) -> StartupEntry {
        StartupEntry {
            name: name.to_string(),
            location: StartupLocation::RegistryCurrentUser,
            command: "C:\\Old\\app.exe".to_string(),
            program_path: Some("C:\\Old\\app.exe".to_string()),
            publisher,
        }
    }

    #[test]
    fn a_missing_program_file_is_a_notice() {
        let finding =
            missing_program_finding(&entry("OldApp", Field::unavailable(MISSING_PROGRAM)))
                .expect("a missing program should be reported");
        assert_eq!(finding.severity, Severity::Notice);
        assert!(finding.message.contains("OldApp"));
    }

    #[test]
    fn a_found_program_is_not_reported() {
        let finding = missing_program_finding(&entry(
            "Steam",
            Field::available("Valve Corporation".to_string()),
        ));
        assert!(finding.is_none());
    }

    #[test]
    fn other_missing_publishers_are_not_reported_as_missing_programs() {
        let finding = missing_program_finding(&entry(
            "Tool",
            Field::unavailable("the file does not name a publisher"),
        ));
        assert!(finding.is_none());
    }

    #[test]
    fn a_healthy_snapshot_has_no_warnings_or_notices() {
        let found = run(&sample::snapshot());
        assert!(found.iter().all(|f| f.severity == Severity::Info));
    }
}
