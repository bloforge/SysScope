//! Command-line entry point. With no arguments, opens the window.

// Release builds are windows-subsystem programs, so opening the window shows no console behind it.
// Command-line use attaches to the console it was started from, so its output still appears.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use sysscope::reports::{self, Format};

#[derive(Parser)]
#[command(name = "sysscope", version, about = env!("CARGO_PKG_DESCRIPTION"))]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Write a report of everything SysScope can read
    Report {
        /// Write a JSON report instead of HTML
        #[arg(long)]
        json: bool,
        /// Folder to write the report into
        #[arg(long, default_value = "sysscope-reports")]
        out: PathBuf,
    },
}

fn main() {
    // Any argument means the command line is in use, so its output (help, errors, the report path)
    // must reach the console before anything is printed.
    if std::env::args_os().len() > 1 {
        attach_parent_console();
    }
    if let Err(err) = run() {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}

/// Points standard output and error at the console this program was started from. Does nothing
/// when there is no such console, such as when the window is opened from the Start menu.
#[cfg(windows)]
fn attach_parent_console() {
    use std::ffi::c_void;
    use std::ptr;

    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const STD_ERROR_HANDLE: u32 = (-12i32) as u32;

    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *mut c_void,
            disposition: u32,
            flags: u32,
            template: *mut c_void,
        ) -> *mut c_void;
        fn SetStdHandle(handle_id: u32, handle: *mut c_void) -> i32;
    }

    // SAFETY: the name is a nul-terminated UTF-16 string that lives for the call. The new handle is
    // only installed when Windows returns a real one.
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return;
        }
        let name: Vec<u16> = "CONOUT$".encode_utf16().chain(Some(0)).collect();
        let output = CreateFileW(
            name.as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_WRITE,
            ptr::null_mut(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        );
        if !output.is_null() && output as isize != -1 {
            SetStdHandle(STD_OUTPUT_HANDLE, output);
            SetStdHandle(STD_ERROR_HANDLE, output);
        }
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Report { json, out }) => {
            let format = if json { Format::Json } else { Format::Html };
            let path = reports::export(format, &out)?;
            println!("wrote {}", path.display());
            Ok(())
        }
        None => open_window(),
    }
}

#[cfg(feature = "gui")]
fn open_window() -> Result<()> {
    sysscope::gui::run()
}

#[cfg(not(feature = "gui"))]
fn open_window() -> Result<()> {
    anyhow::bail!("this build has no window, use `sysscope report` instead")
}
