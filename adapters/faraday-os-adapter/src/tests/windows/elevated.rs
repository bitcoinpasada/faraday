//! This computer's facts, the elevated copy's arguments and what it reports over its pipe.

use std::io::Cursor;

use faraday_port::Text;
use faraday_port::system::{
    BootFile, InUse, Mode, Os, Reason, Source, StickFault, WriteOrder, WriteStage,
};

use crate::signed;
use crate::windows::boot_block::{MAX_BLOCK, Refused, named, receive, send};
use crate::windows::elevated::{Elevated, ReadVersion, command_line, judgement, split};
use crate::windows::pipe::{self, Message};
use crate::windows::registry::{self, Facts};

/// The stick image's size: 193 MiB and the backup GPT's 20 KiB (F80).
const IMAGE: u64 = 202_395_648;

/// The port's text.
fn t(s: &str) -> Text {
    Text::of(s)
}

fn sz(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// Invariant: The maker, model, firmware and Secure Boot state shown are what Windows' registry and firmware say, and Secure Boot is not known when they do not say.
/// Regression: an unreadable Secure Boot value was shown as off.
/// Owner: adapter
#[test]
fn this_computers_facts_come_from_the_registry_and_the_firmware() {
    let facts = Facts {
        manufacturer: Some(sz("Acme Computers ")),
        product: Some(sz("Book 14")),
        family: Some(sz("Book")),
        secure_boot: Some(1u32.to_le_bytes().to_vec()),
        firmware: Some(registry::FIRMWARE_UEFI),
        machine: Some(0x8664),
        cameras: None,
    };
    let c = registry::computer(&facts);
    assert_eq!(c.os, Os::Windows);
    assert_eq!(
        (c.maker.as_str(), c.model.as_str(), c.family.as_str()),
        ("Acme Computers", "Book 14", "Book")
    );
    assert!(c.uefi);
    assert!(!c.arm);
    assert_eq!(c.secure_boot, Some(true));
    // Secure Boot off; an ARM laptop; a value that cannot be read.
    let off = Facts {
        secure_boot: Some(0u32.to_le_bytes().to_vec()),
        machine: Some(0xaa64),
        ..facts.clone()
    };
    let c = registry::computer(&off);
    assert_eq!(c.secure_boot, Some(false));
    assert!(c.arm);
    let unknown = Facts {
        secure_boot: None,
        ..facts.clone()
    };
    assert_eq!(registry::computer(&unknown).secure_boot, None);
    // Only 0 is off and 1 is on; any other value is not known.
    let odd = Facts {
        secure_boot: Some(2u32.to_le_bytes().to_vec()),
        ..unknown.clone()
    };
    assert_eq!(registry::computer(&odd).secure_boot, None);
    // Started in legacy BIOS mode: no UEFI, no Secure Boot.
    let bios = Facts {
        firmware: Some(1),
        secure_boot: None,
        ..facts
    };
    let c = registry::computer(&bios);
    assert!(!c.uefi);
    assert_eq!(c.secure_boot, Some(false));
    // The page files' list, as the registry holds it.
    let mut multi = sz(r"\??\C:\pagefile.sys");
    multi.extend(sz(r"\??\D:\swapfile.sys"));
    multi.extend([0, 0]);
    assert_eq!(
        registry::multi_sz(&multi),
        [r"\??\C:\pagefile.sys", r"\??\D:\swapfile.sys"]
    );
}

fn order(source: Source, serial: &str, mode: Mode) -> WriteOrder {
    WriteOrder {
        clear_first: false,
        source,
        disk: t(r"\\.\PhysicalDrive2"),
        device: t("Disk 2"),
        serial: t(serial),
        size: 8_004_304_896,
        mode,
        boot_file: None,
        name: None,
    }
}

const SUM: &str = "7b89e3875dc5832ecbbfb9509cf5517200c8e48762c2d983beeaf01ed2094b56";
const PIPE: &str = r"\\.\pipe\faraday-starter-1f2c-18c4a2b9d0e1f";

/// Invariant: The elevated copy reads back exactly the order the person confirmed, whatever characters the path and serial hold.
/// Regression: a quote or a backslash in a serial or path changed the arguments after it.
/// Owner: adapter
#[test]
fn the_elevated_writer_reads_back_the_order_it_was_started_with() {
    let found = Elevated {
        pipe: PIPE.into(),
        order: order(
            Source::Found {
                path: t(r"D:\Downloads\faraday-stick-0.2.0-x86_64-uefi.img.xz"),
                xz_sha256: t(SUM),
                img_sha256: t(SUM),
            },
            "AAA 111 \"x\\\"",
            Mode::Whole,
        ),
        image_size: None,
    };
    let image = Elevated {
        pipe: PIPE.into(),
        order: order(
            Source::Image {
                path: t(r"D:\work dir\out\stick dev\faraday-x86_64-uefi-dev.img"),
                sha256: t(SUM),
            },
            "",
            Mode::KeepData,
        ),
        image_size: Some(IMAGE),
    };
    for e in [found, image] {
        let line = command_line(&e.args());
        assert_eq!(Elevated::parse(&split(&line)), Ok(e));
    }
    // Backslashes before a quote and at the end survive.
    let tricky = vec![
        r#"a\\"b"#.to_string(),
        r"c:\dir\".to_string(),
        String::new(),
    ];
    assert_eq!(split(&command_line(&tricky)), tricky);
}

/// Invariant: The elevated version read opens only the disk the window named, and any other argument refuses the whole list.
/// Regression: the elevated copy took a path that is no disk, or a pipe of another program.
/// Owner: adapter
#[test]
fn the_elevated_version_read_reads_back_the_disk_it_was_started_with() {
    let r = ReadVersion {
        pipe: PIPE.into(),
        disk: r"\\.\PhysicalDrive2".into(),
        serial: "AAA 111 \"x\\\"".into(),
        size: 8_004_304_896,
        source: None,
    };
    assert_eq!(
        ReadVersion::parse(&split(&command_line(&r.args()))),
        Ok(r.clone())
    );
    // With the release to judge the stick by, found or a developer's.
    for source in [
        (
            Source::Found {
                path: t(r"D:\Downloads\faraday-stick-0.2.0-x86_64-uefi.img.xz"),
                xz_sha256: t(SUM),
                img_sha256: t(SUM),
            },
            None,
        ),
        (
            Source::Image {
                path: t(r"D:\build\faraday.img"),
                sha256: t(SUM),
            },
            Some(1 << 30),
        ),
    ] {
        let judged = ReadVersion {
            source: Some(source),
            ..r.clone()
        };
        assert_eq!(
            ReadVersion::parse(&split(&command_line(&judged.args()))),
            Ok(judged.clone())
        );
        let mut half = judged.args();
        half.truncate(half.len() - 2);
        assert!(ReadVersion::parse(&half).is_err(), "{half:?} was taken");
    }
    let good = r.args();
    let with = |key: &str, value: &str| {
        let mut a = good.clone();
        let i = a.iter().position(|k| k == key).expect("key");
        a[i + 1] = value.to_string();
        a
    };
    let refused = [
        with("--disk", r"\\.\C:"),
        with("--disk", r"C:\Windows"),
        with("--pipe", r"\\.\pipe\someone-else"),
        with("--size", "0"),
        with("--size", "16 GB"),
        with("--serial", "two\nlines"),
        good[1..].to_vec(),
        good[..good.len() - 1].to_vec(),
        [good.clone(), vec!["--mode".into(), "whole".into()]].concat(),
        [
            good.clone(),
            vec!["--disk".into(), r"\\.\PhysicalDrive1".into()],
        ]
        .concat(),
    ];
    for args in refused {
        assert!(ReadVersion::parse(&args).is_err(), "{args:?} was taken");
    }
    // A write's arguments are not a read's, nor the other way round.
    assert!(Elevated::parse(&good).is_err());
}

/// Invariant: The elevated writer refuses any order that is not exactly one the Starter makes.
/// Regression: an elevated program wrote to a path or disk its arguments smuggled in.
/// Owner: adapter
#[test]
fn a_malformed_order_is_refused_before_anything_is_opened() {
    let good = Elevated {
        pipe: PIPE.into(),
        order: order(
            Source::Found {
                path: t(r"D:\Downloads\faraday-stick-0.2.0-x86_64-uefi.img.xz"),
                xz_sha256: t(SUM),
                img_sha256: t(SUM),
            },
            "FFF333",
            Mode::Whole,
        ),
        image_size: None,
    }
    .args();
    assert!(Elevated::parse(&good).is_ok());
    let with = |key: &str, value: &str| {
        let mut a = good.clone();
        let i = a.iter().position(|k| k == key).expect("key");
        a[i + 1] = value.to_string();
        a
    };
    let refused = [
        with("--disk", r"\\.\C:"),
        with("--disk", r"\\.\PhysicalDrive02"),
        with("--disk", r"C:\Windows"),
        with("--device", "Disk 3"),
        with("--pipe", r"\\.\pipe\someone-else"),
        with("--pipe", r"\\server\pipe\faraday-starter-1"),
        with("--size", "0"),
        with("--size", "-1"),
        with("--size", "16 GB"),
        with("--mode", "everything"),
        with("--sha256", "abc"),
        with("--sha256", &SUM.to_uppercase()),
        with("--found", r"..\..\Windows\System32\config\SAM"),
        with("--found", "a/b"),
        [
            good.clone(),
            vec![
                "--payload".into(),
                "faraday-stick-0.2.0-x86_64-uefi.img.xz".into(),
            ],
        ]
        .concat(),
        with("--serial", "two\nlines"),
        good[1..].to_vec(),
        [
            good.clone(),
            vec!["--disk".into(), r"\\.\PhysicalDrive1".into()],
        ]
        .concat(),
        [good.clone(), vec!["--image".into(), r"C:\x.img".into()]].concat(),
        [good.clone(), vec!["--extra".into(), "1".into()]].concat(),
        good[..good.len() - 1].to_vec(),
        good.iter()
            .map(|a| {
                if a == "--found" {
                    "--payload".into()
                } else {
                    a.clone()
                }
            })
            .filter(|a| a != "--sha256")
            .collect(),
    ];
    for args in refused {
        assert!(Elevated::parse(&args).is_err(), "{args:?} was taken");
    }
    // An image needs its full path and its size.
    let image = |path: &str, size: Option<&str>| {
        let mut a = good[..good.len() - 6].to_vec();
        a.extend(["--image".into(), path.to_string()]);
        if let Some(s) = size {
            a.extend(["--image-size".into(), s.to_string()]);
        }
        a.extend(["--sha256".into(), SUM.into()]);
        a
    };
    assert!(Elevated::parse(&image(r"C:\out\a.img", Some("512"))).is_ok());
    assert!(Elevated::parse(&image(r"out\a.img", Some("512"))).is_err());
    assert!(Elevated::parse(&image(r"C:\out\a.img", None)).is_err());
}

/// Invariant: The elevated writer is told a signed boot file by its SHA-256 alone and refuses a path.
/// Regression: the elevated copy opened, with administrator rights, a file named by a process without them.
/// Owner: adapter
#[test]
fn the_elevated_writer_takes_a_signed_boot_files_sum_and_no_path() {
    let signed = |path: &str| Elevated {
        pipe: PIPE.into(),
        order: WriteOrder {
            clear_first: false,
            boot_file: Some(BootFile {
                path: t(path),
                sha256: t(SUM),
            }),
            ..order(
                Source::Found {
                    path: t(r"D:\Downloads\faraday-stick-0.3.0-x86_64-uefi.img.xz"),
                    xz_sha256: t(SUM),
                    img_sha256: t(SUM),
                },
                "GGG444",
                Mode::KeepData,
            )
        },
        image_size: None,
    };
    let good = signed(r"D:\Signed files\BOOTX64 (signed).EFI").args();
    assert!(!good.iter().any(|a| a == "--boot-file"));
    assert!(!good.iter().any(|a| a.contains("BOOTX64")));
    // The path does not travel: the elevated copy is told the sum alone.
    assert_eq!(
        Elevated::parse(&split(&command_line(&good))),
        Ok(signed(""))
    );
    let with = |key: &str, value: &str| {
        let mut a = good.clone();
        let i = a.iter().position(|k| k == key).expect("key");
        a[i + 1] = value.to_string();
        a
    };
    let refused = [
        with("--boot-file-sha256", "abc"),
        with("--boot-file-sha256", &SUM.to_uppercase()),
        [good.clone(), vec!["--boot-file".into(), r"C:\b.efi".into()]].concat(),
        [
            good.clone(),
            vec!["--boot-file".into(), r"C:\Downloads\BOOTX64.EFI".into()],
        ]
        .concat(),
    ];
    for args in refused {
        assert!(Elevated::parse(&args).is_err(), "{args:?} was taken");
    }
}

/// Invariant: The boot file sent over the pipe is taken only whole, within its cap and with the SHA-256 the person confirmed.
/// Regression: a boot file changed after Confirm was written to the stick.
/// Owner: adapter
#[test]
fn the_elevated_writer_takes_the_boot_files_bytes_over_its_pipe_once_checked() {
    let bytes: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
    let sum = signed::sha256(&bytes);
    let mut sent = Vec::new();
    send(&mut sent, &bytes).expect("sent");
    assert_eq!(receive(&mut Cursor::new(&sent), &sum), Ok(bytes.clone()));

    // Another file's SHA-256.
    let other = signed::sha256(b"another file");
    assert_eq!(receive(&mut Cursor::new(&sent), &other), Err(Refused::Sum));
    let mut changed = sent.clone();
    *changed.last_mut().expect("bytes") ^= 1;
    assert_eq!(receive(&mut Cursor::new(&changed), &sum), Err(Refused::Sum));

    // Over the cap: refused from its length, before any byte is read.
    let mut large = (MAX_BLOCK + 1).to_le_bytes().to_vec();
    large.extend_from_slice(&bytes);
    assert_eq!(receive(&mut Cursor::new(&large), &sum), Err(Refused::Large));
    assert_eq!(
        receive(&mut Cursor::new(u64::MAX.to_le_bytes()), &sum),
        Err(Refused::Large)
    );
    assert!(send(&mut Vec::new(), &vec![0u8; MAX_BLOCK as usize + 1]).is_err());

    // Cut off: in the length, or in the bytes.
    assert_eq!(
        receive(&mut Cursor::new(&sent[..5]), &sum),
        Err(Refused::Short)
    );
    assert_eq!(
        receive(&mut Cursor::new(&sent[..sent.len() - 1]), &sum),
        Err(Refused::Short)
    );
    assert_eq!(
        receive(&mut Cursor::new(Vec::new()), &sum),
        Err(Refused::Short)
    );
}

/// Invariant: A boot file the elevated copy refuses is shown with the name of the file the person chose, and other reasons stay as they are.
/// Regression: the refusal named no file, so the person could not tell which one to fix.
/// Owner: adapter
#[test]
fn a_boot_file_refused_by_the_elevated_writer_is_shown_with_its_name() {
    let file = BootFile {
        path: t(r"D:\keys\BOOTX64.EFI"),
        sha256: t(SUM),
    };
    for (r, shown) in [
        (Refused::Short, Reason::BootFileRead(file.path.clone())),
        (Refused::Large, Reason::BootFileLarge(file.path.clone())),
        (Refused::Sum, Reason::BootFileChanged(file.path.clone())),
    ] {
        assert_eq!(named(r.reason(), Some(&file)), shown);
    }
    // Other reasons, and reasons that already name a file, are left.
    assert_eq!(named(Reason::Declined, Some(&file)), Reason::Declined);
    assert_eq!(
        named(Reason::BootFileRead(t("x")), Some(&file)),
        Reason::BootFileRead(t("x"))
    );

    struct Closed;
    impl std::io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    assert!(send(&mut Closed, b"bytes").is_err());
}

/// Invariant: The elevated writer takes a data partition name only in the form FAT holds.
/// Regression: a name FAT cannot hold, or a boot partition's own name, was written to the stick.
/// Owner: adapter
#[test]
fn the_elevated_writer_takes_the_data_partitions_name_as_fat_writes_it() {
    let named = Elevated {
        pipe: PIPE.into(),
        order: WriteOrder {
            clear_first: false,
            name: Some(t("MY STICK")),
            ..order(
                Source::Found {
                    path: t(r"D:\Downloads\faraday-stick-0.3.0-x86_64-uefi.img.xz"),
                    xz_sha256: t(SUM),
                    img_sha256: t(SUM),
                },
                "GGG444",
                Mode::Whole,
            )
        },
        image_size: None,
    };
    let good = named.args();
    assert_eq!(Elevated::parse(&split(&command_line(&good))), Ok(named));
    let with = |value: &str| {
        let mut a = good.clone();
        let i = a.iter().position(|k| k == "--name").expect("key");
        a[i + 1] = value.to_string();
        a
    };
    for name in [
        "my stick",
        "EFI",
        "bootfs",
        "FARADAYBOOT",
        "TWELVE CHARS",
        "A:B",
        "",
        " A",
    ] {
        assert!(Elevated::parse(&with(name)).is_err(), "{name} was taken");
    }
}

/// The reasons a stick's own IDs bring (`docs/STICK-IDENTITY.md` §4).
fn id_reasons() -> Vec<Reason> {
    let mut v: Vec<Reason> = [
        StickFault::BootPlace,
        StickFault::DataPlace,
        StickFault::CardLayout,
        StickFault::NoSerial,
        StickFault::BackupTable,
        StickFault::Name,
    ]
    .map(Reason::NotStickImage)
    .into();
    v.push(Reason::Random(t("words\twith a tab")));
    v.push(Reason::BackSum {
        device: t("Disk 2"),
        sha256: t(SUM),
    });
    v.push(Reason::BootSum { sha256: t(SUM) });
    v.push(Reason::SectorSize {
        device: t("Disk 2"),
        sector: 4096,
    });
    v
}

fn every_reason() -> Vec<Reason> {
    let s = || t("words\twith a tab\\ and\nlines");
    vec![
        Reason::NoWriter,
        Reason::NotCarried,
        Reason::Changed {
            device: t("Disk 2"),
            serial: t(""),
            size: 7,
        },
        Reason::InUse(InUse::Mounted(s())),
        Reason::InUse(InUse::Swap),
        Reason::InUse(InUse::System),
        Reason::InUse(InUse::Held),
        Reason::InUse(InUse::Unchecked),
        Reason::BootOnly,
        Reason::TooSmall { disk: 1, image: 2 },
        Reason::PayloadSum,
        Reason::ImageChanged {
            path: s(),
            sha256: t(SUM),
        },
        Reason::Gone,
        Reason::Bus(s()),
        Reason::Unmounting(s()),
        Reason::OpenWrite(s()),
        Reason::OpenRead(s()),
        Reason::Device {
            device: s(),
            detail: s(),
        },
        Reason::Flush {
            device: s(),
            detail: s(),
        },
        Reason::NotStick {
            device: t("Disk 2"),
            fault: StickFault::BootSmall { boot: 3, image: 4 },
        },
        Reason::NotStick {
            device: t("Disk 2"),
            fault: StickFault::Reading(s()),
        },
        Reason::NotStickImage(StickFault::Partitions(3)),
        Reason::BootLarger { image: 5, stick: 6 },
        Reason::BootLabel,
        Reason::BootShort,
        Reason::TableChanged(s()),
        Reason::ReadingTable(s()),
        Reason::BackEnds { device: s(), at: 8 },
        Reason::BackDiffers { device: s(), at: 9 },
        Reason::BackFailed {
            device: s(),
            detail: s(),
        },
        Reason::SourceRead(s()),
        Reason::WriteFailed(s()),
        Reason::PayloadChanged,
        Reason::Damaged(s()),
        Reason::Longer(10),
        Reason::Shorter {
            expected: 11,
            actual: 12,
        },
        Reason::WrongSum(t(SUM)),
        Reason::NoHome,
        Reason::File {
            path: s(),
            detail: s(),
        },
        Reason::InTheWay { path: s() },
        Reason::Start {
            path: s(),
            detail: s(),
        },
        Reason::Restart(s()),
        Reason::Missing(s()),
        Reason::BootEntry(s()),
        Reason::NoStick,
        Reason::SameBuild,
        Reason::Declined,
        Reason::Unsupported,
        Reason::BootFileOther,
        Reason::NotJudged,
        Reason::BootFileUnsigned,
        Reason::BootFileBroken,
        Reason::BootFileNotRead,
        Reason::BootFileLayout,
        Reason::BootFileRead(s()),
        Reason::BootFileChanged(s()),
        Reason::BootFileLarge(s()),
    ]
    .into_iter()
    .chain(id_reasons())
    .chain(
        pipe::RELEASE_FAULTS
            .iter()
            .map(|(_, f)| Reason::ReleaseBootFile(f.clone())),
    )
    .collect()
}

/// Invariant: Progress, the stick's version and every reason a write failed reach the window as the elevated copy sent them, and a line it did not send is refused.
/// Regression: a failure was shown with another reason, or a malformed line was taken as a finished write.
/// Owner: adapter
#[test]
fn what_the_elevated_writer_reports_reaches_the_window_as_it_was_sent() {
    let mut sent = vec![
        Message::Progress {
            stage: WriteStage::Writing,
            done: 1 << 20,
            total: IMAGE,
        },
        Message::Progress {
            stage: WriteStage::ReadingBack,
            done: IMAGE,
            total: IMAGE,
        },
        Message::Done(Ok(())),
        Message::Release(Some("6.6.84-faraday-0.2.0+0123456789ab.test".into()), None),
        Message::Release(
            Some("6.6.84-faraday-0.2.0+0123456789ab.test".into()),
            Some("ab".repeat(32)),
        ),
        Message::Release(None, None),
        Message::Signed(true),
        Message::Signed(false),
    ];
    sent.extend(every_reason().into_iter().map(|r| Message::Done(Err(r))));
    let bytes: String = sent.iter().map(Message::encode).collect();
    let mut r = Cursor::new(bytes.into_bytes());
    let mut got = Vec::new();
    while let Some(m) = pipe::next(&mut r) {
        got.push(m.expect("a message"));
    }
    assert_eq!(got, sent);
    // Anything else ends the conversation with an error, not a guess.
    for bad in [
        "progress\twriting\t1\n",
        "progress\tsideways\t1\t2\n",
        "failed\tNoSuchReason\n",
        "failed\tTooSmall\t1\t2\t3\n",
        "failed\tWriteFailed\tbad \\x escape\n",
        "ok\textra\n",
        "release\ta\tb\tc\n",
        "signed\tmaybe\n",
        "signed\n",
        "signed\tyes\textra\n",
        "ok",
    ] {
        let mut r = Cursor::new(bad.as_bytes().to_vec());
        assert!(
            matches!(pipe::next(&mut r), Some(Err(_))),
            "{bad:?} was taken"
        );
    }
    let long = format!("failed WriteFailed\t{}\n", "x".repeat(pipe::MAX_LINE));
    assert!(matches!(
        pipe::next(&mut Cursor::new(long.into_bytes())),
        Some(Err(_))
    ));
}

/// Invariant: A stick's boot partition is judged by the person's signature only against a release's sum that differs.
/// Regression: Keep data's version read waited for a judgement it had no release for (main 0e7f27169).
/// Owner: adapter
#[test]
fn a_stick_read_with_no_boot_sum_to_judge_by_is_answered_with_no_judgement() {
    let sum = "a".repeat(64);
    let other = "b".repeat(64);
    // No release sum to judge by: no judgement, the person's signature is
    // never asked about.
    assert_eq!(judgement(Some(&sum), None, || panic!("asked")), None);
    // The release's own sum: nothing to add.
    assert_eq!(
        judgement(Some(&sum), Some(&sum.to_uppercase()), || panic!("asked")),
        None
    );
    // A stick whose sum could not be read.
    assert_eq!(judgement(None, Some(&sum), || panic!("asked")), None);
    // Another sum: judged by the signature.
    assert_eq!(judgement(Some(&sum), Some(&other), || true), Some(true));
    assert_eq!(judgement(Some(&sum), Some(&other), || false), Some(false));
}
