//! Turns startup programs on and off the way Task Manager does. Windows keeps a small marker for
//! each startup entry in the StartupApproved key. Turning an entry off writes a "disabled" marker
//! and leaves the entry itself where it is, so turning it back on is one click. Only entries for
//! this user are changed. Entries for all users need an administrator, so they are never touched.

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ENABLED: u8 = 0x02;
const DISABLED: u8 = 0x03;
const MARKER_LEN: usize = 12;

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const APPROVED_RUN_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// Windows' marker for one startup entry: a 4-byte state, then the time it was turned off as a
/// FILETIME. The time is zero when the entry is on.
pub fn marker(enabled: bool, disabled_at: u64) -> Vec<u8> {
    let mut bytes = vec![0u8; MARKER_LEN];
    if enabled {
        bytes[0] = ENABLED;
    } else {
        bytes[0] = DISABLED;
        bytes[4..].copy_from_slice(&disabled_at.to_le_bytes());
    }
    bytes
}

/// True when the marker says the entry is off.
pub fn is_disabled(marker: &[u8]) -> bool {
    marker.first() == Some(&DISABLED)
}

/// The current time as a Windows FILETIME: 100-nanosecond ticks since 1601-01-01.
pub fn filetime_now() -> u64 {
    filetime_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default(),
    )
}

/// Converts time since the Unix epoch into a FILETIME.
fn filetime_from(since_unix: Duration) -> u64 {
    const EPOCH_OFFSET_SECS: u64 = 11_644_473_600;
    (since_unix.as_secs() + EPOCH_OFFSET_SECS) * 10_000_000
        + u64::from(since_unix.subsec_nanos() / 100)
}

/// The startup entries this user has in the Run key, each with whether it is on. An entry with no
/// marker is on, which is how Windows treats it.
#[cfg(windows)]
pub fn user_states() -> Result<HashMap<String, bool>, String> {
    use std::io::ErrorKind;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) {
        Ok(key) => key,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(err) => return Err(format!("could not open the Run key: {err}")),
    };
    // Without this key, Windows has never turned an entry off, so every entry is on.
    let approved = hkcu.open_subkey_with_flags(APPROVED_RUN_KEY, KEY_READ).ok();

    let mut states = HashMap::new();
    for item in run.enum_values() {
        let Ok((name, _)) = item else {
            continue;
        };
        let disabled = approved
            .as_ref()
            .and_then(|key| key.get_raw_value(&name).ok())
            .is_some_and(|value| is_disabled(&value.bytes));
        states.insert(name, !disabled);
    }
    Ok(states)
}

/// Turns one of this user's startup entries on or off. Only its marker is written. A name that is
/// not one of this user's Run entries is refused, so no stray marker is ever created.
#[cfg(windows)]
pub fn set_enabled(name: &str, enabled: bool) -> Result<(), String> {
    use std::borrow::Cow;
    use std::io::ErrorKind;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, RegType};
    use winreg::{RegKey, RegValue};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run = hkcu
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .map_err(|err| format!("could not open the Run key: {err}"))?;
    match run.get_raw_value(name) {
        Ok(_) => {}
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Err(format!("{name} is not a startup entry for this user"));
        }
        Err(err) => return Err(format!("could not read {name}: {err}")),
    }

    let (approved, _) = hkcu
        .create_subkey(APPROVED_RUN_KEY)
        .map_err(|err| format!("could not open the StartupApproved key: {err}"))?;
    let value = RegValue {
        bytes: Cow::Owned(marker(enabled, filetime_now())),
        vtype: RegType::REG_BINARY,
    };
    approved
        .set_raw_value(name, &value)
        .map_err(|err| format!("could not change {name}: {err}"))
}

#[cfg(not(windows))]
pub fn user_states() -> Result<HashMap<String, bool>, String> {
    Ok(HashMap::new())
}

#[cfg(not(windows))]
pub fn set_enabled(_name: &str, _enabled: bool) -> Result<(), String> {
    Err("startup changes only work on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabled_marker_is_all_zero_after_the_state() {
        let bytes = marker(true, 123);
        assert_eq!(bytes.len(), 12);
        assert_eq!(bytes[0], 0x02);
        assert!(bytes[4..].iter().all(|byte| *byte == 0));
        assert!(!is_disabled(&bytes));
    }

    #[test]
    fn disabled_marker_keeps_the_time_it_was_turned_off() {
        let bytes = marker(false, 0x0102_0304_0506_0708);
        assert_eq!(bytes.len(), 12);
        assert_eq!(bytes[0], 0x03);
        assert_eq!(&bytes[4..], &0x0102_0304_0506_0708u64.to_le_bytes());
        assert!(is_disabled(&bytes));
    }

    #[test]
    fn short_or_empty_markers_count_as_enabled() {
        assert!(!is_disabled(&[]));
        assert!(!is_disabled(&[0x02, 0, 0]));
    }

    #[test]
    fn the_unix_epoch_is_the_filetime_1970() {
        assert_eq!(filetime_from(Duration::ZERO), 116_444_736_000_000_000);
    }

    #[test]
    fn filetime_counts_hundred_nanosecond_ticks() {
        assert_eq!(
            filetime_from(Duration::new(1, 100)),
            116_444_736_010_000_001
        );
    }

    #[test]
    fn filetime_now_is_after_the_year_2000() {
        // 2000-01-01 as a FILETIME is 125911584000000000.
        assert!(filetime_now() > 125_911_584_000_000_000);
    }
}
