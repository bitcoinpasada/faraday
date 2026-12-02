//! What the grant helper hands out and keeps back, over a stand-in `/sys`
//! and `/dev`, with the changes of ownership recorded instead of made.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use faraday_boot::medium::Record;
use faraday_grant::{Decision, FINDER_ID, Finder, GIVE_UP, Grant, Owner, SETTLE, wait_diskseq};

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
}

impl Owner for &mut Owners {
    fn take(&mut self, node: &Path) -> std::io::Result<()> {
        self.by_node.insert(name(node), "grant");
        self.assigned.insert(name(node), (202, 202));
        Ok(())
    }
    fn give(&mut self, node: &Path) -> std::io::Result<()> {
        self.by_node.insert(name(node), "disk");
        self.assigned.insert(name(node), (201, 201));
        Ok(())
    }
    fn back(&mut self, node: &Path) -> std::io::Result<()> {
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
    /// interface, it claims the device's other video interfaces, and a
    /// claim on one not yet authorised fails and leaves no camera.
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
        let claimed = fs::read_dir(&devices)?
            .flatten()
            .map(|e| name(&e.path()))
            .filter(|n| n.starts_with(&format!("{device}:")) && video(n))
            .all(|n| read(&n, "authorized").trim() == "1");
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
        boot.resize(3 << 20, 0x80);
        if let Some(r) = release {
            let at = 1_500_000;
            let text = format!("\0{r} (user@host) #1 SMP\0");
            boot[at..at + text.len()].copy_from_slice(text.as_bytes());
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

impl Drop for Machine {
    /// The tree is a test's own; leaving it fills the temp directory.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Invariant: While the app is clean every USB or SD partition but a boot partition goes to the disk process.
/// Regression: A boot partition is handed out, or a data partition is held back while the app is clean.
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

/// Invariant: Nothing is handed out until the app is clean, and every handed partition is taken back when it is not.
/// Regression: A partition stays with the disk process after the app stops being clean.
/// Owner: adapter
#[test]
fn nothing_is_handed_out_until_clean_and_everything_comes_back_when_it_is_not() {
    let m = Machine::new("clean");
    m.disk("pci0/usb1/1-1/block", "sdb", &[("", sector("TESTSTICK"))]);
    let mut owners = Owners::default();
    {
        let mut g = m.grant(&mut owners);
        m.clean(false);
        g.tick();
        assert_eq!(g.decided["sdb1#4"].1, Decision::Waiting);
        m.clean(true);
        g.tick();
        assert_eq!(g.decided["sdb1#4"].1, Decision::Handed);
        // The app loads a key: the marker goes, and the stick with it.
        m.clean(false);
        g.tick();
        assert_eq!(g.decided["sdb1#4"].1, Decision::Waiting);
    }
    assert_eq!(owners.by_node.get("sdb1"), Some(&"root"));
    // A fresh, clean process: handed out again.
    let mut g = m.grant(&mut owners);
    m.clean(true);
    g.tick();
    assert_eq!(g.decided["sdb1#4"].1, Decision::Handed);
}

/// Invariant: A Faraday boot partition is never owned by any process but root.
/// Regression: A stick's boot partition is given to the disk process or the app.
/// Owner: adapter
#[test]
fn a_faraday_boot_partition_is_never_handed_to_any_process() {
    let m = Machine::new("boot");
    // The stick Faraday started from, another Faraday stick, and the Pi's
    // own card.
    let faraday = |bus: &str, disk: &str| {
        m.disk(
            bus,
            disk,
            &[
                ("FARADAYBOOT", sector("FARADAYBOOT")),
                ("FARADAYDATA", sector("FARADAYDATA")),
            ],
        )
    };
    faraday("pci0/usb1/1-1/block", "sda");
    faraday("pci0/usb1/1-2/block", "sdb");
    m.disk(
        "soc/mmc0/block",
        "mmcblk0",
        &[("", sector("FARADAYBOOT")), ("", sector("FARADAYDATA"))],
    );
    // A file an earlier Faraday published beside the clean marker while
    // it upgraded a stick changes nothing.
    fs::write(m.root.join("run/upgrade"), b"upgrade\n").unwrap();
    let state = |g: &Grant<&mut Owners>, id: &str| g.decided[id].1;
    let mut owners = Owners::default();
    {
        let mut g = m.grant(&mut owners);
        for clean in [false, true, false, true] {
            m.clean(clean);
            g.tick();
            for boot in ["sda1#4", "sdb1#4", "mmcblk0p1#4"] {
                assert_eq!(state(&g, boot), Decision::Boot, "{boot}, clean {clean}");
            }
            let data = if clean {
                Decision::Handed
            } else {
                Decision::Waiting
            };
            assert_eq!(state(&g, "sda2#4"), data);
            assert_eq!(state(&g, "sdb2#4"), data);
        }
    }
    // No boot partition's node was ever taken, given or changed.
    for node in ["sda1", "sdb1", "mmcblk0p1"] {
        assert_eq!(owners.by_node.get(node), None, "{node}");
    }
    assert_eq!(owners.by_node.get("sdb2"), Some(&"disk"));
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

/// Invariant: A stick that presents itself as a keyboard is not handed out as one.
/// Regression: A mass-storage stick with a keyboard interface is treated as an input device.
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

/// Invariant: A webcam's video node is handed to the camera's owner.
/// Regression: A webcam is left unreadable by the app.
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

/// Invariant: A webcam whose interfaces appear a tick apart still comes up as a camera.
/// Regression: The first interface seen decides and a late interface is lost.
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

/// Invariant: A keyboard or camera plugged in after start can be read by the app.
/// Regression: Devices that appear after the first scan are never granted.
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

const RELEASE: &str = "6.18.56-faraday-0.1.9+4d0680b1a2b3.test";

/// The finder's answer once the disks have settled.
fn settled(f: &mut Finder) -> Record {
    assert_eq!(f.look(std::time::Duration::ZERO), None);
    f.look(SETTLE).expect("decided once settled")
}

/// Invariant: The finder names the one stick that holds the running build.
/// Regression: The finder names no stick or the wrong one when exactly one matches.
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

/// Invariant: A stick whose disk sequence cannot be read gives a record that matches no disk.
/// Regression: An unreadable sequence number produces a record that matches a real disk.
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

/// Invariant: A stick laid out for its size is recognised and any other layout is not.
/// Regression: A stick with another layout is taken for the boot medium.
/// Owner: adapter
#[test]
fn a_stick_made_for_its_size_is_known_and_another_layout_is_not() {
    let last_usable = STICK_SECTORS - 34;
    let to_the_end = last_usable - 133_120 + 1;
    let known: [(&str, Vec<(u64, u64)>); 2] = [
        ("dd", vec![(2048, 131_072), (133_120, 262_144)]),
        ("to-the-end", vec![(2048, 131_072), (133_120, to_the_end)]),
    ];
    let refused: [(&str, Vec<(u64, u64)>); 5] = [
        ("small-data", vec![(2048, 131_072), (133_120, 262_143)]),
        ("data-elsewhere", vec![(2048, 131_072), (135_168, 262_144)]),
        (
            "past-the-end",
            vec![(2048, 131_072), (133_120, to_the_end + 1)],
        ),
        (
            "third-partition",
            vec![(2048, 131_072), (133_120, 262_144), (400_000, 2048)],
        ),
        ("other-boot", vec![(2048, 133_120), (135_168, 262_144)]),
    ];
    for (name, spans) in known {
        let m = Machine::new(&format!("layout-{name}"));
        m.stick_laid("1-1", "sda", "3", Some(RELEASE), STICK_SECTORS, &spans);
        assert_eq!(
            settled(&mut m.finder(RELEASE)),
            Record::Found {
                partition: "sda2".into(),
                diskseq: Some("3".into())
            },
            "{name}"
        );
    }
    for (name, spans) in refused {
        let m = Machine::new(&format!("layout-{name}"));
        m.stick_laid("1-1", "sda", "3", Some(RELEASE), STICK_SECTORS, &spans);
        let mut f = m.finder(RELEASE);
        assert_eq!(f.look(SETTLE), None, "{name}");
        assert_eq!(f.look(GIVE_UP), Some(Record::NotFound), "{name}");
    }
}

/// Invariant: When two sticks hold the running build neither is chosen and no medium is recorded.
/// Regression: One of two matching sticks is chosen as the boot medium.
/// Owner: adapter
#[test]
fn two_sticks_of_its_build_are_neither_and_none_is_said() {
    let m = Machine::new("find-two");
    m.stick("1-1", "sda", "3", Some(RELEASE));
    m.stick("1-2", "sdb", "5", Some(RELEASE));
    assert_eq!(settled(&mut m.finder(RELEASE)), Record::Two);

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

/// Invariant: A second stick put in while the finder settles is waited for before it decides.
/// Regression: The finder decides before a second matching stick appears.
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

/// Invariant: Every boot partition is kept back and nothing is handed out before the medium is known.
/// Regression: A partition is handed out while the boot medium is still unknown.
/// Owner: adapter
#[test]
fn every_boot_partition_is_kept_back_and_nothing_goes_before_the_medium_is_known() {
    let m = Machine::new("keep");
    // The stick it started from, whose first partition someone renamed;
    // another Faraday stick; an ordinary stick with an EFI system
    // partition; and a stick made before F174.
    m.stick("1-1", "sda", "4", Some(RELEASE));
    m.stick("1-2", "sdb", "4", Some("6.18.56-faraday-0.1.8"));
    m.disk(
        "pci0/usb1/1-3/block",
        "sdc",
        &[
            ("EFI system partition", sector("EFI")),
            ("Basic data partition", sector("PHOTOS")),
        ],
    );
    m.disk(
        "pci0/usb1/1-4/block",
        "sde",
        &[
            ("FARADAYBOOT", sector("FARADAYBOOT")),
            ("FARADAYDATA", sector("FARADAYDATA")),
        ],
    );
    fs::write(
        m.root
            .join("sys/devices/pci0/usb1/1-1/host0/block/sda/sda1/uevent"),
        "PARTNAME=\n",
    )
    .unwrap();
    m.clean(true);
    let mut owners = Owners::default();
    {
        // Not looked for yet: nothing at all is handed out.
        m.record("layout\n");
        let mut g = m.grant(&mut owners);
        g.tick();
        for (id, (_, d)) in &g.decided {
            assert_ne!(*d, Decision::Handed, "{id}");
        }
        m.record("/dev/sda2 4\n");
        g.tick();
        let state = |id: &str| g.decided[id].1;
        for boot in ["sda1#4", "sdb1#4", "sdc1#4", "sde1#4"] {
            assert_eq!(state(boot), Decision::Boot, "{boot}");
        }
        for data in ["sda2#4", "sdb2#4", "sdc2#4", "sde2#4"] {
            assert_eq!(state(data), Decision::Handed, "{data}");
        }
    }
    // None was ever the helper's or the disk process's: root's throughout.
    for node in ["sda1", "sdb1", "sdc1", "sde1"] {
        let owner = owners.by_node.get(node).copied();
        assert!(matches!(owner, None | Some("root")), "{node}: {owner:?}");
    }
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

/// Invariant: The boot partition of a stick whose partitions count from two is kept back.
/// Regression: A stick numbered from two has its boot partition handed out.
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

/// Invariant: The finder may read a stick's boot partition and no other node.
/// Regression: The finder is given a data partition or any other node.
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

/// The Pi's card's `diskseq` in a stand-in `/sys`, not there yet.
fn card_seq(m: &Machine) -> PathBuf {
    let dir = m.root.join("sys/class/block/mmcblk0");
    fs::create_dir_all(&dir).unwrap();
    dir.join("diskseq")
}

/// Invariant: The Pi's card coming up late is recorded with its disk number.
/// Regression: A late card is recorded without its number.
/// Owner: adapter
#[test]
fn the_pis_card_coming_up_late_is_recorded_with_its_number() {
    let m = Machine::new("card-late");
    let seq = card_seq(&m);
    let late = seq.clone();
    let card = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        fs::write(late, "9\n").unwrap();
    });
    let read = wait_diskseq(
        &seq,
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
    );
    card.join().unwrap();
    assert_eq!(
        Record::card("/dev/mmcblk0p2\n", &read).text(),
        "/dev/mmcblk0p2 9\n"
    );
}

/// Invariant: A Pi card that never has a disk number is recorded by its node alone.
/// Regression: A card without a number is left out of the record or waited on forever.
/// Owner: adapter
#[test]
fn the_pis_card_that_never_has_a_number_is_recorded_by_its_node_alone() {
    let m = Machine::new("card-never");
    let seq = card_seq(&m);
    let read = wait_diskseq(
        &seq,
        std::time::Duration::from_millis(200),
        std::time::Duration::from_millis(10),
    );
    assert_eq!(
        Record::card("/dev/mmcblk0p2\n", &read).text(),
        "/dev/mmcblk0p2\n"
    );
}
