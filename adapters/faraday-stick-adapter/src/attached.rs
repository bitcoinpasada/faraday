//! What the kernel shows of attached storage, read from `/sys` and not
//! from the disk process: a disk process that is slow, never answers or
//! leaves a disk out of its list (no partitions, a boot-named partition)
//! does not make the stick rule fail open (`docs/SECURITY-MODEL.md`).
//!
//! Each look reads a few small files under `/sys/class/block` and
//! `/sys/bus/usb/devices`, which any user can read, and touches no stick.

use std::fs;
use std::path::{Path, PathBuf};

/// The storage attached under `sys_block` (`/sys/class/block`) and
/// `usb_root` (`/sys/bus/usb/devices`), each by name, sorted: a disk or
/// partition of size above 0 on a USB bus or named `mmcblk<n>` or
/// `mmcblk<n>p<m>`, and an authorised mass-storage interface of a USB
/// device that has no block device yet or one of size above 0. The disk
/// the `boot` partition is on is left out, with the USB port it is behind:
/// the medium the machine started from is not a stick that was attached.
/// Where the record holds a `diskseq` it is that disk only while its
/// `diskseq` is the recorded one, the Pi's own card included, so a stick
/// or card that took the boot medium's name after it was pulled is
/// attached, as is one whose `diskseq` cannot be read. A record with no
/// `diskseq` leaves nothing out. An empty card-reader slot (size 0) is not
/// storage.
pub fn attached(
    sys_block: &Path,
    usb_root: &Path,
    boot: Option<(&str, Option<&str>)>,
) -> Vec<String> {
    let boot_disk = boot.and_then(|(p, seq)| {
        let disk = disk_of(sys_block, p)?;
        let now = fs::read_to_string(disk.join("diskseq")).unwrap_or_default();
        (seq?.trim() == now.trim()).then_some(disk)
    });
    let boot_port = boot_disk
        .as_ref()
        .and(boot)
        .and_then(|(p, _)| crate::start_window::medium_port(sys_block, p));
    let mut out = Vec::new();
    for name in names(sys_block) {
        if !is_storage_name(&name) || size(&sys_block.join(&name)) == 0 {
            continue;
        }
        let Ok(real) = fs::canonicalize(sys_block.join(&name)) else {
            continue;
        };
        if boot_disk
            .as_ref()
            .is_some_and(|b| real == *b || real.parent() == Some(b.as_path()))
        {
            continue;
        }
        if name.starts_with("mmcblk") || on_usb(&real) {
            out.push(name);
        }
    }
    for name in names(usb_root) {
        let Some((port, _)) = name.split_once(':') else {
            continue;
        };
        if boot_port.as_deref() == Some(port) {
            continue;
        }
        let dir = usb_root.join(&name);
        let class = fs::read_to_string(dir.join("bInterfaceClass")).unwrap_or_default();
        if u8::from_str_radix(class.trim(), 16) == Ok(8)
            && authorised(&dir)
            && authorised(&usb_root.join(port))
            && !only_empty_disks(&dir)
        {
            out.push(name);
        }
    }
    out.sort();
    out
}

fn names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|e| {
            e.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// `mmcblk0`, `mmcblk0p1`, `sda`, `sdb1`: not the card's `boot0` or `rpmb`
/// areas, loop, RAM or mapped devices.
fn is_storage_name(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix("mmcblk") {
        let (disk, part) = rest.split_once('p').unwrap_or((rest, "0"));
        return !disk.is_empty()
            && disk.bytes().all(|b| b.is_ascii_digit())
            && part.bytes().all(|b| b.is_ascii_digit());
    }
    name.strip_prefix("sd").is_some_and(|rest| {
        let letters = rest.bytes().take_while(u8::is_ascii_lowercase).count();
        letters > 0 && rest[letters..].bytes().all(|b| b.is_ascii_digit())
    })
}

/// The size in 512-byte sectors, 0 when it cannot be read.
fn size(dir: &Path) -> u64 {
    fs::read_to_string(dir.join("size"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// Whether the device's real path runs through a USB bus (`usb1`).
fn on_usb(real: &Path) -> bool {
    real.components().any(|c| {
        c.as_os_str()
            .to_str()
            .and_then(|c| c.strip_prefix("usb"))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// The real path of the disk a partition (or a disk) is.
fn disk_of(sys_block: &Path, name: &str) -> Option<PathBuf> {
    let real = fs::canonicalize(sys_block.join(name)).ok()?;
    if real.join("partition").exists() {
        real.parent().map(Path::to_path_buf)
    } else {
        Some(real)
    }
}

/// Whether the interface shows block devices and every one is of size 0: an
/// empty card-reader slot. One that shows none yet is a stick the listing
/// has not shown, and is not this.
fn only_empty_disks(interface: &Path) -> bool {
    let mut disks = Vec::new();
    collect_disks(interface, &mut disks);
    !disks.is_empty() && disks.iter().all(|d| size(d) == 0)
}

/// The block devices (`block/<name>`) below an interface, at whatever depth
/// the SCSI host puts them.
fn collect_disks(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if e.file_name() == "block" {
            out.extend(
                fs::read_dir(e.path())
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|d| d.path()),
            );
        } else {
            collect_disks(&e.path(), out);
        }
    }
}

/// Whether the device or interface is let through (`authorized` is not 0,
/// or not there).
fn authorised(dir: &Path) -> bool {
    fs::read_to_string(dir.join("authorized")).map_or(true, |s| s.trim() != "0")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A fake `/sys`: a disk under `devices/<place>` linked from
    /// `class/block`; a partition is a directory inside its disk.
    fn disk(root: &Path, place: &str, name: &str, sectors: u64) -> PathBuf {
        let real = root.join("devices").join(place).join(name);
        put(&real.join("size"), &format!("{sectors}\n"));
        symlink(&real, root.join("class/block").join(name)).unwrap();
        real
    }

    fn partition(root: &Path, disk: &Path, name: &str) {
        let real = disk.join(name);
        put(&real.join("size"), "10\n");
        put(&real.join("partition"), "1\n");
        symlink(&real, root.join("class/block").join(name)).unwrap();
    }

    fn tree(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("faraday-attached-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("class/block")).unwrap();
        fs::create_dir_all(root.join("usb")).unwrap();
        root
    }

    fn look(root: &Path, boot: Option<(&str, Option<&str>)>) -> Vec<String> {
        attached(&root.join("class/block"), &root.join("usb"), boot)
    }

    /// Invariant: A USB disk with no partitions counts as an attached stick.
    /// Regression: Attachment is read from a stick's partitions, so a disk without one is missed and a passphrase can be typed beside it (main 0849ae18d).
    /// Owner: adapter
    #[test]
    fn a_usb_disk_with_no_partitions_is_attached() {
        let root = tree("bare");
        disk(&root, "pci/usb1/1-1/1-1:1.0/host0/block", "sda", 1000);
        assert_eq!(look(&root, None), ["sda"]);
    }

    /// Invariant: An empty card reader slot and an internal SATA disk are not attached sticks.
    /// Regression: Every block device is counted, so an empty slot or the machine's own disk blocks passphrase entry.
    /// Owner: adapter
    #[test]
    fn an_empty_reader_slot_and_a_sata_disk_are_not() {
        let root = tree("empty");
        disk(&root, "pci/usb1/1-1/1-1:1.0/host0/block", "sda", 0);
        disk(&root, "pci/ata1/host0/block", "sdb", 1000);
        assert!(look(&root, None).is_empty());
    }

    /// Invariant: The boot stick and its partitions are left out of what is attached, and a card beside it is not.
    /// Regression: The boot stick is matched by name alone, so a card or another partition of it is left out too.
    /// Owner: adapter
    #[test]
    fn the_boot_disk_and_its_partitions_are_left_out_and_a_card_is_not() {
        let root = tree("boot");
        let sdb = disk(&root, "pci/usb1/1-2/1-2:1.0/host0/block", "sdb", 1000);
        put(&sdb.join("diskseq"), "7\n");
        partition(&root, &sdb, "sdb2");
        disk(&root, "soc/mmc/block", "mmcblk0", 1000);
        assert_eq!(look(&root, None), ["mmcblk0", "sdb", "sdb2"]);
        assert_eq!(look(&root, Some(("sdb2", Some("7")))), ["mmcblk0"]);
    }

    /// Invariant: A stick that takes the name of a pulled boot stick, with another disk sequence number, is attached.
    /// Regression: The boot stick is recorded by its name only, so a new stick given that name is taken for it (main 90c45fa1d).
    /// Owner: adapter
    #[test]
    fn a_stick_that_takes_the_pulled_boot_sticks_name_is_attached() {
        let root = tree("renamed");
        let sdb = disk(&root, "pci/usb1/1-3/1-3:1.0/host0/block", "sdb", 1000);
        put(&sdb.join("diskseq"), "12\n");
        partition(&root, &sdb, "sdb2");
        assert_eq!(look(&root, Some(("sdb2", Some("7")))), ["sdb", "sdb2"]);
    }

    /// Invariant: The Pi's own boot card is left out, and a stick beside it is attached.
    /// Regression: The card in the Pi's slot counts as attached, so nothing can ever be typed on a Pi (main 0aaa0f66d).
    /// Owner: adapter
    #[test]
    fn the_pis_own_card_is_left_out_and_a_stick_beside_it_is_attached() {
        let root = tree("pi");
        let card = disk(&root, "soc/mmc/block", "mmcblk0", 1000);
        partition(&root, &card, "mmcblk0p2");
        put(&card.join("diskseq"), "3\n");
        assert!(look(&root, Some(("mmcblk0p2", Some("3")))).is_empty());
        disk(&root, "soc/usb1/1-1/1-1:1.0/host0/block", "sda", 1000);
        assert_eq!(look(&root, Some(("mmcblk0p2", Some("3")))), ["sda"]);
    }

    /// Invariant: A different card put into the Pi's slot after boot is an attached stick.
    /// Regression: The card in the Pi's slot is taken for the boot card by its slot, so a new card does not block passphrases and key loads (main 0ec857cce).
    /// Owner: adapter
    #[test]
    fn a_different_card_in_the_pis_slot_is_attached() {
        let root = tree("pi-other");
        let card = disk(&root, "soc/mmc/block", "mmcblk0", 1000);
        partition(&root, &card, "mmcblk0p2");
        put(&card.join("diskseq"), "9\n");
        assert_eq!(
            look(&root, Some(("mmcblk0p2", Some("3")))),
            ["mmcblk0", "mmcblk0p2"]
        );
    }

    /// Invariant: A card in the boot slot whose disk sequence number cannot be read is attached.
    /// Regression: An unreadable sequence number is taken as a match, so an unknown card is taken for the boot card.
    /// Owner: adapter
    #[test]
    fn a_card_whose_number_cannot_be_read_is_attached() {
        let root = tree("pi-unreadable");
        let card = disk(&root, "soc/mmc/block", "mmcblk0", 1000);
        partition(&root, &card, "mmcblk0p2");
        assert_eq!(
            look(&root, Some(("mmcblk0p2", Some("3")))),
            ["mmcblk0", "mmcblk0p2"]
        );
    }

    /// Invariant: A boot record that names no disk sequence number leaves the card attached.
    /// Regression: A missing recorded number is treated as matching any card.
    /// Owner: adapter
    #[test]
    fn a_record_with_no_card_number_leaves_the_card_attached() {
        let root = tree("pi-old");
        let card = disk(&root, "soc/mmc/block", "mmcblk0", 1000);
        partition(&root, &card, "mmcblk0p2");
        put(&card.join("diskseq"), "3\n");
        assert_eq!(
            look(&root, Some(("mmcblk0p2", None))),
            ["mmcblk0", "mmcblk0p2"]
        );
    }

    /// Invariant: A USB card reader with nothing in it is not attached, and one holding a card is.
    /// Regression: A mass storage interface counts whatever its disks hold, so an empty reader blocks entry (main 90c45fa1d).
    /// Owner: adapter
    #[test]
    fn an_empty_reader_interface_is_not_attached_and_a_card_in_it_is() {
        let root = tree("reader");
        put(&root.join("usb/1-1:1.0/bInterfaceClass"), "08\n");
        let sda = root.join("usb/1-1:1.0/host0/target0:0:0/0:0:0:0/block/sda");
        put(&sda.join("size"), "0\n");
        assert!(look(&root, None).is_empty());
        put(&sda.join("size"), "1000\n");
        assert_eq!(look(&root, None), ["1-1:1.0"]);
    }

    /// Invariant: Only an authorised mass storage interface is attached, not another class or one the kernel holds back.
    /// Regression: Attachment is read from the disks the disk process lists, so a slow or silent one lets a passphrase be typed beside a stick (main 0849ae18d).
    /// Owner: adapter
    #[test]
    fn an_authorised_mass_storage_interface_alone_is_attached() {
        let root = tree("iface");
        put(&root.join("usb/1-1:1.0/bInterfaceClass"), "08\n");
        put(&root.join("usb/1-2:1.0/bInterfaceClass"), "03\n");
        put(&root.join("usb/1-3:1.0/bInterfaceClass"), "08\n");
        put(&root.join("usb/1-3:1.0/authorized"), "0\n");
        assert_eq!(look(&root, None), ["1-1:1.0"]);
    }
}
