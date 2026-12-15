//! What is attached that is of concern (`docs/STARTER.md` §3.1a), from made-up answers as Windows'
//! calls give them (UTF-16 registry values, output technologies, device paths). Never a real
//! person's device dump.

use faraday_port::system::{Camera, Concern, ConcernKind as Kind};

use crate::windows::devices::{
    HDMI, INTERNAL, Output, RawCamera, RawUsb, camera as camera_of, concerns, edid_key, guest,
    output_kind, usb_devices, usb_ids, usb_interface,
};
use crate::windows::registry::multi_sz;

/// A made-up EDID: the header, the maker's PNP ID and a monitor name.
fn edid(maker: &str, name: &str) -> Vec<u8> {
    let mut e = vec![0u8; 128];
    e[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
    let b = maker.as_bytes();
    let v = (u16::from(b[0] - b'A' + 1) << 10)
        | (u16::from(b[1] - b'A' + 1) << 5)
        | u16::from(b[2] - b'A' + 1);
    e[8..10].copy_from_slice(&v.to_be_bytes());
    if !name.is_empty() {
        e[75] = 0xfc;
        let mut text = [0x20u8; 13];
        text[..name.len()].copy_from_slice(name.as_bytes());
        if name.len() < 13 {
            text[name.len()] = 0x0a;
        }
        e[77..90].copy_from_slice(&text);
    }
    e
}

fn kinds(c: &[Concern]) -> Vec<(Kind, &str)> {
    c.iter().map(|c| (c.kind, c.name.as_str())).collect()
}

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

/// Invariant: An analogue TV is told by its connection; a wireless display is not told as anything.
/// Regression: a wireless display was shown as a TV.
/// Owner: adapter
#[test]
fn output_technology_says_an_analogue_tv_and_nothing_for_a_wireless_display() {
    // Miracast (15) is nothing the Starter holds or says anything about.
    assert_eq!(output_kind(15), None);
    assert_eq!(output_kind(2), Some(Kind::Tv));
    assert_eq!(output_kind(HDMI), None);
    assert_eq!(output_kind(INTERNAL), None);
    assert_eq!(output_kind(10), None);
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

/// Invariant: A virtual machine is told, and a computer whose Windows uses virtualization for its own security is not one.
/// Regression: an ordinary Windows 11 laptop was told to be a virtual machine.
/// Owner: adapter
#[test]
fn a_hypervisor_counts_unless_windows_is_its_root_partition() {
    assert!(guest(1 << 31, b"Microsoft Hv", 0));
    assert!(guest(1 << 31, b"KVMKVMKVM\0\0\0", 0));
    // Virtualization-based security: Windows is the root partition.
    assert!(!guest(1 << 31, b"Microsoft Hv", 1));
    assert!(!guest(0, b"\0\0\0\0\0\0\0\0\0\0\0\0", 0));
}

/// Invariant: The virtual machine, the TV and the wireless keyboard receiver are told by name, and an ordinary monitor and a camera are not.
/// Regression: an ordinary monitor was told as a TV, or a receiver was missed.
/// Owner: adapter
#[test]
fn everything_windows_reports_is_read_in_order() {
    let outputs = [
        Output {
            technology: INTERNAL,
            name: String::new(),
            path: "p0".into(),
            edid: Some(edid("ABC", "")),
        },
        Output {
            technology: HDMI,
            name: "EXAMPLE TV".into(),
            path: "p1".into(),
            edid: Some(edid("XYZ", "EXAMPLE TV")),
        },
        Output {
            technology: HDMI,
            name: "EXAMPLE 27".into(),
            path: "p2".into(),
            edid: Some(edid("XYZ", "EXAMPLE 27")),
        },
    ];
    let usb = [
        raw(
            &[r"USB\VID_046D&PID_C548&REV_0400"],
            &[r"USB\Class_03&SubClass_01&Prot_01"],
            "USB Receiver",
            "Logitech",
        ),
        raw(
            &[r"USB\VID_1234&PID_0001&REV_0100"],
            &[r"USB\Class_0E&SubClass_01&Prot_00"],
            "HDMI Capture",
            "Example",
        ),
    ];
    let found = concerns(Some("Hyper-V".into()), &outputs, &usb);
    assert_eq!(
        kinds(&found),
        vec![
            (Kind::VirtualMachine, "Hyper-V"),
            (Kind::Tv, "EXAMPLE TV"),
            (Kind::BoltReceiver, "Logitech USB Receiver"),
        ]
    );
    assert!(concerns(None, &[], &[]).is_empty());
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
