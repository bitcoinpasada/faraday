//! What goes out through the Secret out sheet: the words the sheet names a scan key or a descriptor
//! by, and the file's bytes.

use faraday_kernel::SecretOut;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;

/// A line of text as the bytes of a file, in a buffer the lock wipes.
fn line_bytes(text: &str) -> Bytes {
    let mut v = Vec::with_capacity(text.len() + 1);
    v.extend_from_slice(text.as_bytes());
    v.push(b'\n');
    Bytes::new(v)
}

/// The scan key `key` (BIP-392's `spscan1q…`) as a file named `name`.
pub(crate) fn scan_key(name: &str, key: &str) -> SecretOut {
    SecretOut::new(
        name,
        line_bytes(key),
        EN.silent_a_silent_payments,
        EN.silent_whoever_has,
    )
}

/// The `sp()` descriptor `descriptor`, which carries the scan key, as a file named `name`.
pub(crate) fn descriptor(name: &str, descriptor: &str) -> SecretOut {
    SecretOut::new(
        name,
        line_bytes(descriptor),
        EN.silent_a_silent_payments_descriptor,
        EN.silent_whoever_has,
    )
}
