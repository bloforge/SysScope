//! The data SysScope collects. Every value says whether it was read, why it couldn't be read, or
//! what went wrong. A value that a machine doesn't provide is never shown as a failure.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// One value as the program found it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Field<T> {
    /// The value was read.
    Available { value: T },
    /// The machine doesn't provide this, or the program isn't allowed to read it.
    Unavailable { reason: String },
    /// Reading the value went wrong. This is a problem in the program or the system, not a gap.
    Failed { error: String },
}

impl<T> Field<T> {
    pub fn available(value: T) -> Self {
        Self::Available { value }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable {
            reason: reason.into(),
        }
    }

    pub fn failed(error: impl Into<String>) -> Self {
        Self::Failed {
            error: error.into(),
        }
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Available { value } => Some(value),
            _ => None,
        }
    }

    pub fn is_failed(&self) -> bool {
        matches!(self, Self::Failed { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Os {
    pub name: String,
    pub version: String,
    pub kernel: String,
    pub architecture: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
}

/// The numbers the dashboard refreshes every second or so.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Live {
    pub taken_at: DateTime<Utc>,
    /// Whole-system CPU use, from 0 to 100. Empty on the first reading, which needs two samples.
    pub cpu_percent: Field<f32>,
    pub memory: Memory,
    pub uptime_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Volume {
    /// The mount point, such as `C:\`.
    pub mount: String,
    pub filesystem: Field<String>,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub removable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cpu {
    pub name: Field<String>,
    pub physical_cores: Field<usize>,
    pub logical_cores: Field<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Motherboard {
    pub manufacturer: Field<String>,
    pub product: Field<String>,
    pub version: Field<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryModule {
    pub slot: Field<String>,
    pub manufacturer: Field<String>,
    pub part_number: Field<String>,
    pub capacity_bytes: Field<u64>,
    pub speed_mhz: Field<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gpu {
    pub name: Field<String>,
    pub driver_version: Field<String>,
    pub processor: Field<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhysicalDrive {
    pub index: u32,
    pub model: Field<String>,
    pub interface: Field<String>,
    pub size_bytes: Field<u64>,
    pub media_type: Field<String>,
}

/// What the drive reports about its own health. Only what the drive or Windows exposes is here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriveHealth {
    pub model: String,
    /// Windows' health summary, such as `Healthy`.
    pub health_status: Field<String>,
    /// True when the drive's own SMART data predicts it will fail.
    pub predicts_failure: Field<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hardware {
    pub cpu: Field<Cpu>,
    pub motherboard: Field<Motherboard>,
    pub memory_modules: Field<Vec<MemoryModule>>,
    pub gpus: Field<Vec<Gpu>>,
    pub drives: Field<Vec<PhysicalDrive>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Storage {
    pub volumes: Field<Vec<Volume>>,
    pub drive_health: Field<Vec<DriveHealth>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupLocation {
    RegistryCurrentUser,
    RegistryLocalMachine,
    StartupFolderCurrentUser,
    StartupFolderAllUsers,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StartupEntry {
    pub name: String,
    pub location: StartupLocation,
    /// The command or shortcut target as written, with no arguments removed.
    pub command: String,
    /// The program file the entry starts, when it can be worked out.
    pub program_path: Option<String>,
    pub publisher: Field<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub device_name: Option<String>,
    pub provider: Field<String>,
    pub version: Field<String>,
    pub date: Field<String>,
    pub device_class: Option<String>,
    pub inf_name: Option<String>,
}

/// Everything collected in one pass. Reports are built from this.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub taken_at: DateTime<Utc>,
    pub os: Os,
    pub uptime_secs: u64,
    pub memory: Memory,
    pub hardware: Hardware,
    pub storage: Storage,
    pub startup: Field<Vec<StartupEntry>>,
    pub drivers: Field<Vec<Driver>>,
}
