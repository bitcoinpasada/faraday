//! What the Starter writes to make a whole stick or Pi card
//! (`docs/STICK-IDENTITY.md` §4.2, F182): every byte that is not the
//! release image's, worked out from the image's first sectors, the disk's
//! size and the stick's own IDs. It reads and writes nothing itself; the
//! writer streams the image past and puts these in place.
//!
//! **A stick is made for its size** ([`stick`]): the protective MBR
//! covering the disk, the primary GPT header at sector 1 and its entries
//! at sector 2, the backup entries and header in the disk's last 33
//! sectors, first usable sector 34 and the data partition running to the
//! last usable sector, the image's entries with the stick's own GUIDs and
//! every CRC worked out; zeros from sector 34 to the boot partition; the
//! boot partition, the image's sectors 2048 to 133119 byte for byte
//! ([`Stick::boot`]); and the data partition's FAT32 volume from
//! `faraday_fat::format32`, hidden sectors 133120, the stick's own serial
//! and the person's name. Sectors are 512 bytes whatever the disk's own.
//!
//! **A Pi card is the image with its own IDs** ([`Card`]): a new MBR disk
//! signature and a new serial for the data partition's FAT, in its boot
//! sector and, on FAT32, in the backup boot sector it names. The boot
//! partition keeps the release's serial on the card as on the stick.
//!
//! The IDs are drawn from the system's randomness by the caller
//! ([`Ids::draw`]); they are not secret.

use faraday_crypto::crc32;
use faraday_fat::{BootSector, Region, format32};

use crate::layout::{
    BOOT_SECTORS, BOOT_START, DATA_SECTORS, DATA_START, DATA_TYPE, ESP_TYPE, SECTOR, Span, is_card,
    is_stick, last_usable,
};

/// The image's first sectors [`stick`] reads: the protective MBR, the
/// primary header and its 32 sectors of entries.
pub const IMAGE_HEAD: usize = 34 * SECTOR as usize;

/// Where the MBR's disk signature is (four bytes).
const MBR_SIGNATURE: usize = 440;
/// Where the MBR's four partition entries are, 16 bytes each.
const MBR_ENTRIES: usize = 446;
/// The partition types a Pi card's FAT partitions may have.
const FAT_TYPES: [u8; 5] = [0x04, 0x06, 0x0B, 0x0C, 0x0E];

/// The GPT entries: 128 of 128 bytes, 32 sectors, at sector 2.
const ENTRY_SIZE: usize = 128;
const ENTRIES_LEN: usize = 128 * ENTRY_SIZE;
const ENTRY_SECTORS: u64 = ENTRIES_LEN as u64 / SECTOR;
/// The first usable sector: the entries' 32 after the MBR and header.
const FIRST_USABLE: u64 = 2 + ENTRY_SECTORS;

/// Why a stick or card cannot be made from this image on this disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableError {
    /// The image's table is not a whole, unchanged Faraday stick's: no
    /// protective MBR, no GPT header, a CRC that does not hold, or other
    /// than the two partitions of `docs/STICK-IDENTITY.md` §5.1.
    NotStickImage,
    /// The disk has no room for the data partition's 128 MiB.
    DiskTooSmall,
    /// The disk is said to be larger than a byte offset can number
    /// (2^55 sectors of 512 bytes): no disk is, so its size is wrong.
    DiskTooLarge,
    /// The image is not a Pi card's: other than two FAT partitions of
    /// the card's sizes.
    NotCardImage,
    /// The card's data partition does not start with a FAT boot sector
    /// that holds a serial.
    NoSerial,
}

/// A stick's or card's own IDs (`docs/STICK-IDENTITY.md` §4.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ids {
    disk: [u8; 16],
    boot: [u8; 16],
    data: [u8; 16],
    serial: u32,
    signature: [u8; 4],
}

impl Ids {
    /// New IDs from `random`, in this order: the disk GUID, the boot and
    /// data partitions' GUIDs (each version 4 in form, RFC 9562), the
    /// data partition's FAT serial and the Pi card's MBR disk signature
    /// (each four bytes, never all zero: zero reads as none).
    #[must_use]
    pub fn draw(random: &mut dyn FnMut(&mut [u8])) -> Ids {
        let disk = guid(random);
        let boot = guid(random);
        let data = guid(random);
        let serial = u32::from_le_bytes(nonzero(random));
        let signature = nonzero(random);
        Ids {
            disk,
            boot,
            data,
            serial,
            signature,
        }
    }
}

/// A random GUID in GPT's byte order, version 4 in form: the version in
/// the third field's high nibble, the variant `10`.
fn guid(random: &mut dyn FnMut(&mut [u8])) -> [u8; 16] {
    let mut g = [0u8; 16];
    random(&mut g);
    g[7] = (g[7] & 0x0F) | 0x40;
    g[8] = (g[8] & 0x3F) | 0x80;
    g
}

/// Four random bytes, not all zero.
fn nonzero(random: &mut dyn FnMut(&mut [u8])) -> [u8; 4] {
    let mut b = [0u8; 4];
    random(&mut b);
    if b == [0; 4] {
        b[0] = 1;
    }
    b
}

/// A GUID as text (`C12A7328-F81F-...`) in GPT's byte order: the first
/// three fields little-endian, the last two as written.
fn guid_bytes(text: &str) -> [u8; 16] {
    let hex: Vec<u8> = text
        .bytes()
        .filter(|&c| c != b'-')
        .map(|c| char::from(c).to_digit(16).map_or(0, |d| d as u8))
        .collect();
    let mut plain = [0u8; 16];
    for (i, b) in plain.iter_mut().enumerate() {
        *b = (hex[2 * i] << 4) | hex[2 * i + 1];
    }
    let mut g = plain;
    g[..4].reverse();
    g[4..6].reverse();
    g[6..8].reverse();
    g
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn le64(b: &[u8], at: usize) -> u64 {
    let mut x = [0u8; 8];
    x.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(x)
}

/// What a whole stick is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stick {
    /// What is written, with its offsets from the disk's start, in order
    /// of offset: the table, the zeros before the boot partition, the
    /// data partition's FAT32 volume (its FATs as lengths of zeros), the
    /// backup table.
    pub regions: Vec<Region>,
    /// The boot partition: the image's sectors here, written to the same
    /// sectors of the disk byte for byte. No region falls in it.
    pub boot: Span,
}

/// Makes a stick of `disk_sectors` sectors of 512 bytes from the
/// release image whose first [`IMAGE_HEAD`] bytes are `image_head`, with
/// the stick's own `ids` and the data partition's `label` (`None` is no
/// name; `faraday_fat::label_bytes` makes one).
///
/// The image's table must be whole (both CRCs) and a Faraday stick's
/// (§5.1, [`is_stick`], the EFI system and basic data types); its MBR,
/// header fields and entries (names, types, attributes) are kept but for
/// the GUIDs, the places of §4.2 and the CRCs; the protective MBR's
/// entry is the disk's (UEFI §5.2.3). A disk with no room for the data
/// partition's 128 MiB is refused, as [`is_stick`] reads it, and so is a
/// size whose bytes a 64-bit offset cannot number. A copy of 17 KiB and the
/// formatter's lookup.
pub fn stick(
    image_head: &[u8],
    disk_sectors: u64,
    ids: &Ids,
    label: Option<[u8; 11]>,
) -> Result<Stick, TableError> {
    let image = ImageTable::read(image_head)?;
    if disk_sectors.checked_mul(SECTOR).is_none() {
        return Err(TableError::DiskTooLarge);
    }
    let last_usable = last_usable(disk_sectors);
    if last_usable < DATA_START + DATA_SECTORS - 1 {
        return Err(TableError::DiskTooSmall);
    }
    let last = disk_sectors - 1;
    let backup_entries = last - ENTRY_SECTORS;

    let mut mbr = image_head[..SECTOR as usize].to_vec();
    mbr[MBR_ENTRIES..MBR_ENTRIES + 16].copy_from_slice(&protective(last));

    let mut entries = image.entries.clone();
    let boot = &mut entries[image.boot..image.boot + ENTRY_SIZE];
    boot[16..32].copy_from_slice(&ids.boot);
    let data = &mut entries[image.data..image.data + ENTRY_SIZE];
    data[16..32].copy_from_slice(&ids.data);
    data[40..48].copy_from_slice(&last_usable.to_le_bytes());
    let entries_crc = crc32(&entries).to_le_bytes();

    let header = |current: u64, other: u64, entries_at: u64| {
        let mut h = vec![0u8; SECTOR as usize];
        h[..image.header.len()].copy_from_slice(&image.header);
        h[24..32].copy_from_slice(&current.to_le_bytes());
        h[32..40].copy_from_slice(&other.to_le_bytes());
        h[40..48].copy_from_slice(&FIRST_USABLE.to_le_bytes());
        h[48..56].copy_from_slice(&last_usable.to_le_bytes());
        h[56..72].copy_from_slice(&ids.disk);
        h[72..80].copy_from_slice(&entries_at.to_le_bytes());
        h[88..92].copy_from_slice(&entries_crc);
        h[16..20].fill(0);
        let crc = crc32(&h[..image.header.len()]).to_le_bytes();
        h[16..20].copy_from_slice(&crc);
        h
    };

    let data_sectors = last_usable + 1 - DATA_START;
    let hidden = u32::try_from(DATA_START).map_err(|_| TableError::DiskTooSmall)?;
    let volume =
        format32(data_sectors, hidden, ids.serial, label).map_err(|_| TableError::DiskTooSmall)?;
    let data_at = DATA_START * SECTOR;

    let mut regions = vec![
        Region::Bytes { at: 0, data: mbr },
        Region::Bytes {
            at: SECTOR,
            data: header(1, last, 2),
        },
        Region::Bytes {
            at: 2 * SECTOR,
            data: entries.clone(),
        },
        // Sectors 34 to the boot partition are no one's: zeros, so
        // nothing a stick held before (a hybrid ISO's volume descriptor
        // at 32 KiB) is read as what it holds.
        Region::Zeros {
            at: FIRST_USABLE * SECTOR,
            len: (BOOT_START - FIRST_USABLE) * SECTOR,
        },
    ];
    regions.extend(volume.regions().into_iter().map(|r| match r {
        Region::Bytes { at, data } => Region::Bytes {
            at: data_at + at,
            data,
        },
        Region::Zeros { at, len } => Region::Zeros {
            at: data_at + at,
            len,
        },
    }));
    regions.push(Region::Bytes {
        at: backup_entries * SECTOR,
        data: entries,
    });
    regions.push(Region::Bytes {
        at: last * SECTOR,
        data: header(last, 1, backup_entries),
    });
    Ok(Stick {
        regions,
        boot: Span {
            start: BOOT_START,
            size: BOOT_SECTORS,
        },
    })
}

/// The protective MBR's one entry for a disk whose last sector is
/// `last` (UEFI §5.2.3): not bootable, starting CHS 0/0/2 and LBA 1,
/// type `0xEE`, ending at the last sector in CHS where 255 heads of 63
/// sectors can state it and `FF FF FF` where they cannot, and covering
/// the disk or `0xFFFFFFFF` sectors, whichever is fewer.
fn protective(last: u64) -> [u8; 16] {
    let (track, cylinder) = (63, 255 * 63);
    let end = if last / cylinder < 1024 {
        let c = last / cylinder;
        let h = (last / track) % 255;
        let s = last % track + 1;
        [h as u8, (s as u8) | (((c >> 2) & 0xC0) as u8), c as u8]
    } else {
        [0xFF; 3]
    };
    let size = u32::try_from(last).unwrap_or(u32::MAX);
    let mut e = [0u8; 16];
    e[1..4].copy_from_slice(&[0x00, 0x02, 0x00]);
    e[4] = 0xEE;
    e[5..8].copy_from_slice(&end);
    e[8..12].copy_from_slice(&1u32.to_le_bytes());
    e[12..16].copy_from_slice(&size.to_le_bytes());
    e
}

/// The release image's GPT, read and checked.
struct ImageTable {
    /// The primary header, its own length.
    header: Vec<u8>,
    /// The 128 entries.
    entries: Vec<u8>,
    /// The boot and data partitions' entries' offsets in `entries`.
    boot: usize,
    data: usize,
}

impl ImageTable {
    fn read(head: &[u8]) -> Result<ImageTable, TableError> {
        let bad = TableError::NotStickImage;
        if head.len() < IMAGE_HEAD
            || head[510..512] != [0x55, 0xAA]
            || head[MBR_ENTRIES + 4] != 0xEE
        {
            return Err(bad);
        }
        let h = &head[SECTOR as usize..2 * SECTOR as usize];
        let header_len = le32(h, 12) as usize;
        if &h[..8] != b"EFI PART"
            || !(92..=SECTOR as usize).contains(&header_len)
            || le64(h, 24) != 1
            || le64(h, 72) != 2
            || le32(h, 80) != 128
            || le32(h, 84) as usize != ENTRY_SIZE
        {
            return Err(bad);
        }
        let mut header = h[..header_len].to_vec();
        header[16..20].fill(0);
        if crc32(&header) != le32(h, 16) {
            return Err(bad);
        }
        let entries = head[2 * SECTOR as usize..IMAGE_HEAD].to_vec();
        if crc32(&entries) != le32(h, 88) {
            return Err(bad);
        }
        let used: Vec<usize> = (0..128)
            .map(|i| i * ENTRY_SIZE)
            .filter(|&at| entries[at..at + 16].iter().any(|&b| b != 0))
            .collect();
        let [boot, data] = used[..] else {
            return Err(bad);
        };
        let span = |at: usize| {
            let first = le64(&entries, at + 32);
            let end = le64(&entries, at + 40);
            Span {
                start: first,
                size: end.wrapping_sub(first).wrapping_add(1),
            }
        };
        let types = entries[boot..boot + 16] == guid_bytes(ESP_TYPE)
            && entries[data..data + 16] == guid_bytes(DATA_TYPE);
        if !types || !is_stick(&[span(boot), span(data)], le64(h, 48)) {
            return Err(bad);
        }
        Ok(ImageTable {
            header: h[..header_len].to_vec(),
            entries,
            boot,
            data,
        })
    }
}

/// A Pi card image's MBR, read and checked: exactly two FAT partitions
/// of the card's sizes (§5.1, [`is_card`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    data_at: u64,
}

impl Card {
    /// Reads the image's first sector.
    pub fn read(first_sector: &[u8]) -> Result<Card, TableError> {
        let bad = TableError::NotCardImage;
        if first_sector.len() < SECTOR as usize || first_sector[510..512] != [0x55, 0xAA] {
            return Err(bad);
        }
        let mut parts: Vec<(u8, Span)> = (0..4)
            .map(|i| &first_sector[MBR_ENTRIES + 16 * i..MBR_ENTRIES + 16 * (i + 1)])
            .filter(|e| e[4] != 0)
            .map(|e| {
                (
                    e[4],
                    Span {
                        start: u64::from(le32(e, 8)),
                        size: u64::from(le32(e, 12)),
                    },
                )
            })
            .collect();
        parts.sort_by_key(|p| p.1.start);
        let spans: Vec<Span> = parts.iter().map(|p| p.1).collect();
        if !is_card(&spans) || !parts.iter().all(|p| FAT_TYPES.contains(&p.0)) {
            return Err(bad);
        }
        Ok(Card {
            data_at: spans[1].start * SECTOR,
        })
    }

    /// Where the data partition starts in the image, in bytes: where the
    /// boot sector [`Card::patches`] reads is.
    #[must_use]
    pub fn data_at(&self) -> u64 {
        self.data_at
    }

    /// The bytes that make the card its own, with their offsets in the
    /// image, in order: `ids`' disk signature in the MBR, and its serial
    /// in the data partition's boot sector `data_boot` (the sector at
    /// [`Card::data_at`]) and, on FAT32, in the backup boot sector it
    /// names. Every other byte is the image's.
    pub fn patches(&self, data_boot: &[u8], ids: &Ids) -> Result<Vec<Region>, TableError> {
        let bs = BootSector::parse(data_boot).ok_or(TableError::NoSerial)?;
        if bs.serial.is_none() || data_boot.get(510..512) != Some(&[0x55, 0xAA][..]) {
            return Err(TableError::NoSerial);
        }
        let serial = ids.serial.to_le_bytes().to_vec();
        let mut out = vec![
            Region::Bytes {
                at: MBR_SIGNATURE as u64,
                data: ids.signature.to_vec(),
            },
            Region::Bytes {
                at: self.data_at + bs.serial_at as u64,
                data: serial.clone(),
            },
        ];
        if bs.fat32 && bs.backup_boot != 0 {
            let backup = u64::from(bs.backup_boot) * u64::from(bs.bytes_per_sector);
            out.push(Region::Bytes {
                at: self.data_at + backup + bs.serial_at as u64,
                data: serial,
            });
        }
        Ok(out)
    }
}
