//! What decides whether a GPG key signs, and the small rules around it (`main`'s `gpg.rs`):
//! the key's term, the clock, a small text and the names a key's files take. Nothing here
//! holds a secret; the packets are `faraday-pgp`'s.

use faraday_kernel::Public;
use faraday_keys::vault::{GpgFacts, RecordView, gpg_field};
use faraday_port::Text;

/// A new key's term in years, as `gpg --quick-generate-key` makes it with no expiry given.
pub const DEFAULT_YEARS: u32 = 3;

/// GnuPG's year: 365 days, as `--quick-set-expire 2y` counts it.
pub const YEAR: u32 = 31_536_000;

/// How far the clock may be before the key's last self-signature for a renewal to go on, in
/// seconds: GnuPG makes the new signature one second after the last when the clock is within 4
/// seconds of it, and refuses ("Time conflict") from 5 on.
pub const SKEW: u32 = 5;

/// The longest text a signing page shows of a file.
pub const TEXT_MAX: usize = 2048;

/// Why a key does not sign, in GnuPG's terms ("Unusable secret key"). Public: dates and IDs.
#[derive(Public, PartialEq, Eq)]
pub enum Unusable {
    /// This computer's clock is not known.
    NoClock,
    /// The key was marked revoked at this time.
    Revoked(u32),
    /// The key's term ended at this time.
    Expired(u32),
    /// The primary key or the subkey was made after now: its fingerprint and by how many seconds.
    Future([u8; 20], u32),
}

/// The clock as a key's time: Unix seconds that fit a key's 32 bits, or none.
pub fn clock(unix: Option<u64>) -> Option<u32> {
    unix.and_then(|t| u32::try_from(t).ok())
}

/// Whether a key can sign at `now`: a clock known, not revoked, not expired, and neither key made
/// after now (`main`'s `gpg::usable`, with its `clock` before it).
pub fn usable(facts: &GpgFacts, revoked: Option<u32>, now: Option<u32>) -> Result<(), Unusable> {
    let Some(now) = now else {
        return Err(Unusable::NoClock);
    };
    if let Some(t) = revoked {
        return Err(Unusable::Revoked(t));
    }
    if facts.expiry > 0 {
        let end = facts.created.saturating_add(facts.expiry);
        if now >= end {
            return Err(Unusable::Expired(end));
        }
    }
    for (created, fp) in [
        (facts.created, facts.fingerprint),
        (facts.subkey_created, facts.subkey_fingerprint),
    ] {
        if created > now {
            return Err(Unusable::Future(fp, created - now));
        }
    }
    Ok(())
}

/// When a record's key was marked revoked.
pub fn revoked_at(r: RecordView<'_>) -> Option<u32> {
    Some(u32::from_le_bytes(
        r.public(gpg_field::REVOKED)?.try_into().ok()?,
    ))
}

/// A small text file's text: UTF-8, printable, a few lines (`main`'s `small_text`).
pub fn small_text(bytes: &[u8]) -> Option<Text> {
    if bytes.is_empty() || bytes.len() > TEXT_MAX {
        return None;
    }
    let text = core::str::from_utf8(bytes).ok()?;
    text.chars()
        .all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
        .then(|| Text::of(text))
}

/// A key's ID as GnuPG prints it: the last 16 hex digits of its fingerprint, upper case.
pub fn key_id(fp: &[u8; 20]) -> Text {
    upper_hex(&fp[12..])
}

fn upper_hex(bytes: &[u8]) -> Text {
    let mut out = Text::with_room(bytes.len() * 2);
    for b in bytes {
        for nibble in [b >> 4, b & 15] {
            out.push(char::from(b"0123456789ABCDEF"[usize::from(nibble)]));
        }
    }
    out
}
