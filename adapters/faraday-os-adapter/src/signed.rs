//! A boot file the person signed with their own Secure Boot db key, in
//! place of the release's `EFI/BOOT/BOOTX64.EFI` (`docs/STARTER.md` §4.5,
//! `docs/DECISIONS.md` F133).
//!
//! Only its signature is taken from it. Its Authenticode image hash,
//! which leaves the signature out, must be the image hash of the
//! release's `BOOTX64.EFI` as the found image, checked against the
//! built-in image list, holds it, and its certificate table must be one
//! signature alone at its end. The file written is then built from the release's own bytes,
//! padded as signing pads them, with that file's checksum, certificate
//! table entry and certificate table (`faraday_sb::pe::transplant`), so
//! every byte the signature does not cover is the release's by
//! construction; the signature must hold over what is built, by a
//! certificate it carries, whose name and fingerprint are shown for the
//! person to compare with their own db key's. Anything else is refused
//! by name. Which key signed it is not judged here: a computer's db
//! decides that when it starts the stick.
//!
//! The window checks it when it is chosen ([`choose`]) and reads it again
//! ([`read_chosen`]) before the writer starts; the writer, the elevated
//! copy on Windows, is sent its bytes over its pipe and never opens a
//! path for it (`windows::boot_block`): it refuses them unless they have
//! the SHA-256 that was chosen, and builds and checks them again
//! ([`prepare`]) before anything is written. The window opens the file
//! itself and never what a reparse point leads to, refuses anything but
//! a file, and says no system's words. The boot partition written is the release's with that one file written
//! over where it is (`faraday_fat::Volume::rewrite_in`): its clusters,
//! the clusters it grows by, its folder entry and the FATs differ,
//! nothing else.

use std::fs::{File, OpenOptions};
use std::io::{Cursor, Read};
use std::path::Path;

use faraday_payload::ImageKind;
use faraday_port::Text;
use faraday_port::system::{BootFile, BootSigner, Reason, ReleaseFault};
use faraday_sb::pe::{self, Signer, Transplant};

use crate::ids::Patch;
use crate::shown::Shown;
use crate::writer::{self, Job, Source};

/// Where the boot file is in a stick's boot partition.
pub const BOOT_PATH: [&str; 3] = ["EFI", "BOOT", "BOOTX64.EFI"];

/// The largest boot file taken: a whole boot partition (F80).
pub const MAX_BOOT_FILE: u64 = faraday_boot::MAX_PARTITION;

/// The most characters of a certificate's name shown.
const MAX_NAME: usize = 64;

/// Opens a file to read: on Windows the file itself, never what a
/// reparse point leads to.
#[cfg(windows)]
fn open(path: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(not(windows))]
fn open(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().read(true).open(path)
}

/// Whether what was opened is a reparse point (Windows).
#[cfg(windows)]
fn reparse(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn reparse(_: &std::fs::Metadata) -> bool {
    false
}

/// Costs a read of the file at `path`: its bytes, refused past
/// [`MAX_BOOT_FILE`], and when it is not a plain file. A failure says
/// which file, and none of the system's words.
pub fn read(path: &Path) -> Result<Vec<u8>, Reason> {
    let shown = path.display().text();
    let unread = || Reason::BootFileRead(shown.clone());
    let f = open(path).map_err(|_| unread())?;
    let meta = f.metadata().map_err(|_| unread())?;
    if !meta.is_file() || reparse(&meta) {
        return Err(unread());
    }
    let mut bytes = Vec::new();
    f.take(MAX_BOOT_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| unread())?;
    if bytes.len() as u64 > MAX_BOOT_FILE {
        return Err(Reason::BootFileLarge(shown));
    }
    Ok(bytes)
}

/// Costs a SHA-256 of `bytes`, hex.
pub fn sha256(bytes: &[u8]) -> Text {
    faraday_payload::hash_image(Cursor::new(bytes), ImageKind::Plain)
        .map(|s| s.sha256.text())
        .unwrap_or_default()
}

/// A certificate's common name as it may be shown: no control or
/// direction characters, at most [`MAX_NAME`] characters. The name is
/// whatever the certificate's maker chose; the fingerprint is what is
/// compared.
pub fn shown_name(cn: &str) -> Text {
    let bidi = |c: char| matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    cn.chars()
        .filter(|&c| !c.is_control() && !bidi(c))
        .take(MAX_NAME)
        .collect()
}

/// Costs a read of the release's boot file from its boot partition.
fn release_file(partition: &[u8]) -> Result<Vec<u8>, Reason> {
    let mut v = faraday_fat::Volume::open(partition.to_vec())
        .map_err(|e| Reason::ReleaseBootFile(ReleaseFault::Fat(crate::fat::fault(e))))?;
    v.read_in(&BOOT_PATH, MAX_BOOT_FILE as u32)
        .map_err(|e| Reason::ReleaseBootFile(ReleaseFault::Fat(crate::fat::fault(e))))
}

/// Costs two Authenticode image hashes and an RSA verification per
/// certificate the signature carries: the boot file to write, built from
/// `release` with `signed`'s signature, and who signed it, when `signed`
/// is the release's program with one signature that holds.
pub fn build(release: &[u8], signed: &[u8]) -> Result<(Vec<u8>, BootSigner), Reason> {
    let built = pe::transplant(release, signed).map_err(|t| match t {
        Transplant::Release => Reason::ReleaseBootFile(ReleaseFault::Image),
        Transplant::Other => Reason::BootFileOther,
        Transplant::Unsigned => Reason::BootFileUnsigned,
        Transplant::Layout => Reason::BootFileLayout,
    })?;
    match pe::signer(&built) {
        Ok(Signer::By(cert)) => {
            let signer = BootSigner {
                subject: shown_name(&faraday_sb::common_name(&cert).unwrap_or_default()),
                fingerprint: sha256(&cert),
            };
            Ok((built, signer))
        }
        Ok(Signer::Unsigned) => Err(Reason::BootFileUnsigned),
        Ok(Signer::Broken) => Err(Reason::BootFileBroken),
        Ok(Signer::NotRead) => Err(Reason::BootFileNotRead),
        Err(_) => Err(Reason::BootFileOther),
    }
}

/// Costs a listing of `folder`: its `.efi` files (any case), as full
/// paths, the newest first, for What to write's "One I signed". Folders
/// in it are not entered.
pub fn list(folder: &Path) -> Vec<Text> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(std::time::SystemTime, String)> = entries
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".efi")
        })
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
            let when = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            Some((when, e.path().display().to_string()))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, p)| Text::of(&p)).collect()
}

/// Costs a decompression of the whole image `job` holds, its SHA-256, a
/// read of the file at `path` and [`build`]: the boot file the person
/// chose, as the order names it, and who signed it, for Confirm. The
/// window's check; the writer makes it again ([`prepare`]).
pub fn choose(path: &Path, job: &Job) -> Result<(BootFile, BootSigner), Reason> {
    let signed = read(path)?;
    let (_, partition) = writer::boot_partition(&job.source())?;
    let (_, signer) = build(&release_file(&partition)?, &signed)?;
    let file = BootFile {
        path: path.display().text(),
        sha256: sha256(&signed),
    };
    Ok((file, signer))
}

/// Costs a read of the file the order names, as [`choose`] read it, and
/// its SHA-256: the bytes the window sends the writer, refused with the
/// file's name when they are not what was chosen.
pub fn read_chosen(file: &BootFile) -> Result<Vec<u8>, Reason> {
    let signed = read(Path::new(file.path.as_str()))?;
    if sha256(&signed) != file.sha256 {
        return Err(Reason::BootFileChanged(file.path.clone()));
    }
    Ok(signed)
}

/// Costs a decompression of the whole image `job` holds, a read of its
/// boot file and of `stick`'s, and [`build`]: whether `stick`, a boot
/// partition read from a stick, is the release's own with only its boot
/// file replaced by one signed for this release, as a keep data write
/// of a signed boot file leaves it (`prepare`). `false` for anything else,
/// or when the release's partition cannot be read.
pub fn is_release_signed(job: &Job, stick: &[u8]) -> bool {
    let Ok((_, partition)) = writer::boot_partition(&job.source()) else {
        return false;
    };
    let Ok(program) = release_file(&partition) else {
        return false;
    };
    let Ok(mut on_stick) = faraday_fat::Volume::open(stick.to_vec()) else {
        return false;
    };
    let Ok(signed) = on_stick.read_in(&BOOT_PATH, MAX_BOOT_FILE as u32) else {
        return false;
    };
    let Ok((built, _)) = build(&program, &signed) else {
        return false;
    };
    let Ok(mut release) = faraday_fat::Volume::open(partition) else {
        return false;
    };
    release.rewrite_in(&BOOT_PATH, &built).is_ok() && release.into_disk() == stick
}

/// Costs a SHA-256 of `signed`, a decompression of the whole source,
/// its SHA-256 and [`build`]: the writer's own check of the boot file's
/// bytes the order names (`file.sha256`), made before the disk is touched, and the boot partition
/// it writes in place of the release's, with the release's own to put
/// back (`crate::ids`, `docs/STICK-IDENTITY.md` §4.3). Refused when the file is not
/// the bytes chosen, then as [`build`] refuses it.
pub fn prepare(file: &BootFile, signed: &[u8], source: &Source<'_>) -> Result<Patch, Reason> {
    if sha256(signed) != file.sha256 {
        return Err(Reason::BootFileChanged(file.path.clone()));
    }
    let (at, partition) = writer::boot_partition(source)?;
    let (built, _) = build(&release_file(&partition)?, signed)?;
    let was = partition.clone();
    let mut v = faraday_fat::Volume::open(partition)
        .map_err(|e| Reason::ReleaseBootFile(ReleaseFault::Fat(crate::fat::fault(e))))?;
    v.rewrite_in(&BOOT_PATH, &built)
        .map_err(|e| Reason::ReleaseBootFile(ReleaseFault::Fat(crate::fat::fault(e))))?;
    Ok(Patch {
        at,
        bytes: v.into_disk(),
        was,
    })
}
