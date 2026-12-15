//! UEFI signature lists and the signed updates firmware takes to enrol
//! them (UEFI 2.10 §32.4 and §8.2.2): `EFI_SIGNATURE_LIST`s of X.509
//! certificates, and `EFI_VARIABLE_AUTHENTICATION_2` files (`.auth`) whose
//! PKCS #7 signature covers the variable's name, vendor GUID, attributes,
//! timestamp and data.

use alloc::vec::Vec;

use crate::Error;
use der::Encode;

use crate::cms::{self, SignedData};
use crate::x509;

/// A GUID in the mixed-endian layout UEFI stores.
pub const fn guid(a: u32, b: u16, c: u16, d: [u8; 8]) -> [u8; 16] {
    let a = a.to_le_bytes();
    let b = b.to_le_bytes();
    let c = c.to_le_bytes();
    [
        a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], d[0], d[1], d[2], d[3], d[4], d[5], d[6],
        d[7],
    ]
}

/// `EFI_CERT_X509_GUID`.
pub const CERT_X509: [u8; 16] = guid(
    0xa5c0_59a1,
    0x94e4,
    0x4aa7,
    [0x87, 0xb5, 0xab, 0x15, 0x5c, 0x2b, 0xf0, 0x72],
);
/// `EFI_CERT_TYPE_PKCS7_GUID`.
pub const CERT_PKCS7: [u8; 16] = guid(
    0x4aaf_d29d,
    0x68df,
    0x49ee,
    [0x8a, 0xa9, 0x34, 0x7d, 0x37, 0x56, 0x65, 0xa7],
);
/// `EFI_GLOBAL_VARIABLE`, the vendor of PK and KEK.
pub const GLOBAL_VARIABLE: [u8; 16] = guid(
    0x8be4_df61,
    0x93ca,
    0x11d2,
    [0xaa, 0x0d, 0x00, 0xe0, 0x98, 0x03, 0x2b, 0x8c],
);
/// `EFI_IMAGE_SECURITY_DATABASE_GUID`, the vendor of db.
pub const IMAGE_SECURITY_DATABASE: [u8; 16] = guid(
    0xd719_b2cb,
    0x3d3a,
    0x4596,
    [0xa3, 0xbc, 0xda, 0xd0, 0x0e, 0x67, 0x65, 0x6f],
);
/// Microsoft's owner GUID, which its certificates are listed under.
pub const MICROSOFT_OWNER: [u8; 16] = guid(
    0x77fa_9abd,
    0x0359,
    0x4d32,
    [0xbd, 0x60, 0x28, 0xf4, 0xe7, 0x8f, 0x78, 0x4b],
);

/// Non-volatile, boot-service and runtime access, time-based
/// authenticated writes.
const ATTRIBUTES: u32 = 0x01 | 0x02 | 0x04 | 0x20;

/// Signature lists, one per certificate: each owner GUID with its
/// certificate.
pub fn signature_lists(certs: &[([u8; 16], &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (owner, cert) in certs {
        let size = cert.len().saturating_add(16);
        out.extend_from_slice(&CERT_X509);
        out.extend_from_slice(&(size.saturating_add(28) as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(size as u32).to_le_bytes());
        out.extend_from_slice(owner);
        out.extend_from_slice(cert);
    }
    out
}

/// An `EFI_TIME` for a Unix time, in UTC.
pub fn efi_time(unix: u64) -> [u8; 16] {
    let (y, mo, d, h, mi, s) = x509::civil(unix);
    let mut t = [0u8; 16];
    t[0..2].copy_from_slice(&(y as u16).to_le_bytes());
    t[2] = mo as u8;
    t[3] = d as u8;
    t[4] = h as u8;
    t[5] = mi as u8;
    t[6] = s as u8;
    t
}

/// A signed update of variable `name` (UTF-16, as firmware names it)
/// under `vendor`, holding `data`, signed at `unix` by `signer`'s key: an
/// `EFI_VARIABLE_AUTHENTICATION_2` followed by the data. `rng` blinds
/// the signing.
pub fn auth(
    rng: &mut crate::rng::Stream,
    name: &str,
    vendor: &[u8; 16],
    data: &[u8],
    unix: u64,
    signer: &x509::Pair,
) -> Result<Vec<u8>, Error> {
    let time = efi_time(unix);
    let mut signed = Vec::new();
    for unit in name.encode_utf16() {
        signed.extend_from_slice(&unit.to_le_bytes());
    }
    signed.extend_from_slice(vendor);
    signed.extend_from_slice(&ATTRIBUTES.to_le_bytes());
    signed.extend_from_slice(&time);
    signed.extend_from_slice(data);
    let sig = x509::sign(rng, &signer.key, &signed)?;
    // A detached SignedData with no signed attributes, as
    // `sign-efi-sig-list` writes it: the firmware hashes the data itself.
    let info = x509::signer_info(&signer.cert, None, &sig)?;
    let signed_data = SignedData::new(cms::DATA, None, &signer.cert, &info)?.to_der()?;
    let mut out = Vec::new();
    out.extend_from_slice(&time);
    out.extend_from_slice(&(signed_data.len().saturating_add(24) as u32).to_le_bytes());
    out.extend_from_slice(&0x0200u16.to_le_bytes());
    out.extend_from_slice(&0x0EF1u16.to_le_bytes());
    out.extend_from_slice(&CERT_PKCS7);
    out.extend_from_slice(&signed_data);
    out.extend_from_slice(data);
    Ok(out)
}

/// A little-endian `u32` at `at`.
fn u32_le(bytes: &[u8], at: usize) -> Option<usize> {
    let b = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// Whether `bytes` are signature lists of X.509 certificates and nothing else (UEFI 2.10
/// §32.4.1), as [`signature_lists`] writes them: each list of type `EFI_CERT_X509_GUID`, its sizes
/// adding up to the bytes, and every entry an owner GUID and a certificate read whole as DER.
/// Empty bytes are none.
pub fn is_signature_lists(bytes: &[u8]) -> bool {
    let mut at = 0usize;
    while at < bytes.len() {
        let list = (|| {
            if bytes.get(at..at.checked_add(16)?)? != CERT_X509 {
                return None;
            }
            let list_size = u32_le(bytes, at.checked_add(16)?)?;
            let header_size = u32_le(bytes, at.checked_add(20)?)?;
            let sig_size = u32_le(bytes, at.checked_add(24)?)?;
            let end = at.checked_add(list_size)?;
            let first = at.checked_add(28)?.checked_add(header_size)?;
            let entries = bytes.get(first..end)?;
            if sig_size <= 16 || entries.is_empty() || entries.len().checked_rem(sig_size)? != 0 {
                return None;
            }
            entries
                .chunks(sig_size)
                .all(|e| e.get(16..).and_then(x509::read).is_some())
                .then_some(end)
        })();
        match list {
            Some(end) => at = end,
            None => return false,
        }
    }
    at > 0
}

/// Whether `bytes` are a signed update of signature lists (UEFI 2.10 §8.2.2), as [`auth`] writes
/// it: an `EFI_TIME`, a `WIN_CERTIFICATE_UEFI_GUID` (revision 0x0200, type 0x0EF1, the PKCS #7
/// GUID) whose length holds a SignedData read whole as DER, then signature lists as
/// [`is_signature_lists`] reads them.
pub fn is_auth(bytes: &[u8]) -> bool {
    (|| {
        let length = u32_le(bytes, 16)?;
        let revision = bytes.get(20..22)?;
        let kind = bytes.get(22..24)?;
        if revision != 0x0200u16.to_le_bytes() || kind != 0x0EF1u16.to_le_bytes() {
            return None;
        }
        if bytes.get(24..40)? != CERT_PKCS7 {
            return None;
        }
        let end = 16usize.checked_add(length)?;
        let signed = bytes.get(40..end)?;
        <SignedData as der::Decode>::from_der(signed).ok()?;
        Some(is_signature_lists(bytes.get(end..)?))
    })()
    .unwrap_or(false)
}

/// Whether `bytes` are one of the files [`crate::enrolment`] writes: a certificate read whole as
/// DER (`.cer`), signature lists (`.esl`) or a signed update of them (`.auth`). Nothing else is,
/// whatever the reader cannot name: a key, a seed or raw bytes.
pub fn is_enrolment_file(bytes: &[u8]) -> bool {
    x509::read(bytes).is_some() || is_signature_lists(bytes) || is_auth(bytes)
}
