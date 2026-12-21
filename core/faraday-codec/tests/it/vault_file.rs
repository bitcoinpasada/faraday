//! What makes a file a vault by its contents (`faraday_codec::vault_file`).

use faraday_codec::vault_file::{
    HEAD_LEN, MAX_FILE_LEN, SIGNATURE, is_older_kdbx, is_vault_file, is_vault_len,
};

/// A file of `len` bytes that begins with KDBX's signatures and major version `major`.
fn kdbx(major: u16, len: usize) -> Vec<u8> {
    let mut file = vec![0u8; len.max(HEAD_LEN)];
    file[..8].copy_from_slice(&SIGNATURE);
    file[10..12].copy_from_slice(&major.to_le_bytes());
    file.truncate(len);
    file
}

/// Invariant: A file is a vault by its contents only with KDBX's signatures, major version 4 and a length a vault can have; version 3 or older is named an older KeePass file.
/// Regression: The major version is read from the wrong bytes or order, or a length bound moves by one, so a vault is listed as another file or another file opened as a vault.
/// Owner: domain
#[test]
fn a_vault_is_known_by_its_signatures_version_and_length() {
    let least = (249 + 32 + 32) + (32 + 4);
    assert!(is_vault_file(&kdbx(4, least)));
    assert!(!is_vault_file(&kdbx(4, least - 1)));
    assert!(!is_vault_file(&kdbx(3, least)));
    assert!(is_older_kdbx(&kdbx(3, least)) && !is_older_kdbx(&kdbx(4, least)));
    assert!(!is_older_kdbx(&kdbx(3, HEAD_LEN - 1)));
    assert!(is_vault_len(MAX_FILE_LEN) && !is_vault_len(MAX_FILE_LEN + 1));
}
