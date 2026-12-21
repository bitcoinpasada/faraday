//! The boot report's device-nodes block (`--boot-report`): every entry
//! of `/dev/dri` with its kind, its mode as `ls -l` prints it, its owner
//! and group as numbers and, for a device, its major and minor, so a dev
//! card shows without a serial console that the screen's nodes belong to
//! root alone (mode `crw-------`, owner 0, group 0).

use std::fs::Metadata;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::Path;

/// The most entries listed: `/dev/dri` holds a few nodes.
const MAX_ENTRIES: usize = 256;

/// The block for the machine whose files are under `root`. Costs a read
/// of `/dev/dri` and one `lstat` per entry.
pub fn block(root: &Path) -> String {
    let mut out = String::from("\n== device nodes ==\n");
    let dir = root.join("dev/dri");
    let Ok(read) = std::fs::read_dir(&dir) else {
        out.push_str("/dev/dri absent\n");
        return out;
    };
    let mut names: Vec<String> = read
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    if names.is_empty() {
        out.push_str("/dev/dri empty\n");
    }
    for name in names.iter().take(MAX_ENTRIES) {
        match std::fs::symlink_metadata(dir.join(name)) {
            Ok(m) => out.push_str(&line(name, &m)),
            Err(_) => out.push_str(&format!("/dev/dri/{name} unreadable\n")),
        }
    }
    out
}

/// One entry: `/dev/dri/card0 char crw------- uid 0 gid 0 226:0`.
fn line(name: &str, m: &Metadata) -> String {
    let t = m.file_type();
    let (kind, c) = if t.is_char_device() {
        ("char", 'c')
    } else if t.is_block_device() {
        ("block", 'b')
    } else if t.is_dir() {
        ("other", 'd')
    } else if t.is_symlink() {
        ("other", 'l')
    } else if t.is_file() {
        ("other", '-')
    } else {
        ("other", '?')
    };
    let mut s = format!(
        "/dev/dri/{name} {kind} {c}{} uid {} gid {}",
        mode(m.mode()),
        m.uid(),
        m.gid()
    );
    if t.is_char_device() || t.is_block_device() {
        let (major, minor) = split(m.rdev());
        s.push_str(&format!(" {major}:{minor}"));
    }
    s.push('\n');
    s
}

/// The nine permission characters of `mode`, with `s`, `S`, `t` and `T`
/// for setuid, setgid and sticky as `ls -l` prints them.
fn mode(m: u32) -> String {
    let mut s = String::new();
    for (i, who) in [(6, 0o4000), (3, 0o2000), (0, 0o1000)] {
        let bits = (m >> i) & 7;
        let special = m & who != 0;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        s.push(match (bits & 1 != 0, special, i) {
            (true, true, 0) => 't',
            (false, true, 0) => 'T',
            (true, true, _) => 's',
            (false, true, _) => 'S',
            (true, false, _) => 'x',
            (false, false, _) => '-',
        });
    }
    s
}

/// A device number's major and minor (Linux's `major()` and `minor()`).
fn split(dev: u64) -> (u64, u64) {
    let major = ((dev >> 32) & 0xffff_f000) | ((dev >> 8) & 0xfff);
    let minor = ((dev >> 12) & 0xffff_ff00) | (dev & 0xff);
    (major, minor)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A node's permissions are told as `ls -l` prints them, setuid, setgid and sticky among them.
    /// Regression: The three groups are read in the wrong order, so a node only root can open is told as open to all.
    /// Owner: adapter
    #[test]
    fn a_mode_reads_as_ls_prints_it() {
        for (bits, text) in [
            (0o600, "rw-------"),
            (0o640, "rw-r-----"),
            (0o4755, "rwsr-xr-x"),
            (0o2644, "rw-r-Sr--"),
            (0o1777, "rwxrwxrwt"),
            (0o1666, "rw-rw-rwT"),
        ] {
            assert_eq!(mode(bits), text);
        }
    }

    /// Invariant: A device number is told as the major and minor the kernel gives it, large ones too.
    /// Regression: Only the low bits of each are read, so a node past the first 256 minors is told as another one.
    /// Owner: adapter
    #[test]
    fn a_device_number_splits_into_major_and_minor() {
        // card0 on a Pi is 226:0, renderD128 is 226:128.
        assert_eq!(split(0xe200), (226, 0));
        assert_eq!(split(0xe280), (226, 128));
        // makedev(0x12345, 0x6789a), as the kernel's headers pack it.
        assert_eq!(split(0x0001_2000_6783_459a), (0x12345, 0x6789a));
    }
}
