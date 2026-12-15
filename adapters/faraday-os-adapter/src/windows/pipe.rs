//! What the elevated writer tells the Starter over its pipe
//! (`docs/STARTER.md` §2): one line of UTF-8 per message, fields separated
//! by a tab, text fields with `\`, tab and newline escaped. Plain text,
//! so the tests check every message's round trip on any system.
//!
//! ```text
//! progress writing 1048576 202395648
//! progress reading-back 1048576 202395648
//! ok
//! failed TooSmall 15931539456 202395648
//! ```
//!
//! The elevated copy's `--read-version` answers on the
//! same kind of pipe: `release` and the release string found on the
//! stick's boot partition, then the SHA-256 of that partition when it
//! was read, or `release` alone for none, then `signed yes` or `signed
//! no` when a release was named and the partition is not its own, then `ok`; or
//! `failed` and the reason.

use std::io::BufRead;

use faraday_port::Text;
use faraday_port::system::{
    FatBoot as Boot, FatCorrupt as Fault, FatFault as Fat, FatName as BadName, InUse, Reason,
    ReleaseFault, StickFault, WriteStage,
};

/// The longest line read; a longer one ends the conversation.
pub const MAX_LINE: usize = 8192;

/// One message from the elevated writer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// How far the write is.
    Progress {
        /// Writing or reading back.
        stage: WriteStage,
        /// Bytes done.
        done: u64,
        /// Bytes in all.
        total: u64,
    },
    /// The write ended: read back and matched, or why not.
    Done(Result<(), Reason>),
    /// `--read-version`: the release string on the stick's boot
    /// partition, or `None` for a stick made before Faraday put one there.
    Release(Option<String>, Option<String>),
    /// `--read-version` with a release named, after `release`: whether the
    /// boot partition read is the release's with only a boot file the
    /// person signed in its place (`docs/STARTER.md` §10.4). Sent only for
    /// a partition that is not the release's own.
    Signed(bool),
}

pub(crate) fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

pub(crate) fn unescape(s: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            // not wording: a name or an error of the pipe's lines
            _ => return Err(String::from("a bad escape")),
        }
    }
    Ok(out)
}

/// A reason as a name and its fields.
pub(crate) fn reason_fields(r: &Reason) -> (&'static str, Vec<String>) {
    let s = |v: &str| v.to_string();
    let n = |v: u64| v.to_string();
    match r {
        Reason::NoWriter => ("NoWriter", vec![]),
        Reason::NotCarried => ("NotCarried", vec![]),
        Reason::Changed {
            device,
            serial,
            size,
            // not wording: a name or an error of the pipe's lines
        } => ("Changed", vec![s(device), s(serial), n(*size)]),
        Reason::InUse(InUse::Mounted(at)) => ("InUseMounted", vec![s(at)]),
        Reason::InUse(InUse::Swap) => ("InUseSwap", vec![]),
        Reason::InUse(InUse::System) => ("InUseSystem", vec![]),
        Reason::InUse(InUse::Held) => ("InUseHeld", vec![]),
        Reason::InUse(InUse::Unchecked) => ("InUseUnchecked", vec![]),
        Reason::BootOnly => ("BootOnly", vec![]),
        Reason::TooSmall { disk, image } => ("TooSmall", vec![n(*disk), n(*image)]),
        Reason::PayloadSum => ("PayloadSum", vec![]),
        Reason::ImageChanged { path, sha256 } => ("ImageChanged", vec![s(path), s(sha256)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Gone => ("Gone", vec![]),
        // not wording: a name or an error of the pipe's lines
        Reason::Bus(d) => ("Bus", vec![s(d)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Unmounting(d) => ("Unmounting", vec![s(d)]),
        Reason::OpenWrite(d) => ("OpenWrite", vec![s(d)]),
        Reason::OpenRead(d) => ("OpenRead", vec![s(d)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Device { device, detail } => ("Device", vec![s(device), s(detail)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Flush { device, detail } => ("Flush", vec![s(device), s(detail)]),
        Reason::NotStick { device, fault } => {
            let mut f = vec![s(device)];
            f.extend(fault_fields(fault));
            ("NotStick", f)
        }
        Reason::NotStickImage(fault) => ("NotStickImage", fault_fields(fault)),
        Reason::BootLarger { image, stick } => ("BootLarger", vec![n(*image), n(*stick)]),
        Reason::BootLabel => ("BootLabel", vec![]),
        Reason::BootShort => ("BootShort", vec![]),
        Reason::SectorSize { device, sector } => ("SectorSize", vec![s(device), n(*sector)]),
        Reason::TableChanged(d) => ("TableChanged", vec![s(d)]),
        Reason::ReadingTable(d) => ("ReadingTable", vec![s(d)]),
        Reason::BackEnds { device, at } => ("BackEnds", vec![s(device), n(*at)]),
        Reason::BackDiffers { device, at } => ("BackDiffers", vec![s(device), n(*at)]),
        Reason::BackFailed { device, detail } => ("BackFailed", vec![s(device), s(detail)]),
        Reason::BackSum { device, sha256 } => ("BackSum", vec![s(device), s(sha256)]),
        Reason::BootSum { sha256 } => ("BootSum", vec![s(sha256)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Random(d) => ("Random", vec![s(d)]),
        Reason::SourceRead(d) => ("SourceRead", vec![s(d)]),
        Reason::WriteFailed(d) => ("WriteFailed", vec![s(d)]),
        Reason::PayloadChanged => ("PayloadChanged", vec![]),
        // not wording: a name or an error of the pipe's lines
        Reason::Damaged(d) => ("Damaged", vec![s(d)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Longer(v) => ("Longer", vec![n(*v)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Shorter { expected, actual } => ("Shorter", vec![n(*expected), n(*actual)]),
        Reason::WrongSum(d) => ("WrongSum", vec![s(d)]),
        Reason::NoHome => ("NoHome", vec![]),
        // not wording: a name or an error of the pipe's lines
        Reason::File { path, detail } => ("File", vec![s(path), s(detail)]),
        Reason::InTheWay { path } => ("InTheWay", vec![s(path)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Start { path, detail } => ("Start", vec![s(path), s(detail)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Restart(d) => ("Restart", vec![s(d)]),
        // not wording: a name or an error of the pipe's lines
        Reason::Missing(d) => ("Missing", vec![s(d)]),
        Reason::BootEntry(d) => ("BootEntry", vec![s(d)]),
        Reason::NoStick => ("NoStick", vec![]),
        Reason::SameBuild => ("SameBuild", vec![]),
        // not wording: a name or an error of the pipe's lines
        Reason::Declined => ("Declined", vec![]),
        // not wording: a name or an error of the pipe's lines
        Reason::Unsupported => ("Unsupported", vec![]),
        Reason::NoAdmin => ("NoAdmin", vec![]),
        // not wording: a name or an error of the pipe's lines
        Reason::Managed(c) => ("Managed", vec![n(u64::from(*c))]),
        Reason::BitLocker { call, code } => ("BitLocker", vec![s(call), n(u64::from(*code))]),
        Reason::NotEncrypted => ("NotEncrypted", vec![]),
        Reason::NotRead => ("NotRead", vec![]),
        Reason::NoRecoveryKey => ("NoRecoveryKey", vec![]),
        Reason::KeyFolder => ("KeyFolder", vec![]),
        Reason::BootFileOther => ("BootFileOther", vec![]),
        Reason::NotJudged => ("NotJudged", vec![]),
        Reason::BootFileUnsigned => ("BootFileUnsigned", vec![]),
        Reason::BootFileBroken => ("BootFileBroken", vec![]),
        Reason::BootFileNotRead => ("BootFileNotRead", vec![]),
        Reason::BootFileLayout => ("BootFileLayout", vec![]),
        Reason::BootFileRead(p) => ("BootFileRead", vec![s(p)]),
        Reason::BootFileChanged(p) => ("BootFileChanged", vec![s(p)]),
        Reason::BootFileLarge(p) => ("BootFileLarge", vec![s(p)]),
        Reason::ReleaseBootFile(f) => ("ReleaseBootFile", vec![s(release_fault_name(f))]),
        // The port's own (no answer came), which `main` has not: no elevated copy says it,
        // and one read is refused as no reason.
        // not wording: a name or an error of the pipe's lines
        Reason::Adapter => ("Adapter", vec![]),
    }
}

fn fault_fields(f: &StickFault) -> Vec<String> {
    let name = |v: &str| vec![v.to_string()];
    match f {
        // not wording: a name or an error of the pipe's lines
        StickFault::Reading(d) => vec!["Reading".into(), d.to_string()],
        StickFault::NoHeader => name("NoHeader"),
        StickFault::NotGpt => name("NotGpt"),
        StickFault::HeaderDamaged => name("HeaderDamaged"),
        StickFault::HeaderChecksum => name("HeaderChecksum"),
        StickFault::EntriesDamaged => name("EntriesDamaged"),
        StickFault::EntriesPastEnd => name("EntriesPastEnd"),
        StickFault::EntriesChecksum => name("EntriesChecksum"),
        // not wording: a name or an error of the pipe's lines
        StickFault::Partitions(n) => vec!["Partitions".into(), n.to_string()],
        StickFault::BootType => name("BootType"),
        StickFault::DataType => name("DataType"),
        StickFault::BootDamaged => name("BootDamaged"),
        StickFault::BootSmall { boot, image } => {
            vec!["BootSmall".into(), boot.to_string(), image.to_string()]
        }
        StickFault::BootPlace => name("BootPlace"),
        StickFault::DataPlace => name("DataPlace"),
        StickFault::CardLayout => name("CardLayout"),
        StickFault::NoSerial => name("NoSerial"),
        StickFault::BackupTable => name("BackupTable"),
        // not wording: a name or an error of the pipe's lines
        StickFault::Name => name("Name"),
        StickFault::BootPastEnd => name("BootPastEnd"),
    }
}

/// Fields read in order.
pub(crate) struct Fields<'a>(pub(crate) std::slice::Iter<'a, String>);

impl Fields<'_> {
    fn s(&mut self) -> Result<String, String> {
        self.0
            .next()
            .cloned()
            // not wording: a name or an error of the pipe's lines
            .ok_or_else(|| String::from("a field missing"))
    }

    /// A field as the port's text.
    fn t(&mut self) -> Result<Text, String> {
        self.s().map(|s| Text::of(&s))
    }

    fn n(&mut self) -> Result<u64, String> {
        // not wording: a name or an error of the pipe's lines
        self.s()?.parse().map_err(|_| String::from("not a number"))
    }

    pub(crate) fn end(&mut self) -> Result<(), String> {
        match self.0.next() {
            None => Ok(()),
            // not wording: a name or an error of the pipe's lines
            Some(_) => Err(String::from("a field too many")),
        }
    }
}

fn fault(f: &mut Fields<'_>) -> Result<StickFault, String> {
    Ok(match f.s()?.as_str() {
        // not wording: a name or an error of the pipe's lines
        "Reading" => StickFault::Reading(f.t()?),
        "NoHeader" => StickFault::NoHeader,
        "NotGpt" => StickFault::NotGpt,
        "HeaderDamaged" => StickFault::HeaderDamaged,
        "HeaderChecksum" => StickFault::HeaderChecksum,
        "EntriesDamaged" => StickFault::EntriesDamaged,
        "EntriesPastEnd" => StickFault::EntriesPastEnd,
        "EntriesChecksum" => StickFault::EntriesChecksum,
        // not wording: a name or an error of the pipe's lines
        "Partitions" => StickFault::Partitions(usize::try_from(f.n()?).map_err(|e| e.to_string())?),
        "BootType" => StickFault::BootType,
        "DataType" => StickFault::DataType,
        "BootDamaged" => StickFault::BootDamaged,
        "BootSmall" => StickFault::BootSmall {
            boot: f.n()?,
            image: f.n()?,
        },
        "BootPlace" => StickFault::BootPlace,
        "DataPlace" => StickFault::DataPlace,
        "CardLayout" => StickFault::CardLayout,
        "NoSerial" => StickFault::NoSerial,
        "BackupTable" => StickFault::BackupTable,
        // not wording: a name or an error of the pipe's lines
        "Name" => StickFault::Name,
        "BootPastEnd" => StickFault::BootPastEnd,
        // not wording: a name or an error of the pipe's lines
        other => return Err(format!("{other}: not a fault")),
    })
}

/// Every kind of [`ReleaseFault`], by the name the pipe carries: the
/// kind goes over the pipe and the window words it, so no words cross.
pub const RELEASE_FAULTS: [(&str, ReleaseFault); 36] = [
    // not wording: a name or an error of the pipe's lines
    ("Image", ReleaseFault::Image),
    // not wording: a name or an error of the pipe's lines
    ("Io", ReleaseFault::Fat(Fat::Io)),
    ("Fat12", ReleaseFault::Fat(Fat::Fat12)),
    ("NotFound", ReleaseFault::Fat(Fat::NotFound)),
    // not wording: a name or an error of the pipe's lines
    ("Exists", ReleaseFault::Fat(Fat::Exists)),
    // not wording: a name or an error of the pipe's lines
    ("Full", ReleaseFault::Fat(Fat::Full)),
    ("DirFull", ReleaseFault::Fat(Fat::DirFull)),
    ("TooLarge", ReleaseFault::Fat(Fat::TooLarge)),
    // not wording: a name or an error of the pipe's lines
    ("Signature", ReleaseFault::Fat(Fat::NotFat(Boot::Signature))),
    (
        "SectorSize",
        ReleaseFault::Fat(Fat::NotFat(Boot::SectorSize)),
    ),
    (
        "ClusterSize",
        ReleaseFault::Fat(Fat::NotFat(Boot::ClusterSize)),
    ),
    ("NoFat", ReleaseFault::Fat(Fat::NotFat(Boot::NoFat))),
    ("EmptyFat", ReleaseFault::Fat(Fat::NotFat(Boot::EmptyFat))),
    (
        "FatsLarger",
        ReleaseFault::Fat(Fat::NotFat(Boot::FatsLarger)),
    ),
    (
        "TooManyClusters",
        ReleaseFault::Fat(Fat::NotFat(Boot::TooManyClusters)),
    ),
    ("Fat32Root", ReleaseFault::Fat(Fat::NotFat(Boot::Fat32Root))),
    (
        "Fat16Clusters",
        ReleaseFault::Fat(Fat::NotFat(Boot::Fat16Clusters)),
    ),
    (
        "Fat16NoRoot",
        ReleaseFault::Fat(Fat::NotFat(Boot::Fat16NoRoot)),
    ),
    (
        "VolumeLarger",
        ReleaseFault::Fat(Fat::NotFat(Boot::VolumeLarger)),
    ),
    ("FatSmall", ReleaseFault::Fat(Fat::NotFat(Boot::FatSmall))),
    (
        "RootOutside",
        ReleaseFault::Fat(Fat::NotFat(Boot::RootOutside)),
    ),
    (
        "ClusterNumber",
        ReleaseFault::Fat(Fat::Corrupt(Fault::ClusterNumber)),
    ),
    (
        "ClusterOutside",
        ReleaseFault::Fat(Fat::Corrupt(Fault::ClusterOutside)),
    ),
    // not wording: a name or an error of the pipe's lines
    ("Loop", ReleaseFault::Fat(Fat::Corrupt(Fault::Loop))),
    (
        "TopFolderLong",
        ReleaseFault::Fat(Fat::Corrupt(Fault::TopFolderLong)),
    ),
    (
        "FolderLong",
        ReleaseFault::Fat(Fat::Corrupt(Fault::FolderLong)),
    ),
    (
        "FileLonger",
        ReleaseFault::Fat(Fat::Corrupt(Fault::FileLonger)),
    ),
    (
        "EmptyRoot",
        ReleaseFault::Fat(Fat::Corrupt(Fault::EmptyRoot)),
    ),
    (
        // not wording: a name or an error of the pipe's lines
        "Unwritten",
        ReleaseFault::Fat(Fat::Corrupt(Fault::Unwritten)),
    ),
    (
        "SharedCluster",
        ReleaseFault::Fat(Fat::Corrupt(Fault::SharedCluster)),
    ),
    ("FreeEnd", ReleaseFault::Fat(Fat::Corrupt(Fault::FreeEnd))),
    (
        "HiddenEntries",
        ReleaseFault::Fat(Fat::Corrupt(Fault::HiddenEntries)),
    ),
    ("NameEmpty", ReleaseFault::Fat(Fat::Name(BadName::Empty))),
    ("NameLong", ReleaseFault::Fat(Fat::Name(BadName::Long))),
    ("NameEnding", ReleaseFault::Fat(Fat::Name(BadName::Ending))),
    (
        "NameCharacter",
        ReleaseFault::Fat(Fat::Name(BadName::Character)),
    ),
];

/// The name of `f` in [`RELEASE_FAULTS`], which lists every kind.
fn release_fault_name(f: &ReleaseFault) -> &'static str {
    RELEASE_FAULTS
        .iter()
        .find(|(_, k)| k == f)
        .map(|(n, _)| *n)
        .unwrap_or_else(|| unreachable!("every kind is in RELEASE_FAULTS"))
}

fn release_fault(name: &str) -> Result<ReleaseFault, String> {
    RELEASE_FAULTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, k)| k.clone())
        // not wording: a name or an error of the pipe's lines
        .ok_or_else(|| format!("{name}: not a release fault"))
}

fn code(n: u64) -> Result<u32, String> {
    // not wording: a name or an error of the pipe's lines
    u32::try_from(n).map_err(|_| String::from("not a code"))
}

/// The reasons that carry nothing, by their names.
const BARE: [(&str, Reason); 28] = [
    ("NoWriter", Reason::NoWriter),
    ("NotCarried", Reason::NotCarried),
    ("InUseSwap", Reason::InUse(InUse::Swap)),
    ("InUseSystem", Reason::InUse(InUse::System)),
    ("InUseHeld", Reason::InUse(InUse::Held)),
    ("InUseUnchecked", Reason::InUse(InUse::Unchecked)),
    ("BootOnly", Reason::BootOnly),
    ("PayloadSum", Reason::PayloadSum),
    // not wording: a name or an error of the pipe's lines
    ("Gone", Reason::Gone),
    ("BootLabel", Reason::BootLabel),
    ("BootShort", Reason::BootShort),
    ("PayloadChanged", Reason::PayloadChanged),
    ("NoHome", Reason::NoHome),
    ("NoStick", Reason::NoStick),
    ("SameBuild", Reason::SameBuild),
    // not wording: a name or an error of the pipe's lines
    ("Declined", Reason::Declined),
    // not wording: a name or an error of the pipe's lines
    ("Unsupported", Reason::Unsupported),
    ("NoAdmin", Reason::NoAdmin),
    ("NotEncrypted", Reason::NotEncrypted),
    ("NotRead", Reason::NotRead),
    ("NoRecoveryKey", Reason::NoRecoveryKey),
    ("KeyFolder", Reason::KeyFolder),
    ("BootFileOther", Reason::BootFileOther),
    ("NotJudged", Reason::NotJudged),
    ("BootFileUnsigned", Reason::BootFileUnsigned),
    ("BootFileBroken", Reason::BootFileBroken),
    ("BootFileNotRead", Reason::BootFileNotRead),
    ("BootFileLayout", Reason::BootFileLayout),
];

pub(crate) fn reason(name: &str, f: &mut Fields<'_>) -> Result<Reason, String> {
    Ok(match name {
        // not wording: a name or an error of the pipe's lines
        "Changed" => Reason::Changed {
            device: f.t()?,
            serial: f.t()?,
            size: f.n()?,
        },
        "InUseMounted" => Reason::InUse(InUse::Mounted(f.t()?)),
        "TooSmall" => Reason::TooSmall {
            disk: f.n()?,
            image: f.n()?,
        },
        "ImageChanged" => Reason::ImageChanged {
            path: f.t()?,
            sha256: f.t()?,
        },
        // not wording: a name or an error of the pipe's lines
        "Bus" => Reason::Bus(f.t()?),
        // not wording: a name or an error of the pipe's lines
        "Unmounting" => Reason::Unmounting(f.t()?),
        "OpenWrite" => Reason::OpenWrite(f.t()?),
        "OpenRead" => Reason::OpenRead(f.t()?),
        // not wording: a name or an error of the pipe's lines
        "Device" => Reason::Device {
            device: f.t()?,
            detail: f.t()?,
        },
        // not wording: a name or an error of the pipe's lines
        "Flush" => Reason::Flush {
            device: f.t()?,
            detail: f.t()?,
        },
        "NotStick" => Reason::NotStick {
            device: f.t()?,
            fault: fault(f)?,
        },
        "NotStickImage" => Reason::NotStickImage(fault(f)?),
        "BootLarger" => Reason::BootLarger {
            image: f.n()?,
            stick: f.n()?,
        },
        "SectorSize" => Reason::SectorSize {
            device: f.t()?,
            sector: f.n()?,
        },
        "TableChanged" => Reason::TableChanged(f.t()?),
        "ReadingTable" => Reason::ReadingTable(f.t()?),
        "BackEnds" => Reason::BackEnds {
            device: f.t()?,
            at: f.n()?,
        },
        "BackDiffers" => Reason::BackDiffers {
            device: f.t()?,
            at: f.n()?,
        },
        "BackFailed" => Reason::BackFailed {
            device: f.t()?,
            detail: f.t()?,
        },
        "BackSum" => Reason::BackSum {
            device: f.t()?,
            sha256: f.t()?,
        },
        "BootSum" => Reason::BootSum { sha256: f.t()? },
        // not wording: a name or an error of the pipe's lines
        "Random" => Reason::Random(f.t()?),
        "SourceRead" => Reason::SourceRead(f.t()?),
        "WriteFailed" => Reason::WriteFailed(f.t()?),
        // not wording: a name or an error of the pipe's lines
        "Damaged" => Reason::Damaged(f.t()?),
        // not wording: a name or an error of the pipe's lines
        "Longer" => Reason::Longer(f.n()?),
        // not wording: a name or an error of the pipe's lines
        "Shorter" => Reason::Shorter {
            expected: f.n()?,
            actual: f.n()?,
        },
        "WrongSum" => Reason::WrongSum(f.t()?),
        // not wording: a name or an error of the pipe's lines
        "File" => Reason::File {
            path: f.t()?,
            detail: f.t()?,
        },
        "InTheWay" => Reason::InTheWay { path: f.t()? },
        // not wording: a name or an error of the pipe's lines
        "Start" => Reason::Start {
            path: f.t()?,
            detail: f.t()?,
        },
        // not wording: a name or an error of the pipe's lines
        "Restart" => Reason::Restart(f.t()?),
        // not wording: a name or an error of the pipe's lines
        "Missing" => Reason::Missing(f.t()?),
        "BootEntry" => Reason::BootEntry(f.t()?),
        // not wording: a name or an error of the pipe's lines
        "Managed" => Reason::Managed(code(f.n()?)?),
        "BitLocker" => Reason::BitLocker {
            call: f.t()?,
            code: code(f.n()?)?,
        },
        "BootFileChanged" => Reason::BootFileChanged(f.t()?),
        "BootFileRead" => Reason::BootFileRead(f.t()?),
        "BootFileLarge" => Reason::BootFileLarge(f.t()?),
        "ReleaseBootFile" => Reason::ReleaseBootFile(release_fault(&f.s()?)?),
        other => BARE
            .iter()
            .find(|(n, _)| *n == other)
            .map(|(_, r)| r.clone())
            // not wording: a name or an error of the pipe's lines
            .ok_or_else(|| format!("{other}: not a reason"))?,
    })
}

impl Message {
    /// The message as one line, with its newline.
    pub fn encode(&self) -> String {
        let fields: Vec<String> = match self {
            Message::Progress { stage, done, total } => vec![
                "progress".into(),
                match stage {
                    WriteStage::Clearing => "clearing",
                    WriteStage::Writing => "writing",
                    WriteStage::ReadingBack => "reading-back",
                }
                .into(),
                done.to_string(),
                total.to_string(),
            ],
            Message::Done(Ok(())) => vec!["ok".into()],
            Message::Release(r, sum) => std::iter::once(String::from("release"))
                .chain(r.clone())
                .chain(r.as_ref().and(sum.clone()))
                .collect(),
            Message::Signed(s) => vec!["signed".into(), if *s { "yes" } else { "no" }.into()],
            Message::Done(Err(r)) => {
                let (name, rest) = reason_fields(r);
                let mut f = vec!["failed".to_string(), name.to_string()];
                f.extend(rest);
                f
            }
        };
        let mut line = fields
            .iter()
            .map(|f| escape(f))
            .collect::<Vec<_>>()
            .join("\t");
        line.push('\n');
        line
    }

    /// Reads one line (without its newline), or says why it is not a
    /// message.
    pub fn decode(line: &str) -> Result<Message, String> {
        let fields = line
            .split('\t')
            .map(unescape)
            .collect::<Result<Vec<_>, _>>()?;
        let mut f = Fields(fields.iter());
        let m = match f.s()?.as_str() {
            "progress" => {
                let stage = match f.s()?.as_str() {
                    "clearing" => WriteStage::Clearing,
                    "writing" => WriteStage::Writing,
                    "reading-back" => WriteStage::ReadingBack,
                    // not wording: a name or an error of the pipe's lines
                    other => return Err(format!("{other}: not a stage")),
                };
                Message::Progress {
                    stage,
                    done: f.n()?,
                    total: f.n()?,
                }
            }
            "ok" => Message::Done(Ok(())),
            "release" if fields.len() == 1 => Message::Release(None, None),
            "release" => {
                let release = f.s()?;
                Message::Release(
                    Some(release),
                    (fields.len() > 2).then(|| f.s()).transpose()?,
                )
            }
            "signed" => Message::Signed(match f.s()?.as_str() {
                "yes" => true,
                "no" => false,
                // not wording: a name or an error of the pipe's lines
                other => return Err(format!("{other}: not yes or no")),
            }),
            "failed" => {
                let name = f.s()?;
                Message::Done(Err(reason(&name, &mut f)?))
            }
            // not wording: a name or an error of the pipe's lines
            other => return Err(format!("{other}: not a message")),
        };
        f.end()?;
        Ok(m)
    }
}

/// Reads the next message from `r`: `None` at the end, an error for a
/// line that is too long, not UTF-8 or not a message.
pub fn next<R: BufRead>(r: &mut R) -> Option<Result<Message, String>> {
    let mut line = Vec::new();
    loop {
        let buf = match r.fill_buf() {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Some(Err(e.to_string())),
        };
        if buf.is_empty() {
            // not wording: a name or an error of the pipe's lines
            return (!line.is_empty()).then(|| Err(String::from("a line without its end")));
        }
        let (take, end) = match buf.iter().position(|&b| b == b'\n') {
            Some(i) => (i + 1, true),
            None => (buf.len(), false),
        };
        line.extend_from_slice(&buf[..take]);
        r.consume(take);
        if line.len() > MAX_LINE {
            // not wording: a name or an error of the pipe's lines
            return Some(Err(String::from("a line too long")));
        }
        if end {
            line.pop();
            return Some(
                String::from_utf8(line)
                    // not wording: a name or an error of the pipe's lines
                    .map_err(|_| String::from("not UTF-8"))
                    .and_then(|l| Message::decode(&l)),
            );
        }
    }
}
