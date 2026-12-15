//! What is attached that is of concern (`docs/STARTER.md` §3.1a), as the Linux adapter reads it
//! from a made-up `/sys` and `/proc` in a temporary directory. Never a real person's device dump.

use std::fs;
use std::path::Path;

use faraday_port::Text;
use faraday_port::system::{Concern, ConcernKind as Kind};

use super::scratch::Scratch;
use crate::linux::devices::{read, screens, usb, virtual_machine};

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

fn tree(name: &str) -> Scratch {
    Scratch::new(&format!("devices-{name}"))
}

fn put(root: &Path, path: &str, bytes: &[u8]) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().expect("parent")).expect("folders");
    fs::write(p, bytes).expect("file");
}

fn connector(root: &Path, name: &str, status: &str, edid: &[u8]) {
    put(
        root,
        &format!("sys/class/drm/{name}/status"),
        format!("{status}\n").as_bytes(),
    );
    put(root, &format!("sys/class/drm/{name}/edid"), edid);
}

fn device(root: &Path, port: &str, ids: (&str, &str), strings: (&str, &str), ifs: &[&str]) {
    let d = format!("sys/bus/usb/devices/{port}");
    put(
        root,
        &format!("{d}/idVendor"),
        format!("{}\n", ids.0).as_bytes(),
    );
    put(
        root,
        &format!("{d}/idProduct"),
        format!("{}\n", ids.1).as_bytes(),
    );
    if !strings.0.is_empty() {
        put(
            root,
            &format!("{d}/manufacturer"),
            format!("{}\n", strings.0).as_bytes(),
        );
    }
    if !strings.1.is_empty() {
        put(
            root,
            &format!("{d}/product"),
            format!("{}\n", strings.1).as_bytes(),
        );
    }
    for (n, class) in ifs.iter().enumerate() {
        let (c, s, p) = (&class[..2], &class[2..4], &class[4..6]);
        let i = format!("sys/bus/usb/devices/{port}:1.{n}");
        put(
            root,
            &format!("{i}/bInterfaceClass"),
            format!("{c}\n").as_bytes(),
        );
        put(
            root,
            &format!("{i}/bInterfaceSubClass"),
            format!("{s}\n").as_bytes(),
        );
        put(
            root,
            &format!("{i}/bInterfaceProtocol"),
            format!("{p}\n").as_bytes(),
        );
    }
}

/// Invariant: A connected screen of concern (a TV, a KVM's capture side) is found by its EDID, and a panel, a disconnected connector's old EDID and the card itself are not.
/// Regression: a TV's EDID left on a connector no longer connected was reported, so the checklist warned of a screen that was gone.
/// Owner: adapter
#[test]
fn connected_screens_are_read_by_their_edid() {
    let root = tree("screens");
    // The laptop's own panel, connected, with no name.
    connector(&root, "card1-eDP-1", "connected", &edid("ABC", ""));
    // A TV on HDMI, connected.
    connector(
        &root,
        "card1-HDMI-A-1",
        "connected",
        &edid("SAM", "EXAMPLE TV"),
    );
    // A TV's EDID left on a connector no longer connected.
    connector(
        &root,
        "card1-HDMI-A-2",
        "disconnected",
        &edid("SAM", "OTHER TV"),
    );
    // A connector with nothing at all.
    connector(&root, "card1-DP-1", "disconnected", &[]);
    // The card itself is not a connector.
    put(&root, "sys/class/drm/card1/dev", b"226:1\n");
    let found = screens(&root);
    assert_eq!(kinds(&found), vec![(Kind::Tv, "EXAMPLE TV")]);
    assert_eq!(found[0].id, "drm:card1-HDMI-A-1");
}

/// Invariant: A USB device is judged by its identity and its interfaces: an IP-KVM's gadget and a wireless receiver are of concern, a root hub, a webcam and a wired keyboard are not.
/// Regression: a wired keyboard or a webcam was reported as of concern, or a gadget with no name was not reported.
/// Owner: adapter
#[test]
fn usb_devices_are_read_with_their_interfaces() {
    let root = tree("usb");
    // A root Starter, a webcam, a wired keyboard: none of concern.
    device(
        &root,
        "usb1",
        ("1d6b", "0002"),
        ("Linux Foundation", "xHCI Host Controller"),
        &["090000"],
    );
    device(
        &root,
        "1-1",
        ("1234", "0001"),
        ("Example", "HD Webcam"),
        &["0e0100", "0e0200"],
    );
    device(
        &root,
        "1-2",
        ("1234", "0002"),
        ("Example", "USB Keyboard"),
        &["030101"],
    );
    // An IP-KVM's gadget: keyboard, mouse and disk.
    device(
        &root,
        "1-3",
        ("1d6b", "0104"),
        ("", ""),
        &["030101", "030102", "080650"],
    );
    // A receiver.
    device(
        &root,
        "1-4.2",
        ("046d", "c52b"),
        ("Example", "USB Receiver"),
        &["030101", "030102"],
    );
    let found = usb(&root);
    assert_eq!(
        kinds(&found),
        vec![(Kind::Kvm, ""), (Kind::Receiver, "Example USB Receiver")]
    );
    assert_eq!(found[1].id, "usb:1-4.2:046d:c52b");
}

/// Invariant: A virtual machine is found by its firmware's maker or its CPU's hypervisor flag, named by what the firmware says, and a computer with neither is not one.
/// Regression: a guest with an unknown firmware maker was missed though its CPU said hypervisor.
/// Owner: adapter
#[test]
fn a_virtual_machine_by_its_firmware_or_its_cpu_flag() {
    let root = tree("vm-firmware");
    put(&root, "sys/class/dmi/id/sys_vendor", b"QEMU\n");
    put(
        &root,
        "sys/class/dmi/id/product_name",
        b"Standard PC (Q35 + ICH9, 2009)\n",
    );
    assert_eq!(
        virtual_machine(&root).map(|c| c.name),
        Some(Text::of("QEMU"))
    );

    let root = tree("vm-flag");
    put(&root, "sys/class/dmi/id/sys_vendor", b"Example Computers\n");
    put(&root, "sys/class/dmi/id/product_name", b"Example 14\n");
    put(
        &root,
        "proc/cpuinfo",
        b"processor\t: 0\nflags\t\t: fpu vme hypervisor lm\n",
    );
    assert_eq!(
        virtual_machine(&root).map(|c| c.name),
        Some(Text::of("Example Computers Example 14"))
    );

    let root = tree("vm-none");
    put(&root, "sys/class/dmi/id/sys_vendor", b"Example Computers\n");
    put(&root, "proc/cpuinfo", b"flags\t\t: fpu vme lm\n");
    assert!(virtual_machine(&root).is_none());
}

/// Invariant: Everything of concern read together comes in the order virtual machine, screens, USB devices, and a computer with nothing known says nothing.
/// Regression: a computer with nothing attached was reported as having something of concern.
/// Owner: adapter
#[test]
fn everything_together_and_nothing_known_says_nothing() {
    let root = tree("all");
    put(&root, "sys/class/dmi/id/sys_vendor", b"innotek GmbH\n");
    put(&root, "sys/class/dmi/id/product_name", b"VirtualBox\n");
    connector(
        &root,
        "card0-HDMI-A-1",
        "connected",
        &edid("XYZ", "PiKVM V4"),
    );
    let found = read(&root);
    assert_eq!(
        kinds(&found),
        vec![
            (Kind::VirtualMachine, "VirtualBox"),
            (Kind::Kvm, "PiKVM V4"),
        ]
    );
    assert!(read(&tree("empty")).is_empty());
}
