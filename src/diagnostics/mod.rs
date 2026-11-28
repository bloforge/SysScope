//! Diagnostics turn a snapshot into findings. Placeholder until the diagnostics module is written.

use crate::model::Snapshot;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

pub fn run(_snapshot: &Snapshot) -> Vec<Finding> {
    Vec::new()
}
