//! Settings the window keeps between runs, stored as TOML in the user's app data folder.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Seconds between live readings. Between 1 and 10.
    pub refresh_secs: u64,
    /// How many live readings the graphs keep.
    pub history_len: usize,
    /// Whether unavailable fields are shown in the inspector pages.
    pub show_unavailable: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            refresh_secs: 1,
            history_len: 120,
            show_unavailable: true,
        }
    }
}

impl Settings {
    /// Keeps values in the range the window supports. A bad file can't push them out of range.
    pub fn clamped(mut self) -> Self {
        self.refresh_secs = self.refresh_secs.clamp(1, 10);
        self.history_len = self.history_len.clamp(30, 600);
        self
    }
}

/// `%APPDATA%\SysScope\settings.toml`, or the current folder when the variable isn't set.
pub fn default_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("SysScope").join("settings.toml")
}

/// Reads the settings. A missing or broken file gives the defaults, so the window always opens.
pub fn load(path: &Path) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str::<Settings>(&text).ok())
        .unwrap_or_default()
        .clamped()
}

pub fn save(path: &Path, settings: &Settings) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    }
    let text = toml::to_string_pretty(settings).context("failed to encode settings")?;
    fs::write(path, text).with_context(|| format!("failed to write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("sysscope-settings-{}", std::process::id()))
            .join(name)
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let path = temp_file("missing.toml");
        let _ = fs::remove_file(&path);
        assert_eq!(load(&path), Settings::default());
    }

    #[test]
    fn a_broken_file_gives_the_defaults() {
        let path = temp_file("broken.toml");
        save(&path, &Settings::default()).unwrap();
        fs::write(&path, "refresh_secs = [").unwrap();
        assert_eq!(load(&path), Settings::default());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn values_out_of_range_are_brought_back() {
        let settings = Settings {
            refresh_secs: 0,
            history_len: 5000,
            show_unavailable: false,
        }
        .clamped();
        assert_eq!(settings.refresh_secs, 1);
        assert_eq!(settings.history_len, 600);
    }

    #[test]
    fn settings_round_trip() {
        let path = temp_file("round.toml");
        let settings = Settings {
            refresh_secs: 3,
            history_len: 200,
            show_unavailable: false,
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings);
        let _ = fs::remove_file(&path);
    }
}
