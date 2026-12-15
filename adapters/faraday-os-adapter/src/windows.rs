//! What the Starter reads and does on Windows: the computer's facts from the registry,
//! `GetFirmwareType`, `IsWow64Process2` and SetupAPI (`docs/STARTER.md` §7.1), the colour scheme
//! from `AppsUseLightTheme` (§5.3), and the two restarts of §7.3 through `shutdown.exe`, the one
//! into the firmware's setup elevated. Every Win32 call of the adapter is here, through
//! `windows-sys` (`docs/deps/windows-sys.md`), each `unsafe` block with its `SAFETY` note; what the
//! answers mean is read in modules with no call in them.

#![allow(
    unsafe_code,
    reason = "the Win32 calls the Starter's facts and restarts need (docs/deps/windows-sys.md)"
)]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;

use faraday_port::Text;
use faraday_port::event::Scheme;
use faraday_port::system::{Camera, Computer, Os, Reason};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    HDEVINFO, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW,
};
use windows_sys::Win32::Foundation::{
    BOOL, CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RegGetValueW,
};
use windows_sys::Win32::System::SystemInformation::GetFirmwareType;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::core::GUID;

use crate::{camera, scheme};

/// `RRF_RT_REG_SZ`: a registry read takes a string only.
const RRF_RT_REG_SZ: u32 = 0x2;
/// `RRF_RT_REG_DWORD`: a registry read takes a 32-bit number only.
const RRF_RT_REG_DWORD: u32 = 0x10;
/// `FirmwareTypeUefi`.
const FIRMWARE_UEFI: i32 = 2;
/// `IMAGE_FILE_MACHINE_ARM64`.
const MACHINE_ARM64: u16 = 0xAA64;
/// `DIGCF_PRESENT`: only the devices attached now.
const DIGCF_PRESENT: u32 = 0x2;
/// `SPDRP_SERVICE`: the device's driver service.
const SPDRP_SERVICE: u32 = 0x4;
/// `SPDRP_ENUMERATOR_NAME`: the bus that found the device.
const SPDRP_ENUMERATOR_NAME: u32 = 0x16;
/// `SEE_MASK_NOCLOSEPROCESS`: the started program's handle is kept, to wait on it.
const SEE_MASK_NOCLOSEPROCESS: u32 = 0x40;
/// `SEE_MASK_NOASYNC`: the start is finished when the call returns.
const SEE_MASK_NOASYNC: u32 = 0x100;
/// `ERROR_CANCELLED`: the person said no to the elevation.
const ERROR_CANCELLED: u32 = 1223;
/// `CREATE_NO_WINDOW`: a console program started from the window shows no console.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Windows' Camera device class.
const CAMERA_CLASS: GUID = GUID::from_u128(0xca3e_7ab9_b4c3_4ae6_8251_579e_f933_890f);
/// Windows' Image device class, where older webcams are.
const IMAGE_CLASS: GUID = GUID::from_u128(0x6bdd_1fc6_810f_11d0_bec7_0800_2be2_092f);

/// `IsWow64Process2`, looked up at run time: Windows before 10 has none, and an import of it
/// would keep the program from starting there.
type IsWow64Process2 = unsafe extern "system" fn(HANDLE, *mut u16, *mut u16) -> BOOL;

/// What the Starter reads about this computer.
pub(crate) fn computer() -> Computer {
    // not wording: a registry key
    let bios = r"HARDWARE\DESCRIPTION\System\BIOS";
    let text = |value: &str| {
        Text::of(
            reg_string(HKEY_LOCAL_MACHINE, bios, value)
                .unwrap_or_default()
                .trim(),
        )
    };
    Computer {
        os: Os::Windows,
        maker: text("SystemManufacturer"),
        model: text("SystemProductName"),
        family: text("SystemFamily"),
        uefi: uefi(),
        arm: native_arm(),
        secure_boot: secure_boot(),
        // BitLocker is not read (F33).
        tpm_unlock: false,
        camera: camera_row(),
    }
}

/// Secure Boot as Windows reports it now, read without elevation; `None` when it cannot be read.
fn secure_boot() -> Option<bool> {
    // not wording: a registry key
    let state = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State";
    reg_dword(HKEY_LOCAL_MACHINE, state, "UEFISecureBootEnabled").map(|v| v != 0)
}

/// Whether Windows started in UEFI mode.
fn uefi() -> bool {
    let mut kind: i32 = 0;
    // SAFETY: one call writing one integer into a local.
    let ok = unsafe { GetFirmwareType(&raw mut kind) };
    ok != 0 && kind == FIRMWARE_UEFI
}

/// Whether the computer's own processor is ARM, though this program may run emulated as x86_64.
fn native_arm() -> bool {
    let fallback = cfg!(target_arch = "aarch64");
    let kernel32 = wide("kernel32.dll");
    // SAFETY: a NUL-terminated name; the module stays loaded for the process's life.
    let module = unsafe { GetModuleHandleW(kernel32.as_ptr()) };
    if module == 0 {
        return fallback;
    }
    // SAFETY: a NUL-terminated name in a module that is loaded.
    let Some(found) = (unsafe { GetProcAddress(module, c"IsWow64Process2".as_ptr().cast()) })
    else {
        return fallback;
    };
    // SAFETY: the export of that name has this signature on every Windows that has it.
    let is_wow64_process2 = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, IsWow64Process2>(found)
    };
    let (mut process, mut native) = (0u16, 0u16);
    // SAFETY: the process's own pseudo-handle and two locals to write.
    let ok = unsafe { is_wow64_process2(GetCurrentProcess(), &raw mut process, &raw mut native) };
    if ok == 0 {
        return fallback;
    }
    native == MACHINE_ARM64
}

/// The Camera row: each present device of the Camera and Image classes counts when it is attached
/// over USB and runs the USB video class driver; formats are not read on Windows.
fn camera_row() -> Camera {
    let mut devices = Vec::new();
    let camera = class_devices(&CAMERA_CLASS, &mut devices);
    let image = class_devices(&IMAGE_CLASS, &mut devices);
    if camera.is_none() && image.is_none() {
        return Camera::Unknown;
    }
    camera::verdict(&devices)
}

/// Adds, for each present device of `class`, whether it serves the stick; `None` when the class
/// cannot be listed.
fn class_devices(class: &GUID, out: &mut Vec<bool>) -> Option<()> {
    // SAFETY: a class GUID that lives for the call; no enumerator and no window.
    let set: HDEVINFO = unsafe { SetupDiGetClassDevsW(class, ptr::null(), 0, DIGCF_PRESENT) };
    if set == INVALID_HANDLE_VALUE {
        return None;
    }
    for index in 0.. {
        // SAFETY: a plain C structure, all zeros a valid value before its size is set.
        let mut data: SP_DEVINFO_DATA = unsafe { std::mem::zeroed() };
        data.cbSize = u32::try_from(size_of::<SP_DEVINFO_DATA>()).unwrap_or(0);
        // SAFETY: the set is open; `data` is a local with its size set.
        if unsafe { SetupDiEnumDeviceInfo(set, index, &raw mut data) } == 0 {
            break;
        }
        let bus = property(set, &data, SPDRP_ENUMERATOR_NAME);
        let service = property(set, &data, SPDRP_SERVICE);
        out.push(bus.eq_ignore_ascii_case("usb") && service.eq_ignore_ascii_case("usbvideo"));
    }
    // SAFETY: the set opened above, closed once.
    unsafe { SetupDiDestroyDeviceInfoList(set) };
    Some(())
}

/// A device's string property, or empty when it has none.
fn property(set: HDEVINFO, data: &SP_DEVINFO_DATA, which: u32) -> String {
    let mut buffer = [0u16; 256];
    let size = u32::try_from(size_of_val(&buffer)).unwrap_or(0);
    // SAFETY: the set is open and `data` one of its devices; the buffer's size in bytes is given.
    let ok = unsafe {
        SetupDiGetDeviceRegistryPropertyW(
            set,
            data,
            which,
            ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            size,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return String::new();
    }
    until_nul(&buffer)
}

/// Windows' app mode, Light or Dark; `None` when it cannot be read.
pub(crate) fn scheme() -> Option<Scheme> {
    // not wording: a registry key
    let personalize = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    reg_dword(HKEY_CURRENT_USER, personalize, "AppsUseLightTheme")
        .map(scheme::of_apps_use_light_theme)
}

/// Restarts into the firmware's setup: `shutdown /r /fw /t 0`, elevated, which Windows asks the
/// person to allow. Declined is the person's no.
pub(crate) fn restart_into_firmware() -> Result<(), Reason> {
    elevated(&system32("shutdown.exe")?, "/r /fw /t 0")
}

/// What differs between this computer and a test's: nothing on Windows yet.
#[derive(Debug, Clone, Default)]
pub(crate) struct Host;

impl Host {
    /// The installed Starter: not read on Windows yet.
    pub(crate) fn installed(&self) -> Option<faraday_port::system::Installed> {
        None
    }

    /// Install is not carried on Windows yet.
    pub(crate) fn install(&self) -> Result<Text, Reason> {
        Err(Reason::NotCarried)
    }

    /// Uninstall is not carried on Windows yet.
    pub(crate) fn uninstall(&self) -> Result<faraday_port::system::Uninstalled, Reason> {
        Err(Reason::NotCarried)
    }

    /// Removing the boot entry is not carried on Windows yet.
    pub(crate) fn remove_boot_entry(&self) -> Result<(), Reason> {
        Err(Reason::NotCarried)
    }

    /// Windows has no boot entry of Faraday's.
    pub(crate) fn boot_entry(&self) -> bool {
        false
    }

    /// Restarts into Windows' advanced startup, whose Use a device starts the stick
    /// (`shutdown /r /o /t 0`); no elevation.
    pub(crate) fn restart_from_stick(&self, _device: &Text) -> Result<(), Reason> {
        let mut command = Command::new(system32("shutdown.exe")?);
        command
            .args(["/r", "/o", "/t", "0"])
            .creation_flags(CREATE_NO_WINDOW);
        crate::tool::status(command).map_err(|detail| Reason::Restart(Text::of(&detail)))
    }
}

/// No disk is followed on Windows yet: no stick can be written.
pub(crate) fn follow_disks(
    tell: &mut dyn FnMut(faraday_port::event::SystemFact) -> bool,
    _forget: &std::sync::mpsc::Receiver<Text>,
) {
    tell(faraday_port::event::SystemFact::NoWriter);
}

/// Writing a stick is not carried on Windows yet.
pub(crate) fn write(
    _order: &faraday_port::system::WriteOrder,
    _job: &crate::writer::Job,
    _send: &mut dyn FnMut(faraday_port::system::WriteStage, u64, u64),
) -> Result<(), Reason> {
    Err(Reason::NotCarried)
}

/// A boot partition is not read on Windows yet.
pub(crate) fn read_boot_partition(_disk: &Text, _serial: &Text, _size: u64) -> Option<Vec<u8>> {
    None
}

/// Nothing is of concern on Windows yet.
pub(crate) fn concerns() -> Vec<faraday_port::system::Concern> {
    Vec::new()
}

/// A program of System32, from `SystemRoot`, never from the search path.
fn system32(program: &str) -> Result<PathBuf, Reason> {
    let root = std::env::var_os("SystemRoot")
        .filter(|r| !r.is_empty())
        .ok_or_else(|| Reason::Missing(Text::of("SystemRoot")))?;
    Ok(PathBuf::from(root).join("System32").join(program))
}

/// Starts `program` elevated with `parameters` and waits for it: `Declined` when the person said
/// no, else the exit code as the detail of a failed restart.
fn elevated(program: &Path, parameters: &str) -> Result<(), Reason> {
    let verb = wide("runas");
    let file = wide_os(program.as_os_str());
    let parameters = wide(parameters);
    // SAFETY: a plain C structure, all zeros a valid value before its fields are set.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0);
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = 0;
    // SAFETY: the structure's strings are NUL-terminated locals alive for the call.
    if unsafe { ShellExecuteExW(&raw mut info) } == 0 {
        // SAFETY: reads the calling thread's last error, nothing else.
        let error = unsafe { GetLastError() };
        return Err(if error == ERROR_CANCELLED {
            Reason::Declined
        } else {
            // not wording: the system's detail, a call's name and its code
            Reason::Restart(Text::of(&format!("ShellExecuteExW {error}")))
        });
    }
    let process = info.hProcess;
    if process == 0 {
        return Ok(());
    }
    let mut code: u32 = 0;
    // SAFETY: the handle the start gave, waited on, read and closed once.
    unsafe {
        WaitForSingleObject(process, u32::MAX);
        GetExitCodeProcess(process, &raw mut code);
        CloseHandle(process);
    }
    if code == 0 {
        Ok(())
    } else {
        // not wording: the system's detail, a program's exit code
        Err(Reason::Restart(Text::of(&format!("shutdown.exe {code}"))))
    }
}

/// A registry string value, or `None` when it is missing, not a string or longer than 512
/// characters.
fn reg_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (key, value) = (wide(key), wide(value));
    let mut buffer = [0u16; 512];
    let mut size = u32::try_from(size_of_val(&buffer)).unwrap_or(0);
    // SAFETY: NUL-terminated names; the buffer's size in bytes is given and updated.
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &raw mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let read = (size as usize / 2).min(buffer.len());
    Some(until_nul(&buffer[..read]))
}

/// A registry 32-bit value, or `None` when it is missing or not one.
fn reg_dword(root: HKEY, key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key), wide(value));
    let mut number: u32 = 0;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(0);
    // SAFETY: NUL-terminated names; a local of the size given.
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&raw mut number).cast(),
            &raw mut size,
        )
    };
    (status == 0).then_some(number)
}

/// UTF-16 up to its first NUL.
fn until_nul(units: &[u16]) -> String {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// A NUL-terminated UTF-16 string.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A NUL-terminated UTF-16 path.
fn wide_os(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}
