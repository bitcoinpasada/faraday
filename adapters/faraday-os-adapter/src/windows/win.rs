//! The Starter on Windows, on Windows: what the adapter's threads ask of the system, answered
//! from the calls in `sys` and the readings in the pure modules, and [`early`], the elevated
//! copy's whole life: a write, a stick's version read for keep data, or a BitLocker step.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use faraday_payload::{ImageKind, ImageSum, Sha256Sum};
use faraday_port::Text;
use faraday_port::event::{Scheme, SystemFact};
use faraday_port::system::{
    BitLocker, BitLockerStep, Bus, Computer, Concern, Disk, Installed, Mode, Protection, Reason,
    RecoveryKey, Source, Uninstalled, Version, WriteOrder, WriteStage,
};
use faraday_strings::EN;
use windows_sys::Win32::Foundation::GENERIC_READ;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_NO_BUFFERING, FILE_FLAG_WRITE_THROUGH, FILE_SHARE_READ, FILE_SHARE_WRITE,
    IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
};
use windows_sys::Win32::System::Ioctl::{
    FSCTL_DISMOUNT_VOLUME, FSCTL_LOCK_VOLUME, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
    IOCTL_DISK_GET_DRIVE_LAYOUT_EX, IOCTL_DISK_GET_LENGTH_INFO, IOCTL_DISK_UPDATE_PROPERTIES,
    IOCTL_STORAGE_QUERY_PROPERTY,
};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, FOLDERID_LocalAppData, FOLDERID_Programs};

use zeroize::Zeroizing;

use super::bitlocker::{self, Answer, Order, Reply, Verb};
use super::boot_block;
use super::devices::{self, Output};
use super::disks::{RawDisk, RawVolume, Snapshot, disk_device, disk_id, disk_number, stick_read};
use super::elevated::{self, Elevated, ReadVersion};
use super::install::{self, Dirs, Left};
use super::pipe::{self, Message};
use super::registry::{self, Facts};
use super::sys::{self, Elevation};
use crate::finder::found_job;
use crate::image::Image;
use crate::shown::Shown;
use crate::signed;
use crate::stick;
use crate::version::{Program, parse_version_output};
use crate::writer::{self, Device, Identity, Job};
use crate::{concern, scheme, version};

/// The most `\\.\PhysicalDriveN` looked at.
const MAX_DISKS: u32 = 64;
/// How often the disks are read again. Polling, not `WM_DEVICECHANGE`:
/// that needs a window of the Starter's own and a second message loop
/// beside winit's, and the reading costs a few milliseconds (no disk is
/// read, only asked about); a stick plugged in shows within this time.
const POLL: Duration = Duration::from_millis(1500);
/// How long a copy gets to say its version.
const VERSION_WAIT: Duration = Duration::from_secs(5);
/// `CREATE_NO_WINDOW`: a console program started with no window.
const NO_WINDOW: u32 = 0x0800_0000;
/// How often progress goes over the pipe.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

/// The command that removes the installed copy once the Starter exits.
static AFTER_EXIT: Mutex<Option<String>> = Mutex::new(None);

/// What the elevated copy read of a stick: its release, its boot partition's SHA-256, and whether
/// that partition is the release's with a boot file the person signed.
type StickRead = (Option<String>, Option<String>, Option<bool>);

/// What the Starter reads about this computer.
pub(crate) fn computer() -> Computer {
    let bios = |v: &str| sys::reg_get(HKEY_LOCAL_MACHINE, registry::BIOS, v);
    registry::computer(&Facts {
        manufacturer: bios("SystemManufacturer"),
        product: bios("SystemProductName"),
        family: bios("SystemFamily"),
        secure_boot: sys::reg_get(
            HKEY_LOCAL_MACHINE,
            registry::SECURE_BOOT,
            "UEFISecureBootEnabled",
        ),
        firmware: sys::firmware_type(),
        machine: sys::native_machine(),
        cameras: sys::camera_devices(),
    })
}

/// Everything of concern that is attached (`docs/STARTER.md` §3.1a).
pub(crate) fn concerns() -> Vec<Concern> {
    let c = computer();
    let vm = concern::virtual_machine(&c.maker, &c.model, sys::hypervisor_guest());
    let outputs: Vec<Output> = sys::display_outputs()
        .into_iter()
        .map(|mut o| {
            o.edid = devices::edid_key(&o.path)
                .and_then(|k| sys::reg_get(HKEY_LOCAL_MACHINE, &k, "EDID"));
            o
        })
        .collect();
    devices::concerns(vm, &outputs, &sys::usb_devices())
}

/// Another program's disk encryption found on this computer, by its name.
pub(crate) fn other_encryption() -> Option<Text> {
    // not wording: a registry value's name or the system's detail
    sys::reg_get(HKEY_LOCAL_MACHINE, registry::VERACRYPT, "Start").map(|_| Text::of("VeraCrypt"))
}

/// BitLocker on the system drive, read without elevation, which cannot tell the starts left.
pub(crate) fn bitlocker() -> Option<BitLocker> {
    let drive = system_drive();
    let protection = bitlocker::shell_protection(sys::bitlocker_protection(&drive));
    Some(BitLocker {
        drive: drive.text(),
        protection,
        starts_left: None,
    })
}

/// Suspends or resumes BitLocker through the elevated copy; with the result, the state it read at
/// the end, else a fresh read.
pub(crate) fn bitlocker_step(step: BitLockerStep) -> (Result<(), Reason>, Option<BitLocker>) {
    let (verb, call) = match step {
        BitLockerStep::Suspend => (Verb::Suspend, "DisableKeyProtectors"),
        BitLockerStep::Resume => (Verb::Resume, "EnableKeyProtectors"),
    };
    let reply = match elevate_bitlocker(verb) {
        Ok(r) => r,
        Err(why) => return (Err(why), bitlocker()),
    };
    let read = reply.state.map(|(protection, starts_left)| BitLocker {
        drive: system_drive().text(),
        protection,
        starts_left: starts_left.filter(|_| protection == Protection::Suspended),
    });
    let result = reply.done.unwrap_or_else(|| {
        Err(Reason::BitLocker {
            call: call.text(),
            code: 0,
        })
    });
    (result, read.or_else(bitlocker))
}

/// The system drive's recovery keys, each with its protector's ID, read by the elevated copy.
pub(crate) fn recovery_key() -> Result<Vec<RecoveryKey>, Reason> {
    let reply = elevate_bitlocker(Verb::Key)?;
    match (reply.done, reply.keys) {
        (Some(Ok(())), keys) if !keys.is_empty() => Ok(keys),
        (Some(Err(why)), _) => Err(why),
        _ => Err(Reason::BitLocker {
            call: Text::of("GetKeyProtectorNumericalPassword"),
            code: 0,
        }),
    }
}

/// The version of the stick on `disk`, read by the elevated copy; `judge` is the release to judge
/// its boot partition by, with a developer's image's size.
pub(crate) fn asked_version(
    disk: &Text,
    serial: &Text,
    size: u64,
    judge: Option<(Source, Option<u64>)>,
) -> Version {
    match elevate_read_version(disk, serial, size, judge) {
        Ok((release, sum, signed)) => Version {
            result: Ok((release.map(|r| r.text()), sum.map(|s| s.text()))),
            signed,
        },
        Err(why) => Version {
            result: Err(why),
            signed: None,
        },
    }
}

/// No boot partition is read without elevation: a listed one that differs is judged through
/// [`asked_version`].
pub(crate) fn read_boot_partition(_disk: &Text, _serial: &Text, _size: u64) -> Option<Vec<u8>> {
    None
}

/// Restarts into the firmware's setup: `shutdown /r /fw /t 0`, elevated, which Windows asks the
/// person to allow. Declined is the person's no.
pub(crate) fn restart_into_firmware() -> Result<(), Reason> {
    let shutdown = shutdown_exe()?;
    let p = match sys::run_elevated(&shutdown, "/r /fw /t 0") {
        Ok(p) => p,
        Err(Elevation::Declined) => return Err(Reason::Declined),
        Err(Elevation::Failed(e)) => return Err(Reason::Restart(e.text())),
    };
    while !p.ended(Duration::from_millis(200)) {}
    match p.code() {
        Some(0) => Ok(()),
        // not wording: the system's detail, a program's exit code
        code => Err(Reason::Restart(Text::formatted(format_args!(
            "shutdown.exe {}",
            shown_code(code)
        )))),
    }
}

/// Windows' app mode, Light or Dark; `None` when it cannot be read.
pub(crate) fn scheme() -> Option<Scheme> {
    let value = sys::reg_get(
        HKEY_CURRENT_USER,
        registry::PERSONALIZE,
        "AppsUseLightTheme",
    );
    value
        .as_deref()
        .and_then(registry::dword)
        .map(scheme::of_apps_use_light_theme)
}

/// The person's Downloads folder, wherever Windows has it.
pub(crate) fn downloads_folder() -> Option<PathBuf> {
    sys::known_folder(&FOLDERID_Downloads)
}

/// The person's local application data folder, as install uses it.
pub(crate) fn local_app_data() -> Option<PathBuf> {
    sys::known_folder(&FOLDERID_LocalAppData)
}

/// Runs what an uninstall left for after the window closes: the command that removes the
/// installed copy this was run from.
pub(crate) fn exiting() {
    let pending = AFTER_EXIT.lock().ok().and_then(|mut p| p.take());
    if let (Some(args), Some(dir)) = (pending, sys::system_dir()) {
        // Started in the system folder: a command whose own folder
        // is the one it removes cannot remove it.
        let _ = Command::new(dir.join("cmd.exe"))
            .raw_arg(args)
            .current_dir(&dir)
            .creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// Where install and the boot entry work: this computer alone, on Windows.
#[derive(Debug, Clone, Default)]
pub(crate) struct Host {}

impl Host {
    /// The installed Starter, if there is one.
    pub(crate) fn installed(&self) -> Option<Installed> {
        install::installed(&dirs().ok()?, &faraday_of, &mut sys::CurrentUser)
    }

    /// Installs a copy of the running program as the Starter; where it went.
    pub(crate) fn install(&self) -> Result<Text, Reason> {
        let dirs = dirs()?;
        let running = running()?;
        let size = std::fs::metadata(&running).map(|m| m.len()).unwrap_or(0);
        let steps = install::plan(&dirs, version::this_build(), EN.starter_menu_name, size);
        install::install(&dirs, &steps, &running, &faraday_of, &mut sys::CurrentUser)
    }

    /// Uninstalls; run from the installed copy, its own file goes once the window has closed
    /// ([`exiting`]). Windows has no boot entry of Faraday's to keep.
    pub(crate) fn uninstall(&self) -> Result<Uninstalled, Reason> {
        let dirs = dirs()?;
        let left = install::uninstall(&dirs, &running()?, &faraday_of, &mut sys::CurrentUser)?;
        if let Left::AfterExit(c) = left
            && let Ok(mut pending) = AFTER_EXIT.lock()
        {
            *pending = Some(c);
        }
        Ok(Uninstalled {
            boot_entry_kept: None,
        })
    }

    /// Windows has no boot entry of Faraday's.
    pub(crate) fn remove_boot_entry(&self) -> Result<(), Reason> {
        Ok(())
    }

    /// Windows has no boot entry of Faraday's.
    pub(crate) fn boot_entry(&self) -> bool {
        false
    }

    /// Restarts into Windows' advanced startup, whose Use a device starts the stick
    /// (`shutdown /r /o /t 0`); no elevation.
    pub(crate) fn restart_from_stick(&self, _device: &Text) -> Result<(), Reason> {
        let mut command = Command::new(shutdown_exe()?);
        command
            .args(["/r", "/o", "/t", "0"])
            .creation_flags(NO_WINDOW);
        crate::tool::status(command).map_err(|detail| Reason::Restart(Text::of(&detail)))
    }
}

/// The system drive (`C:`), from the Windows folder.
fn system_drive() -> String {
    bitlocker::drive_of(&sys::windows_dir())
}

/// The window's side of a BitLocker step: a pipe, the elevated copy
/// started on it with `--bitlocker`, and everything it answered. The
/// key arrives over the pipe only this account can open, never through a
/// file, read into a buffer wiped after each line. A declined prompt on
/// an account that is not an administrator's says so.
fn elevate_bitlocker(verb: Verb) -> Result<Reply, Reason> {
    let fail = |call: &str, e: std::io::Error| Reason::BitLocker {
        call: call.text(),
        code: e.raw_os_error().unwrap_or(0) as u32,
    };
    let name = pipe_name();
    let pipe = sys::pipe(&name).map_err(|e| fail("CreateNamedPipe", e))?;
    let args = Order { verb, pipe: name }.args();
    let child = match sys::run_elevated(&running()?, &elevated::command_line(&args)) {
        Ok(p) => p,
        Err(Elevation::Declined) if sys::administrator() => return Err(Reason::Declined),
        Err(Elevation::Declined) => return Err(Reason::NoAdmin),
        Err(Elevation::Failed(e)) => return Err(fail("ShellExecuteEx", e)),
    };
    loop {
        if sys::pipe_connected(&pipe).map_err(|e| fail("ConnectNamedPipe", e))? {
            break;
        }
        if child.ended(Duration::from_millis(50)) {
            return Err(ended_bitlocker(&child));
        }
    }
    if sys::pipe_client(&pipe) != Some(child.id()) {
        return Err(Reason::BitLocker {
            call: Text::of("GetNamedPipeClientProcessId"),
            code: 0,
        });
    }
    let mut pipe = pipe;
    let reply = bitlocker::reply(&mut pipe).map_err(|e| Reason::BitLocker {
        call: e.text(),
        code: 0,
    })?;
    while !child.ended(Duration::from_millis(200)) {}
    if reply.done.is_none() {
        return Err(ended_bitlocker(&child));
    }
    Ok(reply)
}

fn ended_bitlocker(child: &sys::Process) -> Reason {
    Reason::BitLocker {
        call: Text::of("--bitlocker"),
        code: child.code().unwrap_or(u32::MAX),
    }
}

/// A new pipe's name, for the elevated copy to answer on.
fn pipe_name() -> String {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "{}{:x}-{:x}",
        elevated::PIPE_PREFIX,
        std::process::id(),
        stamp
    )
}

fn shutdown_exe() -> Result<PathBuf, Reason> {
    sys::system_dir()
        .map(|d| d.join("shutdown.exe"))
        .ok_or_else(|| Reason::Missing(Text::of("shutdown.exe")))
}

fn running() -> Result<PathBuf, Reason> {
    std::env::current_exe().map_err(|e| Reason::File {
        path: Text::of(install::APP),
        detail: e.text(),
    })
}

fn dirs() -> Result<Dirs, Reason> {
    let local = sys::known_folder(&FOLDERID_LocalAppData).ok_or(Reason::NoHome)?;
    let programs = sys::known_folder(&FOLDERID_Programs).ok_or(Reason::NoHome)?;
    Ok(Dirs { local, programs })
}

/// Which Faraday program `path` is and its build string, from what it
/// prints for `--version` within a few seconds.
fn faraday_of(path: &Path) -> Option<(Program, String)> {
    let mut child = Command::new(path)
        .arg("--version")
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait().ok()? {
            Some(s) if s.success() => break,
            Some(_) => return None,
            None if started.elapsed() > VERSION_WAIT => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let mut said = String::new();
    child.stdout.take()?.read_to_string(&mut said).ok()?;
    let line = said.lines().next()?.trim();
    parse_version_output(line).map(|(p, b)| (p, b.to_string()))
}

/// Opens `path` (a disk or a volume) with no access: enough for the
/// queries, and no elevation.
fn query(path: &str) -> std::io::Result<File> {
    OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(path)
}

/// Everything about the disks now.
fn snapshot() -> Snapshot {
    sys::quiet_errors();
    let reg = |key: &str, value: &str| sys::reg_get(HKEY_LOCAL_MACHINE, key, value);
    let mut s = Snapshot {
        windows: sys::windows_dir(),
        system_partition: reg(registry::SETUP, "SystemPartition")
            .and_then(|b| registry::sz(&b))
            .unwrap_or_default(),
        page_files: reg(registry::MEMORY, "ExistingPageFiles")
            .map(|b| registry::multi_sz(&b))
            .unwrap_or_default(),
        ..Snapshot::default()
    };
    // STORAGE_PROPERTY_QUERY: StorageDeviceProperty, PropertyStandardQuery.
    let standard = [0u8; 12];
    for n in 0..MAX_DISKS {
        let Ok(f) = query(&disk_id(n)) else { continue };
        let Ok(descriptor) = sys::ioctl(&f, IOCTL_STORAGE_QUERY_PROPERTY, &standard, 4096) else {
            continue;
        };
        s.disks.push(RawDisk {
            number: n,
            descriptor,
            geometry: sys::ioctl(&f, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[], 256)
                .unwrap_or_default(),
            layout: sys::ioctl(&f, IOCTL_DISK_GET_DRIVE_LAYOUT_EX, &[], 48 + 144 * 256)
                .unwrap_or_default(),
        });
    }
    for name in sys::volumes() {
        let (label, filesystem) = sys::volume_info(&name);
        let extents = query(name.trim_end_matches('\\'))
            .and_then(|f| sys::ioctl(&f, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], 8 + 24 * 64))
            .unwrap_or_default();
        s.volumes.push(RawVolume {
            device: sys::dos_device(&name),
            paths: sys::volume_paths(&name),
            name,
            extents,
            label,
            filesystem,
        });
    }
    s
}

/// Lists the disks now and again every [`POLL`], sending each list
/// that differs from the last; a Faraday stick's version is read once
/// while it stays attached, from its boot volume (read-only, and only
/// two files there; never the data partition).
pub(crate) fn follow_disks(tell: &mut dyn FnMut(SystemFact) -> bool, forget: &Receiver<Text>) {
    let mut versions: BTreeMap<Text, ((Text, u64), Option<String>)> = BTreeMap::new();
    let mut last: Option<Vec<Disk>> = None;
    loop {
        loop {
            match forget.try_recv() {
                Ok(id) => {
                    versions.remove(&id);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let found = snapshot().disks();
        versions.retain(|id, _| found.iter().any(|f| &f.disk.id == id));
        let mut disks = Vec::new();
        for f in found {
            let mut disk = f.disk;
            if disk.faraday.is_some() {
                let key = (disk.serial.clone(), disk.size);
                let release = match versions.get(&disk.id) {
                    Some((k, r)) if *k == key => r.clone(),
                    _ => {
                        let r = f
                            .boot
                            .as_deref()
                            .and_then(|b| stick::release_at(Path::new(b)));
                        if f.boot.is_some() {
                            versions.insert(disk.id.clone(), (key, r.clone()));
                        }
                        r
                    }
                };
                disk.faraday = Some(stick_read(release));
            }
            disks.push(disk);
        }
        if last.as_ref() != Some(&disks) {
            if !tell(SystemFact::Disks(disks.clone())) {
                return;
            }
            last = Some(disks);
        }
        std::thread::sleep(POLL);
    }
}

/// The Starter's side of a write: a pipe, the elevated copy started on
/// it, and what it reports passed on.
pub(crate) fn write(
    order: &WriteOrder,
    job: &Job,
    tell: &mut dyn FnMut(WriteStage, u64, u64),
) -> Result<(), Reason> {
    let mut order = order.clone();
    // The elevated copy starts in the system folder: a developer's image
    // given as a relative path is passed as a full one.
    if let Source::Image { path, .. } | Source::Found { path, .. } = &mut order.source
        && let Ok(full) = std::path::absolute(path.as_str())
    {
        *path = full.display().text();
    }
    let image_size = match job {
        Job::Image(i) => Some(i.sum.size),
        Job::Found { .. } => None,
    };
    // The boot file a person signed is read here, as chosen, before the
    // elevation prompt; its bytes go over the pipe, never its path.
    let boot_file = order.boot_file.clone();
    let signed = boot_file.as_ref().map(signed::read_chosen).transpose()?;
    let pipe_name = pipe_name();
    let fail = |e: std::io::Error| Reason::WriteFailed(e.text());
    let pipe = sys::pipe(&pipe_name).map_err(fail)?;
    let args = Elevated {
        pipe: pipe_name,
        order,
        image_size,
    }
    .args();
    let child = match sys::run_elevated(&running()?, &elevated::command_line(&args)) {
        Ok(p) => p,
        Err(Elevation::Declined) => return Err(Reason::Declined),
        Err(Elevation::Failed(e)) => return Err(fail(e)),
    };
    // Waits for the elevated copy to connect, or to end without.
    loop {
        if sys::pipe_connected(&pipe).map_err(fail)? {
            break;
        }
        if child.ended(Duration::from_millis(50)) {
            return Err(ended(&child));
        }
    }
    if sys::pipe_client(&pipe) != Some(child.id()) {
        return Err(Reason::WriteFailed(Text::of(
            // not wording: the system's detail, as main's Starter gives it
            "another program answered on the writer's pipe",
        )));
    }
    // The boot file's bytes, once, before the elevated copy touches a
    // disk. A pipe that closes under the write is the elevated copy
    // having refused: what it reports, or that it ended, is read below.
    // A block that cannot be sent at all ends here: dropping the pipe
    // ends the elevated copy, which refuses a short block.
    if let Some(bytes) = &signed
        && boot_block::send(&mut &pipe, bytes).is_err()
    {
        drop(pipe);
        let path = boot_file
            .as_ref()
            .map_or_else(Text::default, |f| f.path.clone());
        return Err(Reason::BootFileRead(path));
    }
    let mut reader = BufReader::new(pipe);
    let mut result = None;
    while let Some(m) = pipe::next(&mut reader) {
        match m.map_err(|e| Reason::WriteFailed(e.text()))? {
            Message::Progress { stage, done, total } => {
                tell(stage, done, total);
            }
            Message::Done(r) => result = Some(r),
            Message::Release(..) | Message::Signed(_) => {}
        }
    }
    while !child.ended(Duration::from_millis(200)) {}
    // The elevated copy has no path to name: the file is named here.
    result
        .unwrap_or_else(|| Err(ended(&child)))
        .map_err(|r| boot_block::named(r, boot_file.as_ref()))
}

/// The window's side of keep data's version read: a pipe,
/// the elevated copy started on it with `--read-version`, and the
/// release string it answered. A declined prompt on an account that is
/// not an administrator's says so.
fn elevate_read_version(
    disk: &str,
    serial: &str,
    size: u64,
    mut judge: Option<(Source, Option<u64>)>,
) -> Result<StickRead, Reason> {
    let device = disk_number(disk).map_or_else(|| disk.to_string(), disk_device);
    let fail = |detail: String| Reason::Device {
        device: device.text(),
        detail: detail.text(),
    };
    // The elevated copy starts in the system folder: a developer's image
    // given as a relative path is passed as a full one.
    if let Some((Source::Image { path, .. } | Source::Found { path, .. }, _)) = &mut judge
        && let Ok(full) = std::path::absolute(path.as_str())
    {
        *path = full.display().text();
    }
    let name = pipe_name();
    let pipe = sys::pipe(&name).map_err(|e| fail(e.to_string()))?;
    let args = ReadVersion {
        pipe: name,
        disk: disk.to_string(),
        serial: serial.to_string(),
        size,
        source: judge,
    }
    .args();
    let child = match sys::run_elevated(&running()?, &elevated::command_line(&args)) {
        Ok(p) => p,
        Err(Elevation::Declined) if sys::administrator() => return Err(Reason::Declined),
        Err(Elevation::Declined) => return Err(Reason::NoAdmin),
        Err(Elevation::Failed(e)) => return Err(fail(e.to_string())),
    };
    let ended = |child: &sys::Process| {
        fail(format!(
            // not wording: a registry value's name or the system's detail
            "{} ended with code {}",
            elevated::READ_VERSION,
            shown_code(child.code())
        ))
    };
    loop {
        if sys::pipe_connected(&pipe).map_err(|e| fail(e.to_string()))? {
            break;
        }
        if child.ended(Duration::from_millis(50)) {
            return Err(ended(&child));
        }
    }
    if sys::pipe_client(&pipe) != Some(child.id()) {
        return Err(fail(String::from(
            // not wording: the system's detail, as main's Starter gives it
            "another program answered on the Starter's pipe",
        )));
    }
    let mut reader = BufReader::new(pipe);
    let (mut release, mut signed, mut result) = (None, None, None);
    while let Some(m) = pipe::next(&mut reader) {
        match m.map_err(fail)? {
            Message::Release(r, sum) => release = Some((r, sum)),
            Message::Signed(s) => signed = Some(s),
            Message::Done(r) => result = Some(r),
            Message::Progress { .. } => {}
        }
    }
    while !child.ended(Duration::from_millis(200)) {}
    match (result, release) {
        (Some(Ok(())), Some((release, sum))) => Ok((release, sum, signed)),
        (Some(Err(why)), _) => Err(why),
        _ => Err(ended(&child)),
    }
}

fn ended(child: &sys::Process) -> Reason {
    Reason::WriteFailed(Text::formatted(format_args!(
        // not wording: the system's detail, as main's Starter gives it
        "the writer ended with code {}",
        shown_code(child.code())
    )))
}

/// A program's exit code as a detail shows it, `?` when it is not known.
fn shown_code(code: Option<u32>) -> String {
    code.map_or_else(|| String::from("?"), |c| c.to_string())
}

/// What runs before anything else when the arguments ask for it:
/// `--write` (the elevated copy) and `--record-disks` (this computer's
/// disks as `tests/windows/` records them, on standard output).
pub(crate) fn early(args: &[String]) -> Option<ExitCode> {
    match args.first().map(String::as_str) {
        Some(elevated::WRITE) => Some(elevated_write(args)),
        Some(elevated::READ_VERSION) => Some(elevated_read_version(args)),
        Some(bitlocker::BITLOCKER) => Some(elevated_bitlocker(args)),
        Some("--record-bitlocker") => Some(record_bitlocker()),
        Some("--record-disks") => {
            print!("{}", snapshot().record());
            Some(ExitCode::SUCCESS)
        }
        _ => None,
    }
}

/// The elevated copy of a BitLocker step: reads its arguments, refusing
/// a malformed list before anything is opened, connects to the window's
/// pipe, then to WMI, and answers there. The key goes over the pipe from
/// a buffer wiped once it is written.
fn elevated_bitlocker(args: &[String]) -> ExitCode {
    let Ok(order) = Order::parse(args) else {
        return ExitCode::from(2);
    };
    let Ok(mut pipe) = OpenOptions::new().write(true).open(&order.pipe) else {
        return ExitCode::from(3);
    };
    let drive = system_drive();
    let mut wmi = match sys::WmiSession::connect() {
        Ok(w) => w,
        Err(f) => {
            let mut scratch = Zeroizing::new(Vec::new());
            let _ = bitlocker::send(&mut pipe, &Answer::Done(Err(f.into())), &mut scratch);
            return ExitCode::FAILURE;
        }
    };
    if bitlocker::run(&mut wmi, order.verb, &drive, &mut pipe) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `--record-bitlocker`, run as an administrator: this computer's
/// BitLocker as `tests/windows/*.wmi` records it, and the shell's
/// unelevated reading, on standard output. No recovery password is read.
fn record_bitlocker() -> ExitCode {
    let drive = system_drive();
    println!(
        "# shell System.Volume.BitLockerProtection for {drive}: {:?}",
        sys::bitlocker_protection(&drive)
    );
    match sys::WmiSession::connect() {
        Ok(mut wmi) => {
            print!("{}", bitlocker::record(&mut wmi));
            ExitCode::SUCCESS
        }
        Err(f) => {
            println!("# {}: {:#010x}", f.call, f.code);
            ExitCode::FAILURE
        }
    }
}

/// The elevated copy: reads its arguments, refusing a malformed list
/// before anything is opened, connects to the Starter's pipe, writes
/// through the shared writer, and reports there.
fn elevated_write(args: &[String]) -> ExitCode {
    let Ok(e) = Elevated::parse(args) else {
        return ExitCode::from(2);
    };
    // Both ways: the boot file's bytes come in on it (`boot_block`).
    let Ok(mut pipe) = OpenOptions::new().read(true).write(true).open(&e.pipe) else {
        return ExitCode::from(3);
    };
    // Before a disk is unmounted or opened: the boot file the order
    // names, sent by the window and held to the order's SHA-256.
    let signed = match &e.order.boot_file {
        Some(f) => boot_block::receive(&mut pipe, &f.sha256)
            .map(Some)
            .map_err(boot_block::Refused::reason),
        None => Ok(None),
    };
    let mut send = |m: Message| {
        let _ = pipe.write_all(m.encode().as_bytes());
    };
    let result = signed
        .and_then(|signed| job(&e).map(|job| (signed, job)))
        .and_then(|(signed, job)| {
            let n = disk_number(&e.order.disk).ok_or(Reason::Gone)?;
            let mut device = PhysicalDrive {
                n,
                locks: Vec::new(),
            };
            // Keep data's second check: the window could not
            // read the stick's version without elevation, so this copy reads
            // it again and refuses the same build.
            if e.order.mode == Mode::KeepData {
                let (build, want) = expected(&job);
                let (on_stick, got) = release_of(&mut device, &e.order.device)?;
                writer::refuse_same_build(
                    on_stick.as_deref(),
                    got.as_deref(),
                    build,
                    want.as_deref(),
                )?;
            }
            let mut last = None::<Instant>;
            let mut progress = |stage: WriteStage, done, total| {
                let now = Instant::now();
                if done == total || last.is_none_or(|t| now - t >= PROGRESS_EVERY) {
                    last = Some(now);
                    send(Message::Progress { stage, done, total });
                }
            };
            writer::write(
                &e.order,
                signed.as_deref(),
                job.source(),
                &mut device,
                &mut progress,
            )
        });
    let ok = result.is_ok();
    send(Message::Done(result));
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The elevated copy that reads a stick's version for keep data:
/// reads its arguments, refusing a malformed list before
/// anything is opened, connects to the window's pipe, checks the disk is
/// the one the window listed, reads its partition table and boot
/// partition, and answers there.
fn elevated_read_version(args: &[String]) -> ExitCode {
    let Ok(r) = ReadVersion::parse(args) else {
        return ExitCode::from(2);
    };
    let Ok(mut pipe) = OpenOptions::new().write(true).open(&r.pipe) else {
        return ExitCode::from(3);
    };
    let mut send = |m: Message| {
        let _ = pipe.write_all(m.encode().as_bytes());
    };
    match read_listed(&r) {
        Ok((release, sum, signed)) => {
            send(Message::Release(release, sum));
            if let Some(signed) = signed {
                send(Message::Signed(signed));
            }
            send(Message::Done(Ok(())));
            ExitCode::SUCCESS
        }
        Err(why) => {
            send(Message::Done(Err(why)));
            ExitCode::FAILURE
        }
    }
}

/// The release string and boot partition's sum on the disk `r` names,
/// once it is checked to be the one the window listed: the same serial and
/// size, a disk the Starter offers; and, when `r` names a release and the
/// partition is not that release's, whether it is the release's with a
/// boot file the person signed (§4.5, `signed::is_release_signed`). The
/// partition's bytes stay here.
fn read_listed(r: &ReadVersion) -> Result<StickRead, Reason> {
    let n = disk_number(&r.disk).ok_or(Reason::Gone)?;
    let mut device = PhysicalDrive {
        n,
        locks: Vec::new(),
    };
    let now = device.identity()?;
    if now.serial.as_str() != r.serial || now.size != r.size {
        return Err(Reason::Changed {
            device: now.device,
            serial: now.serial,
            size: now.size,
        });
    }
    let job = r
        .source
        .as_ref()
        .and_then(|(s, size)| job_of(s, *size).ok());
    // Asked to judge against a release this copy cannot work the boot sum
    // of (its source does not open, or is not a boot partition's): the
    // stick is read all the same and answered with no judgement, and the
    // window says it could not be checked unless the sum is the release's
    // own, which it compares itself.
    let want = job.as_ref().and_then(|j| expected(j).1);
    let mut keep = want.is_some().then(Vec::new);
    let (release, sum) = read_release(&mut device, &now.device, keep.as_mut())?;
    // A stick of another release than this one cannot be this release with
    // a boot file the person signed: it is judged to differ, without the
    // decompression.
    let signed = elevated::judgement(sum.as_deref(), want.as_deref(), || {
        let build = job.as_ref().and_then(|j| expected(j).0);
        build.is_none_or(|b| {
            faraday_paper::build::compare(
                release.as_deref().and_then(faraday_paper::build::build_id),
                b,
            ) == faraday_paper::build::Fit::Same
        }) && matches!((&job, &keep), (Some(job), Some(bytes)) if signed::is_release_signed(job, bytes))
    });
    Ok((release, sum, signed))
}

/// The build ID and the boot partition's SHA-256 `job` is the release of.
fn expected(job: &Job) -> (Option<&str>, Option<String>) {
    match job {
        Job::Found { file, .. } => (
            Some(file.build_id.as_str()),
            file.boot_sha256.map(|s| s.to_string()),
        ),
        Job::Image(i) => (
            i.build_id.as_deref(),
            i.boot_only.then(|| i.sum.sha256.to_string()),
        ),
    }
}

/// Opens the disk read-only and reads its partition table and up to
/// `faraday_boot::MAX_PARTITION` bytes of its boot partition: the
/// release string on it (`writer::release_on_stick`).
fn release_of(
    device: &mut PhysicalDrive,
    name: &str,
) -> Result<(Option<String>, Option<String>), Reason> {
    read_release(device, name, None)
}

/// [`release_of`], with the partition's bytes kept in `keep`.
fn read_release(
    device: &mut PhysicalDrive,
    name: &str,
    keep: Option<&mut Vec<u8>>,
) -> Result<(Option<String>, Option<String>), Reason> {
    let mut f = device.open_read()?;
    let len = device.length(&mut f).map_err(|e| Reason::Device {
        device: name.text(),
        detail: e.text(),
    })?;
    writer::release_on_stick_keeping(&mut f, len, name, keep)
}

/// What the elevated copy writes: the release image found, held to its
/// line in the list built in, or the developer's image held to
/// the sum Confirm showed.
fn job(e: &Elevated) -> Result<Job, Reason> {
    job_of(&e.order.source, e.image_size)
}

/// [`job`] for a source and a developer's image's size.
fn job_of(source: &Source, image_size: Option<u64>) -> Result<Job, Reason> {
    match source {
        Source::Found {
            path,
            xz_sha256,
            img_sha256,
        } => found_job(path, xz_sha256, img_sha256).ok_or(Reason::NotCarried),
        Source::Image { path, sha256 } => {
            let sha256 = Sha256Sum::from_hex(sha256).ok_or(Reason::NotCarried)?;
            let path = PathBuf::from(path.as_str());
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(Job::Image(Image {
                kind: ImageKind::of_name(&name),
                sum: ImageSum {
                    sha256,
                    size: image_size.ok_or(Reason::NotCarried)?,
                },
                boot_only: name.ends_with("-boot.vfat"),
                build_id: None,
                path,
            }))
        }
    }
}

/// `\\.\PhysicalDriveN` for the writer, holding every volume on it
/// locked and dismounted from [`Device::unmount`] until it is dropped.
struct PhysicalDrive {
    n: u32,
    locks: Vec<File>,
}

impl PhysicalDrive {
    fn path(&self) -> String {
        disk_id(self.n)
    }
}

impl Device for PhysicalDrive {
    fn identity(&mut self) -> Result<Identity, Reason> {
        let (identity, bus) = snapshot().identity(self.n).ok_or(Reason::Gone)?;
        // Only a disk the Starter offers is written (§4.2).
        if bus == Bus::Other {
            return Err(Reason::Changed {
                device: identity.device,
                serial: identity.serial,
                size: identity.size,
            });
        }
        Ok(identity)
    }

    /// The geometry's `BytesPerSector`; 0 (so refused) when it did not
    /// answer.
    fn sector(&mut self) -> u64 {
        snapshot().sector(self.n).map_or(0, u64::from)
    }

    fn unmount(&mut self) -> Result<(), Reason> {
        let s = snapshot();
        for v in s.volumes_on(self.n) {
            let path = v.name.trim_end_matches('\\');
            let f = OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .open(path)
                .map_err(|e| unmounting(v, &e))?;
            // A volume in use takes a moment to let go.
            let mut tries = 0;
            while let Err(e) = sys::ioctl(&f, FSCTL_LOCK_VOLUME, &[], 0) {
                tries += 1;
                if tries >= 10 {
                    return Err(unmounting(v, &e));
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            sys::ioctl(&f, FSCTL_DISMOUNT_VOLUME, &[], 0).map_err(|e| unmounting(v, &e))?;
            self.locks.push(f);
        }
        Ok(())
    }

    fn open_write(&mut self) -> Result<File, Reason> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH)
            .open(self.path())
            .map_err(|e| Reason::OpenWrite(e.text()))
    }

    fn open_read(&mut self) -> Result<File, Reason> {
        OpenOptions::new()
            .access_mode(GENERIC_READ)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_NO_BUFFERING)
            .open(self.path())
            .map_err(|e| Reason::OpenRead(e.text()))
    }

    fn rescan(&mut self) -> Result<(), Reason> {
        let f = query(&self.path()).map_err(|e| Reason::Device {
            device: self.path().text(),
            detail: e.text(),
        })?;
        let done = sys::ioctl(&f, IOCTL_DISK_UPDATE_PROPERTIES, &[], 0);
        self.locks.clear();
        done.map(drop).map_err(|e| Reason::Device {
            device: self.path().text(),
            detail: e.text(),
        })
    }

    fn length(&mut self, file: &mut File) -> std::io::Result<u64> {
        let b = sys::ioctl(file, IOCTL_DISK_GET_LENGTH_INFO, &[], 8)?;
        b.get(..8)
            .and_then(|b| b.try_into().ok())
            .map(u64::from_le_bytes)
            // not wording: a registry value's name or the system's detail
            .ok_or_else(|| std::io::Error::other("no length"))
    }

    fn table_last(&mut self) -> bool {
        true
    }
}

/// Why `v` could not be let go.
fn unmounting(v: &RawVolume, e: &std::io::Error) -> Reason {
    Reason::Unmounting(Text::formatted(format_args!("{}: {e}", label(v))))
}

/// A volume as a person would know it: its letter, else its label.
fn label(v: &RawVolume) -> String {
    v.paths
        .first()
        .cloned()
        .or_else(|| (!v.label.is_empty()).then(|| v.label.clone()))
        .unwrap_or_else(|| v.name.clone())
}
