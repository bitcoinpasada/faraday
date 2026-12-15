//! What the Starter reads about a Linux computer from sysfs, over a made-up sysfs tree.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use faraday_port::system::{Camera, Os};

use super::readings::descriptors;
use super::scratch::Scratch;
use crate::linux::computer_in;

/// A sysfs tree in a fresh temporary folder.
fn tree(name: &str) -> Scratch {
    Scratch::new(&format!("sys-{name}"))
}

/// One video device bound to `driver`, on a USB device with `descriptors`.
fn video(sys: &Path, node: &str, driver: &str, descriptors: &[u8]) {
    let usb = sys.join("devices").join(format!("usb-{node}"));
    let interface = usb.join("1-1:1.0");
    fs::create_dir_all(&interface).expect("a folder");
    fs::write(usb.join("descriptors"), descriptors).expect("written");
    let drivers = sys.join("drivers").join(driver);
    fs::create_dir_all(&drivers).expect("a folder");
    symlink(&drivers, interface.join("driver")).expect("a link");
    let class = sys.join("class").join("video4linux").join(node);
    fs::create_dir_all(&class).expect("a folder");
    symlink(&interface, class.join("device")).expect("a link");
}

/// Invariant: This computer's maker, model, family, UEFI mode and Secure Boot are read from sysfs as STARTER §7.1 says, and a Secure Boot variable that cannot be read is unknown, never off.
/// Regression: the Secure Boot byte was read at the wrong place, or a missing variable read as off, so the checklist told a person with Secure Boot on to turn it off; the variable was looked for under a GUID that is not UEFI's global one, so it was never found.
/// Owner: adapter
#[test]
fn the_firmware_facts_are_read_from_sysfs() {
    let root = tree("firmware");
    let sys = root.join("sys");
    let dmi = sys.join("class").join("dmi").join("id");
    fs::create_dir_all(&dmi).expect("a folder");
    fs::write(dmi.join("sys_vendor"), "Maker Inc.\n").expect("written");
    fs::write(dmi.join("product_name"), "Model 13\n").expect("written");
    fs::write(dmi.join("product_family"), "Family\n").expect("written");
    let vars = sys.join("firmware").join("efi").join("efivars");
    fs::create_dir_all(&vars).expect("a folder");
    let var = vars.join("SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c");
    fs::write(&var, [6, 0, 0, 0, 1]).expect("written");
    let c = computer_in(&root);
    assert_eq!(c.os, Os::Linux);
    assert_eq!(
        (c.maker.as_str(), c.model.as_str(), c.family.as_str()),
        ("Maker Inc.", "Model 13", "Family")
    );
    assert!(c.uefi);
    assert_eq!(c.secure_boot, Some(true));
    fs::write(&var, [6, 0, 0, 0, 0]).expect("written");
    assert_eq!(computer_in(&root).secure_boot, Some(false));
    fs::remove_file(&var).expect("removed");
    assert_eq!(computer_in(&root).secure_boot, None);
    let _ = fs::remove_dir_all(&root);
    let bios = tree("bios");
    let c = computer_in(&bios);
    assert!(!c.uefi);
    assert_eq!(c.secure_boot, None);
    let _ = fs::remove_dir_all(&bios);
}

/// Invariant: The Camera row reads usable for a uvcvideo camera offering uncompressed frames, not usable for a camera with another driver or only compressed frames, and none found without a video device; nothing opens a camera.
/// Regression: a MIPI camera or a Motion JPEG-only webcam read as usable, or no video device read as not usable.
/// Owner: adapter
#[test]
fn the_camera_row_follows_the_driver_and_the_formats() {
    let none = tree("no-camera");
    assert_eq!(computer_in(&none).camera, Camera::None);
    let _ = fs::remove_dir_all(&none);

    let usable = tree("uvc");
    video(
        &usable.join("sys"),
        "video0",
        "uvcvideo",
        &descriptors(0x04),
    );
    video(
        &usable.join("sys"),
        "video1",
        "uvcvideo",
        &descriptors(0x06),
    );
    assert_eq!(computer_in(&usable).camera, Camera::Usable);
    let _ = fs::remove_dir_all(&usable);

    let compressed = tree("mjpeg");
    video(
        &compressed.join("sys"),
        "video0",
        "uvcvideo",
        &descriptors(0x06),
    );
    assert_eq!(computer_in(&compressed).camera, Camera::NotUsable);
    let _ = fs::remove_dir_all(&compressed);

    let mipi = tree("mipi");
    video(&mipi.join("sys"), "video0", "unicam", &descriptors(0x04));
    assert_eq!(computer_in(&mipi).camera, Camera::NotUsable);
    let _ = fs::remove_dir_all(&mipi);
}

/// Invariant: A disk is unlocked by the TPM when a line of /etc/crypttab names a tpm2-device among its options, and not otherwise (a comment, another option, a short line), so the checklist asks about the start-up PIN only where it matters.
/// Regression: the Starter told every Linux computer that no TPM unlocks its disk, so the encrypted-disk row never showed.
/// Owner: adapter
#[test]
fn a_tpm_in_the_crypttab_is_read_as_unlocking_the_disk() {
    let root = tree("crypttab");
    let etc = root.join("etc");
    fs::create_dir_all(&etc).expect("a folder");
    assert!(!computer_in(&root).tpm_unlock);
    let table = |body: &str| fs::write(etc.join("crypttab"), body).expect("written");
    table("# cryptroot UUID=1 none tpm2-device=auto\ncryptroot UUID=1 none luks\n");
    assert!(!computer_in(&root).tpm_unlock);
    table("cryptroot UUID=1 none luks,tpm2-device=auto,discard\n");
    assert!(computer_in(&root).tpm_unlock);
    let _ = fs::remove_dir_all(&root);
}
