//! The writer against regular files holding images, as
//! `faraday/image/stick-boot.sh` allows: what a person sees is what is
//! on the stick afterwards, and nothing when a check refuses.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::gpt;
use crate::image::Image;
use crate::writer::{self, Device, Identity, Job, ReadBack};
use faraday_port::Text;
use faraday_port::system::{Mode, Reason, Source as Confirmed, StickFault, WriteOrder, WriteStage};

use super::sticks::{
    self, BASIC, BOOT_FIRST, DATA_FIRST, DATA_SECTORS, ESP, FILES, IDS, IMAGE, NAMES, SECTOR,
    STICK, Sparse, boot_range, card_image, read, stick, stick_image, stick_with, unchanged,
    untouched_outside,
};

const XZ: &[u8] = include_bytes!("../../../../core/faraday-payload/tests/vectors/fixture.img.xz");
const XZ_SHA: &str = "d7e055e6f9f0d8a3c019d1e6b272b793dd607c3929a2a8f922cee3a5eae71c4f";
const IMG_SHA: &str = "c3a69d3c8e5599d5dc08dc6780f76b30a8e4d53082a85d40c6cd2effd28dfb0c";
const IMG_SIZE: usize = 39_936;
const NAME: &str = "faraday-stick-0.2.0-x86_64-uefi.img.xz";

/// The image inside `fixture.img.xz`, made again as its README says.
fn fixture_img() -> Vec<u8> {
    (0u64..1024)
        .flat_map(|i| {
            format!(
                "{i:05} {:0>8x} faraday payload fixture\n",
                (i * 2_654_435_761) % 4_294_967_296
            )
            .into_bytes()
        })
        .collect()
}

pub(crate) fn tmp(name: &str) -> PathBuf {
    super::scratch::root().join(format!("starter-writer-{name}"))
}

/// A disk that is a regular file, as confirmed or as it is now.
pub(crate) struct FileDisk {
    path: PathBuf,
    now: Identity,
    pub(crate) calls: Vec<&'static str>,
    /// Its blocks, when it is a raw disk that takes whole blocks only:
    /// then it is written straight to the disk too (`O_DIRECT`), which
    /// refuses an unaligned offset or length.
    raw: Option<u64>,
    /// Its logical sector size.
    sector: u64,
    /// What the disk is once it is open, when it is not what it was:
    /// another stick swapped in between the check and the open.
    after_open: Option<Identity>,
    /// A byte of the disk to change before it is read back: a disk that
    /// reads back what it was not given.
    flip_on_read: Option<u64>,
    /// Whether the table goes on last, as on Windows.
    pub(crate) table_last: bool,
    /// What the disk is at the second open, when it is not what it was.
    at_second_open: Option<Identity>,
    /// A byte the system changes once a table is on the disk: a system
    /// that mounts a new table's volumes as soon as it finds them and
    /// writes to them, as Windows may.
    pub(crate) mounts_at: Option<u64>,
    /// The system error each read back ends with in turn, part way through the disk; none once
    /// they are used up.
    back_fails: VecDeque<i32>,
}

/// A disk whose reads fail with `error` from `at` on.
struct Failing {
    file: File,
    at: u64,
    error: i32,
}

impl Read for Failing {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.file.stream_position()? >= self.at {
            return Err(std::io::Error::from_raw_os_error(self.error));
        }
        self.file.read(buf)
    }
}

impl Seek for Failing {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

impl FileDisk {
    pub(crate) fn new(path: &Path) -> FileDisk {
        FileDisk {
            path: path.to_path_buf(),
            now: Identity {
                device: Text::of(&path.display().to_string()),
                serial: Text::of("SERIAL1"),
                size: std::fs::metadata(path).expect("there").len(),
                in_use: None,
            },
            calls: Vec::new(),
            raw: None,
            sector: 512,
            after_open: None,
            flip_on_read: None,
            table_last: false,
            at_second_open: None,
            mounts_at: None,
            back_fails: VecDeque::new(),
        }
    }

    /// The order a person confirmed for this disk as it was then.
    pub(crate) fn order(&self, source: Confirmed, mode: Mode) -> WriteOrder {
        WriteOrder {
            clear_first: false,
            source,
            disk: Text::of("/org/freedesktop/UDisks2/block_devices/sdx"),
            device: self.now.device.clone(),
            serial: self.now.serial.clone(),
            size: self.now.size,
            mode,
            boot_file: None,
            name: None,
        }
    }
}

impl Device for FileDisk {
    fn identity(&mut self) -> Result<Identity, Reason> {
        self.calls.push("identity");
        Ok(self.now.clone())
    }
    fn unmount(&mut self) -> Result<(), Reason> {
        self.calls.push("unmount");
        Ok(())
    }
    fn open_write(&mut self) -> Result<File, Reason> {
        if self.calls.contains(&"open_write")
            && let Some(now) = self.at_second_open.take()
        {
            self.now = now;
        }
        self.calls.push("open_write");
        if let Some(now) = self.after_open.take() {
            self.now = now;
        }
        use std::os::unix::fs::OpenOptionsExt;
        const O_DIRECT: i32 = 0o40_000;
        OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(if self.raw.is_some() { O_DIRECT } else { 0 })
            .open(&self.path)
            .map_err(|e| Reason::OpenWrite(Text::of(&e.to_string())))
    }
    fn block(&mut self) -> u64 {
        self.raw.unwrap_or(512)
    }
    fn sector(&mut self) -> u64 {
        self.sector
    }
    fn table_last(&mut self) -> bool {
        self.table_last
    }
    fn open_read(&mut self) -> Result<File, Reason> {
        self.calls.push("open_read");
        if self.mounts_at.is_some() && read(&self.path, 510, 2) == [0x55, 0xAA] {
            self.flip_on_read = self.mounts_at.take();
        }
        if let Some(at) = self.flip_on_read.take() {
            use std::os::unix::fs::FileExt;
            let f = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.path)
                .map_err(|e| Reason::OpenRead(Text::of(&e.to_string())))?;
            let mut b = [0u8];
            f.read_exact_at(&mut b, at)
                .and_then(|()| f.write_all_at(&[b[0] ^ 1], at))
                .map_err(|e| Reason::OpenRead(Text::of(&e.to_string())))?;
        }
        // As udisks2 hands it back: a read straight from the disk
        // (`O_DIRECT`), which refuses an unaligned offset, length or
        // buffer, as a real stick does.
        use std::os::unix::fs::OpenOptionsExt;
        const O_DIRECT: i32 = 0o40_000;
        OpenOptions::new()
            .read(true)
            .custom_flags(O_DIRECT)
            .open(&self.path)
            .map_err(|e| Reason::OpenRead(Text::of(&e.to_string())))
    }
    fn open_back(&mut self) -> Result<Box<dyn ReadBack>, Reason> {
        let file = self.open_read()?;
        Ok(match self.back_fails.pop_front() {
            None => Box::new(file),
            Some(error) => Box::new(Failing {
                file,
                at: BOOT_FIRST * SECTOR,
                error,
            }),
        })
    }
    fn rescan(&mut self) -> Result<(), Reason> {
        self.calls.push("rescan");
        Ok(())
    }
}

/// The fixture image as a release image found in a folder: its `.xz`
/// on disk and its line in the release's list, and the order's source
/// for it.
fn fixture() -> (Job, Confirmed) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let path = tmp(&format!(
        "fixture-{}-{}.img.xz",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, XZ).expect("the found file");
    let file = faraday_payload::PayloadFile {
        name: NAME.to_string(),
        sha256: faraday_payload::Sha256Sum::from_hex(XZ_SHA).expect("a sum"),
        inner_name: NAME.trim_end_matches(".xz").to_string(),
        inner_sha256: faraday_payload::Sha256Sum::from_hex(IMG_SHA).expect("a sum"),
        inner_size: IMG_SIZE as u64,
        build_id: "0.2.0+0123456789ab".to_string(),
        boot_sha256: faraday_payload::Sha256Sum::from_hex(IMG_SHA),
    };
    let source = Confirmed::Found {
        path: Text::of(&path.display().to_string()),
        xz_sha256: Text::of(XZ_SHA),
        img_sha256: Text::of(IMG_SHA),
    };
    (Job::Found { file, path }, source)
}

/// `image` as a release's stick image found in a folder, and the order's
/// source for it.
pub(crate) fn release_image(image: &Sparse) -> (Job, Confirmed) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let name = format!(
        "release-image-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    );
    let (job, source, _) = found_job(&name, image);
    (job, source)
}

/// `image` as a developer's image file, hashed as `--image` hashes it,
/// and the order's source for it.
pub(crate) fn image_job(name: &str, image: &Sparse) -> (Image, Confirmed) {
    let path = tmp(name);
    image.write(&path);
    let image = Image::hash(&path).expect("hashed");
    let source = Confirmed::Image {
        path: Text::of(&image.path.display().to_string()),
        sha256: Text::of(&image.sum.sha256.to_string()),
    };
    (image, source)
}

/// A disk of `len` bytes at `name`, holding `disk`.
pub(crate) fn disk_file(name: &str, disk: &Sparse) -> PathBuf {
    let path = tmp(name);
    disk.write(&path);
    path
}

pub(crate) fn run(
    order: &WriteOrder,
    job: &Job,
    disk: &mut FileDisk,
) -> (Result<(), Reason>, Vec<WriteStage>) {
    let mut stages = Vec::new();
    // The window reads the boot file the order names and the writer is
    // handed its bytes.
    let signed = order
        .boot_file
        .as_ref()
        .map(|f| std::fs::read(f.path.as_str()).expect("the boot file"));
    let r = writer::write(
        order,
        signed.as_deref(),
        job.source(),
        disk,
        &mut |stage, done, total| {
            assert!(done <= total);
            if stages.last() != Some(&stage) {
                stages.push(stage);
            }
        },
    );
    (r, stages)
}

/// A blank disk of [`STICK`] bytes, with a mark past where the image
/// ends that a whole write must leave.
fn blank(name: &str) -> (PathBuf, Sparse) {
    let mut d = Sparse::new(STICK);
    d.put(IMAGE + 4096, &[0xEE; 4096]);
    (disk_file(name, &d), d)
}

/// Whether the stick written at `path`, a disk of `disk_len` bytes, was
/// made from `image` for its size: the image's boot partition byte for
/// byte, and a table that is a Faraday stick's whose data partition runs
/// to the disk's last usable sector.
pub(crate) fn made_from(path: &Path, image: &Sparse, disk_len: u64) {
    use std::os::unix::fs::FileExt;
    let (from, to) = boot_range();
    assert!(read(path, from, (to - from) as usize) == image.bytes(from, (to - from) as usize));
    let file = File::open(path).expect("open");
    let table = gpt::read(&mut |at, buf| file.read_exact_at(buf, at), disk_len)
        .expect("a table whose CRCs hold");
    gpt::faraday_boot(&table, 0).expect("a Faraday stick");
    assert_eq!(table.last_usable, disk_len / SECTOR - 34);
    assert_eq!(table.parts[1].last, table.last_usable);
}

/// Whether the `len` bytes at `at` are still `byte`: a reused stick's
/// free space is left as it is.
fn kept(path: &Path, at: u64, byte: u8, len: usize) {
    assert!(read(path, at, len).iter().all(|&b| b == byte));
}

/// Invariant: A whole write from a found image makes a stick laid out for the disk's size.
/// Regression: A stick was laid out for the image's size and not the disk's, so its data partition was too small.
/// Owner: adapter
#[test]
fn a_whole_write_from_a_found_image_makes_a_stick_for_the_disk() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let (path, _) = blank("whole");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, stages) = run(&order, &job, &mut disk);
    assert_eq!(r, Ok(()));
    assert_eq!(stages, [WriteStage::Writing, WriteStage::ReadingBack]);
    // The stick is made for the disk, from the image's boot partition.
    made_from(&path, &image, STICK);
    kept(&path, IMAGE + 4096, 0xEE, 4096);
    assert_eq!(
        disk.calls,
        [
            "identity",
            "unmount",
            "open_write",
            "identity",
            "open_read",
            "rescan"
        ]
    );
}

/// Invariant: A whole write over a stick that held a hybrid ISO leaves no ISO marker in sectors 34 to 2047.
/// Regression: A made stick kept an old ISO's volume marker (main 99fb53b07).
/// Owner: adapter
#[test]
fn a_whole_write_over_a_hybrid_iso_stick_leaves_no_iso_volume_marker() {
    // An old Linux installer's volume descriptor at 32 KiB, and bytes up
    // to the boot partition's start: none is left, so no desktop reads
    // the stick as that ISO.
    let image = stick_image();
    let (job, source) = release_image(&image);
    let mut old = Sparse::new(STICK);
    old.put(32 * 1024, b"\x01CD001\x01");
    old.put(34 * SECTOR, &[0xEE; 4096]);
    old.put(BOOT_FIRST * SECTOR - SECTOR, &[0xEE; 512]);
    let path = disk_file("hybrid-iso", &old);
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert_eq!(r, Ok(()));
    let gap = read(&path, 34 * SECTOR, ((BOOT_FIRST - 34) * SECTOR) as usize);
    assert!(gap.iter().all(|&b| b == 0));
    made_from(&path, &image, STICK);
}

/// Invariant: A disk with 4096-byte sectors is refused and nothing is written.
/// Regression: A 4096-byte disk was written with 512-byte sector offsets (main 99fb53b07).
/// Owner: adapter
#[test]
fn a_disk_with_4096_byte_sectors_is_refused_with_nothing_written() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let (path, _) = blank("sector-4096");
    let mut disk = FileDisk::new(&path);
    disk.sector = 4096;
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(
        matches!(r, Err(Reason::SectorSize { sector: 4096, .. })),
        "{r:?}"
    );
    assert!(!disk.calls.contains(&"open_write"));
}

/// Invariant: A found file that does not match its list line writes nothing.
/// Regression: A found file was written when its sum was not the one the list gave.
/// Owner: adapter
#[test]
fn a_found_file_that_does_not_match_its_list_line_writes_nothing() {
    let path = tmp("bad-found");
    std::fs::write(&path, vec![0xEE; 64 << 10]).expect("a disk");
    let mut disk = FileDisk::new(&path);
    let (job, source) = fixture();
    let Job::Found { path: found, .. } = &job else {
        unreachable!()
    };
    let mut damaged = XZ.to_vec();
    damaged[200] ^= 1;
    std::fs::write(found, damaged).expect("damaged");
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::ImageChanged { .. })), "{r:?}");
    assert!(
        std::fs::read(&path)
            .expect("read")
            .iter()
            .all(|&b| b == 0xEE)
    );
    assert_eq!(disk.calls, ["identity"]);
}

/// `image` as a release image found in a folder: its `.xz` on disk, its
/// line in the release's list (the sums and size as the list says them),
/// and the order's source for it. `xz_name` is the file's name, and the
/// job's `PayloadFile` is what `Payload::found_job` makes of a list line.
pub(crate) fn found_job(name: &str, image: &Sparse) -> (Job, Confirmed, PathBuf) {
    let img = image.to_vec();
    let xz = sticks::stored_xz(&img);
    let path = tmp(name);
    std::fs::write(&path, &xz).expect("the found file");
    let (from, to) = boot_range();
    let file = faraday_payload::PayloadFile {
        name: NAME.to_string(),
        sha256: faraday_payload::Sha256Sum::from_hex(&sticks::sha(&xz)).expect("a sum"),
        inner_name: NAME.trim_end_matches(".xz").to_string(),
        inner_sha256: faraday_payload::Sha256Sum::from_hex(&sticks::sha(&img)).expect("a sum"),
        inner_size: image.len,
        build_id: "0.2.0+0123456789ab".to_string(),
        boot_sha256: faraday_payload::Sha256Sum::from_hex(&sticks::sha(
            &img[from as usize..to as usize],
        )),
    };
    let source = Confirmed::Found {
        path: Text::of(&path.display().to_string()),
        xz_sha256: Text::of(&file.sha256.to_string()),
        img_sha256: Text::of(&file.inner_sha256.to_string()),
    };
    (
        Job::Found {
            file,
            path: path.clone(),
        },
        source,
        path,
    )
}

/// Invariant: A found release file writes a stick that reads back as the image.
/// Regression: A found file was written without the read-back that proves the stick.
/// Owner: adapter
#[test]
fn a_found_release_file_writes_a_stick_and_reads_back() {
    let image = stick_image();
    let (job, source, _) = found_job("found-whole", &image);
    let (path, _) = blank("found-whole-disk");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, stages) = run(&order, &job, &mut disk);
    assert_eq!(r, Ok(()));
    assert_eq!(stages, [WriteStage::Writing, WriteStage::ReadingBack]);
    made_from(&path, &image, STICK);
}

/// Invariant: A found file replaced after it was found is refused and nothing is written.
/// Regression: The file was trusted on the sum from the look and a replaced one was written.
/// Owner: adapter
#[test]
fn a_found_file_replaced_after_it_was_found_is_refused_and_nothing_is_written() {
    let image = stick_image();
    let (job, source, found) = found_job("found-replaced", &image);
    let mut other = std::fs::read(&found).expect("read");
    let at = other.len() / 2;
    other[at] ^= 1;
    std::fs::write(&found, other).expect("replaced");
    let (path, before) = blank("found-replaced-disk");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::ImageChanged { .. })), "{r:?}");
    assert!(read(&path, 0, 1 << 20) == before.bytes(0, 1 << 20));
    assert_eq!(disk.calls, ["identity"]);
}

/// Invariant: A truncated found file is refused and nothing is written.
/// Regression: A truncated file was written until the stream ended and the stick was left half made.
/// Owner: adapter
#[test]
fn a_truncated_found_file_is_refused_and_nothing_is_written() {
    let image = stick_image();
    let (job, source, found) = found_job("found-short", &image);
    let whole = std::fs::read(&found).expect("read");
    std::fs::write(&found, &whole[..whole.len() / 2]).expect("truncated");
    let (path, before) = blank("found-short-disk");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::ImageChanged { .. })), "{r:?}");
    assert!(read(&path, 0, 1 << 20) == before.bytes(0, 1 << 20));
}

/// Invariant: Keep data from a found release file keeps the table and the data partition.
/// Regression: Keep data from a found file wrote the whole image and erased the data partition.
/// Owner: adapter
#[test]
fn keep_data_from_a_found_release_file_keeps_the_table_and_data_partition() {
    let image = stick_image();
    let (job, source, _) = found_job("found-kept", &image);
    let (path, _) = blank("found-made-then-kept");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source.clone(), Mode::Whole);
    assert_eq!(run(&order, &job, &mut disk).0, Ok(()));
    let mut before = Sparse::new(STICK);
    before.put(0, &read(&path, 0, STICK as usize));
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::KeepData);
    assert_eq!(run(&order, &job, &mut disk).0, Ok(()));
    let (from, to) = boot_range();
    untouched_outside(&before, &path, from, to);
}

/// Invariant: A found file whose boot partition is not the listed one is refused and nothing is written.
/// Regression: A found file with another boot partition was written under the release's name.
/// Owner: adapter
#[test]
fn a_found_file_whose_boot_partition_is_not_the_listed_one_is_refused_and_nothing_is_written() {
    let image = stick_image();
    let (job, source, found) = found_job("found-boot-sum", &image);
    let Job::Found { mut file, .. } = job else {
        unreachable!()
    };
    file.boot_sha256 = faraday_payload::Sha256Sum::from_hex(&sticks::sha(b"another"));
    let job = Job::Found { file, path: found };
    let (path, before) = blank("found-boot-sum-disk");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::BootSum { .. })), "{r:?}");
    unchanged(&before, &path);
}

/// Invariant: A found file whose inside is not the listed size fails the write.
/// Regression: A file that decompressed to another size than listed was written.
/// Owner: adapter
#[test]
fn a_found_file_whose_inside_is_not_the_listed_size_fails_the_write() {
    for (delta, longer) in [(1i64, false), (-1, true)] {
        let image = stick_image();
        let (job, source, _) = found_job("found-size", &image);
        let Job::Found {
            mut file,
            path: found,
        } = job
        else {
            unreachable!()
        };
        file.inner_size = file.inner_size.checked_add_signed(delta).expect("a size");
        let job = Job::Found { file, path: found };
        let (path, _) = blank("found-size-disk");
        let mut disk = FileDisk::new(&path);
        let order = disk.order(source, Mode::Whole);
        let (r, _) = run(&order, &job, &mut disk);
        if longer {
            // The listed size is one byte short, so the image's last byte
            // is cut and its table no longer leaves the backup's room.
            // The table is checked from the first bytes of the stream,
            // before its end shows it longer.
            assert!(
                matches!(r, Err(Reason::NotStickImage(StickFault::EntriesDamaged))),
                "{r:?}"
            );
        } else {
            assert!(matches!(r, Err(Reason::Shorter { .. })), "{r:?}");
        }
    }
}

/// Invariant: A found card image longer than listed fails the write.
/// Regression: A card image longer than the list said was written until the card was full.
/// Owner: adapter
#[test]
fn a_found_card_image_longer_than_listed_fails_the_write() {
    // A whole image that is no stick has no table checked on the way, so
    // the stream's end is what shows it longer.
    let image = card_image(0x5A5A_0001);
    let (job, source, _) = found_job("found-card-size", &image);
    let Job::Found {
        mut file,
        path: found,
    } = job
    else {
        unreachable!()
    };
    // The release's list names no boot partition checksum for a card.
    file.boot_sha256 = None;
    file.inner_size -= 1;
    let job = Job::Found { file, path: found };
    let (path, _) = blank("found-card-size-disk");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::Longer(_))), "{r:?}");
}

/// Invariant: A disk whose serial or size changed since the person confirmed it is refused before any byte is written.
/// Regression: A disk swapped between the confirmation and the write was written.
/// Owner: adapter
#[test]
fn a_disk_whose_serial_or_size_changed_since_confirm_is_refused_before_any_byte() {
    let path = tmp("changed");
    std::fs::write(&path, vec![0xEE; 64 << 10]).expect("a disk");
    let (job, source) = fixture();
    for change in ["serial", "size"] {
        let mut disk = FileDisk::new(&path);
        let order = disk.order(source.clone(), Mode::Whole);
        match change {
            "serial" => disk.now.serial = Text::of("SERIAL2"),
            _ => disk.now.size += 512,
        }
        let (r, _) = run(&order, &job, &mut disk);
        assert!(matches!(r, Err(Reason::Changed { .. })), "{r:?}");
        assert_eq!(disk.calls, ["identity"]);
        assert!(
            std::fs::read(&path)
                .expect("read")
                .iter()
                .all(|&b| b == 0xEE)
        );
    }
}

/// Invariant: A disk that proves to be another once it is opened gets no byte.
/// Regression: The disk was checked before it was opened and a swap in between was written (main 698c7b8e0).
/// Owner: adapter
#[test]
fn a_disk_that_is_another_once_opened_gets_no_byte() {
    let (image, source) = image_job("swapped.img", &stick_image());
    let job = Job::Image(image);
    for change in ["serial", "no serial", "size", "device"] {
        let (path, before) = blank(&format!("swapped-{}", change.replace(' ', "-")));
        let mut disk = FileDisk::new(&path);
        let order = disk.order(source.clone(), Mode::Whole);
        let mut other = disk.now.clone();
        match change {
            "serial" => other.serial = Text::of("SERIAL2"),
            "no serial" => other.serial = Text::new(),
            "size" => other.size += 512,
            _ => other.device.push('2'),
        }
        disk.after_open = Some(other);
        let (r, _) = run(&order, &job, &mut disk);
        assert!(matches!(r, Err(Reason::Changed { .. })), "{change}: {r:?}");
        assert_eq!(
            disk.calls,
            ["identity", "unmount", "open_write", "identity"],
            "{change}"
        );
        unchanged(&before, &path);
    }
}

/// Invariant: A disk that reports no serial is written as any other.
/// Regression: A disk with no serial was refused as changed.
/// Owner: adapter
#[test]
fn a_disk_that_reports_no_serial_is_written_as_any_other() {
    let image = stick_image();
    let (img, source) = image_job("no-serial.img", &image);
    let (path, _) = blank("no-serial");
    let mut disk = FileDisk::new(&path);
    disk.now.serial = Text::new();
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &Job::Image(img), &mut disk);
    assert_eq!(r, Ok(()));
    made_from(&path, &image, STICK);
}

/// Invariant: An image with no place for a stick's own ids is not written whole.
/// Regression: An image without the id places was written and every stick carried the image's ids.
/// Owner: adapter
#[test]
fn an_image_with_no_place_for_a_sticks_own_ids_is_not_written_whole() {
    // The payload fixture is text: no partition table at all.
    let path = tmp("no-table");
    std::fs::write(&path, vec![0xEE; 64 << 10]).expect("a disk");
    let (job, source) = fixture();
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source.clone(), Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::NotStickImage(_))), "{r:?}");
    assert_eq!(disk.calls, ["identity"]);
    // A stick image whose data partition is elsewhere.
    let mut moved = Sparse::new(IMAGE);
    sticks::gpt(
        &mut moved,
        IDS[0],
        &[
            (ESP, IDS[1], BOOT_FIRST, DATA_FIRST - 1, NAMES[0]),
            (
                BASIC,
                IDS[2],
                DATA_FIRST + 2048,
                DATA_FIRST + DATA_SECTORS - 1,
                NAMES[1],
            ),
        ],
    );
    let (img, source) = image_job("moved.img", &moved);
    let (path, before) = blank("moved");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &Job::Image(img), &mut disk);
    assert_eq!(r, Err(Reason::NotStickImage(StickFault::DataPlace)));
    unchanged(&before, &path);
}

/// Invariant: A source one byte off its sum is refused and nothing is written.
/// Regression: The source was hashed after the write began, and a stick was written from a file that was not the release's.
/// Owner: adapter
#[test]
fn a_source_one_byte_off_is_refused_and_nothing_is_written() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let Job::Found { path: found, .. } = &job else {
        panic!("a found image");
    };
    let mut off = image.to_vec();
    off[boot_range().0 as usize + 1000] ^= 1;
    std::fs::write(found, sticks::stored_xz(&off)).expect("replaced");
    let (path, before) = blank("off-by-one");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::ImageChanged { .. })), "{r:?}");
    unchanged(&before, &path);
}

/// Invariant: A boot partition that reads back one byte off fails the write.
/// Regression: A boot partition that did not read back was reported as written.
/// Owner: adapter
#[test]
fn a_boot_partition_read_back_one_byte_off_fails_the_write() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let (path, _) = blank("read-off");
    let mut disk = FileDisk::new(&path);
    disk.flip_on_read = Some(boot_range().0 + 5000);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::BackDiffers { .. })), "{r:?}");
}

/// Invariant: A table that reads back one byte off fails the write.
/// Regression: A table that did not read back was reported as written.
/// Owner: adapter
#[test]
fn a_table_read_back_one_byte_off_fails_the_write() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let (path, _) = blank("read-off-table");
    let mut disk = FileDisk::new(&path);
    disk.flip_on_read = Some(STICK - 100);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::BackDiffers { .. })), "{r:?}");
}

/// A byte of the data partition's first FAT, in the entry Windows takes
/// for a folder it adds to a volume it has just mounted.
const FAT_ENTRY: u64 = DATA_FIRST * SECTOR + 16384 + 12;

/// Invariant: A write whose table goes last succeeds even when the system mounts the new table at once.
/// Regression: The read-back of the table found the system's changes and failed a good write.
/// Owner: adapter
#[test]
fn a_system_that_mounts_a_new_table_at_once_cannot_fail_a_write_whose_table_goes_on_last() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let (path, _) = blank("mounts");
    let mut disk = FileDisk::new(&path);
    disk.mounts_at = Some(FAT_ENTRY);
    disk.table_last = true;
    let order = disk.order(source.clone(), Mode::Whole);
    let (r, stages) = run(&order, &job, &mut disk);
    assert_eq!(r, Ok(()));
    assert_eq!(stages, [WriteStage::Writing, WriteStage::ReadingBack]);
    made_from(&path, &image, STICK);
    assert_eq!(
        disk.calls,
        [
            "identity",
            "unmount",
            "open_write",
            "identity",
            "open_read",
            "open_write",
            "identity",
            "open_read",
            "rescan"
        ]
    );
    // The same system, with the table first, fails the same write.
    let (path, _) = blank("mounts-first");
    let mut disk = FileDisk::new(&path);
    disk.mounts_at = Some(FAT_ENTRY);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::BackDiffers { .. })), "{r:?}");
}

/// Invariant: A table held back to the end and read back one byte off fails the write.
/// Regression: The held-back table was not read back at all.
/// Owner: adapter
#[test]
fn a_table_held_back_read_back_one_byte_off_fails_the_write() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let (path, _) = blank("held-off");
    let mut disk = FileDisk::new(&path);
    disk.table_last = true;
    disk.mounts_at = Some(SECTOR + 8);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::BackDiffers { .. })), "{r:?}");
}

/// Invariant: A disk that is another at the second open gets no table.
/// Regression: The table was written through a disk opened again without checking it was the same disk.
/// Owner: adapter
#[test]
fn a_disk_that_is_another_at_the_second_open_gets_no_table() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let (path, _) = blank("second-open");
    let mut disk = FileDisk::new(&path);
    disk.table_last = true;
    let mut other = disk.now.clone();
    other.serial = Text::of("SERIAL2");
    disk.at_second_open = Some(other);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::Changed { .. })), "{r:?}");
    assert!(read(&path, 0, 1024).iter().all(|&b| b == 0));
    assert!(!disk.calls.contains(&"rescan"));
}

/// Every nonzero byte of the disk at `path` lies in one of `allowed`.
fn zero_outside(path: &Path, allowed: &[(u64, u64)]) {
    let len = std::fs::metadata(path).expect("there").len();
    let chunk = 1u64 << 20;
    for at in (0..len).step_by(chunk as usize) {
        let bytes = read(path, at, chunk.min(len - at) as usize);
        if let Some(i) = bytes.iter().position(|&b| b != 0) {
            for (k, &b) in bytes.iter().enumerate().skip(i) {
                let p = at + k as u64;
                assert!(
                    b == 0 || allowed.iter().any(|&(a, z)| a <= p && p < z),
                    "byte {p} is not zero"
                );
            }
        }
    }
}

/// The end of the data partition's reserved sectors, FATs and root
/// directory, the only part of it the Starter writes.
fn data_head(path: &Path) -> u64 {
    let bs = read(path, DATA_FIRST * SECTOR, 512);
    let u16_at = |at: usize| u64::from(u16::from_le_bytes([bs[at], bs[at + 1]]));
    let fat = u64::from(u32::from_le_bytes(bs[36..40].try_into().expect("four")));
    (u16_at(14) + 2 * fat + u64::from(bs[13])) * SECTOR
}

/// Invariant: Clearing first leaves every sector outside what is then written zero, including the backup table's room.
/// Regression: Clearing skipped the sectors an old table or marker lived in (main 276f53d56).
/// Owner: adapter
#[test]
fn clearing_first_leaves_every_sector_outside_what_is_then_written_zero() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let mut dirty = Sparse::new(STICK);
    for at in [0, 3 << 20, 100 << 20, IMAGE + 4096, STICK - 4096] {
        dirty.put(at, &[0xEE; 4096]);
    }
    let path = disk_file("clear-first", &dirty);
    let mut disk = FileDisk::new(&path);
    let order = WriteOrder {
        clear_first: true,
        ..disk.order(source, Mode::Whole)
    };
    let (r, stages) = run(&order, &job, &mut disk);
    assert_eq!(r, Ok(()));
    assert_eq!(
        stages,
        [
            WriteStage::Clearing,
            WriteStage::Writing,
            WriteStage::ReadingBack
        ]
    );
    made_from(&path, &image, STICK);
    let data = DATA_FIRST * SECTOR;
    zero_outside(
        &path,
        &[
            (0, 34 * SECTOR),
            (BOOT_FIRST * SECTOR, data),
            (data, data + data_head(&path)),
            (STICK - 33 * SECTOR, STICK),
        ],
    );
}

/// Invariant: Keep data clears nothing before it writes.
/// Regression: Keep data cleared the disk first and the data partition was lost.
/// Owner: adapter
#[test]
fn keep_data_does_not_clear_first() {
    let before = stick();
    let path = disk_file("keep-clear", &before);
    let image = stick_image();
    let (job, source) = release_image(&image);
    let mut disk = FileDisk::new(&path);
    let order = WriteOrder {
        clear_first: true,
        ..disk.order(source, Mode::KeepData)
    };
    let (r, _) = run(&order, &job, &mut disk);
    assert!(matches!(r, Err(Reason::Device { .. })), "{r:?}");
    unchanged(&before, &path);
}

/// Invariant: Keep data on a stick made for its size changes only the boot partition.
/// Regression: Keep data rewrote the table and moved the data partition.
/// Owner: adapter
#[test]
fn keep_data_on_a_stick_made_for_its_size_keeps_its_table_and_data_partition() {
    let image = stick_image();
    let (job, source) = release_image(&image);
    let (path, _) = blank("made-then-kept");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source.clone(), Mode::Whole);
    assert_eq!(run(&order, &job, &mut disk).0, Ok(()));
    let mut before = Sparse::new(STICK);
    before.put(0, &read(&path, 0, STICK as usize));
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::KeepData);
    assert_eq!(run(&order, &job, &mut disk).0, Ok(()));
    let (from, to) = boot_range();
    untouched_outside(&before, &path, from, to);
}

// ---- keep data ------------------------------------------------------------

/// A boot partition image of `len` bytes, as `-boot.vfat` is: a FAT32
/// boot sector labelled EFI with its backup, with `serial`, then `fill`.
fn boot_partition(len: usize, fill: u8, serial: u32) -> Sparse {
    let mut s = Sparse::new(len as u64);
    s.put(0, &vec![fill; len]);
    sticks::fat(&mut s, 0, true, (len / 512) as u32, b"EFI        ", serial);
    s
}

/// Invariant: Keep data writes the boot partition as the image has it and keeps every other byte of the stick.
/// Regression: Keep data wrote the image's data partition over the person's.
/// Owner: adapter
#[test]
fn keep_data_writes_only_the_boot_partition_as_it_is_and_keeps_the_rest() {
    let before = stick();
    let path = disk_file("keep-boot-only", &before);
    let boot = boot_partition(1536 << 10, 0xB0, 0x0B0B_0B0B);
    let (image, source) = image_job("faraday-x86_64-uefi-dev-boot.vfat", &boot);
    assert!(image.boot_only);
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::KeepData);
    let (r, _) = run(&order, &Job::Image(image.clone()), &mut disk);
    assert_eq!(r, Ok(()));
    let (from, _) = boot_range();
    let to = from + image.sum.size;
    // The boot partition is the release's as it is, its serial included.
    assert!(read(&path, from, image.sum.size as usize) == boot.to_vec());
    // Its GUIDs and the data partition are as they were.
    untouched_outside(&before, &path, from, to);
}

/// Invariant: Keep data from a whole image reads only the image's boot partition into the stick.
/// Regression: Keep data from a whole image wrote past the boot partition.
/// Owner: adapter
#[test]
fn keep_data_from_a_whole_image_writes_only_its_boot_partition() {
    let before = stick();
    let path = disk_file("keep-whole", &before);
    // A new image: its own IDs and boot serial, its boot partition new,
    // its data partition empty.
    let mut new = stick_with(IMAGE, IDS, NAMES, 0);
    let (from, to) = boot_range();
    let boot = boot_partition((to - from) as usize, 0xB1, 0x0B0B_0B0B);
    new.put(from, &boot.to_vec());
    let (image, source) = image_job("faraday-x86_64-uefi-dev.img", &new);
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::KeepData);
    let (r, _) = run(&order, &Job::Image(image), &mut disk);
    assert_eq!(r, Ok(()));
    assert!(read(&path, from, (to - from) as usize) == boot.to_vec());
    // The vaults and settings on the data partition keep their bytes.
    untouched_outside(&before, &path, from, to);
}

/// Invariant: A first write to a blank stick ends well when Windows brings the disk back while it is read; a read that fails again, or for another reason, stops the write.
/// Regression: the read back of a first whole write to a blank stick failed with "the media may have changed" (main d5c3c19fc).
/// Owner: adapter
#[test]
fn a_read_back_stopped_by_the_media_changing_is_made_once_more() {
    const MEDIA_CHANGED: i32 = 1110;
    const DEVICE_GONE: i32 = 1167;
    let image = stick_image();
    // The errors each read back ends with in turn, then none; how the write ends and how often the
    // disk was opened to read it back.
    let ends = |errors: &[i32]| {
        let (job, source) = release_image(&image);
        let (path, _) = blank("media-changed");
        let mut disk = FileDisk::new(&path);
        disk.back_fails = errors.iter().copied().collect();
        let order = disk.order(source, Mode::Whole);
        let (end, _) = run(&order, &job, &mut disk);
        if end.is_ok() {
            made_from(&path, &image, STICK);
        }
        let opened = disk.calls.iter().filter(|c| **c == "open_read").count();
        (end, opened)
    };
    let failed = |end: &Result<(), Reason>| matches!(end, Err(Reason::BackFailed { .. }));
    assert_eq!(ends(&[]), (Ok(()), 1));
    assert_eq!(ends(&[MEDIA_CHANGED]), (Ok(()), 2));
    let (end, opened) = ends(&[MEDIA_CHANGED, MEDIA_CHANGED]);
    assert!(failed(&end) && opened == 2, "{end:?}, {opened}");
    let (end, opened) = ends(&[DEVICE_GONE]);
    assert!(failed(&end) && opened == 1, "{end:?}, {opened}");
}

/// Invariant: Keep data counts only the bytes that reach the stick as written, and its total is the boot partition's length.
/// Regression: Keep data showed the image's size as written while only the boot partition reached the stick (main 0bd375106).
/// Owner: adapter
#[test]
fn keep_data_from_a_whole_image_counts_only_its_boot_partition_as_written() {
    let path = disk_file("keep-whole-progress", &stick());
    let mut new = stick_image();
    let (from, to) = boot_range();
    new.put(
        from,
        &boot_partition((to - from) as usize, 0xB2, 1).to_vec(),
    );
    let (image, source) = image_job("faraday-x86_64-uefi-dev-progress.img", &new);
    assert!(image.sum.size > to - from);
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::KeepData);
    let mut seen = Vec::new();
    let r = writer::write(
        &order,
        None,
        Job::Image(image).source(),
        &mut disk,
        &mut |stage, done, total| {
            seen.push((stage, done, total));
        },
    );
    assert_eq!(r, Ok(()));
    let boot = to - from;
    // Writing and reading back each count the boot partition, to its
    // end, and never the image's data partition.
    for stage in [WriteStage::Writing, WriteStage::ReadingBack] {
        let of: Vec<_> = seen.iter().filter(|s| s.0 == stage).collect();
        assert!(
            of.iter()
                .all(|&&(_, done, total)| total == boot && done <= total)
        );
        assert_eq!(of.last().map(|s| s.1), Some(boot));
    }
}

/// A disk with an EFI system partition and a basic data partition
/// placed as another tool places them, or of other types.
fn other_layout(boot_first: u64, data_first: u64, data_type: &str) -> Sparse {
    let mut s = Sparse::new(STICK);
    sticks::gpt(
        &mut s,
        IDS[0],
        &[
            (ESP, IDS[1], boot_first, data_first - 1, NAMES[0]),
            (
                data_type,
                IDS[2],
                data_first,
                data_first + DATA_SECTORS - 1,
                NAMES[1],
            ),
        ],
    );
    s.put(data_first * SECTOR + FILES[0], &[0xDA; 4096]);
    s
}

/// A stick with Faraday's boot partition and its data partition 1 MiB
/// further on.
fn data_moved() -> Sparse {
    let mut s = Sparse::new(STICK);
    let first = DATA_FIRST + 2048;
    sticks::gpt(
        &mut s,
        IDS[0],
        &[
            (ESP, IDS[1], BOOT_FIRST, DATA_FIRST - 1, NAMES[0]),
            (BASIC, IDS[2], first, first + DATA_SECTORS - 1, NAMES[1]),
        ],
    );
    s
}

/// Invariant: Keep data over a disk of another layout writes nothing.
/// Regression: Keep data was run over a disk that was not a Faraday stick.
/// Owner: adapter
#[test]
fn keep_data_over_a_disk_of_another_layout_writes_nothing() {
    let linux = "0FC63DAF-8483-4772-8E79-3D69D8477DE4";
    for (name, before, fault) in [
        (
            "keep-at-2048",
            other_layout(2048, DATA_FIRST + 2048, BASIC),
            StickFault::BootPlace,
        ),
        ("keep-data-moved", data_moved(), StickFault::DataPlace),
        (
            "keep-linux-data",
            other_layout(BOOT_FIRST, DATA_FIRST, linux),
            StickFault::DataType,
        ),
    ] {
        let path = disk_file(name, &before);
        let (image, source) = image_job(
            &format!("{name}-boot.vfat"),
            &boot_partition(1536 << 10, 0xB0, 1),
        );
        let mut disk = FileDisk::new(&path);
        let order = disk.order(source, Mode::KeepData);
        let (r, _) = run(&order, &Job::Image(image), &mut disk);
        assert!(
            matches!(&r, Err(Reason::NotStick { fault: f, .. }) if *f == fault),
            "{name}: {r:?}"
        );
        unchanged(&before, &path);
    }
}

/// Invariant: Keep data over a stick made earlier, with Faraday's old names and GUIDs, is written.
/// Regression: A stick made by an earlier version was refused keep data as another layout.
/// Owner: adapter
#[test]
fn keep_data_over_a_stick_made_before_with_faradays_old_names_and_guids_is_written() {
    // F67's GUIDs and names (docs/STICK-IDENTITY.md §5.4): the same
    // layout, so the same stick.
    let before = stick_with(
        STICK,
        [
            "46617261-6461-792D-5374-69636B000000",
            "46617261-6461-792D-5374-69636B000001",
            "46617261-6461-792D-5374-69636B000002",
        ],
        ["FARADAYBOOT", "FARADAYDATA"],
        0xDA,
    );
    let path = disk_file("keep-made-before", &before);
    let (image, source) = image_job(
        "made-before-boot.vfat",
        &boot_partition(1536 << 10, 0xB0, 1),
    );
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::KeepData);
    let (r, _) = run(&order, &Job::Image(image), &mut disk);
    assert_eq!(r, Ok(()));
    let (from, to) = boot_range();
    untouched_outside(&before, &path, from, to);
}

// ---- --image --------------------------------------------------------------

fn image_file(name: &str, bytes: &[u8]) -> Image {
    let path = tmp(name);
    std::fs::write(&path, bytes).expect("written");
    Image::hash(&path).expect("hashed")
}

/// Invariant: The developer's image is given with the SHA-256 of the file and, for an xz, of the image inside it.
/// Regression: An xz image was given the sum of its compressed file only.
/// Owner: adapter
#[test]
fn image_gives_the_sha256sum_of_an_img_and_of_the_img_inside_an_xz() {
    let img = image_file("fixture.img", &fixture_img());
    assert_eq!(img.sum.sha256.to_string(), IMG_SHA);
    assert_eq!(img.sum.size, IMG_SIZE as u64);
    let xz = image_file("fixture.img.xz", XZ);
    assert_eq!(xz.sum.sha256.to_string(), IMG_SHA);
    assert_eq!(xz.sum.size, IMG_SIZE as u64);
    assert!(!img.boot_only && !xz.boot_only);
}

/// Invariant: A developer's image written whole makes a stick for the disk.
/// Regression: A developer's image was written as it was and the stick's data partition did not fill the disk.
/// Owner: adapter
#[test]
fn a_developer_image_written_whole_makes_a_stick_for_the_disk() {
    let image = stick_image();
    let (img, source) = image_job("whole.img", &image);
    let (path, _) = blank("whole-image");
    let mut disk = FileDisk::new(&path);
    let order = disk.order(source, Mode::Whole);
    let (r, _) = run(&order, &Job::Image(img), &mut disk);
    assert_eq!(r, Ok(()));
    made_from(&path, &image, STICK);
    kept(&path, IMAGE + 4096, 0xEE, 4096);
}

/// A disk that answers only reads a stick opened straight (`O_DIRECT`)
/// answers: an offset, a length and a buffer address all on a 4096-byte
/// boundary. Anything else is refused, as the kernel refuses it (EINVAL),
/// whatever the filesystem these tests run on allows.
struct StrictDisk {
    disk: Sparse,
    pos: u64,
}

impl StrictDisk {
    fn new(disk: Sparse) -> StrictDisk {
        StrictDisk { disk, pos: 0 }
    }
}

impl std::io::Read for StrictDisk {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if !self.pos.is_multiple_of(4096)
            || !buf.len().is_multiple_of(4096)
            || !(buf.as_ptr() as usize).is_multiple_of(4096)
        {
            return Err(std::io::Error::from_raw_os_error(22));
        }
        let n = (buf.len() as u64).min(self.disk.len.saturating_sub(self.pos)) as usize;
        self.disk.read_at(self.pos, &mut buf[..n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl std::io::Seek for StrictDisk {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        self.pos = match to {
            std::io::SeekFrom::Start(n) => n,
            std::io::SeekFrom::End(d) => self.disk.len.saturating_add_signed(d),
            std::io::SeekFrom::Current(d) => self.pos.saturating_add_signed(d),
        };
        Ok(self.pos)
    }
}

/// Invariant: Keep data checks the table with reads a stick accepts, whole sectors at sector offsets.
/// Regression: The table check read at offsets a raw disk refuses and keep data failed on a good stick.
/// Owner: adapter
#[test]
fn keep_data_checks_the_partition_table_with_reads_a_stick_accepts() {
    let image = stick();
    let table = read_table(&image).expect("a Faraday stick's table");
    let mut disk = StrictDisk::new(image.clone());
    let read = writer::regions(&mut disk, &table).expect("read the way a stick allows");
    let expected: Vec<Vec<u8>> = table
        .regions
        .iter()
        .map(|&(from, to)| image.bytes(from, (to - from) as usize))
        .collect();
    assert_eq!(read, expected);
}

/// `image` with the primary GPT header's eight-byte field at `at` set to
/// `value` and the header's checksum written again.
fn with_header_field(mut image: Sparse, at: usize, value: u64) -> Sparse {
    let mut h = image.bytes(512, 92);
    h[at..at + 8].copy_from_slice(&value.to_le_bytes());
    h[16..20].fill(0);
    let crc = faraday_crypto::crc32(&h);
    h[16..20].copy_from_slice(&crc.to_le_bytes());
    image.put(512, &h);
    image
}

/// The table of `image`, read as a stick is: a read past its end fails.
fn read_table(image: &Sparse) -> Result<gpt::Table, StickFault> {
    gpt::read(
        &mut |at, buf| {
            if at
                .checked_add(buf.len() as u64)
                .is_none_or(|end| end > image.len)
            {
                return Err(std::io::Error::other("past the end"));
            }
            image.read_at(at, buf);
            Ok(())
        },
        image.len,
    )
}

/// Invariant: A table whose sectors run past what the disk addresses is refused.
/// Regression: A table with a partition past the disk's end was accepted and the write failed half way.
/// Owner: adapter
#[test]
fn a_partition_table_whose_sectors_run_past_what_a_disk_addresses_is_refused() {
    let past = u64::MAX / SECTOR;
    // The backup header at the last addressable sector: past this stick's
    // end, so the table is refused.
    let image = with_header_field(stick(), 32, past - 1);
    assert_eq!(read_table(&image).err(), Some(StickFault::EntriesDamaged));
    // One sector further, its end is past what 64 bits hold.
    let image = with_header_field(stick(), 32, past);
    assert!(read_table(&image).is_err());
    // The entries the same way.
    for lba in [past + 1, u64::MAX] {
        let image = with_header_field(stick(), 72, lba);
        assert!(read_table(&image).is_err());
    }
}

/// Invariant: A boot partition past what the disk addresses is named damaged.
/// Regression: A boot partition past the disk's end was written and the write failed late.
/// Owner: adapter
#[test]
fn a_boot_partition_past_what_a_disk_addresses_is_damaged() {
    let mut table = read_table(&stick()).expect("a Faraday stick's table");
    let past = u64::MAX / SECTOR;
    table.parts[0].first = past - 10;
    table.parts[0].last = past - 1;
    table.parts[1].first = past;
    table.parts[1].last = past;
    assert_eq!(gpt::faraday_boot(&table, 0), Err(StickFault::BootPlace));
    table.parts[0].first = past + 1;
    table.parts[0].last = past + 10;
    table.parts[1].first = past + 11;
    assert_eq!(gpt::faraday_boot(&table, 0), Err(StickFault::BootDamaged));
    table.parts[0].first = 0;
    table.parts[0].last = u64::MAX;
    assert_eq!(gpt::faraday_boot(&table, 0), Err(StickFault::BootDamaged));
}

/// Invariant: An image that ends inside a block is written whole to a disk that takes whole blocks only.
/// Regression: The last part block was refused by a raw disk and the write failed at its end.
/// Owner: adapter
#[test]
fn an_image_that_ends_inside_a_block_is_written_to_a_disk_that_takes_whole_blocks_only() {
    // A developer's image 100 bytes past a whole number of sectors, to a
    // disk that takes whole blocks only, as a disk opened raw does: the
    // write succeeds, the image is on the disk, and the rest of the last
    // block keeps what the disk held there.
    let len = IMAGE + 100;
    let mut image = stick_with(len, IDS, NAMES, 0);
    image.put(IMAGE, &[0x5C; 100]);
    let (img, source) = image_job("raw-blocks.img", &image);
    let mut before = Sparse::new(STICK);
    before.put(IMAGE - 8192, &[0xA5; 16384]);
    let path = disk_file("raw-blocks", &before);
    let mut disk = FileDisk::new(&path);
    disk.raw = Some(4096);
    let order = disk.order(source, Mode::Whole);
    let (r, stages) = run(&order, &Job::Image(img), &mut disk);
    assert_eq!(r, Ok(()));
    assert_eq!(stages, [WriteStage::Writing, WriteStage::ReadingBack]);
    made_from(&path, &image, STICK);
    kept(&path, IMAGE - 8192, 0xA5, 16384);
}

// ---- which Faraday a stick holds, read by the elevated copy ---------

/// A Faraday stick whose boot partition holds `release` as its kernel
/// does, a string among other bytes, near the partition's end.
fn stick_holding(release: &[u8]) -> Sparse {
    let mut image = stick();
    let (_, to) = boot_range();
    image.put(to - 1003, release);
    image
}

/// Invariant: The elevated copy reads which Faraday a stick holds from its boot partition.
/// Regression: The version was read from a file the person could change instead of the boot partition itself.
/// Owner: adapter
#[test]
fn the_elevated_copy_reads_which_faraday_a_stick_holds_from_its_boot_partition() {
    let read = |image: Sparse| {
        let len = image.len;
        writer::release_on_stick(&mut StrictDisk::new(image), len, "Disk 2").map(|(r, _)| r)
    };
    assert_eq!(
        read(stick_holding(
            b"\x006.6.84-faraday-0.2.0+0123456789ab.test (buildroot@buildroot) #1 SMP\x00"
        )),
        Ok(Some(String::from("6.6.84-faraday-0.2.0+0123456789ab.test")))
    );
    // A stick made before Faraday put its version there.
    assert_eq!(read(stick()), Ok(None));
    // The data partition is not where the version is looked for.
    let mut image = stick();
    image.put(DATA_FIRST * SECTOR + 8192, b"\x006.6.84-faraday-0.9.0\x00");
    assert_eq!(read(image), Ok(None));
    // A disk that is not a Faraday stick says why.
    assert!(matches!(
        read(data_moved()),
        Err(Reason::NotStick {
            fault: StickFault::DataPlace,
            ..
        })
    ));
}

/// Invariant: The elevated copy reads the sum of a stick's whole boot partition.
/// Regression: The sum was of a part of the partition, so a changed stick read as the same.
/// Owner: adapter
#[test]
fn the_elevated_copy_reads_the_sum_of_a_sticks_whole_boot_partition() {
    let image = stick_holding(b"\x006.6.84-faraday-0.2.0+0123456789ab.test (b) #1\x00");
    let (from, to) = boot_range();
    let want = sticks::sha(&image.bytes(from, (to - from) as usize));
    let len = image.len;
    let (release, sum) =
        writer::release_on_stick(&mut StrictDisk::new(image), len, "Disk 2").expect("read");
    assert!(release.is_some());
    assert_eq!(sum.as_deref(), Some(want.as_str()));
}

/// Invariant: A keep-data write that stopped part way is not refused as the same build on the next try.
/// Regression: A stopped write left the new version at the partition's start, so Again refused keep data as the same build (main dc63f6353).
/// Owner: adapter
#[test]
fn a_keep_data_write_that_stopped_part_way_is_not_refused_as_the_same_build() {
    let on = Some("6.6.84-faraday-0.2.0+0123456789ab");
    let release = Some("ab".repeat(32));
    let half = Some("cd".repeat(32));
    // Build B's string is on the stick but its boot partition is not B's.
    assert_eq!(
        writer::refuse_same_build(
            on,
            half.as_deref(),
            Some("0.2.0+0123456789ab"),
            release.as_deref()
        ),
        Ok(())
    );
    // Its boot partition could not be read.
    assert_eq!(
        writer::refuse_same_build(on, None, Some("0.2.0+0123456789ab"), release.as_deref()),
        Ok(())
    );
    // The exact boot partition of the release is refused.
    assert_eq!(
        writer::refuse_same_build(
            on,
            release.as_deref(),
            Some("0.2.0+0123456789ab"),
            release.as_deref()
        ),
        Err(Reason::SameBuild)
    );
}

/// Invariant: The elevated writer refuses keep data of the build the stick already holds.
/// Regression: Keep data rewrote a stick that already had the build.
/// Owner: adapter
#[test]
fn the_elevated_writer_refuses_keep_data_of_the_build_the_stick_already_holds() {
    let on = Some("6.6.84-faraday-0.2.0+0123456789ab");
    let sum = Some("ab".repeat(32));
    let same = |on: Option<&str>, build: Option<&str>| {
        writer::refuse_same_build(on, sum.as_deref(), build, sum.as_deref())
    };
    assert_eq!(same(on, Some("0.2.0+0123456789ab")), Err(Reason::SameBuild));
    assert_eq!(same(on, Some("0.3.0")), Ok(()));
    // An older Faraday over a newer one: Confirm warned, and it is written.
    assert_eq!(same(Some("6.6.84-faraday-0.3.0"), Some("0.2.0")), Ok(()));
    // A stick made before versions, and an image with no build ID.
    assert_eq!(same(None, Some("0.2.0")), Ok(()));
    assert_eq!(same(on, None), Ok(()));
}

/// udisks2 answering from a recording, remembering what the writer asked.
#[cfg(target_os = "linux")]
struct Recording {
    objects: crate::linux::udisks::Objects,
    calls: Vec<String>,
}

#[cfg(target_os = "linux")]
impl crate::linux::Udisks for Recording {
    fn objects(&mut self) -> Result<crate::linux::udisks::Objects, String> {
        Ok(self.objects.clone())
    }
    fn wait(&mut self, _: std::time::Duration) -> Result<bool, String> {
        Ok(false)
    }
    fn mount_ro(&mut self, object: &str) -> Result<PathBuf, String> {
        self.calls.push(format!("mount {object}"));
        Err(String::from("no"))
    }
    fn unmount(&mut self, object: &str) -> Result<(), String> {
        self.calls.push(format!("unmount {object}"));
        Ok(())
    }
    fn open(&mut self, object: &str, _: crate::linux::Open) -> Result<File, String> {
        self.calls.push(format!("open {object}"));
        Err(String::from("no"))
    }
    fn rescan(&mut self, object: &str) -> Result<(), String> {
        self.calls.push(format!("rescan {object}"));
        Ok(())
    }
}

#[cfg(target_os = "linux")]
/// Invariant: A disk the computer uses, but not through a desktop mount, is refused with nothing unmounted or written.
/// Regression: A disk mounted at /mnt, or held by LVM, RAID or an open encrypted volume, was unmounted and written (main 983987833).
/// Owner: adapter
#[test]
fn a_disk_the_computer_uses_but_not_through_a_desktop_mount_is_refused_with_nothing_unmounted_or_written()
 {
    use crate::linux::Target;
    use crate::linux::udisks::Objects;
    use faraday_port::system::InUse;
    let recorded = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/udisks/in-use.txt"),
    )
    .expect("a recorded answer");
    let objects = Objects::parse(&recorded).expect("a well-formed recording");
    let (job, source) = fixture();
    let cases = [
        (
            "sdh",
            2_000_398_934_016,
            "JJJ101",
            InUse::Mounted(Text::of("/mnt/backup")),
        ),
        ("sdi", 1_000_204_886_016, "KKK202", InUse::Held),
        ("sdj", 4_000_787_030_016, "LLL303", InUse::Held),
        ("sdk", 16_008_609_792, "MMM404", InUse::Unchecked),
    ];
    for (name, size, serial, why) in cases {
        let block = format!("/org/freedesktop/UDisks2/block_devices/{name}");
        let order = WriteOrder {
            clear_first: false,
            source: source.clone(),
            disk: Text::of(&block),
            device: Text::formatted(format_args!("/dev/{name}")),
            serial: Text::of(serial),
            size,
            mode: Mode::Whole,
            boot_file: None,
            name: None,
        };
        let mut target = Target {
            bus: Recording {
                objects: objects.clone(),
                calls: Vec::new(),
            },
            block,
        };
        let r = writer::write(&order, None, job.source(), &mut target, &mut |_, _, _| {});
        assert_eq!(r, Err(Reason::InUse(why)), "{name}");
        assert_eq!(target.bus.calls, Vec::<String>::new(), "{name}");
    }
}
