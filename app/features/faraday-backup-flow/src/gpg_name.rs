//! A scanned GPG file: whether it is a public key, and the name it is filed under, read as the
//! restore reads it.

use faraday_text::Text;

/// Costs a SHA-1 of each key. The name a scanned GPG public key is filed under where it reads
/// as a certificate: the name Faraday gives a key it makes or restores, `{name}-{fp8}.asc`, so
/// two keys never clash (`main`'s `gpg_public_name`); `None` where it does not read as one.
pub fn scanned_gpg_name(code: &[u8]) -> Option<Text> {
    let cert = faraday_pgp::Certificate::read(code).ok()?;
    let id = cert.user_ids().first().map_or("", |u| u.as_str());
    Some(faraday_pgp::public_file_name(id, &cert.fingerprint()))
}

/// Whether a scanned GPG file is a public key in armour, whether or not Faraday restores its key.
pub fn is_public_key(code: &[u8]) -> bool {
    faraday_pgp::read_public_armor(code) == Some(faraday_pgp::Armor::PublicKey)
}
