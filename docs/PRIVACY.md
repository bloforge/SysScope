# Privacy

SysScope reads the parts of the system that its pages and reports need. It does not send anything anywhere.

## What is read

- **Operating system**: name, version, kernel version, and processor architecture. Source: sysinfo.
- **Live numbers**: CPU use, memory totals and use, and uptime. Source: sysinfo.
- **Volumes**: mount point, file system name, total and free space, and whether the drive is removable. Source: sysinfo.
- **Processor**: name and core counts. Source: WMI, `Win32_Processor`.
- **Motherboard**: manufacturer, model, and version. Source: WMI, `Win32_BaseBoard`.
- **Memory modules**: slot, manufacturer, part number, capacity, and speed. Source: WMI, `Win32_PhysicalMemory`.
- **Graphics adapters**: name, driver version, and processor name. Source: WMI, `Win32_VideoController`.
- **Physical drives**: index, model, interface, size, and media type. Source: WMI, `Win32_DiskDrive`.
- **Drive health**: model and health status, from `Get-PhysicalDisk`. The failure prediction and its device path, from WMI class `MSStorageDriver_FailurePredictStatus` in `root/wmi`.
- **Startup entries**: the names and command text of the `Run` and `RunOnce` values, for the current user and for all users. The names of the files in the two Startup folders. The targets of shortcut files in those folders. The company name in the version information of each program file that a startup entry names.
- **Drivers**: device name, provider, version, date, device class, and INF file name. Source: WMI, `Win32_PnPSignedDriver`.
- **Environment variables**: the folder paths for the program folders, Windows, `LOCALAPPDATA`, `APPDATA`, and `ProgramData`. They are used to find the files that startup entries name. `USERPROFILE` is read to replace your profile folder path in reports. The temp folder is found from the environment, and it is the folder the cleanup on the Optimize page works in.
- **Settings file**: the four settings values, in `%APPDATA%\SysScope\settings.toml`.

SysScope reads these with read-only queries. It does not open documents. It does not read the contents of the Startup folders, only their file names and shortcut targets.

## What is never read

- **Serial numbers.** No query asks for a serial number. Tests check that the memory module and drive types do not copy one.
- **Host name.** The app reads the operating system name, not the computer name.
- **User names.** No query asks for an account name. The only user-related value read is the profile folder path, and it is used only to replace that path in reports.
- **Documents.** SysScope does not open or list your documents. It lists the names of the files in the two Startup folders.
- **Passwords and saved credentials.**
- **Browser history, email, and other personal files.**

The app does not query these at all. The list is what the code asks for, not a promise about what Windows holds.

One value needs a check. If a failure prediction does not match a listed drive, its device path from Windows is shown as the drive's name. The app does not check that path for identifiers. Device names, startup commands, and error text are also kept as Windows gives them.

## What changes, and only when you press a button

The collectors and the diagnostics only read. Four changes sit on the Optimize and Startup pages. Each one starts with a button, and nothing runs on its own.

- **Startup switch** (Startup page). Turns one of this user's `Run` entries on or off. It writes a small marker value for that entry under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run`, the same place Task Manager uses. The `Run` entry itself is not changed, so turning it back on is one click. Entries for all users are never changed.
- **Memory trim** (Optimize page). Asks Windows to move the memory that running programs are not using out of RAM. Nothing is closed, and no file or registry value is changed. A program that needs those pages again loads them back, which can be a little slower.
- **CPU boost** (Optimize page). Changes the priority of running programs: the program in front goes up, and background programs go down. Programs that Windows relies on are not changed. Undo puts every priority back. The priorities are kept only in memory, so they are not saved anywhere.
- **Junk cleanup** (Optimize page). Scans the user's temp folder, then, after a second press, deletes the files and folders inside it. The temp folder itself stays. Links and junctions are not followed, and files that are in use are skipped and counted.

## What is written

| What | Where | When |
| --- | --- | --- |
| JSON or HTML report | `Documents\SysScope` when saved from the window. With the command line, the folder given by `--out`, or `sysscope-reports` in the current folder | When you press a save button, or run `sysscope report` |
| Settings | `%APPDATA%\SysScope\settings.toml`. If `APPDATA` is not set, a `SysScope` folder in the current folder | When you press **save** on the Settings page |
| Startup switch marker | `HKEY_CURRENT_USER\...\StartupApproved\Run`, one value per entry | When you turn a Run entry on or off |

Other than those, SysScope writes nothing. It keeps no log file. It changes no service or driver, and it writes no other registry value.

## Redaction in reports

Before a report is written, every text value in it that contains your profile folder path is changed. The path is replaced with `%USERPROFILE%`.

- The match ignores case, because Windows paths do not care about case.
- The rule applies to every text value, in the JSON and in the HTML.
- If the `USERPROFILE` variable is not set, nothing is changed.
- Other paths are not changed. A path to a different user's folder is kept.
- Only the path as Windows writes it is matched, with backslashes. A path written with forward slashes, or with the old 8.3 short name such as `C:\Users\ASHER~1`, is not changed. A startup command can contain either form, so a report can still show part of your profile path in those cases.
- The pages in the window show full paths. A report saved from the window uses the same rule as the command line.

## Network

SysScope makes no network connections. It has no telemetry, no accounts, and no update check.

The links in the window, such as the repository link and the source code link in About, open your web browser when you click them. The feedback button opens a new issue in your browser when you press send. The app itself does not connect to anything.
