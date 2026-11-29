//! The HTML report: one file with inline styles. Every value goes through `escape`.

use super::Report;
use crate::diagnostics::{Finding, Severity, used_percent};
use crate::model::{
    Cpu, DriveHealth, Driver, Field, Gpu, Hardware, MemoryModule, Motherboard, PhysicalDrive,
    Snapshot, StartupEntry, StartupLocation, Storage, Volume,
};
use chrono::{DateTime, Utc};

const GIB: f64 = 1_073_741_824.0;

const STYLE: &str = r#"
:root { color-scheme: dark; }
body { margin: 0; background: #14161a; color: #e4e6eb; font: 15px/1.5 system-ui, sans-serif; }
main { max-width: 960px; margin: 0 auto; padding: 24px 16px; }
h1 { font-size: 22px; margin: 0 0 4px; }
h2 { font-size: 17px; margin: 28px 0 8px; padding-bottom: 4px; border-bottom: 1px solid #2c3039; }
h3 { font-size: 14px; margin: 16px 0 4px; color: #c9ced6; }
.meta, th { color: #9aa0ab; }
table { width: 100%; border-collapse: collapse; }
th, td { text-align: left; vertical-align: top; padding: 4px 8px; border-bottom: 1px solid #22252c; }
th { width: 30%; font-weight: normal; }
td { word-break: break-word; }
.muted { color: #7d838e; font-style: italic; }
.failed { color: #ff7b72; }
.finding { padding: 6px 10px; margin: 4px 0; border-left: 3px solid #7d838e; background: #1b1e24; }
.finding.warning { border-color: #f0b429; }
.finding.notice { border-color: #58a6ff; }
"#;

pub fn render(report: &Report) -> String {
    let body = [
        header(report),
        findings(&report.findings),
        system(&report.snapshot),
        hardware(&report.snapshot.hardware),
        storage(&report.snapshot.storage),
        startup(&report.snapshot),
        drivers(&report.snapshot),
        gaps(report),
    ]
    .concat();
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>SysScope report</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<main>\n\
         {body}</main>\n</body>\n</html>\n"
    )
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn header(report: &Report) -> String {
    format!(
        "<header>\n<h1>SysScope report</h1>\n<p class=\"meta\">collected {} UTC, sysscope {}</p>\n</header>\n",
        escape(&time(report.snapshot.taken_at)),
        escape(&report.app_version)
    )
}

fn time(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%d %H:%M:%S").to_string()
}

fn section(title: &str, body: &str) -> String {
    format!("<section>\n<h2>{}</h2>\n{body}</section>\n", escape(title))
}

fn item(title: &str, rows: &str) -> String {
    format!("<h3>{}</h3>\n{}", escape(title), table(rows))
}

fn table(rows: &str) -> String {
    format!("<table>\n{rows}</table>\n")
}

fn row(label: &str, value: &str) -> String {
    format!(
        "<tr><th>{}</th><td>{}</td></tr>\n",
        escape(label),
        escape(value)
    )
}

fn opt_row(label: &str, value: &Option<String>) -> String {
    match value {
        Some(value) => row(label, value),
        None => String::new(),
    }
}

fn field_row<T>(label: &str, field: &Field<T>, show: impl Fn(&T) -> String) -> String {
    format!(
        "<tr><th>{}</th><td>{}</td></tr>\n",
        escape(label),
        field_cell(field, show)
    )
}

fn field_cell<T>(field: &Field<T>, show: impl Fn(&T) -> String) -> String {
    match field {
        Field::Available { value } => escape(&show(value)),
        Field::Unavailable { reason } => {
            format!(
                "<span class=\"muted\">not available: {}</span>",
                escape(reason)
            )
        }
        Field::Failed { error } => {
            format!(
                "<span class=\"failed\">could not read: {}</span>",
                escape(error)
            )
        }
    }
}

/// Shown in place of a whole list or group that is not available or failed.
fn missing<T>(label: &str, field: &Field<T>) -> String {
    table(&field_row(label, field, |_| String::new()))
}

fn items<T>(label: &str, field: &Field<Vec<T>>, show: impl Fn(usize, &T) -> String) -> String {
    match field.value() {
        Some(list) => list.iter().enumerate().map(|(i, x)| show(i, x)).collect(),
        None => missing(label, field),
    }
}

fn yes_no(flag: bool) -> &'static str {
    if flag { "yes" } else { "no" }
}

fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / GIB)
}

fn uptime(secs: u64) -> String {
    format!(
        "{} days, {} hours, {} minutes",
        secs / 86_400,
        (secs % 86_400) / 3_600,
        (secs % 3_600) / 60
    )
}

fn findings(found: &[Finding]) -> String {
    if found.is_empty() {
        let note = "<p class=\"muted\">no issues were found in the data that was read</p>\n";
        return section("Findings", note);
    }
    let rows: String = found.iter().map(finding).collect();
    section("Findings", &rows)
}

fn finding(found: &Finding) -> String {
    let class = match found.severity {
        Severity::Info => "info",
        Severity::Notice => "notice",
        Severity::Warning => "warning",
    };
    format!(
        "<div class=\"finding {class}\">{}</div>\n",
        escape(&found.message)
    )
}

fn system(snapshot: &Snapshot) -> String {
    let os = &snapshot.os;
    let rows = [
        row("name", &os.name),
        row("version", &os.version),
        row("kernel", &os.kernel),
        row("architecture", &os.architecture),
        row("uptime", &uptime(snapshot.uptime_secs)),
        row("memory total", &gib(snapshot.memory.total_bytes)),
        row("memory used", &gib(snapshot.memory.used_bytes)),
        row("memory available", &gib(snapshot.memory.available_bytes)),
    ]
    .concat();
    section("System", &table(&rows))
}

fn hardware(hardware: &Hardware) -> String {
    let body = [
        cpu(&hardware.cpu),
        motherboard(&hardware.motherboard),
        memory_modules(&hardware.memory_modules),
        gpus(&hardware.gpus),
        physical_drives(&hardware.drives),
    ]
    .concat();
    section("Hardware", &body)
}

fn cpu(field: &Field<Cpu>) -> String {
    match field.value() {
        Some(cpu) => item(
            "processor",
            &[
                field_row("name", &cpu.name, ToString::to_string),
                field_row("physical cores", &cpu.physical_cores, ToString::to_string),
                field_row("logical cores", &cpu.logical_cores, ToString::to_string),
            ]
            .concat(),
        ),
        None => missing("processor", field),
    }
}

fn motherboard(field: &Field<Motherboard>) -> String {
    match field.value() {
        Some(board) => item(
            "motherboard",
            &[
                field_row("manufacturer", &board.manufacturer, ToString::to_string),
                field_row("product", &board.product, ToString::to_string),
                field_row("version", &board.version, ToString::to_string),
            ]
            .concat(),
        ),
        None => missing("motherboard", field),
    }
}

fn memory_modules(field: &Field<Vec<MemoryModule>>) -> String {
    items("memory modules", field, |i, module| {
        item(
            &format!("memory module {}", i + 1),
            &[
                field_row("slot", &module.slot, ToString::to_string),
                field_row("manufacturer", &module.manufacturer, ToString::to_string),
                field_row("part number", &module.part_number, ToString::to_string),
                field_row("capacity", &module.capacity_bytes, |b| gib(*b)),
                field_row("speed", &module.speed_mhz, |mhz| format!("{mhz} MHz")),
            ]
            .concat(),
        )
    })
}

fn gpus(field: &Field<Vec<Gpu>>) -> String {
    items("graphics adapters", field, |i, gpu| {
        item(
            &format!("graphics adapter {}", i + 1),
            &[
                field_row("name", &gpu.name, ToString::to_string),
                field_row("driver version", &gpu.driver_version, ToString::to_string),
                field_row("processor", &gpu.processor, ToString::to_string),
            ]
            .concat(),
        )
    })
}

fn physical_drives(field: &Field<Vec<PhysicalDrive>>) -> String {
    items("physical drives", field, |_, drive| {
        item(
            &format!("drive {}", drive.index),
            &[
                field_row("model", &drive.model, ToString::to_string),
                field_row("interface", &drive.interface, ToString::to_string),
                field_row("size", &drive.size_bytes, |b| gib(*b)),
                field_row("media type", &drive.media_type, ToString::to_string),
            ]
            .concat(),
        )
    })
}

fn storage(storage: &Storage) -> String {
    let body = [
        items("volumes", &storage.volumes, |_, volume| {
            volume_block(volume)
        }),
        items("drive health", &storage.drive_health, |_, health| {
            health_block(health)
        }),
    ]
    .concat();
    section("Storage", &body)
}

fn volume_block(volume: &Volume) -> String {
    let used = match used_percent(volume) {
        Some(percent) => format!("{percent} percent"),
        None => "unknown".to_string(),
    };
    item(
        &volume.mount,
        &[
            field_row("filesystem", &volume.filesystem, ToString::to_string),
            row("total", &gib(volume.total_bytes)),
            row("free", &gib(volume.available_bytes)),
            row("used", &used),
            row("removable", yes_no(volume.removable)),
        ]
        .concat(),
    )
}

fn health_block(health: &DriveHealth) -> String {
    item(
        &health.model,
        &[
            field_row("health status", &health.health_status, ToString::to_string),
            field_row("predicts failure", &health.predicts_failure, |flag| {
                yes_no(*flag).to_string()
            }),
        ]
        .concat(),
    )
}

fn startup(snapshot: &Snapshot) -> String {
    let body = items("startup entries", &snapshot.startup, |_, entry| {
        startup_block(entry)
    });
    section("Startup", &body)
}

fn startup_block(entry: &StartupEntry) -> String {
    item(
        &entry.name,
        &[
            row("location", location(entry.location)),
            row("command", &entry.command),
            opt_row("program", &entry.program_path),
            field_row("publisher", &entry.publisher, ToString::to_string),
        ]
        .concat(),
    )
}

fn location(location: StartupLocation) -> &'static str {
    match location {
        StartupLocation::RegistryCurrentUser => "registry, current user",
        StartupLocation::RegistryLocalMachine => "registry, all users",
        StartupLocation::StartupFolderCurrentUser => "startup folder, current user",
        StartupLocation::StartupFolderAllUsers => "startup folder, all users",
    }
}

fn drivers(snapshot: &Snapshot) -> String {
    let body = items("drivers", &snapshot.drivers, |_, driver| {
        driver_block(driver)
    });
    section("Drivers", &body)
}

fn driver_block(driver: &Driver) -> String {
    let name = driver.device_name.as_deref().unwrap_or("no device name");
    item(
        name,
        &[
            field_row("provider", &driver.provider, ToString::to_string),
            field_row("version", &driver.version, ToString::to_string),
            field_row("date", &driver.date, ToString::to_string),
            opt_row("device class", &driver.device_class),
            opt_row("inf file", &driver.inf_name),
        ]
        .concat(),
    )
}

fn gaps(report: &Report) -> String {
    let unavailable: String = report
        .unavailable
        .iter()
        .map(|gap| {
            format!(
                "<tr><th>{}</th><td class=\"muted\">not available: {}</td></tr>\n",
                escape(&gap.area),
                escape(&gap.reason)
            )
        })
        .collect();
    let failures: String = report
        .failures
        .iter()
        .map(|failure| {
            format!(
                "<tr><th>{}</th><td class=\"failed\">could not read: {}</td></tr>\n",
                escape(&failure.area),
                escape(&failure.error)
            )
        })
        .collect();
    [
        section("Not available on this system", &gap_table(&unavailable)),
        section("Could not read", &gap_table(&failures)),
    ]
    .concat()
}

fn gap_table(rows: &str) -> String {
    if rows.is_empty() {
        return "<p class=\"muted\">none</p>\n".to_string();
    }
    table(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_handles_markup_and_quotes() {
        assert_eq!(
            escape("<a href=\"x\">'&'</a>"),
            "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;"
        );
    }

    #[test]
    fn unavailable_value_is_muted_and_not_a_failure() {
        let cell = field_cell(
            &Field::<String>::unavailable("not reported"),
            ToString::to_string,
        );
        assert_eq!(
            cell,
            "<span class=\"muted\">not available: not reported</span>"
        );
        assert!(!cell.contains("could not read"));
    }

    #[test]
    fn failed_value_says_could_not_read() {
        let cell = field_cell(
            &Field::<String>::failed("access denied"),
            ToString::to_string,
        );
        assert_eq!(
            cell,
            "<span class=\"failed\">could not read: access denied</span>"
        );
    }

    #[test]
    fn available_value_is_escaped() {
        let cell = field_cell(&Field::available("a<b".to_string()), ToString::to_string);
        assert_eq!(cell, "a&lt;b");
    }

    #[test]
    fn device_names_and_commands_cannot_inject_markup() {
        use crate::diagnostics::sample;
        use crate::model::{Driver, StartupEntry, StartupLocation};

        let hostile = "<script>alert(1)</script>\"><img src=x onerror=alert(2)>";
        let mut snapshot = sample::snapshot();
        snapshot.drivers = Field::available(vec![Driver {
            device_name: Some(hostile.to_string()),
            provider: Field::available(hostile.to_string()),
            version: Field::unavailable(hostile),
            date: Field::failed(hostile),
            device_class: None,
            inf_name: Some(hostile.to_string()),
        }]);
        snapshot.startup = Field::available(vec![StartupEntry {
            name: hostile.to_string(),
            location: StartupLocation::StartupFolderCurrentUser,
            command: hostile.to_string(),
            program_path: Some(hostile.to_string()),
            publisher: Field::available(hostile.to_string()),
        }]);
        let report = crate::reports::build(snapshot).unwrap();
        let html = render(&report);
        assert!(!html.contains("<script"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("\"><"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }
}
