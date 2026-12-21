//! The parsers of what a vault holds and takes in, each over damaged copies of committed seeds, read
//! as its fuzz target reads them (07 §7.4).

use faraday_test_support::sweep;
use faraday_vault::contents::{
    read_child_facts, read_codex32_facts, read_plan, read_slip39_facts, read_xor_facts,
    write_child_facts, write_codex32_facts, write_plan, write_slip39_facts, write_xor_facts,
};
use faraday_vault::{entries, file, kdbx, totp};

/// Invariant: No damaged copy of a plan or of a key's facts in a vault makes their reader panic or hang, and one that reads is written again and reads back the same.
/// Regression: A value that reads could not be written again, so a vault opened that could not be sealed.
/// Owner: domain
#[test]
fn hostile_contents() {
    let seeds: [&[u8]; 5] = [
        b"wallet = \"wpkh(x)\"\nanswers = [\"seeds 1\"]\nplaces = [\"Home\"]\nmarks = ['a\\b']\n",
        b"{k = 2, id = \"name\", lengths = [48], unknown = 1, shares = [{index = \"a\", state = \"made\"}]}",
        b"{parent = \"73c5da0a\", application = 39, language = 0, words = 12, index = 7}",
        b"{parts = [\"deadbeef\", \"01020304\"]}",
        b"{id = 31420, exponent = 3, threshold = 1, groups = [{threshold = 2, count = 3, made = [0, 2]}]}",
    ];
    sweep("contents", &seeds, |data| {
        if let Ok(plan) = read_plan(data) {
            let text = write_plan(&plan).expect("a plan read is written");
            let back = read_plan(&text).expect("a plan written reads back");
            let fields = |r: &faraday_vault::Record| {
                let pairs = r.fields.iter().map(|f| (f.number, f.bytes.to_vec()));
                pairs.collect::<Vec<_>>()
            };
            assert_eq!(fields(&back), fields(&plan));
        }
        if let Ok(set) = read_codex32_facts(data) {
            let text = write_codex32_facts(&set).expect("codex32 facts read are written");
            assert_eq!(read_codex32_facts(&text).expect("reads back"), set);
        }
        if let Ok(child) = read_child_facts(data) {
            let text = write_child_facts(&child).expect("child facts read are written");
            assert_eq!(read_child_facts(&text).expect("reads back"), child);
        }
        if let Ok(set) = read_xor_facts(data) {
            let text = write_xor_facts(&set).expect("Seed XOR facts read are written");
            assert_eq!(read_xor_facts(&text).expect("reads back"), set);
        }
        if let Ok(set) = read_slip39_facts(data) {
            let text = write_slip39_facts(&set).expect("SLIP-39 facts read are written");
            assert_eq!(read_slip39_facts(&text).expect("reads back"), set);
        }
    });
}

/// Invariant: No damaged copy of an entries file or a TOTP setup code makes their readers panic or hang.
/// Regression: A percent escape or the scheme was cut inside a character of more than one byte.
/// Owner: domain
#[test]
fn hostile_vault_entries() {
    let seeds: [&[u8]; 3] = [
        include_bytes!("../../../../fuzz/faraday/corpus/vault_entries/entries.txt"),
        include_bytes!("../../../../fuzz/faraday/corpus/vault_entries/otpauth-entry.txt"),
        include_bytes!("../../../../fuzz/faraday/corpus/vault_entries/bare-key.txt"),
    ];
    sweep("vault_entries", &seeds, |data| {
        let Ok(text) = std::str::from_utf8(data) else {
            return;
        };
        let _ = entries::parse(text);
        let _ = totp::parse(text);
        for line in text.lines() {
            let _ = totp::parse(line);
        }
    });
}

/// Invariant: No damaged copy of a vault's header makes the reader of its version, cost and size panic or hang.
/// Regression: A field's length was trusted, so a header that states more than the file holds was read past its end.
/// Owner: domain
#[test]
fn hostile_vault_header() {
    let seed =
        include_bytes!("../../../../fuzz/faraday/corpus/vault_header/vault-small-head.kdbx.bin");
    sweep("vault_header", &[seed], |data| {
        let _ = file::inspect(data);
    });
}

/// Invariant: No damaged copy of a key file makes its reader panic or hang.
/// Regression: The hex of an XML key file was decoded without its length checked.
/// Owner: domain
#[test]
fn hostile_keyfile() {
    let seeds: [&[u8]; 2] = [
        include_bytes!("../../../../fuzz/faraday/corpus/keyfile/keepassxc.keyx"),
        include_bytes!("../../../../fuzz/faraday/corpus/keyfile/raw-32.bin"),
    ];
    sweep("keyfile", &seeds, |data| {
        let _ = kdbx::keyfile::read(data);
    });
}
