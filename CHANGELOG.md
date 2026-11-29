# Changelog

## 0.2.0 - 2026-11-29

- Window redesign: grouped sidebar, a card for each section, aligned values, and tables that wrap in a narrow window. The sidebar no longer shows the live status.
- New look: pure black, white type, small corners, and grey-to-white gradients on every gauge, bar, and graph. White glow on the primary buttons, the selected row, and the gauge, bar, and graph tips.
- Dashboard: radial gauges for CPU and memory, graphs that change colour with the reading, and the boost cards.
- Optimize page: CPU boost raises the app you are using to above normal priority and lowers background programs. Undo, and closing SysScope, put every priority back. Memory boost trims the memory of running programs; nothing is closed. Junk cleanup scans, then a second press cleans the user's temp folder.
- CPU boost leaves programs in the Windows folder unchanged.
- Memory trim skips protected programs: explorer, dwm, audiodg, sihost, ctfmon, and winlogon.
- Startup page: an on and off switch for this user's Run entries, the same way Task Manager does it. A name that is not one of those entries changes nothing and returns an error.
- First run: a note with a star rating. Send feedback opens a new issue in the browser with the rating filled in, and you submit it there. Dismiss hides the note for good.
- Custom title bar: Windows' own title bar is hidden. The window has its own minimize, maximize, and close buttons, drags from the bar, and resizes from its edges and corner.
- Maximize fills the work area of the window's monitor. The button reads restore while the window is maximized.
- Window buttons show a pressed state. Edge resizing no longer takes clicks from the close button or scroll bars.
- A failed job no longer leaves a spinner or a disabled button.
- The first-run note scrolls on a short window.
- The About text and `--help` wording are reworded.
- Small windows: the tiles and graphs stack into two columns or one, the navigation pane narrows, and the sidebar scrolls so every page stays reachable.
- Release builds open without a console window. `sysscope report` still prints to the console it was started from.
- Group names, stat labels, and column headings are in Title Case. The About button reads About.
- The app no longer says it is read only. It reads by default and changes things only when a button is pressed. The collectors still only read.
- Failed reads say "could not read", not "not available".
- Driver dates show the local day.
- Settings out of range are clamped on load. A negative number counts as zero.
- The 0.1.0 notes listed a `--html` flag that does not exist. HTML is the default, and `--json` writes JSON instead.
- Diagnostic messages start with a capital letter, and the first-run buttons are in Title Case.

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
