//! The release's image list `IMAGES` (`docs/IMAGES.md` §4): a good one
//! read, a malformed one refused with its line and why, and what a file's
//! name says about it.

use faraday_payload::{ImageList, ImageListFault, NameClass};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const SUM_A: &str = "d7e055e6f9f0d8a3c019d1e6b272b793dd607c3929a2a8f922cee3a5eae71c4f";
const BOOT: &str = "5e884898da28047151d0e56f8dc6292773603d0d6aabbdd62a11ef721d1542d8";
const PI_BOOT: &str = "6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b";
const SUM_B: &str = "c3a69d3c8e5599d5dc08dc6780f76b30a8e4d53082a85d40c6cd2effd28dfb0c";

fn header() -> String {
    format!("# Faraday 0.3.0 images, commit {COMMIT}\n")
}

fn pi_line() -> String {
    format!(
        "faraday-pi-0.3.0.img.xz\t{SUM_A}\t{SUM_B}\tpi3\tany\tPi 3B, Pi 3B+, Pi Zero 2 W\t4096\t0.3.0\t{PI_BOOT}\n"
    )
}

fn stick_line() -> String {
    format!(
        "faraday-stick-0.3.0-x86_64-uefi.img.xz\t{SUM_B}\t{SUM_A}\tx86_64-uefi\tefi-framebuffer\tPC\t8192\t0.3.0\t{BOOT}\n"
    )
}

/// A good list of two images.
pub fn list() -> String {
    format!("{}{}{}", header(), stick_line(), pi_line())
}

/// Invariant: The image list gives each image's file, sums, platform, screen, boards, size, build and boot sum as its line states them.
/// Regression: Two fields of a line are swapped or one is skipped, so a download is checked against another file's sum.
/// Owner: domain
#[test]
fn a_release_list_is_read() {
    let list = ImageList::parse(list().as_bytes()).expect("good");
    assert_eq!((list.version(), list.commit()), ("0.3.0", COMMIT));
    let files: Vec<&str> = list.images().iter().map(|i| i.file.as_str()).collect();
    assert_eq!(
        files,
        [
            "faraday-stick-0.3.0-x86_64-uefi.img.xz",
            "faraday-pi-0.3.0.img.xz"
        ]
    );
    let pi = &list.images()[1];
    assert_eq!((pi.board.as_str(), pi.panel.as_str()), ("pi3", "any"));
    assert_eq!(pi.starts, ["Pi 3B", "Pi 3B+", "Pi Zero 2 W"]);
    assert_eq!((pi.inner_size, pi.build_id.as_str()), (4096, "0.3.0"));
    let sums = [Some(pi.xz_sha256), Some(pi.img_sha256), pi.boot_sha256];
    assert_eq!(
        sums.map(|s| s.expect("a sum").to_string()),
        [SUM_A, SUM_B, PI_BOOT]
    );
}

/// Invariant: A malformed image list is refused, each fault with its own line and what is wrong with it.
/// Regression: A check of a line is dropped or a line is counted from another place, so a list with a path in a name or no boot sum is built into the Starter.
/// Owner: domain
#[test]
fn a_malformed_list_says_which_line_and_why() {
    use ImageListFault as F;
    let (header, stick, pi) = (header(), stick_line(), pi_line());
    // The Pi's line, second of the list, with one part of it changed.
    let pi_with = |from: &str, to: &str| {
        assert!(pi.contains(from), "{from}");
        format!("{header}{stick}{}", pi.replacen(from, to, 1))
    };
    for (text, line, fault) in [
        ("# Faraday 0.3.0 images\n".to_owned(), 1, F::Header),
        (list().replacen(COMMIT, &COMMIT[1..], 1), 1, F::Header),
        (header.clone(), 2, F::NoImages),
        (format!("{header}{stick}\n{pi}"), 3, F::EmptyLine),
        (format!("{header}{pi}{pi}"), 3, F::Duplicate),
        // A list from before the size, build and boot sum were added.
        (
            pi_with(&format!("\t4096\t0.3.0\t{PI_BOOT}"), ""),
            3,
            F::FieldCount(6),
        ),
        (pi_with("pi-0.3.0", "pi-0.2.0"), 3, F::Name),
        (pi_with(".img.xz", ".img"), 3, F::Name),
        (pi_with("faraday-pi", "../pi"), 3, F::Name),
        (pi_with("faraday-pi", "a/pi"), 3, F::Name),
        (pi_with(SUM_A, "abc"), 3, F::Sum),
        (pi_with(SUM_B, &SUM_B.to_uppercase()), 3, F::Sum),
        // Every image, a Pi's too, must have a boot sum.
        (pi_with(PI_BOOT, "-"), 3, F::Sum),
        (pi_with("\tany\t", "\t\t"), 3, F::Field),
        (pi_with("Pi 3B+, ", ", "), 3, F::Field),
        (pi_with("4096", "0"), 3, F::Size),
        (pi_with("4096", "4k"), 3, F::Size),
        (pi_with("\t0.3.0\t", "\t\t"), 3, F::BuildId),
    ] {
        let e = ImageList::parse(text.as_bytes()).expect_err("refused");
        assert_eq!((e.line, e.fault), (line, fault), "{text}");
    }
}

/// Invariant: A file is told from its name alone: one of the list, the same image of another release with that release's version, or neither.
/// Regression: Any name with the list's beginning and end is taken for another release, or an old release's file is passed over in silence.
/// Owner: domain
#[test]
fn a_name_is_listed_of_another_release_or_unrelated() {
    let list = ImageList::parse(list().as_bytes()).expect("good");
    assert!(
        matches!(list.classify("faraday-pi-0.3.0.img.xz"), NameClass::Listed(i) if i.board == "pi3")
    );
    for (name, version) in [
        ("faraday-pi-0.2.1.img.xz", "0.2.1"),
        ("faraday-stick-0.3.1-rc1-x86_64-uefi.img.xz", "0.3.1-rc1"),
    ] {
        let class = list.classify(name);
        assert!(
            matches!(class, NameClass::OtherRelease { found, .. } if found == version),
            "{name}: {class:?}"
        );
    }
    for other in [
        "faraday-pi-.img.xz",
        "faraday-pi-latest.img.xz",
        "faraday-pi-0.2 (1).img.xz",
        "faraday-pi-0.2.1.img.xz.part",
    ] {
        assert_eq!(list.classify(other), NameClass::Unrelated, "{other}");
    }
}
