//! The desktop window. It shows what the collectors, diagnostics, and reports return, and runs the
//! few changes the person asks for. It never reads the system itself, so the window stays
//! responsive.

mod app;
mod native;
mod pages;
mod theme;
mod widgets;
mod worker;

use anyhow::{Result, anyhow};
use eframe::egui;

/// Opens the window and blocks until it closes.
pub fn run() -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SysScope")
            // The window draws its own title bar, with its own minimize, maximize and close.
            .with_decorations(false)
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([860.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "SysScope",
        options,
        Box::new(|cc| Ok(Box::new(app::SysScopeApp::new(cc)))),
    )
    .map_err(|err| anyhow!("failed to open the window: {err}"))
}
