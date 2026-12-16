//! The Starter's operating system: its asks, answers and value types (02 §4.10). `main`'s
//! `StarterCommand` and `StarterEvent` value types, with `String` as `Text`.

use alloc::vec::Vec;
use core::fmt;

use faraday_text::{Text, secret::SecretText};

use crate::ask::{Answer, Ask, Request, request};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// The operating system the Starter runs on.
pub enum Os {
    #[default]
    /// Linux, one of the two systems the Starter runs on.
    Linux,
    /// Windows, one of the two systems the Starter runs on.
    Windows,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What the Starter knows of the computer.
pub struct Computer {
    /// The operating system.
    pub os: Os,
    /// The computer's maker.
    pub maker: Text,
    /// The computer's model name as its firmware reports it.
    pub model: Text,
    /// The product family.
    pub family: Text,
    /// Whether it boots by UEFI.
    pub uefi: bool,
    /// Whether the processor is ARM.
    pub arm: bool,
    /// Whether Secure Boot is on, if known.
    pub secure_boot: Option<bool>,
    /// Whether a TPM unlocks the drive.
    pub tpm_unlock: bool,
    /// The camera state.
    pub camera: Camera,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Whether the computer's camera can be used.
pub enum Camera {
    #[default]
    /// Not known yet.
    Unknown,
    /// A camera that can be used.
    Usable,
    /// A camera that cannot be used.
    NotUsable,
    /// No camera.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// BitLocker's protection on a drive.
pub enum Protection {
    /// Not protected.
    None,
    /// Protected.
    On,
    /// Protection suspended.
    Suspended,
    /// Not known.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A drive's BitLocker state.
pub struct BitLocker {
    /// The drive letter.
    pub drive: Text,
    /// The protection state.
    pub protection: Protection,
    /// How many more times Windows starts before protection turns back on by itself.
    pub starts_left: Option<u32>,
}

/// A BitLocker recovery key. The app checks its shape (P25); the port holds no check (P6).
pub struct RecoveryKey {
    /// The drive letter.
    pub drive: Text,
    /// The identifier.
    pub id: Text,
    /// The recovery key.
    pub key: SecretText,
}

impl fmt::Debug for RecoveryKey {
    /// Names the drive only (P16).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RecoveryKey({})", self.drive.as_str())
    }
}

/// How many times Windows starts before a suspension the Starter makes ends by itself (STARTER §6,
/// F49): the count its adapter asks Windows for (`DisableKeyProtectors`' `DisableCount`, as
/// `manage-bde -protectors -disable C: -RebootCount 3` sets it) and the one its Start page says.
/// Windows keeps the count and lowers it each time Windows starts; the BIOS and the stick do not
/// run Windows, so they do not count (to be confirmed on a Windows computer).
pub const SUSPEND_STARTS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// A step in handling BitLocker.
pub enum BitLockerStep {
    /// Suspend protection.
    Suspend,
    /// Resume protection.
    Resume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// How a disk is attached.
pub enum Bus {
    /// By USB.
    Usb,
    /// By an SD card reader.
    SdReader,
    /// Some other way.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What a disk is used for now.
pub enum InUse {
    /// Mounted at the given place.
    Mounted(Text),
    /// Used as swap.
    Swap,
    /// Held open by a program.
    Held,
    /// Not checked.
    Unchecked,
    /// Holds the running system.
    System,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A volume on a disk.
pub struct Volume {
    /// The volume's label.
    pub label: Option<Text>,
    /// Whether the volume holds files.
    pub files: bool,
    /// The file system.
    pub fs: Text,
    /// Whether the volume is encrypted.
    pub encrypted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What a Faraday stick carries.
pub struct FaradayStick {
    /// The release the stick carries.
    pub release: Option<Text>,
    /// Whether the stick could be read.
    pub read: bool,
    /// The SHA-256 of the stick's boot file.
    pub boot_sha256: Option<Text>,
}

/// What the boot partition of a Faraday stick is, against the release the Starter carries
/// (`docs/STARTER.md` §10.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootCheck {
    /// Exactly the release's boot partition.
    Matches,
    /// The release's, except the boot file the person signed (§4.5).
    MatchesSigned,
    /// Not the release's: an older or changed boot partition, or one left by a write that did not
    /// end (§4.4).
    Differs,
}

/// Judges `stick`'s boot partition against the listed image's boot sum `want`, whatever the
/// image's kind. `None` when nothing can be said: no sum listed, the stick's partition not read,
/// or it differs and `signed` (whether it is the release's with a signed boot file, the
/// adapter's second read) is not answered yet.
#[must_use]
pub fn boot_check(
    stick: &FaradayStick,
    want: Option<&str>,
    signed: Option<bool>,
) -> Option<BootCheck> {
    let read = stick.boot_sha256.as_ref()?;
    let want = want?;
    if read.as_str().eq_ignore_ascii_case(want) {
        return Some(BootCheck::Matches);
    }
    signed.map(|signed| {
        if signed {
            BootCheck::MatchesSigned
        } else {
            BootCheck::Differs
        }
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A disk the Starter sees.
pub struct Disk {
    /// The identifier.
    pub id: Text,
    /// The disk's device name.
    pub device: Text,
    /// The maker of the disk as the system reports it.
    pub vendor: Text,
    /// The disk's model name as the system reports it.
    pub model: Text,
    /// The disk's serial number.
    pub serial: Text,
    /// The disk's size in bytes.
    pub size: u64,
    /// How the disk is attached.
    pub bus: Bus,
    /// Whether the disk is fixed.
    pub fixed: bool,
    /// The disk's volumes.
    pub volumes: Vec<Volume>,
    /// What uses the disk now.
    pub in_use: Option<InUse>,
    /// What the disk holds of Faraday, if it is one of its sticks.
    pub faraday: Option<FaradayStick>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A development image the Starter holds.
pub struct DevImage {
    /// The file path.
    pub path: Text,
    /// The SHA-256 of the file.
    pub sha256: Text,
    /// The disk's size in bytes.
    pub size: u64,
    /// Whether the image holds only the boot part.
    pub boot_only: bool,
    /// The image's build id.
    pub build_id: Option<Text>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// A part of an installation.
pub enum InstallItem {
    /// The program.
    App,
    /// The menu entry.
    Menu,
    /// The Starter icon the install puts in place.
    Icon,
    /// The entry that removes the Starter from the system.
    UninstallEntry,
    /// The Starter settings the install writes.
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What the Starter installed.
pub struct Installed {
    /// The installed version.
    pub version: Text,
    /// What the install put in place.
    pub items: Vec<(InstallItem, Text)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// A stage of writing a stick.
pub enum WriteStage {
    /// Writing the image.
    Writing,
    /// The write is reading the stick back to compare it with the image.
    ReadingBack,
    /// Clearing the stick.
    Clearing,
}

/// What is wrong with a stick or an image's layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StickFault {
    /// The stick could not be read; the text says why.
    Reading(Text),
    /// No GPT header.
    NoHeader,
    /// The disk is not GPT.
    NotGpt,
    /// The GPT header is damaged.
    HeaderDamaged,
    /// The GPT header's checksum is wrong.
    HeaderChecksum,
    /// The partition entries are damaged.
    EntriesDamaged,
    /// The partition entries run past the end.
    EntriesPastEnd,
    /// The partition entries' checksum is wrong.
    EntriesChecksum,
    /// The number of partitions is wrong.
    Partitions(usize),
    /// The boot partition has the wrong type.
    BootType,
    /// The data partition has the wrong type.
    DataType,
    /// The boot partition is damaged.
    BootDamaged,
    /// The boot partition is smaller than the image's.
    BootSmall {
        /// The stick's boot partition size in bytes.
        boot: u64,
        /// The image's boot partition size in bytes.
        image: u64,
    },
    /// The boot partition is in the wrong place.
    BootPlace,
    /// The data partition is in the wrong place.
    DataPlace,
    /// The boot partition runs past the end.
    BootPastEnd,
    /// The card's layout is not the expected one.
    CardLayout,
    /// The disk has no serial number.
    NoSerial,
    /// The backup partition table is wrong.
    BackupTable,
    /// The partition name is wrong.
    Name,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What is wrong with a release image.
pub enum ReleaseFault {
    /// The image itself.
    Image,
    /// The file system inside the image.
    Fat(FatFault),
}

/// The port's copy of `faraday_fat::Error`, variant for variant (the port does not depend on
/// `faraday-fat`, P5); the Starter's adapter maps one to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FatFault {
    /// A read or write failed.
    Io,
    /// Not a FAT boot sector.
    NotFat(FatBoot),
    /// FAT12, which is not read.
    Fat12,
    /// The file system contradicts itself.
    Corrupt(FatCorrupt),
    /// The file is not there.
    NotFound,
    /// The name exists.
    Exists,
    /// The volume is full.
    Full,
    /// The folder is full.
    DirFull,
    /// The name cannot be held.
    Name(FatName),
    /// The file is too large.
    TooLarge,
}

/// `faraday_fat::Boot`: what in a boot sector is not FAT's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FatBoot {
    /// The boot sector's signature is wrong.
    Signature,
    /// The sector size is not supported.
    SectorSize,
    /// The cluster size is not supported.
    ClusterSize,
    /// There is no FAT.
    NoFat,
    /// The FAT holds no entries.
    EmptyFat,
    /// The FATs are larger than the volume.
    FatsLarger,
    /// There are too many clusters.
    TooManyClusters,
    /// The FAT32 root is wrong.
    Fat32Root,
    /// The FAT16 cluster count is wrong.
    Fat16Clusters,
    /// The FAT16 has no root.
    Fat16NoRoot,
    /// The volume is larger than its disk.
    VolumeLarger,
    /// The FAT is too small for its clusters.
    FatSmall,
    /// The root lies outside the volume.
    RootOutside,
}

/// `faraday_fat::Fault`: how the filesystem contradicts itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FatCorrupt {
    /// A cluster number is invalid.
    ClusterNumber,
    /// A cluster lies outside the volume.
    ClusterOutside,
    /// A cluster chain loops.
    Loop,
    /// A top folder name is too long.
    TopFolderLong,
    /// A folder name is too long.
    FolderLong,
    /// A file's chain is longer than its size.
    FileLonger,
    /// The root folder lists no files.
    EmptyRoot,
    /// A cluster is not written.
    Unwritten,
    /// Two files or folders claim the same cluster.
    SharedCluster,
    /// A chain's end is free.
    FreeEnd,
    /// The stick holds hidden entries.
    HiddenEntries,
}

/// `faraday_fat::BadName`: a name FAT cannot hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FatName {
    /// The name is empty.
    Empty,
    /// The name is too long.
    Long,
    /// The name ends with a space or a dot.
    Ending,
    /// The name holds a character FAT cannot.
    Character,
}

/// Why a system ask failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// No tool to write a stick is available.
    NoWriter,
    /// The ask is not carried here.
    NotCarried,
    /// The disk is not the one chosen.
    Changed {
        /// The disk's device name.
        device: Text,
        /// The disk's serial number.
        serial: Text,
        /// The disk's size in bytes.
        size: u64,
    },
    /// The disk is in use.
    InUse(InUse),
    /// The image holds only a boot part.
    BootOnly,
    /// The disk is too small.
    TooSmall {
        /// The disk's size in bytes.
        disk: u64,
        /// The image size in bytes.
        image: u64,
    },
    /// The payload's checksum is wrong.
    PayloadSum,
    /// The image file changed.
    ImageChanged {
        /// The file path.
        path: Text,
        /// The SHA-256 of the file.
        sha256: Text,
    },
    /// The disk went away.
    Gone,
    /// The disk's bus is not allowed.
    Bus(Text),
    /// The disk could not be unmounted.
    Unmounting(Text),
    /// The disk could not be opened for writing.
    OpenWrite(Text),
    /// The disk could not be opened for reading.
    OpenRead(Text),
    /// A device call failed.
    Device {
        /// The disk's device name.
        device: Text,
        /// The system's detail.
        detail: Text,
    },
    /// A flush failed.
    Flush {
        /// The disk's device name.
        device: Text,
        /// The system's detail.
        detail: Text,
    },
    /// The disk is not a Faraday stick.
    NotStick {
        /// The disk's device name.
        device: Text,
        /// What is wrong with the stick.
        fault: StickFault,
    },
    /// The image is not a Faraday stick image.
    NotStickImage(StickFault),
    /// The boot part of the image is larger than the stick's.
    BootLarger {
        /// The image size in bytes.
        image: u64,
        /// The stick's size in bytes.
        stick: u64,
    },
    /// The boot label is wrong.
    BootLabel,
    /// The boot part is too short.
    BootShort,
    /// The sector size is not the image's.
    SectorSize {
        /// The disk's device name.
        device: Text,
        /// The sector size in bytes.
        sector: u64,
    },
    /// The partition table changed.
    TableChanged(Text),
    /// The partition table could not be read.
    ReadingTable(Text),
    /// The ends of the stick did not read back.
    BackEnds {
        /// The disk's device name.
        device: Text,
        /// The place in bytes.
        at: u64,
    },
    /// The stick differs from the image.
    BackDiffers {
        /// The disk's device name.
        device: Text,
        /// The place in bytes.
        at: u64,
    },
    /// Reading the stick back failed.
    BackFailed {
        /// The disk's device name.
        device: Text,
        /// The system's detail.
        detail: Text,
    },
    /// The source could not be read.
    SourceRead(Text),
    /// Writing to the disk failed; the text says why.
    WriteFailed(Text),
    /// The image's bytes differ from those first read.
    PayloadChanged,
    /// The image is damaged.
    Damaged(Text),
    /// The image is longer than expected.
    Longer(u64),
    /// The image is shorter than expected.
    Shorter {
        /// The expected size in bytes.
        expected: u64,
        /// The actual size in bytes.
        actual: u64,
    },
    /// The sum of the image is wrong.
    WrongSum(Text),
    /// There is no home folder.
    NoHome,
    /// A file operation failed.
    File {
        /// The file path.
        path: Text,
        /// The system's detail.
        detail: Text,
    },
    /// A file stands in the way.
    InTheWay {
        /// The file path.
        path: Text,
    },
    /// A start failed.
    Start {
        /// The file path.
        path: Text,
        /// The system's detail.
        detail: Text,
    },
    /// The restart failed.
    Restart(Text),
    /// Something needed is missing.
    Missing(Text),
    /// The boot entry could not be handled.
    BootEntry(Text),
    /// There is no stick.
    NoStick,
    /// The stick holds the same build.
    SameBuild,
    /// The person declined.
    Declined,
    /// No administrator right.
    NoAdmin,
    /// The system is managed.
    Managed(u32),
    /// A BitLocker call failed.
    BitLocker {
        /// The call that failed.
        call: Text,
        /// The error code.
        code: u32,
    },
    /// The drive is not encrypted.
    NotEncrypted,
    /// The drive could not be read.
    NotRead,
    /// There is no recovery key.
    NoRecoveryKey,
    /// The key folder could not be used.
    KeyFolder,
    /// The boot file is another one.
    BootFileOther,
    /// The boot file was not judged.
    NotJudged,
    /// The boot file's signature is missing.
    BootFileUnsigned,
    /// The boot file's signature does not verify.
    BootFileBroken,
    /// The boot file could not be read.
    BootFileNotRead,
    /// The boot file's layout is wrong.
    BootFileLayout,
    /// The boot file could not be read; the text says why.
    BootFileRead(Text),
    /// The boot file's bytes differ from those judged.
    BootFileChanged(Text),
    /// The boot file is too large.
    BootFileLarge(Text),
    /// The release's boot file is wrong.
    ReleaseBootFile(ReleaseFault),
    /// The ask is not supported.
    Unsupported,
    /// The random read failed.
    Random(Text),
    /// The stick's read-back sum differs.
    BackSum {
        /// The disk's device name.
        device: Text,
        /// The SHA-256 of the file.
        sha256: Text,
    },
    /// The boot file's sum differs.
    BootSum {
        /// The SHA-256 of the file.
        sha256: Text,
    },
    /// P9: the wrong answer for the ask.
    Adapter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// What kind of device the check worries about.
pub enum ConcernKind {
    /// A television.
    Tv,
    /// A KVM switch.
    Kvm,
    /// A wireless receiver.
    Receiver,
    /// A Logitech Bolt wireless receiver.
    BoltReceiver,
    /// The computer is a virtual machine, not a physical one.
    VirtualMachine,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A device the check worries about.
pub struct Concern {
    /// What kind of device it is.
    pub kind: ConcernKind,
    /// The device's name as the system reports it.
    pub name: Text,
    /// The identifier.
    pub id: Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What a search for an image found.
pub enum ImageFinding {
    /// An image the Starter can use.
    Found(FoundImage),
    /// An image whose name does not match its contents.
    Mismatch {
        /// The image file.
        path: Text,
        /// The image's name.
        name: Text,
    },
    /// An image for another release.
    OtherRelease {
        /// The image file.
        path: Text,
        /// The image's name.
        name: Text,
        /// The release the image needs.
        needs: Text,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// An image found on the computer.
pub struct FoundImage {
    /// The file path.
    pub path: Text,
    /// The image's file name.
    pub name: Text,
    /// The SHA-256 of the compressed image.
    pub xz_sha256: Text,
    /// The SHA-256 of the image.
    pub img_sha256: Text,
    /// The image's size when unpacked, in bytes.
    pub inner_size: u64,
    /// The image's build id.
    pub build_id: Text,
    /// The board the image is for.
    pub board: Text,
    /// The panel the image is for.
    pub panel: Text,
    /// The starts the image holds.
    pub starts: Vec<Text>,
    /// The SHA-256 of the stick's boot file.
    pub boot_sha256: Option<Text>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// How a stick is written.
pub enum Mode {
    /// The whole stick is written.
    Whole,
    /// The data is kept.
    KeepData,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Where the image to write comes from.
pub enum Source {
    /// An image found by the search.
    Found {
        /// The file path.
        path: Text,
        /// The SHA-256 of the compressed image.
        xz_sha256: Text,
        /// The SHA-256 of the image.
        img_sha256: Text,
    },
    /// An image the person gave.
    Image {
        /// The file path.
        path: Text,
        /// The SHA-256 of the file.
        sha256: Text,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A boot file the Starter checked.
pub struct BootFile {
    /// The file path.
    pub path: Text,
    /// The SHA-256 of the file.
    pub sha256: Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Who signed a boot file.
pub struct BootSigner {
    /// The signer's subject.
    pub subject: Text,
    /// The signer's fingerprint.
    pub fingerprint: Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What to write to a stick.
pub struct WriteOrder {
    /// Where the image comes from.
    pub source: Source,
    /// The disk's identifier.
    pub disk: Text,
    /// The disk's device name.
    pub device: Text,
    /// The disk's serial number.
    pub serial: Text,
    /// The disk's size in bytes.
    pub size: u64,
    /// Whether the write keeps data.
    pub mode: Mode,
    /// Whether to clear the stick first.
    pub clear_first: bool,
    /// The boot file to put on the stick.
    pub boot_file: Option<BootFile>,
    /// The name to give the stick, if any.
    pub name: Option<Text>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What the Starter asks of the operating system.
pub enum SystemAsk {
    /// Its progress comes as `SystemFact::WriteProgress`.
    WriteStick(WriteOrder),
    /// Install the Starter.
    Install,
    /// Uninstall the Starter.
    Uninstall,
    /// Remove the Starter's boot entry from the firmware's list.
    RemoveBootEntry,
    /// Restart the computer into its firmware setup.
    RestartIntoFirmware,
    /// Restart the computer from the named stick.
    RestartFromStick {
        /// The disk's device name.
        device: Text,
    },
    /// Read the BitLocker state.
    ReadBitLocker,
    /// Do a BitLocker step.
    BitLocker(BitLockerStep),
    /// Answered with recovery keys as `SecretText`.
    ReadRecoveryKey,
    /// Read the version a stick holds.
    ReadVersion {
        /// The disk's identifier.
        disk: Text,
        /// The disk's serial number.
        serial: Text,
        /// The disk's size in bytes.
        size: u64,
        /// Where the image comes from.
        source: Option<Source>,
    },
    /// List the boot files found.
    ListBootFiles,
    /// Judge a boot file's signature.
    JudgeBoot {
        /// The disk's identifier.
        disk: Text,
        /// The disk's serial number.
        serial: Text,
        /// The disk's size in bytes.
        size: u64,
        /// The SHA-256 of the file.
        sha256: Text,
        /// The wanted boot file hash.
        want: Text,
        /// Where the image comes from.
        source: Source,
    },
    /// Read a boot file and judge its signature.
    CheckBootFile {
        /// The file path.
        path: Text,
        /// Where the image comes from.
        source: Source,
    },
    /// Look for image files among the dropped paths.
    FindImages {
        /// The paths dropped on the window.
        dropped: Vec<Text>,
    },
    /// Run the computer check again.
    CheckAgain,
    /// The desktop adapter makes the Demo's sticks folder, `BOOTSTICK` and `STICK-2`.
    PrepareDemoSticks,
}

/// An uninstall that ended: where the firmware's boot entry was left in place, why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uninstalled {
    /// Whether the boot entry was kept.
    pub boot_entry_kept: Option<Reason>,
}

/// What `ReadVersion` read of a stick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    /// The release on its boot partition (`None` for a stick made before Faraday put one there)
    /// and that partition's SHA-256 when it could be read; or why not.
    pub result: Result<(Option<Text>, Option<Text>), Reason>,
    /// Asked with a release: whether a partition that is not the release's is it with a boot
    /// file the person signed; `None` when it is the release's or was not judged.
    pub signed: Option<bool>,
}

/// The operating system's answer to a `SystemAsk`.
pub enum SystemAnswer {
    /// Whether the stick was written.
    WriteStick(Result<(), Reason>),
    /// Where the Starter was installed.
    Install(Result<Text, Reason>),
    /// What an uninstall left.
    Uninstall(Result<Uninstalled, Reason>),
    /// Whether the boot entry was removed.
    RemoveBootEntry(Result<(), Reason>),
    /// Whether the restart was made.
    RestartIntoFirmware(Result<(), Reason>),
    /// Whether the restart was made.
    RestartFromStick(Result<(), Reason>),
    /// The BitLocker state, if any.
    ReadBitLocker(Option<BitLocker>),
    /// The step's result.
    BitLocker {
        /// The outcome of one BitLocker step.
        step: BitLockerStep,
        /// Whether the step succeeded, or why not.
        result: Result<(), Reason>,
        /// The drive's state after it, the starts left among it: as the step read it at its end,
        /// else read again. `None` where there is no BitLocker.
        now: Option<BitLocker>,
    },
    /// The recovery keys, or why not.
    RecoveryKey(Result<Vec<RecoveryKey>, Reason>),
    /// The version a stick holds.
    VersionRead {
        /// The version found on the stick.
        disk: Text,
        /// The disk's serial number.
        serial: Text,
        /// The disk's size in bytes.
        size: u64,
        /// The installed version.
        version: Version,
    },
    /// The boot files found.
    BootFiles {
        /// The boot files found in the folder.
        folder: Text,
        /// Whether the volume holds files.
        files: Vec<Text>,
    },
    /// The boot file's judgement.
    BootJudged {
        /// The signature judgement of the boot file on the stick.
        disk: Text,
        /// The disk's serial number.
        serial: Text,
        /// The disk's size in bytes.
        size: u64,
        /// The SHA-256 of the file.
        sha256: Text,
        /// The wanted boot file hash.
        want: Text,
        /// Whether the boot file is signed, if known.
        signed: Option<bool>,
    },
    /// The result of checking a boot file.
    BootFileChecked {
        /// The file path.
        path: Text,
        /// Whether the boot file is signed and by whom, or why not.
        result: Result<(BootFile, BootSigner), Reason>,
    },
    /// The image files found, each with its verdict.
    ImagesFound(Vec<ImageFinding>),
    /// The check was made again.
    CheckedAgain,
    /// Whether the demo sticks were prepared.
    PrepareDemoSticks(Result<(), Reason>),
}

// One own type per ask, each a `Request` (02 §2.2).

/// The write order, as an ask.
pub struct WriteStick(pub WriteOrder);
request!(WriteStick => Result<(), Reason>;
    into a => Ask::System(SystemAsk::WriteStick(a.0));
    take r @ Answer::System(SystemAnswer::WriteStick(r)),
    fault Err(Reason::Adapter));

/// The install ask.
pub struct Install;
request!(Install => Result<Text, Reason>;
    into _a => Ask::System(SystemAsk::Install);
    take r @ Answer::System(SystemAnswer::Install(r)),
    fault Err(Reason::Adapter));

/// The uninstall ask.
pub struct Uninstall;
request!(Uninstall => Result<Uninstalled, Reason>;
    into _a => Ask::System(SystemAsk::Uninstall);
    take r @ Answer::System(SystemAnswer::Uninstall(r)),
    fault Err(Reason::Adapter));

/// The boot-entry removal ask.
pub struct RemoveBootEntry;
request!(RemoveBootEntry => Result<(), Reason>;
    into _a => Ask::System(SystemAsk::RemoveBootEntry);
    take r @ Answer::System(SystemAnswer::RemoveBootEntry(r)),
    fault Err(Reason::Adapter));

/// The restart-into-firmware ask.
pub struct RestartIntoFirmware;
request!(RestartIntoFirmware => Result<(), Reason>;
    into _a => Ask::System(SystemAsk::RestartIntoFirmware);
    take r @ Answer::System(SystemAnswer::RestartIntoFirmware(r)),
    fault Err(Reason::Adapter));

/// The restart-from-stick ask.
pub struct RestartFromStick {
    /// The disk's device name.
    pub device: Text,
}
request!(RestartFromStick => Result<(), Reason>;
    into a => Ask::System(SystemAsk::RestartFromStick { device: a.device });
    take r @ Answer::System(SystemAnswer::RestartFromStick(r)),
    fault Err(Reason::Adapter));

/// The BitLocker read ask.
pub struct ReadBitLocker;
request!(ReadBitLocker => Option<BitLocker>;
    into _a => Ask::System(SystemAsk::ReadBitLocker);
    take r @ Answer::System(SystemAnswer::ReadBitLocker(r)),
    fault None);

/// The BitLocker step ask, answered with whether it was done and the drive's state after it
/// (`None` where that could not be read).
pub struct BitLockerDo(pub BitLockerStep);

impl From<BitLockerDo> for Ask {
    fn from(a: BitLockerDo) -> Ask {
        Ask::System(SystemAsk::BitLocker(a.0))
    }
}

// Written out: `request!` takes one value of an answer, and this one is two.
impl Request for BitLockerDo {
    type Answer = (Result<(), Reason>, Option<BitLocker>);

    fn take(answer: Answer) -> Result<Self::Answer, Answer> {
        match answer {
            Answer::System(SystemAnswer::BitLocker { result, now, .. }) => Ok((result, now)),
            other => Err(other),
        }
    }

    fn fault() -> Self::Answer {
        (Err(Reason::Adapter), None)
    }
}

/// The recovery key read ask.
pub struct ReadRecoveryKey;
request!(ReadRecoveryKey => Result<Vec<RecoveryKey>, Reason>;
    into _a => Ask::System(SystemAsk::ReadRecoveryKey);
    take r @ Answer::System(SystemAnswer::RecoveryKey(r)),
    fault Err(Reason::Adapter));

/// The version read ask.
pub struct ReadVersion {
    /// The ask to read the version a stick holds.
    pub disk: Text,
    /// The disk's serial number.
    pub serial: Text,
    /// The disk's size in bytes.
    pub size: u64,
    /// Where the image comes from.
    pub source: Option<Source>,
}
request!(ReadVersion => Version;
    into a => Ask::System(SystemAsk::ReadVersion {
        disk: a.disk,
        serial: a.serial,
        size: a.size,
        source: a.source,
    });
    take r @ Answer::System(SystemAnswer::VersionRead { version: r, .. }),
    fault Version { result: Err(Reason::Adapter), signed: None });

/// The boot file list ask.
pub struct ListBootFiles;

impl From<ListBootFiles> for Ask {
    fn from(_ask: ListBootFiles) -> Ask {
        Ask::System(SystemAsk::ListBootFiles)
    }
}

/// By hand, not by `request!`: the answer is the folder and its files, two fields.
impl Request for ListBootFiles {
    type Answer = (Text, Vec<Text>);

    fn take(answer: Answer) -> Result<Self::Answer, Answer> {
        match answer {
            Answer::System(SystemAnswer::BootFiles { folder, files }) => Ok((folder, files)),
            other => Err(other),
        }
    }

    fn fault() -> Self::Answer {
        (Text::new(), Vec::new())
    }
}

/// The boot judgement ask.
pub struct JudgeBoot {
    /// The ask to judge the signature of the boot file on a stick.
    pub disk: Text,
    /// The disk's serial number.
    pub serial: Text,
    /// The disk's size in bytes.
    pub size: u64,
    /// The SHA-256 of the file.
    pub sha256: Text,
    /// The wanted boot file hash.
    pub want: Text,
    /// Where the image comes from.
    pub source: Source,
}
request!(JudgeBoot => Option<bool>;
    into a => Ask::System(SystemAsk::JudgeBoot {
        disk: a.disk,
        serial: a.serial,
        size: a.size,
        sha256: a.sha256,
        want: a.want,
        source: a.source,
    });
    take r @ Answer::System(SystemAnswer::BootJudged { signed: r, .. }),
    fault None);

/// The boot file check ask.
pub struct CheckBootFile {
    /// The file path.
    pub path: Text,
    /// Where the image comes from.
    pub source: Source,
}
request!(CheckBootFile => Result<(BootFile, BootSigner), Reason>;
    into a => Ask::System(SystemAsk::CheckBootFile { path: a.path, source: a.source });
    take r @ Answer::System(SystemAnswer::BootFileChecked { result: r, .. }),
    fault Err(Reason::Adapter));

/// The image search ask.
pub struct FindImages {
    /// The paths dropped on the window.
    pub dropped: Vec<Text>,
}
request!(FindImages => Vec<ImageFinding>;
    into a => Ask::System(SystemAsk::FindImages { dropped: a.dropped });
    take r @ Answer::System(SystemAnswer::ImagesFound(r)),
    fault Vec::new());

/// The check-again ask.
pub struct CheckAgain;
/// Answered `CheckedAgain` once the facts it made were sent (02 §4.10).
impl From<CheckAgain> for Ask {
    fn from(_ask: CheckAgain) -> Ask {
        Ask::System(SystemAsk::CheckAgain)
    }
}

/// By hand, not by `request!`: the answer carries nothing to bind.
impl Request for CheckAgain {
    type Answer = ();

    fn take(answer: Answer) -> Result<Self::Answer, Answer> {
        match answer {
            Answer::System(SystemAnswer::CheckedAgain) => Ok(()),
            other => Err(other),
        }
    }

    fn fault() -> Self::Answer {}
}

/// The demo stick preparation ask.
pub struct PrepareDemoSticks;
request!(PrepareDemoSticks => Result<(), Reason>;
    into _a => Ask::System(SystemAsk::PrepareDemoSticks);
    take r @ Answer::System(SystemAnswer::PrepareDemoSticks(r)),
    fault Err(Reason::Adapter));
