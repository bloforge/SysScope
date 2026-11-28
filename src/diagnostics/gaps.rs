//! Walks every field in a snapshot and records the ones that are missing or failed.

use crate::diagnostics::{Finding, Severity};
use crate::model::{
    Cpu, DriveHealth, Driver, Field, Gpu, MemoryModule, Motherboard, PhysicalDrive, Snapshot,
    StartupEntry, Volume,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unavailable {
    pub area: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub area: String,
    pub error: String,
}

#[derive(Debug, Default)]
pub struct Gaps {
    pub unavailable: Vec<Unavailable>,
    pub failures: Vec<Failure>,
}

pub fn read(snapshot: &Snapshot) -> Gaps {
    let mut gaps = Gaps::default();
    let hardware = &snapshot.hardware;
    cpu(&mut gaps, &hardware.cpu);
    motherboard(&mut gaps, &hardware.motherboard);
    each(
        &mut gaps,
        "hardware.memory_modules",
        &hardware.memory_modules,
        memory_module,
    );
    each(&mut gaps, "hardware.gpus", &hardware.gpus, gpu);
    each(&mut gaps, "hardware.drives", &hardware.drives, drive);
    each(
        &mut gaps,
        "storage.volumes",
        &snapshot.storage.volumes,
        volume,
    );
    each(
        &mut gaps,
        "storage.drive_health",
        &snapshot.storage.drive_health,
        drive_health,
    );
    each(&mut gaps, "startup", &snapshot.startup, startup_entry);
    each(&mut gaps, "drivers", &snapshot.drivers, driver);
    gaps
}

/// One info finding per area that is missing, and one notice per field that failed to read.
pub fn findings(gaps: &Gaps) -> Vec<Finding> {
    let mut areas: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for item in &gaps.unavailable {
        if areas.contains(&item.area.as_str()) {
            continue;
        }
        areas.push(&item.area);
        let message = format!("not available on this system: {}", item.reason);
        found.push(finding(Severity::Info, &item.area, message));
    }
    for failure in &gaps.failures {
        let message = format!("could not read {}: {}", failure.area, failure.error);
        found.push(finding(Severity::Notice, &failure.area, message));
    }
    found
}

fn finding(severity: Severity, area: &str, message: String) -> Finding {
    Finding {
        severity,
        area: area.to_string(),
        message,
    }
}

fn note<T>(gaps: &mut Gaps, area: &str, field: &Field<T>) {
    match field {
        Field::Available { .. } => {}
        Field::Unavailable { reason } => gaps.unavailable.push(Unavailable {
            area: area.to_string(),
            reason: reason.clone(),
        }),
        Field::Failed { error } => gaps.failures.push(Failure {
            area: area.to_string(),
            error: error.clone(),
        }),
    }
}

fn each<T>(gaps: &mut Gaps, area: &str, field: &Field<Vec<T>>, walk: fn(&mut Gaps, &T)) {
    match field.value() {
        Some(items) => {
            for item in items {
                walk(gaps, item);
            }
        }
        None => note(gaps, area, field),
    }
}

fn cpu(gaps: &mut Gaps, field: &Field<Cpu>) {
    note(gaps, "hardware.cpu", field);
    if let Some(cpu) = field.value() {
        note(gaps, "hardware.cpu.name", &cpu.name);
        note(gaps, "hardware.cpu.physical_cores", &cpu.physical_cores);
        note(gaps, "hardware.cpu.logical_cores", &cpu.logical_cores);
    }
}

fn motherboard(gaps: &mut Gaps, field: &Field<Motherboard>) {
    note(gaps, "hardware.motherboard", field);
    if let Some(board) = field.value() {
        note(
            gaps,
            "hardware.motherboard.manufacturer",
            &board.manufacturer,
        );
        note(gaps, "hardware.motherboard.product", &board.product);
        note(gaps, "hardware.motherboard.version", &board.version);
    }
}

fn memory_module(gaps: &mut Gaps, module: &MemoryModule) {
    note(gaps, "hardware.memory_modules.slot", &module.slot);
    note(
        gaps,
        "hardware.memory_modules.manufacturer",
        &module.manufacturer,
    );
    note(
        gaps,
        "hardware.memory_modules.part_number",
        &module.part_number,
    );
    note(
        gaps,
        "hardware.memory_modules.capacity_bytes",
        &module.capacity_bytes,
    );
    note(gaps, "hardware.memory_modules.speed_mhz", &module.speed_mhz);
}

fn gpu(gaps: &mut Gaps, gpu: &Gpu) {
    note(gaps, "hardware.gpus.name", &gpu.name);
    note(gaps, "hardware.gpus.driver_version", &gpu.driver_version);
    note(gaps, "hardware.gpus.processor", &gpu.processor);
}

fn drive(gaps: &mut Gaps, drive: &PhysicalDrive) {
    note(gaps, "hardware.drives.model", &drive.model);
    note(gaps, "hardware.drives.interface", &drive.interface);
    note(gaps, "hardware.drives.size_bytes", &drive.size_bytes);
    note(gaps, "hardware.drives.media_type", &drive.media_type);
}

fn volume(gaps: &mut Gaps, volume: &Volume) {
    note(gaps, "storage.volumes.filesystem", &volume.filesystem);
}

fn drive_health(gaps: &mut Gaps, drive: &DriveHealth) {
    note(
        gaps,
        "storage.drive_health.health_status",
        &drive.health_status,
    );
    note(
        gaps,
        "storage.drive_health.predicts_failure",
        &drive.predicts_failure,
    );
}

fn startup_entry(gaps: &mut Gaps, entry: &StartupEntry) {
    note(gaps, "startup.publisher", &entry.publisher);
}

fn driver(gaps: &mut Gaps, driver: &Driver) {
    note(gaps, "drivers.provider", &driver.provider);
    note(gaps, "drivers.version", &driver.version);
    note(gaps, "drivers.date", &driver.date);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::sample;

    fn volume_without_filesystem() -> Volume {
        Volume {
            mount: "D:\\".into(),
            filesystem: Field::unavailable("no filesystem reported"),
            total_bytes: 100,
            available_bytes: 50,
            removable: true,
        }
    }

    #[test]
    fn unavailable_fields_give_one_info_per_area() {
        let mut snapshot = sample::snapshot();
        snapshot.storage.volumes = Field::available(vec![
            volume_without_filesystem(),
            volume_without_filesystem(),
        ]);
        let found = findings(&read(&snapshot));
        let same_area: Vec<&Finding> = found
            .iter()
            .filter(|f| f.area == "storage.volumes.filesystem")
            .collect();
        assert_eq!(same_area.len(), 1);
        assert_eq!(same_area[0].severity, Severity::Info);
        assert_eq!(
            same_area[0].message,
            "not available on this system: no filesystem reported"
        );
    }

    #[test]
    fn failed_field_gives_notice_naming_the_area() {
        let mut snapshot = sample::snapshot();
        snapshot.hardware.cpu = Field::failed("access denied");
        let found = findings(&read(&snapshot));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].severity, Severity::Notice);
        assert_eq!(
            found[0].message,
            "could not read hardware.cpu: access denied"
        );
    }

    #[test]
    fn unavailable_is_listed_only_as_a_gap() {
        let mut snapshot = sample::snapshot();
        snapshot.hardware.cpu = Field::unavailable("not reported");
        let gaps = read(&snapshot);
        assert_eq!(gaps.unavailable.len(), 1);
        assert!(gaps.failures.is_empty());
    }
}
