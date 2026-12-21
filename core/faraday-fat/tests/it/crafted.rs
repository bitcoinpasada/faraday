//! A stick's filesystem as a hostile maker could craft it, on a volume built in memory: chains
//! that loop or run past a file's size, a root longer than FAT allows, entries hidden past the
//! end, names that look like others.

use std::cell::Cell;
use std::rc::Rc;

use faraday_fat::{BadName, Disk, Error, FAT_PIECE, Fault, MAX_ROOT_BYTES, Volume, label_bytes};

use crate::{
    Reads, blank, cluster, entry, fat32, first_cluster, marked, pattern, set_fat32, with_files,
};

/// A disk that counts its reads where the test can see them while the volume holds the disk.
struct Counted {
    bytes: Vec<u8>,
    reads: Rc<Cell<usize>>,
}

impl Disk for Counted {
    fn size(&self) -> u64 {
        self.bytes.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.reads.set(self.reads.get() + 1);
        self.bytes.read_at(offset, buf)
    }
    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), Error> {
        self.bytes.write_at(offset, buf)
    }
}

/// A partition that remembers the most it was asked to read at once: what the disk process holds
/// in memory for it.
struct Watched {
    bytes: Vec<u8>,
    largest: usize,
}

impl Disk for Watched {
    fn size(&self) -> u64 {
        self.bytes.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.largest = self.largest.max(buf.len());
        self.bytes.read_at(offset, buf)
    }
    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), Error> {
        self.bytes.write_at(offset, buf)
    }
}

/// Invariant: A file whose cluster chain loops is refused after a few reads, whatever size it claims.
/// Regression: A chain is followed as far as the file's size claims, so a looping file makes a save read for a long time (main b2c70ea9f, 5bff59ae4).
/// Owner: domain
#[test]
fn a_file_whose_chain_loops_is_refused_after_a_few_reads_however_long_its_size_claims() {
    let mut img = with_files(&[("loop.bin", &[7u8; 1500])]);
    let at = entry(&img, b"LOOP    BIN");
    let first = first_cluster(&img, at);
    let mut last = first;
    while fat32(&img, last) < 0x0FFF_FFF8 {
        last = fat32(&img, last);
    }
    // The last cluster leads back to the first, and the size claims 20 000 clusters.
    set_fat32(&mut img, last, first);
    img[at + 28..at + 32].copy_from_slice(&(20_000u32 * 512).to_le_bytes());
    let reads = Rc::new(Cell::new(0));
    let mut v = Volume::open(Counted {
        bytes: img,
        reads: reads.clone(),
    })
    .unwrap();
    let before = reads.get();
    let r = v.read("loop.bin", u32::MAX);
    assert!(matches!(r, Err(Error::Corrupt(Fault::Loop))), "{r:?}");
    assert!(reads.get() - before < 100, "{} reads", reads.get() - before);
}

/// Invariant: A long name holding characters that reorder or hide others is listed with them replaced, so it cannot look like another name.
/// Regression: The listing shows the name as the disk holds it, a right-to-left override and all.
/// Owner: domain
#[test]
fn a_long_name_with_a_direction_mark_is_listed_without_it() {
    let mut img = with_files(&[("longname_for_lfn.txt", b"x")]);
    // The first long-name slot: its fourth and sixth characters.
    let at = (0..img.len() - 32)
        .step_by(32)
        .find(|&o| img[o + 11] == 0x0F && img[o] & 0x1F == 1)
        .unwrap();
    img[at + 7..at + 9].copy_from_slice(&0x202Eu16.to_le_bytes());
    img[at + 14..at + 16].copy_from_slice(&0x200Eu16.to_le_bytes());
    let mut v = Volume::open(img).unwrap();
    let names: Vec<_> = v.list().unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names.len(), 1);
    assert!(
        !names[0].contains(['\u{202E}', '\u{200E}']),
        "{:?} listed",
        names[0]
    );
}

/// Two files whose short names differ only in a control character: listed the same.
fn shown_twins() -> Vec<u8> {
    let mut img = with_files(&[("aaa.txt", b"one"), ("aab.txt", b"two")]);
    for (name, c) in [(b"AAA     TXT", 0x01u8), (b"AAB     TXT", 0x02u8)] {
        let at = entry(&img, name);
        img[at + 1] = c;
        img[at + 2] = b'X';
    }
    img
}

/// Invariant: Of two files listed under the same shown name, the one asked for by its name on the disk is the one deleted, and the other stays.
/// Regression: A lookup matches the shown name before the real one, so the delete takes neither or both.
/// Owner: domain
#[test]
fn two_files_whose_names_differ_only_in_hidden_characters_stay_two_files() {
    let mut v = Volume::open(shown_twins()).unwrap();
    let names: Vec<_> = v.list().unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names.len(), 2);
    assert_eq!(names[0], names[1], "shown the same");
    v.delete("A\u{1}X.TXT").unwrap();
    assert_eq!(v.list().unwrap().len(), 1);
    assert_eq!(v.read("A\u{2}X.TXT", 1 << 20).unwrap(), b"two");
}

/// Invariant: A name two files share by what is shown is refused for another file, by a new file or a rename.
/// Regression: The check for a taken name compares only the names on the disk, so a third file joins the two that look the same.
/// Owner: domain
#[test]
fn a_name_two_files_share_by_what_is_shown_is_refused_for_another_file() {
    let mut v = Volume::open(shown_twins()).unwrap();
    let shown = v.list().unwrap()[0].name.clone();
    v.create("other.txt", b"o").unwrap();
    assert!(matches!(v.rename("other.txt", &shown), Err(Error::Exists)));
    assert!(matches!(v.create(&shown, b"new"), Err(Error::Exists)));
    assert_eq!(v.list().unwrap().len(), 3, "nothing was added or deleted");
}

/// Invariant: A name two files share by case is read, wiped, deleted and given to another file for neither, and both stay.
/// Regression: A lookup takes the first of two names that differ only in case, so the decoy is read or the vault deleted.
/// Owner: domain
#[test]
fn a_name_two_files_share_by_case_is_acted_on_for_neither() {
    let mut img = with_files(&[("mine.kdbx", b"vault"), ("mind.kdbx", b"decoy")]);
    // The second's long name becomes MINE.KDBX, beside the first's mine.kdbx.
    let at = (0..img.len() - 32)
        .step_by(32)
        .find(|&o| img[o + 11] == 0x0F && img[o + 1] == b'm' && img[o + 7] == b'd')
        .unwrap();
    for (k, c) in b"MINE.KDBX".iter().enumerate() {
        let units = [1, 3, 5, 7, 9, 14, 16, 18, 20];
        img[at + units[k]] = *c;
    }
    let mut v = Volume::open(img).unwrap();
    assert_eq!(v.list().unwrap().len(), 2);
    assert!(v.read("mine.kdbx", 1 << 20).is_err());
    assert!(v.wipe("mine.kdbx").is_err());
    assert!(v.delete("mine.kdbx").is_err());
    assert_eq!(v.list().unwrap().len(), 2, "nothing was deleted");
    v.create("other.kdbx", b"o").unwrap();
    assert!(matches!(
        v.rename("other.kdbx", "mine.kdbx"),
        Err(Error::Exists)
    ));
    assert!(matches!(v.create("MINE.kdbx", b"new"), Err(Error::Exists)));
    assert_eq!(v.list().unwrap().len(), 3, "both files stay");
}

/// Invariant: A write beside entries hidden past the directory's end marker is refused, so they stay unlisted.
/// Regression: A new entry takes the end marker's slot, and the hidden entries behind it are listed.
/// Owner: domain
#[test]
fn entries_past_the_end_of_the_directory_are_not_shown_by_a_write_beside_them() {
    let mut img = with_files(&[("REAL.TXT", b"real")]);
    let at = entry(&img, b"REAL    TXT");
    let mut hidden = img[at..at + 32].to_vec();
    hidden[..11].copy_from_slice(b"HIDDEN  TXT");
    img[at + 64..at + 96].copy_from_slice(&hidden);
    let mut v = Volume::open(img).unwrap();
    assert_eq!(v.list().unwrap().len(), 1);
    let made = v.create("NEW.TXT", b"new");
    assert!(
        matches!(made, Err(Error::Corrupt(Fault::HiddenEntries))),
        "{made:?}"
    );
    let after: Vec<_> = v.list().unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(after, ["REAL.TXT"]);
}

/// [`blank`]'s root directory chained through `clusters` clusters.
fn long_root(clusters: u32) -> Vec<u8> {
    let mut img = blank();
    for c in 2..2 + clusters {
        let next = if c + 1 == 2 + clusters {
            0x0FFF_FFFF
        } else {
            c + 1
        };
        set_fat32(&mut img, c, next);
    }
    img
}

/// Invariant: A FAT32 root directory is read and written as far as a FAT directory reaches, and one longer is refused as damaged.
/// Regression: The root's chain is bounded by the volume's clusters, so a stick makes the disk process read and hold a root as long as its partition (main 5bff59ae4).
/// Owner: domain
#[test]
fn a_fat32_root_longer_than_fat_allows_is_refused() {
    // 512-byte clusters: the most a directory holds is 4096 of them.
    let most = (MAX_ROOT_BYTES / 512) as u32;
    let mut v = Volume::open(long_root(most + 1)).unwrap();
    assert!(matches!(
        v.list(),
        Err(Error::Corrupt(Fault::TopFolderLong))
    ));
    assert!(matches!(
        v.create("new.txt", b"faraday"),
        Err(Error::Corrupt(Fault::TopFolderLong))
    ));
    let mut v = Volume::open(long_root(most)).unwrap();
    assert!(v.list().unwrap().is_empty());
    v.create("new.txt", b"faraday").unwrap();
    assert_eq!(v.read("new.txt", 1 << 20).unwrap(), b"faraday");
}

/// Invariant: Counting the free space and finding room for a file read the FAT a piece at a time, and count it right.
/// Regression: The FAT is read whole, so the memory the disk process takes grows with the stick.
/// Owner: domain
#[test]
fn the_fat_is_read_a_piece_at_a_time() {
    // About 69,000 clusters: a FAT of over 270 KiB.
    let mut v = Volume::open(Watched {
        bytes: blank(),
        largest: 0,
    })
    .unwrap();
    let (free, total) = v.space().unwrap();
    v.create("one.psbt", &pattern(3_000, 1)).unwrap();
    v.create("two.psbt", &pattern(700, 2)).unwrap();
    let (after, same) = v.space().unwrap();
    assert_eq!(same, total);
    // 3,000 bytes take six clusters and 700 two.
    assert_eq!(free - after, 8 * 512);
    assert_eq!(v.read("two.psbt", 1 << 20).unwrap(), pattern(700, 2));
    let w = v.into_disk();
    assert!(w.largest <= FAT_PIECE, "{}", w.largest);
}

/// Invariant: A rename to the same name in other case gives the file that name.
/// Regression: The new name is checked as taken by the file's own name, and the rename refused.
/// Owner: domain
#[test]
fn a_rename_that_changes_only_the_case_works() {
    let mut v = Volume::open(with_files(&[("README.TXT", b"hello")])).unwrap();
    v.rename("README.TXT", "readme.txt").unwrap();
    let names: Vec<_> = v.list().unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["readme.txt"]);
    assert_eq!(v.read("readme.txt", 1 << 20).unwrap(), b"hello");
}

/// Invariant: Zeroing the free space of a crafted stick whose thousand entries share one looping chain ends after a bounded number of reads.
/// Regression: Each entry's chain was walked past its file's end on its own, so a crafted stick kept the zeroing from ending (main d7492bfc2).
/// Owner: domain
#[test]
fn zeroing_the_free_space_of_a_thousand_entries_on_one_looping_chain_reads_a_bounded_number_of_times()
 {
    let mut img = with_files(&[("ONE.BIN", &pattern(600, 1))]);
    // One file whose chain runs on from its end into a loop of three clusters.
    let at = entry(&img, b"ONE     BIN");
    let first = first_cluster(&img, at);
    set_fat32(&mut img, first, first + 1);
    set_fat32(&mut img, first + 1, first + 2);
    set_fat32(&mut img, first + 2, first + 3);
    set_fat32(&mut img, first + 3, first + 1);
    // The root goes on from cluster 2 through 62 more, and its slots after the file's hold a
    // thousand entries naming it.
    let root: Vec<u32> = std::iter::once(2).chain(1000..1062).collect();
    for w in root.windows(2) {
        set_fat32(&mut img, w[0], w[1]);
    }
    set_fat32(&mut img, 1061, 0x0FFF_FFFF);
    let one = img[at..at + 32].to_vec();
    for i in 1..1000usize {
        let mut e = one.clone();
        e[0] = b'A' + (i % 26) as u8;
        e[1] = b'0' + (i / 26 % 10) as u8;
        e[2] = b'0' + (i / 260 % 10) as u8;
        let (base, _) = cluster(&img, root[i / 16]);
        let slot = base + (i % 16) * 32;
        img[slot..slot + 32].copy_from_slice(&e);
    }
    let mut v = Volume::open(Reads {
        bytes: img,
        reads: 0,
    })
    .unwrap();
    assert_eq!(v.list().unwrap().len(), 1000);
    let mut from = 2;
    let mut done = false;
    for _ in 0..50 {
        match v.zero_free(from, 1 << 30) {
            Ok(z) if z.done => {
                done = true;
                break;
            }
            Ok(z) => from = z.next,
            Err(_) => break,
        }
    }
    let reads = v.into_disk().reads;
    assert!(done, "the free space was not zeroed to its end");
    assert!(
        reads < 20_000,
        "{reads} reads to zero the free space of a thousand entries"
    );
}

/// How many times a file of "past-the-end " is still in the first 2 MiB of the image, where
/// [`blank`]'s first clusters are.
fn past_the_end(img: &[u8]) -> usize {
    img[..2 << 20]
        .windows(13)
        .filter(|w| *w == b"past-the-end ")
        .count()
}

/// A 20,000-byte file whose entry says `size`, its chain left as long as it was, after the free
/// space is zeroed: how many times its text is left.
fn zeroed_past(size: u32) -> (usize, usize) {
    let mut img = with_files(&[("LEFT.TXT", &marked(b"past-the-end ", 20_000))]);
    let at = entry(&img, b"LEFT    TXT");
    img[at + 28..at + 32].copy_from_slice(&size.to_le_bytes());
    let before = past_the_end(&img);
    let mut v = Volume::open(img).unwrap();
    v.zero_free(2, 1 << 30).unwrap();
    (before, past_the_end(&v.into_disk()))
}

/// Invariant: Zeroing the free space clears what is past a file's end in its last cluster and in the clusters its chain holds beyond its size.
/// Regression: The file's last cluster is taken as its chain's last, so what a truncated file left past its size is kept (main 01fddabbd).
/// Owner: domain
#[test]
fn bytes_past_a_files_end_are_zeroed_by_its_size_not_by_its_chain() {
    let (before, after) = zeroed_past(1_300);
    // Only the file's first 1,300 bytes keep the text.
    assert!(before > 1_000, "{before}");
    assert!(after <= 1_300 / 13 + 1, "{after} left of {before}");
}

/// Invariant: Zeroing the free space clears the clusters past a file whose size is whole clusters, and keeps the file's own.
/// Regression: A size of whole clusters is taken to end part way into its last cluster, so that cluster is zeroed or the ones past it kept.
/// Owner: domain
#[test]
fn clusters_past_a_whole_cluster_size_are_zeroed_too() {
    let (before, after) = zeroed_past(1_024);
    assert!(before > 1_000, "{before}");
    assert!(after <= 1_024 / 13 + 1, "{after} of {before}");
    assert!(
        after >= 1_024 / 13 - 1,
        "the file's own clusters zeroed: {after}"
    );
}

/// Invariant: A volume's name with a letter outside ASCII is refused, not written as some other byte.
/// Regression: Letters are tested as Unicode alphanumerics, so `Ä` is written as the byte of its code point cut to eight bits.
/// Owner: domain
#[test]
fn a_volume_name_with_a_letter_outside_ascii_is_refused() {
    assert_eq!(label_bytes("Ä"), Err(Error::Name(BadName::Character)));
}
