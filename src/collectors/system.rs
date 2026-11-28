//! Live numbers and operating system details, read with sysinfo. Nothing here changes the system.

use crate::model::{Field, Live, Memory, Os, Volume};
use anyhow::{Context, Result};
use chrono::Utc;
use sysinfo::{Disks, System};

/// Keeps the sysinfo state between samples. CPU use is the change between two readings, so the
/// first sample has no CPU value yet.
pub struct LiveSampler {
    sys: System,
    disks: Disks,
    samples: u32,
}

impl LiveSampler {
    pub fn new() -> Result<Self> {
        let mut sys = System::new().context("could not start the system reader")?;
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let disks = Disks::new_with_refreshed_list().context("could not list the drives")?;
        Ok(Self {
            sys,
            disks,
            samples: 0,
        })
    }

    /// Reads the current numbers. Call it about once a second.
    pub fn sample(&mut self) -> Live {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.samples += 1;

        let cpu_percent = if self.samples < 2 {
            Field::unavailable("waiting for a second reading")
        } else {
            Field::available(self.sys.global_cpu_usage())
        };

        Live {
            taken_at: Utc::now(),
            cpu_percent,
            memory: memory(&self.sys),
            uptime_secs: System::uptime().unwrap_or(0),
        }
    }

    /// Drive volumes with their space. Refreshed on each call, since free space changes.
    pub fn volumes(&mut self) -> Field<Vec<Volume>> {
        self.disks.refresh(true);
        let volumes: Vec<Volume> = self
            .disks
            .iter()
            .map(|disk| Volume {
                mount: disk.mount_point().display().to_string(),
                filesystem: match disk.file_system().to_string_lossy().trim() {
                    "" => Field::unavailable("the file system is not reported"),
                    text => Field::available(text.to_string()),
                },
                total_bytes: disk.total_space(),
                available_bytes: disk.available_space(),
                removable: disk.is_removable(),
            })
            .collect();
        if volumes.is_empty() {
            Field::unavailable("no drive volumes were found")
        } else {
            Field::available(volumes)
        }
    }
}

/// Memory as sysinfo reports it. Used memory includes cached data that Windows can free.
pub fn memory(sys: &System) -> Memory {
    Memory {
        total_bytes: sys.total_memory(),
        used_bytes: sys.used_memory(),
        available_bytes: sys.available_memory(),
    }
}

/// Operating system names and versions. A value that can't be read is shown as unknown rather
/// than guessed.
pub fn os() -> Os {
    Os {
        name: System::name().unwrap_or_else(|_| "unknown".to_string()),
        version: System::os_version().unwrap_or_else(|_| "unknown".to_string()),
        kernel: System::kernel_version().unwrap_or_else(|_| "unknown".to_string()),
        architecture: System::cpu_arch(),
    }
}
