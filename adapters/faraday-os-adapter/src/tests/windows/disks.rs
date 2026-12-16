//! The disks a person is offered and refused, from Windows' answers as recorded
//! (`tests/windows/`), and which Faraday a stick holds.

use std::fs;
use std::path::Path;

use faraday_port::system::{Bus, FaradayStick, InUse};

use crate::stick;
use crate::tests::scratch::Scratch;
use crate::windows::disks::{Found, Snapshot, stick_read};

fn laptop() -> Snapshot {
    let text =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/windows/laptop.txt"))
            .expect("a recorded answer");
    Snapshot::parse(&text).expect("a well-formed recording")
}

fn found(s: &Snapshot) -> Vec<Found> {
    s.disks()
}

fn disk<'a>(list: &'a [Found], device: &str) -> &'a Found {
    list.iter()
        .find(|f| f.disk.device == device)
        .unwrap_or_else(|| panic!("{device} listed"))
}

/// Invariant: A USB stick is listed with the maker, model, serial, size and label the person reads on Confirm, and the disk Windows runs from is listed as in use.
/// Regression: Windows' own disk was listed as free to overwrite, or an empty card reader as a disk.
/// Owner: adapter
#[test]
fn usb_sticks_are_offered_and_the_computers_own_disks_are_not() {
    let s = laptop();
    let list = found(&s);
    for device in ["Disk 1", "Disk 2", "Disk 4"] {
        let d = &disk(&list, device).disk;
        assert_eq!((d.bus, &d.in_use), (Bus::Usb, &None), "{device}");
    }
    // The NVMe disk Windows runs from, and a second SATA disk: never
    // offered, and the first is the system's.
    assert_eq!(disk(&list, "Disk 0").disk.bus, Bus::Other);
    assert_eq!(disk(&list, "Disk 0").disk.in_use, Some(InUse::System));
    assert_eq!(disk(&list, "Disk 6").disk.bus, Bus::Other);
    assert_eq!(disk(&list, "Disk 6").disk.in_use, None);
    // The card reader with no card in it is not listed.
    assert!(list.iter().all(|f| f.disk.device != "Disk 5"));
    let stick = &disk(&list, "Disk 1").disk;
    assert_eq!(stick.id, r"\\.\PhysicalDrive1");
    assert_eq!(
        (
            stick.vendor.as_str(),
            stick.model.as_str(),
            stick.serial.as_str()
        ),
        ("Acme", "Stick", "AAA111")
    );
    assert_eq!(stick.size, 16_008_609_792);
    assert_eq!(stick.volumes.len(), 1);
    assert_eq!(stick.volumes[0].label.as_deref(), Some("HOLIDAY"));
    assert!(stick.volumes[0].files);
    assert!(stick.faraday.is_none());
}

/// Invariant: A USB hard drive is told apart from a USB stick, so it takes the stronger confirmation.
/// Regression: a USB hard drive was listed as a stick and written after one tap.
/// Owner: adapter
#[test]
fn a_usb_hard_drive_is_listed_as_fixed_and_asks_for_the_stronger_confirmation() {
    let text =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/windows/usb-hdd.txt"))
            .expect("a recorded answer");
    let s = Snapshot::parse(&text).expect("a well-formed recording");
    let list = found(&s);
    let drive = &disk(&list, "Disk 2").disk;
    assert_eq!(drive.bus, Bus::Usb);
    assert!(drive.fixed);
    // The same recording's USB stick is not fixed.
    let stick = &disk(&list, "Disk 1").disk;
    assert_eq!(stick.bus, Bus::Usb);
    assert!(!stick.fixed);
    // Neither is in use.
    assert_eq!((&drive.in_use, &stick.in_use), (&None, &None));
}

/// Disk 1's one volume as Windows answers for a BitLocker volume: locked
/// (no file system named) or unlocked (its file system mounted).
fn disk_one_with(filesystem: &str) -> Snapshot {
    let mut s = laptop();
    let v = s
        .volumes
        .iter_mut()
        .find(|v| v.paths.iter().any(|p| p == r"E:\"))
        .expect("E:");
    v.filesystem = filesystem.to_string();
    s
}

/// Invariant: A locked BitLocker volume is listed as encrypted, so the person is asked to hold before it is overwritten.
/// Regression: a locked BitLocker To Go volume made from a FAT stick read as holding no files, and no hold was taken (main bfd2f2d5f).
/// Owner: adapter
#[test]
fn a_locked_bitlocker_volume_reads_as_encrypted_and_asks_for_the_hold() {
    let s = disk_one_with("");
    let list = found(&s);
    let stick = &disk(&list, "Disk 1").disk;
    assert!(stick.volumes[0].encrypted);
    assert!(!stick.volumes[0].files);
}

/// Invariant: A partition Windows has no volume for (a Linux file system, LUKS) is listed as encrypted, so the person is asked to hold before it is overwritten.
/// Regression: such a partition read as no files, so a tap wrote over the disk (main c87c26777).
/// Owner: adapter
#[test]
fn a_partition_with_no_volume_reads_as_encrypted_and_asks_for_the_hold() {
    // Disk 1's partition moved off the volume's extent: Windows lists no
    // volume for it, as for a Linux file system or LUKS.
    let mut s = laptop();
    let d = s.disks.iter_mut().find(|d| d.number == 1).expect("disk 1");
    d.layout[48 + 8 + 2] ^= 0x01;
    let list = found(&s);
    let stick = &disk(&list, "Disk 1").disk;
    assert!(stick.volumes[0].encrypted);
    assert!(!stick.volumes[0].files);
}

/// Invariant: An unlocked volume with files is listed with its files and not as encrypted.
/// Regression: every BitLocker volume, open or locked, was listed as encrypted.
/// Owner: adapter
#[test]
fn an_unlocked_bitlocker_volume_with_files_reads_as_before() {
    let s = disk_one_with("NTFS");
    let list = found(&s);
    let stick = &disk(&list, "Disk 1").disk;
    assert!(!stick.volumes[0].encrypted);
    assert!(stick.volumes[0].files);
}

/// Invariant: A card in the computer's own reader is listed as an SD reader's, so it is offered for a Pi card and not for a stick.
/// Regression: the card was listed as a USB stick, or not at all.
/// Owner: adapter
#[test]
fn an_sd_card_in_the_computers_reader_is_offered_for_a_pi_card_only() {
    let s = laptop();
    let list = found(&s);
    let card = &disk(&list, "Disk 3").disk;
    assert_eq!(card.bus, Bus::SdReader);
    assert_eq!(card.in_use, None);
}

/// Invariant: A disk Windows runs from or keeps a page file on is in use, a USB one too.
/// Regression: a USB disk Windows was started from was listed as free to overwrite.
/// Owner: adapter
#[test]
fn a_disk_holding_windows_or_a_page_file_is_refused_as_the_systems() {
    // Windows started from the USB stick (Windows To Go), and a page
    // file on the small stick.
    let mut s = laptop();
    s.windows = String::from(r"e:\WINDOWS");
    s.page_files = vec![String::from(r"\??\H:\pagefile.sys")];
    let list = found(&s);
    assert_eq!(disk(&list, "Disk 1").disk.in_use, Some(InUse::System));
    assert_eq!(disk(&list, "Disk 4").disk.in_use, Some(InUse::System));
    assert_eq!(disk(&list, "Disk 2").disk.in_use, None);
    // The system partition on its own marks its disk too.
    assert_eq!(disk(&list, "Disk 0").disk.in_use, Some(InUse::System));
}

/// Invariant: When the disk Windows runs from cannot be told, every disk is in use.
/// Regression: Windows' own disk was listed as free because its volume was not found.
/// Owner: adapter
#[test]
fn every_disk_is_refused_when_the_windows_folder_cannot_be_placed() {
    let mut s = laptop();
    s.windows = String::from(r"X:\Windows");
    let list = found(&s);
    assert!(!list.is_empty());
    for f in list {
        assert_eq!(f.disk.in_use, Some(InUse::System), "{:?}", f.disk.device);
    }
}

/// Invariant: When Windows does not say where its own volume, its boot volume or a page file's lies, no disk is free to write, in the list or to the elevated copy.
/// Regression: the one answer that failed was read as "on no disk", so the USB disk Windows runs from was listed as free and the elevated copy found it free too.
/// Owner: adapter
#[test]
fn no_disk_is_free_when_windows_does_not_say_where_a_volume_it_runs_from_lies() {
    // Windows To Go: Windows on E: (disk 1), its boot volume and its page file each on a disk of
    // their own.
    let mut to_go = laptop();
    to_go.windows = String::from(r"E:\Windows");
    to_go.page_files = vec![String::from(r"\??\H:\pagefile.sys")];
    assert_eq!(
        disk(&found(&to_go), "Disk 2").disk.in_use,
        None,
        "free while every volume answers"
    );
    let used_by_windows = |s: &Snapshot, unread: &str| {
        for f in found(s) {
            assert_eq!(
                f.disk.in_use,
                Some(InUse::System),
                "{unread}: {} as listed",
                f.disk.device.as_str()
            );
            let n = crate::windows::disks::disk_number(&f.disk.id).expect("a disk's id");
            let (seen, _) = s.identity(n).expect("the elevated copy finds it");
            assert_eq!(
                seen.in_use,
                Some(InUse::System),
                "{unread}: {} to the elevated copy",
                seen.device.as_str()
            );
        }
    };
    for unread in [
        r"\Device\HarddiskVolume10",
        r"\Device\HarddiskVolume1",
        r"\Device\HarddiskVolume40",
    ] {
        // The query failed, or answered that the volume is on no disk.
        for answer in [vec![], vec![0; 8]] {
            let mut s = to_go.clone();
            let v = s.volumes.iter_mut().find(|v| v.device == unread);
            v.expect("the volume").extents = answer;
            used_by_windows(&s, unread);
        }
    }
    // A page file on a drive no volume answers for.
    let mut s = to_go;
    s.page_files = vec![String::from(r"\??\X:\pagefile.sys")];
    used_by_windows(&s, "X:");
}

/// Invariant: A Faraday stick is known by its partitions' places and types, and its version is read from its boot volume.
/// Regression: a disk with another layout was listed as a Faraday stick; the data partition was read for the version.
/// Owner: adapter
#[test]
fn a_faraday_stick_is_known_by_its_layout_and_read_from_its_boot_volume_alone() {
    let list = found(&laptop());
    let stick = disk(&list, "Disk 2");
    assert!(stick.disk.faraday.is_some());
    assert_eq!(
        stick.boot.as_deref(),
        Some(r"\\?\Volume{00000000-0000-0000-0000-000000000020}\")
    );
    let labels: Vec<_> = stick
        .disk
        .volumes
        .iter()
        .map(|v| v.label.as_deref())
        .collect();
    assert_eq!(labels, [Some("EFI"), None]);
    // An ordinary MBR stick is not one.
    assert!(disk(&list, "Disk 1").disk.faraday.is_none());
    // Nor the same two partitions with the data partition elsewhere, or
    // of another type (docs/STICK-IDENTITY.md §5.1): each partition is
    // 144 bytes after the layout's 48, its offset at 8, its type at 32.
    for (at, byte) in [(48 + 144 + 8 + 2, 0x11), (48 + 144 + 32, 0xAF)] {
        let mut s = laptop();
        let d = s.disks.iter_mut().find(|d| d.number == 2).expect("disk 2");
        d.layout[at] = byte;
        assert!(disk(&found(&s), "Disk 2").disk.faraday.is_none());
    }
    // Its version, read as from the boot volume's root.
    let root = Scratch::new("starter-windows-boot");
    fs::create_dir_all(root.join("EFI/BOOT")).expect("folder");
    let mut kernel = vec![0u8; 4096];
    // A test build's, as the 0.1.1 image's kernel holds it.
    kernel.extend(b"\x006.6.84-faraday-0.1.1+a18020f88663.test (buildroot@buildroot) #1 SMP PREEMPT_DYNAMIC Thu Apr 17 13:23:26 UTC 2025\x00");
    fs::write(root.join("EFI/BOOT/BOOTX64.EFI"), &kernel).expect("file");
    assert_eq!(
        stick::release_at(&root).as_deref(),
        Some("6.6.84-faraday-0.1.1+a18020f88663.test")
    );
    assert_eq!(
        faraday_paper::build::version(stick::release_at(&root).as_deref()),
        "0.1.1 test release (a18020f88663)"
    );
}

/// Invariant: A Pi card's version is its build file's, and a card without one has none.
/// Regression: a compressed kernel was searched for a version and one was made up.
/// Owner: adapter
#[test]
fn a_pi_cards_build_file_is_its_version_and_a_card_without_one_has_none() {
    let root = Scratch::new("starter-pi-boot");
    fs::create_dir_all(&root).expect("folder");
    // A compressed kernel carries no release string.
    fs::write(root.join("zImage"), vec![0x8bu8; 4096]).expect("file");
    assert_eq!(stick::release_at(&root), None);
    fs::write(root.join("faraday-build.txt"), "6.6.84-faraday-0.2.0\n").expect("file");
    assert_eq!(
        stick::release_at(&root).as_deref(),
        Some("6.6.84-faraday-0.2.0")
    );
}

/// Invariant: A stick whose boot volume Windows does not let the Starter open is told as not read.
/// Regression: it was told as made before Faraday put a version on the stick, which switched off Keep data's rules (main dba7f1240).
/// Owner: adapter
#[test]
fn a_stick_windows_did_not_let_the_starter_read_is_not_read_not_an_old_one() {
    // As listed, before its boot volume is tried.
    let s = laptop();
    let list = found(&s);
    let f = disk(&list, "Disk 2").disk.faraday.clone();
    assert_eq!(
        f,
        Some(FaradayStick {
            release: None,
            read: false,
            boot_sha256: None,
        })
    );
    // Windows refused the boot volume to a process that is not elevated.
    assert!(!stick_read(None).read);
    let read = stick_read(Some("6.6.84-faraday-0.2.0".into()));
    assert!(read.read);
    assert_eq!(read.release.as_deref(), Some("6.6.84-faraday-0.2.0"));
}

/// Invariant: The disk the elevated copy finds by number is compared by the serial, size and use the person was shown.
/// Regression: a disk swapped for another under the same number was written.
/// Owner: adapter
#[test]
fn the_writer_checks_the_same_disk_it_was_shown() {
    let s = laptop();
    let (id, bus) = s.identity(1).expect("disk 1");
    assert_eq!(id.device, "Disk 1");
    assert_eq!(id.serial, "AAA111");
    assert_eq!(id.size, 16_008_609_792);
    assert_eq!(id.in_use, None);
    assert_eq!(bus, Bus::Usb);
    assert!(s.identity(5).is_none());
    assert_eq!(s.identity(0).expect("disk 0").0.in_use, Some(InUse::System));
}

/// Invariant: A disk's sector size is what Windows gave, and not known when it gave nothing.
/// Regression: a 4096-byte-sector disk was written as one of 512.
/// Owner: adapter
#[test]
fn a_disks_sector_size_is_the_one_its_geometry_gave_and_none_when_it_gave_nothing() {
    let mut s = laptop();
    assert_eq!(s.sector(1), Some(512));
    // A 4096-byte-sector disk's BytesPerSector sits at byte 20.
    let disk = s.disks.iter_mut().find(|d| d.number == 1).expect("disk 1");
    disk.geometry[20..24].copy_from_slice(&4096u32.to_le_bytes());
    assert_eq!(s.sector(1), Some(4096));
    s.disks
        .iter_mut()
        .find(|d| d.number == 1)
        .expect("disk 1")
        .geometry
        .clear();
    assert_eq!(s.sector(1), None);
    assert_eq!(s.sector(99), None);
}

/// Invariant: A recording made with --record-disks reads back as what Windows answered, and a damaged one is refused.
/// Regression: a recording lost a disk's bytes, so a person's report could not be replayed.
/// Owner: adapter
#[test]
fn a_recording_reads_back_as_it_was_written() {
    let s = laptop();
    assert_eq!(Snapshot::parse(&s.record()), Ok(s));
    assert!(Snapshot::parse("disk 1\n  descriptor 0g\n").is_err());
    assert!(Snapshot::parse("  label EFI\n").is_err());
}
