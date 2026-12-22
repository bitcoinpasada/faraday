//! A stick made for its size and a Pi card with its own IDs
//! (`docs/STICK-IDENTITY.md` §4.2), written to sparse files and read by
//! tools Faraday did not write: `sgdisk` and `sfdisk` (util-linux) read
//! the tables, `blkid` the FAT serials and labels, `fsck.fat` the data
//! partition. The source images are made by `sfdisk` and `mkfs.fat`. A
//! machine without the tools skips.

use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use faraday_boot::layout::{BOOT_SECTORS, BOOT_START, DATA_START, Span, is_stick, last_usable};
use faraday_boot::table::{Card, IMAGE_HEAD, Ids, TableError, stick};
use faraday_crypto::crc32;
use faraday_fat::Region;

const SECTOR: u64 = 512;
const ESP: &str = "C12A7328-F81F-11D2-BA4B-00A0C93EC93B";
const BASIC: &str = "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7";

/// The IDs drawn from a source that gives 0, 1, 2, ... in turn, and how
/// the tools print them: the disk GUID, the boot and data partitions'
/// GUIDs, the data serial and the card's disk signature.
const DISK_GUID: &str = "03020100-0504-4706-8809-0A0B0C0D0E0F";
const BOOT_GUID: &str = "13121110-1514-4716-9819-1A1B1C1D1E1F";
const DATA_GUID: &str = "23222120-2524-4726-A829-2A2B2C2D2E2F";
const DATA_SERIAL: &str = "3332-3130";
const SIGNATURE: &str = "0x37363534";

fn counting_ids() -> Ids {
    let mut next = 0u8;
    Ids::draw(&mut |buf: &mut [u8]| {
        for b in buf {
            *b = next;
            next += 1;
        }
    })
}

fn tool(name: &str) -> PathBuf {
    ["/usr/sbin", "/sbin", "/usr/bin"]
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// Every tool a test reads or makes its inputs with.
const ALL: [&str; 5] = ["sgdisk", "sfdisk", "blkid", "mkfs.fat", "fsck.fat"];

fn have_tools(tools: &[&str]) -> bool {
    let missing: Vec<&str> = tools
        .iter()
        .copied()
        .filter(|t| Command::new(tool(t)).arg("--version").output().is_err())
        .collect();
    if !missing.is_empty() {
        let why = format!("{missing:?} not installed (gdisk, util-linux, dosfstools)");
        faraday_test_support::skip("JUDGES", &why);
    }
    missing.is_empty()
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("faraday-table-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

/// Runs a tool; its status and what it printed on both streams.
fn run(name: &str, args: &[&str], stdin: Option<&str>) -> (bool, String) {
    use std::io::Write;
    let mut cmd = Command::new(tool(name));
    cmd.args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    if let Some(text) = stdin {
        input.write_all(text.as_bytes()).unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text)
}

fn sparse(path: &Path, sectors: u64) -> std::fs::File {
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(path)
        .unwrap();
    f.set_len(sectors * SECTOR).unwrap();
    f
}

/// A stick image as the image build makes one (genimage's layout,
/// first usable sector 34): the EFI system partition of `boot` sectors at
/// 2048, bootable, and the basic data partition of 128 MiB at 133120,
/// with marks in the boot partition's first and last sectors.
fn stick_image(dir: &Path, boot: u64) -> PathBuf {
    let path = dir.join("image");
    let f = sparse(&path, 397_312);
    let script = format!(
        "label: gpt\nfirst-lba: 34\nunit: sectors\n\
         start=2048, size={boot}, type={ESP}, name=\"EFI system partition\", attrs=\"LegacyBIOSBootable\"\n\
         start=133120, size=262144, type={BASIC}, name=\"Basic data partition\"\n"
    );
    let (ok, out) = run("sfdisk", &["-q", path.to_str().unwrap()], Some(&script));
    assert!(ok, "{out}");
    f.write_all_at(b"the boot partition's first sector", BOOT_START * SECTOR)
        .unwrap();
    f.write_all_at(
        b"the boot partition's last sector",
        (BOOT_START + BOOT_SECTORS - 1) * SECTOR,
    )
    .unwrap();
    path
}

fn head(image: &Path, len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    std::fs::File::open(image)
        .unwrap()
        .read_exact_at(&mut buf, 0)
        .unwrap();
    buf
}

/// Writes `regions` to `disk`, the zeros too unless `fresh` (a new
/// sparse file holds them already).
fn put(disk: &std::fs::File, regions: &[Region], fresh: bool) {
    for r in regions {
        match r {
            Region::Bytes { at, data } => disk.write_all_at(data, *at).unwrap(),
            Region::Zeros { at, len } if !fresh => {
                let zeros = vec![0u8; 1 << 20];
                let mut done = 0;
                while done < *len {
                    let n = (*len - done).min(zeros.len() as u64);
                    disk.write_all_at(&zeros[..n as usize], at + done).unwrap();
                    done += n;
                }
            }
            Region::Zeros { .. } => {}
        }
    }
}

/// Copies `span`'s sectors from `from` to the same sectors of `to`.
fn copy_span(from: &Path, to: &std::fs::File, span: Span) {
    let mut buf = vec![0u8; (span.size * SECTOR) as usize];
    std::fs::File::open(from)
        .unwrap()
        .read_exact_at(&mut buf, span.start * SECTOR)
        .unwrap();
    to.write_all_at(&buf, span.start * SECTOR).unwrap();
}

/// Copies `sectors` sectors of `disk` from `start` to a file of their
/// own, leaving all-zero stretches as holes.
fn extract(disk: &Path, start: u64, sectors: u64, to: &Path) {
    let from = std::fs::File::open(disk).unwrap();
    let out = sparse(to, sectors);
    let mut buf = vec![0u8; 1 << 20];
    let zeros = vec![0u8; 1 << 20];
    let len = sectors * SECTOR;
    let mut at = 0;
    while at < len {
        let n = (len - at).min(buf.len() as u64) as usize;
        from.read_exact_at(&mut buf[..n], start * SECTOR + at)
            .unwrap();
        if buf[..n] != zeros[..n] {
            out.write_all_at(&buf[..n], at).unwrap();
        }
        at += n as u64;
    }
}

/// `sfdisk --dump`'s partition lines as (start, size, the rest).
fn partitions(dump: &str) -> Vec<(u64, u64, String)> {
    dump.lines()
        .filter(|l| l.contains(" : start="))
        .map(|l| {
            let field = |name: &str| -> u64 {
                let from = l.find(name).unwrap() + name.len();
                l[from..]
                    .trim_start()
                    .split(',')
                    .next()
                    .unwrap()
                    .trim()
                    .parse()
                    .unwrap()
            };
            (field("start="), field("size="), l.to_string())
        })
        .collect()
}

/// A 1 MiB stretch of `0xA5` at each of `sectors`: what a stick held
/// before.
fn used_before(disk: &std::fs::File, sectors: &[u64]) {
    for &s in sectors {
        disk.write_all_at(&[0xA5; 1 << 20], s * SECTOR).unwrap();
    }
}

/// A used 512 MiB stick made from a stick image: its path, its image's
/// path and the size in sectors.
fn made_stick(dir: &Path) -> (PathBuf, PathBuf, u64) {
    let sectors = 1_048_576;
    let (path, image) = made_stick_of(dir, sectors);
    (path, image, sectors)
}

/// A used stick of `sectors` sectors made from a stick image: its path
/// and its image's path.
fn made_stick_of(dir: &Path, sectors: u64) -> (PathBuf, PathBuf) {
    let image = stick_image(dir, BOOT_SECTORS);
    let path = dir.join(format!("stick-{sectors}"));
    let disk = sparse(&path, sectors);
    used_before(&disk, &[0, DATA_START, DATA_START + 4096, sectors - 2048]);
    let made = stick(
        &head(&image, IMAGE_HEAD),
        sectors,
        &counting_ids(),
        Some(*b"SAVINGS    "),
    )
    .unwrap();
    put(&disk, &made.regions, false);
    copy_span(&image, &disk, made.boot);
    (path, image)
}

/// The smallest disk with room for the data partition's 128 MiB: its
/// last usable sector, 34 before the end, is the partition's last.
const LEAST: u64 = DATA_START + 262_144 + 33;

/// The protective MBR's entry `sgdisk -o` writes on an empty disk of
/// `sectors` sectors, and the one on `disk`. `sgdisk` waits a second after
/// it writes, so a test takes over a second for each size it asks about.
fn protective_entries(dir: &Path, sectors: u64, disk: &Path) -> ([u8; 16], [u8; 16]) {
    let blank = dir.join(format!("blank-{sectors}"));
    sparse(&blank, sectors);
    let (ok, out) = run("sgdisk", &["-o", blank.to_str().unwrap()], None);
    assert!(ok, "{out}");
    let entry = |p: &Path| {
        let mut e = [0u8; 16];
        std::fs::File::open(p)
            .unwrap()
            .read_exact_at(&mut e, 446)
            .unwrap();
        e
    };
    (entry(&blank), entry(disk))
}

/// Invariant: The smallest stick, with room for the data partition's 128 MiB and no more, and a stick of an odd number of sectors are made whole: a clean table with the protective MBR sgdisk itself writes, and a clean FAT32 data partition.
/// Regression: The floor set a sector high or low, a place or a CHS worked out wrong for a size that is not a round number.
/// Owner: domain
#[test]
fn the_smallest_stick_and_an_odd_size_are_made_whole() {
    if !have_tools(&ALL) {
        return;
    }
    let dir = scratch("sizes");
    for sectors in [LEAST, 1_000_001] {
        let (disk, _) = made_stick_of(&dir.0, sectors);
        let path = disk.to_str().unwrap();
        let (ok, out) = run("sgdisk", &["-v", path], None);
        assert!(ok && out.contains("No problems found"), "{sectors}: {out}");
        let (ok, out) = run("sfdisk", &["--verify", path], None);
        assert!(ok, "{sectors}: {out}");
        let (want, got) = protective_entries(&dir.0, sectors, &disk);
        assert_eq!(got, want, "{sectors}: the protective MBR's entry");
        let (ok, dump) = run("sfdisk", &["--dump", path], None);
        assert!(ok, "{dump}");
        let parts = partitions(&dump);
        assert_eq!(parts[1].0 + parts[1].1 - 1, last_usable(sectors), "{dump}");
        let volume = dir.0.join(format!("data-{sectors}"));
        extract(
            &disk,
            DATA_START,
            last_usable(sectors) + 1 - DATA_START,
            &volume,
        );
        let (ok, out) = run("fsck.fat", &["-n", volume.to_str().unwrap()], None);
        assert!(
            ok && out.lines().count() == 2,
            "{sectors}: fsck.fat found something: {out}"
        );
    }
}

/// Invariant: A stick made for its size has disk and partition GUIDs of its own, and keeps the image's partition types, names and attributes, as sfdisk reads them.
/// Regression: A GUID is written in the wrong byte order or over the image's type, so Windows or the firmware does not know the partition.
/// Owner: domain
#[test]
fn a_stick_has_its_own_ids_and_the_images_partitions() {
    if !have_tools(&ALL) {
        return;
    }
    let dir = scratch("stick");
    let (disk, _, sectors) = made_stick(&dir.0);
    let (ok, dump) = run("sfdisk", &["--dump", disk.to_str().unwrap()], None);
    assert!(ok, "{dump}");
    let last = last_usable(sectors);
    assert!(dump.contains(&format!("label-id: {DISK_GUID}\n")), "{dump}");
    let parts = partitions(&dump);
    let spans: Vec<Span> = parts
        .iter()
        .map(|p| Span {
            start: p.0,
            size: p.1,
        })
        .collect();
    assert!(is_stick(&spans, last), "{dump}");
    let (boot, data) = (&parts[0].2, &parts[1].2);
    for (line, want) in [
        (boot, format!("type={ESP}")),
        (boot, format!("uuid={BOOT_GUID}")),
        (boot, "name=\"EFI system partition\"".into()),
        (boot, "attrs=\"LegacyBIOSBootable\"".into()),
        (data, format!("type={BASIC}")),
        (data, format!("uuid={DATA_GUID}")),
        (data, "name=\"Basic data partition\"".into()),
    ] {
        assert!(line.contains(&want), "{want} in {line}");
    }
}

/// Invariant: A stick made for its size holds the release image's boot partition byte for byte, zeros before it, and a FAT32 data partition with the stick's own serial and the person's name, whatever the stick held before.
/// Regression: The boot partition shifted or overwritten by a region, or the gap before the boot partition left with what a used stick held.
/// Owner: domain
#[test]
fn a_stick_holds_the_release_boot_partition_and_a_named_data_partition() {
    if !have_tools(&ALL) {
        return;
    }
    let dir = scratch("parts");
    let (disk, image, _) = made_stick(&dir.0);

    let mut was = vec![0u8; (BOOT_SECTORS * SECTOR) as usize];
    let mut now = was.clone();
    std::fs::File::open(&image)
        .unwrap()
        .read_exact_at(&mut was, BOOT_START * SECTOR)
        .unwrap();
    let file = std::fs::File::open(&disk).unwrap();
    file.read_exact_at(&mut now, BOOT_START * SECTOR).unwrap();
    assert!(was == now, "the boot partition is not the image's");
    assert!(was.windows(9).any(|w| w == b"the boot "));

    let mut gap = vec![0u8; ((BOOT_START - 34) * SECTOR) as usize];
    file.read_exact_at(&mut gap, 34 * SECTOR).unwrap();
    assert!(
        gap.iter().all(|&b| b == 0),
        "sectors 34 to 2047 are not zeros"
    );

    let disk = disk.to_str().unwrap();
    let offset = (DATA_START * SECTOR).to_string();
    let (ok, out) = run("blkid", &["-p", "-O", &offset, "-o", "export", disk], None);
    assert!(ok, "{out}");
    for want in [
        "TYPE=vfat",
        "VERSION=FAT32",
        &format!("UUID={DATA_SERIAL}"),
        "LABEL=SAVINGS",
    ] {
        assert!(out.lines().any(|l| l == want), "{want} in {out}");
    }
}

/// Invariant: A stick over 2 TiB gets a protective MBR covering as much of it as an MBR can count, and a whole GPT with its data partition running to the last usable sector.
/// Regression: The protective MBR's sector count taken as the disk's size and cut short or wrapped past 32 bits.
/// Owner: domain
#[test]
fn a_stick_over_2_tib_is_made_for_its_size_too() {
    if !have_tools(&ALL) {
        return;
    }
    let dir = scratch("large");
    let image = stick_image(&dir.0, BOOT_SECTORS);
    let sectors = (3u64 << 40) / SECTOR;
    let path = dir.0.join("stick");
    let disk = sparse(&path, sectors);
    let made = stick(&head(&image, IMAGE_HEAD), sectors, &counting_ids(), None).unwrap();
    put(&disk, &made.regions, true);
    drop(disk);
    let (want, got) = protective_entries(&dir.0, sectors, &path);
    assert_eq!(got, want, "the protective MBR's entry");
    let path = path.to_str().unwrap();

    let (ok, out) = run("sgdisk", &["-v", path], None);
    assert!(ok && out.contains("No problems found"), "{out}");
    let (ok, dump) = run("sfdisk", &["--dump", "--label-nested", "dos", path], None);
    assert!(ok, "{dump}");
    let mbr = partitions(&dump);
    assert_eq!(mbr.len(), 1, "{dump}");
    assert_eq!((mbr[0].0, mbr[0].1), (1, u64::from(u32::MAX)), "{dump}");
    assert!(mbr[0].2.contains("type=ee"), "{dump}");
    let (ok, dump) = run("sfdisk", &["--dump", path], None);
    assert!(ok, "{dump}");
    let last = last_usable(sectors);
    let parts = partitions(&dump);
    assert_eq!(parts[1].0 + parts[1].1 - 1, last, "{dump}");
}

/// A Pi card image as the image build makes one: an MBR with two FAT
/// partitions of 64 MiB and 128 MiB, 4 MiB aligned, the boot partition
/// FAT16 with serial 0102-0304 and the data partition FAT32 with serial
/// 0A0B-0C0D.
fn card_image(dir: &Path) -> PathBuf {
    let path = dir.join("card");
    sparse(&path, 401_408);
    let p = path.to_str().unwrap();
    let script = "label: dos\nlabel-id: 0x11111111\n\
                  start=8192, size=131072, type=c, bootable\n\
                  start=139264, size=262144, type=c\n";
    let (ok, out) = run("sfdisk", &["-q", p], Some(script));
    assert!(ok, "{out}");
    for args in [
        [
            "-F", "16", "-n", "bootfs", "-i", "01020304", "--offset", "8192", p, "65536",
        ],
        [
            "-F", "32", "-s", "2", "-i", "0A0B0C0D", "--offset", "139264", p, "131072",
        ],
    ] {
        let (ok, out) = run("mkfs.fat", &args, None);
        assert!(ok, "{out}");
    }
    path
}

/// Invariant: A Pi card is the release image with its own MBR disk signature and its own data partition serial, in the boot sector and its FAT32 backup alike; the boot partition keeps the release's serial.
/// Regression: The signature or serial written at the wrong offset, the backup boot sector left with the release's serial, or the boot partition given a new serial.
/// Owner: domain
#[test]
fn a_pi_card_gets_its_own_disk_signature_and_data_serial() {
    if !have_tools(&ALL) {
        return;
    }
    let dir = scratch("card");
    let image = card_image(&dir.0);
    let first = head(&image, 512);
    let card = Card::read(&first).unwrap();
    let mut boot_sector = vec![0u8; 512];
    std::fs::File::open(&image)
        .unwrap()
        .read_exact_at(&mut boot_sector, card.data_at())
        .unwrap();
    let patches = card.patches(&boot_sector, &counting_ids()).unwrap();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&image)
        .unwrap();
    put(&file, &patches, true);
    let p = image.to_str().unwrap();

    let (ok, dump) = run("sfdisk", &["--dump", p], None);
    assert!(ok, "{dump}");
    assert!(dump.contains(&format!("label-id: {SIGNATURE}\n")), "{dump}");
    let uuid = |sector: u64| {
        let (ok, out) = run(
            "blkid",
            &[
                "-p",
                "-O",
                &(sector * SECTOR).to_string(),
                "-o",
                "export",
                p,
            ],
            None,
        );
        assert!(ok, "{out}");
        out
    };
    let data = uuid(139_264);
    assert!(
        data.lines().any(|l| l == format!("UUID={DATA_SERIAL}")),
        "{data}"
    );
    let boot = uuid(8192);
    assert!(boot.lines().any(|l| l == "UUID=0102-0304"), "{boot}");

    let volume = dir.0.join("data");
    extract(&image, 139_264, 262_144, &volume);
    let (ok, out) = run("fsck.fat", &["-n", volume.to_str().unwrap()], None);
    assert!(
        ok && out.lines().count() == 2,
        "fsck.fat found something: {out}"
    );
}

/// Invariant: A stick is made only from a whole stick image of Faraday's layout and only on a disk with room for the data partition's 128 MiB and a size a byte offset can number, and a card's IDs only from a card image of the card's layout.
/// Regression: An image with a damaged table, partitions of another type or number, a 48 MiB boot partition from before F80, a card image, a disk too small, or a disk size so large its offsets wrap, made into a stick with a table that does not fit.
/// Owner: domain
#[test]
fn what_is_not_a_stick_or_card_is_refused() {
    if !have_tools(&["sfdisk", "mkfs.fat"]) {
        return;
    }
    let dir = scratch("refused");
    let ids = counting_ids();
    let image = head(&stick_image(&dir.0, BOOT_SECTORS), IMAGE_HEAD);
    let least = LEAST;
    assert!(stick(&image, least, &ids, None).is_ok());
    assert_eq!(
        stick(&image, least - 1, &ids, None),
        Err(TableError::DiskTooSmall)
    );
    // A size whose last sector's byte offset does not fit in 64 bits.
    for huge in [(1u64 << 55) + 100, u64::MAX] {
        assert_eq!(
            stick(&image, huge, &ids, None),
            Err(TableError::DiskTooLarge)
        );
    }
    let refused = |table: &[u8], name: &str| {
        assert_eq!(
            stick(table, least, &ids, None),
            Err(TableError::NotStickImage),
            "{name}"
        );
    };
    // A byte changed that a CRC covers, and the CRC not worked out again.
    for (name, at) in [("the header", 512 + 56), ("an entry", 1024 + 56)] {
        let mut damaged = image.clone();
        damaged[at] ^= 1;
        refused(&damaged, name);
    }
    // Whole tables of another layout: every CRC holds.
    let whole = |change: &dyn Fn(&mut [u8])| {
        let mut t = image.clone();
        change(&mut t);
        let entries = crc32(&t[1024..]).to_le_bytes();
        t[512 + 88..512 + 92].copy_from_slice(&entries);
        t[512 + 16..512 + 20].fill(0);
        let header = crc32(&t[512..512 + 92]).to_le_bytes();
        t[512 + 16..512 + 20].copy_from_slice(&header);
        t
    };
    assert!(stick(&whole(&|_| {}), least, &ids, None).is_ok());
    refused(
        &whole(&|t| t[1024] ^= 1),
        "a boot partition of another type",
    );
    refused(
        &whole(&|t| t[1024 + 128] ^= 1),
        "a data partition of another type",
    );
    refused(&whole(&|t| t[1024 + 256] = 1), "a third partition");
    refused(&whole(&|t| t[512 + 80] = 64), "a table of 64 entries");
    let old = head(&stick_image(&dir.0, 98_304), IMAGE_HEAD);
    refused(&old, "a 48 MiB boot partition");
    let card = head(&card_image(&dir.0), IMAGE_HEAD);
    refused(&card, "a card image");
    assert_eq!(Card::read(&image[..512]), Err(TableError::NotCardImage));
    let read = Card::read(&card[..512]).unwrap();
    // A data partition that holds no FAT, and one the table says is Linux's.
    assert_eq!(read.patches(&[0; 512], &ids), Err(TableError::NoSerial));
    let mut linux = card[..512].to_vec();
    linux[446 + 16 + 4] = 0x83;
    assert_eq!(Card::read(&linux), Err(TableError::NotCardImage));
}
