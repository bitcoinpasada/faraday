//! The leak scan: it finds a planted secret in a live block, and passes a run without one.

use faraday_leak_scan::Leak;

#[global_allocator]
static LEAK: Leak = Leak::new();

const SECRET: &[u8] = b"leak scan planted secret 7f3a9c41";

/// Invariant: The scan finds a planted secret in a live block of an armed thread, and finds nothing once the block is freed or when nothing was planted.
/// Regression: The scan reports a freed block as live, or misses a live one.
/// Owner: app
#[test]
fn a_planted_secret_is_found_while_live_and_not_after() {
    Leak::arm();
    Leak::watch(SECRET);
    assert!(!Leak::live(), "nothing is planted yet");
    let planted = SECRET.to_vec();
    assert!(Leak::live(), "a live copy is found");
    drop(planted);
    assert!(!Leak::live(), "a freed copy is not a live block");
}

/// Invariant: `drop_checked` reports a form in the blocks the one value it drops freed, and in no other.
/// Regression: `drop_checked` reports a form in a block the dropped value did not own.
/// Owner: app
#[test]
fn a_drop_is_checked_for_its_own_blocks_only() {
    Leak::watch(SECRET);
    let other = SECRET.to_vec();
    assert!(!Leak::drop_checked(vec![1u8, 2, 3]));
    assert!(Leak::drop_checked(SECRET.to_vec()));
    drop(other);
}

/// A value that zeroes what it holds as it drops.
struct Wipes(Vec<u8>);

impl Drop for Wipes {
    fn drop(&mut self) {
        self.0.fill(0);
        std::hint::black_box(&self.0);
    }
}

/// Invariant: `wiped` answers that a value which zeroes what it holds wipes it, and that one which leaves it in the block it frees does not.
/// Regression: `wiped` answers yes whatever the drop freed, so every secret type's wipe test passes with no wipe.
/// Owner: app
#[test]
fn a_value_that_keeps_its_bytes_is_not_wiped() {
    assert!(Leak::wiped(SECRET, || Wipes(SECRET.to_vec())));
    assert!(!Leak::wiped(SECRET, || SECRET.to_vec()));
}

/// Invariant: A call of `wiped` leaves the watched forms as they were.
/// Regression: `wiped` keeps watching its own form alone, so a later look for the first secret finds nothing and passes.
/// Owner: app
#[test]
fn a_wipe_check_leaves_the_forms_watched() {
    Leak::arm();
    Leak::watch(SECRET);
    let _ = Leak::wiped(b"another planted form 5d2e", || {
        Wipes(b"another planted form 5d2e".to_vec())
    });
    Leak::arm();
    let planted = SECRET.to_vec();
    assert!(Leak::live(), "the first form is still looked for");
    drop(planted);
}

/// Invariant: `wiped` refuses a value that never held the form, on a thread the test armed itself too.
/// Regression: The scan counts its own copy of the form as the value's, so a value that holds no secret passes its wipe test.
/// Owner: app
#[test]
#[should_panic(expected = "never held the planted form")]
fn a_value_that_never_held_the_form_is_refused_on_an_armed_thread() {
    Leak::arm();
    let _ = Leak::wiped(SECRET, || 7u32);
}
