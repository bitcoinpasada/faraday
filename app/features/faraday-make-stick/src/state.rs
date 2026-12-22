//! The flow's state: what is being made, what the person chose at each step, the operating
//! system's facts as the flow last read them, and the write under way or ended. Nothing is a
//! secret: the Name is a public name, held by the text-field part.

use faraday_kernel::{AtLock, Flow, Public, SystemFacts};
use faraday_port::Text;
use faraday_port::system::{
    BootFile, BootSigner, Computer, DevImage, Disk, ImageFinding, Reason, WriteStage,
};
use faraday_text_field::{Rules, State as Field};

use crate::Step;
use crate::boot_check::Judged;
use crate::pick::Making;

/// The longest Name the field takes: past FAT's 11 characters, so a longer one is refused in
/// words rather than cut.
pub(crate) const NAME_CAP: usize = 32;

/// The operating system's facts the flow draws and decides by, as the last `Notice::Facts` left
/// them: the disks attached now, whether anything can write, the image the person gave, the
/// release's files not found, and the computer.
pub struct Seen {
    /// The disks the adapter lists.
    pub(crate) disks: Vec<Disk>,
    /// Nothing on this computer can write a stick from here.
    pub(crate) no_writer: bool,
    /// The image file the person gave, if any.
    pub(crate) given: Option<DevImage>,
    /// The release's image files not found.
    pub(crate) wanted: Vec<Text>,
    /// The computer, for the boot menu's entry.
    pub(crate) computer: Option<Computer>,
}

faraday_kernel::plain_at_lock!(Seen, Images, Signed, Ended, Versions, Unread, Dropped);

impl Seen {
    /// The facts as the view holds them now.
    pub(crate) fn of(system: &SystemFacts, versions: &Versions) -> Seen {
        let mut disks = system.disks.clone();
        versions.apply(&mut disks);
        Seen {
            disks,
            no_writer: system.no_writer,
            given: system.dev_image.clone(),
            wanted: system.images_wanted.clone(),
            computer: system.computer.clone(),
        }
    }
}

/// The versions read of sticks whose own listing did not carry one (Windows, where the read
/// is the elevated copy's), by the disk's identifier, serial and size: the release on the boot
/// partition and that partition's SHA-256. Kept across makings, for the session.
pub struct Versions(pub(crate) Vec<(DiskKey, Read)>);

/// A disk as the adapter names it: its identifier, serial and size.
pub(crate) type DiskKey = (Text, Text, u64);
/// The release on a boot partition (none for a stick made before Faraday put one there) and that
/// partition's SHA-256.
pub(crate) type Read = (Option<Text>, Option<Text>);

impl Versions {
    /// The disks with each unread Faraday stick's version put in place where one was read.
    pub(crate) fn apply(&self, disks: &mut [Disk]) {
        for d in disks {
            let key = (d.id.duplicate(), d.serial.duplicate(), d.size);
            if let Some(f) = d.faraday.as_mut().filter(|f| !f.read)
                && let Some((_, (release, sum))) = self.0.iter().find(|(k, _)| *k == key)
            {
                f.release = release.as_ref().map(Text::duplicate);
                f.boot_sha256 = sum.as_ref().map(Text::duplicate);
                f.read = true;
            }
        }
    }
}

/// Why the last read of a stick's version failed, said where Keep data was ticked.
pub struct Unread(pub(crate) Option<Reason>);

/// The files dropped on the window this session, by path: the finder looks at them with the
/// images in Downloads. Kept across makings, as the versions are.
pub struct Dropped(pub(crate) Vec<Text>);

/// What the finder answered.
pub struct Images {
    /// Each image file found, with its verdict.
    pub(crate) findings: Vec<ImageFinding>,
    /// The finder has been asked and not answered yet.
    pub(crate) looking: bool,
}

/// One I signed: the `.efi` files in Downloads and the one taken, checked against the release.
pub struct Signed {
    /// The folder looked in, once listed.
    pub(crate) folder: Option<Text>,
    /// The `.efi` files in it.
    pub(crate) files: Vec<Text>,
    /// The list has been asked and not answered yet.
    pub(crate) listing: bool,
    /// The file taken.
    pub(crate) chosen: Option<Text>,
    /// The check of the file taken has been asked and not answered yet.
    pub(crate) checking: bool,
    /// The check's answer: the file and who signed it, or why it cannot be written.
    pub(crate) checked: Option<Result<(BootFile, BootSigner), Reason>>,
}

impl Signed {
    /// Nothing listed, nothing taken.
    pub(crate) fn new() -> Signed {
        Signed {
            folder: None,
            files: Vec::new(),
            listing: false,
            chosen: None,
            checking: false,
            checked: None,
        }
    }

    /// The boot file checked and taken, once the check passed.
    pub(crate) fn file(&self) -> Option<&BootFile> {
        match &self.checked {
            Some(Ok((file, _))) => Some(file),
            Some(Err(_)) | None => None,
        }
    }
}

/// How the last write ended: written, or why not, as the adapter said.
pub struct Ended(pub(crate) Option<Result<(), Reason>>);

/// The disk chosen, as it was when the person chose it: what the write order names, so a disk
/// changed or swapped since is refused (STARTER §3.2 Confirm).
#[derive(Public, PartialEq, Eq)]
pub struct Chosen {
    /// The adapter's identifier.
    pub(crate) id: Text,
    /// The device name.
    pub(crate) device: Text,
    /// The serial number.
    pub(crate) serial: Text,
    /// The size in bytes.
    pub(crate) size: u64,
}

impl Chosen {
    /// The disk as it is now.
    pub(crate) fn of(disk: &Disk) -> Chosen {
        Chosen {
            id: disk.id.duplicate(),
            device: disk.device.duplicate(),
            serial: disk.serial.duplicate(),
            size: disk.size,
        }
    }

    /// Whether the disk listed now is the one chosen: the same identifier, device, serial and
    /// size.
    pub(crate) fn is(&self, disk: &Disk) -> bool {
        self.id == disk.id
            && self.device == disk.device
            && self.serial == disk.serial
            && self.size == disk.size
    }
}

/// What is written (STARTER §3.2 What to write?).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Write {
    /// New Faraday stick: the whole disk; everything on it is lost.
    Whole,
    /// Replace Faraday, keep data: the boot partition alone.
    Keep,
}

/// Which boot file a stick for a PC is written with (STARTER §4.5).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Boot {
    /// The release's, unsigned.
    Release,
    /// One the person signed, taken from Downloads.
    Signed,
}

/// The stage of a write, as the adapter reports it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Zeros over every sector first.
    Clearing,
    /// The image written.
    Writing,
    /// What was written read back and compared.
    ReadingBack,
}

impl Stage {
    /// The port's stage as the flow keeps it.
    pub(crate) fn of(stage: WriteStage) -> Stage {
        match stage {
            WriteStage::Clearing => Stage::Clearing,
            WriteStage::Writing => Stage::Writing,
            WriteStage::ReadingBack => Stage::ReadingBack,
        }
    }
}

/// The write under way: its stage and how much of it is done.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The stage.
    pub(crate) stage: Stage,
    /// Bytes done of the stage.
    pub(crate) done: u64,
    /// Bytes of the stage in all; 0 until the adapter says.
    pub(crate) total: u64,
}

/// The flow's own state.
#[derive(AtLock)]
pub struct MakeStick {
    /// A stick or a Pi card.
    #[lock(public)]
    pub(crate) making: Making,
    /// The step the flow is at.
    #[lock(public)]
    pub(crate) at: Step,
    /// The operating system's facts as the flow last read them.
    #[lock(shown)]
    pub(crate) seen: Seen,
    /// What the finder found.
    #[lock(shown)]
    pub(crate) images: Images,
    /// The image chosen, by its `.img` SHA-256; none: the first listed.
    #[lock(public)]
    pub(crate) image: Option<Text>,
    /// The disk the person chose: never one chosen for them.
    #[lock(public)]
    pub(crate) disk: Option<Chosen>,
    /// What is written.
    #[lock(public)]
    pub(crate) write: Write,
    /// The boot file, for a stick.
    #[lock(public)]
    pub(crate) boot: Boot,
    /// One I signed's list and check.
    #[lock(shown)]
    pub(crate) signed: Signed,
    /// Clear the whole stick first is ticked.
    #[lock(public)]
    pub(crate) clear_first: bool,
    /// The Name on Confirm: the text-field part's field.
    #[lock(typed)]
    pub(crate) name: Field,
    /// Typing goes to the Name.
    #[lock(public)]
    pub(crate) naming: bool,
    /// The write asked and not answered: its progress.
    #[lock(public)]
    pub(crate) writing: Option<Progress>,
    /// How the last write ended.
    #[lock(shown)]
    pub(crate) ended: Ended,
    /// The versions the elevated copy read this session.
    #[lock(shown)]
    pub(crate) versions: Versions,
    /// The files dropped on the window this session.
    #[lock(shown)]
    pub(crate) dropped: Dropped,
    /// The disk whose version is being read: the read asked and not answered.
    #[lock(public)]
    pub(crate) reading: Option<Text>,
    /// The disk whose read was still under way when the write was ordered: that answer saw the
    /// stick as it was before, and is dropped.
    #[lock(public)]
    pub(crate) stale: Option<Text>,
    /// Why the last read failed.
    #[lock(shown)]
    pub(crate) unread: Unread,
    /// What was judged of boot partitions this session.
    #[lock(shown)]
    pub(crate) judged: Judged,
    /// The window was asked to close while the write ran: it closes when the write ends.
    #[lock(public)]
    pub(crate) closing: bool,
}

impl MakeStick {
    /// The flow at its first step, nothing chosen, with the facts the view holds.
    pub(crate) fn new(making: Making, seen: Seen) -> MakeStick {
        MakeStick {
            making,
            at: Step::Disk,
            seen,
            images: Images {
                findings: Vec::new(),
                looking: false,
            },
            image: None,
            disk: None,
            write: Write::Whole,
            boot: Boot::Release,
            signed: Signed::new(),
            clear_first: false,
            name: Field::new(Rules::public().capped(NAME_CAP)),
            naming: false,
            writing: None,
            ended: Ended(None),
            versions: Versions(Vec::new()),
            dropped: Dropped(Vec::new()),
            reading: None,
            stale: None,
            unread: Unread(None),
            judged: Judged::new(),
            closing: false,
        }
    }
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<MakeStick>;
