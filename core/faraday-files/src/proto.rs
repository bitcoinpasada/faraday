//! The pipe between the app's shell and the disk process (`docs/SECURITY-MODEL.md`
//! "When root is used"): one request, one response, each a frame.
//!
//! A frame is a 4-byte little-endian length, a 4-byte sequence number
//! the answer repeats, and that many bytes. A shell that gave up waiting
//! for an answer knows the late one when it comes. A picture's codes
//! ([`Request::ReadQr`]) are answered once read, after the requests asked
//! meanwhile: the shell has one picture asked at a time and knows its
//! answer by its number. The bytes are a tag
//! and the fields in order: a string is a 2-byte length
//! and UTF-8, bytes are a 4-byte length and the bytes, a flag is one byte,
//! 0 or 1, a list is a 2-byte count and its items. Every length is checked against what is left of
//! the frame, and a frame against [`MAX_FRAME`], before anything is
//! allocated: each side treats the other as hostile.
//!
//! A file on its way through may be a seed written in the clear, and the
//! disk process lives on across the app's locks, so no copy is left
//! behind: a frame is built in a buffer sized for it (no move as it
//! grows), [`send`] wipes the frame it wrote, and each side wipes what it
//! received and what it answered once done with it ([`Request::wipe`],
//! [`Response::wipe`]).

use std::io::{Read, Write};

use faraday_text::Text;
use zeroize::Zeroizing;

/// The largest frame either side sends or takes: the largest file plus
/// room for its name, or for a picture's codes beside its bytes. A picture
/// whose codes would not fit beside its bytes is answered
/// [`Response::Failed`] (`fit_picture_answer`), not sent.
pub const MAX_FRAME: u32 = super::MAX_READ as u32 + 1024 * 1024;

/// The most bytes one piece of a vault's file carries (F206 point 7): a
/// frame's limit is unchanged, so a file longer than a frame travels in
/// pieces of this length.
pub const PIECE: usize = 16 * 1024 * 1024;

/// The disk process's answer to a request on a stick it does not hand
/// out to this process, one that is no longer clean: a token, not
/// wording, which the app shows in its own words.
pub const NOT_OPEN: &str = "stick-not-open";

/// What the shell asks.
///
/// It holds a file's bytes, which may be a seed in the clear: it has no
/// `Clone`, its `Debug` names the variant and prints no field, and two
/// requests are equal when every field is, the file bytes compared without
/// a branch on a byte.
pub enum Request {
    /// The partitions handed out, with their files.
    List,
    /// One file's bytes.
    Read {
        /// The stick, as [`Stick::id`] named it.
        stick: Text,
        /// The file.
        name: Text,
    },
    /// A piece of a file's bytes, for a vault too long for one frame:
    /// the `len` bytes (at most [`PIECE`]) from `from`. Answered
    /// [`Response::Part`].
    ReadPart {
        /// The stick.
        stick: Text,
        /// The file.
        name: Text,
        /// Where the piece starts.
        from: u64,
        /// How many bytes at most.
        len: u32,
    },
    /// A piece of a file to be written, held by the disk process until the
    /// [`Request::Write`] of the same stick and name comes; that write's
    /// bytes are the last piece. `at` is the length held so far and `total`
    /// the length of the whole file: another `at`, a `total` that differs
    /// from the first piece's or is over the longest vault file drops what
    /// is held and is refused. Answered [`Response::Held`].
    Piece {
        /// The stick.
        stick: Text,
        /// The name the write will be asked under.
        name: Text,
        /// The bytes held before this piece.
        at: u64,
        /// The length of the whole file, stated by every piece.
        total: u64,
        /// The piece (at most [`PIECE`]).
        bytes: Vec<u8>,
    },
    /// A file written as `faraday_files::write_any` writes it.
    Write {
        /// The stick.
        stick: Text,
        /// The name asked for.
        name: Text,
        /// The SHA-256 of every copy of this vault the session has seen,
        /// when it is one: the file on the stick with one of them is
        /// the vault written back over (`docs/VAULT.md` §6).
        copies: Vec<[u8; 32]>,
        /// Over a file of that name, the person having chosen Replace.
        replace: bool,
        /// The person renamed this file For the stick: a vault going over
        /// its same vault takes this name (`faraday_files::write_file`).
        renamed: bool,
        /// A vault no copy of which is on the stick, a file having its
        /// name: what to do (`faraday_files::OnTaken`).
        on_taken: crate::OnTaken,
        /// The length of the whole file: the pieces held for it and these
        /// bytes must make exactly this, else they are dropped and the
        /// write refused. These bytes alone when it is theirs.
        total: u64,
        /// The contents.
        bytes: Vec<u8>,
    },
    /// The QR codes in a picture.
    ReadQr {
        /// The stick.
        stick: Text,
        /// The picture.
        name: Text,
    },
    /// A file deleted with zeros over it first (`faraday_files::wipe`).
    Wipe {
        /// The stick.
        stick: Text,
        /// The file.
        name: Text,
    },
    /// The free space and the whole data space, in bytes.
    Space {
        /// The stick.
        stick: Text,
    },
    /// One step of zeros over the free space, from cluster `from`.
    ZeroFree {
        /// The stick.
        stick: Text,
        /// The cluster the step starts at.
        from: u32,
    },
    /// The volume made empty, its layout and label kept.
    MakeEmpty {
        /// The stick.
        stick: Text,
    },
    /// A file renamed in place (`faraday_files::rename`).
    Rename {
        /// The stick.
        stick: Text,
        /// The file.
        from: Text,
        /// Its new name.
        to: Text,
        /// For each vault the session has seen, the SHA-256 of its copies:
        /// two vault files are the same vault where one list has both.
        vaults: Vec<Vec<[u8; 32]>>,
    },
    /// The volume named `label`, or its name taken away where `label` is
    /// empty (`docs/STICK-IDENTITY.md` §6); answered `Renamed`.
    Name {
        /// The stick.
        stick: Text,
        /// The name as typed; the disk process writes it as FAT holds it.
        label: Text,
    },
    /// The first request of an app's conversation with the disk process,
    /// carrying a number the app drew at random. The disk process forgets
    /// what an earlier conversation left (pieces held for a write) and
    /// answers [`Response::Opened`] with the same number; the app drops
    /// every frame that comes before that answer.
    Open {
        /// The conversation's number.
        token: u64,
    },
}

impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Request::List => "List",                  // not shown: Debug text
            Request::Read { .. } => "Read",           // not shown: Debug text
            Request::ReadPart { .. } => "ReadPart",   // not shown: Debug text
            Request::Piece { .. } => "Piece",         // not shown: Debug text
            Request::Write { .. } => "Write",         // not shown: Debug text
            Request::ReadQr { .. } => "ReadQr",       // not shown: Debug text
            Request::Wipe { .. } => "Wipe",           // not shown: Debug text
            Request::Space { .. } => "Space",         // not shown: Debug text
            Request::ZeroFree { .. } => "ZeroFree",   // not shown: Debug text
            Request::MakeEmpty { .. } => "MakeEmpty", // not shown: Debug text
            Request::Rename { .. } => "Rename",       // not shown: Debug text
            Request::Name { .. } => "Name",           // not shown: Debug text
            Request::Open { .. } => "Open",           // not shown: Debug text
        })
    }
}

impl PartialEq for Request {
    /// Field by field, the file bytes in constant time.
    fn eq(&self, other: &Self) -> bool {
        use Request::*;
        match (self, other) {
            (List, List) => true,
            (Open { token: a }, Open { token: b }) => a == b,
            (
                Read {
                    stick: s1,
                    name: n1,
                },
                Read {
                    stick: s2,
                    name: n2,
                },
            )
            | (
                ReadQr {
                    stick: s1,
                    name: n1,
                },
                ReadQr {
                    stick: s2,
                    name: n2,
                },
            )
            | (
                Wipe {
                    stick: s1,
                    name: n1,
                },
                Wipe {
                    stick: s2,
                    name: n2,
                },
            ) => s1 == s2 && n1 == n2,
            (
                ReadPart {
                    stick: s1,
                    name: n1,
                    from: f1,
                    len: l1,
                },
                ReadPart {
                    stick: s2,
                    name: n2,
                    from: f2,
                    len: l2,
                },
            ) => s1 == s2 && n1 == n2 && f1 == f2 && l1 == l2,
            (Piece { .. }, Piece { .. }) | (Write { .. }, Write { .. }) => {
                self.same_file_bytes(other)
            }
            (Space { stick: s1 }, Space { stick: s2 })
            | (MakeEmpty { stick: s1 }, MakeEmpty { stick: s2 }) => s1 == s2,
            (
                ZeroFree {
                    stick: s1,
                    from: f1,
                },
                ZeroFree {
                    stick: s2,
                    from: f2,
                },
            ) => s1 == s2 && f1 == f2,
            (
                Rename {
                    stick: s1,
                    from: f1,
                    to: t1,
                    vaults: v1,
                },
                Rename {
                    stick: s2,
                    from: f2,
                    to: t2,
                    vaults: v2,
                },
            ) => s1 == s2 && f1 == f2 && t1 == t2 && v1 == v2,
            (
                Name {
                    stick: s1,
                    label: l1,
                },
                Name {
                    stick: s2,
                    label: l2,
                },
            ) => s1 == s2 && l1 == l2,
            _ => false,
        }
    }
}

impl Request {
    /// Two pieces or two writes, the bytes compared in constant time.
    fn same_file_bytes(&self, other: &Request) -> bool {
        use Request::*;
        match (self, other) {
            (
                Piece {
                    stick: s1,
                    name: n1,
                    at: a1,
                    total: t1,
                    bytes: b1,
                },
                Piece {
                    stick: s2,
                    name: n2,
                    at: a2,
                    total: t2,
                    bytes: b2,
                },
            ) => s1 == s2 && n1 == n2 && a1 == a2 && t1 == t2 && same_bytes(b1, b2),
            (
                Write {
                    stick: s1,
                    name: n1,
                    copies: c1,
                    replace: r1,
                    renamed: m1,
                    on_taken: o1,
                    total: t1,
                    bytes: b1,
                },
                Write {
                    stick: s2,
                    name: n2,
                    copies: c2,
                    replace: r2,
                    renamed: m2,
                    on_taken: o2,
                    total: t2,
                    bytes: b2,
                },
            ) => {
                s1 == s2
                    && n1 == n2
                    && c1 == c2
                    && r1 == r2
                    && m1 == m2
                    && o1 == o2
                    && t1 == t2
                    && same_bytes(b1, b2)
            }
            _ => false,
        }
    }
}

/// File bytes compared without a branch on a byte; the length is not hidden.
fn same_bytes(a: &[u8], b: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    a.len() == b.len() && bool::from(a.ct_eq(b))
}

impl Eq for Request {}

/// One stick partition, as the disk process lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stick {
    /// The partition and the disk it is on, as this boot numbered them:
    /// a stick pulled and put back is another id.
    pub id: Text,
    /// Its volume label, or its node's name.
    pub label: Text,
    /// On the disk the machine booted from.
    pub boot: bool,
    /// Its FAT volume serial number, when its boot sector states one.
    pub serial: Option<u32>,
    /// Its top-level files and their sizes.
    pub files: Vec<(Text, u64)>,
    /// The files among them that are vaults by their contents and are
    /// not named `.kdbx` (`docs/VAULT.md` §1.1), read once
    /// when the listing was made.
    pub vaults: Vec<Text>,
    /// Why it cannot be used for a backup, when it cannot: found by the disk
    /// process, which alone opens the partition.
    pub problem: Option<Problem>,
    /// What the device reports of itself, read from the system and never
    /// from the stick (`docs/STICK-SETUP.md` §5).
    pub make: Make,
}

/// A stick's maker, model and size, as its device reports them; each is
/// `None` where the system does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Make {
    /// A USB stick's vendor, or none for a card.
    pub maker: Option<Text>,
    /// A USB stick's model, or a card's name.
    pub model: Option<Text>,
    /// The disk's size in bytes.
    pub size: Option<u64>,
}

/// Why a stick or card cannot be used (`docs/BACKUP-FLOW.md` §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// No FAT filesystem Faraday reads: exFAT, NTFS, ext4, or none.
    NotFat,
    /// The device is read-only: a card's lock switch, a stick's.
    ReadOnly,
    /// Not handed out yet: this process cannot open it. It waits; nothing
    /// is wrong with it that is known.
    NotYet,
}

impl Problem {
    fn code(p: Option<Problem>) -> u8 {
        match p {
            None => 0,
            Some(Problem::NotFat) => 1,
            Some(Problem::ReadOnly) => 2,
            Some(Problem::NotYet) => 3,
        }
    }

    fn of(code: u8) -> Result<Option<Problem>, Malformed> {
        match code {
            0 => Ok(None),
            1 => Ok(Some(Problem::NotFat)),
            2 => Ok(Some(Problem::ReadOnly)),
            3 => Ok(Some(Problem::NotYet)),
            _ => Err(Malformed),
        }
    }
}

/// The kind of a failure the disk process reports (02 §8, P24): the storage adapter maps each to
/// the port's `Failure` of the same name, one to one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The stick, the file or the device went, or nothing more is known.
    Gone,
    /// The file or picture is too large for the request.
    TooLarge,
    /// The stick has no room.
    NoRoom,
    /// The stick is read-only.
    ReadOnly,
    /// The stick has no FAT filesystem Faraday reads.
    NotFat,
}

impl Kind {
    fn code(self) -> u8 {
        match self {
            Kind::Gone => 0,
            Kind::TooLarge => 1,
            Kind::NoRoom => 2,
            Kind::ReadOnly => 3,
            Kind::NotFat => 4,
        }
    }

    fn of(code: u8) -> Result<Kind, Malformed> {
        match code {
            0 => Ok(Kind::Gone),
            1 => Ok(Kind::TooLarge),
            2 => Ok(Kind::NoRoom),
            3 => Ok(Kind::ReadOnly),
            4 => Ok(Kind::NotFat),
            _ => Err(Malformed),
        }
    }
}

/// What the disk process answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Response {
    /// The partitions.
    Sticks(Vec<Stick>),
    /// A file's bytes.
    Bytes(Vec<u8>),
    /// A piece of a file read in pieces, and the file's whole length.
    Part {
        /// The file's length.
        total: u64,
        /// The piece asked for (fewer where the file ends first).
        bytes: Vec<u8>,
    },
    /// A piece of a file to write is held: the length held now.
    Held(u64),
    /// The name a file was written under.
    Written(Text),
    /// A picture: its bytes as they are, and its codes' payloads.
    Qr {
        /// The picture's bytes, unchanged.
        bytes: Vec<u8>,
        /// Each code's payload.
        codes: Vec<Vec<u8>>,
    },
    /// The file is gone, zeros over it first.
    Wiped,
    /// Only the file's name is gone: its bytes are left, since another
    /// file or folder uses its clusters or they could not be told apart.
    WipedName,
    /// The free space and the whole data space, in bytes.
    Space {
        /// Bytes no file holds.
        free: u64,
        /// Bytes in all.
        size: u64,
    },
    /// How far zeroing has gone.
    Zeroing {
        /// The cluster the next step starts at.
        next: u32,
        /// The volume's clusters.
        total: u32,
        /// Every free cluster is zeros.
        done: bool,
    },
    /// A vault's write refused, nothing written: a file has its name,
    /// ignoring case, and nothing proves it is a copy of the vault.
    WriteNameTaken {
        /// That file's name on the stick.
        on_stick: Text,
        /// Its SHA-256, when it could be read.
        sha: Option<[u8; 32]>,
    },
    /// The file has its new name.
    Renamed,
    /// A rename refused, nothing written: another file has the name,
    /// ignoring case, and is the same vault when `same_vault`.
    NameTaken {
        /// That file is the same vault, by identity.
        same_vault: bool,
    },
    /// The conversation is open: the number the request carried.
    Opened(u64),
    /// Why the request failed: the kind, and the words that say it.
    Failed {
        /// The failure's kind, which the storage adapter maps to the port's.
        kind: Kind,
        /// The words, for the disk process's own log.
        why: Text,
    },
}

/// A malformed frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed;

struct Out(Vec<u8>);

/// The sum of lengths for a buffer's room; it saturates, as it is only a
/// hint of how much will be written.
fn cap(parts: &[usize]) -> usize {
    parts.iter().fold(0, |a, p| a.saturating_add(*p))
}

impl Out {
    fn tag(t: u8) -> Out {
        Out::sized(t, 0)
    }
    /// A frame with room for `more` bytes after its tag, so that it never
    /// moves, and leaves a copy, as it fills.
    fn sized(t: u8, more: usize) -> Out {
        let mut v = Vec::with_capacity(more.saturating_add(1));
        v.push(t);
        Out(v)
    }
    fn str(&mut self, s: &str) {
        // A string longer than a 2-byte length is cut at a character.
        let mut end = s.len().min(u16::MAX as usize);
        while !s.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        self.0.extend_from_slice(&(end as u16).to_le_bytes());
        self.0.extend_from_slice(&s.as_bytes()[..end]);
    }
    fn bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(&(b.len() as u32).to_le_bytes());
        self.0.extend_from_slice(b);
    }
    fn count(&mut self, n: usize) {
        self.0
            .extend_from_slice(&(n.min(u16::MAX as usize) as u16).to_le_bytes());
    }
    /// A list of SHA-256 digests: a 2-byte count, then 32 bytes each.
    fn digests(&mut self, d: &[[u8; 32]]) {
        self.count(d.len());
        for h in d.iter().take(u16::MAX as usize) {
            self.0.extend_from_slice(h);
        }
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], Malformed> {
        if self.0.len() < n {
            return Err(Malformed);
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<usize, Malformed> {
        let b = self.take(2)?;
        Ok(usize::from(u16::from_le_bytes([b[0], b[1]])))
    }
    fn u32(&mut self) -> Result<usize, Malformed> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
    fn u64(&mut self) -> Result<u64, Malformed> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_le_bytes(a))
    }
    fn str(&mut self) -> Result<Text, Malformed> {
        let n = self.u16()?;
        std::str::from_utf8(self.take(n)?)
            .map(Text::of)
            .map_err(|_| Malformed)
    }
    fn bytes(&mut self) -> Result<Vec<u8>, Malformed> {
        let n = self.u32()?;
        Ok(self.take(n)?.to_vec())
    }
    fn digest(&mut self) -> Result<[u8; 32], Malformed> {
        let mut h = [0u8; 32];
        h.copy_from_slice(self.take(32)?);
        Ok(h)
    }
    fn digests(&mut self) -> Result<Vec<[u8; 32]>, Malformed> {
        let n = self.u16()?;
        let mut out = Vec::new();
        for _ in 0..n {
            let mut h = [0u8; 32];
            h.copy_from_slice(self.take(32)?);
            out.push(h);
        }
        Ok(out)
    }
    fn end(&self) -> Result<(), Malformed> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Malformed)
        }
    }
}

impl Request {
    /// Wipes the file it carries, if any.
    pub fn wipe(&mut self) {
        if let Request::Write { bytes, .. } | Request::Piece { bytes, .. } = self {
            zeroize::Zeroize::zeroize(bytes);
        }
    }

    /// The frame's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let o = match self {
            Request::List => Out::tag(1),
            Request::Open { token } => {
                let mut o = Out::tag(13);
                o.0.extend_from_slice(&token.to_le_bytes());
                o
            }
            Request::Read { stick, name } => {
                let mut o = Out::tag(2);
                o.str(stick);
                o.str(name);
                o
            }
            Request::Write {
                stick,
                name,
                copies,
                replace,
                renamed,
                on_taken,
                total,
                bytes,
            } => {
                let more = cap(&[
                    4,
                    stick.len(),
                    name.len(),
                    2,
                    copies.len().saturating_mul(32),
                    2,
                    33,
                    8,
                    4,
                    bytes.len(),
                ]);
                let mut o = Out::sized(3, more);
                o.str(stick);
                o.str(name);
                o.digests(copies);
                o.0.push(u8::from(*replace));
                o.0.push(u8::from(*renamed));
                match on_taken {
                    crate::OnTaken::Ask => o.0.push(0),
                    crate::OnTaken::Beside => o.0.push(1),
                    crate::OnTaken::Over(sha) => {
                        o.0.push(2);
                        o.0.extend_from_slice(sha);
                    }
                }
                o.0.extend_from_slice(&total.to_le_bytes());
                o.bytes(bytes);
                o
            }
            Request::ReadQr { stick, name } => {
                let mut o = Out::tag(4);
                o.str(stick);
                o.str(name);
                o
            }
            Request::Wipe { stick, name } => {
                let mut o = Out::tag(5);
                o.str(stick);
                o.str(name);
                o
            }
            Request::Space { stick } => {
                let mut o = Out::tag(6);
                o.str(stick);
                o
            }
            Request::ZeroFree { stick, from } => {
                let mut o = Out::tag(7);
                o.str(stick);
                o.0.extend_from_slice(&u64::from(*from).to_le_bytes());
                o
            }
            Request::MakeEmpty { stick } => {
                let mut o = Out::tag(8);
                o.str(stick);
                o
            }
            Request::Rename {
                stick,
                from,
                to,
                vaults,
            } => {
                let mut o = Out::tag(9);
                o.str(stick);
                o.str(from);
                o.str(to);
                o.count(vaults.len());
                for v in vaults.iter().take(u16::MAX as usize) {
                    o.digests(v);
                }
                o
            }
            Request::Name { stick, label } => {
                let mut o = Out::tag(10);
                o.str(stick);
                o.str(label);
                o
            }
            Request::ReadPart {
                stick,
                name,
                from,
                len,
            } => {
                let mut o = Out::tag(11);
                o.str(stick);
                o.str(name);
                o.0.extend_from_slice(&from.to_le_bytes());
                o.0.extend_from_slice(&len.to_le_bytes());
                o
            }
            Request::Piece {
                stick,
                name,
                at,
                total,
                bytes,
            } => {
                let mut o = Out::sized(12, cap(&[4, stick.len(), name.len(), 16, 4, bytes.len()]));
                o.str(stick);
                o.str(name);
                o.0.extend_from_slice(&at.to_le_bytes());
                o.0.extend_from_slice(&total.to_le_bytes());
                o.bytes(bytes);
                o
            }
        };
        o.0
    }

    /// Reads a frame's bytes.
    pub fn decode(b: &[u8]) -> Result<Request, Malformed> {
        let mut i = In(b);
        let mut r = match i.u8()? {
            1 => Request::List,
            13 => Request::Open { token: i.u64()? },
            2 => Request::Read {
                stick: i.str()?,
                name: i.str()?,
            },
            3 => Request::Write {
                stick: i.str()?,
                name: i.str()?,
                copies: i.digests()?,
                replace: match i.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Malformed),
                },
                renamed: match i.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Malformed),
                },
                on_taken: match i.u8()? {
                    0 => crate::OnTaken::Ask,
                    1 => crate::OnTaken::Beside,
                    2 => crate::OnTaken::Over(i.digest()?),
                    _ => return Err(Malformed),
                },
                total: i.u64()?,
                bytes: i.bytes()?,
            },
            4 => Request::ReadQr {
                stick: i.str()?,
                name: i.str()?,
            },
            5 => Request::Wipe {
                stick: i.str()?,
                name: i.str()?,
            },
            6 => Request::Space { stick: i.str()? },
            7 => Request::ZeroFree {
                stick: i.str()?,
                from: u32::try_from(i.u64()?).map_err(|_| Malformed)?,
            },
            8 => Request::MakeEmpty { stick: i.str()? },
            9 => Request::Rename {
                stick: i.str()?,
                from: i.str()?,
                to: i.str()?,
                vaults: {
                    let n = i.u16()?;
                    let mut v = Vec::new();
                    for _ in 0..n {
                        v.push(i.digests()?);
                    }
                    v
                },
            },
            10 => Request::Name {
                stick: i.str()?,
                label: i.str()?,
            },
            11 => Request::ReadPart {
                stick: i.str()?,
                name: i.str()?,
                from: i.u64()?,
                len: u32::try_from(i.u32()?).map_err(|_| Malformed)?,
            },
            12 => Request::Piece {
                stick: i.str()?,
                name: i.str()?,
                at: i.u64()?,
                total: i.u64()?,
                bytes: i.bytes()?,
            },
            _ => return Err(Malformed),
        };
        // A file read in full is wiped when bytes follow it.
        if let Err(e) = i.end() {
            r.wipe();
            return Err(e);
        }
        Ok(r)
    }
}

/// The frame that says a write's name is taken: the file's name and its
/// SHA-256 when it could be read.
fn name_taken_frame(on_stick: &str, sha: &Option<[u8; 32]>) -> Out {
    let mut o = Out::tag(0x8A);
    o.str(on_stick);
    match sha {
        Some(d) => {
            o.0.push(1);
            o.0.extend_from_slice(d);
        }
        None => o.0.push(0),
    }
    o
}

impl Response {
    /// Wipes the file or codes it carries, if any.
    pub fn wipe(&mut self) {
        match self {
            Response::Bytes(b) | Response::Part { bytes: b, .. } => zeroize::Zeroize::zeroize(b),
            Response::Qr { bytes, codes } => {
                zeroize::Zeroize::zeroize(bytes);
                codes.iter_mut().for_each(zeroize::Zeroize::zeroize);
            }
            _ => {}
        }
    }

    /// The frame's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let o = match self {
            Response::Sticks(sticks) => {
                let mut o = Out::tag(0x81);
                o.count(sticks.len());
                for s in sticks.iter().take(u16::MAX as usize) {
                    o.str(&s.id);
                    o.str(&s.label);
                    o.0.push(u8::from(s.boot));
                    match s.serial {
                        Some(n) => {
                            o.0.push(1);
                            o.0.extend_from_slice(&n.to_le_bytes());
                        }
                        None => o.0.push(0),
                    }
                    o.count(s.files.len());
                    for (n, len) in s.files.iter().take(u16::MAX as usize) {
                        o.str(n);
                        o.0.extend_from_slice(&len.to_le_bytes());
                    }
                    o.count(s.vaults.len());
                    for n in s.vaults.iter().take(u16::MAX as usize) {
                        o.str(n);
                    }
                    o.0.push(Problem::code(s.problem));
                    for t in [&s.make.maker, &s.make.model] {
                        match t {
                            Some(t) => {
                                o.0.push(1);
                                o.str(t);
                            }
                            None => o.0.push(0),
                        }
                    }
                    match s.make.size {
                        Some(n) => {
                            o.0.push(1);
                            o.0.extend_from_slice(&n.to_le_bytes());
                        }
                        None => o.0.push(0),
                    }
                }
                o
            }
            Response::Bytes(b) => {
                let mut o = Out::sized(0x82, cap(&[4, b.len()]));
                o.bytes(b);
                o
            }
            Response::Part { total, bytes } => {
                let mut o = Out::sized(0x8B, cap(&[12, bytes.len()]));
                o.0.extend_from_slice(&total.to_le_bytes());
                o.bytes(bytes);
                o
            }
            Response::Held(n) => {
                let mut o = Out::tag(0x8C);
                o.0.extend_from_slice(&n.to_le_bytes());
                o
            }
            Response::Written(n) => {
                let mut o = Out::tag(0x83);
                o.str(n);
                o
            }
            Response::Qr { bytes, codes } => {
                let size = codes.iter().fold(0usize, |a, c| cap(&[a, 4, c.len()]));
                let mut o = Out::sized(0x84, cap(&[4, bytes.len(), 2, size]));
                o.bytes(bytes);
                o.count(codes.len());
                for c in codes.iter().take(u16::MAX as usize) {
                    o.bytes(c);
                }
                o
            }
            Response::Wiped => Out::tag(0x85),
            Response::WipedName => Out::tag(0x8D),
            Response::Space { free, size } => {
                let mut o = Out::tag(0x86);
                o.0.extend_from_slice(&free.to_le_bytes());
                o.0.extend_from_slice(&size.to_le_bytes());
                o
            }
            Response::Zeroing { next, total, done } => {
                let mut o = Out::tag(0x87);
                o.0.extend_from_slice(&u64::from(*next).to_le_bytes());
                o.0.extend_from_slice(&u64::from(*total).to_le_bytes());
                o.0.push(u8::from(*done));
                o
            }
            Response::Renamed => Out::tag(0x88),
            Response::Opened(token) => {
                let mut o = Out::tag(0x8E);
                o.0.extend_from_slice(&token.to_le_bytes());
                o
            }
            Response::WriteNameTaken { on_stick, sha } => name_taken_frame(on_stick, sha),
            Response::NameTaken { same_vault } => {
                let mut o = Out::tag(0x89);
                o.0.push(u8::from(*same_vault));
                o
            }
            Response::Failed { kind, why } => {
                let mut o = Out::tag(0xFF);
                o.0.push(kind.code());
                o.str(why);
                o
            }
        };
        o.0
    }

    /// Reads a frame's bytes.
    pub fn decode(b: &[u8]) -> Result<Response, Malformed> {
        let mut i = In(b);
        let mut r = match i.u8()? {
            0x81 => {
                let n = i.u16()?;
                let mut sticks = Vec::new();
                for _ in 0..n {
                    let id = i.str()?;
                    let label = i.str()?;
                    let boot = i.u8()? != 0;
                    let serial = if i.u8()? != 0 {
                        Some(i.u32()? as u32)
                    } else {
                        None
                    };
                    let k = i.u16()?;
                    let mut files = Vec::new();
                    for _ in 0..k {
                        files.push((i.str()?, i.u64()?));
                    }
                    let k = i.u16()?;
                    let mut vaults = Vec::new();
                    for _ in 0..k {
                        vaults.push(i.str()?);
                    }
                    let problem = Problem::of(i.u8()?)?;
                    let maker = if i.u8()? != 0 { Some(i.str()?) } else { None };
                    let model = if i.u8()? != 0 { Some(i.str()?) } else { None };
                    let size = if i.u8()? != 0 { Some(i.u64()?) } else { None };
                    sticks.push(Stick {
                        id,
                        label,
                        boot,
                        serial,
                        files,
                        vaults,
                        problem,
                        make: Make { maker, model, size },
                    });
                }
                Response::Sticks(sticks)
            }
            0x82 => Response::Bytes(i.bytes()?),
            0x83 => Response::Written(i.str()?),
            0x8B => Response::Part {
                total: i.u64()?,
                bytes: i.bytes()?,
            },
            0x8C => Response::Held(i.u64()?),
            0x84 => {
                // Wiped on every return: a count or code that does not
                // read leaves nothing of the picture behind.
                let mut bytes = Zeroizing::new(i.bytes()?);
                let n = i.u16()?;
                let mut codes: Zeroizing<Vec<Vec<u8>>> = Zeroizing::new(Vec::new());
                for _ in 0..n {
                    codes.push(i.bytes()?);
                }
                Response::Qr {
                    bytes: core::mem::take(&mut *bytes),
                    codes: core::mem::take(&mut *codes),
                }
            }
            0x85 => Response::Wiped,
            0x8D => Response::WipedName,
            0x86 => Response::Space {
                free: i.u64()?,
                size: i.u64()?,
            },
            0x87 => Response::Zeroing {
                next: u32::try_from(i.u64()?).map_err(|_| Malformed)?,
                total: u32::try_from(i.u64()?).map_err(|_| Malformed)?,
                done: i.u8()? != 0,
            },
            0x88 => Response::Renamed,
            0x8E => Response::Opened(i.u64()?),
            0x8A => Response::WriteNameTaken {
                on_stick: i.str()?,
                sha: match i.u8()? {
                    0 => None,
                    1 => Some(i.digest()?),
                    _ => return Err(Malformed),
                },
            },
            0x89 => Response::NameTaken {
                same_vault: match i.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Malformed),
                },
            },
            0xFF => Response::Failed {
                kind: Kind::of(i.u8()?)?,
                why: i.str()?,
            },
            _ => return Err(Malformed),
        };
        // A file or codes read in full are wiped when bytes follow them.
        if let Err(e) = i.end() {
            r.wipe();
            return Err(e);
        }
        Ok(r)
    }
}

/// Sends one frame. It goes in one write, so frames from one writer are
/// never interleaved with another's.
pub fn send(w: &mut dyn Write, seq: u32, payload: &[u8]) -> std::io::Result<()> {
    let len = u32::try_from(payload.len())
        .ok()
        .filter(|n| *n <= MAX_FRAME)
        // not wording: the pipe's own error; faraday-storage says what it shows
        .ok_or_else(|| std::io::Error::other("frame too large"))?;
    let mut frame = Vec::with_capacity(cap(&[payload.len(), 8]));
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(&seq.to_le_bytes());
    frame.extend_from_slice(payload);
    let sent = w.write_all(&frame).and_then(|()| w.flush());
    zeroize::Zeroize::zeroize(&mut frame);
    sent
}

/// Takes one frame and its sequence number, the frame wiped when it is
/// dropped; `None` when the other end has closed.
pub fn receive(r: &mut dyn Read) -> std::io::Result<Option<(u32, Zeroizing<Vec<u8>>)>> {
    let mut head = [0u8; 8];
    match r.read_exact(&mut head) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let seq = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    if len > MAX_FRAME {
        // not wording: the pipe's own error, as above
        return Err(std::io::Error::other("frame too large"));
    }
    let mut buf = Zeroizing::new(vec![0u8; len as usize]);
    r.read_exact(&mut buf)?;
    Ok(Some((seq, buf)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A stick's problem and its maker, model and size read back from the pipe as the disk process wrote them.
    /// Regression: A problem's code or one of the make's optional fields is written in one order and read in another.
    /// Owner: domain
    #[test]
    fn sticks_with_a_problem_read_back_as_written() {
        let r = Response::Sticks(vec![
            Stick {
                id: Text::of("sdc1@8"),
                label: Text::of("BIG"),
                boot: false,
                serial: None,
                files: Vec::new(),
                vaults: Vec::new(),
                problem: Some(Problem::NotFat),
                make: Make {
                    maker: Some(Text::of("SanDisk")),
                    model: Some(Text::of("Ultra")),
                    size: Some(16_000_000_000),
                },
            },
            Stick {
                id: Text::of("sdd1@9"),
                label: Text::of("LOCKED"),
                boot: false,
                serial: Some(1),
                files: vec![(Text::of("a.txt"), 1)],
                vaults: Vec::new(),
                problem: Some(Problem::ReadOnly),
                make: Make::default(),
            },
        ]);
        assert_eq!(Response::decode(&r.encode()), Ok(r));
    }

    /// Invariant: Every request the app sends the disk process reads back as it was written, each field of each kind.
    /// Regression: A field is added to a request's writer and not its reader, or an answer to a vault's name, such as Over, is read as another.
    /// Owner: domain
    #[test]
    fn every_request_reads_back_as_written() {
        let requests = [
            Request::List,
            Request::Open { token: 7 },
            Request::Read {
                stick: Text::of("sdb1@7"),
                name: Text::of("savings-unsigned.psbt"),
            },
            Request::Write {
                stick: Text::of("sdb1@7"),
                name: Text::of("vault.kdbx"),
                copies: vec![[7; 32], [8; 32]],
                replace: false,
                renamed: true,
                on_taken: crate::OnTaken::Over([9; 32]),
                total: 3,
                bytes: vec![1, 2, 3],
            },
            Request::Write {
                stick: Text::of("sdb1@7"),
                name: Text::of("wallet.json"),
                copies: Vec::new(),
                replace: true,
                renamed: false,
                on_taken: crate::OnTaken::Ask,
                total: 2,
                bytes: vec![4, 5],
            },
            Request::Write {
                stick: Text::of("sdb1@7"),
                name: Text::of("vault.kdbx"),
                copies: Vec::new(),
                replace: true,
                renamed: false,
                on_taken: crate::OnTaken::Beside,
                total: 6,
                bytes: vec![6],
            },
            Request::ReadPart {
                stick: Text::of("sdb1@7"),
                name: Text::of("vault.kdbx"),
                from: 1 << 33,
                len: 4096,
            },
            Request::Piece {
                stick: Text::of("sdb1@7"),
                name: Text::of("vault.kdbx"),
                at: 4096,
                total: 9000,
                bytes: vec![10, 11, 12],
            },
            Request::ReadQr {
                stick: Text::of("sdb1@7"),
                name: Text::of("wallet-qr.png"),
            },
            Request::Wipe {
                stick: Text::of("sdb1@7"),
                name: Text::of("old-seed.txt"),
            },
            Request::Space {
                stick: Text::of("sdb1@7"),
            },
            Request::ZeroFree {
                stick: Text::of("sdb1@7"),
                from: 70_000,
            },
            Request::MakeEmpty {
                stick: Text::of("sdb1@7"),
            },
            Request::Rename {
                stick: Text::of("sdb1@7"),
                from: Text::of("vault.kdbx"),
                to: Text::of("savings.kdbx"),
                vaults: vec![vec![[1; 32], [2; 32]], Vec::new(), vec![[3; 32]]],
            },
            Request::Name {
                stick: Text::of("sdb2@sdb#7"),
                label: Text::of("Coffee 1"),
            },
        ];
        for r in requests {
            assert_eq!(Request::decode(&r.encode()), Ok(r));
        }
    }

    /// Invariant: Every answer of the disk process reads back as it was written, each field of each kind.
    /// Regression: A field is added to an answer's writer and not its reader, or two answers share a tag.
    /// Owner: domain
    #[test]
    fn every_response_reads_back_as_written() {
        let responses = [
            Response::Sticks(vec![Stick {
                id: Text::of("sdb1@7"),
                label: Text::of("TESTSTICK"),
                boot: false,
                serial: Some(0xcafe_f00d),
                files: vec![(Text::of("a.psbt"), 1234), (Text::of("café.txt"), 0)],
                vaults: vec![Text::of("VAULT~1.FVL")],
                problem: None,
                make: Make::default(),
            }]),
            Response::Bytes(vec![9; 100]),
            Response::Written(Text::of("signed-2.psbt")),
            Response::WriteNameTaken {
                on_stick: Text::of("Vault.KDBX"),
                sha: Some([3; 32]),
            },
            Response::WriteNameTaken {
                on_stick: Text::of("vault.kdbx"),
                sha: None,
            },
            Response::Qr {
                bytes: b"\x89PNG...".to_vec(),
                codes: vec![b"wpkh(...)".to_vec(), vec![]],
            },
            Response::Wiped,
            Response::WipedName,
            Response::Space {
                free: 7 << 30,
                size: 15 << 30,
            },
            Response::Zeroing {
                next: 70_000,
                total: 490_000,
                done: false,
            },
            Response::Renamed,
            Response::Opened(0x0123_4567_89AB_CDEF),
            Response::NameTaken { same_vault: true },
            Response::NameTaken { same_vault: false },
            Response::Failed {
                kind: Kind::NoRoom,
                why: Text::of("the stick is full"),
            },
        ];
        for r in responses {
            assert_eq!(Response::decode(&r.encode()), Ok(r));
        }
    }

    /// Invariant: A frame whose stated lengths run past its end, or that has bytes after its last field, is refused as malformed.
    /// Regression: The reader takes a length without checking it against what is left, or stops at the last field without checking that the frame ends there.
    /// Owner: domain
    #[test]
    fn a_frame_that_lies_about_its_lengths_is_refused() {
        let mut b = Request::Read {
            stick: Text::of("s"),
            name: Text::of("n"),
        }
        .encode();
        b[1] = 200;
        assert_eq!(Request::decode(&b), Err(Malformed));
        let mut b = Response::Bytes(vec![1, 2]).encode();
        b.push(0);
        assert_eq!(Response::decode(&b), Err(Malformed));
    }
}
