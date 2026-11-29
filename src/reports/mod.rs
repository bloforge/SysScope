//! Reports write a snapshot and its findings to one file. The JSON is for other tools and the HTML
//! is for reading. Paths under the user profile are replaced before anything is written.

mod html;

use crate::collectors::collect_snapshot;
use crate::diagnostics::gaps::{self, Failure, Unavailable};
use crate::diagnostics::{self, Finding};
use crate::model::Snapshot;
use anyhow::Context;
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const SCHEMA_VERSION: u32 = 1;
const HOME_TOKEN: &str = "%USERPROFILE%";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Html,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub schema_version: u32,
    pub app_version: String,
    pub generated_at: DateTime<Utc>,
    pub snapshot: Snapshot,
    pub findings: Vec<Finding>,
    pub unavailable: Vec<Unavailable>,
    pub failures: Vec<Failure>,
}

pub fn export(format: Format, dir: &Path) -> anyhow::Result<PathBuf> {
    let report = build(collect_snapshot()?)?;
    write_report(format, &report, dir)
}

/// The report for a snapshot, with the user's profile folder replaced in every text value.
pub fn build(snapshot: Snapshot) -> anyhow::Result<Report> {
    let home = std::env::var("USERPROFILE").ok();
    redact_profile(assemble(snapshot), home.as_deref())
}

fn assemble(snapshot: Snapshot) -> Report {
    let findings = diagnostics::run(&snapshot);
    let found_gaps = gaps::read(&snapshot);
    Report {
        schema_version: SCHEMA_VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        generated_at: Utc::now(),
        snapshot,
        findings,
        unavailable: found_gaps.unavailable,
        failures: found_gaps.failures,
    }
}

pub fn render(format: Format, report: &Report) -> anyhow::Result<String> {
    match format {
        Format::Json => Ok(serde_json::to_string_pretty(report)?),
        Format::Html => Ok(html::render(report)),
    }
}

pub fn write_report(format: Format, report: &Report, dir: &Path) -> anyhow::Result<PathBuf> {
    let text = render(format, report)?;
    fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let path = dir.join(format!("sysscope-report-{stamp}.{}", extension(format)));
    fs::write(&path, text).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(path)
}

fn extension(format: Format) -> &'static str {
    match format {
        Format::Json => "json",
        Format::Html => "html",
    }
}

/// Replaces the profile folder path in every text value. Nothing changes when there is no path.
fn redact_profile(report: Report, home: Option<&str>) -> anyhow::Result<Report> {
    let Some(home) = home.filter(|home| !home.is_empty()) else {
        return Ok(report);
    };
    let mut value = serde_json::to_value(&report)?;
    redact_strings(&mut value, home);
    Ok(serde_json::from_value(value)?)
}

fn redact_strings(value: &mut Value, home: &str) {
    match value {
        Value::String(text) => *text = redact_text(text, home),
        Value::Array(items) => {
            for item in items {
                redact_strings(item, home);
            }
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                redact_strings(item, home);
            }
        }
        _ => {}
    }
}

/// Matches the profile path without regard to case, as Windows paths are case-insensitive.
fn redact_text(text: &str, home: &str) -> String {
    if home.is_empty() {
        return text.to_string();
    }
    let lowered = text.to_ascii_lowercase();
    let needle = home.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, _) in lowered.match_indices(&needle) {
        out.push_str(&text[last..start]);
        out.push_str(HOME_TOKEN);
        last = start + needle.len();
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::sample;
    use crate::model::{Field, StartupEntry, StartupLocation};

    #[test]
    fn profile_path_is_gone_from_the_json_and_the_html() {
        let mut snapshot = sample::snapshot();
        snapshot.startup = Field::available(vec![StartupEntry {
            name: "Helper".into(),
            location: StartupLocation::RegistryCurrentUser,
            command: r"C:\Users\zqtester\AppData\Local\helper.exe --quiet".into(),
            program_path: Some(r"C:\Users\zqtester\AppData\Local\helper.exe".into()),
            publisher: Field::unavailable("the program file was not found"),
        }]);
        let report = redact_profile(assemble(snapshot), Some(r"C:\Users\zqtester")).unwrap();
        let json = render(Format::Json, &report).unwrap();
        let html = render(Format::Html, &report).unwrap();
        assert!(!json.contains("zqtester"));
        assert!(!html.contains("zqtester"));
        assert!(json.contains("%USERPROFILE%"));
        assert!(html.contains("%USERPROFILE%"));
    }

    #[test]
    fn nothing_changes_without_a_profile_path() {
        let report = assemble(sample::snapshot());
        let redacted = redact_profile(report.clone(), None).unwrap();
        assert_eq!(redacted, report);
        let empty = redact_profile(report.clone(), Some("")).unwrap();
        assert_eq!(empty, report);
    }

    #[test]
    fn profile_path_is_replaced() {
        assert_eq!(
            redact_text(r"C:\Users\example\AppData\x", r"C:\Users\example"),
            r"%USERPROFILE%\AppData\x"
        );
    }

    #[test]
    fn profile_match_ignores_case_and_keeps_other_text() {
        assert_eq!(
            redact_text(r"c:\USERS\Example\a and C:\Other", r"C:\Users\example"),
            r"%USERPROFILE%\a and C:\Other"
        );
    }

    #[test]
    fn redacts_nested_strings() {
        let mut value = serde_json::json!({"a": [r"C:\Users\example\x"], "n": 1});
        redact_strings(&mut value, r"C:\Users\example");
        assert_eq!(
            value,
            serde_json::json!({"a": [r"%USERPROFILE%\x"], "n": 1})
        );
    }

    #[test]
    fn json_report_has_schema_version_and_empty_gap_lists() {
        let report = build(sample::snapshot()).unwrap();
        let json: Value = serde_json::from_str(&render(Format::Json, &report).unwrap()).unwrap();
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["unavailable"], serde_json::json!([]));
        assert_eq!(json["failures"], serde_json::json!([]));
    }
}
