//! Which disks the adapter lists, from udisks2's answers as recorded (`tests/udisks/`), and which
//! Faraday a stick holds, read from its boot partition alone.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use faraday_port::Text;
use faraday_port::event::SystemFact;
use faraday_port::system::{Bus, Disk, InUse};

use super::scratch::Scratch;
use crate::linux::udisks::Objects;
use crate::linux::{self, Open, Udisks, Versions};

fn recorded(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/udisks")
            .join(name),
    )
    .expect("a recorded answer")
}

fn objects(text: &str) -> Objects {
    Objects::parse(text).expect("a well-formed recording")
}

/// A udisks2 that answers from recordings, one after another, and remembers what it was asked
/// to mount, unmount and open.
#[derive(Default)]
struct Recorded {
    answers: Vec<Objects>,
    asked: usize,
    mounts: Vec<(String, PathBuf)>,
    calls: Vec<String>,
}

impl Udisks for Recorded {
    fn objects(&mut self) -> Result<Objects, String> {
        let i = self.asked.min(self.answers.len() - 1);
        self.asked += 1;
        Ok(self.answers[i].clone())
    }

    fn wait(&mut self, _timeout: Duration) -> Result<bool, String> {
        std::thread::sleep(Duration::from_millis(5));
        Ok(true)
    }

    fn mount_ro(&mut self, object: &str) -> Result<PathBuf, String> {
        self.calls.push(format!("mount {object}"));
        self.mounts
            .iter()
            .find(|(o, _)| o == object)
            .map(|(_, p)| p.clone())
            .ok_or_else(|| String::from("no such filesystem"))
    }

    fn unmount(&mut self, object: &str) -> Result<(), String> {
        self.calls.push(format!("unmount {object}"));
        Ok(())
    }

    fn open(&mut self, object: &str, _how: Open) -> Result<File, String> {
        self.calls.push(format!("open {object}"));
        Err(String::from("not here"))
    }

    fn rescan(&mut self, object: &str) -> Result<(), String> {
        self.calls.push(format!("rescan {object}"));
        Ok(())
    }
}

fn listed(text: &str) -> Vec<Disk> {
    let mut bus = Recorded::default();
    linux::list(&mut bus, &objects(text), &mut Versions::default())
}

fn find<'a>(disks: &'a [Disk], device: &str) -> &'a Disk {
    disks
        .iter()
        .find(|d| d.device == device)
        .unwrap_or_else(|| panic!("{device} is listed"))
}

fn devices(disks: &[Disk]) -> Vec<&str> {
    disks.iter().map(|d| d.device.as_str()).collect()
}

/// Invariant: A USB stick is listed with what the person reads on Confirm (maker, model, serial, size, bus, volumes), and each disk the computer uses says why, so the writer is never offered one.
/// Regression: a disk the computer mounts at / or /home, or uses as swap, was listed as free to overwrite; the SD reader and the NVMe disk of a computer were listed as USB sticks.
/// Owner: adapter
#[test]
fn a_usb_stick_is_listed_and_the_disks_the_computer_uses_say_why() {
    let disks = listed(&recorded("attached.txt"));
    assert_eq!(find(&disks, "/dev/sdb").in_use, None);
    assert_eq!(find(&disks, "/dev/sde").in_use, Some(InUse::Swap));
    assert_eq!(
        find(&disks, "/dev/sdc").in_use,
        Some(InUse::Mounted(Text::of("/")))
    );
    assert_eq!(
        find(&disks, "/dev/sdd").in_use,
        Some(InUse::Mounted(Text::of("/home")))
    );
    let stick = find(&disks, "/dev/sdb");
    assert_eq!(
        (stick.vendor.as_str(), stick.model.as_str()),
        ("Acme", "Stick")
    );
    assert_eq!(stick.serial, "AAA111");
    assert_eq!(stick.size, 16_008_609_792);
    assert_eq!(stick.bus, Bus::Usb);
    assert_eq!(stick.volumes.len(), 1);
    assert_eq!(
        stick.volumes[0].label.as_ref().map(Text::as_str),
        Some("HOLIDAY")
    );
    assert!(stick.volumes[0].files);
    assert!(stick.faraday.is_none());
}

/// Invariant: The computer's own SD reader is listed as an SD reader, and its NVMe disk is not one, so a Pi card can be written from a computer with a reader.
/// Regression: the SD reader was listed as a USB disk, so a Pi card was refused.
/// Owner: adapter
#[test]
fn the_computers_own_sd_reader_is_listed_as_one() {
    let disks = listed(&recorded("attached.txt"));
    assert_eq!(find(&disks, "/dev/mmcblk0").bus, Bus::SdReader);
    assert_ne!(find(&disks, "/dev/nvme0n1").bus, Bus::SdReader);
    assert_ne!(find(&disks, "/dev/nvme0n1").bus, Bus::Usb);
}

/// A Faraday stick's recording, with its partitions mounted where given.
fn faraday_stick(boot: Option<&Path>, data: Option<&Path>) -> String {
    let at = |p: Option<&Path>| p.map(|p| p.display().to_string()).unwrap_or_default();
    recorded("faraday-stick.txt")
        .replace("BOOT_MOUNT", &at(boot))
        .replace("DATA_MOUNT", &at(data))
}

/// Invariant: A Faraday stick is known by its partition layout alone, whatever its names and labels, and another layout is not.
/// Regression: a stick made before Faraday's names changed was listed as a stranger's disk; a disk with the same kinds of partition at other places was listed as a Faraday stick.
/// Owner: adapter
#[test]
fn a_faraday_stick_is_known_by_its_layout_whatever_its_names_and_another_layout_is_not() {
    let known = |text: &str| listed(text)[0].faraday.is_some();
    let stick = faraday_stick(None, None);
    assert!(known(&stick));
    // A stick made before, with Faraday's old names and labels, is the same layout
    // (docs/STICK-IDENTITY.md §5.4).
    let old = stick
        .replace("Name s EFI system partition", "Name s FARADAYBOOT")
        .replace("IdLabel s EFI", "IdLabel s FARADAYBOOT")
        .replace("Name s Basic data partition", "Name s FARADAYDATA");
    assert!(known(&old));
    // Another stick with the same two kinds of partition at other places, other kinds at the
    // same places, or the same in an MBR.
    for other in [
        stick.replace("Offset t 68157440", "Offset t 69206016"),
        stick.replace("Size t 67108864", "Size t 50331648"),
        stick.replace(
            "Type s ebd0a0a2-b9e5-4433-87c0-68b6b72699c7",
            "Type s 0fc63daf-8483-4772-8e79-3d69d8477de4",
        ),
        stick.replace("Type s gpt", "Type s dos"),
    ] {
        assert!(!known(&other), "{other}");
    }
}

/// A folder standing for a mounted partition, holding the PC stick's kernel with `release` in it.
fn partition(name: &str, release: &str) -> Scratch {
    let dir = Scratch::new(&format!("disks-{name}"));
    let boot = dir.join("EFI/BOOT");
    std::fs::create_dir_all(&boot).expect("a folder");
    let mut kernel = vec![0x4d_u8; 3 << 20];
    let at = (2 << 20) - 10;
    kernel[at] = 0;
    kernel[at + 1..at + 1 + release.len()].copy_from_slice(release.as_bytes());
    kernel[at + 1 + release.len()] = 0;
    std::fs::write(boot.join("BOOTX64.EFI"), kernel).expect("written");
    dir
}

const BOOT_RELEASE: &str = "6.6.84-faraday-0.2.0+4d0680b1a2b3.test";
const DATA_RELEASE: &str = "6.6.84-faraday-9.9.9+000000000000.test";
const BOOT_OBJECT: &str = "/org/freedesktop/UDisks2/block_devices/sdg1";
const DATA_OBJECT: &str = "/org/freedesktop/UDisks2/block_devices/sdg2";

/// Invariant: A Faraday stick's version is read from its boot partition where the desktop mounted it, and the data partition is never read.
/// Regression: the stick's version was read from its data partition, or the boot partition was unmounted and mounted again though the desktop held it.
/// Owner: adapter
#[test]
fn a_faraday_sticks_version_is_read_where_the_desktop_mounted_its_boot_partition() {
    let boot = partition("mounted-boot", BOOT_RELEASE);
    // The data partition holds a kernel too: were it read, its version would show.
    let data = partition("mounted-data", DATA_RELEASE);
    let mut bus = Recorded::default();
    let disks = linux::list(
        &mut bus,
        &objects(&faraday_stick(Some(&boot), Some(&data))),
        &mut Versions::default(),
    );
    let stick = &disks[0];
    assert_eq!(
        stick
            .faraday
            .as_ref()
            .and_then(|f| f.release.as_ref())
            .map(Text::as_str),
        Some(BOOT_RELEASE)
    );
    // Nothing mounted or unmounted; the boot partition alone is opened, to read its sum.
    assert_eq!(bus.calls, [format!("open {BOOT_OBJECT}")]);
}

/// Invariant: An unmounted stick has its boot partition alone mounted read-only for the moment its version takes, and is read once while it stays attached.
/// Regression: the data partition was mounted too, or the stick was mounted again at every listing.
/// Owner: adapter
#[test]
fn an_unmounted_stick_has_its_boot_partition_alone_mounted_read_only_for_the_moment_it_takes() {
    let boot = partition("unmounted-boot", BOOT_RELEASE);
    let data = partition("unmounted-data", DATA_RELEASE);
    let mut bus = Recorded {
        mounts: vec![
            (BOOT_OBJECT.to_string(), boot.to_path_buf()),
            (DATA_OBJECT.to_string(), data.to_path_buf()),
        ],
        ..Recorded::default()
    };
    let mut versions = Versions::default();
    let recording = objects(&faraday_stick(None, None));
    let disks = linux::list(&mut bus, &recording, &mut versions);
    assert_eq!(
        disks[0]
            .faraday
            .as_ref()
            .and_then(|f| f.release.as_ref())
            .map(Text::as_str),
        Some(BOOT_RELEASE)
    );
    assert_eq!(
        bus.calls,
        [
            format!("mount {BOOT_OBJECT}"),
            format!("unmount {BOOT_OBJECT}"),
            format!("open {BOOT_OBJECT}"),
        ]
    );
    // Read once while the stick stays attached.
    linux::list(&mut bus, &recording, &mut versions);
    assert_eq!(bus.calls.len(), 3);
    assert!(!bus.calls.iter().any(|c| c.contains(DATA_OBJECT)));
}

/// Invariant: A stick plugged in and pulled out changes the list the Starter is told, and each change is told once.
/// Regression: the list was told only at start, so a stick plugged in later was never offered.
/// Owner: adapter
#[test]
fn a_stick_plugged_in_and_pulled_out_changes_the_list() {
    let without = recorded("attached.txt");
    let with = format!("{without}\n{}", faraday_stick(None, None));
    let bus = Recorded {
        answers: vec![objects(&without), objects(&with), objects(&without)],
        ..Recorded::default()
    };
    let (tx, rx) = channel();
    let (forget, forgotten) = channel::<Text>();
    let follower = std::thread::spawn(move || {
        linux::follow(bus, &mut |fact| tx.send(fact).is_ok(), &forgotten);
    });
    let mut seen = Vec::new();
    for _ in 0..3 {
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(SystemFact::Disks(d)) => seen.push(
                d.iter()
                    .map(|d| d.device.to_string())
                    .collect::<Vec<String>>(),
            ),
            other => panic!("expected the disks, got {other:?}"),
        }
    }
    drop(forget);
    drop(rx);
    follower.join().expect("the follower ends");
    let has = |list: &Vec<String>| list.contains(&"/dev/sdg".to_string());
    assert!(!has(&seen[0]));
    assert!(has(&seen[1]));
    assert!(!has(&seen[2]));
}

/// Invariant: A computer without udisks2 is told it cannot write from here, so Make a stick says so.
/// Regression: the follower ended without a word, and Make a stick waited for disks that never came.
/// Owner: adapter
#[test]
fn a_computer_without_udisks2_is_told_it_cannot_write_from_here() {
    struct Absent;
    impl Udisks for Absent {
        fn objects(&mut self) -> Result<Objects, String> {
            Err(String::from("org.freedesktop.DBus.Error.ServiceUnknown"))
        }
        fn wait(&mut self, _: Duration) -> Result<bool, String> {
            Ok(false)
        }
        fn mount_ro(&mut self, _: &str) -> Result<PathBuf, String> {
            unreachable!()
        }
        fn unmount(&mut self, _: &str) -> Result<(), String> {
            unreachable!()
        }
        fn open(&mut self, _: &str, _: Open) -> Result<File, String> {
            unreachable!()
        }
        fn rescan(&mut self, _: &str) -> Result<(), String> {
            unreachable!()
        }
    }
    let (tx, rx) = channel();
    let (_forget, forgotten) = channel::<Text>();
    linux::follow(Absent, &mut |fact| tx.send(fact).is_ok(), &forgotten);
    assert!(matches!(rx.try_recv().ok(), Some(SystemFact::NoWriter)));
}

/// Invariant: A disk the computer uses through fstab, LVM or RAID, or cannot be checked, says so, and one the desktop only automounted says nothing.
/// Regression: a disk mounted at /mnt/backup, a logical volume's physical disk and a RAID member were listed as free.
/// Owner: adapter
#[test]
fn a_disk_the_computer_uses_through_fstab_lvm_or_raid_or_cannot_be_checked_says_so() {
    let disks = listed(&recorded("in-use.txt"));
    // Mounted at /mnt/backup: the computer's own place, not the desktop's.
    assert_eq!(
        find(&disks, "/dev/sdh").in_use,
        Some(InUse::Mounted(Text::of("/mnt/backup")))
    );
    // A logical volume on a partition's physical volume.
    assert_eq!(find(&disks, "/dev/sdi").in_use, Some(InUse::Held));
    // A RAID member, with its array on the whole disk.
    assert_eq!(find(&disks, "/dev/sdj").in_use, Some(InUse::Held));
    // Nothing says what is built on it.
    assert_eq!(find(&disks, "/dev/sdk").in_use, Some(InUse::Unchecked));
    // Automounted by the desktop, nothing built on it.
    assert_eq!(find(&disks, "/dev/sdl").in_use, None);
}

/// Invariant: An opened encrypted volume holds its disk whether or not it is mounted.
/// Regression: an opened vault mounted nowhere was listed as free.
/// Owner: adapter
#[test]
fn an_opened_encrypted_volume_holds_its_disk_whether_or_not_it_is_mounted() {
    let text = recorded("attached.txt");
    // The cleartext mounted nowhere: still held by the opened volume.
    let unmounted = text.replace("    MountPoints aay /home\n", "    MountPoints aay\n");
    let all = listed(&unmounted);
    assert_eq!(find(&all, "/dev/sdd").in_use, Some(InUse::Held));
}

/// Invariant: Holders are read from the kernel and a block it does not list is not checked, and the logical sector size is the kernel's.
/// Regression: a block the kernel did not list was taken as free; a sector size that was not a number was taken as a size.
/// Owner: adapter
#[test]
fn holders_are_read_from_the_kernel_and_a_block_it_does_not_list_is_not_checked() {
    use crate::linux::bus::record_holders;
    let sys = Scratch::new("disks-sys-block");
    // sdh and sdh1 are in sysfs, sdh1 held by dm-0; the rest are not.
    for dir in ["sdh/holders", "sdh1/holders/dm-0", "sdh/queue", "sdi/queue"] {
        std::fs::create_dir_all(sys.join(dir)).expect("a folder");
    }
    std::fs::write(sys.join("sdh/queue/logical_block_size"), "4096\n").expect("a file");
    std::fs::write(sys.join("sdi/queue/logical_block_size"), "unknown\n").expect("a file");
    let mut recording = objects(&recorded("in-use.txt"));
    // What the recording stated is replaced by what the kernel says.
    for ifaces in recording.0.values_mut() {
        ifaces.remove("Holders");
    }
    record_holders(&mut recording, &sys);
    let block = |dev: &str| format!("/org/freedesktop/UDisks2/block_devices/{dev}");
    assert_eq!(
        recording.in_use(&block("sdh")),
        Some(InUse::Mounted(Text::of("/mnt/backup")))
    );
    assert_eq!(recording.in_use(&block("sdi")), Some(InUse::Unchecked));
    // The logical sector size is the kernel's; a value that is not a number, or none, is not a
    // size.
    assert_eq!(recording.logical_sector(&block("sdh")), Some(4096));
    assert_eq!(recording.logical_sector(&block("sdi")), None);
    assert_eq!(recording.logical_sector(&block("sdk")), None);
    // Without the mount, sdh1's dm-0 holds the disk.
    recording
        .0
        .get_mut(&block("sdh1"))
        .expect("there")
        .remove("Filesystem");
    assert_eq!(recording.in_use(&block("sdh")), Some(InUse::Held));
}

/// Invariant: A USB hard drive is listed as fixed and a locked volume as encrypted, with no files to show, so Make a stick can warn before it overwrites them.
/// Regression: a USB hard drive was listed as a stick; a locked volume was listed as holding files.
/// Owner: adapter
#[test]
fn a_usb_hard_drive_is_listed_as_fixed_and_a_locked_volume_as_encrypted() {
    let disks = listed(&recorded("hard-drive-and-emmc.txt"));
    let drive = find(&disks, "/dev/sdg");
    assert_eq!(drive.bus, Bus::Usb);
    assert!(drive.fixed);
    assert_eq!(drive.volumes[0].fs, "ext4");
    let vault = find(&disks, "/dev/sdh");
    assert!(!vault.fixed);
    assert!(vault.volumes[0].encrypted);
    assert!(!vault.volumes[0].files);
}

/// Invariant: A built-in eMMC disk is not listed as an SD reader, and an SD card is.
/// Regression: the computer's built-in eMMC disk was offered as a Pi card.
/// Owner: adapter
#[test]
fn a_built_in_emmc_disk_is_not_an_sd_reader_but_an_sd_card_is() {
    let disks = listed(&recorded("hard-drive-and-emmc.txt"));
    assert_ne!(find(&disks, "/dev/mmcblk1").bus, Bus::SdReader);
    assert_eq!(find(&disks, "/dev/mmcblk0").bus, Bus::SdReader);
    assert!(devices(&disks).contains(&"/dev/mmcblk0"));
}
