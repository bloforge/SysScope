//! Windows implementation of the platform layer. PowerShell and the registry are the only two
//! sources. Both are read-only here: queries never change anything on the system.

use super::{QueryError, RegistryRoot};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Keeps PowerShell from opening a console window. The window runs queries in the background,
/// and without this flag every query would flash a command prompt.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Runs a read-only PowerShell expression and returns its objects as JSON rows. The script must
/// not change anything. The output is always UTF-8, and the query is stopped after `timeout`.
pub fn query_rows(script: &str, timeout: Duration) -> Result<Vec<serde_json::Value>, QueryError> {
    let full = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $ProgressPreference = 'SilentlyContinue'; ({script}) | ConvertTo-Json -Depth 4 -Compress"
    );
    let mut child = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &full,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|err| QueryError::Failed(format!("could not start powershell: {err}")))?;

    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let reader = thread::spawn(move || {
        let mut out = String::new();
        if let Some(pipe) = stdout.as_mut() {
            let _ = pipe.read_to_string(&mut out);
        }
        let mut err = String::new();
        if let Some(pipe) = stderr.as_mut() {
            let _ = pipe.read_to_string(&mut err);
        }
        (out, err)
    });

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(QueryError::Timeout(timeout.as_secs()));
                }
                thread::sleep(Duration::from_millis(40));
            }
            Err(err) => return Err(QueryError::Failed(format!("query failed: {err}"))),
        }
    };

    let (out, err) = reader.join().unwrap_or_default();
    if !status.success() {
        let text = err.trim();
        if text.to_ascii_lowercase().contains("access is denied")
            || text.to_ascii_lowercase().contains("unauthorizedaccess")
        {
            return Err(QueryError::AccessDenied);
        }
        let message = if text.is_empty() {
            "the query failed".to_string()
        } else {
            text.lines().next().unwrap_or(text).to_string()
        };
        return Err(QueryError::Failed(message));
    }
    super::parse_rows(&out)
}

/// Lists the value names and their text data under a registry key. Read only.
pub fn read_registry_values(
    root: RegistryRoot,
    key: &str,
) -> Result<Vec<(String, String)>, QueryError> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

    let predef = match root {
        RegistryRoot::CurrentUser => HKEY_CURRENT_USER,
        RegistryRoot::LocalMachine => HKEY_LOCAL_MACHINE,
    };
    let sub = match RegKey::predef(predef).open_subkey_with_flags(key, KEY_READ) {
        Ok(sub) => sub,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err(QueryError::AccessDenied);
        }
        Err(err) => {
            return Err(QueryError::Failed(format!(
                "could not open the registry key: {err}"
            )));
        }
    };

    let mut values = Vec::new();
    for item in sub.enum_values() {
        let Ok((name, _)) = item else { continue };
        // Only text values are startup commands. Anything else is skipped rather than guessed at.
        if let Ok(text) = sub.get_value::<String, _>(&name) {
            values.push((name, text));
        }
    }
    Ok(values)
}
