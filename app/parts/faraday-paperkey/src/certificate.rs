//! The certificate a restore is for, as chosen: public, all of it.

use faraday_crypto::hex;
use faraday_kernel::Public;
use faraday_pgp::{Certificate, fingerprint_text};
use faraday_port::Text;

use crate::fault::Fault;

/// The certificate a restore is for: the file as it came, and what it states, read once when it
/// was chosen. Kept across a lock with the flow that restores it. What it states is a claim until
/// the key is restored, which makes every signature of the key's again.
#[derive(Public, PartialEq, Eq)]
pub struct RestoreFrom {
    /// The armoured certificate, as it came.
    pub file: Vec<u8>,
    /// Its first user ID.
    pub user_id: Text,
    /// The primary key's fingerprint.
    pub fingerprint: [u8; 20],
    /// The signing subkey's.
    pub subkey: [u8; 20],
    /// When the key was made.
    pub created: u32,
    /// Seconds after creation it expires, 0 for never, as the newest self-signature says.
    pub expiry: u32,
    /// When a revocation by the key says it was made.
    pub revoked: Option<u32>,
    /// The signatures by other keys, which the record does not keep.
    pub set_aside: usize,
}

impl RestoreFrom {
    /// Costs a SHA-1 of each key. The certificate in `file`, read for a restore, or why it is not.
    pub fn read(file: &[u8]) -> Result<RestoreFrom, Fault> {
        let cert = Certificate::read(file).map_err(|r| Fault::of(&r))?;
        Ok(RestoreFrom {
            file: file.to_vec(),
            user_id: cert
                .user_ids()
                .first()
                .map(Text::duplicate)
                .unwrap_or_default(),
            fingerprint: cert.fingerprint(),
            subkey: cert.subkey_fingerprint(),
            created: cert.created(),
            expiry: cert.expiry(),
            revoked: cert.revoked_at(),
            set_aside: cert.set_aside(),
        })
    }

    /// The file as hex: how a flow keeps it across a lock.
    #[must_use]
    pub fn kept(&self) -> Text {
        Text::of(&hex::encode_string(&self.file))
    }

    /// Costs what [`RestoreFrom::read`] costs. The certificate kept as [`RestoreFrom::kept`]
    /// gives it.
    #[must_use]
    pub fn of_kept(kept: &str) -> Option<RestoreFrom> {
        RestoreFrom::read(&hex::decode_vec(kept)?).ok()
    }

    /// The fingerprint in groups of four, as GnuPG prints it.
    #[must_use]
    pub fn fingerprint_text(&self) -> Text {
        fingerprint_text(&self.fingerprint)
    }

    /// Line 1 of its paperkey, as paperkey prints its bytes: `00 04` and the fingerprint.
    #[must_use]
    pub fn line_one(&self) -> Text {
        let mut line = Text::of("00 04");
        for (k, c) in hex::encode_string(&self.fingerprint).chars().enumerate() {
            if k % 2 == 0 {
                line.push(' ');
            }
            line.push(c.to_ascii_uppercase());
        }
        line
    }
}

/// A Unix time as the person's zone reads it (`zone_min`: minutes east of UTC, none until one is
/// chosen), for `utc_date` to print (`main`'s `local_secs`).
#[must_use]
pub fn local_secs(unix: u64, zone_min: Option<i16>) -> u64 {
    let at = i64::try_from(unix)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(zone_min.unwrap_or(0)) * 60);
    u64::try_from(at).unwrap_or(0)
}
