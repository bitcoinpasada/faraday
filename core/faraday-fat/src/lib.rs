//! FAT16 and FAT32, read and written in Rust by the unprivileged disk
//! process (`docs/HARDWARE.md`, `docs/SECURITY-MODEL.md`). The kernel has no FAT driver; this is
//! the only code that parses a stick's filesystem.
//!
//! What it does is the subset Faraday needs and nothing more: the files
//! in a partition's root directory are listed, read, created, renamed and
//! deleted. Subdirectories are listed and never entered, but by
//! [`Volume::read_in`] and [`Volume::rewrite_in`], which the Starter alone
//! calls, on a release's own boot partition, for its `EFI/BOOT/BOOTX64.EFI`
//! (`docs/STARTER.md` §4.5). The Starter formats the data partition;
//! nothing else formats one ([`format32`]), and nothing
//! else edits a file in place: a write is a new file, read back, then
//! renamed over the old one by the caller.
//!
//! Every number on the disk is untrusted. The boot sector is checked
//! before anything else is read, every cluster number is checked against
//! the volume before it is followed, every chain is bounded by the
//! volume's cluster count, a FAT32 root directory by the most a FAT
//! directory may hold ([`MAX_ROOT_BYTES`]), and every size is bounded by
//! the caller's limit before memory is allocated for it. The FAT is read
//! a piece at a time ([`FAT_PIECE`]), never whole, so no allocation grows
//! with the volume.
//!
//! Writes go in the order a crash can least hurt: a new file's data,
//! then its clusters in every copy of the FAT, then its directory
//! entries, the short entry last. A crash leaves lost clusters, which a
//! check reclaims, rather than an entry pointing at nothing.
//!
//! FAT12 is refused: no stick is that small.
//!
//! `no_std` + `alloc`.

#![no_std]

extern crate alloc;

mod format;

pub use format::{Format32, FormatError, MIN_CLUSTERS, Region, format32};

use alloc::collections::BTreeSet;
use alloc::collections::btree_map::Entry as MapEntry;
use alloc::vec;
use alloc::vec::Vec;
use faraday_text::{Text, text};
use zeroize::Zeroize;

/// The most a directory holds: FAT numbers a directory's entries with 16
/// bits, 65536 of 32 bytes each. A FAT32 root directory whose chain is
/// longer is not read, and one is not grown past it.
pub const MAX_ROOT_BYTES: usize = 65536 * 32;

/// What [`Volume::wipe`] did to a file's bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wiped {
    /// Zeros were written over every cluster, read back, and the clusters
    /// freed.
    Zeroed,
    /// Only the name was removed: the clusters, which another file may
    /// use, were left as they were.
    NameOnly,
}

/// The most bytes of folders [`Volume::other_files_use`] reads (16 MiB).
const MAX_WALK_BYTES: usize = 16 << 20;

/// How much of the FAT is read at a time when it is searched or counted.
pub const FAT_PIECE: usize = 64 << 10;

/// The most clusters FAT16's 16-bit cluster numbers can name, short of
/// the reserved values at the top.
const FAT16_MAX_CLUSTERS: u32 = 0xFFF4;

/// The most clusters FAT32's 28-bit cluster numbers can name, short of
/// the reserved values at the top.
const FAT32_MAX_CLUSTERS: u32 = 0x0FFF_FFF5;

/// What the filesystem is read from and written to: a partition, as
/// bytes at offsets.
pub trait Disk {
    /// The partition's length in bytes.
    fn size(&self) -> u64;
    /// Fills `buf` from `offset`.
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error>;
    /// Writes `buf` at `offset`.
    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), Error>;
    /// Puts every write so far on the medium.
    fn flush(&mut self) -> Result<(), Error> {
        Ok(())
    }
    /// Fills `buf` from `offset` as the medium holds it, not as a cache
    /// in front of it does: the read that tells a write took. Where a
    /// disk has no cache, this is [`Disk::read_at`].
    fn read_back(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.read_at(offset, buf)
    }
}

/// A partition held in memory: tests and the fuzzer.
impl Disk for Vec<u8> {
    fn size(&self) -> u64 {
        self.as_slice().len() as u64
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        let start = usize::try_from(offset).map_err(|_| Error::Io)?;
        let end = start.checked_add(buf.len()).ok_or(Error::Io)?;
        buf.copy_from_slice(self.get(start..end).ok_or(Error::Io)?);
        Ok(())
    }

    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), Error> {
        let start = usize::try_from(offset).map_err(|_| Error::Io)?;
        let end = start.checked_add(buf.len()).ok_or(Error::Io)?;
        self.get_mut(start..end)
            .ok_or(Error::Io)?
            .copy_from_slice(buf);
        Ok(())
    }
}

/// Why an operation was refused: a kind, which the app words
/// (`faraday_files::fat_text`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The disk could not be read or written there.
    Io,
    /// Not a FAT boot sector, or one whose numbers do not fit together.
    NotFat(Boot),
    /// A FAT12 volume.
    Fat12,
    /// The filesystem contradicts itself: a cluster out of range, a
    /// chain too short or looping.
    Corrupt(Fault),
    /// No file by that name.
    NotFound,
    /// A file by that name is already there.
    Exists,
    /// Not enough free clusters.
    Full,
    /// The root directory has no room for the entries (FAT16's is fixed).
    DirFull,
    /// A name FAT cannot hold.
    Name(BadName),
    /// The file is larger than the caller allows.
    TooLarge,
}

/// What in a boot sector is not FAT's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boot {
    /// No 0x55 0xAA at its end.
    Signature,
    /// A sector size FAT does not have.
    SectorSize,
    /// A cluster size FAT does not have.
    ClusterSize,
    /// No reserved sectors, or no FAT, or more than two.
    NoFat,
    /// A FAT of no size.
    EmptyFat,
    /// The FATs and the root directory are larger than the volume.
    FatsLarger,
    /// More clusters than the FAT can number.
    TooManyClusters,
    /// A FAT32 boot sector with a FAT16 root directory.
    Fat32Root,
    /// More clusters than FAT16 holds.
    Fat16Clusters,
    /// A FAT16 volume with no root directory.
    Fat16NoRoot,
    /// A volume larger than its partition.
    VolumeLarger,
    /// A FAT too small for its clusters.
    FatSmall,
    /// A FAT32 root directory outside the volume.
    RootOutside,
}

/// How a filesystem contradicts itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// A cluster number FAT16 cannot hold.
    ClusterNumber,
    /// A cluster outside the volume.
    ClusterOutside,
    /// A cluster chain that loops.
    Loop,
    /// A top folder longer than FAT allows.
    TopFolderLong,
    /// A folder longer than FAT allows.
    FolderLong,
    /// A file longer than its clusters.
    FileLonger,
    /// A root directory of no clusters.
    EmptyRoot,
    /// A block read back with its old bytes after a write.
    Unwritten,
    /// Two files, or a file and a folder, that share a cluster.
    SharedCluster,
    /// A file whose last cluster the FAT marks free.
    FreeEnd,
    /// Entries in the top folder past its end marker.
    HiddenEntries,
}

/// Why FAT cannot hold a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadName {
    /// An empty name.
    Empty,
    /// Longer than 255 characters.
    Long,
    /// Ending in a space or a dot.
    Ending,
    /// A character FAT does not allow.
    Character,
}

/// Which FAT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 16-bit cluster numbers, a fixed root directory.
    Fat16,
    /// 28-bit cluster numbers, the root directory a cluster chain.
    Fat32,
}

/// One entry of the root directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The long name, or the short one when there is none, for display:
    /// control and direction characters shown as U+FFFD, so two entries
    /// can show the same name.
    pub name: Text,
    /// The name as the disk holds it, which a lookup matches first.
    real: Text,
    /// The size in bytes; 0 for a directory.
    pub size: u32,
    /// A directory, listed and never entered.
    pub dir: bool,
    cluster: u32,
    /// The directory slots it takes, long-name entries first.
    slots: (usize, usize),
    short: [u8; 11],
}

/// The date every entry written here carries: 1980-01-01, FAT's first
/// day. The device keeps no clock it would vouch for.
const DOS_DATE: u16 = (1 << 5) | 1;

const ATTR_RO: u8 = 0x01;
const ATTR_HIDDEN: u8 = 0x02;
const ATTR_SYSTEM: u8 = 0x04;
const ATTR_LABEL: u8 = 0x08;
const ATTR_DIR: u8 = 0x10;
const ATTR_ARCHIVE: u8 = 0x20;
const ATTR_LFN: u8 = ATTR_RO | ATTR_HIDDEN | ATTR_SYSTEM | ATTR_LABEL;

/// The volume label a boot sector states, from its first 512 bytes,
/// without trusting anything else in it: the label of a FAT16 or FAT32
/// extended boot record, by the signature byte that says one is there.
/// What `faraday-grant` reads to keep `FARADAYBOOT` back (`docs/STICK-IDENTITY.md` §5.2).
pub fn boot_sector_label(sector: &[u8]) -> Option<[u8; 11]> {
    if sector.len() < 512 {
        return None;
    }
    let fat16_size = u16::from_le_bytes([sector[22], sector[23]]);
    let (sig, at) = if fat16_size == 0 { (66, 71) } else { (38, 43) };
    if sector[sig] != 0x29 {
        return None;
    }
    let mut label = [0u8; 11];
    label.copy_from_slice(&sector[at..at + 11]);
    Some(label)
}

/// The fields of a boot sector that place a volume's parts, read from its
/// first 512 bytes with nothing checked: a sector that is not FAT's gives
/// numbers all the same, and the caller judges them (`Volume::open`
/// judges its own). Microsoft's FAT specification, §3.1, §3.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootSector {
    /// Bytes per sector (`BPB_BytsPerSec`).
    pub bytes_per_sector: u16,
    /// Sectors per cluster (`BPB_SecPerClus`).
    pub sectors_per_cluster: u8,
    /// Reserved sectors, the boot sector among them (`BPB_RsvdSecCnt`).
    pub reserved: u16,
    /// How many FATs (`BPB_NumFATs`).
    pub fats: u8,
    /// Root directory entries, 0 on FAT32 (`BPB_RootEntCnt`).
    pub root_entries: u16,
    /// Sectors of one FAT: the 16-bit field, or where that is 0 the
    /// 32-bit one (`BPB_FATSz16`, `BPB_FATSz32`).
    pub fat_size: u32,
    /// The root directory's first cluster, without its top four bits
    /// (`BPB_RootClus`).
    pub root_cluster: u32,
    /// Whether the sector has FAT32's layout: no 16-bit FAT size.
    pub fat32: bool,
    /// Where the volume serial number is, in bytes: 67 on FAT32, 39
    /// otherwise.
    pub serial_at: usize,
    /// The serial number (`BS_VolID`), when the extended boot signature
    /// byte (0x29) says there is one.
    pub serial: Option<u32>,
    /// The backup boot sector's sector number (`BPB_BkBootSec`), as
    /// stated: meaningful on FAT32.
    pub backup_boot: u16,
}

impl BootSector {
    /// The fields of `sector`, which is at least 512 bytes; `None` for a
    /// shorter one. Reads whatever bytes are there and never panics.
    pub fn parse(sector: &[u8]) -> Option<Self> {
        if sector.len() < 512 {
            return None;
        }
        let u16_at = |at: usize| u16::from_le_bytes([sector[at], sector[at + 1]]);
        let u32_at = |at: usize| {
            u32::from_le_bytes([sector[at], sector[at + 1], sector[at + 2], sector[at + 3]])
        };
        let fat16_size = u16_at(22);
        let fat32 = fat16_size == 0;
        let (sig, serial_at) = if fat32 { (66, 67) } else { (38, 39) };
        Some(Self {
            bytes_per_sector: u16_at(11),
            sectors_per_cluster: sector[13],
            reserved: u16_at(14),
            fats: sector[16],
            root_entries: u16_at(17),
            fat_size: if fat32 {
                u32_at(36)
            } else {
                u32::from(fat16_size)
            },
            root_cluster: u32_at(44) & 0x0FFF_FFFF,
            fat32,
            serial_at,
            serial: (sector[sig] == 0x29).then(|| u32_at(serial_at)),
            backup_boot: u16_at(50),
        })
    }
}

/// The volume serial number a boot sector states (BS_VolID), by the same
/// signature byte as [`boot_sector_label`]. Two sticks formatted apart
/// have different ones; a stick copied sector for sector has the same.
pub fn boot_sector_serial(sector: &[u8]) -> Option<u32> {
    BootSector::parse(sector)?.serial
}

/// A file's name and its first bytes, or why they were not read.
pub type Head = (Text, Result<Vec<u8>, Error>);

/// An open FAT16 or FAT32 volume.
pub struct Volume<D: Disk> {
    disk: D,
    kind: Kind,
    cluster_bytes: u32,
    fat_start: u64,
    fat_bytes: u64,
    fats: u32,
    root_start: u64,
    root_entries: u32,
    data_start: u64,
    clusters: u32,
    root_cluster: u32,
    fsinfo: Option<u64>,
    /// Where FAT32's backup boot sector is, in bytes.
    backup_boot: Option<u64>,
    label: Option<[u8; 11]>,
    serial: Option<u32>,
    /// The volume's length as its boot sector says, in bytes.
    volume_bytes: u64,
    /// The media byte, which the first FAT entry repeats.
    media: u8,
    /// While a write is checked: the FAT sectors read from the medium,
    /// each once, which `fat_get` answers from.
    direct_fat: Option<alloc::collections::BTreeMap<u64, Vec<u8>>>,
}

/// How far zeroing the free space has gone: the cluster the next step
/// starts at, of `total` clusters, and whether it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zeroed {
    /// The cluster the next step starts at.
    pub next: u32,
    /// The volume's clusters.
    pub total: u32,
    /// Every free cluster is zeros.
    pub done: bool,
}

fn u16_at(b: &[u8], at: usize) -> u32 {
    u32::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

impl<D: Disk> Volume<D> {
    /// Reads and checks the boot sector.
    pub fn open(mut disk: D) -> Result<Self, Error> {
        let mut bs = [0u8; 512];
        disk.read_at(0, &mut bs)?;
        if bs[510] != 0x55 || bs[511] != 0xAA {
            return Err(Error::NotFat(Boot::Signature));
        }
        let bps = u16_at(&bs, 11);
        if !matches!(bps, 512 | 1024 | 2048 | 4096) {
            return Err(Error::NotFat(Boot::SectorSize));
        }
        let spc = u32::from(bs[13]);
        if spc == 0 || !spc.is_power_of_two() || spc * bps > 64 * 1024 {
            return Err(Error::NotFat(Boot::ClusterSize));
        }
        let reserved = u16_at(&bs, 14);
        let fats = u32::from(bs[16]);
        if reserved == 0 || !(1..=2).contains(&fats) {
            return Err(Error::NotFat(Boot::NoFat));
        }
        let root_entries = u16_at(&bs, 17);
        let total = match u16_at(&bs, 19) {
            0 => u32_at(&bs, 32),
            n => n,
        };
        let fat16_size = u16_at(&bs, 22);
        let fat_size = match fat16_size {
            0 => u32_at(&bs, 36),
            n => n,
        };
        if fat_size == 0 {
            return Err(Error::NotFat(Boot::EmptyFat));
        }
        let root_sectors = (root_entries * 32).div_ceil(bps);
        let meta =
            u64::from(reserved) + u64::from(fats) * u64::from(fat_size) + u64::from(root_sectors);
        let data_sectors = u64::from(total)
            .checked_sub(meta)
            .ok_or(Error::NotFat(Boot::FatsLarger))?;
        let clusters = u32::try_from(data_sectors / u64::from(spc))
            .map_err(|_| Error::NotFat(Boot::TooManyClusters))?;
        // The boot sector says which FAT it is, as Linux reads it: a FAT32
        // boot sector has no 16-bit FAT size and no fixed root. The
        // cluster count decides only between FAT12 and FAT16; tools such
        // as mtools make FAT32 volumes smaller than the specification's
        // 65525 clusters, and every system reads them.
        let kind = if fat16_size == 0 {
            if root_entries != 0 {
                return Err(Error::NotFat(Boot::Fat32Root));
            }
            if clusters > FAT32_MAX_CLUSTERS {
                return Err(Error::NotFat(Boot::TooManyClusters));
            }
            Kind::Fat32
        } else if clusters < 4085 {
            return Err(Error::Fat12);
        } else {
            if clusters > FAT16_MAX_CLUSTERS {
                return Err(Error::NotFat(Boot::Fat16Clusters));
            }
            if root_entries == 0 {
                return Err(Error::NotFat(Boot::Fat16NoRoot));
            }
            Kind::Fat16
        };
        if u64::from(total) * u64::from(bps) > disk.size() {
            return Err(Error::NotFat(Boot::VolumeLarger));
        }
        let entry = if kind == Kind::Fat16 { 2 } else { 4 };
        let fat_bytes = u64::from(fat_size) * u64::from(bps);
        if fat_bytes < (u64::from(clusters) + 2) * entry {
            return Err(Error::NotFat(Boot::FatSmall));
        }
        let bps = u64::from(bps);
        let fat_start = u64::from(reserved) * bps;
        let root_start = fat_start + u64::from(fats) * fat_bytes;
        let data_start = root_start + u64::from(root_sectors) * bps;
        let (root_cluster, fsinfo, backup_boot) = match kind {
            Kind::Fat16 => (0, None, None),
            Kind::Fat32 => {
                let sector = |at: u32| {
                    (at != 0 && at != 0xFFFF && at < reserved).then(|| u64::from(at) * bps)
                };
                (
                    u32_at(&bs, 44) & 0x0FFF_FFFF,
                    sector(u16_at(&bs, 48)),
                    sector(u16_at(&bs, 50)),
                )
            }
        };
        let mut v = Volume {
            disk,
            kind,
            cluster_bytes: spc * bps as u32,
            fat_start,
            fat_bytes,
            fats,
            root_start,
            root_entries,
            data_start,
            clusters,
            root_cluster,
            fsinfo,
            backup_boot,
            label: boot_sector_label(&bs),
            serial: boot_sector_serial(&bs),
            volume_bytes: u64::from(total) * bps,
            media: bs[21],
            direct_fat: None,
        };
        if kind == Kind::Fat32 && !v.valid(root_cluster) {
            return Err(Error::NotFat(Boot::RootOutside));
        }
        // An FSInfo sector without its signatures is not one.
        if let Some(at) = v.fsinfo {
            let mut s = [0u8; 512];
            v.disk.read_at(at, &mut s)?;
            if u32_at(&s, 0) != 0x4161_5252 || u32_at(&s, 484) != 0x6141_7272 {
                v.fsinfo = None;
            }
        }
        Ok(v)
    }

    /// Which FAT this is.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The label in the boot sector, trimmed, when there is one.
    pub fn label(&self) -> Option<Text> {
        let l = self.label?;
        let s: Text = l.iter().map(|&b| char::from(b)).collect();
        let s = s.trim_end();
        // not wording: the label FAT writes for none, compared
        (!s.is_empty() && s != "NO NAME").then(|| printable(s))
    }

    /// The volume serial number in the boot sector, when there is one.
    pub fn serial(&self) -> Option<u32> {
        self.serial
    }

    /// Costs a read of the root directory: the volume's label as a person
    /// sees it, trimmed. The root directory's volume-label entry is what
    /// Windows shows and writes (Microsoft's FAT specification, §6); a
    /// volume with none has its boot sector's, and `NO NAME` is none.
    pub fn volume_label(&mut self) -> Result<Option<Text>, Error> {
        let raw = match self.label_slot()? {
            Some((_, name)) => Some(name),
            None => self.label,
        };
        Ok(raw.and_then(|l| {
            let s: Text = l.iter().map(|&b| char::from(b)).collect();
            let s = s.trim_end();
            // not wording: the label FAT writes for none, compared
            (!s.is_empty() && s != "NO NAME").then(|| printable(s))
        }))
    }

    /// Costs a read of the root directory: the slot of its volume-label
    /// entry and the label it holds, when it has one.
    fn label_slot(&mut self) -> Result<Option<(usize, [u8; 11])>, Error> {
        let chain = self.root_chain()?;
        let bytes = self.root_bytes(&chain)?;
        for (i, e) in bytes.chunks_exact(32).enumerate() {
            match e[0] {
                0 => break,
                0xE5 => continue,
                _ => {}
            }
            let attr = e[11];
            if attr & 0x3F != ATTR_LFN && attr & ATTR_LABEL != 0 && attr & ATTR_DIR == 0 {
                let mut name = [0u8; 11];
                name.copy_from_slice(&e[..11]);
                return Ok(Some((i, name)));
            }
        }
        Ok(None)
    }

    /// Changes the bytes `at` of the boot sector and, on FAT32, of the
    /// backup boot sector it names, where each carries the extended boot
    /// signature: what the label and the serial are written to.
    fn boot_sectors(&mut self, at32: usize, at16: usize, bytes: &[u8]) -> Result<(), Error> {
        let at = if self.kind == Kind::Fat32 { at32 } else { at16 };
        let sig = if self.kind == Kind::Fat32 { 66 } else { 38 };
        let mut places = vec![0u64];
        places.extend(self.backup_boot);
        for place in places {
            let mut s = [0u8; 512];
            self.disk.read_at(place, &mut s)?;
            if s[510] != 0x55 || s[511] != 0xAA || s[sig] != 0x29 {
                continue;
            }
            s[at..at + bytes.len()].copy_from_slice(bytes);
            self.disk.write_at(place, &s)?;
        }
        Ok(())
    }

    /// Costs a read and a write of the root directory: names the volume
    /// `label` ([`label_bytes`]), or takes its name away with `None`. The
    /// label goes in the boot sector, the backup boot sector on FAT32, and
    /// the root directory's volume-label entry, which is what Windows
    /// shows (Microsoft's FAT specification, §3.2, §6); with none, the
    /// boot sector says `NO NAME` and the root directory has no entry, as
    /// `mkfs.fat` makes a volume with no label (`docs/STICK-IDENTITY.md`
    /// §6).
    pub fn set_label(&mut self, label: Option<[u8; 11]>) -> Result<(), Error> {
        let boot = label.unwrap_or(*b"NO NAME    ");
        self.boot_sectors(71, 43, &boot)?;
        let slot = self.label_slot()?;
        match (slot, label) {
            (Some((i, _)), Some(name)) => {
                let chain = self.root_chain()?;
                let at = self.slot_at(&chain, i);
                self.disk.write_at(at, &name)?;
            }
            (Some((i, _)), None) => {
                let chain = self.root_chain()?;
                let at = self.slot_at(&chain, i);
                self.disk.write_at(at, &[0xE5])?;
            }
            (None, Some(name)) => {
                let mut e = [0u8; 32];
                e[..11].copy_from_slice(&name);
                e[11] = ATTR_LABEL;
                e[24..26].copy_from_slice(&DOS_DATE.to_le_bytes());
                let (chain, start) = self.free_run(1)?;
                let at = self.slot_at(&chain, start);
                self.disk.write_at(at, &e)?;
            }
            (None, None) => {}
        }
        self.label = Some(boot);
        self.disk.flush()
    }

    /// Writes the volume serial number (`BS_VolID`) to the boot sector
    /// and, on FAT32, the backup boot sector: a stick's own, in place of
    /// the one every copy of an image has (`docs/STICK-IDENTITY.md` §7).
    pub fn set_serial(&mut self, serial: u32) -> Result<(), Error> {
        self.boot_sectors(67, 39, &serial.to_le_bytes())?;
        self.serial = Some(serial);
        self.disk.flush()
    }

    /// Gives the disk back.
    pub fn into_disk(self) -> D {
        self.disk
    }

    /// Puts every write so far on the medium.
    pub fn flush(&mut self) -> Result<(), Error> {
        self.disk.flush()
    }

    fn valid(&self, c: u32) -> bool {
        c >= 2 && c < self.clusters + 2
    }

    fn eoc(&self) -> u32 {
        match self.kind {
            Kind::Fat16 => 0xFFFF,
            Kind::Fat32 => 0x0FFF_FFFF,
        }
    }

    fn is_end(&self, v: u32) -> bool {
        match self.kind {
            Kind::Fat16 => v >= 0xFFF8,
            Kind::Fat32 => v >= 0x0FFF_FFF8,
        }
    }

    fn fat_entry_at(&self, c: u32) -> u64 {
        let size = if self.kind == Kind::Fat16 { 2 } else { 4 };
        self.fat_start + u64::from(c) * size
    }

    fn fat_get(&mut self, c: u32) -> Result<u32, Error> {
        let at = self.fat_entry_at(c);
        let n = if self.kind == Kind::Fat16 { 2 } else { 4 };
        let mut b = [0u8; 4];
        if let Some(seen) = &mut self.direct_fat {
            // A whole 512-byte sector from the medium, once.
            let sector = at - at % 512;
            let held = match seen.entry(sector) {
                MapEntry::Occupied(o) => o.into_mut(),
                MapEntry::Vacant(v) => {
                    let mut s = vec![0u8; 512];
                    self.disk.read_back(sector, &mut s)?;
                    v.insert(s)
                }
            };
            let off = (at - sector) as usize;
            b[..n].copy_from_slice(&held[off..off + n]);
        } else {
            self.disk.read_at(at, &mut b[..n])?;
        }
        Ok(match self.kind {
            Kind::Fat16 => u32::from(u16::from_le_bytes([b[0], b[1]])),
            Kind::Fat32 => u32::from_le_bytes(b) & 0x0FFF_FFFF,
        })
    }

    /// Reads from the medium when a write is being checked.
    fn read_dir_bytes(&mut self, at: u64, buf: &mut [u8]) -> Result<(), Error> {
        if self.direct_fat.is_some() {
            self.disk.read_back(at, buf)
        } else {
            self.disk.read_at(at, buf)
        }
    }

    /// Sets a cluster's entry in every copy of the FAT.
    fn fat_set(&mut self, c: u32, v: u32) -> Result<(), Error> {
        for k in 0..u64::from(self.fats) {
            let at = self.fat_entry_at(c) + k * self.fat_bytes;
            match self.kind {
                Kind::Fat16 => {
                    let v = u16::try_from(v).map_err(|_| Error::Corrupt(Fault::ClusterNumber))?;
                    self.disk.write_at(at, &v.to_le_bytes())?
                }
                Kind::Fat32 => {
                    // The top four bits are reserved and kept.
                    let mut b = [0u8; 4];
                    self.disk.read_at(at, &mut b)?;
                    let top = u32::from_le_bytes(b) & 0xF000_0000;
                    self.disk
                        .write_at(at, &(top | (v & 0x0FFF_FFFF)).to_le_bytes())?;
                }
            }
        }
        Ok(())
    }

    /// The clusters of a file's chain when it ends exactly where its size
    /// says, and None when it is longer (or loops): the walk stops one
    /// cluster past what the size needs, so a hostile chain is not walked
    /// to its end, and a size needing more clusters than the volume has is
    /// None at once.
    fn exact_chain(&mut self, e: &Entry) -> Result<Option<Vec<u32>>, Error> {
        let need = (e.size as usize).div_ceil(self.cluster_bytes as usize);
        if need > self.clusters as usize {
            return Ok(None);
        }
        let mut out = Vec::with_capacity(need.min(1 << 16));
        let mut c = e.cluster;
        loop {
            if !self.valid(c) {
                return Err(Error::Corrupt(Fault::ClusterOutside));
            }
            if out.len() > need {
                return Ok(None);
            }
            out.push(c);
            let next = self.fat_get(c)?;
            if self.is_end(next) {
                return Ok((out.len() == need).then_some(out));
            }
            c = next;
        }
    }

    /// The clusters of a chain, in order, bounded by the volume.
    fn chain(&mut self, first: u32) -> Result<Vec<u32>, Error> {
        self.chain_within(first, self.clusters, Fault::Loop)
    }

    /// The clusters of a chain, in order, refused as `too_long` past
    /// `max` of them.
    fn chain_within(&mut self, first: u32, max: u32, too_long: Fault) -> Result<Vec<u32>, Error> {
        let mut out = Vec::new();
        let mut c = first;
        loop {
            if !self.valid(c) {
                return Err(Error::Corrupt(Fault::ClusterOutside));
            }
            if out.len() as u32 >= max {
                return Err(Error::Corrupt(too_long));
            }
            out.push(c);
            let next = self.fat_get(c)?;
            if self.is_end(next) {
                return Ok(out);
            }
            c = next;
        }
    }

    /// The first `n` clusters of a chain: all a file of its size uses,
    /// none of them twice. What follows them, if anything, is not
    /// followed.
    fn chain_start(&mut self, first: u32, n: usize) -> Result<Vec<u32>, Error> {
        // No chain has more clusters than the volume: a longer one only
        // loops, and is refused before it is walked.
        if n > self.clusters as usize {
            return Err(Error::Corrupt(Fault::Loop));
        }
        let mut out = Vec::with_capacity(n);
        let mut seen = Bits::new(self.clusters + 2);
        let mut c = first;
        while out.len() < n {
            if !self.valid(c) {
                return Err(Error::Corrupt(Fault::ClusterOutside));
            }
            // A cluster twice: the chain loops back on itself, and is
            // refused at the second visit, so the walk is never longer
            // than the volume's clusters.
            if !seen.insert(c) {
                return Err(Error::Corrupt(Fault::Loop));
            }
            out.push(c);
            if out.len() == n {
                break;
            }
            let next = self.fat_get(c)?;
            if self.is_end(next) {
                return Err(Error::Corrupt(Fault::FileLonger));
            }
            c = next;
        }
        Ok(out)
    }

    /// The most clusters a FAT32 root directory may have.
    fn max_root_clusters(&self) -> u32 {
        (MAX_ROOT_BYTES as u32 / self.cluster_bytes).max(1)
    }

    fn cluster_at(&self, c: u32) -> u64 {
        self.data_start + u64::from(c - 2) * u64::from(self.cluster_bytes)
    }

    /// The root directory's clusters (FAT32), or none (FAT16).
    fn root_chain(&mut self) -> Result<Vec<u32>, Error> {
        match self.kind {
            Kind::Fat16 => Ok(Vec::new()),
            Kind::Fat32 => self.chain_within(
                self.root_cluster,
                self.max_root_clusters(),
                Fault::TopFolderLong,
            ),
        }
    }

    fn slots(&self, chain: &[u32]) -> usize {
        match self.kind {
            Kind::Fat16 => self.root_entries as usize,
            Kind::Fat32 => chain.len() * (self.cluster_bytes as usize / 32),
        }
    }

    fn slot_at(&self, chain: &[u32], i: usize) -> u64 {
        match self.kind {
            Kind::Fat16 => self.root_start + i as u64 * 32,
            Kind::Fat32 => {
                let per = self.cluster_bytes as usize / 32;
                self.cluster_at(chain[i / per]) + (i % per) as u64 * 32
            }
        }
    }

    /// The root directory's bytes, every slot.
    fn root_bytes(&mut self, chain: &[u32]) -> Result<Vec<u8>, Error> {
        match self.kind {
            Kind::Fat16 => {
                let mut b = vec![0u8; self.root_entries as usize * 32];
                self.read_dir_bytes(self.root_start, &mut b)?;
                Ok(b)
            }
            Kind::Fat32 => self.chain_bytes(chain),
        }
    }

    /// The bytes of a chain's clusters, in order.
    fn chain_bytes(&mut self, chain: &[u32]) -> Result<Vec<u8>, Error> {
        let n = self.cluster_bytes as usize;
        let mut b = vec![0u8; chain.len() * n];
        for (k, &c) in chain.iter().enumerate() {
            let at = self.cluster_at(c);
            self.read_dir_bytes(at, &mut b[k * n..(k + 1) * n])?;
        }
        Ok(b)
    }

    /// The root directory's files and directories.
    pub fn list(&mut self) -> Result<Vec<Entry>, Error> {
        let chain = self.root_chain()?;
        let bytes = self.root_bytes(&chain)?;
        Ok(parse_dir(&bytes))
    }

    fn find(&mut self, name: &str) -> Result<Option<Entry>, Error> {
        Ok(pick_named(self.list()?, name, None))
    }

    /// Whether any entry, file or folder, is called `name` by its real or
    /// its shown name, ignoring case: true for a name two entries share,
    /// which [`Volume::find`] reads as none.
    fn taken(&mut self, name: &str) -> Result<bool, Error> {
        Ok(self
            .list()?
            .iter()
            .any(|e| same_name(&e.real, name) || same_name(&e.name, name)))
    }

    /// A file's contents, from its entry, refused when larger than `max`
    /// bytes.
    fn read_entry(&mut self, e: &Entry, max: u32, back: bool) -> Result<Vec<u8>, Error> {
        if e.size > max {
            return Err(Error::TooLarge);
        }
        if e.size == 0 {
            return Ok(Vec::new());
        }
        let size = e.size as usize;
        let cb = self.cluster_bytes as usize;
        let chain = self.chain_start(e.cluster, size.div_ceil(cb))?;
        // The last cluster's entry too: one marked free is a file a later
        // write would land on. A read-back wants it to end the chain: one
        // that does not is one a stick dropped the write of.
        let last = *chain.last().ok_or(Error::Corrupt(Fault::FileLonger))?;
        let next = self.fat_get(last)?;
        if next == 0 {
            return Err(Error::Corrupt(Fault::FreeEnd));
        }
        if back && !self.is_end(next) {
            return Err(Error::Corrupt(Fault::Unwritten));
        }
        // Wiped if a read fails part way.
        let mut out = zeroize::Zeroizing::new(vec![0u8; size]);
        for (k, part) in out.chunks_mut(cb).enumerate() {
            let at = self.cluster_at(chain[k]);
            if back {
                self.disk.read_back(at, part)?;
            } else {
                self.disk.read_at(at, part)?;
            }
        }
        Ok(core::mem::take(&mut *out))
    }

    /// A file's contents, refused when larger than `max` bytes.
    pub fn read(&mut self, name: &str, max: u32) -> Result<Vec<u8>, Error> {
        let e = self.find(name)?.filter(|e| !e.dir).ok_or(Error::NotFound)?;
        self.read_entry(&e, max, false)
    }

    /// A file's contents as the medium holds them ([`Disk::read_back`]),
    /// for the read that checks a write.
    pub fn read_checked(&mut self, name: &str, max: u32) -> Result<Vec<u8>, Error> {
        // The directory and the FAT sectors the chain uses come from the
        // medium too, each sector once: a stick that dropped or wrapped
        // their writes is caught.
        self.direct_fat = Some(Default::default());
        let out = self
            .find(name)
            .and_then(|e| e.filter(|e| !e.dir).ok_or(Error::NotFound))
            .and_then(|e| self.read_entry(&e, max, true));
        self.direct_fat = None;
        out
    }

    /// A file's length and its `len` bytes from `from` (fewer where it
    /// ends first), refused when the file is larger than `max` bytes.
    /// Reads the clusters that hold the piece and not the rest.
    pub fn read_part(
        &mut self,
        name: &str,
        from: u64,
        len: usize,
        max: u32,
    ) -> Result<(u32, Vec<u8>), Error> {
        let e = self.find(name)?.filter(|e| !e.dir).ok_or(Error::NotFound)?;
        if e.size > max {
            return Err(Error::TooLarge);
        }
        let start = from.min(u64::from(e.size)) as usize;
        let end = start.saturating_add(len).min(e.size as usize);
        if start >= end {
            return Ok((e.size, Vec::new()));
        }
        let cb = self.cluster_bytes as usize;
        // The whole file's chain, as a whole read walks it: a last cluster
        // marked free is refused here too.
        let chain = self.chain_start(e.cluster, (e.size as usize).div_ceil(cb))?;
        let last = *chain.last().ok_or(Error::Corrupt(Fault::FileLonger))?;
        if self.fat_get(last)? == 0 {
            return Err(Error::Corrupt(Fault::FreeEnd));
        }
        let first = start / cb;
        // The clusters as read, wiped when this returns, the error path's too.
        let mut whole = zeroize::Zeroizing::new(vec![0u8; end.div_ceil(cb) * cb - first * cb]);
        for (k, part) in whole.chunks_mut(cb).enumerate() {
            let at = self.cluster_at(chain[first + k]);
            self.disk.read_at(at, part)?;
        }
        let skip = start - first * cb;
        let mut out = Vec::new();
        out.try_reserve_exact(end - start)
            .map_err(|_| Error::TooLarge)?;
        out.extend_from_slice(&whole[skip..skip + (end - start)]);
        Ok((e.size, out))
    }

    /// A file's first `n` bytes (fewer where it is shorter), refused when
    /// the file is larger than `max` bytes. Reads the first cluster of
    /// the file and not the rest.
    pub fn head(&mut self, name: &str, n: usize, max: u32) -> Result<Vec<u8>, Error> {
        let e = self.find(name)?.filter(|e| !e.dir).ok_or(Error::NotFound)?;
        self.head_entry(&e, n, max)
    }

    fn head_entry(&mut self, e: &Entry, n: usize, max: u32) -> Result<Vec<u8>, Error> {
        if e.size > max {
            return Err(Error::TooLarge);
        }
        let size = (e.size as usize).min(n);
        if size == 0 {
            return Ok(Vec::new());
        }
        let cb = self.cluster_bytes as usize;
        let chain = self.chain_start(e.cluster, size.div_ceil(cb))?;
        let mut out = zeroize::Zeroizing::new(vec![0u8; size]);
        for (k, part) in out.chunks_mut(cb).enumerate() {
            let at = self.cluster_at(chain[k]);
            self.disk.read_at(at, part)?;
        }
        Ok(core::mem::take(&mut *out))
    }

    /// The first `n` bytes of each file `pick` takes, from one pass of the
    /// directory: each as [`Volume::head`] reads it, by its own entry.
    pub fn heads(
        &mut self,
        pick: &mut dyn FnMut(&str, u32) -> bool,
        n: usize,
        max: u32,
    ) -> Result<Vec<Head>, Error> {
        let mut out = Vec::new();
        for e in self.list()? {
            if !e.dir && pick(&e.name, e.size) {
                let b = self.head_entry(&e, n, max);
                out.push((e.name, b));
            }
        }
        Ok(out)
    }

    /// Every cluster's FAT entry from `from` on, in order, read a
    /// [`FAT_PIECE`] at a time, handed to `each` until it returns false.
    /// Returns the cluster it stopped before: the end when it did not.
    fn scan_fat(
        &mut self,
        from: u32,
        mut each: impl FnMut(u32, u32) -> bool,
    ) -> Result<u32, Error> {
        let size: usize = if self.kind == Kind::Fat16 { 2 } else { 4 };
        let end = self.clusters + 2;
        let per = (FAT_PIECE / size) as u32;
        let mut piece = vec![0u8; FAT_PIECE];
        let mut c = from.max(2);
        while c < end {
            let n = per.min(end - c);
            let bytes = &mut piece[..n as usize * size];
            self.disk.read_at(self.fat_entry_at(c), bytes)?;
            for (k, e) in bytes.chunks_exact(size).enumerate() {
                let v = if size == 2 {
                    u16_at(e, 0)
                } else {
                    u32_at(e, 0) & 0x0FFF_FFFF
                };
                if !each(c + k as u32, v) {
                    return Ok(c + k as u32);
                }
            }
            c += n;
        }
        Ok(end)
    }

    /// Free clusters, enough for `n`, lowest first.
    fn free_clusters(&mut self, n: usize) -> Result<Vec<u32>, Error> {
        let mut out = Vec::with_capacity(n);
        if n == 0 {
            return Ok(out);
        }
        self.scan_fat(2, |c, v| {
            if v == 0 {
                out.push(c);
            }
            out.len() < n
        })?;
        if out.len() == n {
            Ok(out)
        } else {
            Err(Error::Full)
        }
    }

    /// FSInfo's free count and next free cluster, marked unknown: a
    /// count this code kept would be one more number to get wrong.
    fn fsinfo_unknown(&mut self) -> Result<(), Error> {
        if let Some(at) = self.fsinfo {
            self.disk.write_at(at + 488, &[0xFF; 8])?;
        }
        Ok(())
    }

    /// Writes `data` into newly taken clusters, chained. Returns the
    /// clusters, in order; none for an empty file.
    fn store(&mut self, data: &[u8]) -> Result<Vec<u32>, Error> {
        let cb = self.cluster_bytes as usize;
        let n = data.len().div_ceil(cb);
        let taken = self.free_clusters(n)?;
        // One cluster's buffer for the whole file, written over with zeros
        // once done: what is written may be a secret, and the disk process
        // that writes it outlives the app.
        let mut block = vec![0u8; cb];
        let mut wrote = Ok(());
        for (k, &c) in taken.iter().enumerate() {
            let part = &data[k * cb..data.len().min((k + 1) * cb)];
            block.fill(0);
            block[..part.len()].copy_from_slice(part);
            let at = self.cluster_at(c);
            wrote = self.disk.write_at(at, &block);
            if wrote.is_err() {
                break;
            }
        }
        block.zeroize();
        wrote?;
        for (k, &c) in taken.iter().enumerate() {
            let next = taken.get(k + 1).copied().unwrap_or(self.eoc());
            self.fat_set(c, next)?;
        }
        self.fsinfo_unknown()?;
        Ok(taken)
    }

    /// Frees exactly `clusters`, the ones the caller took or checked; the
    /// FAT is not read again for them.
    fn free_chain(&mut self, clusters: &[u32]) -> Result<(), Error> {
        if clusters.is_empty() {
            return Ok(());
        }
        for &c in clusters {
            self.fat_set(c, 0)?;
        }
        self.fsinfo_unknown()
    }

    /// `count` consecutive free slots in the root directory, growing a
    /// FAT32 root by a cluster when there are none.
    fn free_run(&mut self, count: usize) -> Result<(Vec<u32>, usize), Error> {
        for _ in 0..2 {
            let chain = self.root_chain()?;
            let bytes = self.root_bytes(&chain)?;
            let mut run = 0;
            // Past the first end marker, every slot must be zero: an entry
            // there is one no listing shows, and a write beside it would
            // show it.
            let end = bytes.chunks_exact(32).position(|e| e[0] == 0);
            let hidden = end.is_some_and(|z| bytes[z * 32..].iter().any(|&b| b != 0));
            for i in 0..self.slots(&chain) {
                let first = bytes[i * 32];
                if first == 0 && hidden {
                    return Err(Error::Corrupt(Fault::HiddenEntries));
                }
                if first == 0 || first == 0xE5 {
                    run += 1;
                    if run == count {
                        return Ok((chain, i + 1 - count));
                    }
                } else {
                    run = 0;
                }
            }
            if self.kind == Kind::Fat16 || chain.len() as u32 >= self.max_root_clusters() {
                return Err(Error::DirFull);
            }
            // A new, empty cluster at the end of the root's chain.
            let last = *chain.last().ok_or(Error::Corrupt(Fault::EmptyRoot))?;
            let c = *self.free_clusters(1)?.first().ok_or(Error::Full)?;
            let zero = vec![0u8; self.cluster_bytes as usize];
            let at = self.cluster_at(c);
            self.disk.write_at(at, &zero)?;
            self.fat_set(c, self.eoc())?;
            self.fat_set(last, c)?;
            self.fsinfo_unknown()?;
        }
        Err(Error::DirFull)
    }

    /// Writes a name's entries for a file at `cluster` of `size` bytes.
    fn write_entries(&mut self, name: &str, cluster: u32, size: u32) -> Result<(), Error> {
        let taken: Vec<[u8; 11]> = self.list()?.iter().map(|e| e.short).collect();
        let (short, long) = short_name(name, &taken)?;
        let mut entries: Vec<[u8; 32]> = Vec::new();
        if let Some(units) = &long {
            let sum = checksum(&short);
            let parts = units.len().div_ceil(13);
            for p in (0..parts).rev() {
                let mut e = [0u8; 32];
                e[0] = (p as u8 + 1) | if p + 1 == parts { 0x40 } else { 0 };
                e[11] = ATTR_LFN;
                e[13] = sum;
                for (k, at) in LFN_AT.iter().enumerate() {
                    let i = p * 13 + k;
                    let u: u16 = match i.cmp(&units.len()) {
                        core::cmp::Ordering::Less => units[i],
                        core::cmp::Ordering::Equal => 0,
                        core::cmp::Ordering::Greater => 0xFFFF,
                    };
                    e[*at..*at + 2].copy_from_slice(&u.to_le_bytes());
                }
                entries.push(e);
            }
        }
        let mut e = [0u8; 32];
        e[..11].copy_from_slice(&short);
        e[11] = ATTR_ARCHIVE;
        e[16..18].copy_from_slice(&DOS_DATE.to_le_bytes());
        e[18..20].copy_from_slice(&DOS_DATE.to_le_bytes());
        e[20..22].copy_from_slice(&((cluster >> 16) as u16).to_le_bytes());
        e[24..26].copy_from_slice(&DOS_DATE.to_le_bytes());
        e[26..28].copy_from_slice(&(cluster as u16).to_le_bytes());
        e[28..32].copy_from_slice(&size.to_le_bytes());
        entries.push(e);
        let (chain, start) = self.free_run(entries.len())?;
        // The short entry is written last: until it is there, the long
        // name belongs to nothing.
        for (k, e) in entries.iter().enumerate() {
            let at = self.slot_at(&chain, start + k);
            self.disk.write_at(at, e)?;
        }
        Ok(())
    }

    fn erase_entries(&mut self, e: &Entry) -> Result<(), Error> {
        let chain = self.root_chain()?;
        for i in e.slots.0..=e.slots.1 {
            let at = self.slot_at(&chain, i);
            self.disk.write_at(at, &[0xE5])?;
        }
        Ok(())
    }

    /// A new file. Refused when the name is taken.
    pub fn create(&mut self, name: &str, data: &[u8]) -> Result<(), Error> {
        check_name(name)?;
        let size = u32::try_from(data.len()).map_err(|_| Error::TooLarge)?;
        if self.taken(name)? {
            return Err(Error::Exists);
        }
        let taken = self.store(data)?;
        let first = taken.first().copied().unwrap_or(0);
        if let Err(e) = self.write_entries(name, first, size) {
            // The clusters go back: no entry points at them.
            self.free_chain(&taken)?;
            return Err(e);
        }
        Ok(())
    }

    /// Gives a file another name. Refused when the new name is taken.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), Error> {
        check_name(to)?;
        let e = self.find(from)?.filter(|e| !e.dir).ok_or(Error::NotFound)?;
        if !same_name(from, to) && self.taken(to)? {
            return Err(Error::Exists);
        }
        // The new entries reach the medium before the old are erased, so
        // a cut leaves the file under a name, or under both (and a delete
        // of one then leaves the other whole).
        self.write_entries(to, e.cluster, e.size)?;
        self.disk.flush()?;
        self.erase_entries(&e)
    }

    /// Costs a read of the root and of each folder below it once, each
    /// FAT entry of a chain once (a chain stops at a cluster already
    /// walked; two bitmaps of one bit per cluster of the volume, at most
    /// 32 MiB each, and the file's own chain list, which is bounded by its
    /// size, are held): whether a cluster of `mine` is used by any file or folder
    /// other than the root entry at `slots`, or by the FAT32 root itself.
    /// True too when a chain or folder cannot be followed, a folder's chain
    /// is longer than a root may be, or the folders read pass
    /// [`MAX_WALK_BYTES`], since what is not followed may use them.
    fn other_files_use(&mut self, mine: &[u32], slots: (usize, usize)) -> Result<bool, Error> {
        let mut own = Bits::new(self.clusters + 2);
        for &c in mine {
            own.insert(c);
        }
        let root = self.root_chain()?;
        if root.iter().any(|&c| own.has(c)) {
            return Ok(true);
        }
        let mut walked = Bits::new(self.clusters + 2);
        let mut folders: BTreeSet<u32> = BTreeSet::new();
        let mut read = 0usize;
        let mut todo: Vec<Entry> = parse_dir(&self.root_bytes(&root)?)
            .into_iter()
            .filter(|o| o.slots != slots)
            .collect();
        while let Some(o) = todo.pop() {
            if o.cluster == 0 {
                continue;
            }
            // A folder read already is not read again.
            if o.dir && folders.contains(&o.cluster) {
                continue;
            }
            let max = if o.dir {
                self.max_root_clusters()
            } else {
                self.clusters
            };
            let mut theirs = Vec::new();
            let mut c = o.cluster;
            loop {
                if !self.valid(c) || theirs.len() as u32 >= max || own.has(c) {
                    return Ok(true);
                }
                if !walked.insert(c) {
                    // Walked already: its rest was compared then. A folder
                    // that shares a cluster is not read.
                    if o.dir {
                        return Ok(true);
                    }
                    break;
                }
                if o.dir {
                    theirs.push(c);
                }
                let Ok(next) = self.fat_get(c) else {
                    return Ok(true);
                };
                if self.is_end(next) {
                    break;
                }
                c = next;
            }
            if o.dir {
                folders.insert(o.cluster);
                read += theirs.len() * self.cluster_bytes as usize;
                if read > MAX_WALK_BYTES {
                    return Ok(true);
                }
                let Ok(bytes) = self.chain_bytes(&theirs) else {
                    return Ok(true);
                };
                todo.extend(parse_dir(&bytes));
            }
        }
        Ok(false)
    }

    /// Removes a file the way it cannot be read back from the volume:
    /// zeros over every cluster it holds, put on the medium and read back,
    /// then its directory entries, its name with them, cleared and its
    /// clusters freed ([`Wiped::Zeroed`]). Only the name goes, and the
    /// bytes stay ([`Wiped::NameOnly`]), when the chain is longer than its
    /// size needs, a cluster of it is another file's (in a folder too) or
    /// the FAT32 root's, or the walk of the folders cannot finish within
    /// [`MAX_WALK_BYTES`]. What the medium keeps below its blocks, a flash
    /// controller's spare pages, is out of reach of any write here.
    pub fn wipe(&mut self, name: &str) -> Result<Wiped, Error> {
        let e = self.find(name)?.filter(|e| !e.dir).ok_or(Error::NotFound)?;
        // A chain longer than its size needs, or one that a cluster of
        // another file (in a folder too) is on, is still in use: only
        // this name goes, as `discard` does.
        let mut shared = false;
        let mut mine = Vec::new();
        if e.cluster != 0 {
            match self.exact_chain(&e)? {
                Some(c) => {
                    shared = self.other_files_use(&c, e.slots)?;
                    mine = c;
                }
                None => shared = true,
            }
        }
        if e.cluster != 0 && !shared {
            let cb = self.cluster_bytes as usize;
            let zeros = vec![0u8; cb];
            for &c in &mine {
                let at = self.cluster_at(c);
                self.disk.write_at(at, &zeros)?;
            }
            self.disk.flush()?;
            let mut back = zeroize::Zeroizing::new(vec![0u8; cb]);
            for &c in &mine {
                let at = self.cluster_at(c);
                self.disk.read_back(at, &mut back)?;
                if back.iter().any(|&b| b != 0) {
                    return Err(Error::Corrupt(Fault::Unwritten));
                }
            }
        }
        let chain = self.root_chain()?;
        for i in e.slots.0..=e.slots.1 {
            // Deleted, and every byte of the entry, the name's too, zero.
            let mut entry = [0u8; 32];
            entry[0] = 0xE5;
            let at = self.slot_at(&chain, i);
            self.disk.write_at(at, &entry)?;
        }
        if !shared {
            self.free_chain(&mine)?;
        }
        self.disk.flush()?;
        Ok(if shared {
            Wiped::NameOnly
        } else {
            Wiped::Zeroed
        })
    }

    /// The volume's data space and how much of it no file holds, in
    /// bytes.
    pub fn space(&mut self) -> Result<(u64, u64), Error> {
        let mut free = 0u64;
        self.scan_fat(2, |_, v| {
            free += u64::from(v == 0);
            true
        })?;
        let cb = u64::from(self.cluster_bytes);
        Ok((free * cb, u64::from(self.clusters) * cb))
    }

    /// One step of writing zeros over the free space: every cluster no
    /// file holds from `from` on, until about `budget` bytes are written,
    /// put on the medium and read back. The first step (`from` 2) also
    /// clears what the root directory keeps of deleted files, their names
    /// with them, and the bytes past each file's end in its last cluster.
    /// The files are left as they are, and the volume stays whole between
    /// steps, so a stick pulled part way is only part way zeroed.
    pub fn zero_free(&mut self, from: u32, budget: u64) -> Result<Zeroed, Error> {
        if from <= 2 {
            self.zero_leftovers()?;
        }
        let end = self.clusters + 2;
        let cb = u64::from(self.cluster_bytes);
        let data_start = self.data_start;
        let mut runs: Vec<(u64, u64)> = Vec::new();
        let mut written = 0u64;
        let c = self.scan_fat(from, |c, v| {
            if written >= budget {
                return false;
            }
            if v == 0 {
                let at = data_start + u64::from(c - 2) * cb;
                match runs.last_mut() {
                    Some((start, len)) if *start + *len == at => *len += cb,
                    _ => runs.push((at, cb)),
                }
                written += cb;
            }
            true
        })?;
        self.zero_runs(&runs)?;
        Ok(Zeroed {
            next: c,
            total: self.clusters,
            done: c >= end,
        })
    }

    /// Writes zeros over byte runs, puts them on the medium, and reads
    /// them back.
    fn zero_runs(&mut self, runs: &[(u64, u64)]) -> Result<(), Error> {
        const CHUNK: u64 = 1 << 20;
        let zeros = vec![0u8; CHUNK as usize];
        for &(start, len) in runs {
            let mut at = 0;
            while at < len {
                let n = (len - at).min(CHUNK);
                self.disk.write_at(start + at, &zeros[..n as usize])?;
                at += n;
            }
        }
        self.disk.flush()?;
        let mut back = zeroize::Zeroizing::new(vec![0u8; CHUNK as usize]);
        for &(start, len) in runs {
            let mut at = 0;
            while at < len {
                let n = (len - at).min(CHUNK);
                self.disk.read_back(start + at, &mut back[..n as usize])?;
                if back[..n as usize].iter().any(|&b| b != 0) {
                    return Err(Error::Corrupt(Fault::Unwritten));
                }
                at += n;
            }
        }
        Ok(())
    }

    /// Costs a read of the root and of each folder below it once and each
    /// FAT entry of a chain once (one bit per cluster of the volume): the
    /// refusal of a volume where two entries claim one cluster, the
    /// clusters a file's size needs and a folder's whole chain, the FAT32
    /// root's included; a chain that cannot be followed, a folder longer
    /// than a root may be, and folders read past [`MAX_WALK_BYTES`] are
    /// refused too. A torn rename's two entries for one file (same first
    /// cluster, same size) are one claim. Zeroing past a file's end would
    /// otherwise reach the bytes of another file's cluster.
    fn refuse_shared_clusters(&mut self) -> Result<Bits, Error> {
        let shared = Error::Corrupt(Fault::SharedCluster);
        let mut claimed = Bits::new(self.clusters + 2);
        let root = self.root_chain()?;
        for &c in &root {
            claimed.insert(c);
        }
        let mut files: BTreeSet<(u32, u32)> = BTreeSet::new();
        let mut folders: BTreeSet<u32> = BTreeSet::new();
        let mut read = 0usize;
        let mut todo = parse_dir(&self.root_bytes(&root)?);
        while let Some(o) = todo.pop() {
            if o.cluster == 0 || (!o.dir && o.size == 0) {
                continue;
            }
            if o.dir {
                if !folders.insert(o.cluster) {
                    return Err(shared);
                }
                let max = self.max_root_clusters();
                let theirs = self.chain_within(o.cluster, max, Fault::FolderLong)?;
                for &c in &theirs {
                    if !claimed.insert(c) {
                        return Err(shared);
                    }
                }
                read += theirs.len() * self.cluster_bytes as usize;
                if read > MAX_WALK_BYTES {
                    return Err(Error::Corrupt(Fault::FolderLong));
                }
                let bytes = self.chain_bytes(&theirs)?;
                todo.extend(parse_dir(&bytes));
            } else {
                if !files.insert((o.cluster, o.size)) {
                    continue;
                }
                let needed = u64::from(o.size).div_ceil(u64::from(self.cluster_bytes)) as usize;
                for c in self.chain_start(o.cluster, needed)? {
                    if !claimed.insert(c) {
                        return Err(shared);
                    }
                }
            }
        }
        Ok(claimed)
    }

    /// The root directory's slots of deleted files and the slots past
    /// its end, cleared to zeros past their first byte; and each file's
    /// last cluster past its end.
    fn zero_leftovers(&mut self) -> Result<(), Error> {
        let claimed = self.refuse_shared_clusters()?;
        let chain = self.root_chain()?;
        let bytes = self.root_bytes(&chain)?;
        let mut ended = false;
        for (i, e) in bytes.chunks_exact(32).enumerate() {
            ended |= e[0] == 0;
            let clear = if ended {
                e.iter().any(|&b| b != 0).then_some([0u8; 32])
            } else if e[0] == 0xE5 && e[1..].iter().any(|&b| b != 0) {
                let mut z = [0u8; 32];
                z[0] = 0xE5;
                Some(z)
            } else {
                None
            };
            if let Some(z) = clear {
                let at = self.slot_at(&chain, i);
                self.disk.write_at(at, &z)?;
            }
        }
        let cb = u64::from(self.cluster_bytes);
        let mut runs: Vec<(u64, u64)> = Vec::new();
        // Each file's chain, and the clusters its size says it holds; a
        // folder's whole chain is held by the folder. A cluster past a
        // file's end is looked at once for the whole volume, so the walk is
        // bounded by the volume's clusters however the chains cross.
        let mut seen = Bits::new(self.clusters + 2);
        let mut done: BTreeSet<(u32, u32)> = BTreeSet::new();
        for e in parse_dir(&bytes) {
            if e.dir || e.cluster == 0 || e.size == 0 || !done.insert((e.cluster, e.size)) {
                continue;
            }
            // The file's own last cluster, by its size: a chain may run
            // longer than the size needs, and what is past the file's end,
            // whole clusters included, is not the file's, unless a cluster
            // is also another entry's.
            let tail = u64::from(e.size) % cb;
            let needed = u64::from(e.size).div_ceil(cb) as usize;
            let (mut c, mut i) = (e.cluster, 0usize);
            loop {
                if !self.valid(c) {
                    return Err(Error::Corrupt(Fault::ClusterOutside));
                }
                if i + 1 == needed && tail != 0 {
                    runs.push((self.cluster_at(c) + tail, cb - tail));
                }
                if i >= needed {
                    if !seen.insert(c) {
                        break;
                    }
                    if !claimed.has(c) {
                        let at = self.cluster_at(c);
                        match runs.last_mut() {
                            Some(r) if r.0 + r.1 == at => r.1 += cb,
                            _ => runs.push((at, cb)),
                        }
                    }
                }
                let next = self.fat_get(c)?;
                if self.is_end(next) {
                    break;
                }
                c = next;
                i += 1;
            }
        }
        self.zero_runs(&runs)
    }

    /// Makes the volume empty with the layout and label it has: both FATs
    /// written over with zeros but their first entries, the root
    /// directory zeros but the label, and the partition past the volume
    /// zeros. Every cluster is then free, for [`Volume::zero_free`] to
    /// write zeros over; a stick pulled after this is an empty one.
    pub fn make_empty(&mut self) -> Result<(), Error> {
        let mut runs = vec![(self.fat_start, u64::from(self.fats) * self.fat_bytes)];
        match self.kind {
            Kind::Fat16 => runs.push((self.root_start, u64::from(self.root_entries) * 32)),
            Kind::Fat32 => runs.push((
                self.cluster_at(self.root_cluster),
                u64::from(self.cluster_bytes),
            )),
        }
        let size = self.disk.size();
        if size > self.volume_bytes {
            runs.push((self.volume_bytes, size - self.volume_bytes));
        }
        self.zero_runs(&runs)?;
        let media = u32::from(self.media);
        match self.kind {
            Kind::Fat16 => {
                self.fat_set(0, 0xFF00 | media)?;
                self.fat_set(1, 0xFFFF)?;
            }
            Kind::Fat32 => {
                self.fat_set(0, 0x0FFF_FF00 | media)?;
                self.fat_set(1, 0x0FFF_FFFF)?;
                let eoc = self.eoc();
                self.fat_set(self.root_cluster, eoc)?;
            }
        }
        if let Some(label) = self.label.filter(|l| l != b"NO NAME    ") {
            let mut e = [0u8; 32];
            e[..11].copy_from_slice(&label);
            e[11] = ATTR_LABEL;
            let chain = self.root_chain()?;
            let at = self.slot_at(&chain, 0);
            self.disk.write_at(at, &e)?;
        }
        self.fsinfo_unknown()?;
        self.disk.flush()
    }

    /// Costs [`Volume::other_files_use`]'s walk of the other files' chains.
    /// Removes a file and frees its clusters when its chain ends where its
    /// size says and no other file, folder or the FAT32 root uses one of
    /// them; otherwise only its name goes.
    pub fn delete(&mut self, name: &str) -> Result<(), Error> {
        let e = self.find(name)?.filter(|e| !e.dir).ok_or(Error::NotFound)?;
        self.erase_entries(&e)?;
        self.free_unshared(&e)
    }

    /// Whether a file's chain ends where its size says: exactly as many
    /// clusters as it needs, the last one marked as the end.
    pub fn chain_exact(&mut self, name: &str) -> Result<bool, Error> {
        let e = self.find(name)?.filter(|e| !e.dir).ok_or(Error::NotFound)?;
        if e.size == 0 {
            return Ok(e.cluster == 0);
        }
        Ok(self.exact_chain(&e).is_ok_and(|c| c.is_some()))
    }

    /// Removes a file whose chain may be broken: its entries go, and its
    /// clusters are freed only where the chain ends where its size says
    /// and no other file's chain touches it. A chain that cannot be followed is left,
    /// since what a torn delete freed may be another file's by now.
    pub fn discard(&mut self, name: &str) -> Result<(), Error> {
        let e = self.find(name)?.filter(|e| !e.dir).ok_or(Error::NotFound)?;
        self.erase_entries(&e)?;
        self.free_unshared(&e)
    }

    /// Frees the clusters of a file whose entries are erased, when its
    /// chain ends where its size says and no other file, folder or the
    /// FAT32 root uses one of them; otherwise leaves them. A chain that
    /// cannot be followed is left, since what a torn delete freed may be
    /// another file's by now.
    fn free_unshared(&mut self, e: &Entry) -> Result<(), Error> {
        if e.cluster == 0 {
            return Ok(());
        }
        let mine = match self.exact_chain(e) {
            Ok(Some(c)) => c,
            Ok(None) => return Ok(()),
            Err(_) => return Ok(()),
        };
        if self.other_files_use(&mine, e.slots)? {
            return Ok(());
        }
        self.free_chain(&mine)
    }

    /// The file at `path`, its folders first (`["EFI", "BOOT",
    /// "BOOTX64.EFI"]`), and where its short entry is on the disk. The
    /// folders named are entered for this alone, each bounded as the
    /// root is ([`MAX_ROOT_BYTES`]); no other is.
    fn find_in(&mut self, path: &[&str]) -> Result<(Entry, u64), Error> {
        let (file, folders) = path.split_last().ok_or(Error::NotFound)?;
        let mut chain = self.root_chain()?;
        let mut root = true;
        for name in folders {
            let bytes = if root {
                self.root_bytes(&chain)?
            } else {
                self.chain_bytes(&chain)?
            };
            let e = pick_named(parse_dir(&bytes), name, Some(true)).ok_or(Error::NotFound)?;
            chain = self.chain_within(e.cluster, self.max_root_clusters(), Fault::FolderLong)?;
            root = false;
        }
        let bytes = if root {
            self.root_bytes(&chain)?
        } else {
            self.chain_bytes(&chain)?
        };
        let e = pick_named(parse_dir(&bytes), file, Some(false)).ok_or(Error::NotFound)?;
        let i = e.slots.1;
        let at = if root {
            self.slot_at(&chain, i)
        } else {
            let per = self.cluster_bytes as usize / 32;
            self.cluster_at(chain[i / per]) + (i % per) as u64 * 32
        };
        Ok((e, at))
    }

    /// Costs a read of the folders on `path` and of the file: the
    /// contents of the file at `path`, its folders first, refused when
    /// larger than `max` bytes. For the Starter's look at a release's own
    /// boot partition (`EFI/BOOT/BOOTX64.EFI`), the one place a folder is
    /// entered.
    pub fn read_in(&mut self, path: &[&str], max: u32) -> Result<Vec<u8>, Error> {
        let (e, _) = self.find_in(path)?;
        self.read_entry(&e, max, false)
    }

    /// Costs a read of the folders on `path` and a write of `data`: the
    /// file at `path` (as [`Volume::read_in`] finds it) written over where
    /// it is, the one edit in place this crate makes. Its clusters are
    /// kept and written over in order, as many more taken (lowest first)
    /// as `data` needs or those it no longer needs freed, the chain's end
    /// and its entry's size set; its name, its place in its folder and
    /// every other file stay as they were. For the Starter's signed boot
    /// file (`docs/STARTER.md` §4.5), on a release's boot partition held
    /// in memory: a crash midway leaves a file of neither content.
    pub fn rewrite_in(&mut self, path: &[&str], data: &[u8]) -> Result<(), Error> {
        let size = u32::try_from(data.len()).map_err(|_| Error::TooLarge)?;
        let (e, at) = self.find_in(path)?;
        let cb = self.cluster_bytes as usize;
        let need = data.len().div_ceil(cb);
        let mut chain = if e.cluster == 0 {
            Vec::new()
        } else {
            self.chain(e.cluster)?
        };
        let had = chain.len();
        if need > had {
            chain.extend(self.free_clusters(need - had)?);
        }
        let mut block = vec![0u8; cb];
        for (k, &c) in chain[..need].iter().enumerate() {
            let part = &data[k * cb..data.len().min((k + 1) * cb)];
            block.fill(0);
            block[..part.len()].copy_from_slice(part);
            let at = self.cluster_at(c);
            self.disk.write_at(at, &block)?;
        }
        // The chain: from the last cluster kept, each to the next, the
        // last to its end; then those past it freed.
        for k in had.min(need).saturating_sub(1)..need {
            let next = chain.get(k + 1).filter(|_| k + 1 < need).copied();
            self.fat_set(chain[k], next.unwrap_or(self.eoc()))?;
        }
        for &c in chain.iter().take(had).skip(need) {
            self.fat_set(c, 0)?;
        }
        if need != had {
            self.fsinfo_unknown()?;
        }
        let first = chain.first().copied().filter(|_| need > 0).unwrap_or(0);
        let mut entry = [0u8; 32];
        self.disk.read_at(at, &mut entry)?;
        entry[20..22].copy_from_slice(&((first >> 16) as u16).to_le_bytes());
        entry[26..28].copy_from_slice(&(first as u16).to_le_bytes());
        entry[28..32].copy_from_slice(&size.to_le_bytes());
        self.disk.write_at(at, &entry)
    }
}

/// Where a long-name entry keeps its thirteen UTF-16 units.
const LFN_AT: [usize; 13] = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30];

fn checksum(short: &[u8; 11]) -> u8 {
    short.iter().fold(0u8, |s, &b| {
        ((s & 1) << 7).wrapping_add(s >> 1).wrapping_add(b)
    })
}

/// Whether two file names are the same file on a FAT volume: they compare without regard to
/// ASCII case. The one comparison of names in Faraday, for a name on a stick, in the Inbox or the
/// Outbox, or held for a backup; nothing compares them with `==`.
#[must_use]
pub fn same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// The entry called `name` among `entries` (the folders, the files, or both):
/// the one entry whose real name or whose shown name it is, ignoring case.
/// Two that match, case twins or entries that differ only in characters the
/// shown name hides, find none.
fn pick_named(entries: Vec<Entry>, name: &str, dir: Option<bool>) -> Option<Entry> {
    let mut found = entries
        .into_iter()
        .filter(|e| dir.is_none_or(|d| e.dir == d))
        .filter(|e| same_name(&e.real, name) || same_name(&e.name, name));
    match (found.next(), found.next()) {
        (Some(e), None) => Some(e),
        _ => None,
    }
}

/// A long name being gathered: its checksum, its parts, its first slot.
type Gathering = (u8, Vec<Option<[u16; 13]>>, usize);

/// The root directory's entries from its bytes.
fn parse_dir(bytes: &[u8]) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut long: Option<Gathering> = None;
    for (i, e) in bytes.chunks_exact(32).enumerate() {
        match e[0] {
            0 => break,
            0xE5 => {
                long = None;
                continue;
            }
            _ => {}
        }
        if e[11] & 0x3F == ATTR_LFN {
            let ord = usize::from(e[0] & 0x1F);
            if ord == 0 {
                long = None;
                continue;
            }
            if e[0] & 0x40 != 0 {
                long = Some((e[13], vec![None; ord], i));
            }
            if let Some((sum, parts, _)) = long.as_mut()
                && *sum == e[13]
                && ord <= parts.len()
            {
                let mut units = [0u16; 13];
                for (k, at) in LFN_AT.iter().enumerate() {
                    units[k] = u16::from_le_bytes([e[*at], e[*at + 1]]);
                }
                parts[ord - 1] = Some(units);
            } else {
                long = None;
            }
            continue;
        }
        let gathered = long.take();
        if e[11] & ATTR_LABEL != 0 {
            continue;
        }
        let mut short = [0u8; 11];
        short.copy_from_slice(&e[..11]);
        if short[0] == 0x05 {
            short[0] = 0xE5;
        }
        if &short == b".          " || &short == b"..         " {
            continue;
        }
        let from_long = gathered.and_then(|(sum, parts, start)| {
            if sum
                != checksum(&{
                    let mut s = short;
                    if s[0] == 0xE5 {
                        s[0] = 0x05;
                    }
                    s
                })
            {
                return None;
            }
            let mut units = Vec::new();
            for p in parts {
                units.extend_from_slice(&p?);
            }
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            let name: Text = char::decode_utf16(units[..end].iter().copied())
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect();
            (!name.is_empty()).then_some((name, start))
        });
        let (name, start) = match from_long {
            Some(x) => x,
            None => (short_text(&short, e[12]), i),
        };
        let shown = printable(&name);
        let cluster = (u32::from(u16::from_le_bytes([e[20], e[21]])) << 16)
            | u32::from(u16::from_le_bytes([e[26], e[27]]));
        let dir = e[11] & ATTR_DIR != 0;
        out.push(Entry {
            name: shown,
            real: name,
            size: if dir { 0 } else { u32_at(e, 28) },
            dir,
            cluster,
            slots: (start, i),
            short: {
                let mut s = [0u8; 11];
                s.copy_from_slice(&e[..11]);
                s
            },
        });
    }
    out
}

/// Text a person reads: control characters and the characters that
/// reorder or hide others (direction marks and overrides, zero-width
/// and joining marks, the byte order mark, the soft hyphen, tag
/// characters, variation selectors, Hangul fillers) become U+FFFD, so a
/// name cannot look like another.
pub fn printable(s: &str) -> Text {
    s.chars()
        .map(|c| {
            let hidden = c.is_control()
                || matches!(
                    c,
                    '\u{AD}'
                        | '\u{61C}'
                        | '\u{180E}'
                        | '\u{200B}'..='\u{200F}'
                        | '\u{2028}'..='\u{202E}'
                        | '\u{2060}'..='\u{206F}'
                        | '\u{FEFF}'
                        | '\u{FFF9}'..='\u{FFFB}'
                        | '\u{115F}'
                        | '\u{1160}'
                        | '\u{3164}'
                        | '\u{FFA0}'
                        | '\u{FE00}'..='\u{FE0F}'
                        | '\u{E0000}'..='\u{E007F}'
                        | '\u{E0100}'..='\u{E01EF}'
                );
            if hidden {
                char::REPLACEMENT_CHARACTER
            } else {
                c
            }
        })
        .collect()
}

/// A short name as text, with the lower-case flags Windows sets in
/// byte 12 applied.
fn short_text(short: &[u8; 11], flags: u8) -> Text {
    let part = |b: &[u8], lower: bool| -> Text {
        let t: Text = b
            .iter()
            .map(|&c| {
                let c = char::from(c);
                if lower { c.to_ascii_lowercase() } else { c }
            })
            .collect();
        text!("{}", t.trim_end())
    };
    let base = part(&short[..8], flags & 0x08 != 0);
    let ext = part(&short[8..], flags & 0x10 != 0);
    if ext.is_empty() {
        base
    } else {
        text!("{}.{}", &*base, &*ext)
    }
}

/// Whether a volume can hold a file under `name`: what [`Volume::rename`]
/// and [`Volume::create`] accept of one.
pub fn name_allowed(name: &str) -> bool {
    check_name(name).is_ok()
}

/// Whether FAT can hold the name as a long name.
fn check_name(name: &str) -> Result<(), Error> {
    if name.is_empty() || name == "." || name == ".." {
        return Err(Error::Name(BadName::Empty));
    }
    if name.encode_utf16().count() > 255 {
        return Err(Error::Name(BadName::Long));
    }
    if name.ends_with(' ') || name.ends_with('.') {
        return Err(Error::Name(BadName::Ending));
    }
    if name
        .chars()
        .any(|c| (c as u32) < 0x20 || "\"*/:<>?\\|".contains(c))
    {
        return Err(Error::Name(BadName::Character));
    }
    Ok(())
}

/// The 11 bytes of a volume label for `name`, as FAT holds one (Microsoft's
/// FAT specification, §6.1, the rules of a short name's characters):
/// letters, digits, spaces, the backtick and `! # $ % & ' ( ) - @ ^ _ { } ~`, at most
/// 11, in capitals as Windows keeps them, a name typed in lower case
/// written in capitals; padded with spaces. Spaces at the ends are taken
/// off, and an empty name is `None`: no label (`docs/STICK-IDENTITY.md`
/// §6). A lookup.
pub fn label_bytes(name: &str) -> Result<Option<[u8; 11]>, Error> {
    let name = name.trim_matches(' ');
    if name.is_empty() {
        return Ok(None);
    }
    if name.chars().count() > 11 {
        return Err(Error::Name(BadName::Long));
    }
    let mut out = [b' '; 11];
    for (k, c) in name.chars().enumerate() {
        out[k] = match c {
            ' ' => b' ',
            c => short_char(c).ok_or(Error::Name(BadName::Character))?,
        };
    }
    Ok(Some(out))
}

fn short_char(c: char) -> Option<u8> {
    let c = c.to_ascii_uppercase();
    (c.is_ascii_alphanumeric() || "!#$%&'()-@^_`{}~".contains(c)).then_some(c as u8)
}

/// The short name for `name`, unique among `taken`, and the long name's
/// UTF-16 units when one is needed. A name that is already an upper-case
/// 8.3 name is written as it is, with no long name.
fn short_name(name: &str, taken: &[[u8; 11]]) -> Result<([u8; 11], Option<Vec<u16>>), Error> {
    let (base, ext) = match name.rfind('.') {
        Some(0) | None => (name, ""),
        Some(i) => (&name[..i], &name[i + 1..]),
    };
    let exact = (1..=8).contains(&base.len())
        && ext.len() <= 3
        && base
            .chars()
            .chain(ext.chars())
            .all(|c| short_char(c).is_some_and(|b| char::from(b) == c));
    let pad = |s: &[u8], n: usize| {
        let mut v = s.to_vec();
        v.resize(n, b' ');
        v
    };
    if exact {
        let mut s = [b' '; 11];
        s[..8].copy_from_slice(&pad(base.as_bytes(), 8));
        s[8..].copy_from_slice(&pad(ext.as_bytes(), 3));
        if taken.contains(&s) {
            return Err(Error::Exists);
        }
        return Ok((s, None));
    }
    let clean = |s: &str| -> Vec<u8> {
        s.chars()
            .filter(|c| *c != ' ' && *c != '.')
            .map(|c| short_char(c).unwrap_or(b'_'))
            .collect()
    };
    let mut b = clean(base.trim_start_matches('.'));
    if b.is_empty() {
        b = b"FILE".to_vec();
    }
    let mut e = clean(ext);
    e.truncate(3);
    let e = pad(&e, 3);
    let long = Some(name.encode_utf16().collect());
    // The upper-case form itself, when it fits and is free.
    if b.len() <= 8 {
        let mut s = [b' '; 11];
        s[..8].copy_from_slice(&pad(&b, 8));
        s[8..].copy_from_slice(&e);
        if !taken.contains(&s) {
            return Ok((s, long));
        }
    }
    for n in 1u32..1_000_000 {
        let tail = text!("~{n}");
        let keep = 8 - tail.len();
        let mut s = [b' '; 11];
        let mut head = b[..b.len().min(keep)].to_vec();
        head.extend_from_slice(tail.as_bytes());
        s[..8].copy_from_slice(&pad(&head, 8));
        s[8..].copy_from_slice(&e);
        if !taken.contains(&s) {
            return Ok((s, long));
        }
    }
    Err(Error::DirFull)
}

/// One bit per cluster of the volume: at most 32 MiB however hostile the
/// chains on the stick.
struct Bits(Vec<u64>);

impl Bits {
    fn new(n: u32) -> Self {
        Self(vec![0; (n as usize).div_ceil(64)])
    }
    fn has(&self, c: u32) -> bool {
        self.0
            .get(c as usize / 64)
            .is_some_and(|w| w >> (c % 64) & 1 == 1)
    }
    /// Sets the bit; false when it was set already.
    fn insert(&mut self, c: u32) -> bool {
        let Some(w) = self.0.get_mut(c as usize / 64) else {
            return true;
        };
        let was = *w >> (c % 64) & 1 == 1;
        *w |= 1 << (c % 64);
        !was
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A long name's short name is upper case and numbered past the short names already in its folder.
    /// Regression: Two long names that start alike get the same short name, so one file's entry hides the other.
    /// Owner: domain
    #[test]
    fn short_names_are_unique_and_upper_case() {
        let (s, l) = short_name("vault.kdbx", &[]).unwrap();
        assert_eq!(&s, b"VAULT   KDB");
        assert!(l.is_some());
        let (s, l) = short_name("README.TXT", &[]).unwrap();
        assert_eq!(&s, b"README  TXT");
        assert!(l.is_none());
        let (s, _) = short_name("savings-unsigned.psbt", &[]).unwrap();
        assert_eq!(&s, b"SAVING~1PSB");
        let taken = [*b"SAVING~1PSB"];
        let (s, _) = short_name("savings-unsigned.psbt", &taken).unwrap();
        assert_eq!(&s, b"SAVING~2PSB");
    }

    /// Invariant: A FAT16 volume that claims more clusters than FAT16 can number is refused as not FAT.
    /// Regression: A cluster count past FAT16's range is taken as given, so cluster numbers are cut short when written and files are cross-linked (main 466494b01).
    /// Owner: domain
    #[test]
    fn a_stick_whose_fat16_claims_more_clusters_than_fat16_holds_is_not_offered() {
        // 70000 one-sector clusters under a 16-bit FAT.
        let (reserved, fat_sectors, root_sectors, clusters) = (1u32, 274u32, 32u32, 70_000u32);
        let total = reserved + fat_sectors + root_sectors + clusters;
        let mut img = vec![0u8; total as usize * 512];
        img[11..13].copy_from_slice(&512u16.to_le_bytes());
        img[13] = 1;
        img[14..16].copy_from_slice(&1u16.to_le_bytes());
        img[16] = 1;
        img[17..19].copy_from_slice(&512u16.to_le_bytes());
        img[32..36].copy_from_slice(&total.to_le_bytes());
        img[22..24].copy_from_slice(&274u16.to_le_bytes());
        img[510] = 0x55;
        img[511] = 0xAA;
        assert!(matches!(Volume::open(img), Err(Error::NotFat(_))));
    }
}
