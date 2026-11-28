//! SysScope: read-only Windows system diagnostics.
//!
//! The collectors read the system, the diagnostics turn what they read into findings, and the
//! reports write it out. The window in `gui` only shows what the other modules return.

pub mod collectors;
pub mod config;
pub mod diagnostics;
pub mod model;
pub mod platform;
pub mod reports;

#[cfg(feature = "gui")]
pub mod gui;
