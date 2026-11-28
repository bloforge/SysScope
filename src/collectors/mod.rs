//! Collectors read the system and return the model types. Each one is safe to run on a
//! background thread. None of them change anything on the system.

pub mod drivers;
pub mod hardware;
pub mod startup;
pub mod storage;
pub mod system;

use crate::model::Snapshot;
use anyhow::Result;
use chrono::Utc;

/// Collects everything once. This can take several seconds, so run it off the window thread.
pub fn collect_snapshot() -> Result<Snapshot> {
    let mut sampler = system::LiveSampler::new()?;
    let live = sampler.sample();
    let mut storage = storage::collect();
    storage.volumes = sampler.volumes();
    Ok(Snapshot {
        taken_at: Utc::now(),
        os: system::os(),
        uptime_secs: live.uptime_secs,
        memory: live.memory,
        hardware: hardware::collect(),
        storage,
        startup: startup::collect(),
        drivers: drivers::collect(),
    })
}
