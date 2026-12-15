# windows-sys (the Starter on Windows)

**Purpose.** The Windows Starter lists disks, writes them, installs
itself per user, reads this computer's facts and restarts into the
firmware (`docs/STARTER.md` §2, §4.3, §5.2, §7). The Win32 calls std does
not make go through `windows-sys`: the IOCTLs on disks and volumes
(`DeviceIoControl`), the volume enumeration (`FindFirstVolumeW`,
`GetVolumeInformationW`, `GetVolumePathNamesForVolumeNameW`,
`QueryDosDeviceW`), the registry (`RegGetValueW` for HKLM's facts,
`RegCreateKeyExW`, `RegSetValueExW`, `RegDeleteTreeW` and
`RegOpenKeyExW` for the HKCU uninstall entry), `GetFirmwareType`,
`IsWow64Process2`, the elevation (`ShellExecuteExW` with `runas`), the
writer's pipe (`CreateNamedPipeW` with a DACL from
`ConvertStringSecurityDescriptorToSecurityDescriptorW`,
`ConnectNamedPipe`, `GetNamedPipeClientProcessId`), the account's SID
(`OpenProcessToken`, `GetTokenInformation`, `ConvertSidToStringSidW`),
known folders (`SHGetKnownFolderPath`) and the waits on a started
process; what is attached (the SetupAPI's `SetupDi…` device lists,
`QueryDisplayConfig` and `DisplayConfigGetDeviceInfo`); BitLocker's state
without elevation, the shell's property
`System.Volume.BitLockerProtection`; and BitLocker's steps through WMI
(`CoCreateInstance` of `WbemLocator`, `CoSetProxyBlanket`, and the
`BSTR`, `VARIANT` and `SAFEARRAY` calls its answers are read with). One module, `adapters/faraday-os-adapter/src/windows/sys.rs`
(`main`'s `sys.rs` of the Starter's shell), is the only Starter code that
calls them, and every `unsafe` block of the Starter is there, each with
its `SAFETY` note; what the answers mean is read in modules with no Win32
call in them, tested on Linux with recorded answers. `IsWow64Process2` is
looked up at run time, so the program starts on a Windows that has none.
The shared window crate holds its own calls, each `unsafe`
block with its `SAFETY` note: the clipboard
(`adapters/faraday-window/src/clipboard.rs`), and
`SetDefaultDllDirectories` with `GetLastError`
(`adapters/faraday-window/src/system32.rs`), which both Windows programs
call first in `main`, so every library loaded by name afterwards comes
from System32 only.

**Why this crate.** It is already in the build: winit 0.30 depends on
`windows-sys` 0.52.0 on Windows. The Starter names the same release,
pinned (`=0.52.0`), with the features its calls need, so `Cargo.lock`
gains no new crate, only the edge from `faraday-os-adapter` to it. It is
Microsoft's generated declarations of the Win32 API and nothing else:
no code runs from it beyond the calls made. MIT or Apache-2.0, which
`deny.toml` allows. STARTER.md §2 rules out any other Windows crate.

It declares no COM interfaces. The few methods called on WMI's and the
property store's are declared by hand in `sys.rs`, each with its slot in
the interface's vtable. The Start menu shortcut needs none: it is written
as a Shell Link file's bytes by `windows/shortcut.rs` instead of through
`IShellLinkW`.

**Review.** Trusted by publisher (kennykerr) under F71 (`docs/decisions/F71.md`), until 2027-10-01: `supply-chain/audits.toml`. Not read line by line here.