//! Settings the window keeps between runs, stored as TOML in the user's app data folder.

use anyhow::{Context, Result};
use serde::{Deserialize, Deserializer, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Seconds between live readings. Between 1 and 10.
    #[serde(deserialize_with = "whole_number_u64")]
    pub refresh_secs: u64,
    /// How many live readings the graphs keep. Between 30 and 600.
    #[serde(deserialize_with = "whole_number_usize")]
    pub history_len: usize,
    /// Whether unavailable fields are shown in the inspector pages.
    pub show_unavailable: bool,
    /// Whether the first-run note has been dismissed or answered. False until then.
    pub welcomed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            refresh_secs: 1,
            history_len: 120,
            show_unavailable: true,
            welcomed: false,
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

// A negative number is read as zero, so `clamped` brings it up to the range's minimum. Without
// this, one negative value would make the whole file unreadable and every setting would reset.
fn whole_number_u64<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<u64, D::Error> {
    let value = i64::deserialize(deserializer)?;
    Ok(u64::try_from(value.max(0)).unwrap_or(u64::MAX))
}

fn whole_number_usize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<usize, D::Error> {
    let value = i64::deserialize(deserializer)?;
    Ok(usize::try_from(value.max(0)).unwrap_or(usize::MAX))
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

/// Writes the settings. Values are kept in range the same way `load` keeps them, so the file
/// loads back the same.
pub fn save(path: &Path, settings: &Settings) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    }
    let text =
        toml::to_string_pretty(&settings.clone().clamped()).context("failed to encode settings")?;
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
            welcomed: false,
        }
        .clamped();
        assert_eq!(settings.refresh_secs, 1);
        assert_eq!(settings.history_len, 600);
    }

    #[test]
    fn values_out_of_range_in_the_file_are_clamped_on_load() {
        let path = temp_file("out-of-range.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "refresh_secs = 99\nhistory_len = 9999\nshow_unavailable = false\nwelcomed = true\n",
        )
        .unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.refresh_secs, 10);
        assert_eq!(loaded.history_len, 600);
        assert!(!loaded.show_unavailable);
        assert!(loaded.welcomed);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn negative_values_in_the_file_do_not_reset_the_other_settings() {
        let path = temp_file("negative.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "refresh_secs = -4\nhistory_len = -1\nshow_unavailable = false\n",
        )
        .unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.refresh_secs, 1);
        assert_eq!(loaded.history_len, 30);
        assert!(!loaded.show_unavailable);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn saved_out_of_range_values_load_back_in_range() {
        let path = temp_file("saved-out-of-range.toml");
        let settings = Settings {
            refresh_secs: 0,
            history_len: 5000,
            show_unavailable: true,
            welcomed: false,
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings.clamped());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn settings_round_trip() {
        let path = temp_file("round.toml");
        let settings = Settings {
            refresh_secs: 3,
            history_len: 200,
            show_unavailable: false,
            welcomed: true,
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings);
        let _ = fs::remove_file(&path);
    }
}
