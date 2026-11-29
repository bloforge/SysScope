//! Startup entries from the Run keys and the Startup folders. Read only.

use crate::model::{Field, StartupEntry, StartupLocation};
use crate::platform::{
    self, QUERY_TIMEOUT, QueryError, RegistryRoot, field_from_error, ps_quote, row_string,
};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The reason for an entry whose program file is not on disk. Diagnostics looks for this text.
pub const MISSING_PROGRAM: &str = "the program file was not found";

const RUN_KEYS: [(RegistryRoot, &str, StartupLocation); 4] = [
    (
        RegistryRoot::CurrentUser,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        StartupLocation::RegistryCurrentUser,
    ),
    (
        RegistryRoot::CurrentUser,
        r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
        StartupLocation::RegistryCurrentUser,
    ),
    (
        RegistryRoot::LocalMachine,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        StartupLocation::RegistryLocalMachine,
    ),
    (
        RegistryRoot::LocalMachine,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        StartupLocation::RegistryLocalMachine,
    ),
];

const FOLDERS: [(&str, &str, StartupLocation); 2] = [
    (
        "APPDATA",
        r"Microsoft\Windows\Start Menu\Programs\Startup",
        StartupLocation::StartupFolderCurrentUser,
    ),
    (
        "ProgramData",
        r"Microsoft\Windows\Start Menu\Programs\StartUp",
        StartupLocation::StartupFolderAllUsers,
    ),
];

const EXPANDED_VARS: [&str; 7] = [
    "ProgramFiles",
    "ProgramFiles(x86)",
    "SystemRoot",
    "windir",
    "LOCALAPPDATA",
    "APPDATA",
    "ProgramData",
];

const NOT_READ: &str = "not read yet";

pub fn collect() -> Field<Vec<StartupEntry>> {
    let mut entries = Vec::new();
    let mut failures: Vec<QueryError> = Vec::new();
    let mut readable = 0;

    for (root, key, location) in RUN_KEYS {
        match platform::read_registry_values(root, key) {
            Ok(values) => {
                readable += 1;
                entries.extend(
                    values
                        .into_iter()
                        .map(|(name, command)| registry_entry(name, location, command)),
                );
            }
            Err(err) => failures.push(err),
        }
    }

    let mut files = Vec::new();
    for (base_var, sub, location) in FOLDERS {
        match read_folder(base_var, sub) {
            Ok(found) => {
                readable += 1;
                files.extend(found.into_iter().map(|path| (path, location)));
            }
            Err(err) => failures.push(err),
        }
    }
    if readable == 0 {
        return unread(&failures);
    }

    let shortcuts: Vec<String> = files
        .iter()
        .filter(|(path, _)| is_shortcut(path))
        .map(|(path, _)| path.display().to_string())
        .collect();
    let (targets, shortcut_error) = match shortcut_targets(&shortcuts) {
        Ok(map) => (map, None),
        Err(err) => (HashMap::new(), Some(err)),
    };

    entries.extend(
        files
            .iter()
            .map(|(path, location)| folder_entry(path, *location, &targets)),
    );
    fill_publishers(&mut entries, shortcut_error.as_ref());
    Field::available(entries)
}

/// Every source failed. The reasons are joined, and a read that went wrong stays failed.
fn unread(failures: &[QueryError]) -> Field<Vec<StartupEntry>> {
    let mut reasons: Vec<String> = Vec::new();
    for failure in failures {
        let text = failure.to_string();
        if !reasons.contains(&text) {
            reasons.push(text);
        }
    }
    let reason = reasons.join("; ");
    if failures
        .iter()
        .any(|failure| matches!(failure, QueryError::Failed(_)))
    {
        Field::failed(reason)
    } else {
        Field::unavailable(reason)
    }
}

fn registry_entry(name: String, location: StartupLocation, command: String) -> StartupEntry {
    let program_path = program_path_of(&command);
    StartupEntry {
        name,
        location,
        command,
        program_path,
        publisher: Field::unavailable(NOT_READ),
    }
}

/// Windows keeps these in startup folders as settings, not as programs.
fn is_folder_system_file(path: &Path) -> bool {
    // Split on both separators, so a Windows path reads the same on any system.
    let text = path.to_string_lossy();
    let name = text
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    name == "desktop.ini" || name == "thumbs.db"
}

fn read_folder(base_var: &str, sub: &str) -> Result<Vec<PathBuf>, QueryError> {
    // Windows always sets these variables. Without one there is no folder to read on this system.
    let base = std::env::var(base_var).map_err(|_| QueryError::Unsupported)?;
    let dir = Path::new(&base).join(sub);
    let items = match fs::read_dir(&dir) {
        Ok(items) => items,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) if err.kind() == ErrorKind::PermissionDenied => {
            return Err(QueryError::AccessDenied);
        }
        Err(err) => {
            return Err(QueryError::Failed(format!(
                "failed to read {}: {err}",
                dir.display()
            )));
        }
    };
    let mut files = Vec::new();
    for item in items {
        let item = item.map_err(|err| {
            QueryError::Failed(format!("failed to read {}: {err}", dir.display()))
        })?;
        if item.file_type().is_ok_and(|kind| kind.is_file()) && !is_folder_system_file(&item.path())
        {
            files.push(item.path());
        }
    }
    Ok(files)
}

fn folder_entry(
    path: &Path,
    location: StartupLocation,
    targets: &HashMap<String, String>,
) -> StartupEntry {
    let shown = path.display().to_string();
    let name = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    // A shortcut's target is a plain path with no arguments, so it is not parsed as a command.
    let target = if is_shortcut(path) {
        targets.get(&shown).cloned()
    } else {
        Some(shown.clone())
    };
    StartupEntry {
        name,
        location,
        command: target.clone().unwrap_or(shown),
        program_path: target,
        publisher: Field::unavailable(NOT_READ),
    }
}

fn is_shortcut(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
}

fn shortcut_targets(paths: &[String]) -> Result<HashMap<String, String>, QueryError> {
    if paths.is_empty() {
        return Ok(HashMap::new());
    }
    let script = format!(
        "@({}) | ForEach-Object -Begin {{ $shell = New-Object -ComObject WScript.Shell }} -Process {{ [pscustomobject]@{{ Path = $_; Target = $shell.CreateShortcut($_).TargetPath }} }}",
        quoted_list(paths)
    );
    let rows = platform::query_rows(&script, QUERY_TIMEOUT)?;
    Ok(rows
        .iter()
        .filter_map(|row| Some((path_of(row)?.to_string(), row_string(row, "Target")?)))
        .collect())
}

fn fill_publishers(entries: &mut [StartupEntry], shortcut_error: Option<&QueryError>) {
    let paths: BTreeSet<String> = entries
        .iter()
        .filter_map(|entry| entry.program_path.clone())
        .collect();
    let publishers = publisher_fields(&paths);
    for entry in entries.iter_mut() {
        entry.publisher = match &entry.program_path {
            Some(path) => publishers
                .get(path)
                .cloned()
                .unwrap_or_else(|| Field::unavailable("the publisher was not read")),
            None => no_program_field(entry.location, shortcut_error),
        };
    }
}

/// The publisher of an entry with no program path. A folder shortcut whose targets could not be
/// read shows that read's failure.
fn no_program_field(
    location: StartupLocation,
    shortcut_error: Option<&QueryError>,
) -> Field<String> {
    match location {
        StartupLocation::StartupFolderCurrentUser | StartupLocation::StartupFolderAllUsers => {
            match shortcut_error {
                Some(err) => field_from_error(err),
                None => Field::unavailable("the shortcut has no target"),
            }
        }
        StartupLocation::RegistryCurrentUser | StartupLocation::RegistryLocalMachine => {
            Field::unavailable("the entry has no program path")
        }
    }
}

fn publisher_fields(paths: &BTreeSet<String>) -> HashMap<String, Field<String>> {
    if paths.is_empty() {
        return HashMap::new();
    }
    let script = format!(
        "@({}) | ForEach-Object {{ $item = Get-Item -LiteralPath $_ -ErrorAction SilentlyContinue; [pscustomobject]@{{ Path = $_; Found = [bool]$item; Company = $item.VersionInfo.CompanyName }} }}",
        quoted_list(paths)
    );
    match platform::query_rows(&script, QUERY_TIMEOUT) {
        Ok(rows) => rows
            .iter()
            .filter_map(|row| Some((path_of(row)?.to_string(), publisher_field(row))))
            .collect(),
        Err(err) => paths
            .iter()
            .map(|path| (path.clone(), field_from_error(&err)))
            .collect(),
    }
}

fn publisher_field(row: &Value) -> Field<String> {
    if row.get("Found").and_then(Value::as_bool) != Some(true) {
        return Field::unavailable(MISSING_PROGRAM);
    }
    match row_string(row, "Company") {
        Some(company) => Field::available(company),
        None => Field::unavailable("the file does not name a publisher"),
    }
}

fn path_of(row: &Value) -> Option<&str> {
    row.get("Path")?.as_str()
}

fn quoted_list<'a>(paths: impl IntoIterator<Item = &'a String>) -> String {
    paths
        .into_iter()
        .map(|path| ps_quote(path))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The program a command starts, with the known environment variables expanded.
fn program_path_of(command: &str) -> Option<String> {
    executable_text(command).map(|path| expand_env_with(path, env_var))
}

fn executable_text(command: &str) -> Option<&str> {
    let command = command.trim();
    let text = match command.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next()?,
        None => match command.to_ascii_lowercase().find(".exe") {
            Some(end) => &command[..end + 4],
            None => command.split_whitespace().next()?,
        },
    };
    let text = text.trim();
    (!text.is_empty()).then_some(text)
}

fn env_var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn expand_env_with(text: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        let Some(len) = rest[start + 1..].find('%') else {
            break;
        };
        let name = &rest[start + 1..start + 1 + len];
        let value = EXPANDED_VARS
            .iter()
            .find(|known| known.eq_ignore_ascii_case(name))
            .and_then(|known| lookup(known));
        out.push_str(&rest[..start]);
        match value {
            Some(value) => out.push_str(&value),
            None => out.push_str(&rest[start..start + len + 2]),
        }
        rest = &rest[start + len + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fake_env(name: &str) -> Option<String> {
        match name {
            "ProgramFiles" => Some(r"C:\Program Files".to_string()),
            "ProgramFiles(x86)" => Some(r"C:\Program Files (x86)".to_string()),
            "SecretThing" => Some(r"C:\Secret".to_string()),
            _ => None,
        }
    }

    #[test]
    fn quoted_command_takes_the_quoted_path() {
        assert_eq!(
            executable_text(r#""C:\Program Files\App\app.exe" --minimized"#),
            Some(r"C:\Program Files\App\app.exe")
        );
    }

    #[test]
    fn unquoted_command_stops_at_exe() {
        assert_eq!(
            executable_text(r#"C:\Tools\app.exe /quiet "a b""#),
            Some(r"C:\Tools\app.exe")
        );
    }

    #[test]
    fn unquoted_path_with_spaces_keeps_the_whole_path() {
        assert_eq!(
            executable_text(r"C:\Program Files\App\app.exe"),
            Some(r"C:\Program Files\App\app.exe")
        );
    }

    #[test]
    fn command_without_exe_uses_the_first_token() {
        assert_eq!(executable_text("notepad /n"), Some("notepad"));
    }

    #[test]
    fn blank_command_has_no_program() {
        assert_eq!(executable_text("   "), None);
        assert_eq!(executable_text(r#""""#), None);
    }

    #[test]
    fn known_variables_are_expanded() {
        assert_eq!(
            expand_env_with(r"%ProgramFiles%\App\app.exe", fake_env),
            r"C:\Program Files\App\app.exe"
        );
    }

    #[test]
    fn variable_names_match_without_case() {
        assert_eq!(
            expand_env_with(r"%programfiles(x86)%\App\app.exe", fake_env),
            r"C:\Program Files (x86)\App\app.exe"
        );
    }

    #[test]
    fn other_variables_are_left_as_written() {
        assert_eq!(
            expand_env_with(r"%SecretThing%\app.exe", fake_env),
            r"%SecretThing%\app.exe"
        );
    }

    #[test]
    fn publisher_comes_from_the_file() {
        let row = json!({"Path": r"C:\Test\app.exe", "Found": true, "Company": "Test Publisher"});
        assert_eq!(
            publisher_field(&row),
            Field::available("Test Publisher".to_string())
        );
    }

    #[test]
    fn blank_publisher_is_unavailable() {
        let row = json!({"Path": r"C:\Test\app.exe", "Found": true, "Company": "   "});
        assert_eq!(
            publisher_field(&row),
            Field::unavailable("the file does not name a publisher")
        );
    }

    #[test]
    fn missing_file_has_no_publisher_to_read() {
        let row = json!({"Path": r"C:\Test\gone.exe", "Found": false, "Company": null});
        assert_eq!(
            publisher_field(&row),
            Field::unavailable("the program file was not found")
        );
    }
}

#[cfg(test)]
mod folder_file_tests {
    use super::*;

    #[test]
    fn windows_settings_files_are_not_startup_programs() {
        assert!(is_folder_system_file(Path::new(
            r"C:\Users\x\Startup\desktop.ini"
        )));
        assert!(is_folder_system_file(Path::new(
            r"C:\Users\x\Startup\Thumbs.db"
        )));
        assert!(!is_folder_system_file(Path::new(
            r"C:\Users\x\Startup\Launcher.lnk"
        )));
    }

    #[test]
    fn a_failed_source_makes_the_whole_list_failed_only_when_nothing_was_read() {
        let failed = vec![
            QueryError::AccessDenied,
            QueryError::Failed("could not open the registry key".to_string()),
        ];
        assert_eq!(
            unread(&failed),
            Field::failed(
                "access denied, this needs an administrator terminal; could not open the registry key"
                    .to_string()
            )
        );
        let denied = vec![QueryError::AccessDenied, QueryError::AccessDenied];
        assert_eq!(
            unread(&denied),
            Field::unavailable("access denied, this needs an administrator terminal".to_string())
        );
    }
}
