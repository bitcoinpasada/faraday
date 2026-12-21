//! What is attached that is of concern (`docs/STARTER.md` §3.1a), from made-up answers as Windows'
//! calls give them (UTF-16 registry values, device paths). Never a real person's device dump.

use faraday_port::system::Camera;

use crate::windows::devices::{
    RawCamera, RawUsb, camera as camera_of, edid_key, usb_devices, usb_ids, usb_interface,
};
use crate::windows::registry::multi_sz;

/// A `REG_MULTI_SZ` as the registry hands it back.
fn multi(items: &[&str]) -> Vec<u8> {
    let mut units: Vec<u16> = Vec::new();
    for s in items {
        units.extend(s.encode_utf16());
        units.push(0);
    }
    units.push(0);
    units.iter().flat_map(|u| u.to_le_bytes()).collect()
}

fn raw(hw: &[&str], compat: &[&str], bus: &str, maker: &str) -> RawUsb {
    RawUsb {
        hardware_ids: multi_sz(&multi(hw)),
        compatible_ids: multi_sz(&multi(compat)),
        bus_description: bus.into(),
        description: "USB Input Device".into(),
        maker: maker.into(),
    }
}

/// Invariant: A monitor's details are read only from that monitor's own registry key.
/// Regression: a device path led the read to another key.
/// Owner: adapter
#[test]
fn the_monitors_edid_key_comes_from_its_device_path() {
    assert_eq!(
        edid_key(
            r"\\?\DISPLAY#SAM0F9C#5&1a2b3c4d&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
        )
        .as_deref(),
        Some(
            r"SYSTEM\CurrentControlSet\Enum\DISPLAY\SAM0F9C\5&1a2b3c4d&0&UID4352\Device Parameters"
        )
    );
    assert_eq!(edid_key(r"\\?\USB#VID_1234#x#{guid}"), None);
    assert_eq!(edid_key(r"\\?\DISPLAY#..\..#x#{guid}"), None);
    assert_eq!(edid_key("DISPLAY#SAM0F9C#x"), None);
}

/// Invariant: A USB device's vendor, product and interface are what Windows lists.
/// Regression: a hub or a composite device was read as a device with IDs of its own.
/// Owner: adapter
#[test]
fn hardware_and_compatible_ids_give_the_ids_and_the_interface() {
    assert_eq!(
        usb_ids(r"USB\VID_046D&PID_C52B&REV_1211"),
        Some((0x046d, 0xc52b))
    );
    assert_eq!(
        usb_ids(r"USB\VID_1D6B&PID_0104&MI_00"),
        Some((0x1d6b, 0x0104))
    );
    assert_eq!(usb_ids(r"USB\ROOT_HUB30"), None);
    assert_eq!(
        usb_interface(r"USB\Class_03&SubClass_01&Prot_02"),
        Some((3, 1, 2))
    );
    assert_eq!(usb_interface(r"USB\Class_03&SubClass_01"), None);
    assert_eq!(usb_interface(r"USB\COMPOSITE"), None);
}

/// Invariant: A USB device with several interfaces is one device.
/// Regression: each interface of one device was told as a device.
/// Owner: adapter
#[test]
fn a_composite_devices_interfaces_join_their_device() {
    let listed = [
        raw(
            &[r"USB\VID_1D6B&PID_0104&REV_0510", r"USB\VID_1D6B&PID_0104"],
            &[r"USB\COMPOSITE"],
            "",
            "(Standard USB Host Controller)",
        ),
        raw(
            &[r"USB\VID_1D6B&PID_0104&REV_0510&MI_00"],
            &[r"USB\Class_03&SubClass_01&Prot_01", r"USB\Class_03"],
            "",
            "",
        ),
        raw(
            &[r"USB\VID_1D6B&PID_0104&REV_0510&MI_02"],
            &[r"USB\Class_08&SubClass_06&Prot_50"],
            "",
            "",
        ),
    ];
    let found = usb_devices(&listed);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1.interfaces, vec![(3, 1, 1), (8, 6, 0x50)]);
    assert_eq!(found[0].1.manufacturer, "");
}

fn cam(instance_id: &str, class: &str, service: &str) -> RawCamera {
    RawCamera {
        instance_id: instance_id.into(),
        class: class.into(),
        service: service.into(),
    }
}

/// Invariant: Only a USB video camera is told as one Faraday can use, and a scanner is not a camera.
/// Regression: a laptop's built-in camera Linux cannot use was told as usable.
/// Owner: adapter
#[test]
fn windows_camera_is_usable_only_as_a_usb_video_device() {
    let usb = cam(
        r"USB\VID_0000&PID_0001&MI_00\6&1&0&0000",
        "Camera",
        "usbvideo",
    );
    let mipi = cam(r"ACPI\EXAMPLE0001\0", "Camera", "ExampleIsp");
    let scanner = cam(r"USB\VID_0000&PID_0002\1", "Image", "usbscan");
    let old_usb = cam(r"USB\VID_0000&PID_0003\1", "Image", "usbvideo");
    let camera = |d: &[RawCamera]| camera_of(Some(d));
    assert_eq!(camera(std::slice::from_ref(&usb)), Camera::Usable);
    assert_eq!(camera(&[mipi.clone(), usb]), Camera::Usable);
    assert_eq!(camera(&[old_usb]), Camera::Usable);
    assert_eq!(camera(&[mipi]), Camera::NotUsable);
    assert_eq!(camera(&[scanner]), Camera::None);
    assert_eq!(camera(&[]), Camera::None);
    assert_eq!(camera_of(None), Camera::Unknown);
}
