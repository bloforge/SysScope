//! Reports. Placeholder until the report module is written.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Html,
}

pub fn export(_format: Format, _dir: &Path) -> anyhow::Result<PathBuf> {
    anyhow::bail!("report export is not written yet")
}
