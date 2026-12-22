//! What the grant helper hands out and keeps back, over a stand-in `/sys`
//! and `/dev`, with the changes of ownership recorded instead of made.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use faraday_boot::medium::Record;
use faraday_grant::{Decision, FINDER_ID, Finder, GIVE_UP, Grant, Owner, SETTLE};

/// Who owns each node, as the helper left it.
#[derive(Default)]
struct Owners {
    by_node: std::collections::BTreeMap<String, &'static str>,
    /// Interfaces a driver was asked for.
    probed: Vec<String>,
    /// Webcams whose camera came up, by device.
    cameras: Vec<String>,
    /// Who owns each node by user and group, where the helper changed it.
    assigned: std::collections::BTreeMap<String, (u32, u32)>,
    /// Each node given to the disk process, in order.
    given: Vec<String>,
    /// While this file is there, a change of the owner it names fails:
    /// `give` or `back`.
    fails: Option<PathBuf>,
}

impl Owners {
    fn refuses(&self, change: &str) -> std::io::Result<()> {
        let fails = self.fails.as_deref().map(fs::read_to_string);
        if fails.is_some_and(|f| f.is_ok_and(|f| f == change)) {
            return Err(std::io::Error::other("refused"));
        }
        Ok(())
    }
}

impl Owner for &mut Owners {
    fn take(&mut self, node: &Path) -> std::io::Result<()> {
        self.by_node.insert(name(node), "grant");
        self.assigned.insert(name(node), (202, 202));
        Ok(())
    }
    fn give(&mut self, node: &Path) -> std::io::Result<()> {
        self.refuses("give")?;
        self.given.push(name(node));
        self.by_node.insert(name(node), "disk");
        self.assigned.insert(name(node), (201, 201));
        Ok(())
    }
    fn back(&mut self, node: &Path) -> std::io::Result<()> {
        self.refuses("back")?;
        self.by_node.insert(name(node), "root");
        self.assigned.insert(name(node), (0, 0));
        Ok(())
    }
    fn assign(&mut self, node: &Path, uid: u32, gid: u32, _mode: u32) -> std::io::Result<()> {
        self.assigned.insert(name(node), (uid, gid));
        Ok(())
    }
    fn owner_of(&mut self, node: &Path) -> std::io::Result<(u32, u32)> {
        Ok(self.assigned.get(&name(node)).copied().unwrap_or((0, 0)))
    }
    /// uvcvideo as the kernel runs it: bound to a webcam's first video
    /// interface, it claims the device's other video interfaces, and with
    /// none there, or one not yet authorised, it leaves no camera.
    fn probe(&mut self, drivers_probe: &Path, interface: &str) -> std::io::Result<()> {
        self.probed.push(interface.to_string());
        let devices = drivers_probe.parent().unwrap().join("devices");
        let read =
            |n: &str, f: &str| fs::read_to_string(devices.join(n).join(f)).unwrap_or_default();
        let video = |n: &str| read(n, "bInterfaceClass").trim() == "0e";
        let (device, number) = interface.split_once(':').unwrap();
        if number != "1.0" || !video(interface) {
            return Ok(());
        }
        let others: Vec<String> = fs::read_dir(&devices)?
            .flatten()
            .map(|e| name(&e.path()))
            .filter(|n| n.starts_with(&format!("{device}:")) && n != interface && video(n))
            .collect();
        let claimed =
            !others.is_empty() && others.iter().all(|n| read(n, "authorized").trim() == "1");
        if claimed {
            fs::create_dir_all(devices.join(interface).join("driver"))?;
            self.cameras.push(device.to_string());
        }
        Ok(())
    }
    fn authorize(&mut self, attr: &Path) -> std::io::Result<()> {
        fs::write(attr, "1\n")?;
        let owner = attr.parent().unwrap();
        self.by_node.insert(name(owner), "authorized");
        Ok(())
    }
}

fn name(p: &Path) -> String {
    p.file_name().unwrap().to_string_lossy().into_owned()
}

/// A boot sector with this FAT16 label.
fn sector(label: &str) -> Vec<u8> {
    let mut b = vec![0u8; 512];
    b[22] = 32;
    b[38] = 0x29;
    let mut l = [b' '; 11];
    l[..label.len()].copy_from_slice(label.as_bytes());
    b[43..54].copy_from_slice(&l);
    b[510] = 0x55;
    b[511] = 0xAA;
    b
}

struct Machine {
    root: PathBuf,
}

impl Machine {
    fn new(name: &str) -> Machine {
        let root =
            std::env::temp_dir().join(format!("faraday-grant-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sys/class/block")).unwrap();
        fs::create_dir_all(root.join("dev")).unwrap();
        fs::create_dir_all(root.join("run")).unwrap();
        let m = Machine { root };
        // The finder has looked and found no stick of this build, unless
        // a test says otherwise.
        m.record("none\n");
        m
    }

    /// The medium's record, as the finder or the image wrote it.
    fn record(&self, text: &str) {
        fs::write(self.root.join("run/exchange"), text).unwrap();
    }

    fn clean(&self, on: bool) {
        let m = self.root.join("run/clean");
        if on {
            fs::write(m, b"clean\n").unwrap();
        } else {
            let _ = fs::remove_file(m);
        }
    }

    /// A disk on `bus` (a path under devices/) with partitions of
    /// (GPT name, boot sector), linked from class/block as the kernel
    /// does, by a relative link.
    fn disk(&self, bus: &str, disk: &str, parts: &[(&str, Vec<u8>)]) {
        let spans: Vec<(u64, u64)> = (0..parts.len() as u64)
            .map(|k| (2048 + k * 4096, 4096))
            .collect();
        self.disk_laid(bus, disk, "4", parts, &spans);
    }

    /// A disk as [`Machine::disk`] makes one, with its sequence number and
    /// each partition's start and size in sectors.
    fn disk_laid(
        &self,
        bus: &str,
        disk: &str,
        seq: &str,
        parts: &[(&str, Vec<u8>)],
        spans: &[(u64, u64)],
    ) {
        let d = self.root.join("sys/devices").join(bus).join(disk);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("diskseq"), format!("{seq}\n")).unwrap();
        symlink(
            PathBuf::from("../../devices").join(bus).join(disk),
            self.root.join("sys/class/block").join(disk),
        )
        .unwrap();
        for (k, (partname, head)) in parts.iter().enumerate() {
            // The kernel puts a `p` between a disk name ending in a digit
            // and the partition number.
            let p = if disk.ends_with(|c: char| c.is_ascii_digit()) {
                "p"
            } else {
                ""
            };
            let node = format!("{disk}{p}{}", k + 1);
            let part = d.join(&node);
            fs::create_dir_all(&part).unwrap();
            fs::write(part.join("partition"), format!("{}\n", k + 1)).unwrap();
            fs::write(part.join("start"), format!("{}\n", spans[k].0)).unwrap();
            fs::write(part.join("size"), format!("{}\n", spans[k].1)).unwrap();
            fs::write(part.join("uevent"), format!("PARTNAME={partname}\n")).unwrap();
            let rel = PathBuf::from("../../devices")
                .join(bus)
                .join(disk)
                .join(&node);
            symlink(rel, self.root.join("sys/class/block").join(&node)).unwrap();
            fs::write(self.root.join("dev").join(&node), head).unwrap();
        }
    }

    fn grant<'a>(&self, owners: &'a mut Owners) -> Grant<&'a mut Owners> {
        Grant::new(
            &self.root.join("sys"),
            &self.root.join("dev"),
            &self.root.join("run/clean"),
            &self.root.join("run/exchange"),
            owners,
        )
    }

    /// A stick written from a Faraday image of build `release` (or an
    /// ordinary stick with `None`): a Faraday stick's layout, the names an
    /// ordinary stick has, and the release string in its boot partition.
    fn stick(&self, port: &str, disk: &str, seq: &str, release: Option<&str>) {
        self.stick_laid(
            port,
            disk,
            seq,
            release,
            STICK_SECTORS,
            &[(2048, 131_072), (133_120, 262_144)],
        );
    }

    /// A stick as [`Machine::stick`] makes one, on a disk of
    /// `disk_sectors` sectors, with each partition's start and size.
    fn stick_laid(
        &self,
        port: &str,
        disk: &str,
        seq: &str,
        release: Option<&str>,
        disk_sectors: u64,
        spans: &[(u64, u64)],
    ) {
        let mut boot = sector("EFI");
        boot.resize(PIECE + 65_536, 0x80);
        if let Some(r) = release {
            write_release(&mut boot, PIECE + 1000, r);
        }
        let bus = format!("pci0/usb1/{port}/host0/block");
        let mut parts = vec![
            ("EFI system partition", boot),
            ("Basic data partition", sector("NO NAME")),
        ];
        // A third partition has a name and a boot sector too.
        parts.resize(spans.len().max(2), ("Extra", sector("NO NAME")));
        self.disk_laid(&bus, disk, seq, &parts, spans);
        fs::write(
            self.root
                .join("sys/devices")
                .join(bus)
                .join(disk)
                .join("size"),
            format!("{disk_sectors}\n"),
        )
        .unwrap();
    }

    fn finder(&self, release: &str) -> Finder {
        Finder::new(&self.root.join("sys"), &self.root.join("dev"), release)
    }
}

/// How much of a boot partition the finder reads at a time.
const PIECE: usize = 1 << 20;

/// Puts a kernel's release string at `at` in a boot partition.
fn write_release(boot: &mut [u8], at: usize, release: &str) {
    let text = format!("\0{release} (user@host) #1 SMP\0");
    boot[at..at + text.len()].copy_from_slice(text.as_bytes());
}

impl Drop for Machine {
    /// The tree is a test's own; leaving it fills the temp directory.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Invariant: The disk process is given the partitions of USB sticks and of the Pi's card, but no boot partition, and no partition of a disk inside the computer.
/// Regression: The bus or the boot partition is no longer looked at, and the disk process may write the running system or the computer's own disk.
/// Owner: adapter
#[test]
fn a_stick_is_handed_out_while_clean_and_the_boot_partition_never() {
    let m = Machine::new("hand");
    // The boot stick, its boot partition named in GPT; an ordinary stick;
    // the laptop's own disk, not on USB; and the Pi's own card, whose
    // first partition is its boot partition.
    m.disk(
        "pci0/usb1/1-1/host0/target0/0:0:0:0/block",
        "sda",
        &[
            ("FARADAYBOOT", sector("FARADAYBOOT")),
            ("FARADAYDATA", sector("FARADAYDATA")),
        ],
    );
    m.disk("pci0/usb2/2-1/block", "sdc", &[("", sector("TESTSTICK"))]);
    m.disk(
        "pci0/0000:00:1f.2/ata1/block",
        "sdd",
        &[("", sector("WINDOWS"))],
    );
    m.disk(
        "soc/mmc0/block",
        "mmcblk0",
        &[("", sector("FARADAYBOOT")), ("", sector("FARADAYDATA"))],
    );
    m.clean(true);
    let mut owners = Owners::default();
    let mut g = m.grant(&mut owners);
    g.tick();
    let decided: Vec<(String, Decision)> = g
        .decided
        .iter()
        .map(|(id, (_, d))| (id.clone(), *d))
        .collect();
    assert_eq!(
        decided,
        vec![
            ("mmcblk0p1#4".into(), Decision::Boot),
            ("mmcblk0p2#4".into(), Decision::Handed),
            ("sda1#4".into(), Decision::Boot),
            ("sda2#4".into(), Decision::Handed),
            ("sdc1#4".into(), Decision::Handed),
        ]
    );
    drop(g);
    // Neither boot partition was touched, nor the laptop's own disk.
    assert_eq!(owners.by_node.get("sda1"), None);
    assert_eq!(owners.by_node.get("mmcblk0p1"), None);
    assert_eq!(owners.by_node.get("sda2"), Some(&"disk"));
    assert_eq!(owners.by_node.get("sdc1"), Some(&"disk"));
    assert_eq!(owners.by_node.get("sdd1"), None);
}

/// Invariant: A stick is the disk process's only while the app is clean: it is taken back when a key is loaded, and given again once the app is clean.
/// Regression: A partition once given is not looked at again, and the disk process keeps the stick while a key is loaded.
/// Owner: adapter
#[test]
fn nothing_is_handed_out_until_clean_and_everything_comes_back_when_it_is_not() {
    let m = Machine::new("clean");
    m.disk("pci0/usb1/1-1/block", "sdb", &[("", sector("TESTSTICK"))]);
    let mut owners = Owners::default();
    let mut g = m.grant(&mut owners);
    // The app loads a key at the third look: the marker goes, and the
    // stick with it.
    for clean in [false, true, false, true] {
        m.clean(clean);
        g.tick();
        let want = if clean {
            Decision::Handed
        } else {
            Decision::Waiting
        };
        assert_eq!(g.decided["sdb1#4"].1, want);
    }
    m.clean(false);
    g.tick();
    drop(g);
    assert_eq!(owners.by_node.get("sdb1"), Some(&"root"));
    assert_eq!(owners.given, ["sdb1", "sdb1"]);
}

/// Invariant: A partition that could not be taken back when a key was loaded is tried again at each look until it is root's.
/// Regression: The failed change is written down as done, and the disk process keeps the stick for as long as the key is loaded.
/// Owner: adapter
#[test]
fn a_partition_that_could_not_be_taken_back_is_tried_again() {
    let m = Machine::new("stuck");
    m.disk("pci0/usb1/1-1/block", "sdb", &[("", sector("TESTSTICK"))]);
    let fails = m.root.join("run/fails");
    let mut owners = Owners {
        fails: Some(fails.clone()),
        ..Owners::default()
    };
    let mut g = m.grant(&mut owners);
    m.clean(true);
    g.tick();
    fs::write(&fails, "back").unwrap();
    m.clean(false);
    g.tick();
    assert_eq!(g.decided["sdb1#4"].1, Decision::Failed);
    fs::remove_file(&fails).unwrap();
    g.tick();
    assert_eq!(g.decided["sdb1#4"].1, Decision::Waiting);
    drop(g);
    assert_eq!(owners.by_node.get("sdb1"), Some(&"root"));
}

/// Invariant: A partition that could not be given to the disk process goes back to root, and is given at a later look.
/// Regression: The failure is final, and a stick plugged in at a bad moment is never read; or its node stays the helper's.
/// Owner: adapter
#[test]
fn a_partition_that_could_not_be_given_goes_back_and_is_tried_again() {
    let m = Machine::new("not-given");
    m.disk("pci0/usb1/1-1/block", "sdb", &[("", sector("TESTSTICK"))]);
    m.clean(true);
    let fails = m.root.join("run/fails");
    fs::write(&fails, "give").unwrap();
    let mut owners = Owners {
        fails: Some(fails.clone()),
        ..Owners::default()
    };
    m.grant(&mut owners).tick();
    assert_eq!(owners.by_node.get("sdb1"), Some(&"root"));
    let mut g = m.grant(&mut owners);
    g.tick();
    assert_eq!(g.decided["sdb1#4"].1, Decision::Failed);
    fs::remove_file(&fails).unwrap();
    g.tick();
    assert_eq!(g.decided["sdb1#4"].1, Decision::Handed);
}

/// Invariant: A stick swapped for another between two looks is a new stick, given to the disk process like the first.
/// Regression: A partition is known by its node's name alone, so the second stick is taken for the first and stays root's.
/// Owner: adapter
#[test]
fn a_stick_swapped_between_two_looks_is_handed_out_too() {
    let m = Machine::new("swapped");
    m.disk("pci0/usb1/1-1/block", "sdb", &[("", sector("TESTSTICK"))]);
    m.clean(true);
    let mut owners = Owners::default();
    let mut g = m.grant(&mut owners);
    g.tick();
    // The kernel numbers each disk it finds.
    let seq = m.root.join("sys/devices/pci0/usb1/1-1/block/sdb/diskseq");
    fs::write(seq, "5\n").unwrap();
    g.tick();
    g.tick();
    drop(g);
    assert_eq!(owners.given, ["sdb1", "sdb1"]);
}

impl Machine {
    /// A USB device on `port` of bus 1 with interfaces of these classes,
    /// not authorised by the kernel: what `usbcore.authorized_default=2`
    /// leaves an external device as.
    fn usb(&self, port: &str, devnum: u32, classes: &[u8]) {
        let d = self.root.join("sys/devices/pci0/usb1").join(port);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("authorized"), "0\n").unwrap();
        fs::write(d.join("devnum"), format!("{devnum}\n")).unwrap();
        let bus = self.root.join("sys/bus/usb/devices");
        fs::create_dir_all(&bus).unwrap();
        let _ = fs::remove_file(bus.join(port));
        symlink(&d, bus.join(port)).unwrap();
        for (k, c) in classes.iter().enumerate() {
            self.interface(port, k, *c);
        }
    }

    /// Interface `k` of the device on `port`, of class `class`, not
    /// authorised: a root hub after `rcS` authorises none by itself.
    fn interface(&self, port: &str, k: usize, class: u8) {
        let d = self.root.join("sys/devices/pci0/usb1").join(port);
        let bus = self.root.join("sys/bus/usb/devices");
        let name = format!("{port}:1.{k}");
        let i = d.join(&name);
        fs::create_dir_all(&i).unwrap();
        fs::write(i.join("bInterfaceClass"), format!("{class:02x}\n")).unwrap();
        fs::write(i.join("authorized"), "0\n").unwrap();
        let _ = fs::remove_file(bus.join(&name));
        symlink(&i, bus.join(&name)).unwrap();
    }

    fn authorized(&self, port: &str, iface: &str) -> bool {
        let p = self.root.join("sys/devices/pci0/usb1").join(port);
        let p = if iface.is_empty() {
            p
        } else {
            p.join(format!("{port}:1.{iface}"))
        };
        fs::read_to_string(p.join("authorized")).unwrap().trim() == "1"
    }
}

/// Invariant: A stick that is also a keyboard is let act as a stick alone, a keyboard and a webcam's pictures are let through, and a microphone or a network adapter is not.
/// Regression: An interface is decided by its own kind alone, and a stick with a keyboard in it types into the app.
/// Owner: adapter
#[test]
fn a_stick_that_says_it_is_a_keyboard_types_nothing() {
    let m = Machine::new("usb");
    // A stick with a storage interface and a HID one; a keyboard; a
    // webcam with video and audio; a network adapter.
    m.usb("1-1", 2, &[0x08, 0x03]);
    m.usb("1-2", 3, &[0x03]);
    m.usb("1-3", 4, &[0x0e, 0x0e, 0x01]);
    m.usb("1-4", 5, &[0x02, 0x0a]);
    let mut owners = Owners::default();
    let mut g = m.grant(&mut owners);
    g.tick();
    // Every device is authorised; what it may do is its interfaces.
    for port in ["1-1", "1-2", "1-3", "1-4"] {
        assert!(m.authorized(port, ""), "{port}");
    }
    assert!(m.authorized("1-1", "0"), "the stick's storage");
    assert!(!m.authorized("1-1", "1"), "the stick's keyboard");
    assert!(m.authorized("1-2", "0"), "a keyboard");
    assert!(
        m.authorized("1-3", "0") && m.authorized("1-3", "1"),
        "a webcam"
    );
    assert!(!m.authorized("1-3", "2"), "a webcam's microphone");
    assert!(
        !m.authorized("1-4", "0") && !m.authorized("1-4", "1"),
        "a network adapter"
    );
}

/// Invariant: A webcam comes up as a camera: its driver is asked for once every interface that may be used is let through.
/// Regression: A driver is asked for as each interface is let through, finds the next one shut, and the webcam gives no camera (main c8f22ef94).
/// Owner: adapter
#[test]
fn a_webcam_comes_up_as_a_camera() {
    let m = Machine::new("webcam");
    // A webcam with its control and streaming interfaces and a
    // microphone, and one with two cameras on it (colour and infrared).
    m.usb("1-3", 4, &[0x0e, 0x0e, 0x01]);
    m.usb("1-5", 6, &[0x0e, 0x0e, 0x0e, 0x0e]);
    let mut owners = Owners::default();
    let mut g = m.grant(&mut owners);
    g.tick();
    g.tick();
    drop(g);
    assert_eq!(owners.cameras, ["1-3", "1-5"]);
}

/// Invariant: A webcam whose second interface appears a moment after the first still comes up as a camera.
/// Regression: A driver is asked for on the interfaces let through at this look alone, and the first one, let through before, is never asked again (main c8f22ef94).
/// Owner: adapter
#[test]
fn a_webcam_whose_interfaces_appear_a_tick_apart_comes_up_as_a_camera() {
    let m = Machine::new("webcam-late");
    m.usb("1-3", 4, &[0x0e]);
    let mut owners = Owners::default();
    let mut g = m.grant(&mut owners);
    g.tick();
    m.interface("1-3", 1, 0x0e);
    g.tick();
    g.tick();
    drop(g);
    assert_eq!(owners.cameras, ["1-3"]);
}

/// Invariant: A keyboard or a camera plugged in after the start becomes the app's to read, and no other node does.
/// Regression: The node keeps the owner the kernel gave it, and a keyboard plugged in later types nothing.
/// Owner: adapter
#[test]
fn a_keyboard_or_camera_plugged_in_later_can_be_read_by_the_app() {
    let m = Machine::new("nodes");
    fs::create_dir_all(m.root.join("dev/input")).unwrap();
    for n in [
        "dev/input/event5",
        "dev/input/mice",
        "dev/video0",
        "dev/video-not",
    ] {
        fs::write(m.root.join(n), b"").unwrap();
    }
    let mut owners = Owners::default();
    let mut g = m.grant(&mut owners);
    g.tick();
    drop(g);
    assert_eq!(owners.assigned.get("event5"), Some(&(200, 200)));
    assert_eq!(owners.assigned.get("video0"), Some(&(0, 200)));
    assert_eq!(owners.assigned.get("mice"), None);
    assert_eq!(owners.assigned.get("video-not"), None);
}

/// Invariant: A keyboard unplugged and another put in the same port between two looks is let through like the first.
/// Regression: A device is known by its port alone, so the second keyboard is taken for the first and never let through.
/// Owner: adapter
#[test]
fn a_keyboard_swapped_between_two_looks_is_let_through() {
    let m = Machine::new("usb-swapped");
    m.usb("1-2", 3, &[0x03]);
    let mut owners = Owners::default();
    let mut g = m.grant(&mut owners);
    g.tick();
    m.usb("1-2", 7, &[0x03]);
    assert!(!m.authorized("1-2", "0"), "the new one starts shut");
    g.tick();
    assert!(m.authorized("1-2", "0"));
}

const RELEASE: &str = "6.18.56-faraday-0.1.9+4d0680b1a2b3.test";

/// The finder's answer once the disks have settled.
fn settled(f: &mut Finder) -> Record {
    assert_eq!(f.look(std::time::Duration::ZERO), None);
    f.look(SETTLE).expect("decided once settled")
}

/// Invariant: Of the sticks in the computer, the one whose boot partition holds the running build is the one it started from.
/// Regression: The first stick with the layout is taken, and the boot partition of the stick in use is not kept back.
/// Owner: adapter
#[test]
fn the_pc_finds_the_one_stick_of_its_own_build() {
    let m = Machine::new("find-one");
    // The stick it started from, a stick of another build, and an
    // ordinary stick with the same layout.
    m.stick("1-1", "sda", "3", Some("6.18.56-faraday-0.1.8"));
    m.stick("1-2", "sdb", "5", Some(RELEASE));
    m.stick("1-3", "sdc", "6", None);
    let mut f = m.finder(RELEASE);
    assert_eq!(
        settled(&mut f),
        Record::Found {
            partition: "sdb2".into(),
            diskseq: Some("5".into())
        }
    );
}

/// Invariant: A stick whose disk has no number to know it by gives a record that matches no disk.
/// Regression: The record names the node alone, and any disk that takes that name later is taken for the stick (main c535fcc16).
/// Owner: adapter
#[test]
fn a_stick_whose_disk_sequence_cannot_be_read_gives_a_record_that_matches_no_disk() {
    let m = Machine::new("no-diskseq");
    m.stick("1-2", "sdb", "", Some(RELEASE));
    let mut f = m.finder(RELEASE);
    let record = Record::parse(&settled(&mut f).text());
    assert!(!record.is_boot_disk(["sdb2"], ""));
    assert!(!record.is_boot_disk(["sdb2"], "7"));
}

/// A 256 MB stick, in sectors; the last usable sector of its GPT is 34
/// before the end.
const STICK_SECTORS: u64 = 524_288;

/// Invariant: A stick made for its size, whose data partition runs to the last sector a partition may use, is found like one written from the image.
/// Regression: The disk's own size is not read, or read wrong, and a stick the Starter made is not known as Faraday's.
/// Owner: adapter
#[test]
fn a_stick_made_for_its_size_is_found() {
    let m = Machine::new("made-for-its-size");
    let to_the_end = STICK_SECTORS - 34 - 133_120 + 1;
    m.stick_laid(
        "1-1",
        "sda",
        "3",
        Some(RELEASE),
        STICK_SECTORS,
        &[(2048, 131_072), (133_120, to_the_end)],
    );
    assert!(matches!(
        settled(&mut m.finder(RELEASE)),
        Record::Found { partition, .. } if partition == "sda2"
    ));
}

/// Invariant: The running build is found in a boot partition wherever its name lies, across two pieces of the read too.
/// Regression: The end of each piece is dropped before the next is read, and a stick whose build's name lies there is never found.
/// Owner: adapter
#[test]
fn a_build_whose_name_lies_across_two_reads_is_found() {
    let m = Machine::new("across");
    m.stick("1-1", "sda", "3", None);
    let boot = m.root.join("dev/sda1");
    let plain = fs::read(&boot).unwrap();
    // The name's first byte alone, half of it, and all of it but for what
    // ends it, in the first piece.
    for before in [1, RELEASE.len() / 2, RELEASE.len()] {
        let mut b = plain.clone();
        write_release(&mut b, PIECE - 1 - before, RELEASE);
        fs::write(&boot, b).unwrap();
        assert!(
            matches!(settled(&mut m.finder(RELEASE)), Record::Found { .. }),
            "{before} bytes in the first piece"
        );
    }
}

/// Invariant: While a stick's boot partition cannot be read yet, no other is said to be the one the machine started from.
/// Regression: A read that fails counts as a stick of another build, and with two sticks of this build in, the first to be readable is taken.
/// Owner: adapter
#[test]
fn a_stick_that_cannot_be_read_yet_is_waited_for() {
    let m = Machine::new("unread");
    m.stick("1-1", "sda", "3", Some(RELEASE));
    m.stick("1-2", "sdb", "5", Some(RELEASE));
    let (node, away) = (m.root.join("dev/sdb1"), m.root.join("away"));
    fs::rename(&node, &away).unwrap();
    let mut f = m.finder(RELEASE);
    assert_eq!(f.look(std::time::Duration::ZERO), None);
    assert_eq!(f.look(SETTLE), None);
    fs::rename(&away, &node).unwrap();
    assert_eq!(f.look(SETTLE), Some(Record::Two));
}

/// Invariant: With no stick of its build in, the finder says so, but only after the whole wait: a stick may still come up.
/// Regression: A disk that holds the build but is no Faraday stick is taken for one, or "none" is said while a slow disk is on its way.
/// Owner: adapter
#[test]
fn no_stick_of_its_build_is_said_only_after_the_wait() {
    let m = Machine::new("find-none");
    m.stick(
        "1-1",
        "sda",
        "3",
        Some("6.18.56-faraday-0.1.9+4d0680b1a2b3.dev"),
    );
    // A disk of the build but another layout is not a Faraday stick.
    m.disk(
        "pci0/usb1/1-4/block",
        "sdd",
        &[("EFI system partition", {
            let mut b = sector("EFI");
            b.extend_from_slice(format!("\0{RELEASE}\0").as_bytes());
            b
        })],
    );
    let mut f = m.finder(RELEASE);
    assert_eq!(f.look(SETTLE), None);
    assert_eq!(f.look(GIVE_UP), Some(Record::NotFound));
}

/// Invariant: A second stick of the build put in while the first settles makes it two, and neither is taken.
/// Regression: The first stick found is taken at once, or the wait does not begin again when a disk is added.
/// Owner: adapter
#[test]
fn a_second_stick_put_in_while_settling_is_waited_for() {
    let m = Machine::new("find-late");
    m.stick("1-1", "sda", "3", Some(RELEASE));
    let mut f = m.finder(RELEASE);
    assert_eq!(f.look(std::time::Duration::ZERO), None);
    m.stick("1-2", "sdb", "5", Some(RELEASE));
    assert_eq!(f.look(SETTLE), None);
    assert_eq!(f.look(SETTLE * 2), Some(Record::Two));
}

/// Invariant: A partition named as a boot partition is root's, whichever stick it is on, and that stick's data partition is given out.
/// Regression: Only the stick the machine started from is looked at, and the disk process may write another stick's boot partition.
/// Owner: adapter
#[test]
fn a_boot_partition_is_kept_back_by_its_name() {
    let m = Machine::new("keep");
    // A stick this machine did not start from.
    m.stick("1-2", "sdb", "4", Some("6.18.56-faraday-0.1.8"));
    m.clean(true);
    let mut owners = Owners::default();
    m.grant(&mut owners).tick();
    assert_eq!(owners.given, ["sdb2"]);
    assert_eq!(owners.by_node.get("sdb1"), None);
}

/// Invariant: Until the medium the machine started from has been looked for, no partition is given to the disk process.
/// Regression: A record that says "still looking" is taken for "none found", and a boot partition with no boot name is given out.
/// Owner: adapter
#[test]
fn nothing_is_handed_out_before_the_medium_is_known() {
    let m = Machine::new("looking");
    // The stick it started from, whose first partition someone renamed:
    // only the record tells it.
    m.stick("1-1", "sda", "4", Some(RELEASE));
    fs::write(
        m.root
            .join("sys/devices/pci0/usb1/1-1/host0/block/sda/sda1/uevent"),
        "PARTNAME=\n",
    )
    .unwrap();
    m.clean(true);
    let mut owners = Owners::default();
    m.record("layout\n");
    m.grant(&mut owners).tick();
    assert!(owners.given.is_empty(), "{:?}", owners.given);
    m.record("/dev/sda2 4\n");
    m.grant(&mut owners).tick();
    assert_eq!(owners.given, ["sda2"]);
    assert_eq!(owners.by_node.get("sda1"), None);
}

/// A stick as [`Machine::stick`] makes one whose partition table leaves its
/// first entry empty: its two partitions are numbered 2 and 3.
fn stick_from_entry_two(m: &Machine, port: &str, disk: &str, seq: &str, release: &str) {
    m.stick(port, disk, seq, Some(release));
    let d = m
        .root
        .join(format!("sys/devices/pci0/usb1/{port}/host0/block"))
        .join(disk);
    for k in [2, 1] {
        let (old, new) = (format!("{disk}{k}"), format!("{disk}{}", k + 1));
        fs::rename(d.join(&old), d.join(&new)).unwrap();
        fs::write(d.join(&new).join("partition"), format!("{}\n", k + 1)).unwrap();
        fs::rename(m.root.join("dev").join(&old), m.root.join("dev").join(&new)).unwrap();
        let block = m.root.join("sys/class/block");
        let target = fs::read_link(block.join(&old)).unwrap();
        fs::remove_file(block.join(&old)).unwrap();
        symlink(target.with_file_name(&new), block.join(&new)).unwrap();
    }
}

/// Invariant: The first partition of the stick the machine started from is kept back whatever its number in the table.
/// Regression: The boot partition is looked for as number one, and on a table that starts at its second entry it is given out (main c83dbbd28).
/// Owner: adapter
#[test]
fn the_boot_partition_of_a_stick_numbered_from_two_is_kept_back() {
    let m = Machine::new("from-two");
    // A device laid out as a stick of this build, its boot partition with
    // no boot name, in the second and third entries of its table.
    stick_from_entry_two(&m, "1-1", "sdb", "5", RELEASE);
    fs::write(
        m.root
            .join("sys/devices/pci0/usb1/1-1/host0/block/sdb/sdb2/uevent"),
        "PARTNAME=\n",
    )
    .unwrap();
    let record = settled(&mut m.finder(RELEASE));
    assert_eq!(
        record,
        Record::Found {
            partition: "sdb3".into(),
            diskseq: Some("5".into())
        }
    );
    m.record(&record.text());
    m.clean(true);
    let mut owners = Owners::default();
    {
        let mut g = m.grant(&mut owners);
        g.tick();
        assert_eq!(g.decided["sdb2#5"].1, Decision::Boot);
        assert_eq!(g.decided["sdb3#5"].1, Decision::Handed);
    }
    let owner = owners.by_node.get("sdb2").copied();
    assert!(matches!(owner, None | Some("root")), "{owner:?}");
}

/// Invariant: The finder may read the first partition of a Faraday-shaped stick while it is not given out, and no other node.
/// Regression: Every partition is made the finder's to read, or one the disk process holds is taken from it (main c83dbbd28, 88421cf04).
/// Owner: adapter
#[test]
fn the_finder_may_read_a_sticks_boot_partition_and_no_other_node() {
    let m = Machine::new("finder-reach");
    // A Faraday stick; a disk laid out as one whose first partition has no
    // boot name; an ordinary stick.
    m.stick("1-1", "sda", "3", Some(RELEASE));
    m.stick("1-2", "sdb", "5", None);
    fs::write(
        m.root
            .join("sys/devices/pci0/usb1/1-2/host0/block/sdb/sdb1/uevent"),
        "PARTNAME=\n",
    )
    .unwrap();
    m.disk("pci0/usb1/1-3/block", "sdc", &[("", sector("PHOTOS"))]);
    m.clean(true);
    let finder = Some(&(0, FINDER_ID));
    let mut owners = Owners::default();
    // While the finder looks, the first partitions of both are its to read.
    m.record("layout\n");
    m.grant(&mut owners).tick();
    assert_eq!(owners.assigned.get("sda1"), finder);
    assert_eq!(owners.assigned.get("sdb1"), finder);
    for other in ["sda2", "sdb2", "sdc1"] {
        assert_ne!(owners.assigned.get(other), finder, "{other}");
    }
    // Found: the one partition handed out is the disk process's alone.
    m.record("/dev/sda2 3\n");
    m.grant(&mut owners).tick();
    assert_eq!(owners.assigned.get("sda1"), finder);
    assert_eq!(owners.assigned.get("sdb1"), Some(&(201, 201)));
    // Taken back when the marker goes, it is the finder's to read again.
    {
        let mut g = m.grant(&mut owners);
        g.tick();
        m.clean(false);
        g.tick();
    }
    assert_eq!(owners.assigned.get("sdb1"), finder);
}
