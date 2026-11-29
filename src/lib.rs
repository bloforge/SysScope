//! SysScope: Windows system diagnostics, with tune-ups that the person starts with a button.
//!
//! The collectors read the system, the diagnostics turn what they read into findings, and the
//! reports write it out. The `optimize` module holds the changes, and each one runs only when the
//! person presses its button. The window in `gui` shows what the other modules return.

pub mod collectors;
pub mod config;
pub mod diagnostics;
pub mod feedback;
pub mod model;
pub mod optimize;
pub mod platform;
pub mod reports;

#[cfg(feature = "gui")]
pub mod gui;
