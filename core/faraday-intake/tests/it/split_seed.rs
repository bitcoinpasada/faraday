//! A text file's part of a split seed, and the other things a file can be
//! that hold a secret, over the published SLIP-39 and BIP 93 vectors.

use crate::common::{parse, tools_vector};
use faraday_bip::json::Value;
use faraday_codec::classify::looks_like_entries;
use faraday_codec::vault_file::is_vault_file as is_vault;
use faraday_intake::{file_words, is_kdbx, part_of};

fn strings(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// Invariant: A codex32 string BIP 93 lists as invalid, one in mixed case included, is no part of a split seed.
/// Regression: The codex32 reader lowercases a line as the SLIP-39 reader does, so a mixed-case string BIP 93 refuses is taken.
/// Owner: domain
#[test]
fn a_codex32_string_bip93_lists_as_invalid_is_not_a_part_mixed_case_included() {
    let vectors = parse(&tools_vector("bip93/vectors.json"));
    let mut mixed = 0;
    for case in vectors.get("invalid").and_then(Value::as_array).unwrap() {
        for string in strings(case, "strings") {
            if string != string.to_lowercase() && string != string.to_uppercase() {
                mixed += 1;
            }
            assert!(part_of(&string).is_none(), "{string}");
        }
    }
    assert!(mixed > 0, "the vectors hold a mixed-case string");
}

/// Invariant: A file of seed words gives its words alone, without its note lines or the numbers that place each word.
/// Regression: A place written `2)` or `03` is no longer seen as a place, so it is taken for a word.
/// Owner: domain
#[test]
fn a_file_of_a_persons_notes_and_numbered_words_gives_the_words_alone() {
    let text = "# my backup\n1. abandon\n2) abandon\n03 about\n\n";
    assert_eq!(file_words(text).as_str(), "abandon abandon about");
}

/// Invariant: A KDBX 4 file within a vault's length limits is a vault and not KeePass's; its head alone, one past the largest, or version 3.1 is KeePass's.
/// Regression: A bound of the vault's length check moves, or `is_kdbx` stops excluding a vault, so a vault is offered as a KeePass database.
/// Owner: domain
/// Belongs in faraday-codec (`vault_file`), which has no test of its length limits.
#[test]
fn a_file_is_a_vault_or_an_older_keepass_database_by_how_it_begins() {
    let head = |major: u8| {
        let mut v = faraday_codec::vault_file::SIGNATURE.to_vec();
        v.extend_from_slice(&[1, 0, major, 0]);
        v
    };
    // KDBX 4 of any length within a vault's limits, whatever the name.
    for len in [350, 65_921, 70_000, 4_194_797] {
        let mut vault = head(4);
        vault.resize(len, 0);
        assert!(is_vault(&vault), "{len}");
        assert!(!is_kdbx(&vault), "{len}");
    }
    // A vault's head alone, or past the largest, is no vault but is KeePass's.
    let past = faraday_codec::vault_file::MAX_FILE_LEN as usize + 1;
    for len in [12, 300, past] {
        let mut file = head(4);
        file.resize(len, 0);
        assert!(!is_vault(&file), "{len}");
        assert!(is_kdbx(&file), "{len}");
    }
    // Version 3.1 is KeePass's, not a vault.
    let mut old = head(3);
    old.resize(70_000, 0);
    assert!(!is_vault(&old));
    assert!(is_kdbx(&old));
    assert!(!is_vault(b"{\"wallet_type\": \"standard\"}"));
}

/// Invariant: Text of otpauth lines, in either case, or of title lines is entries for a vault, and seed words are not.
/// Regression: The scheme is matched in one case only, or title lines stop counting, so a list of entries is not offered for a vault.
/// Owner: domain
/// Belongs in faraday-codec (`classify::looks_like_entries`), which has no test of it.
#[test]
fn text_with_otpauth_or_title_lines_is_entries_for_a_vault() {
    assert!(looks_like_entries("otpauth://totp/Example?secret=ABC"));
    assert!(looks_like_entries("OTPAUTH://totp/Example?secret=ABC"));
    assert!(looks_like_entries("Title: Bank\npassword: x"));
    assert!(!looks_like_entries("abandon abandon about"));
}

/// Invariant: Only a KeePass file of version 3 or older is named an older KeePass database; version 5, a cut file and a KDBX 4 outside a vault's limits are not.
/// Regression: The version compare takes in version 4 or 5, so a file Faraday could name otherwise is called older.
/// Owner: domain
/// Belongs in faraday-codec (`vault_file::is_older_kdbx`), which has no test of it.
#[test]
fn only_a_keepass_file_of_version_3_or_older_is_named_older() {
    use faraday_intake::is_older_kdbx;
    let head = |major: u8| {
        let mut v = faraday_codec::vault_file::SIGNATURE.to_vec();
        v.extend_from_slice(&[0, 0, major, 0]);
        v
    };
    let sized = |major: u8, len: usize| {
        let mut v = head(major);
        v.resize(len, 0);
        v
    };
    assert!(is_older_kdbx(&sized(3, 70_000)));
    // KDBX 5, a KDBX 4 too long or too short, and a cut file are KeePass's,
    // and none is an older one.
    for file in [
        sized(5, 70_000),
        sized(4, faraday_codec::vault_file::MAX_FILE_LEN as usize + 1),
        sized(4, 300),
        head(4),
        head(4)[..10].to_vec(),
    ] {
        assert!(is_kdbx(&file) && !is_older_kdbx(&file), "{}", file.len());
    }
}

/// Invariant: Every KeePass file of the vectors is told as a vault, or, for version 3.1, as an older KeePass database.
/// Regression: `is_kdbx` or the vault check misreads a real file's header, so a vault is refused or an old database is opened as one.
/// Owner: domain
#[test]
fn every_keepass_file_of_the_vectors_is_told_as_it_is() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/vectors/kdbx");
    let (mut vaults, mut older) = (0, 0);
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_none_or(|x| x != "kdbx") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        if path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .contains("-3.1-")
        {
            assert!(is_kdbx(&bytes) && faraday_intake::is_older_kdbx(&bytes));
            older += 1;
        } else {
            assert!(is_vault(&bytes) && !is_kdbx(&bytes), "{path:?}");
            vaults += 1;
        }
    }
    assert_eq!((vaults, older), (15, 1));
}
