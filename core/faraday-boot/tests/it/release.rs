//! A stick's version read out of its boot partition's bytes, as Faraday
//! Starter reads it: a PC stick's bzImage carrying the release string in
//! its setup code, a Pi card's build file, and a stick made before
//! Faraday put a version there.

use faraday_boot::{MAX_RELEASE, find_release, holds_release};

const RELEASE: &str = "6.6.84-faraday-0.2.0+4d0680b1a2b3";
/// The bytes of a stand-in boot partition.
const LEN: usize = 1 << 19;

/// Bytes that are not text: no byte has its high bit clear, so no
/// release string turns up by chance.
fn noise(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u32).wrapping_mul(2_654_435_761).to_le_bytes()[3] ^ seed | 0x80)
        .collect()
}

/// A PC stick's boot partition: the bzImage's kernel_version string,
/// `6.6.84… (user@host) #1 …`, after a FAT and a PE header's worth of
/// other bytes.
fn stick_boot(release: &str) -> Vec<u8> {
    let mut b = noise(LEN, 1);
    let at = 300_000;
    let text = format!("{release} (user@host) #1 SMP PREEMPT_DYNAMIC\0");
    b[at - 1] = 0;
    b[at..at + text.len()].copy_from_slice(text.as_bytes());
    b
}

/// A Pi card's boot partition: a compressed kernel and the build file
/// (`faraday-build.txt`: the release string and a newline).
fn pi_boot(release: &str) -> Vec<u8> {
    let mut b = noise(LEN, 2);
    let at = LEN / 3;
    let text = format!("{release}\n");
    b[at..at + text.len()].copy_from_slice(text.as_bytes());
    b
}

/// Invariant: Only a whole release string is taken: one cut off at the end of the bytes, longer than the kernel allows, or not starting with a digit is passed over, and the whole one after it is found.
/// Regression: A string cut off at the end of a piece read is taken as whole, so a stick shows a version it does not hold.
/// Owner: domain
#[test]
fn only_a_whole_release_string_is_taken() {
    // Cut off at the end of the bytes: not known to be whole.
    let cut = format!("\0{RELEASE}");
    assert_eq!(find_release(cut.as_bytes()), None);
    // Longer than the kernel allows.
    for over in [1, MAX_RELEASE] {
        let more = "a".repeat(MAX_RELEASE - RELEASE.len() + over);
        let long = format!("\0{RELEASE}{more}\0");
        assert_eq!(find_release(long.as_bytes()), None, "{over} too long");
    }
    // Not starting with a digit.
    assert_eq!(find_release(b"\0x-faraday-0.2.0\0"), None);
    // The first whole one, past one that is not.
    let two = format!("\0x-faraday-0.1.0\0{RELEASE}\0");
    assert_eq!(find_release(two.as_bytes()).as_deref(), Some(RELEASE));
}

/// Invariant: The device knows the stick it started from by the running build's whole release string, wherever it is in the boot partition, and takes no other build for it.
/// Regression: The strings are compared by their start, or only the first one found is, so another build's stick is taken for the one the device started from.
/// Owner: domain
///
/// The device knows the stick it started from by the build its boot
/// partition holds (`docs/STICK-IDENTITY.md` §5.2): the running kernel's
/// release string, and no other build's, a dev build's included.
#[test]
fn a_stick_holds_the_running_build_or_another() {
    assert!(holds_release(&stick_boot(RELEASE), RELEASE));
    assert!(holds_release(&pi_boot(RELEASE), RELEASE));
    let dev = "6.6.84-faraday-0.2.0+4d0680b1a2b3.dev";
    assert!(!holds_release(&stick_boot(dev), RELEASE));
    assert!(!holds_release(&stick_boot(RELEASE), dev));
    assert!(!holds_release(&noise(LEN, 4), RELEASE));
    // Another build's string first, then this one's.
    let both = format!("\x006.6.84-faraday-0.1.9\0{RELEASE}\0");
    assert!(holds_release(both.as_bytes(), RELEASE));
}
