//! The key file Make a key file writes (`docs/VAULT.md` §3.2, F208): KeePass's
//! XML key file version 2.0, laid out as KeePassXC 2.7.10 writes it, and a
//! vault made by pykeepass (`tools/vectors/kdbx/keyfile_write.py`) under a
//! passphrase and that file opening here.

use std::path::{Path, PathBuf};

use faraday_crypto::work::{Compute, Work};
use faraday_vault::file;
use faraday_vault::kdbx::Components;
use faraday_vault::kdbx::items::Body;
use faraday_vault::kdbx::keyfile;
use faraday_vault::records::{field, kind};

const PASSPHRASE: &str = "key file writer passphrase";

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-vault's tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_: Work| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn vector(name: &str) -> Vec<u8> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path: PathBuf = dir.join("../../tools/vectors/kdbx").join(name);
    std::fs::read(path).unwrap()
}

/// The bytes the vector's key file holds.
fn key() -> [u8; 32] {
    std::array::from_fn(|i| (i * 5 + 3) as u8)
}

/// Invariant: The key file Faraday writes for a key is byte for byte the one KeePassXC writes for it.
/// Regression: The hash or the spacing of the digits was written another way, so KeePassXC refused the only key file of a vault.
/// Owner: domain
#[test]
fn a_key_file_keepassxc_wrote_is_written_back_unchanged() {
    let theirs = vector("keepassxc-key-file.keyx");
    let key = keyfile::read(&theirs).unwrap();
    assert_eq!(*keyfile::write(&key), theirs);
}

/// Invariant: A vault pykeepass made with a key file Faraday wrote opens here with that file.
/// Regression: The key file was read or put in the composite key another way than KeePass does, so a vault made elsewhere with it did not open.
/// Owner: domain
#[test]
fn a_vault_made_with_the_key_file_opens_with_it_and_shows_its_entry() {
    let bytes = vector("pykeepass-key-file.kdbx");
    let components = Components::with_key_file(keyfile::read(&keyfile::write(&key())).unwrap());
    let opened = file::open_with(
        &compute(),
        &bytes,
        PASSPHRASE,
        components,
        &mut |_| Ok(()),
        &mut |_, _| Ok(None),
        None,
    )
    .expect("opens");
    let items = &opened.read().items;
    assert_eq!(items.len(), 1);
    let Body::Record(r) = &items[0].body else {
        panic!("not an entry")
    };
    assert_eq!(r.kind, kind::ENTRY);
    assert_eq!(r.text(field::TITLE), Some("entry-a"));
    assert_eq!(r.text(field::USERNAME), Some("user-a"));
    assert_eq!(r.text(field::PASSWORD), Some("pass-a"));
}
