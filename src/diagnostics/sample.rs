//! A healthy snapshot for tests. Each test changes one part of it to check one rule.

use crate::model::{
    Cpu, DriveHealth, Field, Hardware, Memory, Motherboard, Os, PhysicalDrive, Snapshot, Storage,
    Volume,
};
use chrono::Utc;

const GIB: u64 = 1 << 30;

pub(crate) fn snapshot() -> Snapshot {
    Snapshot {
        taken_at: Utc::now(),
        os: Os {
            name: "Windows 11 Pro".into(),
            version: "10.0.26100".into(),
            kernel: "10.0.26100".into(),
            architecture: "x86_64".into(),
        },
        uptime_secs: 86_400,
        memory: Memory {
            total_bytes: 16 * GIB,
            used_bytes: 8 * GIB,
            available_bytes: 8 * GIB,
        },
        hardware: Hardware {
            cpu: Field::available(Cpu {
                name: Field::available("Test CPU".into()),
                physical_cores: Field::available(4),
                logical_cores: Field::available(8),
            }),
            motherboard: Field::available(Motherboard {
                manufacturer: Field::available("Test Board Co".into()),
                product: Field::available("Test Board".into()),
                version: Field::available("1.0".into()),
            }),
            memory_modules: Field::available(Vec::new()),
            gpus: Field::available(Vec::new()),
            drives: Field::available(vec![PhysicalDrive {
                index: 0,
                model: Field::available("Test Drive".into()),
                interface: Field::available("NVMe".into()),
                size_bytes: Field::available(512 * GIB),
                media_type: Field::available("SSD".into()),
            }]),
        },
        storage: Storage {
            volumes: Field::available(vec![Volume {
                mount: "C:\\".into(),
                filesystem: Field::available("NTFS".into()),
                total_bytes: 100,
                available_bytes: 50,
                removable: false,
            }]),
            drive_health: Field::available(vec![DriveHealth {
                model: "Test Drive".into(),
                health_status: Field::available("Healthy".into()),
                predicts_failure: Field::available(false),
            }]),
        },
        startup: Field::available(Vec::new()),
        drivers: Field::available(Vec::new()),
    }
}
