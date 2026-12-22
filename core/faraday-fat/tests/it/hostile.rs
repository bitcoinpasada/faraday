//! A stick's filesystem, damaged (`docs/spec/07-tests.md` §7.4): its boot sector, FATs and
//! directories under the sweep, through every read and write the disk process makes but zeroing
//! the free space and making the volume empty, which write and read back a megabyte a call and
//! would take most of the run (the fuzz target takes them).

use faraday_fat::{BootSector, Disk, Error, Kind, Volume, boot_sector_label};

/// The fuzz target's FAT32 seed: a small volume with two files.
const FAT32: &[u8] = include_bytes!("../../../../fuzz/faraday/corpus/fat/fat32-two-files.img");

/// A volume's reads and its writes of a file, their answers dropped: the walks a hostile stick
/// can lead astray (the boot sector's checks, the root, a chain, the free clusters, the other
/// files' chains a wipe looks at). The rest, the label's writes and the checked read among them,
/// go by the same walks; the fuzz target takes them all.
fn exercise<D: Disk>(disk: D) {
    let Ok(mut v) = Volume::open(disk) else {
        return;
    };
    let _ = v.label();
    let Ok(list) = v.list() else {
        return;
    };
    for e in list.iter().take(16) {
        let _ = v.read(&e.name, 1 << 20);
        let _ = v.read_part(&e.name, 100, 600, 1 << 20);
    }
    if v.create("fuzz.txt", b"faraday").is_ok() {
        let _ = v.rename("fuzz.txt", "fuzzed.txt");
        let _ = v.wipe("fuzzed.txt");
    }
}

/// Invariant: The sweep's FAT32 seed is a volume that opens and lists its files, so the sweep reaches past the boot sector.
/// Regression: The seed is replaced by one the boot sector's checks refuse, and the sweep tries only them.
/// Owner: domain
#[test]
fn the_fuzz_targets_fat32_seed_is_a_volume_that_opens_and_lists() {
    let mut v = Volume::open(FAT32.to_vec()).unwrap();
    assert_eq!(v.kind(), Kind::Fat32);
    assert_eq!(v.read("HELLO.TXT", 1 << 20).unwrap(), b"hello");
}

/// Invariant: No damaged copy of a FAT32 volume makes a read or a write of it, or of its boot sector alone, panic or hang.
/// Regression: A cluster number, a size or a count read from the stick indexes past a buffer or past the partition.
/// Owner: domain
///
/// About five seconds in a debug build: each of some 39,000 cases opens, lists, reads and
/// writes a whole volume, a write scanning the FAT a 64 KiB piece at a time.
#[test]
fn hostile_fat() {
    faraday_test_support::sweep("fat", &[FAT32], |data| {
        let _ = boot_sector_label(data);
        let _ = BootSector::parse(data);
        exercise(data.to_vec());
    });
}

/// A FAT16 volume's partition: 4,108 sectors, of which the first [`HOT`] bytes are the damaged
/// ones and the rest zeros.
const FAT16_BYTES: u64 = 4_108 * 512;

/// The boot sector, the FAT, the root directory and the first data clusters of the FAT16 volume.
const HOT: usize = 22 * 512;

/// The FAT16 volume's first [`HOT`] bytes, with two files: one sector of reserved, one FAT of 16
/// sectors, 16 root entries, 4,090 clusters of a sector (FAT16 has 4,085 at least).
fn fat16_seed() -> Vec<u8> {
    let mut img = vec![0u8; FAT16_BYTES as usize];
    let b = &mut img[..512];
    b[0..3].copy_from_slice(&[0xEB, 0x3C, 0x90]);
    b[11..13].copy_from_slice(&512u16.to_le_bytes());
    b[13] = 1;
    b[14..16].copy_from_slice(&1u16.to_le_bytes());
    b[16] = 1;
    b[17..19].copy_from_slice(&16u16.to_le_bytes());
    b[19..21].copy_from_slice(&4_108u16.to_le_bytes());
    b[21] = 0xF8;
    b[22..24].copy_from_slice(&16u16.to_le_bytes());
    b[38] = 0x29;
    b[43..54].copy_from_slice(b"FARADAY16  ");
    b[510] = 0x55;
    b[511] = 0xAA;
    img[512..516].copy_from_slice(&[0xF8, 0xFF, 0xFF, 0xFF]);
    let mut v = Volume::open(img).unwrap();
    assert_eq!(v.kind(), Kind::Fat16);
    v.create("HELLO.TXT", b"hello").unwrap();
    v.create("a longer name.txt", &[7; 700]).unwrap();
    let mut img = v.into_disk();
    img.truncate(HOT);
    img
}

/// The FAT16 volume with `hot` as its first bytes and zeros after: a write past them is dropped.
struct Overlay {
    hot: Vec<u8>,
}

impl Overlay {
    /// The part of `at..at + len` that is in `hot`, as offsets in it; an error past the partition.
    fn span(&self, at: u64, len: usize) -> Result<(usize, usize), Error> {
        let end = at
            .checked_add(len as u64)
            .filter(|&e| e <= FAT16_BYTES)
            .ok_or(Error::Io)?;
        let n = self.hot.len() as u64;
        Ok((at.min(n) as usize, end.min(n) as usize))
    }
}

impl Disk for Overlay {
    fn size(&self) -> u64 {
        FAT16_BYTES
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Result<(), Error> {
        let (s, e) = self.span(at, buf.len())?;
        buf.fill(0);
        buf[..e - s].copy_from_slice(&self.hot[s..e]);
        Ok(())
    }
    fn write_at(&mut self, at: u64, buf: &[u8]) -> Result<(), Error> {
        let (s, e) = self.span(at, buf.len())?;
        self.hot[s..e].copy_from_slice(&buf[..e - s]);
        Ok(())
    }
}

/// Invariant: No damaged copy of a FAT16 volume's boot sector, FAT or root directory makes a read or a write of it panic or hang.
/// Regression: A FAT16 cluster number or the fixed root's size read from the stick indexes past a buffer or past the partition.
/// Owner: domain
///
/// About six seconds in a debug build, as `hostile_fat`. The fuzz target has no FAT16 seed: a
/// FAT16 volume is two megabytes at least, so the sweep
/// damages its first bytes and reads the rest as zeros.
#[test]
fn hostile_fat16() {
    let seed = fat16_seed();
    faraday_test_support::sweep("fat", &[&seed], |data| {
        exercise(Overlay { hot: data.to_vec() });
    });
}
