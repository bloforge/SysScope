# Features

This file describes each page of the window, and the reports and settings. For each page it says what is shown, where the data comes from, and what the page shows when data is missing.

Two words matter here. A value is **not available** when the machine does not provide it, or when the program is not allowed to read it. A value **could not be read** when reading went wrong. The window and the reports keep these two apart.

The Settings page has a "show the reason" option. When it is on, a missing value shows the reason. When it is off, it shows only "not available" on the pages that use that option.

## Dashboard

Shows:

- **CPU**: whole-system use, from 0 to 100 percent. Source: sysinfo. The first reading has no value, so the card says "waiting for a second reading".
- **Memory in use**: used and total memory. Source: sysinfo. The card notes that cached memory counts as in use. Windows can free some of it.
- **Uptime**: time since the last start. Source: sysinfo. If sysinfo cannot read it, the value is zero.
- **Operating system**: name and version. Source: sysinfo. These are read once, when the window opens.
- **Graphs**: CPU and memory use for the last readings. The number of readings is set in Settings, and the default is 120.
- **Drives**: each volume, with a bar and the free and total space. Source: sysinfo. This is read on every fifth reading, not every one.

Live readings come every refresh interval, which is 1 second by default. The sidebar shows "live" when the last reading is less than 4 seconds old.

Missing data: a missing CPU value shows its reason in the card. If the drive list is missing, it shows the reason in place of the list. If the drive list could not be read, it says "could not read drives".

## Hardware

Shows:

- **Processor**: name, physical cores, and logical processors. Source: WMI, `Win32_Processor`.
- **Motherboard**: manufacturer, model, and version. Source: WMI, `Win32_BaseBoard`. Firmware often fills these with placeholder text, such as "Default string". Those values show as not available, with the reason "the firmware left a placeholder value".
- **Memory modules**: slot, capacity, manufacturer, part number, and speed in MHz. Source: WMI, `Win32_PhysicalMemory`.
- **Graphics**: name and driver version for each adapter. Source: WMI, `Win32_VideoController`.
- **Drives**: model, interface, size, and media type. Source: WMI, `Win32_DiskDrive`.

Serial numbers are not read for memory modules or drives.

Missing data: if a whole group is missing, the page shows the reason in place of the list. For example, "no memory modules were reported". If one value is missing, the page shows "not available", with the reason when that option is on. If a query could not be read, the page shows "could not read" in red.

The page reads again when you press **refresh**, and when you click Hardware in the sidebar.

## Storage

Shows two lists.

- **Volumes**: each mount point, its file system, a "removable" tag where it applies, and a bar with the free and total space. Source: sysinfo. This is the same data as the Dashboard drive list. If the file system is missing, the page shows "file system not available" with the reason.
- **Drive health**: for each drive, its model, a failure prediction, and the Windows health status.
  - Source for the model and health status: `Get-PhysicalDisk`.
  - Source for the failure prediction: WMI class `MSStorageDriver_FailurePredictStatus` in the `root/wmi` namespace. The prediction is matched to a disk by its model name.
  - A prediction that matches no listed disk is still shown, under its device path.

The failure prediction shows one of four labels: "drive predicts a failure" in red, "no failure predicted" in green, "failure prediction not available" in grey, or "could not read prediction" in red. The health status shows the text that Windows reports. It shows "health not available" when Windows does not report it, and "could not read health" when the read failed.

Some failure prediction data needs an administrator terminal. Without one, the label is "failure prediction not available", and the reason is "access denied, this needs an administrator terminal".

If both drive health queries return nothing, the page says "this system reports no drive health data". In that case the reason for the failure is not shown. If only one query fails, the other still shows its data.

The health data is not the SMART attributes. SysScope does not read temperature, wear, or sector counts.

The health list reads again when you press **refresh**, and when you click Storage in the sidebar. The volume list updates with the Dashboard.

## Startup

Lists the programs that start with Windows. It reads:

- The `Run` and `RunOnce` keys, for the current user and for all users.
- The Startup folder for the current user, and the Startup folder for all users. Windows shortcut files (`.lnk`) are opened for reading, and their targets are shown.

Each entry shows its name, where it was found, its publisher, and its command. Windows settings files in the Startup folders, such as `desktop.ini` and `Thumbs.db`, are not listed. The command is the text as written in the registry, the target of a shortcut, or the file path for any other file in a Startup folder.

The publisher is the company name in the program file's version information. When there is no publisher, the page shows the reason in grey. The reasons are:

- "the program file was not found"
- "the file does not name a publisher"
- "the entry has no program path"
- "the shortcut has no target", or the error from reading the shortcuts

A command with a path that has spaces and no `.exe` is cut short at the first space. Its publisher may show as "the program file was not found".

Read errors on this page show as "not available", with the reason. If one of the sources can be read, the others that failed are left out with no message. If no source can be read, the page shows "not available" with the reasons. If no entries are found, the page says "no startup entries were found."

The page is read only. Nothing is turned off from here. It reads again when you press **refresh**, and when you click Startup in the sidebar.

## Drivers

Lists the installed signed drivers. Source: WMI, `Win32_PnPSignedDriver`. Each row shows the device name, provider, version, date, and device class. The date is shown as a plain day, such as 2023-11-14. Windows sends it as milliseconds since 1970, and the program converts it. If a date can't be converted, the text is shown as it was written.

The page shows the number of drivers above the list. The list scrolls.

Missing data: a missing field shows "not reported". A driver with no device name shows "no device name". If the whole query fails, the page shows the reason, or "could not read drivers" in red.

The page reads again when you press **refresh**, and when you click Drivers in the sidebar.

## Diagnostics

Press **run diagnostics**. This reads the whole system, which takes a little while, and then runs the rules below. Nothing runs until you press the button.

Findings are shown with their severity, their area, and a message. The most serious findings come first. Findings describe what was measured. They do not give a cause.

The rules:

| Condition | Severity | Area |
| --- | --- | --- |
| A volume is 90 percent full or more | Warning | `storage.volumes` |
| A volume is 80 to 89 percent full | Notice | `storage.volumes` |
| A drive's own health data predicts a failure | Warning | `storage.drive_health` |
| Windows reports a drive health status other than `Healthy` | Notice | `storage.drive_health` |
| Less than 10 percent of memory is available | Notice | `memory` |
| The system has been running for 14 days or more | Notice | `system.uptime` |
| A value is not available | Info, one for each area | the area |
| A startup entry's program file is not found | Notice | `startup` |
| A value could not be read | Notice | the area |

The percent used is rounded down. The uptime finding says that a restart can finish pending updates.

If no warning or notice applies, the page says "no warnings or notices in the data that was read." The lines below it are gaps, not problems.

## Reports

Press **save JSON report** or **save HTML report**. The window collects the whole system first, then writes the file to `Documents\SysScope` in your user folder. The folder is created if it does not exist. The page then shows the path of the saved file, or the error.

The report holds:

- The snapshot: operating system, uptime, memory, hardware, storage, startup entries, and drivers.
- The findings from the diagnostics rules.
- A list of values that are not available, with the area and the reason.
- A list of values that could not be read, with the area and the error.

The JSON file holds a `schema_version` (currently 1), the app version, and the time the report was made. Each value carries its status: `available`, `unavailable`, or `failed`.

The HTML file is one page, with its styles inside it. It has no scripts and no links to other files. Its sections are Findings, System, Hardware, Storage, Startup, Drivers, Not available on this system, and Could not read.

Both formats use the same redaction. See [PRIVACY.md](PRIVACY.md).

The command line writes the same reports. See the README.

## Settings

| Setting | Range | Default |
| --- | --- | --- |
| Seconds between live readings | 1 to 10 | 1 |
| Readings kept for the graphs | 30 to 600 | 120 |
| Show the reason when a value is not available | on or off | on |

Press **save** to write the settings to `%APPDATA%\SysScope\settings.toml`. Changes to the refresh rate and the graph length apply at once, without a restart.

A missing or broken settings file gives the defaults, so the window always opens. A value outside its range is brought back into range when it is loaded.

## About

Open **about** from the sidebar. It shows the version, the license, a link to the source code, and the statements that SysScope is read only, has no telemetry, has no accounts, and makes no network connections. It also says that SysScope is not affiliated with Microsoft.
