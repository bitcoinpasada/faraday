//! Telling a vault by its first twelve bytes reads twelve bytes of a FAT
//! stick, not the file: a vault is up to 16.8 MB, and a listing asks of
//! every file of a vault's length (`docs/VAULT.md` §1.1).

use std::path::Path;
use std::{cell::Cell, rc::Rc};

use crate::compute;

use faraday_codec::vault_file::SIGNATURE;
use faraday_fat::{Disk, Error, Volume};
use faraday_files::{Fat, Place, vault_names};

use crate::torn_vault_write::blank_stick;

/// A volume in memory that counts the bytes read from it.
struct Counting(Vec<u8>, Rc<Cell<usize>>);

impl Disk for Counting {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.1.set(self.1.get() + buf.len());
        self.0.read_at(offset, buf)
    }
    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), Error> {
        self.0.write_at(offset, buf)
    }
}

/// Invariant: Telling whether a file on a FAT stick is a vault reads its first bytes, not the whole file.
/// Regression: The listing reads each file of a vault's length whole to look at its head.
/// Owner: domain
#[test]
fn a_listing_reads_twelve_bytes_of_a_vault_on_a_fat_stick_and_not_the_file() {
    let reads = Rc::new(Cell::new(0));
    let disk = Counting(blank_stick(70_000), reads.clone());
    let mut place = Fat(Volume::open(disk).unwrap());
    let mut vault = vec![0u8; 65_900];
    vault[..8].copy_from_slice(&SIGNATURE);
    vault[10] = 4;
    place.create("VAULT~1.FVL", &vault).unwrap();
    let files = place.files().unwrap();

    reads.set(0);
    let names = vault_names(&compute(), &mut place, &files);
    assert_eq!(names, ["VAULT~1.FVL"]);
    assert!(
        reads.get() < vault.len() / 4,
        "{} bytes were read to tell a vault of {}",
        reads.get(),
        vault.len()
    );
}

/// Invariant: Writing a vault back reads whole only the files that begin as a vault, not every file of a vault's length.
/// Regression: The search for the vault's copies reads and hashes every file of a vault's length, photos included.
/// Owner: domain
#[test]
fn writing_a_vault_back_does_not_read_the_files_that_are_not_vaults() {
    let reads = Rc::new(Cell::new(0));
    let disk = Counting(blank_stick(70_000), reads.clone());
    let mut place = Fat(Volume::open(disk).unwrap());
    // Photos: of a length a vault can have, and not beginning as one.
    for i in 0..20 {
        place
            .create(&format!("PHOTO{i}.JPG"), &vec![0xFF; 65_900])
            .unwrap();
    }
    let vault = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/vectors/kdbx/pykeepass-chacha20-argon2id-gzip.kdbx"),
    )
    .unwrap();
    let photos = 20 * 65_900;
    reads.set(0);
    let copy = faraday_crypto::sha256_whole(&compute(), &[1, 2, 3]);
    faraday_files::write_vault(&compute(), &mut place, "MY.KDBX", &vault, &[copy]).unwrap();
    assert!(
        reads.get() < photos / 4,
        "{} bytes were read from a stick of {photos} bytes of photos",
        reads.get()
    );
}

/// A volume in memory that counts the reads made of it.
struct Reads(Vec<u8>, Rc<Cell<usize>>);

impl Disk for Reads {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.1.set(self.1.get() + 1);
        self.0.read_at(offset, buf)
    }
    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), Error> {
        self.0.write_at(offset, buf)
    }
}

/// Invariant: Telling forty vaults on a FAT stick apart walks its directory once, not once a file.
/// Regression: The listing asks the place for each file's head by name, so the directory is walked again for every file.
/// Owner: domain
#[test]
fn telling_forty_vaults_apart_reads_the_directory_once_and_each_file_about_once() {
    let count = Rc::new(Cell::new(0));
    let mut place = Fat(Volume::open(Reads(blank_stick(70_000), count.clone())).unwrap());
    let mut vault = vec![0u8; 65_900];
    vault[..8].copy_from_slice(&SIGNATURE);
    vault[10] = 4;
    for i in 0..40 {
        place.create(&format!("VAULT{i:02}.FVL"), &vault).unwrap();
    }
    let files = place.files().unwrap();

    count.set(0);
    let names = vault_names(&compute(), &mut place, &files);
    assert_eq!(names.len(), 40);
    assert!(
        count.get() <= 2 * 40 + 32,
        "{} reads of the disk to tell forty vaults",
        count.get()
    );
}
