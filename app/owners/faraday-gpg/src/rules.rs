//! What decides whether a GPG key signs, and the small rules around it (`main`'s `gpg.rs`):
//! the key's term, the clock, a small text and the names a key's files take. Nothing here
//! holds a secret; the packets are `faraday-pgp`'s.

use faraday_kernel::{Keep, Public, SecretOut};
use faraday_keys::vault::{GpgFacts, RecordView, gpg_field};
use faraday_port::Text;
use faraday_strings::EN;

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

/// When the certificate in a record was last signed: the time of its self-signatures.
pub fn certified_at(r: RecordView<'_>) -> Option<u32> {
    faraday_pgp::signature_time(r.public(gpg_field::CERTIFICATE)?)
}

/// A Unix time as the person's zone reads it (`zone_min`: minutes east of UTC, none until one
/// is chosen), for `utc_date` to print (`main`'s `local_secs`).
pub fn local_secs(unix: u64, zone_min: Option<i16>) -> u64 {
    let at = i64::try_from(unix)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(zone_min.unwrap_or(0)) * 60);
    u64::try_from(at).unwrap_or(0)
}

/// A Unix time as the sheet reads it: the person's date and time of day, then the zone as
/// `UTC+02:00` (`main`'s `now_local_text` and `tz_offset_text`); with no zone chosen the clock
/// reads in UTC and says `UTC`.
pub fn clock_reading(unix: u64, zone_min: Option<i16>) -> Text {
    let local = local_secs(unix, zone_min);
    let (y, m, d) = faraday_crypto::date::civil_from_days((local / 86_400) as i64);
    let rest = local % 86_400;
    let (h, min, sec) = (rest / 3600, (rest / 60) % 60, rest % 60);
    match zone_min {
        Some(z) => {
            let sign = if z < 0 { '-' } else { '+' };
            let abs = z.unsigned_abs();
            Text::formatted(format_args!(
                "{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{sec:02} UTC{sign}{:02}:{:02}",
                abs / 60,
                abs % 60
            ))
        }
        None => Text::formatted(format_args!(
            "{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{sec:02} UTC"
        )),
    }
}

/// The name a key's public file is filed under, `{stem}.asc`: the user ID's name part, lower
/// case with dashes, and the fingerprint's last eight digits (`main`'s `file_stem`).
pub fn file_stem(user_id: &str, fp: &[u8; 20]) -> Text {
    let name = user_id.split('<').next().unwrap_or(user_id).trim();
    let name: Text = name
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-');
    let tail = upper_hex(&fp[16..]);
    if name.is_empty() {
        tail
    } else {
        let mut out = Text::of(name);
        out.push('-');
        out.push_str(&tail);
        out
    }
}

/// The name a revocation certificate goes out under, `{name}-{FPR}.rev`: GnuPG's name for
/// `openpgp-revocs.d/<FPR>.rev` with the user ID's name before it (`main`'s `rev_name`).
pub fn rev_name(user_id: &str, fp: &[u8; 20]) -> Text {
    let name = user_id.split('<').next().unwrap_or(user_id).trim();
    let name: Text = name
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-');
    let fpr = upper_hex(fp);
    if name.is_empty() {
        Text::fill("{}.rev", &[&fpr])
    } else {
        Text::fill("{}-{}.rev", &[name, &fpr])
    }
}

/// The revocation certificate as a file for the Secret out sheet, named `{name}-{FPR}.rev`:
/// whoever has it can revoke the key, so it goes out only through the sheet's warning, and it is
/// in the vault already (`Keep::None`).
pub fn revocation_out(user_id: &str, fp: &[u8; 20], file: &str) -> Box<SecretOut> {
    let name = rev_name(user_id, fp);
    let mut out = SecretOut::new(
        name.as_str(),
        faraday_port::bytes::Bytes::new(file.as_bytes().to_vec()),
        EN.gpg_gpg_revocation,
        EN.gpg_revocation_warning,
    );
    out.keep = Keep::None;
    Box::new(out)
}
