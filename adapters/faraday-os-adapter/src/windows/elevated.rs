//! The elevated writer's arguments (`docs/STARTER.md` §2): the Starter
//! starts itself through the elevation prompt with `--write` and the
//! confirmed order, and the elevated copy reads them back before
//! anything else in it starts. Everything here is plain text, so the
//! tests check the round trip and the refusals on any system.
//!
//! ```text
//! --write --pipe \\.\pipe\faraday-starter-… --disk \\.\PhysicalDrive2
//!   --device "Disk 2" --serial S --size N --mode whole|keep-data
//!   (--found PATH --img-sha256 HEX | --image PATH --image-size N) --sha256 HEX
//!   [--boot-file-sha256 HEX] [--name NAME]
//!   [--clear-first yes]
//! ```
//!
//! `--boot-file-sha256` says a boot file the person signed (§4.5) is to
//! be written, and the SHA-256 it had when it was chosen and checked. No
//! path is passed: the window sends the file's bytes over the pipe once
//! the elevated copy has connected (`boot_block`), and the elevated
//! writer refuses them unless they have that sum, and checks them
//! against the release again before anything is written.
//!
//! Keep data on a stick whose version Windows did not let the window
//! read starts it with `--read-version` first:
//!
//! ```text
//! --read-version --pipe \\.\pipe\faraday-starter-… --disk \\.\PhysicalDrive2
//!   --serial S --size N
//! ```
//!
//! Each key once, in any order; nothing else. A value that is not what
//! the key takes refuses the whole list before any disk or file is
//! opened. The writer then checks the disk again itself (§4.1).

use faraday_port::Text;
use faraday_port::system::{BootFile, Mode, Source, WriteOrder};

use crate::shown::Shown;

use super::disks::{disk_device, disk_number};

/// The first argument of the elevated copy.
pub const WRITE: &str = "--write";
/// The first argument of the elevated copy that reads a stick's version.
pub const READ_VERSION: &str = "--read-version";
/// Every pipe the Starter makes starts so.
pub const PIPE_PREFIX: &str = r"\\.\pipe\faraday-starter-";

/// The longest serial and image path taken.
const MAX_SERIAL: usize = 256;
const MAX_PATH: usize = 1024;

/// A confirmed write, as the elevated copy is given it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elevated {
    /// The pipe progress goes back over.
    pub pipe: String,
    /// The order.
    pub order: WriteOrder,
    /// A developer's image's size, as Confirm showed it.
    pub image_size: Option<u64>,
}

impl Elevated {
    /// The arguments, `--write` first.
    pub fn args(&self) -> Vec<String> {
        let o = &self.order;
        let mut a: Vec<String> = vec![
            WRITE.into(),
            "--pipe".into(),
            self.pipe.clone(),
            "--disk".into(),
            o.disk.to_string(),
            "--device".into(),
            o.device.to_string(),
            "--serial".into(),
            o.serial.to_string(),
            "--size".into(),
            o.size.to_string(),
            "--mode".into(),
            match o.mode {
                Mode::Whole => "whole",
                Mode::KeepData => "keep-data",
            }
            .into(),
        ];
        a.extend(source_args(&o.source, self.image_size));
        if let Some(f) = &o.boot_file {
            a.extend(["--boot-file-sha256".into(), f.sha256.to_string()]);
        }
        if let Some(n) = &o.name {
            a.extend(["--name".into(), n.to_string()]);
        }
        if o.clear_first {
            a.extend(["--clear-first".into(), "yes".into()]);
        }
        a
    }

    /// Reads the arguments after the program's name, `--write` first,
    /// or says what is wrong with them.
    pub fn parse(args: &[String]) -> Result<Elevated, String> {
        // not wording: why an argument list is refused, read by no one
        let (first, rest) = args.split_first().ok_or("no arguments")?;
        if first != WRITE {
            // not wording: why an argument list is refused, read by no one
            return Err(format!("{first}: not {WRITE}"));
        }
        if !rest.len().is_multiple_of(2) {
            // not wording: why an argument list is refused, read by no one
            return Err(String::from("a key without its value"));
        }
        const KEYS: [&str; 14] = [
            "--pipe",
            "--disk",
            "--device",
            "--serial",
            "--size",
            "--mode",
            "--image",
            "--image-size",
            "--sha256",
            "--boot-file-sha256",
            "--name",
            "--clear-first",
            "--found",
            "--img-sha256",
        ];
        let mut got: [Option<&str>; 14] = [None; 14];
        for pair in rest.chunks(2) {
            let i = KEYS
                .iter()
                .position(|k| *k == pair[0])
                // not wording: why an argument list is refused, read by no one
                .ok_or_else(|| format!("{}: not a key", pair[0]))?;
            if got[i].replace(pair[1].as_str()).is_some() {
                // not wording: why an argument list is refused, read by no one
                return Err(format!("{} twice", pair[0]));
            }
        }
        // not wording: why an argument list is refused, read by no one
        let need = |i: usize| got[i].ok_or_else(|| format!("{} missing", KEYS[i]));
        let pipe = need(0)?;
        check_pipe(pipe)?;
        let disk = need(1)?;
        let n = disk_number(disk).ok_or_else(|| format!("--disk {disk}: not a disk"))?;
        let device = need(2)?;
        if device != disk_device(n) {
            return Err(format!("--device {device}: not {disk}'s"));
        }
        let serial = need(3)?;
        check_serial(serial)?;
        let size = number(need(4)?).ok_or("--size: not a size")?;
        let mode = match need(5)? {
            "whole" => Mode::Whole,
            "keep-data" => Mode::KeepData,
            m => return Err(format!("--mode {m}: not a mode")),
        };
        let sha256 = need(8)?;
        if !hex_sum(sha256) {
            return Err(String::from("--sha256: not a SHA-256"));
        }
        // The file itself arrives over the pipe; the order names it by
        // its sum alone, and the window words a refusal with its path.
        let boot_file = match got[9] {
            None => None,
            Some(sum) if hex_sum(sum) => Some(BootFile {
                path: Text::default(),
                sha256: sum.text(),
            }),
            Some(_) => return Err(String::from("--boot-file-sha256: not a SHA-256")),
        };
        let name = match got[10] {
            None => None,
            Some(n) if crate::ids::label_of(n).is_some() => Some(n.text()),
            Some(n) => return Err(format!("--name {n}: not a data partition's name")),
        };
        let clear_first = match got[11] {
            None => false,
            Some("yes") if mode == Mode::Whole => true,
            Some(c) => return Err(format!("--clear-first {c}: not asked for here")),
        };
        let (source, image_size) = source_of(sha256, [got[6], got[7], got[12], got[13]])?;
        Ok(Elevated {
            pipe: pipe.to_string(),
            order: WriteOrder {
                source,
                disk: disk.text(),
                device: device.text(),
                serial: serial.text(),
                size,
                mode,
                boot_file,
                name,
                clear_first,
            },
            image_size,
        })
    }
}

/// The arguments that name a release image: a found one by its path and
/// both sums, a developer's by its path, size and sum.
fn source_args(source: &Source, image_size: Option<u64>) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    match source {
        Source::Found {
            path,
            xz_sha256,
            img_sha256,
        } => {
            a.extend(["--found".into(), path.to_string()]);
            a.extend(["--sha256".into(), xz_sha256.to_string()]);
            a.extend(["--img-sha256".into(), img_sha256.to_string()]);
        }
        Source::Image { path, sha256 } => {
            a.extend(["--image".into(), path.to_string()]);
            a.extend(["--image-size".into(), image_size.unwrap_or(0).to_string()]);
            a.extend(["--sha256".into(), sha256.to_string()]);
        }
    }
    a
}

/// The image the arguments `--image`, `--image-size`, `--found` and
/// `--img-sha256` (in that order in `got`) name, with the `--sha256`
/// `sha256` already checked, or what is wrong with them.
fn source_of(sha256: &str, got: [Option<&str>; 4]) -> Result<(Source, Option<u64>), String> {
    match (got[0], got[1]) {
        (None, None) if got[2].is_some() => {
            let (path, img) = (got[2].unwrap_or_default(), got[3].unwrap_or_default());
            if !absolute(path) || path.len() > MAX_PATH || path.chars().any(char::is_control) {
                return Err(String::from("--found: not a full path"));
            }
            if !hex_sum(img) {
                return Err(String::from("--img-sha256: not a SHA-256"));
            }
            Ok((
                Source::Found {
                    path: path.text(),
                    xz_sha256: sha256.text(),
                    img_sha256: img.text(),
                },
                None,
            ))
        }
        _ if got[2].is_some() || got[3].is_some() => {
            Err(String::from("--found stands alone, with --img-sha256"))
        }
        (Some(path), Some(len)) => {
            if !absolute(path) || path.len() > MAX_PATH || path.chars().any(char::is_control) {
                return Err(String::from("--image: not a full path"));
            }
            let len = number(len).ok_or("--image-size: not a size")?;
            Ok((
                Source::Image {
                    path: path.text(),
                    sha256: sha256.text(),
                },
                Some(len),
            ))
        }
        // not wording: why an argument list is refused, read by no one
        _ => Err(String::from("one of --found or --image with --image-size")),
    }
}

/// What the elevated copy answers about a stick it has read, besides its
/// sum: `None` when it has no boot sum of the release to judge by, or the
/// stick's sum is the release's (nothing to add; the window compares the
/// sums itself); otherwise whether the stick is the release's with a boot
/// file the person signed, which `signed_by_person` works out (only asked
/// for a sum that differs).
pub fn judgement(
    sum: Option<&str>,
    want: Option<&str>,
    signed_by_person: impl FnOnce() -> bool,
) -> Option<bool> {
    match (sum, want) {
        (Some(got), Some(want)) if !got.eq_ignore_ascii_case(want) => Some(signed_by_person()),
        _ => None,
    }
}

/// A stick's version to read, as the elevated copy is given it: the
/// disk the window listed, by its serial and size as listed then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadVersion {
    /// The pipe the answer goes back over.
    pub pipe: String,
    /// The disk (`\\.\PhysicalDriveN`).
    pub disk: String,
    /// Its serial as listed: the elevated copy refuses another.
    pub serial: String,
    /// Its size in bytes as listed: the elevated copy refuses another.
    pub size: u64,
    /// The release the stick is compared with: when its boot partition is
    /// not that release's, the elevated copy also says whether it is the
    /// release's with a boot file the person signed (`docs/STARTER.md`
    /// §10.4). With a developer's image, its size.
    pub source: Option<(Source, Option<u64>)>,
}

impl ReadVersion {
    /// The arguments, `--read-version` first.
    pub fn args(&self) -> Vec<String> {
        let mut a = vec![
            READ_VERSION.into(),
            "--pipe".into(),
            self.pipe.clone(),
            "--disk".into(),
            self.disk.clone(),
            "--serial".into(),
            self.serial.clone(),
            "--size".into(),
            self.size.to_string(),
        ];
        if let Some((source, image_size)) = &self.source {
            a.extend(source_args(source, *image_size));
        }
        a
    }

    /// Reads the arguments after the program's name, `--read-version`
    /// first, or says what is wrong with them.
    pub fn parse(args: &[String]) -> Result<ReadVersion, String> {
        // not wording: why an argument list is refused, read by no one
        let (first, rest) = args.split_first().ok_or("no arguments")?;
        if first != READ_VERSION {
            // not wording: why an argument list is refused, read by no one
            return Err(format!("{first}: not {READ_VERSION}"));
        }
        if !rest.len().is_multiple_of(2) {
            // not wording: why an argument list is refused, read by no one
            return Err(String::from("a key without its value"));
        }
        const KEYS: [&str; 9] = [
            "--pipe",
            "--disk",
            "--serial",
            "--size",
            "--image",
            "--image-size",
            "--sha256",
            "--found",
            "--img-sha256",
        ];
        let mut got: [Option<&str>; 9] = [None; 9];
        for pair in rest.chunks(2) {
            let i = KEYS
                .iter()
                .position(|k| *k == pair[0])
                // not wording: why an argument list is refused, read by no one
                .ok_or_else(|| format!("{}: not a key", pair[0]))?;
            if got[i].replace(pair[1].as_str()).is_some() {
                // not wording: why an argument list is refused, read by no one
                return Err(format!("{} twice", pair[0]));
            }
        }
        // not wording: why an argument list is refused, read by no one
        let need = |i: usize| got[i].ok_or_else(|| format!("{} missing", KEYS[i]));
        let pipe = need(0)?;
        check_pipe(pipe)?;
        let disk = need(1)?;
        disk_number(disk).ok_or_else(|| format!("--disk {disk}: not a disk"))?;
        let serial = need(2)?;
        check_serial(serial)?;
        let size = number(need(3)?).ok_or("--size: not a size")?;
        let source = if got[4..].iter().all(Option::is_none) {
            None
        } else {
            let sha256 = got[6].ok_or("--sha256 missing")?;
            if !hex_sum(sha256) {
                return Err(String::from("--sha256: not a SHA-256"));
            }
            Some(source_of(sha256, [got[4], got[5], got[7], got[8]])?)
        };
        Ok(ReadVersion {
            pipe: pipe.to_string(),
            disk: disk.to_string(),
            serial: serial.to_string(),
            size,
            source,
        })
    }
}

/// A pipe the Starter made: [`PIPE_PREFIX`] and its own hex id.
fn check_pipe(pipe: &str) -> Result<(), String> {
    let ok = pipe.strip_prefix(PIPE_PREFIX).is_some_and(|id| {
        !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    });
    if ok {
        Ok(())
    } else {
        Err(format!("--pipe {pipe}: not the starter app's pipe"))
    }
}

/// A serial: no longer than [`MAX_SERIAL`], no control characters.
fn check_serial(serial: &str) -> Result<(), String> {
    if serial.chars().count() > MAX_SERIAL || serial.chars().any(char::is_control) {
        Err(String::from("--serial: not a serial"))
    } else {
        Ok(())
    }
}

/// A SHA-256 as `sha256sum` prints it: 64 lower-case hex digits.
fn hex_sum(s: &str) -> bool {
    !s.bytes().any(|b| b.is_ascii_uppercase())
        && faraday_crypto::hex::decode_exact::<32>(s).is_some()
}

/// A size: digits, more than 0.
fn number(s: &str) -> Option<u64> {
    let ok = !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| s.parse().ok()).flatten().filter(|&n| n > 0)
}

/// A Windows full path: `C:\…` or `\\server\…`.
fn absolute(p: &str) -> bool {
    let b = p.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\')
        || p.starts_with(r"\\")
}

/// One argument as Windows' command line carries it, so the program
/// reads it back whole: quoted when it is empty or holds a space, a tab
/// or a quote; a quote escaped by a backslash, and backslashes before a
/// quote doubled.
pub fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut slashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                out.push('"');
                slashes = 0;
                continue;
            }
            _ => {}
        }
        if c != '\\' {
            out.extend(std::iter::repeat_n('\\', slashes));
            slashes = 0;
            out.push(c);
        }
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

/// The arguments as one command line (`ShellExecuteExW`'s parameters).
pub fn command_line(args: &[String]) -> String {
    args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")
}

/// How a program reads its arguments back from a command line after its
/// own name (the rules Rust's `std::env::args` follows on Windows).
#[cfg(test)]
pub fn split(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut started = false;
    let mut quoted = false;
    let mut slashes = 0usize;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                slashes += 1;
                started = true;
            }
            '"' => {
                cur.extend(std::iter::repeat_n('\\', slashes / 2));
                if !slashes.is_multiple_of(2) {
                    cur.push('"');
                } else if quoted && chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    quoted = !quoted;
                }
                slashes = 0;
                started = true;
            }
            ' ' | '\t' if !quoted => {
                cur.extend(std::iter::repeat_n('\\', slashes));
                slashes = 0;
                if started {
                    args.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            _ => {
                cur.extend(std::iter::repeat_n('\\', slashes));
                slashes = 0;
                cur.push(c);
                started = true;
            }
        }
    }
    cur.extend(std::iter::repeat_n('\\', slashes));
    if started {
        args.push(cur);
    }
    args
}
