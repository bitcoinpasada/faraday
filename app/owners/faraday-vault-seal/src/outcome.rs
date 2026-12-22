//! What a lock did with each open vault, kept for the next scope (05 §7.4, "vault summaries"):
//! public facts only (a name, a count, a digest), never a record or a key.

use faraday_kernel::vaults::KnownRecord;
use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_keys::vault::VaultId;
use faraday_port::bytes::Bytes;
use faraday_text::Text;

/// What is carried across a lock: one entry for every vault the lock met.
pub const SEALED: CarryName = CarryName::new("vault-seal.sealed", false, false);

/// Why a vault was not sealed. Each word is `main`'s: the seal's own refusals, kept as facts.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Why {
    /// A Lock without saving: the changes were let go on purpose.
    Declined,
    /// The session's randomness had not arrived: nothing is drawn from a missing seed.
    NoSeed,
    /// The store gave no job: the vault cannot be written as it is.
    CannotWrite,
    /// The contents are past the ceiling, by this many bytes.
    Full(usize),
    /// The seal needs this many MiB the computer could not give.
    Memory(u32),
    /// The seal failed for another reason, or its file went nowhere.
    Failed,
}

/// What became of one open vault at a lock.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum How {
    /// Written into the Outbox: the seal count it now has and the SHA-256 of the file. An idle
    /// lock that could not allocate the vault's new memory step sealed again at the file's own
    /// cost: `step_dropped`, the changes kept and the step not.
    Sealed {
        /// The number of vaults sealed.
        count: u64,
        /// The digest of what was written.
        digest: [u8; 32],
        /// Whether the step that came before was dropped.
        step_dropped: bool,
    },
    /// Nothing to write (unchanged, or read-only): closed as it is.
    Closed,
    /// Changes the lock did not write, and why. The vault was let go.
    Lost(Why),
    /// Changes the seal did not write, and why. The vault stays open (a lock of one vault).
    Kept(Why),
}

/// One vault's outcome, by the name of its file.
#[derive(Public, PartialEq, Eq)]
pub struct Outcome {
    /// The open vault it was, while the lock that made it runs; not carried (a handle means
    /// nothing to the next build).
    pub id: Option<VaultId>,
    /// The vault's name.
    pub name: Text,
    /// How it ended.
    pub how: How,
    /// What the file written holds; `None` where none was written, or its contents were not read.
    pub kept: Option<Kept>,
}

/// What a sealed file holds, read from the records it was sealed from: public facts only.
#[derive(Public, PartialEq, Eq)]
pub struct Kept {
    /// The vault it is a copy of: the root group's UUID in hex.
    pub vault: [u8; 32],
    /// What it holds (`faraday_kernel::vaults::vault_holds`), which a backup asks whether
    /// everything its plan puts in the vault is there, with what was known of each secret then.
    pub holds: Vec<KnownRecord>,
}

/// The outcomes of one lock, in the order the vaults were met.
#[derive(Public, Default, PartialEq, Eq)]
pub struct Outcomes(pub Vec<Outcome>);

impl Outcomes {
    /// Whether the lock lost changes.
    pub fn lost(&self) -> bool {
        self.0.iter().any(|o| matches!(o.how, How::Lost(_)))
    }
}

impl CarryValue for Outcomes {
    /// Per outcome: the name (its length in four bytes, then its bytes), a tag, and the tag's
    /// fields. Sealed: the count in eight bytes and the digest. A reason: its tag, and for Full
    /// and Memory the figure in eight bytes. Last what the file holds: a 0, or a 1, the vault in 32
    /// bytes, the number of records in four and each as the name is (`KnownRecord::to_text`).
    fn encode(&self) -> Bytes {
        let mut out = Vec::new();
        for o in &self.0 {
            put_text(&mut out, &o.name);
            match o.how {
                How::Sealed {
                    count,
                    digest,
                    step_dropped,
                } => {
                    out.push(if step_dropped { 4 } else { 0 });
                    out.extend_from_slice(&count.to_le_bytes());
                    out.extend_from_slice(&digest);
                }
                How::Closed => out.push(1),
                How::Lost(why) => {
                    out.push(2);
                    put_why(&mut out, why);
                }
                How::Kept(why) => {
                    out.push(3);
                    put_why(&mut out, why);
                }
            }
            match &o.kept {
                Some(kept) => {
                    out.push(1);
                    out.extend_from_slice(&kept.vault);
                    out.extend_from_slice(&(kept.holds.len() as u32).to_le_bytes());
                    for h in &kept.holds {
                        let t = &h.to_text();
                        put_text(&mut out, t);
                    }
                }
                None => out.push(0),
            }
        }
        Bytes::new(out)
    }

    fn decode(mut bytes: &[u8]) -> Option<Self> {
        let mut all = Vec::new();
        while !bytes.is_empty() {
            let (name, rest) = take_text(bytes)?;
            let (tag, rest) = rest.split_first()?;
            let (how, rest) = match tag {
                0 | 4 => {
                    let (count, rest) = rest.split_first_chunk::<8>()?;
                    let (digest, rest) = rest.split_first_chunk::<32>()?;
                    let count = u64::from_le_bytes(*count);
                    // A seal count is at least 1 and a digest is one (`main`'s `summaries.rs`).
                    if count == 0 {
                        return None;
                    }
                    (
                        How::Sealed {
                            count,
                            digest: *digest,
                            step_dropped: *tag == 4,
                        },
                        rest,
                    )
                }
                1 => (How::Closed, rest),
                2 | 3 => {
                    let (why, rest) = take_why(rest)?;
                    (
                        if *tag == 2 {
                            How::Lost(why)
                        } else {
                            How::Kept(why)
                        },
                        rest,
                    )
                }
                _ => return None,
            };
            let (kept, rest) = take_kept(rest)?;
            all.push(Outcome {
                id: None,
                name,
                how,
                kept,
            });
            bytes = rest;
        }
        Some(Outcomes(all))
    }
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

fn take_text(bytes: &[u8]) -> Option<(Text, &[u8])> {
    let (len, rest) = bytes.split_first_chunk::<4>()?;
    let (text, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
    Some((Text::of(core::str::from_utf8(text).ok()?), rest))
}

fn take_kept(bytes: &[u8]) -> Option<(Option<Kept>, &[u8])> {
    match bytes.split_first()? {
        (0, rest) => Some((None, rest)),
        (1, rest) => {
            let (vault, rest) = rest.split_first_chunk::<32>()?;
            let (n, mut rest) = rest.split_first_chunk::<4>()?;
            let mut holds = Vec::new();
            for _ in 0..u32::from_le_bytes(*n) {
                let (text, after) = take_text(rest)?;
                holds.push(KnownRecord::read(&text)?);
                rest = after;
            }
            let vault = *vault;
            Some((Some(Kept { vault, holds }), rest))
        }
        _ => None,
    }
}

fn put_why(out: &mut Vec<u8>, why: Why) {
    match why {
        Why::Declined => out.push(0),
        Why::NoSeed => out.push(1),
        Why::CannotWrite => out.push(2),
        Why::Full(over) => {
            out.push(3);
            out.extend_from_slice(&(over as u64).to_le_bytes());
        }
        Why::Memory(mib) => {
            out.push(4);
            out.extend_from_slice(&u64::from(mib).to_le_bytes());
        }
        Why::Failed => out.push(5),
    }
}

fn take_why(bytes: &[u8]) -> Option<(Why, &[u8])> {
    let (tag, rest) = bytes.split_first()?;
    Some(match tag {
        0 => (Why::Declined, rest),
        1 => (Why::NoSeed, rest),
        2 => (Why::CannotWrite, rest),
        3 | 4 => {
            let (n, rest) = rest.split_first_chunk::<8>()?;
            let n = u64::from_le_bytes(*n);
            if *tag == 3 {
                (Why::Full(usize::try_from(n).ok()?), rest)
            } else {
                (Why::Memory(u32::try_from(n).ok()?), rest)
            }
        }
        5 => (Why::Failed, rest),
        _ => return None,
    })
}
