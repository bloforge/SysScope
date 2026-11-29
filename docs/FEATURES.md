# Features

This file describes each page of the window, and the reports and settings. For each page it says what is shown, where the data comes from, and what the page shows when data is missing.

Two words matter here. A value is **not available** when the machine does not provide it, or when the program is not allowed to read it. A value **could not be read** when reading went wrong. The window and the reports keep these two apart.

The Settings page has a "Show the Reason When a Value Is Not Available" option. When it is on, a missing value shows its reason. When it is off, it shows "not available" instead. The option applies to the Dashboard, Hardware, Storage, Startup, and Drivers pages. It never hides a value that could not be read.

## Dashboard

Shows:

- **CPU**: whole-system use, from 0 to 100 percent, in a gauge. Source: sysinfo. The first reading has no value, so the card shows "Waiting for a second reading" under the gauge.
- **Memory in Use**: used and total memory, in a gauge. Source: sysinfo. The card notes that cached memory counts as in use, and that Windows can free some of it.
- **Uptime**: time since the last start. Source: sysinfo. If sysinfo cannot read it, the value is zero.
- **Operating System**: name and version. Source: sysinfo. These are read once, when the window opens.
- **Graphs**: CPU Use and Memory in Use for the last readings. The number of readings is set in Settings, and the default is 120.
- **Boost cards**: the Memory Boost and CPU Boost cards from the Optimize page, with the same buttons. See Optimize.
- **Drives**: each volume, with a bar and the free and total space. Source: sysinfo. This is read on every fifth reading, not every one.

Live readings come every refresh interval, which is 1 second by default.

Missing data: a missing CPU value shows its reason under the gauge. If the CPU read failed, the card shows "Could not read: <error>" in red. If the drive list is missing, the page shows "Drives: not available, <reason>" in place of the list. If the drive list could not be read, it shows "Drives: could not read, <error>" in red.

## Hardware

Shows:

- **Processor**: name, physical cores, and logical processors. Source: WMI, `Win32_Processor`.
- **Motherboard**: manufacturer, model, and version. Source: WMI, `Win32_BaseBoard`. Firmware often fills these with placeholder text, such as "Default string". Those values show as not available, with the reason "the firmware left a placeholder value".
- **Memory Modules**: slot, capacity, manufacturer, part number, and speed in MHz. Source: WMI, `Win32_PhysicalMemory`.
- **Graphics**: name and driver version for each adapter. Source: WMI, `Win32_VideoController`.
- **Drives**: model, interface, size, and media type. Source: WMI, `Win32_DiskDrive`.

Serial numbers are not read for memory modules or drives.

Missing data: if a whole group is missing, the page shows the reason in place of the list, such as "Drives: not available, no physical drives were reported". If a group is empty, the page says so, such as "No memory modules were found." If one value is missing, its row shows "not available", with the reason when the option is on. If a query could not be read, its row shows "could not read: <error>" in red, and a whole group that could not be read shows "<Group>: could not read, <error>" in red.

The page reads again when you press **Refresh**, and when you click Hardware in the sidebar.

## Storage

Shows two lists.

- **Volumes**: each mount point, its file system, a "Removable" tag where it applies, and a bar with the free and total space. Source: sysinfo. This is the same data as the Dashboard drive list. If the file system is missing, the row shows "File system not available", with the reason when the option is on.
- **Drive Health**: for each drive, its model, a failure prediction, and the Windows health status.
  - Source for the model and health status: `Get-PhysicalDisk`.
  - Source for the failure prediction: WMI class `MSStorageDriver_FailurePredictStatus` in the `root/wmi` namespace. The prediction is matched to a disk by its model name.
  - A prediction that matches no listed disk is still shown, under its device path.

The failure prediction shows one of four labels: "Drive Predicts a Failure" in red, "No Failure Predicted" in green, "Failure Prediction Not Available" in grey, or "Could Not Read Prediction" in red. The health status shows the text that Windows reports. It shows "Health Not Available" in grey when Windows does not report it, and "Could Not Read Health" in red when the read failed. When the option is on, the "Failure Prediction Not Available", "Could Not Read Prediction", "Health Not Available", and "Could Not Read Health" labels also show their reason under them.

Some failure prediction data needs an administrator terminal. Without one, the label is "Failure Prediction Not Available", and the reason is "access denied, this needs an administrator terminal".

If both drive health queries return nothing, the section shows "Drive health: not available, this system reports no drive health data". If both fail with an error, it shows "Drive health: could not read, <error>" in red. If only one query fails, the data from the other still shows, and the affected column shows its label.

The health data is not the SMART attributes. SysScope does not read temperature, wear, or sector counts.

The health list reads again when you press **Refresh**, and when you click Storage in the sidebar. The volume list updates with the Dashboard.

## Startup

Lists the programs that start with Windows. It reads:

- The `Run` and `RunOnce` keys, for the current user and for all users.
- The Startup folder for the current user, and the Startup folder for all users. Windows shortcut files (`.lnk`) are opened for reading, and their targets are shown.

Each row shows its name, where it was found, its publisher, its command, and a switch under "Starts at Sign-In". The "Where" column reads "Registry, This User", "Registry, All Users", "Startup Folder, This User", or "Startup Folder, All Users". Windows settings files in the Startup folders, such as `desktop.ini` and `Thumbs.db`, are not listed. The command is the text as written in the registry, the target of a shortcut, or the file path for any other file in a Startup folder.

The publisher is the company name in the program file's version information. When there is no publisher, the row shows the reason. The reasons are:

- "The program file was not found"
- "The file does not name a publisher"
- "The entry has no program path"
- "The shortcut has no target", or the error from reading the shortcuts
- "The publisher was not read", when the file was found but its publisher was not returned

With the option off, these show as "Not available". A publisher whose read went wrong shows "Could not read: <error>" in red, whatever the option says. A command with a path that has spaces and no `.exe` is cut short at the first space. Its publisher may show as "The program file was not found".

When the machine does not provide the data, the page shows "not available", with the reason. When a read went wrong, it shows "could not read" instead. If one of the sources can be read, the others that failed are left out with no message. If no source can be read, the section shows "Startup entries: not available, <reasons>", or "Startup entries: could not read, <error>" in red when a read failed. If no entries are found, the page says "No startup entries were found."

Each row of this user's Run entries has a switch. The button shows the current state: **On** means Windows starts the program at sign-in, and **Off** means it does not. Press it to change the state. The switch only changes whether Windows starts that program. The entry stays where it is, so it can be switched back on at any time.

Rows that cannot be switched show the reason in place of the button:

- "Runs once, then removed": a `RunOnce` entry.
- "Needs an administrator": an entry for all users. SysScope does not change these.
- "Startup folder items are not switched here": a shortcut or file in a Startup folder.
- "Switch state could not be read", with "Switches unavailable: <error>" above the list, or "Reading switch state" while the states load.

The page reads again when you press **Refresh**, and when you click Startup in the sidebar.

## Drivers

Lists the installed signed drivers. Source: WMI, `Win32_PnPSignedDriver`. Each row shows the device name, provider, version, date, and device class. The date is shown as a plain day, such as 2023-11-14. Windows sends it as milliseconds since 1970 inside `/Date(...)/`, and the program converts it. Text it cannot convert is shown as it was written.

The heading shows the number of drivers, such as "12 Drivers". The list scrolls under a fixed header.

Missing data: a missing provider, version, or date shows "not available", with the reason "not reported by windows" when the option is on. A driver with no device name shows "No device name", and one with no device class shows "Not available". If the whole query fails, the section shows "Drivers: not available, <reason>", or "Drivers: could not read, <error>" in red.

The page reads again when you press **Refresh**, and when you click Drivers in the sidebar.

## Diagnostics

Press **Run Diagnostics**. This reads the whole system, which takes a little while, and then runs the rules below. Nothing runs until you press the button.

Findings are shown with their severity ("Warning", "Notice", or "Info"), their area, and a message. The most serious findings come first. Findings describe what was measured. They do not give a cause.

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

Before the first run the page says "Press Run Diagnostics to check the system." If no warning or notice applies, the page says "No warnings or notices in the data that was read." The lines below it are gaps, not problems. If nothing at all was found, it says "No issues were found in the data that was read."

## Reports

Press **Save JSON Report** or **Save HTML Report**. The window collects the whole system first, then writes the file to `Documents\SysScope` in your user folder. The folder is created if it does not exist. The Last Save section then shows "Saved <path>", or "Could not save the report: <error>".

The report holds:

- The snapshot: operating system, uptime, memory, hardware, storage, startup entries, and drivers.
- The findings from the diagnostics rules.
- A list of values that are not available, with the area and the reason.
- A list of values that could not be read, with the area and the error.

The JSON file holds a `schema_version` (currently 1), the app version, and the time the report was made. Each value carries its status: `available`, `unavailable`, or `failed`.

The HTML file is one page, with its styles inside it. It has no scripts and no links to other files. Its sections are Findings, System, Hardware, Storage, Startup, Drivers, Not available on this system, and Could not read.

Both formats use the same redaction. Reports leave out serial numbers and host names, and the user folder path is written as `%USERPROFILE%`. See [PRIVACY.md](PRIVACY.md).

The command line writes the same reports. See the README.

## Settings

| Setting | Range | Default |
| --- | --- | --- |
| Seconds Between Live Readings | 1 to 10 | 1 |
| Readings Kept for the Graphs | 30 to 600 | 120 |
| Show the Reason When a Value Is Not Available | on or off | on |

Press **Save** to write the settings to `%APPDATA%\SysScope\settings.toml`. Changes to the refresh rate and the graph length take effect without a restart.

A missing or broken settings file gives the defaults, so the window always opens. A value outside its range is brought back into range when it is loaded, and when it is saved.

## Optimize

Four changes, and each one starts with a button. Nothing here runs on its own. The memory and CPU boost cards also appear on the Dashboard, with the same buttons.

The memory and CPU boost cards sit side by side on a wide window and one above the other on a narrow one. In either layout the two cards are the same height.

**Memory Boost** trims the memory that running programs are not using. It asks Windows to empty each program's working set. Windows moves the unused pages out of RAM, and nothing is closed. A program that needs one of those pages again reads it back from disk, so its next use can be a little slower. The result shows "Freed" and how much used memory went from and to, how many programs were trimmed, how many Windows would not trim, and how many were left alone because Windows protects them, another user owns them, or SysScope could not open them. This does not make the computer faster, and it does not add RAM.

**CPU Boost** gives the app you are using more processor time. The window beneath SysScope, the one you were working in, goes to above normal priority, and background programs drop to below normal. Windows' own desktop and sound programs are never changed. Each priority is recorded before it changes. **Undo CPU Boost** puts every one back, and closing SysScope does too. A program that has already closed is skipped. The result shows how many priorities were restored.

**Junk Files** empties your temp folder. **Scan** adds up the files and shows the count and the total size without changing anything. **Clean** does not delete anything at once. It shows how many files the scan found and asks you to press **Confirm Clean**, and **Cancel** leaves everything as it is. Only files inside the temp folder are touched. Links and junctions are never followed. Files that cannot be removed, such as files Windows has in use, are skipped and counted. Deleted files do not go to the Recycle Bin. The result shows how many files were removed and how much space was freed, and how many were skipped, or "Nothing Was Removed" when none were removed.

**Startup Programs** points to the Startup page. The switches there turn this user's Run entries on and off, the same way Task Manager does, by writing a small marker to the StartupApproved key. **Open Startup** opens that page.

## Feedback

The first time SysScope opens, the whole window is a note. It asks for a star rating and invites you to star the repo. Pick one to five stars, then press **Send Feedback**: the browser opens a new issue with the rating and the SysScope version filled in, and you press submit there. **Star the Repo** opens the project page. **Dismiss** hides the note. Sending and dismissing both end the note for good, so it does not come back. Until you send or dismiss it, the note stays on the next launch. The app never makes the connection itself.

## About

Open **About** from the sidebar. It shows the version, the license (GPL-3.0-or-later), a link to the source code and releases, and the statements that SysScope changes things only when you press a button, has no telemetry, has no accounts, and makes no network connections. It says that feedback opens a page in your browser only when you press send, and that you submit it there. It also says that SysScope is not made by or affiliated with Microsoft.
