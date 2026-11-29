//! Changes that a person asks for by pressing a button: trimming memory, boosting the CPU for the
//! app in front, turning startup programs off, and emptying the user's temp folder. Nothing in here
//! runs on its own, and a CPU boost is put back on undo or when the window closes. The collectors
//! and diagnostics still only read.

pub mod cpu;
pub mod junk;
pub mod memory;
pub mod startup;

#[cfg(windows)]
use std::ffi::c_void;

#[cfg(windows)]
pub(crate) const PROCESS_SET_QUOTA: u32 = 0x0100;
#[cfg(windows)]
pub(crate) const PROCESS_SET_INFORMATION: u32 = 0x0200;
#[cfg(windows)]
pub(crate) const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
#[cfg(windows)]
pub(crate) const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct FileTime {
    low: u32,
    high: u32,
}

#[cfg(windows)]
unsafe extern "system" {
    fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetProcessTimes(
        process: *mut c_void,
        creation: *mut FileTime,
        exit: *mut FileTime,
        kernel: *mut FileTime,
        user: *mut FileTime,
    ) -> i32;
}

/// An open process handle. It is closed when dropped, so no return path can leak it.
#[cfg(windows)]
pub(crate) struct ProcessHandle(*mut c_void);

#[cfg(windows)]
impl ProcessHandle {
    /// None when the program has already ended or Windows refuses the access.
    pub(crate) fn open(pid: u32, access: u32) -> Option<Self> {
        // SAFETY: a plain system call. The handle is checked for null before it is wrapped.
        let handle = unsafe { OpenProcess(access, 0, pid) };
        (!handle.is_null()).then_some(Self(handle))
    }

    pub(crate) fn raw(&self) -> *mut c_void {
        self.0
    }

    /// When the program started, as a FILETIME. A pid can be reused by a new program, so this is
    /// what tells the two apart.
    pub(crate) fn started_at(&self) -> Option<u64> {
        let mut created = FileTime::default();
        let mut exited = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        // SAFETY: the handle is open, and every out pointer refers to a local value.
        let ok =
            unsafe { GetProcessTimes(self.0, &mut created, &mut exited, &mut kernel, &mut user) }
                != 0;
        ok.then(|| (u64::from(created.high) << 32) | u64::from(created.low))
    }
}

#[cfg(windows)]
impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcess and is closed only here.
        unsafe { CloseHandle(self.0) };
    }
}
