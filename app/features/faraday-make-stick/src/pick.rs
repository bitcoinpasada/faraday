//! Which disks Make a stick offers, which it refuses, and the Name on Confirm
//! (STARTER §3.2 Which stick?, §4.2, §5.3; STICK-IDENTITY §6). Pure: the disks are the
//! operating-system adapter's facts, and the write is its ask.

use faraday_kernel::Public;
use faraday_port::Text;
use faraday_port::system::{Bus, Disk, InUse};
use faraday_strings::EN;

/// The smallest disk a stick's image fits: 193 MiB and 20 KiB (F80).
pub const STICK_MIN_BYTES: u64 = 193 * 1024 * 1024 + 20 * 1024;
/// The smallest card a Pi card's image fits: 196 MiB (F80).
pub const CARD_MIN_BYTES: u64 = 196 * 1024 * 1024;
/// A disk larger than this looks unlike a stick: 128 GB (`STICK_MAX_BYTES`, STARTER §4.2).
pub const STICK_MAX_BYTES: u64 = 128_000_000_000;
/// How fast Clear the whole stick first is taken to write zeros: 8 MB/s (STARTER §3.2).
const CLEAR_BYTES_PER_MIN: u64 = 8_000_000 * 60;

/// What is being made.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Making {
    /// A Faraday stick, for a PC.
    Stick,
    /// A Pi card.
    PiCard,
}

impl Making {
    /// The smallest disk this image fits.
    pub fn least(self) -> u64 {
        match self {
            Making::Stick => STICK_MIN_BYTES,
            Making::PiCard => CARD_MIN_BYTES,
        }
    }
}

/// Why a listed disk is shown but cannot be chosen.
#[derive(Public, PartialEq, Eq)]
pub enum Refused {
    /// A partition of it is mounted where the computer uses it: the place.
    Mounted(Text),
    /// A partition of it is swap.
    Swap,
    /// Another device is built on it.
    Held,
    /// What uses it could not be read: only a disk shown to be free is offered.
    Unchecked,
    /// It holds the running system.
    System,
    /// It is smaller than the image: the size needed.
    TooSmall(u64),
}

impl Refused {
    /// The line under the disk's row.
    pub fn words(&self) -> Text {
        let s = &EN;
        match self {
            Refused::Mounted(place) => Text::fill(s.starter_refused_mounted, &[place.as_str()]),
            Refused::Swap => Text::of(s.starter_refused_swap),
            Refused::Held => Text::of(s.starter_refused_held),
            Refused::Unchecked => Text::of(s.starter_refused_unchecked),
            Refused::System => Text::of(s.starter_refused_system),
            Refused::TooSmall(least) => {
                let mb = Text::num(least.div_ceil(1_000_000));
                Text::fill(
                    s.starter_refused_small,
                    &[&Text::fill(s.starter_size_mb, &[&mb])],
                )
            }
        }
    }
}

/// Whether the disk is listed at all: USB disks only; the computer's SD card reader only for a
/// Pi card.
pub fn listed(disk: &Disk, making: Making) -> bool {
    match disk.bus {
        Bus::Usb => true,
        Bus::SdReader => making == Making::PiCard,
        Bus::Other => false,
    }
}

/// Why a listed disk cannot be chosen, if it cannot: in use first, then too small.
pub fn refused(disk: &Disk, making: Making) -> Option<Refused> {
    if let Some(why) = in_use(disk.in_use.as_ref()) {
        return Some(why);
    }
    if disk.size < making.least() {
        return Some(Refused::TooSmall(making.least()));
    }
    None
}

/// The disks Make a stick shows, each with why it is refused: Faraday sticks first, then the
/// others by size, the smallest first (STARTER §3.2 Which stick?).
pub fn offered(disks: &[Disk], making: Making) -> Vec<(&Disk, Option<Refused>)> {
    let mut list: Vec<(&Disk, Option<Refused>)> = disks
        .iter()
        .filter(|d| listed(d, making))
        .map(|d| (d, refused(d, making)))
        .collect();
    list.sort_by_key(|(d, _)| (d.faraday.is_none(), d.size));
    list
}

/// The disk `id` as Make a stick offers it: listed, with why it is refused.
pub fn find<'d>(
    disks: &'d [Disk],
    id: &str,
    making: Making,
) -> Option<(&'d Disk, Option<Refused>)> {
    disks
        .iter()
        .find(|d| d.id.as_str() == id && listed(d, making))
        .map(|d| (d, refused(d, making)))
}

/// Why a listed disk looks unlike a stick (STARTER §4.2): it is still offered, and Confirm's Write
/// is then a hold that names it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Unlike {
    /// The system says it is fixed.
    Fixed,
    /// It is larger than 128 GB.
    Large,
    /// It holds an encrypted volume or a file system a stick does not use.
    Foreign,
}

/// The file systems a stick uses: FAT, exFAT, NTFS and UDF, as the adapters name them.
const STICK_FS: [&str; 8] = [
    "vfat", "fat", "fat12", "fat16", "fat32", "exfat", "ntfs", "udf",
];

/// Why the disk looks unlike a stick, the first reason that holds; none for a stick. A Faraday
/// stick is never foreign.
pub fn unlike(disk: &Disk) -> Option<Unlike> {
    if disk.fixed {
        return Some(Unlike::Fixed);
    }
    if disk.size > STICK_MAX_BYTES {
        return Some(Unlike::Large);
    }
    let foreign = disk.volumes.iter().any(|v| {
        v.encrypted
            || (!v.fs.is_empty()
                && !STICK_FS
                    .iter()
                    .any(|f| v.fs.as_str().eq_ignore_ascii_case(f)))
    });
    (foreign && disk.faraday.is_none()).then_some(Unlike::Foreign)
}

/// About how many minutes Clear the whole stick first adds: the stick's size over 8 MB/s,
/// rounded up (32 GB: 67).
pub fn clear_minutes(size: u64) -> u64 {
    size.div_ceil(CLEAR_BYTES_PER_MIN)
}

/// Whether what the adapter says of a disk's use refuses it. Mounted where the desktop mounts
/// removable disks (`/run/media`, `/media`) is free; mounted anywhere else, swap, a holder, the
/// running system, or not checked is in use: only a disk shown to be free is offered.
fn in_use(use_: Option<&InUse>) -> Option<Refused> {
    match use_? {
        InUse::Mounted(place) => {
            let p = place.as_str();
            let removable = p.starts_with("/run/media/") || p.starts_with("/media/");
            (!removable).then(|| Refused::Mounted(place.duplicate()))
        }
        InUse::Swap => Some(Refused::Swap),
        InUse::Held => Some(Refused::Held),
        InUse::System => Some(Refused::System),
        InUse::Unchecked => Some(Refused::Unchecked),
    }
}

/// Why a Name typed on Confirm is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NameRefused {
    /// Longer than 11 characters.
    Long,
    /// With a character a FAT name cannot hold.
    Character,
    /// A boot partition's name: `EFI`, `bootfs` or `FARADAYBOOT`.
    BootName,
}

/// The names the boot partitions carry, which a stick's Name never takes.
const BOOT_NAMES: [&str; 3] = ["EFI", "BOOTFS", "FARADAYBOOT"];

/// The Name on Confirm as FAT writes it: `None` for an empty field (no name is written), the
/// label in capitals otherwise, or why it is refused (Continue waits).
pub fn name(typed: &str) -> Result<Option<[u8; 11]>, NameRefused> {
    let label = faraday_fat::label_bytes(typed).map_err(|e| match e {
        faraday_fat::Error::Name(faraday_fat::BadName::Long) => NameRefused::Long,
        _ => NameRefused::Character,
    })?;
    if let Some(l) = label
        && BOOT_NAMES.contains(&shown(&l).as_str())
    {
        return Err(NameRefused::BootName);
    }
    Ok(label)
}

impl NameRefused {
    /// The line under the Name field.
    pub fn words(self) -> &'static str {
        let s = &EN;
        match self {
            NameRefused::Long => s.starter_name_long,
            NameRefused::Character => s.starter_name_character,
            NameRefused::BootName => s.starter_name_boot,
        }
    }
}

/// A label as the line under the Name field shows it ("Written as MY STICK"), the spaces FAT
/// pads it with taken off.
pub fn shown(label: &[u8; 11]) -> Text {
    let mut t = Text::with_room(11);
    for b in label {
        t.push(char::from(*b));
    }
    while t.as_str().ends_with(' ') {
        let _ = t.pop();
    }
    t
}

/// A disk's maker and model, as its row and Your choices name it; empty where it reports
/// neither.
pub fn label(disk: &Disk) -> Text {
    let parts: Vec<&str> = [disk.vendor.as_str(), disk.model.as_str()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
    Text::joined(&parts, " ")
}
