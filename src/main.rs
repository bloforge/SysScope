//! Command-line entry point. With no arguments, opens the window.

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use sysscope::reports::{self, Format};

#[derive(Parser)]
#[command(
    name = "sysscope",
    version,
    about = "Read-only Windows system diagnostics. Understand your system. Know what's happening."
)]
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
    if let Err(err) = run() {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}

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
