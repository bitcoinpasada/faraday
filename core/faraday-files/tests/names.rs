//! The names a file may be given on a stick: ones every system that reads
//! a FAT volume can open, so a file received under a name Windows cannot
//! hold is refused rather than written.

use faraday_files::{checked, checked_for_write};

/// Invariant: A name Windows cannot open, a reserved device name such as CON or COM1 among them, is refused for a file being written.
/// Regression: Only the characters Windows refuses are checked, so a device name such as CON or COM1 is written and cannot be opened there (main 2efdf3d57).
/// Owner: domain
#[test]
fn a_name_windows_cannot_open_is_refused() {
    for bad in [
        "wallet:backup.psbt",
        "a<b.txt",
        "a>b.txt",
        "a\"b.txt",
        "a|b.txt",
        "a?b.txt",
        "a*b.txt",
        "tab\there.txt",
        "ends-in-dot.",
        "ends-in-space.txt ",
        "CON",
        "con.txt",
        "Prn.psbt",
        "AUX",
        "nul.json",
        "COM1",
        "com9.txt",
        "LPT1.psbt",
        "lpt9",
    ] {
        assert!(checked_for_write(bad).is_err(), "{bad:?} was accepted");
    }
}

/// Invariant: Ordinary names, those that only begin like a device name among them, are taken for reading and writing.
/// Regression: The device-name check matches a name's start, so console.txt or COM10.txt is refused.
/// Owner: domain
#[test]
fn ordinary_names_are_taken() {
    for good in [
        "savings-unsigned.psbt",
        "wallet.txt",
        "console.txt",
        "COM10.txt",
        "com.txt",
        "auxiliary",
        "a b.psbt",
    ] {
        assert_eq!(checked_for_write(good), Ok(good));
        assert_eq!(checked(good), Ok(good));
    }
}

/// Invariant: A file already on a stick under a name Windows cannot open is still read and removed.
/// Regression: The write-time name rules are applied to every name read, so a file another system wrote cannot be read or removed.
/// Owner: domain
/// A file already on a stick under a name Windows cannot open is still
/// read and removed: only a name being written is held to its rules.
#[test]
fn a_name_already_on_a_stick_is_still_read_and_removed() {
    for name in ["aux.psbt", "CON", "a:b.txt", "ends-in-dot."] {
        assert_eq!(checked(name), Ok(name), "{name}");
    }
    assert!(checked(".hidden").is_err());
    assert!(checked("a/b").is_err());
}

/// Invariant: An empty name is refused with the app's own words, not the operating system's message.
/// Regression: An empty name reaches the operating system and comes back in its words.
/// Owner: domain
///
/// An empty name is refused in the app's words, never the operating system's message.
#[test]
fn an_empty_name_is_refused_in_the_apps_words() {
    use faraday_strings::EN;
    assert_eq!(
        checked("").unwrap_err(),
        faraday_text::Text::fill(EN.files_not_a_name, &[""])
    );
}
