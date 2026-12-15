//! What the Starter reads about a Linux computer from sysfs, over a made-up sysfs tree.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use faraday_port::system::{Camera, Os};

use super::readings::descriptors;
use crate::linux::computer_in;

/// A sysfs tree in a fresh temporary folder.
fn tree(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("faraday-os-sys-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a folder");
    dir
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
/// Regression: the Secure Boot byte was read at the wrong place, or a missing variable read as off, so the checklist told a person with Secure Boot on to turn it off.
/// Owner: adapter
#[test]
fn the_firmware_facts_are_read_from_sysfs() {
    let sys = tree("firmware");
    let dmi = sys.join("class").join("dmi").join("id");
    fs::create_dir_all(&dmi).expect("a folder");
    fs::write(dmi.join("sys_vendor"), "Maker Inc.\n").expect("written");
    fs::write(dmi.join("product_name"), "Model 13\n").expect("written");
    fs::write(dmi.join("product_family"), "Family\n").expect("written");
    let vars = sys.join("firmware").join("efi").join("efivars");
    fs::create_dir_all(&vars).expect("a folder");
    let var = vars.join("SecureBoot-8be4df61-93ca-11d2-aa0d-e7a6e7b2f4ae");
    fs::write(&var, [6, 0, 0, 0, 1]).expect("written");
    let c = computer_in(&sys);
    assert_eq!(c.os, Os::Linux);
    assert_eq!(
        (c.maker.as_str(), c.model.as_str(), c.family.as_str()),
        ("Maker Inc.", "Model 13", "Family")
    );
    assert!(c.uefi);
    assert_eq!(c.secure_boot, Some(true));
    fs::write(&var, [6, 0, 0, 0, 0]).expect("written");
    assert_eq!(computer_in(&sys).secure_boot, Some(false));
    fs::remove_file(&var).expect("removed");
    assert_eq!(computer_in(&sys).secure_boot, None);
    let _ = fs::remove_dir_all(&sys);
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
    video(&usable, "video0", "uvcvideo", &descriptors(0x04));
    video(&usable, "video1", "uvcvideo", &descriptors(0x06));
    assert_eq!(computer_in(&usable).camera, Camera::Usable);
    let _ = fs::remove_dir_all(&usable);

    let compressed = tree("mjpeg");
    video(&compressed, "video0", "uvcvideo", &descriptors(0x06));
    assert_eq!(computer_in(&compressed).camera, Camera::NotUsable);
    let _ = fs::remove_dir_all(&compressed);

    let mipi = tree("mipi");
    video(&mipi, "video0", "unicam", &descriptors(0x04));
    assert_eq!(computer_in(&mipi).camera, Camera::NotUsable);
    let _ = fs::remove_dir_all(&mipi);
}
