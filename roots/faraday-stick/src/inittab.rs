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
