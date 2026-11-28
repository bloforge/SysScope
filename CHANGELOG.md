# Changelog

## Unreleased

- Window redesign: grouped sidebar, a card for each section, aligned values, and smaller tables that wrap instead of running off the window.

## 0.1.0 - 2026-11-28

- Dashboard with CPU and memory graphs, uptime, the operating system, and the space on each drive.
- Hardware page: processor, motherboard, memory modules, graphics adapters, and physical drives.
- Storage page: volumes, and each drive's Windows health status and failure prediction.
- Startup page: `Run` and `RunOnce` entries, the two Startup folders, and the publisher where the file names one.
- Drivers page: installed signed drivers, with provider, version, date, and device class.
- Diagnostics: checks for full drives, drive failure predictions, drive health status, low memory, and long uptime.
- Reports as JSON or HTML, saved from the window to `Documents\SysScope`, or written with `sysscope report`.
- Command line: `sysscope report --json`, `--html`, and `--out <folder>`.
- Settings for the refresh rate, the length of the graphs, and whether the reason for a missing value is shown. Stored in `%APPDATA%\SysScope\settings.toml`.
- Read only. No registry writes, service changes, or driver changes.
- Reports write the user profile path as `%USERPROFILE%`.
- Missing values and failed reads are shown apart.
