//! The stand-in machine the disk process's tests run over: `sys/` and `dev/` in a directory of the
//! test's own, partitions as image files. A partition is handed out when its node can be opened
//! read-write.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

use faraday_crypto::work::{Compute, Hooks};
use faraday_disk::Disks;
use faraday_files::OnTaken;
use faraday_files::proto::{Request, Response, Stick};
use faraday_text::Text;

/// A token for the reads these tests ask, counting nothing: the disk
/// process draws nothing. Cheap.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-disk's tests, which cannot reach faraday-core's testkit"
)]
pub fn compute() -> Compute {
    Compute::new(Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

/// A 4 MiB FAT16 volume with this label, as `mkfs.fat` would make one:
/// 512-byte sectors and clusters, two FATs, a 512-entry root.
pub fn fat16(label: &str) -> Vec<u8> {
    let total: u32 = 8192;
    let mut b = vec![0u8; total as usize * 512];
    let fat_sectors: u16 = 32;
    b[0..3].copy_from_slice(&[0xEB, 0x3C, 0x90]);
    b[3..11].copy_from_slice(b"mkfs.fat");
    b[11..13].copy_from_slice(&512u16.to_le_bytes());
    b[13] = 1;
    b[14..16].copy_from_slice(&1u16.to_le_bytes());
    b[16] = 2;
    b[17..19].copy_from_slice(&512u16.to_le_bytes());
    b[19..21].copy_from_slice(&(total as u16).to_le_bytes());
    b[21] = 0xF8;
    b[22..24].copy_from_slice(&fat_sectors.to_le_bytes());
    b[38] = 0x29;
    let mut l = [b' '; 11];
    l[..label.len()].copy_from_slice(label.as_bytes());
    b[43..54].copy_from_slice(&l);
    b[54..62].copy_from_slice(b"FAT16   ");
    b[510] = 0x55;
    b[511] = 0xAA;
    for fat in 0..2usize {
        let at = 512 + fat * usize::from(fat_sectors) * 512;
        b[at..at + 4].copy_from_slice(&[0xF8, 0xFF, 0xFF, 0xFF]);
    }
    b
}

/// An exFAT volume's boot sector, which Faraday does not read.
pub fn exfat() -> Vec<u8> {
    let mut b = vec![0u8; 1 << 20];
    b[0..3].copy_from_slice(&[0xEB, 0x76, 0x90]);
    b[3..11].copy_from_slice(b"EXFAT   ");
    b[510] = 0x55;
    b[511] = 0xAA;
    b
}

/// A stand-in machine: `sys/` and `dev/` under a fresh directory.
pub struct Machine {
    pub root: PathBuf,
}

impl Machine {
    pub fn new(name: &str) -> Machine {
        let root = std::env::temp_dir().join(format!("faraday-disk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sys/class/block")).unwrap();
        fs::create_dir_all(root.join("dev")).unwrap();
        Machine { root }
    }

    pub fn sys(&self) -> PathBuf {
        self.root.join("sys")
    }

    pub fn dev(&self) -> PathBuf {
        self.root.join("dev")
    }

    /// The disk process told which medium the machine started from, by
    /// the record `record` as the finder writes it, with the image's data
    /// serial `image_serial`.
    pub fn disks(&self, record: &str, image_serial: Option<u32>) -> Disks {
        let at = self.root.join("exchange");
        fs::write(&at, record).unwrap();
        Disks::new(&self.sys(), &self.dev()).with_medium(&at, image_serial)
    }

    /// A USB disk with these partitions: (partition name, image, handed
    /// out).
    pub fn disk(&self, disk: &str, seq: u32, parts: &[(&str, Vec<u8>, bool)]) {
        self.disk_on("usb", disk, seq, parts);
    }

    /// A disk on `bus` with these partitions, as [`Machine::disk`]'s.
    pub fn disk_on(&self, bus: &str, disk: &str, seq: u32, parts: &[(&str, Vec<u8>, bool)]) {
        let d = self.root.join("sys/devices").join(bus).join(disk);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("diskseq"), format!("{seq}\n")).unwrap();
        let _ = fs::remove_file(self.root.join("sys/class/block").join(disk));
        symlink(&d, self.root.join("sys/class/block").join(disk)).unwrap();
        fs::write(self.dev().join(disk), b"whole disk").unwrap();
        for (k, (partname, image, handed)) in parts.iter().enumerate() {
            // The kernel puts a `p` between a disk name ending in a digit
            // and the partition number.
            let p = if disk.ends_with(|c: char| c.is_ascii_digit()) {
                "p"
            } else {
                ""
            };
            let node = format!("{disk}{p}{}", k + 1);
            let p = d.join(&node);
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("partition"), format!("{}\n", k + 1)).unwrap();
            fs::write(
                p.join("uevent"),
                format!("DEVNAME={node}\nPARTNAME={partname}\n"),
            )
            .unwrap();
            let link = self.root.join("sys/class/block").join(&node);
            let _ = fs::remove_file(&link);
            symlink(&p, &link).unwrap();
            let dev = self.dev().join(&node);
            fs::write(&dev, image).unwrap();
            let mode = if *handed { 0o600 } else { 0o000 };
            fs::set_permissions(&dev, fs::Permissions::from_mode(mode)).unwrap();
        }
    }
}

impl Machine {
    /// Marks a partition or a disk read-only, as the kernel does for a
    /// card with its lock switch set.
    pub fn read_only(&self, disk: &str, part: Option<&str>) {
        let d = self.root.join("sys/devices/usb").join(disk);
        let at = match part {
            Some(p) => d.join(p),
            None => d,
        };
        fs::write(at.join("ro"), "1\n").unwrap();
    }

    /// What a disk reports under `device/` and `size`; `None` writes no file.
    pub fn reports(&self, disk: &str, files: &[(&str, &str)]) {
        let d = self.root.join("sys/devices/usb").join(disk);
        fs::create_dir_all(d.join("device")).unwrap();
        for (name, text) in files {
            match *name {
                "size" => fs::write(d.join("size"), text).unwrap(),
                _ => fs::write(d.join("device").join(name), text).unwrap(),
            }
        }
    }

    /// A USB disk with no partition table: the whole disk is the volume.
    pub fn bare(&self, disk: &str, seq: u32, image: Vec<u8>, sectors: u64) {
        let d = self.root.join("sys/devices/usb").join(disk);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("diskseq"), format!("{seq}\n")).unwrap();
        fs::write(d.join("size"), format!("{sectors}\n")).unwrap();
        let _ = fs::remove_file(self.root.join("sys/class/block").join(disk));
        symlink(&d, self.root.join("sys/class/block").join(disk)).unwrap();
        let dev = self.dev().join(disk);
        fs::write(&dev, image).unwrap();
        fs::set_permissions(&dev, fs::Permissions::from_mode(0o600)).unwrap();
    }
}

impl Drop for Machine {
    /// The tree is a test's own; leaving it fills the temp directory.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub fn sticks(r: Response) -> Vec<Stick> {
    match r {
        Response::Sticks(s) => s,
        other => panic!("not a listing: {other:?}"),
    }
}

/// A read of the whole file `name`.
pub fn read(stick: &str, name: &str) -> Request {
    Request::Read {
        stick: Text::of(stick),
        name: Text::of(name),
    }
}

/// A piece of the file `name`, from `at`, of `total` bytes in all.
pub fn piece(stick: &str, name: &str, at: u64, total: u64, bytes: &[u8]) -> Request {
    Request::Piece {
        stick: Text::of(stick),
        name: Text::of(name),
        at,
        total,
        bytes: bytes.to_vec(),
    }
}

/// The last piece of the file `name`, of `total` bytes in all, which writes it over one of that
/// name; the whole file where `bytes` is `total` long.
pub fn last(stick: &str, name: &str, total: u64, bytes: &[u8]) -> Request {
    Request::Write {
        stick: Text::of(stick),
        name: Text::of(name),
        copies: Vec::new(),
        replace: true,
        renamed: false,
        on_taken: OnTaken::Beside,
        total,
        bytes: bytes.to_vec(),
    }
}

/// The whole file `name` as the disk process reads it.
pub fn read_all(d: &mut Disks, c: &Compute, stick: &str, name: &str) -> Vec<u8> {
    match d.handle(c, read(stick, name)) {
        Response::Bytes(bytes) => bytes,
        other => panic!("{other:?}"),
    }
}
