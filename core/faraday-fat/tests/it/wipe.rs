//! A file removed: a wipe zeros only clusters no other entry, folder or the root holds, and a
//! discard frees only those. `delete` is `discard` (the same body): one is tested.

use faraday_fat::{Error, Fault, Volume, Wiped};

use crate::{
    Lossy, cluster, entry, first_cluster, holds, make_folder, point, set_fat32, with_files,
};

const MINE: [u8; 300] = [0x5A; 300];
const OTHER: [u8; 100] = [2; 100];

/// `MINE.KDBX` (one cluster) and `OTHER.BIN` (one cluster), and where their entries are.
fn two() -> (Vec<u8>, usize, usize) {
    let img = with_files(&[("MINE.KDBX", &MINE), ("OTHER.BIN", &OTHER)]);
    let (m, o) = (entry(&img, b"MINE    KDB"), entry(&img, b"OTHER   BIN"));
    (img, m, o)
}

/// `MINE.KDBX`'s chain runs on into `OTHER.BIN`'s cluster, as after a torn delete freed its
/// end and another file took it.
fn cross_linked() -> Vec<u8> {
    let (mut img, m, o) = two();
    let (mc, oc) = (first_cluster(&img, m), first_cluster(&img, o));
    set_fat32(&mut img, mc, oc);
    img
}

/// `MINE.KDBX` points at the one cluster of `INNER.BIN`, a file in the folder `SUB`.
fn name_on_a_folders_file() -> Vec<u8> {
    let mut img = with_files(&[
        ("MINE.KDBX", &MINE),
        ("INNER.BIN", &OTHER),
        ("SUB", &[0u8; 512]),
    ]);
    let (mine, inner, sub) = (
        entry(&img, b"MINE    KDB"),
        entry(&img, b"INNER   BIN"),
        entry(&img, b"SUB        "),
    );
    let x = first_cluster(&img, inner);
    let (folder, _) = cluster(&img, first_cluster(&img, sub));
    let moved = img[inner..inner + 32].to_vec();
    img[folder..folder + 32].copy_from_slice(&moved);
    img[inner] = 0xE5;
    make_folder(&mut img, sub);
    point(&mut img, mine, x);
    img
}

/// Wipes `MINE.KDBX` and gives what it did and the first 2 MiB of the volume after.
fn wiped(img: Vec<u8>) -> (Result<Wiped, Error>, Vec<u8>) {
    let mut v = Volume::open(img).unwrap();
    let r = v.wipe("MINE.KDBX");
    let mut img = v.into_disk();
    img.truncate(2 << 20);
    (r, img)
}

/// Invariant: A wipe zeros no cluster that another entry, a file in a folder or the root holds, nor a chain longer than its size: only the name goes.
/// Regression: A wipe zeros the clusters of its chain after looking only at the root's files, or walks the chain to its end past the file's size.
/// Owner: domain
#[test]
fn a_wipe_zeros_no_cluster_another_entry_a_folder_or_the_root_holds() {
    // Another name in the root on the same cluster.
    let (mut twin, m, o) = two();
    let c = first_cluster(&twin, m);
    point(&mut twin, o, c);
    twin[o + 28..o + 32].copy_from_slice(&300u32.to_le_bytes());
    // The root's chain goes on into the file's cluster.
    let (mut root, m, _) = two();
    let c = first_cluster(&root, m);
    set_fat32(&mut root, 2, c);
    set_fat32(&mut root, c, 0x0FFF_FFFF);
    for (case, img, kept) in [
        ("a name in the root", twin, &MINE[..]),
        ("a file in a folder", name_on_a_folders_file(), &OTHER[..]),
        ("the root", root, &MINE[..]),
        ("a chain past its size", cross_linked(), &OTHER[..]),
    ] {
        let (r, after) = wiped(img);
        assert_eq!(r, Ok(Wiped::NameOnly), "{case}");
        assert!(holds(&after, kept), "{case}: zeroed");
    }
}

/// Invariant: A wipe that cannot follow every other file's and folder's chain to its end zeros nothing and removes only the name.
/// Regression: A chain that cannot be followed, or a folder walk cut short, is taken as holding none of the file's clusters, and they are zeroed.
/// Owner: domain
#[test]
fn a_wipe_that_cannot_follow_every_other_chain_removes_only_the_name() {
    // Another file starting at a cluster outside the volume.
    let (mut outside, _, o) = two();
    point(&mut outside, o, 0x0FFF_FFF0);
    let folder = |chain: &dyn Fn(&mut Vec<u8>, u32)| {
        let mut img = with_files(&[("MINE.KDBX", &MINE), ("SUB", &[0u8; 512])]);
        let sub = entry(&img, b"SUB        ");
        make_folder(&mut img, sub);
        let d = first_cluster(&img, sub);
        let (at, cb) = cluster(&img, d);
        img[at..at + cb].fill(0);
        chain(&mut img, d);
        img
    };
    // A chain through `n` clusters from `d`, by way of the free clusters from `far`.
    let run = |img: &mut Vec<u8>, d: u32, far: u32, n: u32| {
        set_fat32(img, d, far);
        for c in far..far + n - 2 {
            set_fat32(img, c, c + 1);
        }
        set_fat32(img, far + n - 2, 0x0FFF_FFFF);
    };
    let looping = folder(&|img, d| set_fat32(img, d, d));
    let long = folder(&|img, d| run(img, d, 1_000, 4_097));
    // Nine folders of 4,000 clusters each: more bytes of folders than a wipe reads.
    let mut many = with_files(&[("MINE.KDBX", &MINE)]);
    let mut v = Volume::open(many).unwrap();
    for k in 0..9 {
        v.create(&format!("D{k}"), &[0u8; 512]).unwrap();
    }
    many = v.into_disk();
    for k in 0..9u32 {
        let at = entry(
            &many,
            format!("D{k}         ").as_bytes().try_into().unwrap(),
        );
        make_folder(&mut many, at);
        let d = first_cluster(&many, at);
        run(&mut many, d, 1_000 + k * 4_000, 4_000);
    }
    for (case, img) in [
        ("a file outside the volume", outside),
        ("a folder that loops", looping),
        ("a folder longer than a root", long),
        ("more folders than a wipe reads", many),
    ] {
        let (r, after) = wiped(img);
        assert_eq!(r, Ok(Wiped::NameOnly), "{case}");
        assert!(holds(&after, &MINE), "{case}: zeroed");
    }
}

/// Invariant: A wipe whose zeros the stick did not keep is refused, and the file keeps its name.
/// Regression: The wipe reads its zeros back from the cache that took them, or not at all, and reports the file zeroed.
/// Owner: domain
#[test]
fn a_wipe_whose_zeros_the_stick_dropped_is_refused_and_the_name_stays() {
    let (img, m, _) = two();
    let (at, cb) = cluster(&img, first_cluster(&img, m));
    let mut v = Volume::open(Lossy::new(img, at..at + cb)).unwrap();
    assert_eq!(v.wipe("MINE.KDBX"), Err(Error::Corrupt(Fault::Unwritten)));
    assert!(v.list().unwrap().iter().any(|e| e.name == "MINE.KDBX"));
}

/// Invariant: A discard frees no cluster another file holds, whether its chain runs on into that file or its name is on a folder's file, and a chain it cannot follow costs only the name.
/// Regression: A discard frees every cluster of the chain it walks, as though the file were whole, so the next file written takes another file's clusters.
/// Owner: domain
#[test]
fn a_discard_frees_no_cluster_another_file_holds() {
    let mut v = Volume::open(cross_linked()).unwrap();
    v.discard("MINE.KDBX").unwrap();
    v.create("NEXT.BIN", &[9u8; 4 * 512]).unwrap();
    assert_eq!(v.read("OTHER.BIN", 1 << 20).unwrap(), OTHER, "cross-linked");

    let mut v = Volume::open(name_on_a_folders_file()).unwrap();
    v.discard("MINE.KDBX").unwrap();
    v.create("NEXT.BIN", &[9u8; 4 * 512]).unwrap();
    assert_eq!(
        v.read_in(&["SUB", "INNER.BIN"], 1 << 20).unwrap(),
        OTHER,
        "a folder's file"
    );

    // A file of two clusters whose first leads out of the volume.
    let mut img = with_files(&[("MINE.KDBX", &[0x5A; 600])]);
    let c = first_cluster(&img, entry(&img, b"MINE    KDB"));
    set_fat32(&mut img, c, 0x0FFF_FFF0);
    let mut v = Volume::open(img).unwrap();
    v.discard("MINE.KDBX").unwrap();
    assert!(v.list().unwrap().is_empty(), "a broken chain");
}
