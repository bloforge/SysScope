//! The desktop window. It shows what the collectors, diagnostics, and reports return. It never
//! reads the system itself, so the window stays responsive.

mod app;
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
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([860.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "SysScope",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(app::SysScopeApp::new(cc)))
        }),
    )
    .map_err(|err| anyhow!("failed to open the window: {err}"))
}

/// egui's built-in font covers Latin text. Windows' own fonts are added as fallbacks, so other
/// scripts still show. A missing font file is skipped, and the window still opens.
fn install_fonts(ctx: &egui::Context) {
    use eframe::egui::{FontData, FontDefinitions, FontFamily};
    use std::sync::Arc;

    let mut fonts = FontDefinitions::default();
    for (name, path) in [
        ("segoe-ui", "C:/Windows/Fonts/segoeui.ttf"),
        ("yahei", "C:/Windows/Fonts/msyh.ttc"),
    ] {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        fonts
            .font_data
            .insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push(name.to_string());
        }
    }
    ctx.set_fonts(fonts);
}
