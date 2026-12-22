//! The names a file on a stick may take: what the Rename popup refuses, and the free name Keep
//! both and Save beside write under.

use faraday_text::Text;

use crate::names::{NameRefusal, checked, free_name};

/// Invariant: A name typed for a file is refused, for its own reason, when it is empty, starts with a dot, holds a character FAT or Windows cannot, is longer than 255 characters with its extension, or is one Windows takes for a device whatever its extension; any other is used, the spaces round it dropped.
/// Regression: A file was renamed to a name another computer cannot open, or the longest name allowed was refused.
/// Owner: app
#[test]
fn a_name_a_computer_cannot_open_is_refused_by_its_reason() {
    use NameRefusal::{Character, Device, Dot, Empty, Long};
    let long = "a".repeat(251);
    for (stem, ext, made) in [
        ("  memo ", ".txt", Ok("memo.txt")),
        ("  ", ".txt", Err(Empty)),
        (".memo", ".txt", Err(Dot)),
        ("me/mo", ".txt", Err(Character)),
        ("me\nmo", ".txt", Err(Character)),
        (&long, ".txt", Ok("")),
        (&format!("{long}a"), ".txt", Err(Long)),
        ("con", ".txt", Err(Device)),
        ("LPT9.old", ".txt", Err(Device)),
        ("com0", ".txt", Ok("com0.txt")),
        ("console", "", Ok("console")),
    ] {
        let got = checked(stem, ext);
        match made {
            // The longest name: only that it is used.
            Ok("") => assert!(got.is_ok()),
            Ok(name) => assert_eq!(got.as_deref(), Ok(name)),
            Err(why) => assert_eq!(got, Err(why), "{stem}{ext}"),
        }
    }
}

/// Invariant: A file kept beside another takes the first free name, its number before the extension, and no name that differs from one on the stick only in its letters' case.
/// Regression: Keep both named a file as one already on the stick, which FAT holds as the same name, or changed its extension.
/// Owner: app
#[test]
fn a_file_kept_beside_takes_the_first_free_name() {
    for (taken, name, free) in [
        (&["b.txt"][..], "a.txt", "a.txt"),
        (&["A.TXT"], "a.txt", "a-2.txt"),
        (&["a.txt", "A-2.txt"], "a.txt", "a-3.txt"),
        (&["notes"], "notes", "notes-2"),
        (&[".hidden"], ".hidden", ".hidden-2"),
    ] {
        assert_eq!(free_name(taken, name), Text::of(free));
    }
}
