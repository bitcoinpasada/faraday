//! What the Starter reads and does on Linux (and on any system that is not Windows): the
//! computer's facts from sysfs (`docs/STARTER.md` §7.1), the colour scheme through `gsettings`
//! (§5.3), and the restart into the firmware's setup through `systemctl` (§7.3). The Starter never
//! runs as root (D13): every read here is one any user may make.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use faraday_port::Text;
use faraday_port::event::Scheme;
use faraday_port::system::{Camera, Computer, Os, Reason};

use crate::{camera, scheme, tool};

/// The UEFI global variable that says whether Secure Boot is on, as efivarfs names it.
const SECURE_BOOT: &str = "SecureBoot-8be4df61-93ca-11d2-aa0d-e7a6e7b2f4ae";

/// How long the colour scheme is waited for at start (`docs/STARTER.md` §5.3).
const SCHEME_WAIT: Duration = Duration::from_millis(700);

/// What the Starter reads about this computer.
pub(crate) fn computer() -> Computer {
    computer_in(Path::new("/sys"))
}

/// [`computer`] over the sysfs tree `sys`.
pub(crate) fn computer_in(sys: &Path) -> Computer {
    let dmi = |name: &str| {
        let read = fs::read_to_string(sys.join("class").join("dmi").join("id").join(name));
        Text::of(read.as_deref().map_or("", str::trim))
    };
    let efi = sys.join("firmware").join("efi");
    Computer {
        os: Os::Linux,
        maker: dmi("sys_vendor"),
        model: dmi("product_name"),
        family: dmi("product_family"),
        uefi: efi.is_dir(),
        arm: matches!(std::env::consts::ARCH, "aarch64" | "arm"),
        secure_boot: secure_boot(&efi.join("efivars").join(SECURE_BOOT)),
        // Another product's encryption is §6.4's; nothing here unlocks a drive by TPM.
        tpm_unlock: false,
        camera: camera_in(&sys.join("class").join("video4linux")),
    }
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

/// GNOME's `color-scheme`, and where it says neither, a GTK theme named dark; within 0.7 seconds.
pub(crate) fn scheme() -> Option<Scheme> {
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

/// Restarting from the stick is the firmware's `BootNext` through `efibootmgr` and `pkexec`
/// (`docs/STARTER.md` §3.1c), not built: not carried.
pub(crate) fn restart_from_stick() -> Result<(), Reason> {
    Err(Reason::NotCarried)
}
