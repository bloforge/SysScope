# Architecture

SysScope is one Rust crate. It has a library (`src/lib.rs`) and one binary (`src/main.rs`). The window is part of the library, behind the `gui` feature.

## Layers

The layers are listed from the lowest to the highest. A layer uses only the layers below it. The window and the command line sit on top of everything else.

1. **Model**, `src/model.rs`. Plain data types. `Field<T>` is the key one. It is `Available` with a value, `Unavailable` with a reason, or `Failed` with an error. `Snapshot` holds one full pass over the system. The types derive serde, so reports can write them as JSON.
2. **Platform**, `src/platform/`. The only code that starts PowerShell or reads the registry.
   - `mod.rs` holds `QueryError`, the 20 second `QUERY_TIMEOUT`, `field_from_error`, `error_from_stderr`, `parse_rows`, `ps_quote`, and `row_string`.
   - `windows.rs` has `query_rows` and `read_registry_values`.
   - `other.rs` has stubs that return `QueryError::Unsupported`.
3. **Collectors**, `src/collectors/`. Each file reads one part of the system and returns model types.
   - `system.rs`: sysinfo. The `LiveSampler`, the volume list, and the operating system.
   - `hardware.rs`: WMI queries for the processor, motherboard, memory, graphics, and drives.
   - `storage.rs`: drive health, from `Get-PhysicalDisk` and the failure prediction class.
   - `startup.rs`: the Run keys, the Startup folders, shortcut targets, and publishers.
   - `drivers.rs`: `Win32_PnPSignedDriver`.
   - `mod.rs`: `collect_snapshot`, which runs the collectors once and builds a `Snapshot`.
4. **Diagnostics**, `src/diagnostics/`.
   - `mod.rs` holds the rules and the thresholds.
   - `gaps.rs` walks a snapshot and lists every value that is unavailable or failed.
   - `sample.rs` is a healthy snapshot for tests. It is compiled only in tests.
5. **Reports**, `src/reports/`.
   - `mod.rs` builds the report, replaces profile paths, and writes the file.
   - `html.rs` renders the HTML page.
6. **Optimize**, `src/optimize/`. The four changes that a person starts with a button. Nothing here runs on its own, and the collectors and diagnostics still only read.
   - `mod.rs` describes the changes.
   - `memory.rs`: the memory trim, which asks Windows to take unused pages of running programs out of RAM.
   - `cpu.rs`: the CPU boost, which changes the priority of the program in front and of background programs. Undo restores them.
   - `junk.rs`: the scan and the cleanup of the user's temp folder.
   - `startup.rs`: the startup switch, which writes a marker in the StartupApproved key.
7. **Window**, `src/gui/`. Compiled with the `gui` feature.
   - `mod.rs` starts the window.
   - `app.rs` holds the state and handles events.
   - `pages.rs` draws the nine pages.
   - `widgets.rs` holds the parts the pages share.
   - `theme.rs` holds the colours and the fonts.
   - `native.rs` makes the one Windows call that egui cannot: the work area of the primary screen.
   - `worker.rs` starts the background jobs.
   - `src/feedback.rs` builds the link to a new GitHub issue with the star rating filled in. It makes no connection itself.
8. **Command line**, `src/main.rs`. Parses the arguments with clap. `report` calls `reports::export`. With no arguments, it opens the window.

Two more files sit alongside these. `src/config/mod.rs` reads and writes the settings file, and only the window uses it. `tests/report_roundtrip.rs` is an integration test for the reports.

## How errors become fields

Each query gives one of three results. `platform::field_from_error` turns the error results into fields in the same way for every collector.

- A query that returns rows becomes `Available`. A query that returns no rows becomes `Unavailable`, with the reason that the collector gives for an empty list.
- A query that is denied, times out, or is not supported becomes `Unavailable`, with the reason as text. A WMI class that this machine does not have is not supported.
- A query that could not run, could not be read, or returned output the code could not parse becomes `Failed`.

`platform::error_from_stderr` sorts the error text of a PowerShell run that exited with an error into these cases.

There is one exception. `startup.rs` reads several sources. When some of them fail and others can be read, the ones that failed are left out with no message. Only when every source fails does the page show a failure. [FEATURES.md](FEATURES.md) describes this.

## How the window gets its data

The window thread does one read of its own. When the window opens, it reads the operating system name and version with sysinfo. That call does not start PowerShell.

Every other read runs on a background thread, so the window stays responsive.

- When the window opens, `SysScopeApp::new` starts one live thread. It also starts four one-off threads, for hardware, drive health, startup, and drivers.
- The live thread takes a reading every refresh interval, and then sleeps. The interval is a shared atomic number, so a change in Settings takes effect without a restart.
- Each job sends one `Event` over a `std::sync::mpsc` channel. The `Reporter` also asks egui to repaint, so the result shows at once.
- Each frame, `poll()` takes every event waiting in the channel and updates the state. The pages then draw from that state. They never call a collector.
- A page shows a loading state while its value is `None`.
- Busy flags stop a second diagnostics run or report while one is running. They also stop a page from reloading while its read is still in progress.

## Collectors never change the system

This is a rule for the collectors. They only read.

- The PowerShell queries are fixed strings in the code. The only values put into them are file paths and names, and those are quoted with `ps_quote`.
- The registry is opened with read access only.

The writes are these, and each one happens only when the person asks for it:

- The reports and the settings file, which the window or the command line writes.
- The four changes in `src/optimize/`, which the window starts from its buttons. They are listed in [PRIVACY.md](PRIVACY.md).

The rule for the collectors is kept by reading the code. No test checks it. A change that adds a write to a collector must be caught in review.

## Queries

Each PowerShell query runs in its own `powershell.exe` process, with `-NoProfile`, `-NonInteractive`, and `-ExecutionPolicy Bypass`. The process has no console window. Its output is JSON, which `parse_rows` turns into a list of rows. A query that runs past 20 seconds is stopped.
