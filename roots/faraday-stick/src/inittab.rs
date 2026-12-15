//! What init does when the app exits (the image's inittabs, read as text), against the statuses
//! the stick adapter ends the process with.

use faraday_stick_adapter::{RESTART_CODE, RESTART_COMPUTER_CODE};

const RELEASE: &str = include_str!("../../../build/image/common/rootfs-overlay/etc/inittab");
const DEV: &str = include_str!("../../../build/image/variants/dev/inittab.in");

/// The app's command line of an inittab: the entry that starts `/usr/bin/faraday`.
fn app_entry(inittab: &str) -> &str {
    inittab
        .lines()
        .find(|l| !l.starts_with('#') && l.contains("/usr/bin/faraday "))
        .expect("an entry that starts the app")
}

/// Invariant: a lock starts a new process, a restart status restarts the computer, and any other exit powers off.
/// Regression: a lock that powers the device off, or an exit status that restarts instead of powering off.
/// Owner: root
#[test]
fn an_exit_locks_restarts_or_powers_off_as_the_status_says() {
    for (name, inittab) in [("release", RELEASE), ("dev", DEV)] {
        let entry = app_entry(inittab);
        assert!(
            entry.contains(&format!("-eq {RESTART_CODE} ]")),
            "{name}: only the lock status loops the app"
        );
        assert!(
            entry.contains(&format!("$code -eq {RESTART_COMPUTER_CODE} ]")),
            "{name}: the restart status restarts the computer"
        );
        let (restart, off) = entry
            .split_once("/sbin/reboot -f")
            .expect("a reboot branch");
        assert!(
            restart.contains(&format!("-eq {RESTART_COMPUTER_CODE} ]")) && off.contains("else")
        );
        assert!(off.contains("/sbin/poweroff -f"), "{name}: else powers off");
        assert!(
            !restart.contains("/sbin/poweroff"),
            "{name}: nothing powers off before the restart branch"
        );
    }
}

/// Invariant: once the app's loop ends for any status but a lock, init marks the disk process to stop, ends it, syncs and drops the page cache, and only then restarts or powers off; inside the loop, between one lock and the next process, it does none of these.
/// Regression: a restart that keeps the memory powered left the disk process running and the page cache of a stick's files in memory (main 3766e236a).
/// Owner: root
#[test]
fn the_disk_process_ends_and_the_cache_drops_before_a_restart_or_power_off() {
    for (name, inittab) in [("release", RELEASE), ("dev", DEV)] {
        let entry = app_entry(inittab);
        let (lock_loop, after) = entry.split_once("done;").expect("the app's loop");
        let steps = [
            ": > /run/faraday-disk-stop",
            "/usr/bin/killall faraday-disk",
            "sync;",
            "echo 3 > /proc/sys/vm/drop_caches",
            "/sbin/reboot -f",
        ];
        let mut from = 0;
        for step in steps {
            let at = after[from..]
                .find(step)
                .unwrap_or_else(|| panic!("{name}: `{step}` after the loop, in order"));
            from += at + step.len();
        }
        assert!(
            after[from..].contains("/sbin/poweroff -f"),
            "{name}: the power-off comes after the cache drop"
        );
        for step in &steps[..4] {
            assert!(!lock_loop.contains(step), "{name}: a lock does `{step}`");
        }
    }
}
