//! What the disk process lists, and what it never opens: partitions and bare disks, the boot
//! medium's and every other boot partition, a stick's own words about itself.

use std::fs;

use faraday_disk::Disks;
use faraday_files::proto::{Kind, Problem, Request, Response, Stick};
use faraday_text::Text;

use crate::machine::{Machine, compute, exfat, fat16, last, sticks};

/// A FAT16 volume as [`fat16`] makes one, labelled `root` in its root
/// directory, as Windows names a drive, and `sector` in its boot sector.
fn labelled(sector: &str, root: &str) -> Vec<u8> {
    let mut v = faraday_fat::Volume::open(fat16("NO NAME")).unwrap();
    v.set_label(faraday_fat::label_bytes(root).unwrap())
        .unwrap();
    let mut b = v.into_disk();
    b[43..54].copy_from_slice(format!("{sector:<11}").as_bytes());
    b
}

/// Invariant: A boot partition is neither read nor written, whether its GPT name, its boot sector's label or a label Windows wrote in its root says what it is, though the disk process can open its node.
/// Regression: The label is looked at when a stick is listed and not when a request names it, so a request by the partition's id writes to the boot partition.
/// Owner: adapter
#[test]
fn a_boot_partition_is_not_opened_by_its_id() {
    let c = compute();
    let m = Machine::new("boot-by-id");
    m.disk(
        "sdb",
        7,
        &[
            ("FARADAYBOOT", fat16("NO NAME"), true),
            ("esp", labelled("FARADAYBOOT", "PHOTOS"), true),
            ("", labelled("NO NAME", "bootfs"), true),
        ],
    );
    let mut d = Disks::new(&m.sys(), &m.dev());
    for part in ["sdb1", "sdb2", "sdb3"] {
        let at = m.dev().join(part);
        let before = fs::read(&at).unwrap();
        let id = format!("{part}@sdb#7");
        let wrote = d.handle(&c, last(&id, "a.txt", 5, b"bytes"));
        assert!(
            matches!(wrote, Response::Failed { .. }),
            "{part}: {wrote:?}"
        );
        let space = d.handle(
            &c,
            Request::Space {
                stick: Text::of(&id),
            },
        );
        assert!(
            matches!(space, Response::Failed { .. }),
            "{part}: {space:?}"
        );
        assert!(fs::read(&at).unwrap() == before, "{part} was written to");
    }
}

/// Invariant: A stick is not given a boot partition's name.
/// Regression: The name typed is checked for its characters alone, and a stick named `bootfs` is never handed out again.
/// Owner: adapter
#[test]
fn a_stick_is_not_named_as_a_boot_partition() {
    let c = compute();
    let m = Machine::new("name-boot");
    m.disk("sdb", 7, &[("", fat16("TESTSTICK"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let named = d.handle(
        &c,
        Request::Name {
            stick: Text::of("sdb1@sdb#7"),
            label: Text::of("bootfs"),
        },
    );
    assert!(matches!(named, Response::Failed { .. }), "{named:?}");
    assert_eq!(sticks(d.handle(&c, Request::List))[0].label, "TESTSTICK");
}

/// Invariant: The computer's own disks are not listed: a partition that was not handed out and is on no removable bus, and a disk with no partition that is on none.
/// Regression: Every partition that cannot be opened is listed as a stick that waits, so the computer's own disk stands on the screen as one.
/// Owner: adapter
#[test]
fn the_computers_own_disks_are_not_listed() {
    let c = compute();
    let m = Machine::new("internal");
    m.disk_on("pci", "nvme0n1", 1, &[("", fat16("WINDOWS"), false)]);
    m.disk_on("pci", "sda", 2, &[]);
    fs::write(m.root.join("sys/devices/pci/sda/size"), "8192\n").unwrap();
    let mut d = Disks::new(&m.sys(), &m.dev());
    assert_eq!(sticks(d.handle(&c, Request::List)), []);
}

/// Invariant: After each change the disk process makes to a stick (a file written, renamed or wiped, the stick named or emptied), the next listing says what is on it now.
/// Regression: A change leaves the listing kept from before it, so a file just written is not shown, or one wiped still is.
/// Owner: adapter
#[test]
fn a_listing_follows_each_change_made_to_the_stick() {
    let c = compute();
    let m = Machine::new("follows");
    m.disk("sdb", 7, &[("", fat16("TESTSTICK"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let id = Text::of("sdb1@sdb#7");
    let stick = || id.clone();
    let mut after = |change: Option<Request>| {
        if let Some(change) = change {
            let said = d.handle(&c, change);
            assert!(!matches!(said, Response::Failed { .. }), "{said:?}");
        }
        let list = sticks(d.handle(&c, Request::List));
        let files: Vec<String> = list[0].files.iter().map(|f| f.0.to_string()).collect();
        (list[0].label.to_string(), files.join(" "))
    };
    let shows = |label: &str, files: &str| (label.to_string(), files.to_string());
    assert_eq!(after(None), shows("TESTSTICK", ""));
    for name in ["a.txt", "b.txt"] {
        after(Some(last(&id, name, 5, b"bytes")));
    }
    assert_eq!(after(None), shows("TESTSTICK", "a.txt b.txt"));
    let rename = Request::Rename {
        stick: stick(),
        from: Text::of("a.txt"),
        to: Text::of("c.txt"),
        vaults: Vec::new(),
    };
    assert_eq!(after(Some(rename)), shows("TESTSTICK", "b.txt c.txt"));
    let wipe = Request::Wipe {
        stick: stick(),
        name: Text::of("b.txt"),
    };
    assert_eq!(after(Some(wipe)), shows("TESTSTICK", "c.txt"));
    let name = Request::Name {
        stick: stick(),
        label: Text::of("SAVINGS"),
    };
    assert_eq!(after(Some(name)), shows("SAVINGS", "c.txt"));
    let empty = Request::MakeEmpty { stick: stick() };
    assert_eq!(after(Some(empty)).1, "");
}

/// Invariant: a stick taken out and put back is listed under a new id, and the old id answers gone.
/// Regression: a stale id writes to the wrong stick.
/// Owner: adapter
#[test]
fn a_stick_put_back_is_another_stick() {
    let c = compute();
    let m = Machine::new("again");
    m.disk("sdb", 7, &[("", fat16("TESTSTICK"), true)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    assert_eq!(sticks(d.handle(&c, Request::List))[0].id, "sdb1@sdb#7");
    m.disk("sdb", 9, &[("", fat16("TESTSTICK"), true)]);
    let gone = d.handle(&c, last("sdb1@sdb#7", "x", 1, b"x"));
    assert!(
        matches!(
            gone,
            Response::Failed {
                kind: Kind::Gone,
                ..
            }
        ),
        "{gone:?}"
    );
    assert_eq!(sticks(d.handle(&c, Request::List))[0].id, "sdb1@sdb#9");
}

/// Invariant: the Pi's own card is the boot medium and its first partition is never listed.
/// Regression: the boot partition of the Pi's card would be offered as a stick.
/// Owner: adapter
#[test]
fn the_pis_own_card_is_the_boot_medium_and_its_first_partition_is_never_listed() {
    let c = compute();
    let m = Machine::new("pi");
    m.disk(
        "mmcblk0",
        1,
        &[
            // Only its place says it is a boot partition.
            ("", fat16("NO NAME"), true),
            ("", fat16("NO NAME"), true),
        ],
    );
    let mut d = Disks::new(&m.sys(), &m.dev());
    let list = sticks(d.handle(&c, Request::List));
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, "mmcblk0p2@mmcblk0#1");
    assert!(list[0].boot);
}

/// Invariant: an exFAT stick, a locked card and a bare disk are listed with the problem that stops them.
/// Regression: an unusable stick shown as empty hides why nothing can be read.
/// Owner: adapter
#[test]
fn an_exfat_stick_a_locked_card_and_a_bare_disk_are_listed_with_their_problem() {
    let c = compute();
    let m = Machine::new("problems");
    // The factory format of most large sticks: not FAT as Faraday reads it.
    m.disk("sdb", 4, &[("", exfat(), true)]);
    // A card with its lock switch set: FAT, listed, and read-only.
    m.disk("sdc", 5, &[("", fat16("LOCKED"), true)]);
    m.read_only("sdc", Some("sdc1"));
    // The switch can be on the disk instead of the partition.
    m.disk("sdd", 6, &[("", fat16("SWITCH"), true)]);
    m.read_only("sdd", None);
    // A FAT volume made with no partition table, and one that is not FAT.
    m.bare("sde", 7, fat16("BARE"), 8192);
    m.bare("sdf", 8, exfat(), 2048);
    // A card reader with nothing in it has no size and is not a stick.
    m.bare("sdg", 9, Vec::new(), 0);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let list = sticks(d.handle(&c, Request::List));
    let shown: Vec<(&str, Option<Problem>)> =
        list.iter().map(|s| (s.label.as_str(), s.problem)).collect();
    assert_eq!(
        shown,
        vec![
            ("sdb1", Some(Problem::NotFat)),
            ("LOCKED", Some(Problem::ReadOnly)),
            ("SWITCH", Some(Problem::ReadOnly)),
            ("BARE", None),
            ("sdf", Some(Problem::NotFat)),
        ]
    );
    // A read-only stick still shows what is on it.
    assert!(list[1].serial.is_some());
}

/// Invariant: a stick not yet handed out is listed as waiting, not as unusable.
/// Regression: a stick still being granted would read as broken.
/// Owner: adapter
#[test]
fn a_stick_not_handed_out_yet_is_listed_as_waiting_not_as_unusable() {
    let c = compute();
    let m = Machine::new("closed");
    m.disk("sdb", 4, &[("", exfat(), false)]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let list = sticks(d.handle(&c, Request::List));
    // Not handed out: nothing can be read or written, and it says so
    // instead of waiting to be read.
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].problem, Some(Problem::NotYet));
    assert!(list[0].files.is_empty());
}

/// Invariant: a locked card that cannot be opened is listed as locked, not as waiting.
/// Regression: the app would wait for a card that never comes (main 7d69118a0)
/// Owner: adapter
#[test]
fn a_locked_card_that_cannot_be_opened_is_listed_as_locked_not_as_waiting() {
    let c = compute();
    let m = Machine::new("locked");
    // A card with its lock switch set, which this process cannot open
    // for writing: it is locked, and never comes to be handed out.
    m.disk("sdb", 4, &[("", fat16("LOCKED"), false)]);
    m.read_only("sdb", Some("sdb1"));
    let mut d = Disks::new(&m.sys(), &m.dev());
    let list = sticks(d.handle(&c, Request::List));
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].problem, Some(Problem::ReadOnly));
}

/// Invariant: the boot medium is the disk the medium's record names and no boot partition is listed.
/// Regression: a stick made by the image tool would offer its boot partition.
/// Owner: adapter
///
/// A Faraday stick as F174 makes it (`docs/STICK-IDENTITY.md` §3): the
/// boot medium is the disk the record names, its first partition is never
/// listed, and every other stick's boot partition is refused by its name
/// or its label, a label Windows wrote included; its data partition, with
/// no label, is listed by its GPT name, as any stick with none is.
#[test]
fn the_boot_medium_is_the_one_the_record_names_and_no_boot_partition_is_listed() {
    let c = compute();
    let m = Machine::new("medium");
    let faraday = |disk: &str, seq: u32| {
        m.disk(
            disk,
            seq,
            &[
                ("EFI system partition", fat16("EFI"), true),
                ("Basic data partition", fat16("NO NAME"), true),
            ],
        );
    };
    faraday("sda", 3);
    faraday("sdb", 5);
    // An ordinary stick whose first partition someone renamed, labelled
    // EFI; and one whose only FAT volume Windows named bootfs.
    m.disk(
        "sdc",
        6,
        &[("", fat16("EFI"), true), ("", fat16("PHOTOS"), true)],
    );
    m.disk("sdd", 7, &[("", labelled("NO NAME", "bootfs"), true)]);
    let mut d = m.disks("/dev/sdb2 5\n", None);
    let list = sticks(d.handle(&c, Request::List));
    let shown: Vec<(&str, &str, bool)> = list
        .iter()
        .map(|s| (s.id.as_str(), s.label.as_str(), s.boot))
        .collect();
    assert_eq!(
        shown,
        vec![
            ("sda2@sda#3", "Basic data partition", false),
            ("sdb2@sdb#5", "Basic data partition", true),
            ("sdc2@sdc#6", "PHOTOS", false),
        ]
    );
    // The same disk under another sequence number is another stick.
    let mut d = m.disks("/dev/sdb2 9\n", None);
    assert!(sticks(d.handle(&c, Request::List)).iter().all(|s| !s.boot));
}

/// Invariant: a stick written by another tool gets a serial of its own at its first listing and keeps it.
/// Regression: two sticks cloned from one image would be one stick to the app.
/// Owner: adapter
///
/// A stick written with dd has the image's data serial; at its first
/// start the device gives it one of its own, and keeps it at the next
/// (`docs/STICK-IDENTITY.md` §7). Another stick with that serial is left
/// as it is.
#[test]
fn a_stick_written_by_another_tool_gets_its_own_serial_once() {
    let c = compute();
    let m = Machine::new("serial");
    let image = 0x5678_ABCD_u32;
    let with_image_serial = || {
        let mut b = fat16("NO NAME");
        b[39..43].copy_from_slice(&image.to_le_bytes());
        b
    };
    m.disk(
        "sda",
        3,
        &[
            ("EFI system partition", fat16("EFI"), true),
            ("Basic data partition", with_image_serial(), true),
        ],
    );
    m.disk("sdb", 4, &[("", with_image_serial(), true)]);
    let serial_of =
        |list: &[Stick], id: &str| list.iter().find(|s| s.id == id).and_then(|s| s.serial);
    let own = 0x0BAD_CAFE;
    let mut d = m
        .disks("/dev/sda2 3\n", Some(image))
        .with_serials(Box::new(move || Some(own)));
    let list = sticks(d.handle(&c, Request::List));
    assert_eq!(serial_of(&list, "sda2@sda#3"), Some(own));
    assert_eq!(serial_of(&list, "sdb1@sdb#4"), Some(image));
    // On the stick itself, where the next start reads it.
    let bytes = fs::read(m.dev().join("sda2")).unwrap();
    assert_eq!(faraday_fat::boot_sector_serial(&bytes[..512]), Some(own));
    let mut next = m
        .disks("/dev/sda2 3\n", Some(image))
        .with_serials(Box::new(|| Some(0x1111_2222)));
    let list = sticks(next.handle(&c, Request::List));
    assert_eq!(serial_of(&list, "sda2@sda#3"), Some(own));
}

/// Invariant: a stick's maker, model and size are read from its disk.
/// Regression: the app would show a stick with no way to tell it from another.
/// Owner: adapter
#[test]
fn a_sticks_maker_model_and_size_are_read_from_its_disk() {
    let c = compute();
    let m = Machine::new("make-usb");
    m.disk("sdb", 1, &[("", fat16("BACKUP"), true)]);
    m.reports(
        "sdb",
        &[
            ("vendor", "SanDisk \n"),
            ("model", "Ultra           \n"),
            ("size", "31260672\n"),
        ],
    );
    let mut d = Disks::new(&m.sys(), &m.dev());
    let list = sticks(d.handle(&c, Request::List));
    assert_eq!(list[0].make.maker.as_deref(), Some("SanDisk"));
    assert_eq!(list[0].make.model.as_deref(), Some("Ultra"));
    assert_eq!(list[0].make.size, Some(31_260_672 * 512));
}

/// Invariant: a card's name and size are read and it has no maker.
/// Regression: a card would show a maker that is not there.
/// Owner: adapter
#[test]
fn a_cards_name_and_size_are_read_and_it_has_no_maker() {
    let c = compute();
    let m = Machine::new("make-sd");
    m.disk(
        "mmcblk1",
        2,
        &[("", fat16("FARADAYBOOT"), true), ("", fat16("DATA"), true)],
    );
    m.reports("mmcblk1", &[("name", "SD32G\n"), ("size", "62333952\n")]);
    let mut d = Disks::new(&m.sys(), &m.dev());
    let list = sticks(d.handle(&c, Request::List));
    let s = list.iter().find(|s| s.label == "DATA").unwrap();
    assert_eq!(s.make.maker, None);
    assert_eq!(s.make.model.as_deref(), Some("SD32G"));
    assert_eq!(s.make.size, Some(62_333_952 * 512));
}

/// Invariant: a maker or model that is not plain text is not shown.
/// Regression: a hostile device's name would reach the screen.
/// Owner: adapter
#[test]
fn a_maker_or_model_that_is_not_plain_text_is_not_shown() {
    let c = compute();
    let m = Machine::new("make-odd");
    m.disk("sdd", 4, &[("", fat16("ODD"), true)]);
    m.reports(
        "sdd",
        &[
            ("vendor", "Real\u{202e}kniS\n"),
            ("model", "Line\u{7}bell\n"),
            ("size", "31260672\n"),
        ],
    );
    let mut d = Disks::new(&m.sys(), &m.dev());
    let list = sticks(d.handle(&c, Request::List));
    assert_eq!(list[0].make.maker, None);
    assert_eq!(list[0].make.model, None);
    assert_eq!(list[0].make.size, Some(31_260_672 * 512));
}
