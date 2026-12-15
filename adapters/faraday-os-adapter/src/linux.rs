//! What the Starter reads and does on Linux (and on any system that is not Windows): the
//! computer's facts from sysfs (`docs/STARTER.md` §7.1), the colour scheme through `gsettings`
//! (§5.3), and the restart into the firmware's setup through `systemctl` (§7.3). The Starter never
//! runs as root (D13): every read here is one any user may make.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use faraday_port::Text;
use faraday_port::event::{Scheme, SystemFact};
use faraday_port::system::{
    BitLocker, BitLockerStep, Camera, Computer, Disk, FaradayStick, Os, Reason, RecoveryKey,
    Source, Version,
};

use udisks::Objects;

use crate::writer::{Device, Identity};
use crate::{camera, scheme, stick, tool};

pub(crate) mod boot;
pub(crate) mod bus;
pub(crate) mod devices;
pub(crate) mod install;
pub(crate) mod udisks;

/// The UEFI global variable that says whether Secure Boot is on, as efivarfs names it.
const SECURE_BOOT: &str = "SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";

/// How long the colour scheme is waited for at start (`docs/STARTER.md` §5.3).
const SCHEME_WAIT: Duration = Duration::from_millis(700);

/// What the Starter reads about this computer.
pub(crate) fn computer() -> Computer {
    computer_in(Path::new("/"))
}

/// [`computer`] over the file tree at `root`: its `sys`, `proc` and `etc` folders.
pub(crate) fn computer_in(root: &Path) -> Computer {
    let sys = root.join("sys");
    let read = |p: &str| {
        let read = fs::read_to_string(root.join(p));
        Text::of(read.as_deref().map_or("", str::trim))
    };
    let efi = sys.join("firmware").join("efi");
    let arch = match read("proc/sys/kernel/arch") {
        a if a.is_empty() => Text::of(std::env::consts::ARCH),
        a => a,
    };
    Computer {
        os: Os::Linux,
        maker: read("sys/class/dmi/id/sys_vendor"),
        model: read("sys/class/dmi/id/product_name"),
        family: read("sys/class/dmi/id/product_family"),
        uefi: efi.is_dir(),
        arm: arch.starts_with("arm") || arch.starts_with("aarch64"),
        secure_boot: secure_boot(&efi.join("efivars").join(SECURE_BOOT)),
        tpm_unlock: tpm_unlock(&read("etc/crypttab")),
        camera: camera_in(&sys.join("class").join("video4linux")),
    }
}

/// Whether a line of `/etc/crypttab` unlocks a disk through the TPM: a `tpm2-device` among its
/// options (the fourth field).
fn tpm_unlock(crypttab: &str) -> bool {
    crypttab
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().nth(3))
        .any(|opts| opts.split(',').any(|o| o.starts_with("tpm2-device")))
}

/// Secure Boot from its UEFI variable: four bytes of attributes, then 1 for on and 0 for off;
/// `None` when it cannot be read.
fn secure_boot(var: &Path) -> Option<bool> {
    match fs::read(var).ok()?.get(4)? {
        1 => Some(true),
        0 => Some(false),
        _ => None,
    }
}

/// The Camera row from the video devices under `class`: each counts when the `uvcvideo` driver is
/// bound to it and its USB device's descriptors list an uncompressed format. No video device is
/// none found; a folder that cannot be read is not checked.
fn camera_in(class: &Path) -> Camera {
    let dir = match fs::read_dir(class) {
        Ok(dir) => dir,
        Err(e) if e.kind() == ErrorKind::NotFound => return Camera::None,
        Err(_) => return Camera::Unknown,
    };
    let mut devices = Vec::new();
    for entry in dir.flatten() {
        if !entry.file_name().to_string_lossy().starts_with("video") {
            continue;
        }
        let device = entry.path().join("device");
        let driver = fs::read_link(device.join("driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let serves = driver.as_deref() == Some("uvcvideo")
            && usb_descriptors(&device).is_some_and(|d| camera::offers_uncompressed(&d));
        devices.push(serves);
    }
    camera::verdict(&devices)
}

/// The descriptors of the USB device a video device's interface belongs to: the interface's
/// folder's parent holds them.
fn usb_descriptors(interface: &Path) -> Option<Vec<u8>> {
    let interface: PathBuf = fs::canonicalize(interface).ok()?;
    fs::read(interface.parent()?.join("descriptors")).ok()
}

/// The desktop portal's `color-scheme`, else GNOME's `color-scheme`, and where it says neither, a GTK theme named dark; within 0.7 seconds.
pub(crate) fn scheme() -> Option<Scheme> {
    // The portal's answer first: GNOME, KDE and the portals of other desktops give it (F126).
    if let Some(scheme) = bus::portal_color_scheme().and_then(scheme::of_portal) {
        return Some(scheme);
    }
    let deadline = Instant::now() + SCHEME_WAIT;
    let get = |key: &str| {
        let mut command = Command::new("gsettings");
        command
            .arg("get")
            .arg("org.gnome.desktop.interface")
            .arg(key);
        tool::output(command, deadline)
    };
    get("color-scheme")
        .as_deref()
        .and_then(scheme::of_color_scheme)
        .or_else(|| get("gtk-theme").as_deref().and_then(scheme::of_gtk_theme))
}

/// Restarts into the firmware's setup through systemd, which logind allows the person at the
/// computer; a restart that happens ends the process.
pub(crate) fn restart_into_firmware() -> Result<(), Reason> {
    let mut command = Command::new("systemctl");
    command.arg("reboot").arg("--firmware-setup");
    tool::status(command).map_err(|detail| Reason::Restart(Text::of(&detail)))
}

/// What differs between this computer and a test's: the folders an install works in and the
/// folders the boot tools are trusted from. The real ones read the environment and the system's.
#[derive(Debug, Clone, Default)]
pub(crate) struct Host {
    /// Where install and uninstall work; `None`: from the environment (`HOME`).
    pub(crate) dirs: Option<install::Dirs>,
    /// Where `efibootmgr` and `pkexec` are looked for; `None`: the system's folders.
    pub(crate) trusted: Option<boot::Trusted>,
}

impl Host {
    fn dirs(&self) -> Result<install::Dirs, Reason> {
        match &self.dirs {
            Some(d) => Ok(d.clone()),
            None => install::Dirs::from_env(),
        }
    }

    fn trusted(&self) -> boot::Trusted {
        self.trusted.clone().unwrap_or_else(boot::Trusted::system)
    }

    /// The installed Starter, if there is one.
    pub(crate) fn installed(&self) -> Option<faraday_port::system::Installed> {
        install::installed(&self.dirs().ok()?)
    }

    /// Installs a copy of the running program as the Starter; where it went.
    pub(crate) fn install(&self) -> Result<Text, Reason> {
        let dirs = self.dirs()?;
        let running = std::env::current_exe().map_err(|e| Reason::File {
            path: Text::of("faraday"),
            detail: Text::of(&e.to_string()),
        })?;
        install::install(&dirs, &running)
    }

    /// Uninstalls; the firmware's boot entry goes too, and one that stays is said.
    pub(crate) fn uninstall(&self) -> Result<faraday_port::system::Uninstalled, Reason> {
        install::uninstall(&self.dirs()?)?;
        Ok(faraday_port::system::Uninstalled {
            boot_entry_kept: boot::remove_entry(&self.trusted()).err(),
        })
    }

    /// Removes the `Faraday stick` entries of the firmware's boot list.
    pub(crate) fn remove_boot_entry(&self) -> Result<(), Reason> {
        boot::remove_entry(&self.trusted())
    }

    /// Whether the firmware's list holds a `Faraday stick` entry.
    pub(crate) fn boot_entry(&self) -> bool {
        boot::entry_exists(&self.trusted())
    }

    /// Restarts from the stick at `device`: the firmware's `BootNext` through `efibootmgr` and
    /// `pkexec` (`docs/STARTER.md` §3.1c), the stick's boot partition named by its GUID.
    pub(crate) fn restart_from_stick(&self, device: &Text) -> Result<(), Reason> {
        let tools = boot::Tools::find(&self.trusted())?;
        let mut bus = bus::Bus::connect().map_err(|e| Reason::Bus(Text::of(&e)))?;
        let guid = boot_guid(&mut bus, device).ok_or(Reason::NoStick)?;
        boot::restart_from_stick(&tools, device, &guid)
    }
}

/// Follows the disks through udisks2, telling each list that differs; `NoWriter` when udisks2 is
/// not there.
pub(crate) fn follow_disks(tell: &mut dyn FnMut(SystemFact) -> bool, forget: &Receiver<Text>) {
    match bus::Bus::connect() {
        Ok(bus) => follow(bus, tell, forget),
        Err(e) => {
            eprintln!("faraday-starter: no udisks2: {e}");
            tell(SystemFact::NoWriter);
        }
    }
}

/// Writes the stick `order` names with `job`, each progress step to `send`.
pub(crate) fn write(
    order: &faraday_port::system::WriteOrder,
    job: &crate::writer::Job,
    send: &mut dyn FnMut(faraday_port::system::WriteStage, u64, u64),
) -> Result<(), Reason> {
    let block = order.disk.to_string();
    crate::writer::run(
        order,
        job,
        move || {
            let bus = bus::Bus::connect().map_err(|e| Reason::Bus(Text::of(&e)))?;
            Ok(Box::new(Target { bus, block }) as Box<dyn Device>)
        },
        send,
    )
}

/// The boot partition of the disk `disk` (its serial and size as listed), read whole; `None` when
/// the disk is gone, changed or its partition could not be read.
pub(crate) fn read_boot_partition(disk: &Text, serial: &Text, size: u64) -> Option<Vec<u8>> {
    let mut bus = bus::Bus::connect().ok()?;
    let objects = bus.objects().ok()?;
    let boot = objects
        .disks()
        .into_iter()
        .find(|f| f.disk.id == *disk && f.disk.serial == *serial && f.disk.size == size)?
        .boot?;
    boot_bytes(&mut bus, &boot)
}

/// Another program's disk encryption is looked for on Windows alone.
pub(crate) fn other_encryption() -> Option<Text> {
    None
}

/// Linux has no BitLocker.
pub(crate) fn bitlocker() -> Option<BitLocker> {
    None
}

/// Linux has no BitLocker to suspend or resume.
pub(crate) fn bitlocker_step(_step: BitLockerStep) -> (Result<(), Reason>, Option<BitLocker>) {
    (Err(Reason::Unsupported), None)
}

/// Linux has no BitLocker, and no recovery key of it.
pub(crate) fn recovery_key() -> Result<Vec<RecoveryKey>, Reason> {
    Err(Reason::Unsupported)
}

/// Linux reads a stick's version while listing the disks, so an ask for it reads nothing.
pub(crate) fn asked_version(
    _disk: &Text,
    _serial: &Text,
    _size: u64,
    _judge: Option<(Source, Option<u64>)>,
) -> Version {
    Version {
        result: Err(Reason::Unsupported),
        signed: None,
    }
}

/// Everything of concern that is attached (`docs/STARTER.md` §3.1a).
pub(crate) fn concerns() -> Vec<faraday_port::system::Concern> {
    devices::read(Path::new("/"))
}

/// How a disk is opened through udisks2's `Block.OpenDevice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    /// To write: `rw`, `O_EXCL | O_SYNC`.
    Write,
    /// To read back from the disk itself: `r`, `O_DIRECT`.
    ReadDirect,
    /// To read: `r`.
    Read,
}

/// What the Starter asks of udisks2.
pub trait Udisks {
    /// Every object udisks2 manages, as they are now.
    fn objects(&mut self) -> Result<Objects, String>;
    /// Waits up to `timeout` for udisks2 to say something changed.
    fn wait(&mut self, timeout: Duration) -> Result<bool, String>;
    /// Mounts the filesystem `object` read-only, and says where.
    fn mount_ro(&mut self, object: &str) -> Result<PathBuf, String>;
    /// Unmounts the filesystem `object`.
    fn unmount(&mut self, object: &str) -> Result<(), String>;
    /// Opens the block `object`.
    fn open(&mut self, object: &str, how: Open) -> Result<File, String>;
    /// Asks the system to read the block `object`'s partition table again.
    fn rescan(&mut self, object: &str) -> Result<(), String>;
}

/// Lists the disks now and again whenever udisks2 says something
/// changed, telling each list that differs from the last (`tell` says whether anyone listens); `forget`
/// names a disk whose version is read again (it was written).
pub fn follow<U: Udisks>(
    mut bus: U,
    tell: &mut dyn FnMut(SystemFact) -> bool,
    forget: &Receiver<Text>,
) {
    let mut versions = Versions::default();
    let mut last: Option<Vec<Disk>> = None;
    let mut failed = false;
    loop {
        loop {
            match forget.try_recv() {
                Ok(id) => versions.forget(id.as_str()),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        match bus.objects() {
            Ok(objects) => {
                failed = false;
                let disks = list(&mut bus, &objects, &mut versions);
                if last.as_ref() != Some(&disks) {
                    if !tell(SystemFact::Disks(disks.clone())) {
                        return;
                    }
                    last = Some(disks);
                }
            }
            Err(e) if last.is_none() => {
                eprintln!("faraday-starter: udisks2 does not answer: {e}");
                tell(SystemFact::NoWriter);
                return;
            }
            Err(e) => {
                if !failed {
                    eprintln!("faraday-starter: udisks2: {e}");
                }
                failed = true;
            }
        }
        // Signals bring a change at once; the timeout looks again in
        // case one was missed.
        if let Err(e) = bus.wait(Duration::from_secs(2)) {
            eprintln!("faraday-starter: udisks2: {e}");
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// The partition GUID of the boot partition of the Faraday stick at
/// `device`, as udisks2 says it now.
fn boot_guid<U: Udisks + ?Sized>(bus: &mut U, device: &str) -> Option<String> {
    let objects = bus.objects().ok()?;
    objects
        .disks()
        .into_iter()
        .find(|f| f.disk.device == device)
        .and_then(|f| f.boot)
        .map(|b| b.guid)
        .filter(|g| !g.is_empty())
}

/// The versions read from Faraday sticks' boot partitions, by disk, so a
/// stick is read once while it stays attached.
#[derive(Debug, Default)]
pub struct Versions(BTreeMap<Text, ((Text, u64), BootRead)>);

/// A boot partition as read: its release string and its SHA-256.
type BootRead = (Option<Text>, Option<Text>);

impl Versions {
    /// Reads `id`'s version again next time (it was written).
    pub fn forget(&mut self, id: &str) {
        self.0.remove(id);
    }
}

/// The disks `objects` describe, each Faraday stick with the version
/// its boot partition holds (§4.1): read where the desktop mounted it,
/// or mounted read-only for the moment it takes and unmounted again.
/// The data partition is never mounted, opened or read.
pub fn list<U: Udisks + ?Sized>(
    bus: &mut U,
    objects: &Objects,
    versions: &mut Versions,
) -> Vec<Disk> {
    let found = objects.disks();
    versions
        .0
        .retain(|id, _| found.iter().any(|f| &f.disk.id == id));
    let mut disks = Vec::new();
    for f in found {
        let mut disk = f.disk;
        if let Some(boot) = f.boot {
            let key = (disk.serial.clone(), disk.size);
            let (release, boot_sha256) = match versions.0.get(&disk.id) {
                Some((k, read)) if *k == key => read.clone(),
                _ => {
                    let read = (read_version(bus, &boot), boot_sum(bus, &boot));
                    versions.0.insert(disk.id.clone(), (key, read.clone()));
                    read
                }
            };
            disk.faraday = Some(FaradayStick {
                release,
                read: true,
                boot_sha256,
            });
        }
        disks.push(disk);
    }
    disks
}

/// Costs a read of the whole boot partition and its SHA-256, hex:
/// the partition's block opened read-only, as udisks2 hands it, and read
/// to its end. `None` when it could not be opened or read: the stick is
/// then not known to hold a release's exact boot partition (F244).
fn boot_sum<U: Udisks + ?Sized>(bus: &mut U, boot: &udisks::BootPart) -> Option<Text> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = bus.open(&boot.object, Open::Read).ok()?;
    let mut sum = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => sum.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                eprintln!("faraday-starter: the stick's boot partition could not be read: {e}");
                return None;
            }
        }
    }
    Some(Text::formatted(format_args!(
        "{}",
        faraday_payload::Sha256Sum(sum.finalize().into())
    )))
}

/// Costs a read of the whole boot partition, at most
/// `faraday_boot::MAX_PARTITION` bytes: the partition's block opened
/// read-only. `None` when it could not be read or is larger.
fn boot_bytes<U: Udisks + ?Sized>(bus: &mut U, boot: &udisks::BootPart) -> Option<Vec<u8>> {
    use std::io::Read;
    let f = bus.open(&boot.object, Open::Read).ok()?;
    let mut bytes = Vec::new();
    f.take(faraday_boot::MAX_PARTITION + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= faraday_boot::MAX_PARTITION).then_some(bytes)
}

fn read_version<U: Udisks + ?Sized>(bus: &mut U, boot: &udisks::BootPart) -> Option<Text> {
    if let Some(at) = &boot.mounted {
        return stick::release_at(at).map(|r| Text::of(&r));
    }
    let at = match bus.mount_ro(&boot.object) {
        Ok(at) => at,
        Err(e) => {
            eprintln!("faraday-starter: the stick's boot partition could not be read: {e}");
            return None;
        }
    };
    let release = stick::release_at(&at).map(|r| Text::of(&r));
    if let Err(e) = bus.unmount(&boot.object) {
        eprintln!("faraday-starter: unmounting the stick's boot partition: {e}");
    }
    release
}

/// A disk to write, reached through udisks2 by its whole-disk block.
pub struct Target<U: Udisks> {
    /// The connection.
    pub bus: U,
    /// The whole-disk block's object.
    pub block: String,
}

impl<U: Udisks> Device for Target<U> {
    fn identity(&mut self) -> Result<Identity, Reason> {
        self.bus
            .objects()
            .map_err(|e| Reason::Bus(Text::of(&e)))?
            .identity(&self.block)
            .ok_or(Reason::Gone)
    }

    /// The kernel's logical block size for the disk; 0 (so refused) when
    /// it cannot be read.
    fn sector(&mut self) -> u64 {
        self.bus
            .objects()
            .ok()
            .and_then(|o| o.logical_sector(&self.block))
            .unwrap_or(0)
    }

    fn unmount(&mut self) -> Result<(), Reason> {
        let objects = self.bus.objects().map_err(|e| Reason::Bus(Text::of(&e)))?;
        for fs in objects.desktop_mounted(&self.block) {
            self.bus
                .unmount(&fs)
                .map_err(|e| Reason::Unmounting(Text::of(&e)))?;
        }
        Ok(())
    }

    fn open_write(&mut self) -> Result<File, Reason> {
        self.bus
            .open(&self.block, Open::Write)
            .map_err(|e| Reason::OpenWrite(Text::of(&e)))
    }

    fn open_read(&mut self) -> Result<File, Reason> {
        self.bus
            .open(&self.block, Open::ReadDirect)
            .or_else(|_| self.bus.open(&self.block, Open::Read))
            .map_err(|e| Reason::OpenRead(Text::of(&e)))
    }

    fn rescan(&mut self) -> Result<(), Reason> {
        self.bus
            .rescan(&self.block)
            .map_err(|e| Reason::Bus(Text::of(&e)))
    }
}
