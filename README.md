> **please star the repo!** [repo](https://github.com/bloforge/sysscope?utm_source=theactualapp)

# SysScope

Understand your system. Know what's happening.

SysScope is a Windows app. It shows what your computer is made of and how it is running. It reads the hardware, the drives, the startup programs, the drivers, and the live CPU and memory use. It can check what it read for common problems, and it can save a report.

SysScope is read only. It does not change the registry, services, drivers, or files. It has no accounts and no telemetry. It makes no network connections. The links in the window open your browser only when you click them.

## Get started

1. Download the zip and `SHA256SUMS.txt` from the [latest release](https://github.com/bloforge/sysscope/releases/latest).
2. Check the zip. In a copy of this repository, run:

   ```
   .\scripts\verify_release.ps1 .\sysscope-0.1.0-windows-x64.zip
   ```

   Or compare the hash by hand with `Get-FileHash .\sysscope-0.1.0-windows-x64.zip -Algorithm SHA256`, and check it against the line in `SHA256SUMS.txt`.
3. Unzip the file and run `sysscope.exe`. The window opens. There is no installer.

## What it shows

- **Dashboard**: CPU and memory use as graphs, uptime, the operating system, and the space on each drive.
- **Hardware**: processor, motherboard, memory modules, graphics adapters, and physical drives.
- **Storage**: the volumes, and what each drive reports about its own health.
- **Startup**: the programs that start with Windows, and who published them where the file says so.
- **Drivers**: the installed signed drivers, with provider, version, date, and device class.
- **Diagnostics**: checks on what was read, such as a full drive or low memory.
- **Reports**: save everything SysScope can read as JSON or HTML.
- **Settings**: the refresh rate, the length of the graphs, and whether the reason for a missing value is shown.

## Command line

```
sysscope                          open the window
sysscope report                   write an HTML report to .\sysscope-reports
sysscope report --json            write a JSON report instead
sysscope report --out <folder>    write the report into <folder>
sysscope --help
```

Reports are named `sysscope-report-<date>-<time>.html` or `.json`. The command prints the path it wrote. Errors go to standard error, and the command exits with code 1.

## Build

```
cargo build --release
```

`scripts\check.ps1` runs formatting, clippy, and the tests. It runs them with the window and without it, and it stops at the first failure.

On Linux or macOS, `scripts/check.sh` runs the checks that do not need the window. It uses `--no-default-features`, so the window is not built.

`scripts\build_release.ps1` builds the release. It writes the zip and `SHA256SUMS.txt` into `dist\`.

The window is part of the `gui` feature, which is on by default. Build with `--no-default-features` to get the command line only.

## Supported platforms

SysScope targets Windows 10 and Windows 11. Windows 10 is not tested. It does not need administrator rights, but some drive health data does. See [docs/PLATFORM.md](docs/PLATFORM.md).

## Known limits

- Drive health is only the drive's own failure prediction and the Windows health status. Raw SMART attributes, such as temperature or wear, are not read.
- GPU memory size is not shown. WMI caps the value at 4 GB, so the number would be wrong.
- A startup entry whose command has a path with spaces and no `.exe` is cut short. Its publisher may show as not found.
- Some drive health data needs an administrator terminal. Without one, that value shows as not available, with the reason.
- Windows 10 is not tested.

## Documentation

- [docs/FEATURES.md](docs/FEATURES.md): each page, where its data comes from, and what it shows when data is missing.
- [docs/PRIVACY.md](docs/PRIVACY.md): what is read, what is written, and where.
- [docs/PLATFORM.md](docs/PLATFORM.md): Windows versions, administrator rights, and other systems.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the code is split into layers.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to set up, test, and send a change.
- [CHANGELOG.md](CHANGELOG.md): what changed in each version.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

## Not affiliated

SysScope is not made by or affiliated with Microsoft. Windows is a trademark of Microsoft.
