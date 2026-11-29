# Platform

SysScope is a Windows app. It targets Windows 10 and Windows 11.

## Windows versions

| Version | Status |
| --- | --- |
| Windows 11 | Target. Development is done on Windows 11. |
| Windows 10 | Target. Not tested. |
| Windows 8 and older | Not targeted. |

The code asks Windows for the same data on both targets. Windows 10 has not been checked, so any difference there is unknown.

## What Windows must provide

- **Windows PowerShell 5.1.** The app starts `powershell.exe` for each hardware, storage, startup, and driver query. It must be on the `PATH`. If it cannot start, the query is reported as failed.
- **WMI.** The hardware, storage, and driver queries use Windows Management Instrumentation. A query that fails shows its values as could not be read. Access denied, and a WMI class that this machine does not have, show as not available, with the reason.
- **Registry.** Startup entries are read from the `Run` and `RunOnce` keys, with read access only. The startup switch on the Startup page writes one marker value for each change. See [PRIVACY.md](PRIVACY.md).

PowerShell output is read as UTF-8, so names with non-ASCII letters come through as written. A byte order mark or a `null` result is read as no rows.

Each PowerShell query runs for up to 20 seconds. If it runs longer, it is stopped, and its value shows as not available with the reason "the query took longer than 20 seconds".

The PowerShell process starts with `-NoProfile`, `-NonInteractive`, and `-ExecutionPolicy Bypass`. The policy applies only to that process. No console window is shown.

## Administrator rights

SysScope runs as the current user. It does not ask Windows for administrator rights.

Some drive health data needs an administrator terminal. This is the drive failure prediction. Without administrator rights, the value shows as not available, with the reason "access denied, this needs an administrator terminal". To read it, start `sysscope.exe` from an administrator terminal.

Being an administrator does not make SysScope change anything. The reads are the same either way. The Optimize and Startup pages change things only when you press their buttons.

## Other systems

The release is for Windows x64 only. The code also builds on other systems, and the checks in `scripts/check.sh` run there.

On other systems, every Windows query returns "not supported on this system". Hardware, storage health, startup entries, and drivers show as not available. The live numbers and the volume list come from sysinfo, which does not depend on Windows. The report command still writes a file. Most of its values are not available.

The window has not been checked on other systems.
