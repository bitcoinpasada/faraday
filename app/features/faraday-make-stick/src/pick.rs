//! Which disks Make a stick offers, which it refuses, and the Name on Confirm
//! (STARTER §3.2 Which stick?, §4.2, §5.3; STICK-IDENTITY §6). Pure: the disks are the
//! operating-system adapter's facts, and the write is its ask.

use faraday_port::Text;
use faraday_port::system::{Bus, Disk, InUse};
use faraday_strings::{EN, fill};

/// The smallest disk a stick's image fits: 193 MiB and 20 KiB (F80).
pub const STICK_MIN_BYTES: u64 = 193 * 1024 * 1024 + 20 * 1024;
/// The smallest card a Pi card's image fits: 196 MiB (F80).
pub const CARD_MIN_BYTES: u64 = 196 * 1024 * 1024;

/// What is being made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
    pub fn words(&self) -> String {
        let s = &EN;
        match self {
            Refused::Mounted(place) => fill(s.starter_refused_mounted, &[place.as_str()]),
            Refused::Swap => s.starter_refused_swap.to_owned(),
            Refused::Held => s.starter_refused_held.to_owned(),
            Refused::Unchecked => s.starter_refused_unchecked.to_owned(),
            Refused::System => s.starter_refused_system.to_owned(),
            Refused::TooSmall(least) => {
                let mb = least.div_ceil(1_000_000);
                fill(
                    s.starter_refused_small,
                    &[&fill(s.starter_size_mb, &[&mb.to_string()])],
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

/// The disks Make a stick shows, in the adapter's order, each with why it is refused.
pub fn offered(disks: &[Disk], making: Making) -> Vec<(&Disk, Option<Refused>)> {
    disks
        .iter()
        .filter(|d| listed(d, making))
        .map(|d| (d, refused(d, making)))
        .collect()
}

/// Whether what the adapter says of a disk's use refuses it. Mounted where the desktop mounts
/// removable disks (`/run/media`, `/media`) is free; mounted anywhere else, swap, a holder, the
/// running system, or not checked is in use: only a disk shown to be free is offered.
fn in_use(use_: Option<&InUse>) -> Option<Refused> {
    match use_? {
        InUse::Mounted(place) => {
            let p = place.as_str();
            let removable = p.starts_with("/run/media/") || p.starts_with("/media/");
            (!removable).then(|| Refused::Mounted(place.clone()))
        }
        InUse::Swap => Some(Refused::Swap),
        InUse::Held => Some(Refused::Held),
        InUse::System => Some(Refused::System),
        InUse::Unchecked => Some(Refused::Unchecked),
    }
}

/// Why a Name typed on Confirm is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// A label as the line under the Name field shows it ("Written as MY STICK").
pub fn shown(label: &[u8; 11]) -> String {
    label
        .iter()
        .map(|b| char::from(*b))
        .collect::<String>()
        .trim_end()
        .to_owned()
}
