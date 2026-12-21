//! FAT as other implementations see it (`docs/STICK-IDENTITY.md`): volumes made by `mkfs.fat`,
//! files put there by mtools and read here, files written here and read by mtools, labels and
//! serials written here read by dosfstools' `fatlabel` and labels it wrote read here, and every
//! volume written here passed by `fsck.fat -n`. Skipped where the tools are not installed.

use std::path::Path;
use std::process::Command;

use faraday_fat::{
    BootSector, Disk, Error, Kind, Volume, Wiped, boot_sector_label, boot_sector_serial,
    label_bytes,
};

use crate::{Reads, fsck_clean, holds, judges, marked, pattern, scratch, set_fat32, tool};

/// A fresh volume from `mkfs.fat` with these arguments, `kib` long.
fn mkfs(dir: &Path, args: &[&str], kib: u32) -> std::path::PathBuf {
    let img = dir.join("vol.img");
    let _ = std::fs::remove_file(&img);
    let out = Command::new(tool("mkfs.fat"))
        .arg("-C")
        .args(args)
        .arg(&img)
        .arg(kib.to_string())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    img
}

fn mtools(cmd: &str, args: &[&str]) -> (bool, Vec<u8>) {
    let out = Command::new(tool(cmd))
        .env("MTOOLS_SKIP_CHECK", "1")
        .args(args)
        .output()
        .unwrap();
    (out.status.success(), out.stdout)
}

fn open(img: &Path) -> Volume<Vec<u8>> {
    Volume::open(std::fs::read(img).unwrap()).unwrap()
}

fn save(v: Volume<Vec<u8>>, img: &Path) {
    std::fs::write(img, v.into_disk()).unwrap();
}

fn volumes() -> Vec<(&'static str, Vec<&'static str>, u32, Kind)> {
    vec![
        (
            "fat16",
            vec!["-F", "16", "-n", "FARADAYDATA"],
            32 * 1024,
            Kind::Fat16,
        ),
        (
            "fat32",
            vec!["-F", "32", "-s", "1", "-n", "FARADAY"],
            40 * 1024,
            Kind::Fat32,
        ),
    ]
}

/// Invariant: Files mtools wrote, of short, long and Unicode names and of several clusters, list and read back as written, on FAT16 and FAT32.
/// Regression: A long name's parts are joined in the wrong order, or a FAT16 root or FAT32 chain is read from the wrong place.
/// Owner: domain
#[test]
fn files_mtools_wrote_read_back_the_same() {
    if !judges() {
        return;
    }
    for (name, args, kib, kind) in volumes() {
        let dir = scratch(&format!("read-{name}"));
        let img = mkfs(&dir, &args, kib);
        let i = img.to_str().unwrap();
        let files = [
            ("savings-unsigned.psbt", pattern(1_234, 1)),
            ("README.TXT", pattern(40, 2)),
            (
                "A long name with spaces and ünïcode.txt",
                pattern(70_000, 3),
            ),
            ("empty.txt", Vec::new()),
        ];
        for (n, bytes) in &files {
            let src = dir.join("src");
            std::fs::write(&src, bytes).unwrap();
            let (ok, _) = mtools(
                "mcopy",
                &["-i", i, src.to_str().unwrap(), &format!("::{n}")],
            );
            assert!(ok, "mcopy {n}");
        }
        let (ok, _) = mtools("mmd", &["-i", i, "::Photos"]);
        assert!(ok);

        let mut v = open(&img);
        assert_eq!(v.kind(), kind, "{name}");
        let list = v.list().unwrap();
        for (n, bytes) in &files {
            let e = list
                .iter()
                .find(|e| e.name == *n)
                .unwrap_or_else(|| panic!("{name}: {n} not listed: {list:?}"));
            assert_eq!(e.size as usize, bytes.len());
            assert!(!e.dir);
            assert_eq!(&v.read(n, 1 << 20).unwrap(), bytes, "{name}: {n}");
        }
        assert!(list.iter().any(|e| e.name == "Photos" && e.dir));
    }
}

/// Invariant: Files written, renamed and deleted here pass fsck.fat and read back in mtools as written, and a short name already taken is refused.
/// Regression: A cluster is chained or an entry written as FAT does not read it, so another system loses the file.
/// Owner: domain
#[test]
fn files_written_here_pass_fsck_and_read_back_in_mtools() {
    if !judges() {
        return;
    }
    for (name, args, kib, _) in volumes() {
        let dir = scratch(&format!("write-{name}"));
        let img = mkfs(&dir, &args, kib);
        let i = img.to_str().unwrap();
        // One file there already, from mtools.
        let before = dir.join("before");
        std::fs::write(&before, pattern(5_000, 9)).unwrap();
        assert!(
            mtools(
                "mcopy",
                &["-i", i, before.to_str().unwrap(), "::wallet.txt"]
            )
            .0
        );

        let mut v = open(&img);
        let files = [
            ("vault.kdbx", pattern(262_144 * 4 + 64, 4)),
            ("SIGNED.PSB", pattern(900, 5)),
            ("savings-unsigned-signed.psbt", pattern(3_000, 6)),
            ("café.txt", pattern(10, 7)),
            ("nothing.txt", Vec::new()),
        ];
        for (n, bytes) in &files {
            v.create(n, bytes)
                .unwrap_or_else(|e| panic!("{name}: {n}: {e:?}"));
        }
        assert_eq!(v.create("VAULT.KDB", b"x"), Err(Error::Exists));
        // The write-back pattern: a new file, renamed over the old one.
        v.create("wallet.txt.new", &pattern(6_000, 8)).unwrap();
        v.delete("wallet.txt").unwrap();
        v.rename("wallet.txt.new", "wallet.txt").unwrap();
        v.delete("nothing.txt").unwrap();
        assert_eq!(v.delete("nothing.txt"), Err(Error::NotFound));
        save(v, &img);

        fsck_clean(&img);
        let out = dir.join("out");
        for (n, bytes) in files.iter().filter(|(n, _)| *n != "nothing.txt") {
            let _ = std::fs::remove_file(&out);
            let (ok, _) = mtools(
                "mcopy",
                &["-n", "-i", i, &format!("::{n}"), out.to_str().unwrap()],
            );
            assert!(ok, "{name}: mtools could not read {n}");
            assert_eq!(&std::fs::read(&out).unwrap(), bytes, "{name}: {n}");
        }
        let _ = std::fs::remove_file(&out);
        assert!(
            mtools(
                "mcopy",
                &["-n", "-i", i, "::wallet.txt", out.to_str().unwrap()]
            )
            .0
        );
        assert_eq!(std::fs::read(&out).unwrap(), pattern(6_000, 8));
        let (_, listing) = mtools("mdir", &["-i", i, "-b", "::"]);
        let listing = String::from_utf8_lossy(&listing);
        assert!(!listing.contains("nothing.txt"), "{listing}");
        assert!(!listing.contains("wallet.txt.new"), "{listing}");
    }
}

/// Invariant: A FAT32 root directory with no free slot grows by a cluster, and fsck.fat and mtools read every entry.
/// Regression: The new root cluster is not chained or not zeroed, so entries are lost or garbage is listed.
/// Owner: domain
#[test]
fn a_fat32_root_grows_past_its_first_cluster() {
    if !judges() {
        return;
    }
    let dir = scratch("grow");
    let img = mkfs(&dir, &["-F", "32", "-s", "1"], 40 * 1024);
    let mut v = open(&img);
    // 512-byte clusters hold 16 entries; each of these names takes 3.
    for k in 0..120 {
        v.create(
            &format!("a file with a long name number {k}.txt"),
            &[k as u8],
        )
        .unwrap();
    }
    assert_eq!(v.list().unwrap().len(), 120);
    save(v, &img);
    fsck_clean(&img);
    let (_, listing) = mtools("mdir", &["-i", img.to_str().unwrap(), "-b", "::"]);
    assert_eq!(String::from_utf8_lossy(&listing).lines().count(), 120);
}

/// Invariant: A file that does not fit FAT16's fixed root is refused and the volume stays whole.
/// Regression: The clusters of a file refused for want of a slot are left taken, or a slot past the root is written.
/// Owner: domain
#[test]
fn a_full_fat16_root_is_refused_and_left_whole() {
    if !judges() {
        return;
    }
    let dir = scratch("full");
    let img = mkfs(&dir, &["-F", "16", "-r", "16"], 32 * 1024);
    let mut v = open(&img);
    let mut made = 0;
    let err = loop {
        match v.create(&format!("name-{made}.psbt"), &pattern(2_000, 1)) {
            Ok(()) => made += 1,
            Err(e) => break e,
        }
    };
    assert_eq!(err, Error::DirFull);
    assert!(made > 0);
    save(v, &img);
    fsck_clean(&img);
}

/// Invariant: A FAT12 volume is refused, not read as FAT16.
/// Regression: The cluster count that tells FAT12 from FAT16 is moved, so 12-bit FAT entries are read as 16-bit ones.
/// Owner: domain
#[test]
fn a_fat12_volume_from_mkfs_is_refused() {
    if !judges() {
        return;
    }
    let dir = scratch("refuse");
    let img = mkfs(&dir, &["-F", "12"], 2 * 1024);
    assert_eq!(
        Volume::open(std::fs::read(&img).unwrap()).err(),
        Some(Error::Fat12)
    );
}

/// Invariant: The label of a FAT16 or FAT32 boot sector is read from that kind's place in it.
/// Regression: The FAT16 and FAT32 offsets of the label are swapped, so the boot partition is not told apart.
/// Owner: domain
#[test]
fn the_boot_partitions_label_is_read_from_its_first_sector() {
    if !judges() {
        return;
    }
    let dir = scratch("label");
    for (args, kib) in [
        (vec!["-F", "32", "-n", "FARADAYBOOT"], 48 * 1024),
        (vec!["-F", "16", "-n", "FARADAYBOOT"], 32 * 1024),
    ] {
        let img = mkfs(&dir, &args, kib);
        let bytes = std::fs::read(&img).unwrap();
        assert_eq!(boot_sector_label(&bytes[..512]), Some(*b"FARADAYBOOT"));
    }
}

/// Invariant: The volume serial mkfs.fat wrote is the one read, on FAT16 and FAT32.
/// Regression: The serial is read from the other kind's offset, so two sticks are not told apart.
/// Owner: domain
///
/// The volume serial number that tells two sticks apart
/// (`docs/VAULT.md` §6) is the one `mkfs.fat -i` wrote, on FAT16
/// and FAT32, and a volume copied sector for sector has the same.
#[test]
fn the_volume_serial_is_read_from_the_boot_sector() {
    if !judges() {
        return;
    }
    let dir = scratch("serial");
    for (fat, kib) in [("32", 48 * 1024), ("16", 32 * 1024)] {
        let img = mkfs(&dir, &["-F", fat, "-i", "1a2b3c4d", "-n", "STICK"], kib);
        let bytes = std::fs::read(&img).unwrap();
        assert_eq!(
            boot_sector_serial(&bytes[..512]),
            Some(0x1a2b_3c4d),
            "FAT{fat}"
        );
        assert_eq!(Volume::open(bytes).unwrap().serial(), Some(0x1a2b_3c4d));
    }
}

/// Invariant: A boot sector's fields read as mkfs.fat wrote them, on FAT16 and FAT32.
/// Regression: A field is read from the wrong offset or at the wrong width.
/// Owner: domain
///
/// The boot sector's fields are what `mkfs.fat` was told and what
/// `format32` made, on FAT16 and FAT32, and a short sector has none.
#[test]
fn the_boot_sector_fields_are_read_as_mkfs_wrote_them() {
    if !judges() {
        return;
    }
    let dir = scratch("bootsector");
    let img = mkfs(
        &dir,
        &[
            "-F", "32", "-s", "4", "-R", "20", "-f", "2", "-i", "1a2b3c4d",
        ],
        48 * 1024,
    );
    let bytes = std::fs::read(&img).unwrap();
    let b = BootSector::parse(&bytes[..512]).unwrap();
    assert_eq!((b.bytes_per_sector, b.sectors_per_cluster), (512, 4));
    assert_eq!((b.reserved, b.fats, b.root_entries), (20, 2, 0));
    assert_eq!(
        (b.root_cluster, b.fat32, b.serial),
        (2, true, Some(0x1a2b_3c4d))
    );
    let img = mkfs(
        &dir,
        &["-F", "16", "-r", "512", "-i", "5e6f7a8b"],
        32 * 1024,
    );
    let bytes = std::fs::read(&img).unwrap();
    let b = BootSector::parse(&bytes[..512]).unwrap();
    assert_eq!((b.bytes_per_sector, b.root_entries, b.fats), (512, 512, 2));
    assert!(!b.fat32 && b.fat_size != 0);
    assert_eq!((b.serial, b.serial_at), (Some(0x5e6f_7a8b), 39));
}

/// Invariant: A FAT32 volume of fewer clusters than the specification's line, as mtools makes, is read and written.
/// Regression: The kind is decided by the cluster count, so such a stick is refused or read as FAT16.
/// Owner: domain
///
/// A FAT32 volume smaller than the specification's 65525 clusters, as
/// mtools makes one on a small stick: read and written like any other.
#[test]
fn a_small_fat32_from_mtools_reads_and_writes() {
    if !judges() {
        return;
    }
    let dir = scratch("small32");
    let img = dir.join("small.img");
    std::fs::write(&img, vec![0u8; 63_488 * 512]).unwrap();
    let ok = Command::new(tool("mformat"))
        .env("MTOOLS_SKIP_CHECK", "1")
        .args(["-i", img.to_str().unwrap(), "-F", "-v", "TESTSTICK", "::"])
        .status()
        .unwrap();
    assert!(ok.success());
    let src = dir.join("src");
    std::fs::write(&src, pattern(3_000, 1)).unwrap();
    assert!(
        mtools(
            "mcopy",
            &[
                "-i",
                img.to_str().unwrap(),
                src.to_str().unwrap(),
                "::wallet.txt"
            ]
        )
        .0
    );
    let mut v = open(&img);
    assert_eq!(v.kind(), Kind::Fat32);
    assert_eq!(v.read("wallet.txt", 1 << 20).unwrap(), pattern(3_000, 1));
    v.create("signed.psbt", &pattern(900, 2)).unwrap();
    save(v, &img);
    fsck_clean(&img);
}

/// Invariant: A wiped file leaves neither its bytes nor its names on the volume, the file beside it reads the same, and fsck.fat finds it whole.
/// Regression: The wipe marks the entry deleted and leaves its name's bytes, or zeros a cluster the other file holds.
/// Owner: domain
///
/// A file deleted with zeros: neither its bytes nor its name are left
/// anywhere in the volume, the files beside it read back the same, and
/// the volume passes fsck.
#[test]
fn a_wiped_file_leaves_neither_its_bytes_nor_its_name() {
    if !judges() {
        return;
    }
    for (name, args, kib, _) in volumes() {
        let dir = scratch(&format!("wipe-{name}"));
        let img = mkfs(&dir, &args, kib);
        let secret: Vec<u8> = b"abandon ability able about above absent "
            .iter()
            .copied()
            .cycle()
            .take(9_000)
            .collect();
        let mut v = open(&img);
        v.create("seed-words.txt", &secret).unwrap();
        v.create("wallet.txt", &pattern(5_000, 3)).unwrap();
        save(v, &img);
        let before = std::fs::read(&img).unwrap();
        assert!(holds(&before, b"abandon ability"), "{name}: written");

        let mut v = open(&img);
        v.wipe("seed-words.txt").unwrap();
        assert_eq!(v.wipe("seed-words.txt"), Err(Error::NotFound));
        assert_eq!(v.read("wallet.txt", 1 << 20).unwrap(), pattern(5_000, 3));
        save(v, &img);

        let after = std::fs::read(&img).unwrap();
        assert!(
            !holds(&after, b"abandon ability"),
            "{name}: its bytes are left"
        );
        let long: Vec<u8> = "seed-words"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(!holds(&after, &long), "{name}: its long name is left");
        assert!(!holds(&after, b"SEED-W"), "{name}: its short name is left");
        fsck_clean(&img);
        let (_, listing) = mtools("mdir", &["-i", img.to_str().unwrap(), "-b", "::"]);
        let listing = String::from_utf8_lossy(&listing);
        assert!(!listing.contains("seed-words"), "{name}: {listing}");
        assert!(listing.contains("wallet.txt"), "{name}: {listing}");
    }
}

/// A file put on the volume by mtools.
fn mput(dir: &Path, img: &Path, name: &str, bytes: &[u8]) {
    let src = dir.join("src");
    std::fs::write(&src, bytes).unwrap();
    let ok = mtools(
        "mcopy",
        &[
            "-o",
            "-i",
            img.to_str().unwrap(),
            src.to_str().unwrap(),
            &format!("::{name}"),
        ],
    )
    .0;
    assert!(ok, "mcopy {name}");
}

/// Invariant: Zeroing the free space in steps clears what was deleted, its name and the tail past a later file's end, and keeps the files.
/// Regression: A step skips the clusters at its edge, or the deleted entries' names are left past their first byte.
/// Owner: domain
///
/// Zeroing the free space in small steps: what mtools deleted, its name
/// and its bytes, including those left in the tail of a later file's
/// last cluster, is gone; the files kept read back the same, and the
/// volume passes fsck.
#[test]
fn the_free_space_zeroed_keeps_the_files_and_nothing_deleted() {
    if !judges() {
        return;
    }
    for (name, args, kib, _) in volumes() {
        let dir = scratch(&format!("zero-free-{name}"));
        let img = mkfs(&dir, &args, kib);
        let i = img.to_str().unwrap();
        mput(&dir, &img, "keep-one.txt", &pattern(7_000, 1));
        mput(
            &dir,
            &img,
            "gone-words.txt",
            &marked(b"gone words gone words ", 20_000),
        );
        mput(&dir, &img, "keep-two.txt", &pattern(3_000, 2));
        assert!(mtools("mdel", &["-i", i, "::gone-words.txt"]).0);
        // A small file over the deleted one's first cluster: what is past
        // its end there is the deleted file's.
        mput(&dir, &img, "small.txt", b"small");
        let before = std::fs::read(&img).unwrap();
        assert!(
            holds(&before, b"gone words"),
            "{name}: deleted, still there"
        );

        let mut v = open(&img);
        let mut from = 2;
        let mut steps = 0;
        loop {
            let z = v.zero_free(from, 1 << 20).unwrap();
            steps += 1;
            if z.done {
                break;
            }
            assert!(z.next > from, "{name}: a step moved on");
            from = z.next;
        }
        assert!(steps > 1, "{name}: in steps");
        save(v, &img);

        let after = std::fs::read(&img).unwrap();
        assert!(!holds(&after, b"gone words"), "{name}: deleted bytes left");
        let long: Vec<u8> = "gone-words"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(!holds(&after, &long), "{name}: a deleted name left");
        fsck_clean(&img);
        let mut v = open(&img);
        assert_eq!(v.read("keep-one.txt", 1 << 20).unwrap(), pattern(7_000, 1));
        assert_eq!(v.read("keep-two.txt", 1 << 20).unwrap(), pattern(3_000, 2));
        assert_eq!(v.read("small.txt", 1 << 20).unwrap(), b"small");
    }
}

/// Invariant: A partition made empty and zeroed keeps its layout and label, holds no file's bytes, and takes a new file.
/// Regression: The FAT's first entries or the root's label are zeroed with the rest, so the volume no longer opens.
/// Owner: domain
///
/// The whole partition zeroed: made empty with its layout and label, then
/// every cluster zeroed; no file's bytes are left, mtools lists nothing,
/// and the volume passes fsck and takes a new file.
#[test]
fn the_whole_partition_zeroed_is_an_empty_volume_with_its_label() {
    if !judges() {
        return;
    }
    for (name, args, kib, _) in volumes() {
        let dir = scratch(&format!("zero-all-{name}"));
        let img = mkfs(&dir, &args, kib);
        let i = img.to_str().unwrap();
        mput(
            &dir,
            &img,
            "vault.kdbx",
            &marked(b"sealed vault bytes ", 50_000),
        );
        mput(&dir, &img, "notes.txt", &marked(b"plain notes ", 4_000));
        let mut v = open(&img);
        let label = v.label();
        v.make_empty().unwrap();
        let mut from = 2;
        while !v
            .zero_free(from, 1 << 20)
            .map(|z| {
                from = z.next;
                z.done
            })
            .unwrap()
        {}
        assert_eq!(v.label(), label, "{name}: the label kept");
        assert!(v.list().unwrap().is_empty(), "{name}: files left");
        save(v, &img);

        let after = std::fs::read(&img).unwrap();
        assert!(
            !holds(&after, b"sealed vault"),
            "{name}: a vault's bytes left"
        );
        assert!(
            !holds(&after, b"plain notes"),
            "{name}: a note's bytes left"
        );
        fsck_clean(&img);
        let (_, listing) = mtools("mdir", &["-i", i, "-b", "::"]);
        assert!(
            listing.is_empty(),
            "{name}: {}",
            String::from_utf8_lossy(&listing)
        );
        let mut v = open(&img);
        v.create("new.txt", b"after").unwrap();
        save(v, &img);
        fsck_clean(&img);
    }
}

/// A partition that stops taking writes after `left` of them, as a stick
/// pulled part way.
struct Pulled {
    bytes: Vec<u8>,
    left: usize,
}

impl Disk for Pulled {
    fn size(&self) -> u64 {
        self.bytes.len() as u64
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), Error> {
        self.bytes.read_at(offset, buf)
    }
    fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<(), Error> {
        if self.left == 0 {
            return Err(Error::Io);
        }
        self.left -= 1;
        self.bytes.write_at(offset, buf)
    }
}

/// Invariant: A rename cut at any write leaves the file under the old name, the new or both, and removing one of two leaves the other.
/// Regression: The old entries are erased before the new reach the medium, so a pulled stick loses the file.
/// Owner: domain
///
/// A rename interrupted at any write never loses the file (it is under
/// the old name, the new, or both, and each reads whole); where both are
/// there, removing one leaves the other whole. One that finishes leaves
/// the new name.
#[test]
fn a_rename_cut_part_way_never_loses_the_file() {
    if !judges() {
        return;
    }
    for (name, args, kib, _) in volumes() {
        let dir = scratch(&format!("rename-cut-{name}"));
        let img = mkfs(&dir, &args, kib);
        let mut v = open(&img);
        v.create("wallet.txt.new", &pattern(5_000, 9)).unwrap();
        let base = v.into_disk();
        let mut finished = false;
        for left in 0..40 {
            let mut v = Volume::open(Pulled {
                bytes: base.clone(),
                left,
            })
            .unwrap();
            let done = v.rename("wallet.txt.new", "wallet.txt").is_ok();
            let mut v = Volume::open(v.into_disk().bytes).unwrap();
            let names: Vec<faraday_text::Text> =
                v.list().unwrap().into_iter().map(|e| e.name).collect();
            assert!(
                (1..=2).contains(&names.len()),
                "{name}: cut after {left}: {names:?}"
            );
            for n in &names {
                assert_eq!(v.read(n, 1 << 20).unwrap(), pattern(5_000, 9), "{name}");
            }
            if let [first, second] = &names[..] {
                v.delete(first).unwrap();
                assert_eq!(
                    v.read(second, 1 << 20).unwrap(),
                    pattern(5_000, 9),
                    "{name}: cut after {left}"
                );
            }
            if done {
                assert_eq!(names, ["wallet.txt"], "{name}");
                finished = true;
                break;
            }
        }
        assert!(finished, "{name}");
    }
}

/// Invariant: The Starter's boot file in its folder is read and written over, longer and shorter, and mtools and fsck.fat read the new file and nothing else changed.
/// Regression: Clusters a longer file takes are not chained, or those a shorter one leaves are not freed.
/// Owner: domain
///
/// The Starter's signed boot file (`docs/STARTER.md` §4.5): a boot
/// partition made as the stick's is (`genimage.cfg`: FAT32, 512-byte
/// clusters, `EFI/BOOT/BOOTX64.EFI` put there by mtools) has that file
/// read and written over in its folder, longer and then shorter, and
/// mtools and `fsck.fat` read the result as the new file and nothing
/// else changed.
#[test]
fn a_file_in_a_folder_is_read_and_written_over_where_it_is() {
    if !judges() {
        return;
    }
    let dir = scratch("rewrite");
    let img = mkfs(
        &dir,
        &["-F", "32", "-s", "1", "-n", "FARADAYBOOT"],
        64 * 1024,
    );
    let i = img.to_str().unwrap();
    for folder in ["::EFI", "::EFI/BOOT"] {
        assert!(mtools("mmd", &["-i", i, folder]).0, "mmd {folder}");
    }
    let src = dir.join("src");
    let boot = pattern(30_000, 1);
    std::fs::write(&src, &boot).unwrap();
    assert!(
        mtools(
            "mcopy",
            &["-i", i, src.to_str().unwrap(), "::EFI/BOOT/BOOTX64.EFI"]
        )
        .0
    );
    std::fs::write(&src, pattern(700, 2)).unwrap();
    assert!(mtools("mcopy", &["-i", i, src.to_str().unwrap(), "::cmdline.txt"]).0);
    let path = ["EFI", "BOOT", "BOOTX64.EFI"];

    let mut v = open(&img);
    assert_eq!(v.read_in(&path, 1 << 20).unwrap(), boot);
    let (free_before, _) = v.space().unwrap();
    // Longer by a signature: 1,800 bytes past the old end, four clusters.
    let mut longer = boot.clone();
    longer[100] ^= 0xFF;
    longer.extend_from_slice(&pattern(1_800, 3));
    v.rewrite_in(&path, &longer).unwrap();
    assert_eq!(v.read_in(&path, 1 << 20).unwrap(), longer);
    let (free_after, _) = v.space().unwrap();
    assert_eq!(free_before - free_after, 4 * 512);
    save(v, &img);
    fsck_clean(&img);
    let out = dir.join("out");
    let read_out = |name: &str| {
        let _ = std::fs::remove_file(&out);
        assert!(
            mtools("mcopy", &["-n", "-i", i, name, out.to_str().unwrap()]).0,
            "{name}"
        );
        std::fs::read(&out).unwrap()
    };
    assert_eq!(read_out("::EFI/BOOT/BOOTX64.EFI"), longer);
    assert_eq!(read_out("::cmdline.txt"), pattern(700, 2));

    // Shorter again: the clusters it no longer needs are free.
    let mut v = open(&img);
    v.rewrite_in(&path, &boot).unwrap();
    assert_eq!(v.space().unwrap().0, free_before);
    save(v, &img);
    fsck_clean(&img);
    assert_eq!(read_out("::EFI/BOOT/BOOTX64.EFI"), boot);
}

/// What dosfstools' `fatlabel` says of a volume: its label, or with `-i`
/// its serial, as it prints them.
fn fatlabel(img: &Path, args: &[&str]) -> String {
    let out = Command::new(tool("fatlabel"))
        .args(args)
        .arg(img)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "fatlabel: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Invariant: A volume name given here, as a new entry and over one, reads back in fatlabel, and one fatlabel gave reads back here.
/// Regression: The name goes to the boot sector and not the root's label entry, which Windows shows, or a file's slot is taken for it.
/// Owner: domain
///
/// A name given to a data partition (`docs/STICK-IDENTITY.md` §6), on
/// FAT16 and FAT32, with files on it or none: `fatlabel`, which Faraday
/// did not write, reads it back as written, in capitals, and `fsck.fat`
/// finds the volume whole, its backup boot sector included; a label
/// `fatlabel` wrote reads back the same here.
#[test]
fn a_name_given_here_reads_back_in_fatlabel_and_one_fatlabel_gave_reads_here() {
    if !judges() {
        return;
    }
    let dir = scratch("naming");
    for (name, args, kib, _) in volumes() {
        // Made with no label, so the first name is a new entry and the second one over it.
        let plain: Vec<&str> = args.iter().copied().take_while(|a| *a != "-n").collect();
        let img = mkfs(&dir, &plain, kib);
        let src = dir.join("note.txt");
        std::fs::write(&src, pattern(3_000, 2)).unwrap();
        let i = format!("{}", img.display());
        let (ok, _) = mtools("mcopy", &["-i", &i, &format!("{}", src.display()), "::"]);
        assert!(ok, "{name}: mcopy");
        let mut v = open(&img);
        v.set_label(label_bytes("Coffee 1").unwrap()).unwrap();
        assert_eq!(v.volume_label().unwrap().as_deref(), Some("COFFEE 1"));
        save(v, &img);
        assert_eq!(fatlabel(&img, &[]), "COFFEE 1", "{name}");
        fsck_clean(&img);
        // Named again, over the entry it has now.
        let mut v = open(&img);
        v.set_label(label_bytes("SPARE").unwrap()).unwrap();
        save(v, &img);
        assert_eq!(fatlabel(&img, &[]), "SPARE", "{name}");
        fsck_clean(&img);
        assert!(
            open(&img)
                .list()
                .unwrap()
                .iter()
                .any(|e| e.name.eq_ignore_ascii_case("note.txt"))
        );

        let out = Command::new(tool("fatlabel"))
            .arg(&img)
            .arg("ROOM 2")
            .output()
            .unwrap();
        assert!(out.status.success(), "{name}: fatlabel");
        assert_eq!(
            open(&img).volume_label().unwrap().as_deref(),
            Some("ROOM 2")
        );
    }
}

/// Invariant: An empty name takes the label away, so the volume reads as mkfs.fat makes one with no label.
/// Regression: The label entry is left in the root, or the boot sector keeps the old name.
/// Owner: domain
///
/// An empty name takes the label away: the volume then reads as
/// `mkfs.fat` makes one with no label, in `fatlabel` and here.
#[test]
fn an_empty_name_leaves_no_label() {
    if !judges() {
        return;
    }
    let dir = scratch("unnamed");
    for (name, args, kib, _) in volumes() {
        let plain: Vec<&str> = args.iter().copied().take_while(|a| *a != "-n").collect();
        let none = mkfs(&dir, &plain, kib);
        let expected = fatlabel(&none, &[]);
        assert_eq!(open(&none).volume_label().unwrap(), None);
        let img = mkfs(&dir, &args, kib);
        let mut v = open(&img);
        v.set_label(None).unwrap();
        assert_eq!(v.volume_label().unwrap(), None);
        save(v, &img);
        assert_eq!(fatlabel(&img, &[]), expected, "{name}");
        fsck_clean(&img);
    }
}

/// Invariant: A serial written here is the one fatlabel reads, on FAT16 and FAT32.
/// Regression: The serial is written at the other kind's offset, or not to the backup boot sector.
/// Owner: domain
///
/// A stick's own serial (`docs/STICK-IDENTITY.md` §7): written here, it is
/// the one `fatlabel -i` reads, and `fsck.fat` finds the backup boot
/// sector the same as the boot sector.
#[test]
fn a_serial_written_here_is_the_one_fatlabel_reads() {
    if !judges() {
        return;
    }
    let dir = scratch("serial-set");
    for (name, args, kib, _) in volumes() {
        let img = mkfs(&dir, &args, kib);
        let mut v = open(&img);
        v.set_serial(0x1A2B_3C4D).unwrap();
        assert_eq!(v.serial(), Some(0x1A2B_3C4D));
        save(v, &img);
        assert_eq!(fatlabel(&img, &["-i"]).to_lowercase(), "1a2b3c4d", "{name}");
        assert_eq!(open(&img).serial(), Some(0x1A2B_3C4D));
        fsck_clean(&img);
    }
}

/// Invariant: A vault saved where a crafted file's free-marked cluster was keeps its bytes when the free space is zeroed.
/// Regression: A file whose last cluster is marked free is read, and zeroing past its end zeros the vault's cluster (main 0cabd576c).
/// Owner: domain
///
/// A stick prepared elsewhere with a file whose first cluster its FAT
/// marks free: a vault saved there afterwards takes that cluster, and
/// zeroing the free space, which keeps the files, leaves the vault's
/// bytes as they were (or refuses and zeroes nothing).
#[test]
fn a_vault_saved_over_a_free_marked_cluster_survives_zeroing_the_free_space() {
    vault_over_a_free_marked_cluster(false);
}

/// Invariant: The same vault survives when the crafted file's entry carries a long name of a dot.
/// Regression: An entry named a dot is skipped as a directory's own, so its cluster is taken as free.
/// Owner: domain
///
/// The same stick with the file's entry given a long name "." whose
/// checksum matches: the vault is kept all the same.
#[test]
fn a_vault_over_a_free_marked_cluster_survives_when_its_file_is_named_dot() {
    vault_over_a_free_marked_cluster(true);
}

fn vault_over_a_free_marked_cluster(dotted: bool) {
    if !judges() {
        return;
    }
    for (name, args, kib, _) in volumes() {
        let dir = scratch(&format!("zero-shared-{name}"));
        let img = mkfs(&dir, &args, kib);
        mput(&dir, &img, "NOTES.TXT", b"n");
        let mut bytes = std::fs::read(&img).unwrap();
        // The entry pointed at the next cluster, which nothing holds.
        let at = bytes.windows(11).position(|w| w == b"NOTES   TXT").unwrap();
        let lo = u16::from_le_bytes([bytes[at + 26], bytes[at + 27]]);
        let hi = u16::from_le_bytes([bytes[at + 20], bytes[at + 21]]);
        let next = ((u32::from(hi) << 16) | u32::from(lo)) + 1;
        bytes[at + 26..at + 28].copy_from_slice(&(next as u16).to_le_bytes());
        bytes[at + 20..at + 22].copy_from_slice(&((next >> 16) as u16).to_le_bytes());
        if dotted {
            dot_named(&mut bytes, at);
        }
        let mut v = Volume::open(bytes).unwrap();
        if !dotted {
            // Its last cluster is marked free: the read is refused.
            assert!(
                matches!(v.read("NOTES.TXT", 1 << 20), Err(Error::Corrupt(_))),
                "{name}"
            );
            // And so is a piece of it.
            assert!(
                matches!(
                    v.read_part("NOTES.TXT", 0, 1, 1 << 20),
                    Err(Error::Corrupt(_))
                ),
                "{name}: a piece"
            );
        }

        let vault = pattern(6_000, 7);
        v.create("vault.kdbx", &vault).unwrap();
        assert_eq!(v.read("vault.kdbx", 1 << 20).unwrap(), vault, "{name}");

        let mut from = 2;
        let refused = loop {
            match v.zero_free(from, 1 << 30) {
                Ok(z) if z.done => break false,
                Ok(z) => from = z.next,
                Err(_) => break true,
            }
        };
        assert_eq!(
            v.read("vault.kdbx", 1 << 20).unwrap(),
            vault,
            "{name}: the vault's bytes changed (zeroing refused: {refused})"
        );
    }
}

/// The directory slot at `at` made a long-name slot for ".", its checksum
/// that of the 11-byte short name in the entry, which moves to the next
/// slot (free): a crafted entry that reads as named ".".
fn dot_named(bytes: &mut [u8], at: usize) {
    let entry: Vec<u8> = bytes[at..at + 32].to_vec();
    let mut sum = 0u8;
    for &b in &entry[..11] {
        sum = ((sum & 1) << 7) | (sum >> 1);
        sum = sum.wrapping_add(b);
    }
    bytes[at + 32..at + 64].copy_from_slice(&entry);
    let mut lfn = [0xFFu8; 32];
    lfn[0] = 0x41;
    lfn[1..3].copy_from_slice(&u16::from(b'.').to_le_bytes());
    lfn[3..5].copy_from_slice(&0u16.to_le_bytes());
    lfn[11] = 0x0F;
    lfn[12] = 0;
    lfn[13] = sum;
    lfn[26..28].copy_from_slice(&0u16.to_le_bytes());
    bytes[at..at + 32].copy_from_slice(&lfn);
}

/// Invariant: A file whose cluster an entry named a dot also holds is wiped by name only.
/// Regression: Entries named a dot are left out of the walk of other files, so a shared cluster is zeroed.
/// Owner: domain
///
/// A file that a crafted entry named "." (a long name whose checksum
/// matches) shares its clusters with: wiping it by name leaves the bytes,
/// as for any other file two entries claim.
#[test]
fn a_file_shared_with_an_entry_named_dot_is_wiped_by_name_only() {
    if !judges() {
        return;
    }
    for (name, args, kib, _) in volumes() {
        let dir = scratch(&format!("wipe-dot-{name}"));
        let img = mkfs(&dir, &args, kib);
        mput(&dir, &img, "NOTES.TXT", &marked(b"shared notes ", 300));
        let mut bytes = std::fs::read(&img).unwrap();
        let at = bytes.windows(11).position(|w| w == b"NOTES   TXT").unwrap();
        // A second entry for the same bytes, as "." (its short name differs).
        let mut twin = bytes[at..at + 32].to_vec();
        twin[..11].copy_from_slice(b"OTHER   TXT");
        bytes[at + 32..at + 64].copy_from_slice(&twin);
        dot_named(&mut bytes, at + 32);
        let mut v = Volume::open(bytes).unwrap();
        assert_eq!(v.wipe("NOTES.TXT"), Ok(Wiped::NameOnly), "{name}");
        assert!(holds(&v.into_disk(), b"shared notes"), "{name}: zeroed");
    }
}

/// Invariant: Zeroing the free space leaves whole a folder's file that a root file's chain runs into past its size.
/// Regression: Clusters past a root file's size are zeroed without looking at the folders' files.
/// Owner: domain
///
/// A root file whose chain runs past its size into the first cluster of
/// a file inside a folder: zeroing the free space leaves that file as it
/// was (or refuses and zeroes nothing).
#[test]
fn a_folders_file_in_a_root_files_chain_past_its_size_survives_zeroing() {
    if !judges() {
        return;
    }
    for (name, args, kib, kind) in volumes() {
        let dir = scratch(&format!("zero-folder-{name}"));
        let img = mkfs(&dir, &args, kib);
        let i = img.to_str().unwrap();
        assert!(mtools("mmd", &["-i", i, "::SUB"]).0);
        let inner = marked(b"folder file ", 600);
        mput(&dir, &img, "SUB/INNER.TXT", &inner);
        mput(&dir, &img, "ROOT.TXT", b"r");
        let mut bytes = std::fs::read(&img).unwrap();
        let u16at = |b: &[u8], o: usize| usize::from(u16::from_le_bytes([b[o], b[o + 1]]));
        let bps = u16at(&bytes, 11);
        let cb = bps * usize::from(bytes[13]);
        let fats = usize::from(bytes[16]);
        let fat_sectors = match kind {
            Kind::Fat16 => u16at(&bytes, 22),
            Kind::Fat32 => u32::from_le_bytes(bytes[36..40].try_into().unwrap()) as usize,
        };
        let fat0 = u16at(&bytes, 14) * bps;
        let root = match kind {
            Kind::Fat16 => u16at(&bytes, 17) * 32,
            Kind::Fat32 => 0,
        };
        let data = fat0 + fats * fat_sectors * bps + root;
        let inner_at = bytes
            .windows(12)
            .position(|w| w == b"folder file ")
            .unwrap();
        let f1 = (inner_at - data) / cb + 2;
        let at = bytes.windows(11).position(|w| w == b"ROOT    TXT").unwrap();
        let r1 = (u16at(&bytes, at + 20) << 16) | u16at(&bytes, at + 26);
        // The FAT entry of the root file's cluster now leads to the folder
        // file's first cluster.
        for k in 0..fats {
            let base = fat0 + k * fat_sectors * bps;
            match kind {
                Kind::Fat16 => {
                    bytes[base + r1 * 2..base + r1 * 2 + 2]
                        .copy_from_slice(&(f1 as u16).to_le_bytes());
                }
                Kind::Fat32 => {
                    let o = base + r1 * 4;
                    let keep = bytes[o + 3] & 0xF0;
                    let mut w = (f1 as u32).to_le_bytes();
                    w[3] = (w[3] & 0x0F) | keep;
                    bytes[o..o + 4].copy_from_slice(&w);
                }
            }
        }
        let mut v = Volume::open(bytes).unwrap();
        assert_eq!(
            v.read_in(&["SUB", "INNER.TXT"], 1 << 20).unwrap(),
            inner,
            "{name}"
        );
        let mut from = 2;
        loop {
            match v.zero_free(from, 1 << 30) {
                Ok(z) if z.done => break,
                Ok(z) => from = z.next,
                Err(_) => break,
            }
        }
        assert_eq!(
            v.read_in(&["SUB", "INNER.TXT"], 1 << 20).unwrap(),
            inner,
            "{name}: the folder's file changed"
        );
    }
}

/// Invariant: A file is not saved or renamed under a name two folders share by case.
/// Regression: The check for a taken name looks only at files, so a vault is written beside two folders that look the same.
/// Owner: domain
#[test]
fn saving_a_vault_under_a_name_two_folders_share_by_case_is_refused() {
    if !judges() {
        return;
    }
    let dir = scratch("folder-twins");
    let img = mkfs(&dir, &["-F", "32", "-s", "1"], 40 * 1024);
    let i = img.to_str().unwrap();
    assert!(mtools("mmd", &["-i", i, "::vault.kdbx"]).0);
    assert!(mtools("mmd", &["-i", i, "::vaulu.kdbx"]).0);
    let mut bytes = std::fs::read(&img).unwrap();
    // The second folder's long name becomes VAULT.KDBX, beside vault.kdbx.
    let at = (0..bytes.len() - 32)
        .step_by(32)
        .find(|&o| bytes[o + 11] == 0x0F && bytes[o + 1] == b'v' && bytes[o + 9] == b'u')
        .unwrap();
    for (k, c) in b"VAULT.KDBX".iter().enumerate() {
        let units = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22];
        bytes[at + units[k]] = *c;
    }
    let mut v = Volume::open(bytes).unwrap();
    assert_eq!(v.list().unwrap().len(), 2);
    assert!(matches!(
        v.create("vault.kdbx", b"vault"),
        Err(Error::Exists)
    ));
    v.create("temp.kdbx", b"vault").unwrap();
    assert!(matches!(
        v.rename("temp.kdbx", "vault.kdbx"),
        Err(Error::Exists)
    ));
    let names: Vec<_> = v
        .list()
        .unwrap()
        .into_iter()
        .map(|e| (e.name, e.dir))
        .collect();
    assert_eq!(
        names.len(),
        3,
        "both folders stay and nothing joins them: {names:?}"
    );
    assert_eq!(v.read("temp.kdbx", 1 << 20).unwrap(), b"vault");
}

/// Invariant: Zeroing the free space beside a folder whose chain loops ends, and the files stay readable.
/// Regression: A folder's chain is walked without a bound, so the zeroing never ends.
/// Owner: domain
#[test]
fn zeroing_the_free_space_with_a_folder_whose_chain_loops_ends_and_leaves_the_volume_usable() {
    if !judges() {
        return;
    }
    let dir = scratch("zero-folder-loop");
    let img = mkfs(&dir, &["-F", "32", "-s", "1"], 40 * 1024);
    let i = img.to_str().unwrap();
    assert!(mtools("mmd", &["-i", i, "::SUB"]).0);
    let keep = pattern(900, 3);
    mput(&dir, &img, "KEEP.BIN", &keep);
    let mut bytes = std::fs::read(&img).unwrap();
    let at = bytes.windows(11).position(|w| w == b"SUB        ").unwrap();
    let lo = u16::from_le_bytes([bytes[at + 26], bytes[at + 27]]);
    let hi = u16::from_le_bytes([bytes[at + 20], bytes[at + 21]]);
    let first = (u32::from(hi) << 16) | u32::from(lo);
    // The folder's one cluster is followed by itself.
    set_fat32(&mut bytes, first, first);
    let mut v = Volume::open(Reads { bytes, reads: 0 }).unwrap();
    let mut from = 2;
    let mut done = false;
    for _ in 0..50 {
        match v.zero_free(from, 1 << 30) {
            Ok(z) if z.done => {
                done = true;
                break;
            }
            Ok(z) => from = z.next,
            // The loop is refused, not walked.
            Err(Error::Corrupt(_)) => {
                done = true;
                break;
            }
            Err(e) => panic!("{e:?}"),
        }
    }
    assert!(done, "zeroing did not end");
    assert_eq!(v.read("KEEP.BIN", 1 << 20).unwrap(), keep);
}
