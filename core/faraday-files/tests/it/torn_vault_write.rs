//! A stick pulled in the middle of a vault write-back (`docs/VAULT.md`
//! §6 step 4): the two states a FAT delete or rename can tear into never
//! cost the only good copy.

use faraday_codec::vault_file::SIGNATURE;
use faraday_fat::{Disk, Region, Volume, format32};
use faraday_files::{
    Fat, OnTaken, Place, Wiped, finish_vault_writes, write_replacing, write_vault_over,
};
use faraday_text::Text;

use crate::compute;

/// A whole KDBX 4 file of a vault's shape (as `vault_by_contents.rs`).
fn vault(salt: u8) -> Vec<u8> {
    vault_of(salt, 65_536)
}

/// The same with a body of `body` bytes.
fn vault_of(salt: u8, body: usize) -> Vec<u8> {
    let mut v = SIGNATURE.to_vec();
    v.extend_from_slice(&[0, 0, 4, 0]);
    v.extend_from_slice(&[0, 0, 0, 0, 0]);
    v.extend_from_slice(&[salt; 64]);
    v.extend_from_slice(&[9; 32]);
    v.extend_from_slice(&(body as u32).to_le_bytes());
    v.resize(v.len() + body, 5);
    v.extend_from_slice(&[9; 32]);
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

const PART: &str = ".faraday-mine.kdbx.part";

/// A FAT32 volume in memory with the original and its part file.
fn stick(original: &[u8], part: &[u8]) -> Vec<u8> {
    stick_named("mine.kdbx", original, part)
}

fn stick_named(name: &str, original: &[u8], part: &[u8]) -> Vec<u8> {
    let sectors = 70_000u64;
    let mut img = vec![0u8; sectors as usize * 512];
    for r in format32(sectors, 0, 1, None).unwrap().regions() {
        if let Region::Bytes { at, data } = r {
            img[at as usize..at as usize + data.len()].copy_from_slice(&data);
        }
    }
    let mut place = Fat(Volume::open(img).unwrap());
    place.create(name, original).unwrap();
    place
        .create(&format!(".faraday-{name}.part"), part)
        .unwrap();
    place.0.flush().unwrap();
    place.0.into_disk()
}

fn u32_at(img: &[u8], at: usize) -> usize {
    u32::from_le_bytes(img[at..at + 4].try_into().unwrap()) as usize
}

/// Where the short entry of the `n`th file is in the root (in the order
/// they were made), and its first cluster.
fn entry_of(img: &[u8], n: usize) -> (usize, usize) {
    let mut seen = 0;
    let (spc, reserved) = (img[13] as usize, img[14] as usize | (img[15] as usize) << 8);
    let (nfats, fatsz, root) = (img[16] as usize, u32_at(img, 36), u32_at(img, 44));
    let at = (reserved + nfats * fatsz + (root - 2) * spc) * 512;
    for i in 0..spc * 512 / 32 {
        let e = at + i * 32;
        if img[e + 11] == 0x20 && img[e] != 0xE5 && img[e] != 0 {
            seen += 1;
            if seen != n + 1 {
                continue;
            }
            let hi = img[e + 20] as usize | (img[e + 21] as usize) << 8;
            let lo = img[e + 26] as usize | (img[e + 27] as usize) << 8;
            return (e, hi << 16 | lo);
        }
    }
    panic!("no entry");
}

/// Invariant: A visit after a delete torn after its clusters were freed makes the whole part file the vault under its name.
/// Regression: The part file goes whenever an original of its name is listed, though the original no longer reads.
/// Owner: domain
#[test]
fn a_kept_entry_whose_clusters_were_freed_does_not_cost_the_whole_part_file() {
    let mut img = stick(&vault(1), &vault(2));
    // The torn delete: the chain is freed, the directory entry is not.
    let reserved = img[14] as usize | (img[15] as usize) << 8;
    let (_, mut c) = entry_of(&img, 0);
    while (2..0x0FFF_FFF8).contains(&c) {
        let at = reserved * 512 + c * 4;
        let next = u32_at(&img, at) & 0x0FFF_FFFF;
        img[at..at + 4].copy_from_slice(&0u32.to_le_bytes());
        c = next;
    }
    let mut place = Fat(Volume::open(img).unwrap());
    finish_vault_writes(&mut place);
    // The broken original is gone and the part is the vault, under its
    // name.
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), vault(2));
    assert!(place.read(PART, u64::MAX).is_err());
    let names: Vec<Text> = place.files().unwrap().into_iter().map(|f| f.0).collect();
    assert_eq!(names, ["mine.kdbx"]);
}

/// Invariant: An original whose chain no longer ends where its size says is replaced by its whole part file on the next visit.
/// Regression: The original is kept because its bytes still read, though a torn delete freed its last cluster for the next file.
/// Owner: domain
#[test]
fn an_original_whose_last_cluster_was_freed_keeps_the_part_file() {
    let mut img = stick(&vault(1), &vault(2));
    // A torn delete that reached only the FAT sector of the last
    // cluster: the chain still reads, but does not end.
    let reserved = img[14] as usize | (img[15] as usize) << 8;
    let (_, mut c) = entry_of(&img, 0);
    let mut last = c;
    while (2..0x0FFF_FFF8).contains(&c) {
        last = c;
        c = u32_at(&img, reserved * 512 + c * 4) & 0x0FFF_FFFF;
    }
    let at = reserved * 512 + last * 4;
    img[at..at + 4].copy_from_slice(&0u32.to_le_bytes());
    let mut place = Fat(Volume::open(img).unwrap());
    finish_vault_writes(&mut place);
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), vault(2));
}

/// Invariant: A whole part file beside a whole original of other bytes is kept under the original's first free name.
/// Regression: Either copy is dropped, though either may be the newer seal.
/// Owner: domain
#[test]
fn a_whole_part_file_beside_a_whole_original_is_kept_under_a_free_name() {
    let mut place = Fat(Volume::open(stick(&vault(1), &vault(2))).unwrap());
    finish_vault_writes(&mut place);
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), vault(1));
    assert_eq!(place.read("mine-2.kdbx", u64::MAX).unwrap(), vault(2));
    assert!(place.read(PART, u64::MAX).is_err());
}

/// Invariant: A part file that is not a whole vault is removed and its original kept as it was.
/// Regression: A torn part file is renamed over or beside the original as though it were a vault.
/// Owner: domain
#[test]
fn a_part_file_that_is_not_whole_beside_its_original_is_removed() {
    let mut torn = vault(2);
    torn.truncate(torn.len() - 100);
    let mut place = Fat(Volume::open(stick(&vault(1), &torn)).unwrap());
    finish_vault_writes(&mut place);
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), vault(1));
    let names: Vec<Text> = place.files().unwrap().into_iter().map(|f| f.0).collect();
    assert_eq!(names, ["mine.kdbx"]);
}

/// Invariant: Wiping one of two names a torn rename left on one chain leaves the other name's bytes readable.
/// Regression: A wipe zeros a chain another name still holds.
/// Owner: domain
#[test]
fn wiping_one_of_two_names_on_a_chain_leaves_the_other_readable() {
    let mut img = stick(&vault(1), &vault(2));
    let (part, first) = entry_of(&img, 1);
    let (orig, _) = entry_of(&img, 0);
    let src = img[part + 20..part + 22].to_vec();
    img[orig + 20..orig + 22].copy_from_slice(&src);
    img[orig + 26..orig + 28].copy_from_slice(&(first as u16).to_le_bytes());
    let mut place = Fat(Volume::open(img).unwrap());
    place.wipe(PART).unwrap();
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), vault(2));
}

/// Invariant: A vault the stick held under a device's name takes that name back after a write-back cut before its rename.
/// Regression: The app's rule for a new name decides the name a part file takes back, so con.kdbx's part file is removed.
/// Owner: domain
#[test]
fn a_vault_named_as_a_device_is_not_lost_to_a_cut_before_the_rename() {
    let img = stick_named("con.kdbx", &vault(1), &vault(2));
    let mut place = Fat(Volume::open(img).unwrap());
    // Cut after the original was removed, before the rename.
    place.remove("con.kdbx").unwrap();
    finish_vault_writes(&mut place);
    let names: Vec<Text> = place.files().unwrap().into_iter().map(|f| f.0).collect();
    assert_eq!(names, ["con.kdbx"]);
    assert_eq!(place.read("con.kdbx", u64::MAX).unwrap(), vault(2));
}

/// Invariant: After a torn rename left the original's name on the part file's chain, the visit removes only the part's name and the vault survives the next write.
/// Regression: Removing the part file frees the chain the original's name now points at.
/// Owner: domain
#[test]
fn two_names_on_one_chain_leave_the_vault_whole_after_another_file_is_written() {
    let mut img = stick(&vault(1), &vault(2));
    // The torn rename: the original's entry points at the part's chain.
    let (part, first) = entry_of(&img, 1);
    let (orig, _) = entry_of(&img, 0);
    let src = img[part + 20..part + 22].to_vec();
    img[orig + 20..orig + 22].copy_from_slice(&src);
    img[orig + 26..orig + 28].copy_from_slice(&(first as u16).to_le_bytes());
    let mut place = Fat(Volume::open(img).unwrap());
    finish_vault_writes(&mut place);
    let names: Vec<Text> = place.files().unwrap().into_iter().map(|f| f.0).collect();
    assert_eq!(names, ["mine.kdbx"]);
    place.create("other.bin", &[7u8; 70_000]).unwrap();
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), vault(2));
}

/// Invariant: A write-back retried after a pull that left the original and a kept copy of the new seal ends with one file, under the original's name, holding the new seal.
/// Regression: The retry refuses two copies of the vault, or writes the seal a third time beside them.
/// Owner: domain
/// A write-back retried after a pull left the original and a second file
/// of exactly the sealed bytes ends with the seal under the original name
/// and no second copy.
#[test]
fn a_write_back_retried_after_a_pull_leaves_one_file_with_the_new_seal() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick(&old, &new)).unwrap());
    finish_vault_writes(&mut place);
    let copies = [faraday_crypto::sha256(&old), faraday_crypto::sha256(&new)];
    let done = write_vault_over(
        &compute(),
        &mut place,
        "mine.kdbx",
        &new,
        &copies,
        true,
        false,
        OnTaken::Ask,
    );
    assert_eq!(done.unwrap(), "mine.kdbx");
    let names: Vec<Text> = place.files().unwrap().into_iter().map(|f| f.0).collect();
    assert_eq!(names, ["mine.kdbx"]);
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), new);
}

/// Invariant: A retry that finds the new seal already under the vault's name writes nothing and leaves an older copy the person kept.
/// Regression: The retry takes the person's backup copy for a cut write-back's duplicate and removes it.
/// Owner: domain
/// A retry that finds the seal already under the vault's name and an
/// older copy the person kept beside it writes nothing: both stay.
#[test]
fn a_retry_with_the_seal_under_the_vaults_name_leaves_the_backup_copy_alone() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick(&new, &old)).unwrap());
    place.remove(PART).unwrap();
    place.create("mine-old.kdbx", &old).unwrap();
    let copies = [faraday_crypto::sha256(&old), faraday_crypto::sha256(&new)];
    let done = write_vault_over(
        &compute(),
        &mut place,
        "mine.kdbx",
        &new,
        &copies,
        true,
        false,
        OnTaken::Ask,
    );
    assert_eq!(done.unwrap(), "mine.kdbx");
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), new);
    assert_eq!(place.read("mine-old.kdbx", u64::MAX).unwrap(), old);
}

/// Invariant: A pull during the rename of a kept copy to its free name leaves the two names and a vault that survives the next write.
/// Regression: The visit renames the part file again beside its twin, or frees the chain the twin holds.
/// Owner: domain
/// A pull during the rename of the part file to its free name leaves
/// both names on one chain: the first write after it does not spoil
/// either.
#[test]
fn a_cut_during_the_rename_of_a_waiting_copy_leaves_no_third_name() {
    let mut place = Fat(Volume::open(stick(&vault(1), &vault(2))).unwrap());
    place.create("mine-2.kdbx", &[1]).unwrap();
    place.0.flush().unwrap();
    let mut img = place.0.into_disk();
    // The torn rename: mine-2.kdbx's entry points at the part's chain.
    let (part, first) = entry_of(&img, 1);
    let (twin, _) = entry_of(&img, 2);
    let src = img[part + 20..part + 22].to_vec();
    img[twin + 20..twin + 22].copy_from_slice(&src);
    img[twin + 26..twin + 28].copy_from_slice(&(first as u16).to_le_bytes());
    let size = img[part + 28..part + 32].to_vec();
    img[twin + 28..twin + 32].copy_from_slice(&size);
    let mut place = Fat(Volume::open(img).unwrap());
    finish_vault_writes(&mut place);
    let mut names: Vec<Text> = place.files().unwrap().into_iter().map(|f| f.0).collect();
    names.sort();
    assert_eq!(names, ["mine-2.kdbx", "mine.kdbx"]);
    place.create("other.bin", &[7u8; 70_000]).unwrap();
    assert_eq!(place.read("mine-2.kdbx", u64::MAX).unwrap(), vault(2));
}

fn retry(place: &mut Fat<Vec<u8>>, name: &str, new: &[u8], renamed: bool) -> Text {
    let copies = [
        faraday_crypto::sha256(&vault(1)),
        faraday_crypto::sha256(new),
    ];
    write_vault_over(
        &compute(),
        place,
        name,
        new,
        &copies,
        true,
        renamed,
        OnTaken::Ask,
    )
    .unwrap()
}

fn names_of(place: &mut Fat<Vec<u8>>) -> Vec<Text> {
    let mut names: Vec<Text> = place.files().unwrap().into_iter().map(|f| f.0).collect();
    names.sort();
    names
}

/// Invariant: A retry under the vault's old name after the file was renamed on the stick keeps the stick's name and the person's backup copy.
/// Regression: The retry renames the vault back to the session's name or removes the backup copy.
/// Owner: domain
/// The vault was renamed on the stick and the write-back cut after the
/// rename: the retry from a session that still knows the old name leaves
/// the person's backup copy and the file's name as they are.
#[test]
fn a_retry_under_the_old_name_keeps_the_renamed_file_and_the_backup_copy() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick_named("family.kdbx", &new, &old)).unwrap());
    place.remove(".faraday-family.kdbx.part").unwrap();
    place.create("family-old.kdbx", &old).unwrap();
    assert_eq!(retry(&mut place, "mine.kdbx", &new, false), "family.kdbx");
    assert_eq!(names_of(&mut place), ["family-old.kdbx", "family.kdbx"]);
    assert_eq!(place.read("family-old.kdbx", u64::MAX).unwrap(), old);
    assert_eq!(place.read("family.kdbx", u64::MAX).unwrap(), new);
}

/// Invariant: A retry of a write renamed For the stick gives the vault the asked name and keeps the person's backup copy.
/// Regression: The retry keeps the stick's old name, or removes the backup copy as a duplicate.
/// Owner: domain
/// A write renamed to a new name, cut after the original went and before
/// the rename: the retry gives the vault the new name and leaves the
/// backup copy alone.
#[test]
fn a_retry_of_a_renamed_write_names_the_vault_and_keeps_the_backup_copy() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick(&old, &new)).unwrap());
    place.remove("mine.kdbx").unwrap();
    place.create("mine-old.kdbx", &old).unwrap();
    finish_vault_writes(&mut place);
    assert_eq!(retry(&mut place, "ours.kdbx", &new, true), "ours.kdbx");
    assert_eq!(names_of(&mut place), ["mine-old.kdbx", "ours.kdbx"]);
    assert_eq!(place.read("mine-old.kdbx", u64::MAX).unwrap(), old);
    assert_eq!(place.read("ours.kdbx", u64::MAX).unwrap(), new);
}

/// Invariant: A whole part file that found no free name stays hidden and refuses the next write-back rather than be written over.
/// Regression: The next write-back removes the waiting part file to write its own, losing a copy that may be the newer.
/// Owner: domain
/// A whole part file that could not take a name is not deleted by the
/// next write-back: the write-back is refused.
#[test]
fn a_whole_copy_waiting_without_a_free_name_is_not_deleted_by_a_write_back() {
    let (old, waiting, new) = (vault(1), vault(2), vault(3));
    let mut place = Fat(Volume::open(stick(&old, &waiting)).unwrap());
    place.create("mine-2.kdbx", &vault(4)).unwrap();
    for n in 3..100 {
        place.create(&format!("mine-{n}.kdbx"), &[1]).unwrap();
    }
    let copies = [faraday_crypto::sha256(&old)];
    let done = write_vault_over(
        &compute(),
        &mut place,
        "mine.kdbx",
        &new,
        &copies,
        true,
        false,
        OnTaken::Ask,
    );
    assert!(done.is_err());
    assert_eq!(place.read(PART, u64::MAX).unwrap(), waiting);
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), old);
}

/// The chain of the `n`th file's clusters, from the first copy of the FAT.
fn chain_of(img: &[u8], n: usize) -> Vec<usize> {
    let reserved = img[14] as usize | (img[15] as usize) << 8;
    let (_, mut c) = entry_of(img, n);
    let mut out = Vec::new();
    while (2..0x0FFF_FFF8).contains(&c) {
        out.push(c);
        c = u32_at(img, reserved * 512 + c * 4) & 0x0FFF_FFFF;
    }
    out
}

/// The original's chain runs on into the part file's clusters, as after
/// a torn delete freed its last cluster and a file took it.
fn cross_linked() -> Vec<u8> {
    let mut img = stick(&vault(1), &vault(2));
    let reserved = img[14] as usize | (img[15] as usize) << 8;
    let last = *chain_of(&img, 0).last().unwrap();
    let first = chain_of(&img, 1)[0];
    let at = reserved * 512 + last * 4;
    img[at..at + 4].copy_from_slice(&(first as u32).to_le_bytes());
    img
}

/// Invariant: Discarding an original whose chain runs on into a file in a folder frees none of that file's clusters.
/// Regression: A discard frees every cluster of the chain, as a plain delete does.
/// Owner: domain
#[test]
fn discarding_an_original_whose_chain_runs_into_a_file_in_a_folder_leaves_that_file() {
    let mut img = cross_linked();
    let theirs = chain_of(&img, 1);
    // That file's entry is not in the root: it is in a folder.
    let (mut e, _) = entry_of(&img, 1);
    img[e] = 0xE5;
    while e >= 32 && img[e - 32 + 11] == 0x0F {
        e -= 32;
        img[e] = 0xE5;
    }
    let mut v = Volume::open(img).unwrap();
    v.discard("mine.kdbx").unwrap();
    v.flush().unwrap();
    let img = v.into_disk();
    let reserved = img[14] as usize | (img[15] as usize) << 8;
    for c in theirs {
        assert_ne!(u32_at(&img, reserved * 512 + c * 4), 0, "cluster {c} freed");
    }
}

/// Invariant: Wiping a name whose chain runs on through another file's clusters leaves that file whole.
/// Regression: A wipe zeros the whole chain it walks, past the file's own size.
/// Owner: domain
#[test]
fn wiping_a_name_whose_chain_runs_through_another_file_leaves_that_file_whole() {
    let img = cross_linked();
    let mut place = Fat(Volume::open(img).unwrap());
    place.wipe("mine.kdbx").unwrap();
    assert_eq!(place.read(PART, u64::MAX).unwrap(), vault(2));
}

/// A stick whose medium misses the writes inside `lost`, while its cache
/// (what `read_at` answers) takes them all: a controller that drops
/// writes, or wraps them onto other blocks.
struct Lossy {
    cache: Vec<u8>,
    medium: Vec<u8>,
    lost: std::ops::Range<usize>,
}

impl Disk for Lossy {
    fn size(&self) -> u64 {
        self.cache.len() as u64
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Result<(), faraday_fat::Error> {
        self.cache.read_at(at, buf)
    }
    fn write_at(&mut self, at: u64, buf: &[u8]) -> Result<(), faraday_fat::Error> {
        self.cache.write_at(at, buf)?;
        let (s, e) = (at as usize, at as usize + buf.len());
        if !(self.lost.start <= s && e <= self.lost.end) {
            self.medium.write_at(at, buf)?;
        }
        Ok(())
    }
    fn read_back(&mut self, at: u64, buf: &mut [u8]) -> Result<(), faraday_fat::Error> {
        self.medium.read_at(at, buf)
    }
}

pub(crate) fn blank_stick(sectors: u64) -> Vec<u8> {
    let mut img = vec![0u8; sectors as usize * 512];
    for r in format32(sectors, 0, 1, None).unwrap().regions() {
        if let Region::Bytes { at, data } = r {
            img[at as usize..at as usize + data.len()].copy_from_slice(&data);
        }
    }
    img
}

/// Writes over `notes.txt` on a stick that loses the writes in the range
/// `lost` of the image; the range is found from the boot sector.
fn replace_losing(
    len: usize,
    lost: impl Fn(&[u8]) -> std::ops::Range<usize>,
) -> (Result<Text, faraday_files::Failed>, Vec<u8>) {
    let mut img = blank_stick(70_000);
    let mut v = Volume::open(img.clone()).unwrap();
    v.create("notes.txt", b"old").unwrap();
    v.flush().unwrap();
    img = v.into_disk();
    let lost = lost(&img);
    let disk = Lossy {
        cache: img.clone(),
        medium: img,
        lost,
    };
    let mut place = Fat(Volume::open(disk).unwrap());
    let r = write_replacing(&mut place, "notes.txt", &vec![7u8; len]);
    let disk = place.0.into_disk();
    (r, disk.medium)
}

/// Invariant: A stick that drops its FAT writes fails a replacing write's read-back and keeps the old file.
/// Regression: The read-back reads the FAT from the cache the write filled, not from the medium.
/// Owner: domain
#[test]
fn a_stick_that_drops_the_fat_writes_fails_the_check_and_keeps_the_old_file() {
    let (r, medium) = replace_losing(5000, |img| {
        let reserved = img[14] as usize | (img[15] as usize) << 8;
        reserved * 512..(reserved + u32_at(img, 36) * img[16] as usize) * 512
    });
    assert!(r.is_err());
    let mut place = Fat(Volume::open(medium).unwrap());
    assert_eq!(place.read("notes.txt", u64::MAX).unwrap(), b"old");
}

/// Invariant: A stick that drops its directory writes fails a replacing write's read-back and keeps the old file.
/// Regression: The read-back takes the file's entry from the cache the write filled, not from the medium.
/// Owner: domain
#[test]
fn a_stick_that_drops_the_directory_writes_fails_the_check_and_keeps_the_old_file() {
    let (r, medium) = replace_losing(5000, |img| {
        let (spc, reserved) = (img[13] as usize, img[14] as usize | (img[15] as usize) << 8);
        let (nfats, fatsz, root) = (img[16] as usize, u32_at(img, 36), u32_at(img, 44));
        let at = (reserved + nfats * fatsz + (root - 2) * spc) * 512;
        at..at + spc * 512
    });
    assert!(r.is_err());
    let mut place = Fat(Volume::open(medium).unwrap());
    assert_eq!(place.read("notes.txt", u64::MAX).unwrap(), b"old");
}

/// Invariant: A stick that drops the FAT write of a one-cluster file fails the read-back and keeps the old file.
/// Regression: The read-back checks the FAT only for a file of more than one cluster.
/// Owner: domain
#[test]
fn a_stick_that_drops_the_fat_write_of_a_one_cluster_vault_fails_the_check_and_keeps_the_old_file()
{
    let (r, medium) = replace_losing(300, |img| {
        let reserved = img[14] as usize | (img[15] as usize) << 8;
        reserved * 512..(reserved + u32_at(img, 36) * img[16] as usize) * 512
    });
    assert!(r.is_err());
    let mut place = Fat(Volume::open(medium).unwrap());
    assert_eq!(place.read("notes.txt", u64::MAX).unwrap(), b"old");
}

/// A stick with `MINE.KDBX` and a file `INNER.BIN` in the folder `SUB`,
/// each one cluster, the name `MINE.KDBX` on the very cluster of
/// `INNER.BIN`: a chain of the right length that the root does not show
/// another file on.
fn name_on_a_file_in_a_folder() -> Vec<u8> {
    let mut img = blank_stick(70_000);
    let mut v = Volume::open(img.clone()).unwrap();
    v.create("MINE.KDBX", &[1u8; 300]).unwrap();
    v.create("INNER.BIN", &[2u8; 100]).unwrap();
    v.create("SUB", &[0u8; 512]).unwrap();
    v.flush().unwrap();
    img = v.into_disk();
    let (spc, reserved) = (img[13] as usize, img[14] as usize | (img[15] as usize) << 8);
    let (nfats, fatsz, root) = (img[16] as usize, u32_at(&img, 36), u32_at(&img, 44));
    let data = (reserved + nfats * fatsz) * 512;
    let cluster_at = |c: usize| data + (c - 2) * spc * 512;
    let (mine, _) = entry_of(&img, 0);
    let (inner, x) = entry_of(&img, 1);
    let (sub, d) = entry_of(&img, 2);
    assert_eq!(root, 2);
    // INNER.BIN's entry moves into the folder's cluster.
    let moved = img[inner..inner + 32].to_vec();
    img[cluster_at(d)..cluster_at(d) + spc * 512].fill(0);
    img[cluster_at(d)..cluster_at(d) + 32].copy_from_slice(&moved);
    img[inner] = 0xE5;
    // SUB becomes a folder.
    img[sub + 11] = 0x10;
    img[sub + 28..sub + 32].fill(0);
    // MINE.KDBX starts at INNER.BIN's cluster.
    img[mine + 20..mine + 22].copy_from_slice(&((x >> 16) as u16).to_le_bytes());
    img[mine + 26..mine + 28].copy_from_slice(&(x as u16).to_le_bytes());
    img
}

/// Invariant: Wiping a name that points at a file in a folder leaves that file whole.
/// Regression: A wipe checks only the root for another file on its clusters.
/// Owner: domain
#[test]
fn wiping_a_name_on_a_file_in_a_folder_leaves_that_file_whole() {
    let mut v = Volume::open(name_on_a_file_in_a_folder()).unwrap();
    v.wipe("MINE.KDBX").unwrap();
    assert_eq!(
        v.read_in(&["SUB", "INNER.BIN"], u32::MAX).unwrap(),
        [2u8; 100]
    );
}

/// Invariant: Discarding a name that points at a file in a folder leaves that file's cluster held, so the next write does not take it.
/// Regression: A discard checks only the root for another file on the clusters it frees.
/// Owner: domain
#[test]
fn discarding_a_name_on_a_file_in_a_folder_leaves_that_file_whole() {
    let mut v = Volume::open(name_on_a_file_in_a_folder()).unwrap();
    v.discard("MINE.KDBX").unwrap();
    // Something written after it takes a free cluster, as the next
    // computer would.
    v.create("NEXT.BIN", &[9u8; 100]).unwrap();
    assert_eq!(
        v.read_in(&["SUB", "INNER.BIN"], u32::MAX).unwrap(),
        [2u8; 100]
    );
}

/// Sets the FAT entry of cluster `c` in every copy of the FAT.
fn set_fat(img: &mut [u8], c: usize, v: u32) {
    let reserved = img[14] as usize | (img[15] as usize) << 8;
    let (nfats, fatsz) = (img[16] as usize, u32_at(img, 36));
    for k in 0..nfats {
        let at = (reserved + k * fatsz) * 512 + c * 4;
        img[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
}

/// Where the clusters start and how many bytes one has.
fn data_of(img: &[u8]) -> (usize, usize) {
    let (spc, reserved) = (img[13] as usize, img[14] as usize | (img[15] as usize) << 8);
    let (nfats, fatsz) = (img[16] as usize, u32_at(img, 36));
    ((reserved + nfats * fatsz) * 512, spc * 512)
}

/// Invariant: A wipe that cannot tell what another file's chain holds removes only the name and zeros nothing.
/// Regression: A chain that cannot be followed is taken as holding nothing, and the shared clusters are zeroed.
/// Owner: domain
#[test]
fn a_wipe_that_cannot_walk_every_folder_removes_only_the_name_and_leaves_the_bytes() {
    let mut img = blank_stick(70_000);
    let mut v = Volume::open(img).unwrap();
    v.create("MINE.KDBX", &[0x5Au8; 300]).unwrap();
    v.create("OTHER.BIN", &[2u8; 100]).unwrap();
    v.flush().unwrap();
    img = v.into_disk();
    // OTHER.BIN starts at a cluster outside the volume: what follows
    // from it cannot be told.
    let (other, _) = entry_of(&img, 1);
    img[other + 20..other + 22].copy_from_slice(&0x0FFFu16.to_le_bytes());
    img[other + 26..other + 28].copy_from_slice(&0xFFF0u16.to_le_bytes());
    let mut v = Volume::open(img).unwrap();
    assert_eq!(v.wipe("MINE.KDBX").unwrap(), Wiped::NameOnly);
    let img = v.into_disk();
    assert!(img.windows(300).any(|w| w == [0x5Au8; 300]));
}

/// Invariant: A wipe of a file no other file shares clusters with zeros its bytes.
/// Regression: The wipe removes only the name of every file.
/// Owner: domain
#[test]
fn a_wipe_of_a_file_alone_on_its_clusters_zeros_them() {
    let mut img = blank_stick(70_000);
    let mut v = Volume::open(std::mem::take(&mut img)).unwrap();
    v.create("MINE.KDBX", &[0x5Au8; 300]).unwrap();
    assert_eq!(v.wipe("MINE.KDBX").unwrap(), Wiped::Zeroed);
    assert!(!v.into_disk().windows(300).any(|w| w == [0x5Au8; 300]));
}

/// Invariant: A wipe beside a folder whose chain loops or runs longer than a root may ends and removes only the name.
/// Regression: The walk of the folders follows a looping or endless chain, or zeros clusters it could not prove free.
/// Owner: domain
#[test]
fn a_wipe_with_a_folder_that_loops_or_runs_longer_than_a_root_ends_with_only_the_name_removed() {
    for long in [false, true] {
        let mut img = blank_stick(70_000);
        let mut v = Volume::open(img).unwrap();
        v.create("MINE.KDBX", &[0x5Au8; 300]).unwrap();
        v.create("SUB", &[0u8; 512]).unwrap();
        v.flush().unwrap();
        img = v.into_disk();
        let (data, cb) = data_of(&img);
        let (sub, d) = entry_of(&img, 1);
        img[sub + 11] = 0x10;
        img[sub + 28..sub + 32].fill(0);
        let at = data + (d - 2) * cb;
        img[at..at + cb].fill(0);
        if long {
            // A chain of more clusters than a root directory may have,
            // through clusters nothing else holds.
            let n = 2 * 1024 * 1024 / cb + 1;
            for k in 0..n {
                let next = if k + 1 == n {
                    0x0FFF_FFFF
                } else {
                    (d + 1000 + k + 1) as u32
                };
                set_fat(&mut img, if k == 0 { d } else { d + 1000 + k }, next);
            }
            set_fat(&mut img, d, (d + 1001) as u32);
        } else {
            // A folder whose chain runs back into itself, its cluster
            // holding a thousand entries of itself.
            set_fat(&mut img, d, d as u32);
            let own = img[sub..sub + 32].to_vec();
            for i in 0..cb / 32 {
                img[at + i * 32..at + i * 32 + 32].copy_from_slice(&own);
            }
        }
        let mut v = Volume::open(img).unwrap();
        assert_eq!(
            v.wipe("MINE.KDBX").unwrap(),
            Wiped::NameOnly,
            "long: {long}"
        );
        assert!(v.into_disk().windows(300).any(|w| w == [0x5Au8; 300]));
    }
}

/// Invariant: A vault written back over an original whose chain runs on into a file in a folder leaves that file whole.
/// Regression: Removing the original frees every cluster of its chain, and the next write takes the other file's.
/// Owner: domain
#[test]
fn a_vault_write_over_a_name_whose_chain_runs_into_another_file_leaves_that_file_whole() {
    let old = vault_of(1, 256);
    let mut img = blank_stick(70_000);
    let mut v = Volume::open(img).unwrap();
    v.create("MINE.KDBX", &old).unwrap();
    v.create("INNER.BIN", &[2u8; 100]).unwrap();
    v.create("SUB", &[0u8; 512]).unwrap();
    v.flush().unwrap();
    img = v.into_disk();
    let (data, cb) = data_of(&img);
    assert!(old.len() <= cb);
    let (inner, x) = entry_of(&img, 1);
    let (mine, m) = entry_of(&img, 0);
    let (sub, d) = entry_of(&img, 2);
    // INNER.BIN's entry moves into the folder SUB.
    let moved = img[inner..inner + 32].to_vec();
    img[data + (d - 2) * cb..data + (d - 1) * cb].fill(0);
    img[data + (d - 2) * cb..data + (d - 2) * cb + 32].copy_from_slice(&moved);
    img[inner] = 0xE5;
    img[sub + 11] = 0x10;
    img[sub + 28..sub + 32].fill(0);
    // The vault's one cluster is followed in the FAT by INNER.BIN's.
    let _ = mine;
    set_fat(&mut img, m, x as u32);
    let mut place = Fat(Volume::open(img).unwrap());
    let new = vault_of(1, 250);
    let copy = faraday_crypto::sha256(&old);
    write_vault_over(
        &compute(),
        &mut place,
        "MINE.KDBX",
        &new,
        &[copy],
        true,
        false,
        OnTaken::Ask,
    )
    .unwrap();
    assert_eq!(place.read("MINE.KDBX", u64::MAX).unwrap(), new);
    // What is written next takes the clusters the write freed.
    place.create("NEXT.BIN", &vec![9u8; cb * 3]).unwrap();
    assert_eq!(
        place.0.read_in(&["SUB", "INNER.BIN"], u32::MAX).unwrap(),
        [2u8; 100]
    );
}

/// A write-back over an exact-length one-cluster original whose cluster is
/// also another file's (`inner`: a file in a folder, or the second cluster
/// of the root) leaves that file whole.
fn write_back_over_shared(first: bool) {
    let old = vault_of(1, 256);
    let mut img = blank_stick(70_000);
    let mut v = Volume::open(img).unwrap();
    v.create("MINE.KDBX", &old).unwrap();
    v.create("INNER.BIN", &[2u8; 100]).unwrap();
    v.create("SUB", &[0u8; 512]).unwrap();
    v.flush().unwrap();
    img = v.into_disk();
    let (data, cb) = data_of(&img);
    let (inner, x) = entry_of(&img, 1);
    let (mine, _) = entry_of(&img, 0);
    let (sub, d) = entry_of(&img, 2);
    let target = if first {
        // INNER.BIN's entry moves into the folder SUB.
        let moved = img[inner..inner + 32].to_vec();
        img[data + (d - 2) * cb..data + (d - 1) * cb].fill(0);
        img[data + (d - 2) * cb..data + (d - 2) * cb + 32].copy_from_slice(&moved);
        img[inner] = 0xE5;
        img[sub + 11] = 0x10;
        img[sub + 28..sub + 32].fill(0);
        // Both files' bytes are what is in the cluster they share.
        img[data + (x - 2) * cb..data + (x - 2) * cb + old.len()].copy_from_slice(&old);
        x
    } else {
        // The root's first cluster is full, its free slots deleted entries
        // and not an end marker, so its chain goes on to a second cluster,
        // MINE.KDBX's own.
        for slot in img[data..data + cb].chunks_exact_mut(32).skip(3) {
            slot.fill(0x41);
            slot[0] = 0xE5;
            slot[11] = 0x20;
        }
        let (_, m) = entry_of(&img, 0);
        set_fat(&mut img, 2, m as u32);
        set_fat(&mut img, m, 0x0FFF_FFFF);
        m
    };
    // The vault's one cluster is `target`.
    img[mine + 20..mine + 22].copy_from_slice(&((target >> 16) as u16).to_le_bytes());
    img[mine + 26..mine + 28].copy_from_slice(&(target as u16).to_le_bytes());
    let mut place = Fat(Volume::open(img).unwrap());
    let new = vault_of(1, 250);
    let copy = faraday_crypto::sha256(&old);
    let done = write_vault_over(
        &compute(),
        &mut place,
        "MINE.KDBX",
        &new,
        &[copy],
        true,
        false,
        OnTaken::Ask,
    );
    done.unwrap();
    assert_eq!(place.read("MINE.KDBX", u64::MAX).unwrap(), new);
    place.create("NEXT.BIN", &vec![9u8; cb * 3]).unwrap();
    if first {
        assert_eq!(
            place.0.read_in(&["SUB", "INNER.BIN"], u32::MAX).unwrap(),
            old[..100]
        );
    } else {
        // The root's second cluster is as it was, and the root lists.
        let img = place.0.into_disk();
        let at = data + (target - 2) * cb;
        assert_eq!(img[at..at + old.len()], old[..]);
        let mut v = Volume::open(img).unwrap();
        assert!(v.list().unwrap().iter().any(|e| e.name == "INNER.BIN"));
    }
}

/// Invariant: A write-back over an original whose one cluster is also a folder's file leaves that file whole.
/// Regression: Removing an original of exactly one cluster frees it though a file in a folder holds it.
/// Owner: domain
#[test]
fn a_write_back_over_an_original_on_a_folders_file_cluster_leaves_that_file_whole() {
    write_back_over_shared(true);
}

/// Invariant: A write-back over an original whose one cluster is also the root's second cluster leaves the root whole.
/// Regression: Removing an original of exactly one cluster frees it though the root's chain runs through it.
/// Owner: domain
#[test]
fn a_write_back_over_an_original_on_the_roots_second_cluster_leaves_the_root_whole() {
    write_back_over_shared(false);
}

/// Invariant: A wipe of a file whose chain runs far past its size and loops removes only the name.
/// Regression: The wipe zeros the chain it walks, or walks a looping chain without end.
/// Owner: domain
#[test]
fn a_wipe_of_a_file_whose_chain_is_far_longer_than_its_size_and_loops_removes_only_the_name() {
    let mut img = blank_stick(70_000);
    let mut v = Volume::open(img).unwrap();
    v.create("MINE.KDBX", &[0x5Au8; 300]).unwrap();
    v.flush().unwrap();
    img = v.into_disk();
    let (_, m) = entry_of(&img, 0);
    // A chain of 5,000 clusters for 300 bytes.
    for k in 0..5000 {
        let c = if k == 0 { m } else { m + 100 + k };
        // The end of it runs back to its start.
        let next = if k == 4999 {
            m as u32
        } else {
            (m + 101 + k) as u32
        };
        set_fat(&mut img, c, next);
    }
    let mut v = Volume::open(img).unwrap();
    assert_eq!(v.wipe("MINE.KDBX").unwrap(), Wiped::NameOnly);
    assert!(v.into_disk().windows(300).any(|w| w == [0x5Au8; 300]));
}

/// A disk that counts its reads.
struct Counting(Vec<u8>, std::rc::Rc<std::cell::Cell<usize>>);

impl Disk for Counting {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), faraday_fat::Error> {
        self.1.set(self.1.get() + 1);
        self.0.read_at(offset, buf)
    }
    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), faraday_fat::Error> {
        self.0.write_at(offset, buf)
    }
}

/// Invariant: A visit that judges an original beside a part file stops walking its chain a little past the file's size.
/// Regression: Whether a chain ends where its size says is found by walking it to its end, thousands of clusters on.
/// Owner: domain
#[test]
fn a_visit_beside_a_part_does_not_walk_an_original_chain_far_past_its_size() {
    let mut img = stick(&vault(1), &vault(2));
    let last = *chain_of(&img, 0).last().unwrap();
    let top = chain_of(&img, 1).into_iter().max().unwrap().max(last);
    // The original's chain runs on through 20,000 more clusters.
    let run = 20_000;
    set_fat(&mut img, last, (top + 100) as u32);
    for k in 0..run {
        let c = top + 100 + k;
        let next = if k + 1 == run {
            0x0FFF_FFFF
        } else {
            (c + 1) as u32
        };
        set_fat(&mut img, c, next);
    }
    let reads = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut place = Fat(Volume::open(Counting(img, reads.clone())).unwrap());
    let before = reads.get();
    finish_vault_writes(&mut place);
    // The part is the vault under its name, and the walk was not made to
    // the end of the chain.
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), vault(2));
    assert!(
        reads.get() - before < run / 2,
        "{} reads",
        reads.get() - before
    );
}

/// Invariant: A part file whose header sizes reach the end of the address space ends the visit with the vault beside it as it was.
/// Regression: An offset in the walk of a vault's header is added unchecked, so on a 32-bit build it wraps and the walk never ends (main 0b18f538c).
/// Owner: domain
/// A part file planted on a stick whose header fields' sizes reach the
/// end of the address space: the visit that finishes vault writes comes
/// back (it neither hangs nor stops the process) and the vault beside it
/// is left as it was.
#[test]
fn a_part_file_with_header_sizes_that_wrap_does_not_hang_the_visit() {
    let mut part = SIGNATURE.to_vec();
    part.extend_from_slice(&[0, 0, 4, 0]);
    part.push(0);
    part.extend_from_slice(&0xFFFF_FFA0u32.to_le_bytes());
    part.extend_from_slice(&0xFFFF_FFDCu32.to_le_bytes());
    part.resize(400, 0);
    let mut place = Fat(Volume::open(stick(&vault(1), &part)).unwrap());
    finish_vault_writes(&mut place);
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), vault(1));
}

/// A KDBX 4 file with a header as KeePass writes one: the cipher,
/// compression, master seed, IV and KDF parameters, and the end field
/// with its four bytes, then the header's hash and HMAC and a stream of
/// two blocks and the empty block.
fn kdbx4_as_written() -> Vec<u8> {
    let mut v = SIGNATURE.to_vec();
    v.extend_from_slice(&[1, 0, 4, 0]);
    let mut field = |id: u8, data: &[u8]| {
        v.push(id);
        v.extend_from_slice(&(data.len() as u32).to_le_bytes());
        v.extend_from_slice(data);
    };
    field(2, &[0x31; 16]);
    field(3, &1u32.to_le_bytes());
    field(4, &[0x42; 32]);
    field(7, &[0x17; 12]);
    field(11, &[0x5A; 141]);
    field(0, b"\r\n\r\n");
    v.extend_from_slice(&[0x66; 64]);
    for body in [1_048_576usize, 3_000, 0] {
        v.extend_from_slice(&[0x77; 32]);
        v.extend_from_slice(&(body as u32).to_le_bytes());
        v.resize(v.len() + body, 0x88);
    }
    v
}

/// Invariant: A part file whose header is as KeePass writes one takes the vault's name when whole and goes when one byte short.
/// Regression: The walk of a vault's header misreads the end field's length, so a real vault is taken for torn or a torn one for whole.
/// Owner: domain
/// The part file of such a vault whose original is gone takes the
/// vault's name; the same file cut short is not whole, and goes.
#[test]
fn a_part_file_with_a_header_as_keepass_writes_it_takes_the_name_only_when_whole() {
    let whole = kdbx4_as_written();
    for (part, kept) in [
        (whole.clone(), true),
        (whole[..whole.len() - 1].to_vec(), false),
    ] {
        let mut place = Fat(Volume::open(stick(&vault(1), &part)).unwrap());
        place.remove("mine.kdbx").unwrap();
        finish_vault_writes(&mut place);
        let names: Vec<Text> = place.files().unwrap().into_iter().map(|f| f.0).collect();
        if kept {
            assert_eq!(names, ["mine.kdbx"]);
            assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), whole);
        } else {
            assert!(names.is_empty(), "{names:?}");
        }
    }
}

/// Invariant: A cut write-back of a vault whose name has no .kdbx ends, after the visit and a retry, with one copy holding the new seal, and the next write-back is not refused.
/// Regression: The kept part file's .kdbx name is not taken for a free form of the original's, so the retry refuses two copies.
/// Owner: domain
/// A vault found by its contents under a name without `.kdbx`, its
/// write-back cut after the part file was written: the next visit and
/// the retry leave one copy with the new seal, and the next write-back
/// is not refused.
#[test]
fn a_cut_write_back_of_a_vault_not_named_kdbx_ends_with_one_copy_with_the_new_seal() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick_named("family", &old, &new)).unwrap());
    finish_vault_writes(&mut place);
    assert_eq!(names_of(&mut place), ["family", "family.kdbx"]);
    retry(&mut place, "family", &new, false);
    assert_eq!(names_of(&mut place), ["family"]);
    assert_eq!(place.read("family", u64::MAX).unwrap(), new);
    retry(&mut place, "family", &new, false);
}

/// Invariant: A retry cut after it removed the original ends, after the next visit and retry, with one copy under the original's name holding the new seal.
/// Regression: The visit leaves the part file hidden beside the kept copy, or the retry refuses the two copies.
/// Owner: domain
/// The retry itself cut after its remove of the original: the next visit
/// ends with one copy under the original name, holding the new seal.
#[test]
fn a_retry_cut_after_the_original_was_removed_ends_with_one_copy_with_the_new_seal() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick(&old, &new)).unwrap());
    finish_vault_writes(&mut place);
    // The retry wrote its part, then the original went.
    place.create(PART, &new).unwrap();
    place.remove("mine.kdbx").unwrap();
    finish_vault_writes(&mut place);
    retry(&mut place, "mine.kdbx", &new, false);
    assert_eq!(names_of(&mut place), ["mine.kdbx"]);
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), new);
}

/// Invariant: A retry cut after its rename and before it removed the kept copy ends with one copy holding the new seal.
/// Regression: Two files of exactly the new seal are refused as two copies, so the write-back never finishes.
/// Owner: domain
/// The retry cut after its rename and before the duplicate's removal.
#[test]
fn a_retry_cut_after_its_rename_ends_with_one_copy_with_the_new_seal() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick(&old, &new)).unwrap());
    finish_vault_writes(&mut place);
    place.remove("mine.kdbx").unwrap();
    place.create("mine.kdbx", &new).unwrap();
    finish_vault_writes(&mut place);
    retry(&mut place, "mine.kdbx", &new, false);
    assert_eq!(names_of(&mut place), ["mine.kdbx"]);
    assert_eq!(place.read("mine.kdbx", u64::MAX).unwrap(), new);
}

/// Invariant: A renamed retry cut after its rename ends, on the next retry, with one copy under the asked name holding the new seal.
/// Regression: The copy kept is the one under the old name, so the person's new name is lost.
/// Owner: domain
/// A renamed retry (mine.kdbx to ours.kdbx) cut after its rename: the next
/// retry ends with one copy under the asked name with the new seal.
#[test]
fn a_renamed_retry_cut_after_its_rename_ends_with_one_copy_under_the_new_name() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick(&old, &new)).unwrap());
    finish_vault_writes(&mut place);
    assert_eq!(names_of(&mut place), ["mine-2.kdbx", "mine.kdbx"]);
    place.remove("mine.kdbx").unwrap();
    place.create("ours.kdbx", &new).unwrap();
    assert_eq!(retry(&mut place, "ours.kdbx", &new, true), "ours.kdbx");
    assert_eq!(names_of(&mut place), ["ours.kdbx"]);
    assert_eq!(place.read("ours.kdbx", u64::MAX).unwrap(), new);
    retry(&mut place, "ours.kdbx", &new, false);
}

/// Invariant: A renamed retry cut after it removed the original keeps the person's new name on the next retry.
/// Regression: The visit gives the part file the original's name and the retry keeps it, dropping the asked name.
/// Owner: domain
/// The same retry cut after its remove of the original: the person's new
/// name is kept, not dropped.
#[test]
fn a_renamed_retry_cut_after_the_original_was_removed_ends_under_the_new_name() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick(&old, &new)).unwrap());
    finish_vault_writes(&mut place);
    place.create(PART, &new).unwrap();
    place.remove("mine.kdbx").unwrap();
    finish_vault_writes(&mut place);
    assert_eq!(retry(&mut place, "ours.kdbx", &new, true), "ours.kdbx");
    assert_eq!(names_of(&mut place), ["ours.kdbx"]);
    assert_eq!(place.read("ours.kdbx", u64::MAX).unwrap(), new);
    retry(&mut place, "ours.kdbx", &new, false);
}

/// Invariant: A retry of a vault whose name has no .kdbx, cut after it removed the original, leaves the .kdbx copy and no hidden part file.
/// Regression: The part file of a name without .kdbx is left hidden when its target name is taken by a copy of its bytes.
/// Owner: domain
/// A vault `family` whose retry was cut after its remove of `family`: the
/// next visit leaves family.kdbx alone and no hidden part.
#[test]
fn a_retry_of_a_vault_not_named_kdbx_cut_after_its_remove_leaves_no_hidden_copy() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick_named("family", &old, &new)).unwrap());
    finish_vault_writes(&mut place);
    place.create(".faraday-family.part", &new).unwrap();
    place.remove("family").unwrap();
    finish_vault_writes(&mut place);
    assert_eq!(names_of(&mut place), ["family.kdbx"]);
    assert_eq!(place.read("family.kdbx", u64::MAX).unwrap(), new);
}

/// Invariant: A renamed retry torn at its rename beside a kept second copy ends, on the next retry, with one copy under the asked name.
/// Regression: Three files of exactly the new seal are refused as copies of one vault, so the write-back never finishes (main 2ee34b490).
/// Owner: domain
/// A renamed retry (mine.kdbx to ours.kdbx) pulled during its rename, which
/// leaves the part and ours.kdbx on one chain beside the kept second copy:
/// the next retry ends with one copy under the asked name, not refused.
#[test]
fn a_renamed_retry_torn_at_its_rename_beside_a_second_copy_ends_under_the_new_name() {
    let (old, new) = (vault(1), vault(2));
    let mut place = Fat(Volume::open(stick(&old, &new)).unwrap());
    finish_vault_writes(&mut place);
    assert_eq!(names_of(&mut place), ["mine-2.kdbx", "mine.kdbx"]);
    place.create("ours.kdbx", &[1]).unwrap();
    place.create(PART, &new).unwrap();
    place.remove("mine.kdbx").unwrap();
    place.0.flush().unwrap();
    let mut img = place.0.into_disk();
    // The torn rename: ours.kdbx's entry points at the part's chain.
    let (part, first) = entry_of(&img, 2);
    let (ours, _) = entry_of(&img, 0);
    let src = img[part + 20..part + 22].to_vec();
    img[ours + 20..ours + 22].copy_from_slice(&src);
    img[ours + 26..ours + 28].copy_from_slice(&(first as u16).to_le_bytes());
    let size = img[part + 28..part + 32].to_vec();
    img[ours + 28..ours + 32].copy_from_slice(&size);
    let mut place = Fat(Volume::open(img).unwrap());
    assert_eq!(place.read("ours.kdbx", u64::MAX).unwrap(), new);
    assert_eq!(retry(&mut place, "ours.kdbx", &new, true), "ours.kdbx");
    assert_eq!(names_of(&mut place), ["ours.kdbx"]);
    assert_eq!(place.read("ours.kdbx", u64::MAX).unwrap(), new);
}

/// Copies of one vault, the one that would stay having a chain that does not
/// end where its size says: the write is refused and no file is removed.
fn copies_with_an_unsound_keeper(extra: &[&str]) {
    let new = vault(2);
    let mut place = Fat(Volume::open(stick_named("mine.kdbx", &new, &new)).unwrap());
    place.remove(PART).unwrap();
    place.create("mine-2.kdbx", &new).unwrap();
    for n in extra {
        place.create(n, &new).unwrap();
    }
    place.0.flush().unwrap();
    let mut img = place.0.into_disk();
    let reserved = img[14] as usize | (img[15] as usize) << 8;
    let (_, mut c) = entry_of(&img, 0);
    let mut last = c;
    while (2..0x0FFF_FFF8).contains(&c) {
        last = c;
        c = u32_at(&img, reserved * 512 + c * 4) & 0x0FFF_FFFF;
    }
    // The chain runs on past where its size ends, into a free cluster:
    // it reads, but does not end where its size says.
    let reserved = img[14] as usize | (img[15] as usize) << 8;
    let free = (2..)
        .find(|c| u32_at(&img, reserved * 512 + c * 4) & 0x0FFF_FFFF == 0)
        .unwrap();
    set_fat(&mut img, last, free as u32);
    set_fat(&mut img, free, 0x0FFF_FFFF);
    let mut place = Fat(Volume::open(img).unwrap());
    assert!(place.read("mine.kdbx", u64::MAX).is_ok());
    assert_eq!(place.chain_ends("mine.kdbx"), Ok(false));
    let copies = [faraday_crypto::sha256(&new)];
    let done = write_vault_over(
        &compute(),
        &mut place,
        "mine.kdbx",
        &new,
        &copies,
        true,
        false,
        OnTaken::Ask,
    );
    assert!(done.is_err());
    let mut want = vec![Text::of("mine-2.kdbx"), Text::of("mine.kdbx")];
    want.extend(extra.iter().map(|n| Text::of(n)));
    want.sort();
    assert_eq!(names_of(&mut place), want);
}

/// Invariant: Of two copies of exactly the new seal, none is removed when the one to keep has a chain past its size.
/// Regression: The copy kept is not checked, so the sound copy is removed and the torn one stays (main 2ee34b490).
/// Owner: domain
#[test]
fn two_copies_whose_kept_one_has_a_chain_past_its_size_are_not_reduced() {
    copies_with_an_unsound_keeper(&[]);
}

/// Invariant: Of three copies of exactly the new seal, none is removed when the one to keep has a chain past its size.
/// Regression: The three-copy path removes the others without checking the chain of the copy it keeps.
/// Owner: domain
#[test]
fn three_copies_whose_kept_one_has_a_chain_past_its_size_are_not_reduced() {
    copies_with_an_unsound_keeper(&["mine-3.kdbx"]);
}

/// Invariant: A part file with no original, beside a file of exactly its bytes under another name, goes and leaves that file.
/// Regression: The part file takes the original's name though a torn rename already gave its chain another name, so the vault is on the stick twice.
/// Owner: domain
/// A part file whose original is gone, beside another file of exactly its
/// bytes (a torn rename): the visit ends with that one file.
#[test]
fn a_part_file_beside_a_renamed_copy_of_its_bytes_with_no_original_goes_alone() {
    let new = vault(2);
    let mut place = Fat(Volume::open(stick(&vault(1), &new)).unwrap());
    place.remove("mine.kdbx").unwrap();
    place.create("ours.kdbx", &new).unwrap();
    finish_vault_writes(&mut place);
    assert_eq!(names_of(&mut place), ["ours.kdbx"]);
    assert_eq!(place.read("ours.kdbx", u64::MAX).unwrap(), new);
}
