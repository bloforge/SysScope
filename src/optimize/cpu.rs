//! CPU boost: gives the app you were using more processor time. The app in front goes to above
//! normal priority, and background programs drop to below normal. Each priority is recorded before
//! it changes, so Undo puts every one back. Nothing is closed, and programs that Windows relies on
//! are never touched.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use sysinfo::{ProcessesToUpdate, System};

#[cfg(windows)]
use super::{PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, ProcessHandle};
#[cfg(windows)]
use std::ffi::c_void;

/// Programs the desktop and the sound depend on. Their priority is never changed.
const PROTECTED: [&str; 7] = [
    "explorer.exe",
    "dwm.exe",
    "audiodg.exe",
    "sihost.exe",
    "ctfmon.exe",
    "winlogon.exe",
    "sysscope.exe",
];

const NORMAL: u32 = 0x0000_0020;
const BELOW_NORMAL: u32 = 0x0000_4000;
const ABOVE_NORMAL: u32 = 0x0000_8000;

/// One priority that the boost changed. `original` is the class it had before. `started` is when
/// the program began, so a restore cannot touch a different program that later got the same pid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub pid: u32,
    pub original: u32,
    pub started: u64,
}

/// What a boost did. An empty `changes` means nothing was boosted and nothing is active.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CpuBoost {
    pub changes: Vec<Change>,
    /// The name of the app that was raised, when one was.
    pub raised: Option<String>,
    /// How many background programs were lowered.
    pub lowered: usize,
}

impl CpuBoost {
    pub fn is_active(&self) -> bool {
        !self.changes.is_empty()
    }
}

/// True for programs whose priority is never changed. The name is compared without case.
pub fn is_protected(name: &str) -> bool {
    PROTECTED
        .iter()
        .any(|known| known.eq_ignore_ascii_case(name))
}

/// Raises the app in front and lowers background programs. Priorities that are not normal are
/// left as they are, so a boost never overrides a choice someone else made.
pub fn boost() -> Result<CpuBoost, String> {
    let mut sys = System::new().map_err(|err| format!("could not list programs: {err}"))?;
    let _ = sys.refresh_processes(ProcessesToUpdate::All, true);

    let own = std::process::id();
    let front = front_app_pid(own);
    let windows = windows_folder();
    let mut boost = CpuBoost::default();

    for (pid, process) in sys.processes() {
        let id = pid.as_u32();
        // Pids 0 and 4 belong to the kernel and the system process.
        if id == own || id <= 4 || !may_change(process.name(), process.exe(), &windows) {
            continue;
        }
        let name = process.name().to_string_lossy().to_ascii_lowercase();
        if Some(id) == front {
            if let Some(change) = set_priority(id, ABOVE_NORMAL, NORMAL) {
                boost.changes.push(change);
                boost.raised = Some(name);
            }
        } else if let Some(change) = set_priority(id, BELOW_NORMAL, NORMAL) {
            boost.changes.push(change);
            boost.lowered += 1;
        }
    }
    Ok(boost)
}

/// Puts back the priorities a boost changed. A program that has closed, or whose pid now belongs
/// to a different program, is skipped. Returns how many were restored.
pub fn restore(changes: &[Change]) -> usize {
    changes
        .iter()
        .filter(|change| write_priority(change))
        .count()
}

/// Programs a boost may change. Protected programs and anything that runs from the Windows folder
/// are never changed. A program whose location cannot be read is left alone too.
fn may_change(name: &OsStr, exe: Option<&Path>, windows: &Path) -> bool {
    if is_protected(&name.to_string_lossy()) {
        return false;
    }
    exe.is_some_and(|exe| !is_inside(exe, windows))
}

/// The Windows folder, such as C:\Windows.
fn windows_folder() -> PathBuf {
    std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("windir"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

/// True when `path` is inside `folder`. Case and slash direction do not matter, as on Windows.
fn is_inside(path: &Path, folder: &Path) -> bool {
    let mut folder = lower_windows_path(folder);
    if !folder.ends_with('\\') {
        folder.push('\\');
    }
    lower_windows_path(path).starts_with(&folder)
}

fn lower_windows_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase()
}

/// Sets a program's priority class back to the one it had, when it is still the same program.
#[cfg(windows)]
fn write_priority(change: &Change) -> bool {
    unsafe extern "system" {
        fn SetPriorityClass(process: *mut c_void, priority_class: u32) -> i32;
    }

    let Some(handle) = ProcessHandle::open(
        change.pid,
        PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
    ) else {
        return false;
    };
    if handle.started_at() != Some(change.started) {
        return false;
    }
    // SAFETY: the handle is open with the access SetPriorityClass needs.
    unsafe { SetPriorityClass(handle.raw(), change.original) != 0 }
}

#[cfg(not(windows))]
fn write_priority(_change: &Change) -> bool {
    false
}

/// Sets a program's priority class, but only when it currently has `expected`. Returns the change
/// made, or None when the program was left alone or access was refused.
#[cfg(windows)]
fn set_priority(pid: u32, new_class: u32, expected: u32) -> Option<Change> {
    unsafe extern "system" {
        fn GetPriorityClass(process: *mut c_void) -> u32;
        fn SetPriorityClass(process: *mut c_void, priority_class: u32) -> i32;
    }

    let handle = ProcessHandle::open(
        pid,
        PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
    )?;
    let started = handle.started_at()?;
    // SAFETY: the handle is open with query and set access.
    let original = unsafe { GetPriorityClass(handle.raw()) };
    if original != expected {
        return None;
    }
    // SAFETY: as above.
    if unsafe { SetPriorityClass(handle.raw(), new_class) } == 0 {
        return None;
    }
    Some(Change {
        pid,
        original,
        started,
    })
}

#[cfg(not(windows))]
fn set_priority(_pid: u32, _new_class: u32, _expected: u32) -> Option<Change> {
    None
}

/// The process of the app the person was using. When SysScope itself is in front, this is the
/// visible window just under it in the stacking order.
#[cfg(windows)]
fn front_app_pid(own: u32) -> Option<u32> {
    const GW_HWNDNEXT: u32 = 2;
    const MAX_WINDOWS_WALKED: usize = 200;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindow(window: *mut c_void, relation: u32) -> *mut c_void;
        fn GetWindowThreadProcessId(window: *mut c_void, process_id: *mut u32) -> u32;
        fn IsWindowVisible(window: *mut c_void) -> i32;
        fn IsIconic(window: *mut c_void) -> i32;
    }

    // SAFETY: the window handles come straight from the system and are only compared and queried.
    unsafe {
        let mut window = GetForegroundWindow();
        for _ in 0..MAX_WINDOWS_WALKED {
            if window.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(window, &mut pid);
            let shown = IsWindowVisible(window) != 0 && IsIconic(window) == 0;
            if shown && pid != 0 && pid != own {
                return Some(pid);
            }
            window = GetWindow(window, GW_HWNDNEXT);
        }
    }
    None
}

#[cfg(not(windows))]
fn front_app_pid(_own: u32) -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_programs_match_without_case() {
        assert!(is_protected("Explorer.EXE"));
        assert!(is_protected("dwm.exe"));
        assert!(!is_protected("discord.exe"));
    }

    #[test]
    fn protected_programs_stay_protected_wherever_they_run() {
        let windows = Path::new(r"C:\Windows");
        let exe = Path::new(r"C:\Program Files\Tools\dwm.exe");
        assert!(!may_change(OsStr::new("dwm.exe"), Some(exe), windows));
    }

    #[test]
    fn programs_that_run_from_the_windows_folder_are_never_changed() {
        let windows = Path::new(r"C:\Windows");
        let exe = Path::new(r"c:\windows\system32\RuntimeBroker.exe");
        assert!(!may_change(
            OsStr::new("RuntimeBroker.exe"),
            Some(exe),
            windows
        ));
    }

    #[test]
    fn other_programs_can_change() {
        let windows = Path::new(r"C:\Windows");
        let exe = Path::new(r"C:\Program Files\Tools\editor.exe");
        assert!(may_change(OsStr::new("editor.exe"), Some(exe), windows));
    }

    #[test]
    fn a_program_with_an_unknown_location_is_left_alone() {
        let windows = Path::new(r"C:\Windows");
        assert!(!may_change(OsStr::new("editor.exe"), None, windows));
    }

    #[test]
    fn the_windows_folder_check_respects_folder_edges() {
        let windows = Path::new(r"C:\Windows");
        assert!(is_inside(Path::new(r"C:\WINDOWS\system32\a.exe"), windows));
        assert!(!is_inside(Path::new(r"C:\Windows2\a.exe"), windows));
    }

    #[test]
    fn an_empty_boost_is_not_active() {
        assert!(!CpuBoost::default().is_active());
    }

    #[test]
    fn a_boost_with_changes_is_active() {
        let boost = CpuBoost {
            changes: vec![Change {
                pid: 10,
                original: NORMAL,
                started: 1,
            }],
            raised: None,
            lowered: 1,
        };
        assert!(boost.is_active());
    }

    #[test]
    fn restoring_nothing_restores_nothing() {
        assert_eq!(restore(&[]), 0);
    }
}
