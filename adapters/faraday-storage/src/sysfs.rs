//! What the shells read of the machine from the kernel's files (02 P30): the screen's EDID in
//! `/sys/class/drm` and the figures of `/proc/meminfo`. The device's shell and the desktop's
//! read the same files the same way, here; each is told only what it reads.

use std::path::{Path, PathBuf};

/// The EDID of the first connected screen under `root` (`/sys/class/drm`), where a Pi's HDMI
/// screen says what it is, which the kernel's vc4 read over the HDMI bus, and where a laptop's
/// own panel is. A connector that cannot be read is passed over. Empty when no connector is
/// connected or none holds an EDID, as on every image without DRM.
#[must_use]
pub fn drm_edid(root: &Path) -> Vec<u8> {
    scan(root, false).unwrap_or_default()
}

/// [`drm_edid`] for a watch, but `None` when the look itself failed: the directory cannot be
/// listed, or a connector's status or a connected connector's EDID cannot be read. A failed look
/// is not "no screen" (06 section 7).
#[must_use]
pub fn drm_edid_read(root: &Path) -> Option<Vec<u8>> {
    scan(root, true)
}

/// The connectors of the DRM class directory `root`, a laptop's own panel (`eDP`) first and the
/// others by name: `card0-HDMI-A-1` and the like, not the card itself.
fn connectors(root: &Path) -> Option<Vec<PathBuf>> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("card") && n.contains('-'))
        })
        .collect();
    found.sort();
    found.sort_by_key(|p| !p.to_string_lossy().contains("eDP"));
    Some(found)
}

/// The look: the first connected connector's EDID that is not empty. `strict` fails the look
/// where a file cannot be read, and passes the connector over otherwise.
fn scan(root: &Path, strict: bool) -> Option<Vec<u8>> {
    for c in connectors(root)? {
        let status = match std::fs::read_to_string(c.join("status")) {
            Ok(s) => s,
            Err(_) if strict => return None,
            Err(_) => continue,
        };
        if status.trim() != "connected" {
            continue;
        }
        match std::fs::read(c.join("edid")) {
            Ok(edid) if !edid.is_empty() => return Some(edid),
            Ok(_) => {}
            Err(_) if strict => return None,
            Err(_) => {}
        }
    }
    Some(Vec::new())
}

/// The figure of `key` (`MemTotal:`, `MemAvailable:`) in the text of `/proc/meminfo`, in MiB.
#[must_use]
pub fn meminfo_mib(info: &str, key: &str) -> Option<u32> {
    let line = info.lines().find(|l| l.starts_with(key))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    u32::try_from(kib / 1024).ok()
}

/// This machine's total memory in MiB, from `/proc/meminfo`.
#[must_use]
pub fn total_mib() -> Option<u32> {
    meminfo_mib(&std::fs::read_to_string("/proc/meminfo").ok()?, "MemTotal:")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tree(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("faraday-sysfs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn connector(root: &Path, name: &str, status: &str, edid: &[u8]) {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("status"), format!("{status}\n")).unwrap();
        fs::write(dir.join("edid"), edid).unwrap();
    }

    /// Invariant: the screen's EDID is the first connected connector's, a laptop's own panel before an external one, and a connector that is not connected or holds none is passed over.
    /// Regression: the desktop shell read a disconnected connector's EDID and took an external screen's size for the laptop's.
    /// Owner: adapter
    #[test]
    fn the_edid_is_the_first_connected_connectors_with_the_laptops_own_panel_first() {
        let root = tree("order");
        connector(&root, "card0-DP-1", "connected", &[1; 128]);
        connector(&root, "card0-HDMI-A-1", "disconnected", &[2; 128]);
        connector(&root, "card0-eDP-1", "connected", &[3; 128]);
        assert_eq!(drm_edid(&root), vec![3u8; 128]);
        assert_eq!(drm_edid_read(&root), Some(vec![3u8; 128]));
        fs::remove_dir_all(root.join("card0-eDP-1")).unwrap();
        assert_eq!(drm_edid(&root), vec![1u8; 128]);
        connector(&root, "card0-DP-1", "connected", &[]);
        assert_eq!(drm_edid(&root), Vec::<u8>::new());
        let _ = fs::remove_dir_all(&root);
    }

    /// Invariant: a look that failed is told apart from a screen that is not there: the lenient read passes an unreadable connector over, the watch's read says the look failed.
    /// Regression: a connector that could not be read was taken for "no screen" by the device check's watch.
    /// Owner: adapter
    #[test]
    fn a_look_that_failed_is_not_no_screen() {
        let root = tree("failed");
        connector(&root, "card0-DP-1", "connected", &[]);
        fs::remove_file(root.join("card0-DP-1").join("edid")).unwrap();
        connector(&root, "card0-HDMI-A-1", "connected", &[5; 128]);
        assert_eq!(drm_edid(&root), vec![5u8; 128]);
        assert_eq!(drm_edid_read(&root), None);
        assert_eq!(drm_edid_read(&root.join("nowhere")), None);
        assert_eq!(drm_edid(&root.join("nowhere")), Vec::<u8>::new());
        let _ = fs::remove_dir_all(&root);
    }

    /// Invariant: the memory figures are read in MiB from the kernel's kibibytes, the same way for each key.
    /// Regression: two readers of `/proc/meminfo`, one for the total and one for what is free.
    /// Owner: adapter
    #[test]
    fn a_meminfo_figure_is_read_in_mib() {
        let info = "MemTotal:       8192000 kB\nMemAvailable:   2048 kB\n";
        assert_eq!(meminfo_mib(info, "MemTotal:"), Some(8000));
        assert_eq!(meminfo_mib(info, "MemAvailable:"), Some(2));
        assert_eq!(meminfo_mib(info, "MemFree:"), None);
    }
}
