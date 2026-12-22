//! faraday-fat's integration tests, one binary (`docs/spec/07-tests.md` §2.6). `judged` and
//! `formatted` run dosfstools and mtools, which Faraday did not write, and skip without them; the
//! others build their volumes in memory and need nothing.

mod crafted;
mod formatted;
mod hostile;
mod judged;
mod reads;
mod wipe;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use faraday_fat::{Disk, Error, Region, format32};

/// The outside programs `judged` and `formatted` run.
const JUDGES: [&str; 8] = [
    "mkfs.fat", "fsck.fat", "fatlabel", "mcopy", "mmd", "mdir", "mdel", "mformat",
];

/// A judge's path: in `FARADAY_FATTOOLS` (a directory holding them all), in `/usr/sbin` or
/// `/sbin`, which a shell that is not a login one may not have on PATH, or on PATH.
fn tool(name: &str) -> PathBuf {
    if let Some(dir) = std::env::var_os("FARADAY_FATTOOLS") {
        return Path::new(&dir).join(name);
    }
    ["/usr/sbin", "/sbin"]
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// Whether every judge is installed; the calling test is skipped, and returns, when one is not.
fn judges() -> bool {
    static MISSING: OnceLock<Option<&str>> = OnceLock::new();
    let missing = MISSING.get_or_init(|| {
        JUDGES
            .into_iter()
            .find(|t| Command::new(tool(t)).arg("--help").output().is_err())
    });
    if let Some(t) = missing {
        faraday_test_support::skip("JUDGES", &format!("{t} is not installed"));
    }
    missing.is_none()
}

/// A test's own scratch folder, removed when it drops.
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = std::env::temp_dir().join(format!("faraday-fat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

/// `fsck.fat -n` finds nothing wrong with the volume.
fn fsck_clean(img: &Path) {
    let out = Command::new(tool("fsck.fat"))
        .args(["-n", "-v"])
        .arg(img)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "fsck.fat found faults:\n{text}");
}

/// An empty FAT32 volume in memory as the Starter formats one: 70,000 sectors, 512-byte
/// clusters, the root directory at cluster 2.
fn blank() -> Vec<u8> {
    let sectors = 70_000u64;
    let mut img = vec![0u8; sectors as usize * 512];
    for r in format32(sectors, 0, 1, None).unwrap().regions() {
        if let Region::Bytes { at, data } = r {
            img[at as usize..at as usize + data.len()].copy_from_slice(&data);
        }
    }
    img
}

/// [`blank`] with these files made on it, in order.
fn with_files(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut v = faraday_fat::Volume::open(blank()).unwrap();
    for (name, bytes) in files {
        v.create(name, bytes).unwrap();
    }
    v.into_disk()
}

/// Bytes that differ along their length, so a cluster out of place shows.
fn pattern(n: usize, seed: u8) -> Vec<u8> {
    (0..n)
        .map(|i| (i as u32 * 31 + u32::from(seed)) as u8)
        .collect()
}

/// Bytes that mark one file, repeated to `n`.
fn marked(mark: &[u8], n: usize) -> Vec<u8> {
    mark.iter().copied().cycle().take(n).collect()
}

/// Whether `needle` is anywhere in `hay`. A volume is mostly zeros: a piece of only zeros is
/// passed over without a search.
fn holds(hay: &[u8], needle: &[u8]) -> bool {
    const PIECE: usize = 1 << 16;
    (0..hay.len()).step_by(PIECE).any(|at| {
        let piece = &hay[at..hay.len().min(at + PIECE + needle.len() - 1)];
        piece.iter().any(|&b| b != 0) && piece.windows(needle.len()).any(|w| w == needle)
    })
}

fn le16(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// A FAT32 volume's entry for cluster `c` set to `v`, in every copy of the FAT.
fn set_fat32(img: &mut [u8], c: u32, v: u32) {
    let fat = le16(img, 14) * le16(img, 11);
    let fat_bytes = le32(img, 36) as usize * le16(img, 11);
    for k in 0..usize::from(img[16]) {
        let e = fat + k * fat_bytes + c as usize * 4;
        img[e..e + 4].copy_from_slice(&v.to_le_bytes());
    }
}

/// A FAT32 volume's entry for cluster `c`, from the first FAT.
fn fat32(img: &[u8], c: u32) -> u32 {
    le32(img, le16(img, 14) * le16(img, 11) + c as usize * 4) & 0x0FFF_FFFF
}

/// Where cluster `c` of a FAT32 volume is, and how many bytes a cluster has.
fn cluster(img: &[u8], c: u32) -> (usize, usize) {
    let bps = le16(img, 11);
    let cb = bps * usize::from(img[13]);
    let data = (le16(img, 14) + usize::from(img[16]) * le32(img, 36) as usize) * bps;
    (data + (c as usize - 2) * cb, cb)
}

/// Where the directory entry of this short name is (the first in the image).
fn entry(img: &[u8], short: &[u8; 11]) -> usize {
    img.windows(11).position(|w| w == short).unwrap()
}

/// The first cluster of the entry at `at`.
fn first_cluster(img: &[u8], at: usize) -> u32 {
    ((le16(img, at + 20) << 16) | le16(img, at + 26)) as u32
}

/// The entry at `at` pointed at cluster `c`.
fn point(img: &mut [u8], at: usize, c: u32) {
    img[at + 20..at + 22].copy_from_slice(&((c >> 16) as u16).to_le_bytes());
    img[at + 26..at + 28].copy_from_slice(&(c as u16).to_le_bytes());
}

/// The entry at `at` made a folder's.
fn make_folder(img: &mut [u8], at: usize) {
    img[at + 11] = 0x10;
    img[at + 28..at + 32].fill(0);
}

/// A partition that counts the reads made of it.
struct Reads {
    bytes: Vec<u8>,
    reads: usize,
}

impl Disk for Reads {
    fn size(&self) -> u64 {
        self.bytes.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.reads += 1;
        self.bytes.read_at(offset, buf)
    }
    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), Error> {
        self.bytes.write_at(offset, buf)
    }
}

/// A stick whose medium misses the writes inside `lost`, while its cache (what `read_at`
/// answers) takes them all: a controller that drops writes, or puts them on other blocks.
struct Lossy {
    cache: Vec<u8>,
    medium: Vec<u8>,
    lost: std::ops::Range<usize>,
}

impl Lossy {
    fn new(img: Vec<u8>, lost: std::ops::Range<usize>) -> Self {
        Self {
            cache: img.clone(),
            medium: img,
            lost,
        }
    }
}

impl Disk for Lossy {
    fn size(&self) -> u64 {
        self.cache.len() as u64
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.cache.read_at(at, buf)
    }
    fn write_at(&mut self, at: u64, buf: &[u8]) -> Result<(), Error> {
        self.cache.write_at(at, buf)?;
        let (s, e) = (at as usize, at as usize + buf.len());
        if !(self.lost.start <= s && e <= self.lost.end) {
            self.medium.write_at(at, buf)?;
        }
        Ok(())
    }
    fn read_back(&mut self, at: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.medium.read_at(at, buf)
    }
}
