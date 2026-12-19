//! A file vault that needs a key file (`docs/VAULT.md` §3.2, F208): the
//! key file forms KeePass reads, a vault made and sealed again with one,
//! one KeePassXC made, and pykeepass (`tools/vectors/kdbx/keyed.py`) opening
//! a file Faraday sealed. Where pykeepass is not installed the
//! checks are skipped, and said, under plain `just`, and fail under
//! `just crosscheck` (`judges`).

use crate::judges;

use std::path::{Path, PathBuf};
use std::process::Command;

use faraday_crypto::work::{Compute, Work};
use faraday_vault::Cost;
use faraday_vault::file::{self, Error, Opened};
use faraday_vault::kdbx::keyfile::{self, KeyFileError};
use faraday_vault::kdbx::{self, Components, RANDOM_LEN};

const PASSPHRASE: &str = "keyed vector passphrase";
const CHEAP: Cost = Cost {
    memory_kib: 8 * 1024,
    passes: 1,
    lanes: 1,
};

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-vault's tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_: Work| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn random(seed: u8) -> [u8; RANDOM_LEN] {
    std::array::from_fn(|i| (i as u8).wrapping_mul(7).wrapping_add(seed))
}

fn key() -> [u8; 32] {
    std::array::from_fn(|i| i as u8)
}

fn with_key() -> Components {
    Components::with_key_file(key().into())
}

fn make(components: &Components, random: &[u8; RANDOM_LEN]) -> Vec<u8> {
    file::create_holding(
        &compute(),
        [3; 16],
        "keyed",
        CHEAP,
        PASSPHRASE,
        components,
        random,
        Some(1_700_000_000),
        &[],
    )
    .expect("made")
}

fn open(bytes: &[u8], components: Components) -> Result<Opened, Error> {
    file::open_with(
        &compute(),
        bytes,
        PASSPHRASE,
        components,
        &mut |_| Ok(()),
        &mut |_, _| Ok(None),
        None,
    )
}

fn is_wrong_credentials<T>(r: Result<T, Error>) -> bool {
    matches!(r, Err(Error::Kdbx(kdbx::Error::Passphrase)))
}

fn sha256(b: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    <[u8; 32]>::from(Sha256::digest(b))
}

fn xml(version: &str, data: &str, hash: Option<&str>) -> Vec<u8> {
    let hash = hash.map_or(String::new(), |h| format!(" Hash=\"{h}\""));
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<KeyFile>\n\t<Meta>\n\t\t<Version>{version}</Version>\n\t</Meta>\n\t<Key>\n\t\t<Data{hash}>{data}</Data>\n\t</Key>\n</KeyFile>\n"
    )
    .into_bytes()
}

const KEY_HEX: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const KEY_B64: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";
/// The first four bytes of the SHA-256 of `key()`.
const KEY_HASH: &str = "630DCD29";

/// Invariant: A key file of each form KeePass reads (XML version 1 and 2, 32 bytes, 64 hexadecimal digits, any other file) gives the key KeePass takes from it.
/// Regression: The forms were tried in another order, or the hash of an XML file was taken for its key, so a vault asked for another key file than its owner has.
/// Owner: domain
#[test]
fn every_form_of_key_file_gives_the_key_keepass_gives() {
    let read = |b: &[u8]| keyfile::read(b).map(|k| *k);
    assert_eq!(read(&xml("1.0", KEY_B64, None)), Ok(key()));
    // Hexadecimal with the white space KeePass writes, either case.
    let spaced = format!(
        "{} {}\n  {}",
        &KEY_HEX[..16],
        &KEY_HEX[16..32],
        &KEY_HEX[32..]
    )
    .to_uppercase();
    assert_eq!(
        read(&xml("2.0", &spaced, Some(&KEY_HASH.to_lowercase()))),
        Ok(key())
    );
    assert_eq!(read(&key()), Ok(key()));
    assert_eq!(read(KEY_HEX.as_bytes()), Ok(key()));
    // Any other file is hashed: SHA-256("this is a key file").
    let hashed = read(b"this is a key file").unwrap();
    assert_eq!(
        hashed
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
        "ea207ef24765a03f4601dfbc355f1675408129908ae220f826dd02d4de3323f5"
    );
}

/// Invariant: A file that only resembles a key file (cut short, of another root, with an unknown reference, or plain text) is hashed as any file is.
/// Regression: Such a file was refused, so a person whose key file is any document of theirs could not open the vault.
/// Owner: domain
#[test]
fn a_document_that_is_not_a_key_file_document_is_hashed_like_any_file() {
    for text in [
        "<KeyFile><Meta><Version>2.0</Version></Meta>",
        "<Other><Key/></Other>",
        "<!DOCTYPE Other><Other/>",
        "<KeyFile><Meta><Version>1.0</Version></Meta><Key><Data>AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=</Data></Key><x>&foo;</x></KeyFile>",
        "plain text with <angle> brackets, not a key",
    ] {
        assert_eq!(
            *keyfile::read(text.as_bytes()).expect("hashed"),
            sha256(text.as_bytes()),
            "{text}"
        );
    }
}

/// Invariant: A key file KeePass, KeePassXC and pykeepass would take different keys from is refused, and so are an empty file and a database given as one.
/// Regression: A key file with a failing or missing hash, or a key of another length, was taken or hashed, so the vault made with it opened in one program and not in another.
/// Owner: domain
#[test]
fn a_key_file_the_three_readers_read_differently_is_refused() {
    let bad_hash = "00000000";
    let short = KEY_HEX[..62].to_string();
    for (name, file) in [
        ("hash fails", xml("2.0", KEY_HEX, Some(bad_hash))),
        ("no hash", xml("2.0", KEY_HEX, None)),
        ("not 32 bytes (v2)", xml("2.0", &short, Some(KEY_HASH))),
        ("not 32 bytes (v1)", xml("1.0", "AAECAwQFBgc=", None)),
        ("no key", b"<KeyFile><Meta><Version>1.0</Version></Meta></KeyFile>".to_vec()),
        ("bad base 64", xml("1.0", "!!!!", None)),
        (
            "two keys",
            format!(
                "<KeyFile><Meta><Version>1.0</Version></Meta><Key><Data>{KEY_B64}</Data><Data>{KEY_B64}</Data></Key></KeyFile>"
            )
            .into_bytes(),
        ),
    ] {
        assert_eq!(keyfile::read(&file), Err(KeyFileError::Damaged), "{name}");
    }
    assert_eq!(keyfile::read(b""), Err(KeyFileError::Empty));
    assert_eq!(
        keyfile::read(&make(&Components::none(), &random(1))),
        Err(KeyFileError::Database)
    );
}

/// A key file document around a valid version 1 key, with `extra` before
/// `</KeyFile>`.
fn v1_with(extra: &str) -> String {
    format!(
        "<KeyFile><Meta><Version>1.0</Version></Meta><Key><Data>{KEY_B64}</Data></Key>{extra}</KeyFile>"
    )
}

/// A key file document around a valid version 1 key, with `head` before
/// the root, the root element `root` and `tail` after it.
fn key_file(head: &str, root: &str, tail: &str) -> String {
    format!(
        "{head}<{root}><Meta><Version>1.0</Version></Meta><Key><Data>{KEY_B64}</Data></Key></KeyFile>{tail}"
    )
}

/// A key file document around a valid version 1 key as bytes, with `head`
/// before the root, `inner` before `</KeyFile>` and `tail` after it.
fn key_bytes(head: &[u8], inner: &[u8], tail: &[u8]) -> Vec<u8> {
    [
        head,
        b"<KeyFile><Meta><Version>1.0</Version></Meta><Key><Data>",
        KEY_B64.as_bytes(),
        b"</Data></Key>",
        inner,
        b"</KeyFile>",
        tail,
    ]
    .concat()
}

/// `piece` before the root, inside it and after it, named for `what`.
fn everywhere(what: &str, piece: &[u8]) -> [(String, Vec<u8>); 3] {
    [
        (format!("{what} before"), key_bytes(piece, b"", b"")),
        (format!("{what} inside"), key_bytes(b"", piece, b"")),
        (format!("{what} after"), key_bytes(b"", b"", piece)),
    ]
}

// The tests below were checked against keepassxc-cli 2.7.10 and
// pykeepass 4.1.1 (the single quotes, the white space around `=`, the comment
// with a dash and a quoted root attribute, CDATA inside the root, the UTF-8
// byte order mark, the bytes XML does not allow, invalid UTF-8, the targets
// of processing instructions and the ISO-8859-15, latin1, windows-1252 and
// Shift_JIS names on ASCII files included; a `KeyFile` document with a byte
// above 127 under an encoding but UTF-8 is refused, whether the readers hash
// it or take it): a vault keyed by a passphrase and a version 2 key file,
// opened with a file holding the same key and the defect, then with the
// file's SHA-256 as the vault's key. Both opening with the key file: the XML
// key (the third test). Both only with the hash: hashed (the first). One
// each: refused (the second).

/// Invariant: A key file document that is not well formed before or inside its root is hashed, as pykeepass and KeePassXC hash it.
/// Regression: A malformed attribute, declaration, comment or instruction was read past and the XML key taken, which neither of the two does.
/// Owner: domain
#[test]
fn a_document_not_well_formed_is_hashed_as_pykeepass_and_keepassxc_hash_it() {
    let decl = |d: &str| key_file(&format!("<?{d}?>"), "KeyFile", "");
    for (name, file) in [
        (
            "repeated attribute on the root",
            key_file("", "KeyFile x=\"1\" x=\"2\"", ""),
        ),
        ("unquoted attribute inside the root", v1_with("<a x=1/>")),
        ("declaration without quotes", decl("xml version=1.0")),
        (
            "declaration with a stray word",
            decl("xml version=\"1.0\" foo"),
        ),
        (
            "declaration after a comment",
            key_file("<!-- a --><?xml version=\"1.0\"?>", "KeyFile", ""),
        ),
        ("version 2.0", decl("xml version=\"2.0\"")),
        ("version 1.x", decl("xml version=\"1.x\"")),
        (
            "standalone YES",
            decl("xml version=\"1.0\" standalone=\"YES\""),
        ),
        (
            "standalone before encoding",
            decl("xml version=\"1.0\" standalone=\"yes\" encoding=\"UTF-8\""),
        ),
        (
            "encoding no reader knows",
            decl("xml version=\"1.0\" encoding=\"foo\""),
        ),
        ("target XML", decl("XML version=\"1.0\"")),
        ("empty target", decl(" x")),
        (
            "-- inside a comment",
            key_file("<!-- a -- b -->", "KeyFile", ""),
        ),
        (
            "comment ending in a dash",
            key_file("<!-- a --->", "KeyFile", ""),
        ),
    ] {
        assert_eq!(
            *keyfile::read(file.as_bytes()).unwrap_or_else(|e| panic!("{name}: {e:?}")),
            sha256(file.as_bytes()),
            "{name}"
        );
    }
}

/// Invariant: A document that is not well formed is hashed although an element out of place came before the break.
/// Regression: The misplaced element refused the file before the rest was read, where both other readers hash it.
/// Owner: domain
#[test]
fn a_misplaced_element_ahead_of_a_break_in_the_document_is_hashed_with_the_file() {
    for (name, file) in [
        ("an unknown element", "<KeyFile><X/><a x=1/></KeyFile>"),
        (
            "a prefixed root",
            "<k:KeyFile xmlns:k=\"urn:x\"><a x=1/></k:KeyFile>",
        ),
    ] {
        assert_eq!(
            *keyfile::read(file.as_bytes()).unwrap_or_else(|e| panic!("{name}: {e:?}")),
            sha256(file.as_bytes()),
            "{name}"
        );
    }
}

/// Invariant: What follows a key file's root, unless it is white space or a well-formed comment or instruction, makes the file refused, and so does a declared version only one reader takes.
/// Regression: The file was hashed or its key taken, where KeePassXC stops at the root and pykeepass reads on, so the two disagree.
/// Owner: domain
#[test]
fn markup_after_the_root_or_a_declaration_one_reader_reads_differently_is_refused() {
    let decl = |d: &str| key_file(&format!("<?{d}?>"), "KeyFile", "");
    for (name, file) in [
        (
            "comment with --",
            key_file("", "KeyFile", "<!-- a -- b -->"),
        ),
        ("comment not closed", key_file("", "KeyFile", "<!-- a")),
        (
            "late declaration",
            key_file("", "KeyFile", "<?xml version=\"1.0\"?>"),
        ),
        ("element", key_file("", "KeyFile", "<a/>")),
        ("end tag", key_file("", "KeyFile", "</a>")),
        ("text", key_file("", "KeyFile", "junk")),
        ("reference", key_file("", "KeyFile", "&amp;")),
        ("version 1.1", decl("xml version=\"1.1\"")),
    ] {
        assert_eq!(
            keyfile::read(file.as_bytes()),
            Err(KeyFileError::Damaged),
            "{name}"
        );
    }
}

/// Invariant: A declaration, comment, instruction, CDATA section or white space that both other readers take leaves the XML key as it is.
/// Regression: A well-formed declaration in single quotes or with spaces was taken for a malformed one and the file hashed, so its vault did not open.
/// Owner: domain
#[test]
fn a_declaration_comment_or_instruction_both_readers_take_leaves_the_xml_key() {
    let decl = |d: &str| key_file(&format!("<?{d}?>"), "KeyFile", "");
    for (name, file) in [
        (
            "declaration with everything",
            decl("xml version=\"1.0\" encoding=\"utf-8\" standalone=\"yes\""),
        ),
        ("single quotes", decl("xml version='1.0'")),
        ("white space around =", decl("xml version = \"1.0\" ")),
        (
            "encoding ISO-8859-1",
            decl("xml version=\"1.0\" encoding=\"ISO-8859-1\""),
        ),
        (
            "comment with a dash",
            key_file("<!-- a - b -->", "KeyFile x=\"1\"", ""),
        ),
        (
            "target xml-stylesheet",
            key_file("<?xml-stylesheet a?>", "KeyFile", ""),
        ),
        ("instruction inside the root", v1_with("<?pi x?>")),
        ("comment after", key_file("", "KeyFile", "<!-- ok -->")),
        ("instruction after", key_file("", "KeyFile", "<?pi x?>")),
        ("white space after", key_file("", "KeyFile", "\n \n")),
        (
            "cdata inside the root, outside the key",
            v1_with("<![CDATA[x]]>"),
        ),
    ] {
        assert_eq!(*keyfile::read(file.as_bytes()).unwrap(), key(), "{name}");
    }
}

/// Invariant: A character XML does not allow and an instruction whose target is no name make the file hashed before or inside the root and refused after it; a byte that is not UTF-8 makes it hashed wherever it is.
/// Regression: The bytes were not checked, or one rule served both sides of the root, so the key taken was not the one the other readers take.
/// Owner: domain
#[test]
fn bytes_xml_does_not_allow_before_or_inside_the_root_are_hashed_after_it_refused() {
    let hashed = |what: &str, file: &[u8]| {
        assert_eq!(
            *keyfile::read(file).unwrap_or_else(|e| panic!("{what}: {e:?}")),
            sha256(file),
            "{what}"
        );
    };
    for (what, piece) in [
        ("control character in a comment", &b"<!-- \x01 -->"[..]),
        ("U+FFFE in a comment", "<!-- \u{fffe} -->".as_bytes()),
        (
            "control character in a processing instruction",
            b"<?p x\x01y?>",
        ),
        ("processing instruction target 1x", b"<?1x?>"),
        ("processing instruction target -a", b"<?-a?>"),
        ("processing instruction target a:b", b"<?a:b?>"),
    ] {
        let [before, inside, after] = everywhere(what, piece);
        hashed(&before.0, &before.1);
        hashed(&inside.0, &inside.1);
        assert_eq!(
            keyfile::read(&after.1),
            Err(KeyFileError::Damaged),
            "{}",
            after.0
        );
    }
    // Not valid UTF-8, declared or not: both readers hash it wherever it is.
    for decl in [&b""[..], b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>"] {
        for (name, file) in everywhere("0xff", b"<!-- \xff -->") {
            hashed(&name, &[decl, &file].concat());
        }
    }
}

/// Invariant: An instruction that is only a target one reader takes and the other does not, and a file that ends inside a character, are refused.
/// Regression: The target was judged by the general rule for characters, so the file was hashed where KeePassXC reads its key.
/// Owner: domain
#[test]
fn a_character_xml_does_not_allow_where_one_reader_stops_reading_is_refused() {
    for (what, piece) in [
        (
            "processing instruction target with a control character",
            &b"<?p\x01?>"[..],
        ),
        (
            "processing instruction target of a middle dot",
            "<?\u{b7}a?>".as_bytes(),
        ),
    ] {
        for (name, file) in everywhere(what, piece) {
            assert_eq!(keyfile::read(&file), Err(KeyFileError::Damaged), "{name}");
        }
    }
    // The last character of the file cut short, after the root.
    assert_eq!(
        keyfile::read(&key_bytes(b"", b"", b"\xe9")),
        Err(KeyFileError::Damaged)
    );
}

/// Invariant: An instruction's target with a byte above 127 under a declared encoding but UTF-8 makes the file refused.
/// Regression: The target was read as UTF-8 and the file hashed before its root was reached, which only one of the two readers does.
/// Owner: domain
#[test]
fn a_processing_instruction_target_with_a_high_byte_under_an_encoding_is_refused() {
    let decl = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>";
    for (name, file) in everywhere("a Latin-1 target", b"<?\xe9 x?>") {
        let file = [&decl[..], &file].concat();
        assert_eq!(keyfile::read(&file), Err(KeyFileError::Damaged), "{name}");
    }
}

/// Invariant: A file with a byte above 127 under another encoding is hashed when its root is not a key file's or its declaration is one both readers refuse.
/// Regression: Any such file was refused, so a person's own Latin-1 document could not be their key file.
/// Owner: domain
#[test]
fn a_high_byte_is_hashed_with_another_root_under_latin_1_and_in_any_document_declared_utf_16() {
    // Run with keepassxc-cli 2.7.10 and pykeepass 4.1.1: both open a vault
    // keyed by the file's SHA-256.
    for file in [
        &b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><config>caf\xe9</config>"[..],
        &b"<?xml version=\"1.0\" encoding=\"UTF-16\"?><KeyFile><Meta><Version>1.0</Version></Meta><Key><Data>AAAA</Data></Key></KeyFile><!-- \xe9 -->"[..],
    ] {
        assert_eq!(keyfile::read(file).map(|k| *k), Ok(sha256(file)));
    }
}

/// Invariant: A key file document declared Shift_JIS with a byte above 127 is refused even where what follows reads as malformed.
/// Regression: The file was hashed for malformed markup that a Shift_JIS reader sees as text inside a CDATA section.
/// Owner: domain
#[test]
fn a_shift_jis_document_is_refused_once_its_root_is_read_whatever_follows() {
    // A Shift_JIS reader reads `\x81]` as one character, so the CDATA
    // section ends later than quick-xml ends it.
    let decl = b"<?xml version=\"1.0\" encoding=\"Shift_JIS\"?>";
    let file = key_bytes(decl, b"<![CDATA[\x81]]><!-- -- -->]]>", b"");
    assert_eq!(keyfile::read(&file), Err(KeyFileError::Damaged));
}

/// Invariant: An instruction's target both readers refuse for its ASCII characters makes the file hashed, whatever its high byte is read as.
/// Regression: Every target with a high byte was refused, also where both other readers hash the file.
/// Owner: domain
#[test]
fn a_target_both_readers_refuse_is_hashed_before_a_root_whatever_its_high_byte() {
    // Run with keepassxc-cli 2.7.10 and pykeepass 4.1.1: both open a vault
    // keyed by the file's SHA-256.
    let head = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><?a!\xe9 x?>";
    let file = key_bytes(head, b"", b"");
    assert_eq!(keyfile::read(&file).map(|k| *k), Ok(sha256(&file)));
}

/// Invariant: One byte order mark leaves the XML key and the checks after it; a second makes the file hashed.
/// Regression: Every byte order mark was skipped, so a file both other readers hash gave its XML key.
/// Owner: domain
#[test]
fn a_second_byte_order_mark_hashes_the_file_and_one_leaves_the_rest_checked() {
    // Run with keepassxc-cli 2.7.10 and pykeepass 4.1.1: both open a vault
    // keyed by the file's SHA-256 and neither one keyed by the XML key.
    let bom = b"\xef\xbb\xbf";
    let one = [&bom[..], &key_bytes(b"", b"", b"")].concat();
    assert_eq!(keyfile::read(&one).map(|k| *k), Ok(key()));
    let two = [&bom[..], &one].concat();
    assert_eq!(keyfile::read(&two).map(|k| *k), Ok(sha256(&two)));
    // A character XML does not allow in the last bytes after the root.
    let tail = [&bom[..], &key_bytes(b"", b"", b"<!--\x01-->")].concat();
    assert_eq!(keyfile::read(&tail), Err(KeyFileError::Damaged));
}

/// Invariant: A key file document with a byte above 127 anywhere, under a declared encoding but UTF-8, is refused, also where its bytes are valid UTF-8.
/// Regression: The bytes were checked as UTF-8 alone, so a file each reader reads as other characters was taken.
/// Owner: domain
#[test]
fn a_byte_above_127_under_an_encoding_but_utf_8_is_refused() {
    let decl = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>";
    for (what, piece) in [
        ("a Latin-1 letter", &b"<!-- \xe9 -->"[..]),
        ("a UTF-8 letter", "<!-- \u{e9} -->".as_bytes()),
    ] {
        for (name, file) in everywhere(what, piece) {
            let file = [&decl[..], &file].concat();
            assert_eq!(keyfile::read(&file), Err(KeyFileError::Damaged), "{name}");
        }
    }
}

/// Invariant: Letters of any script in a comment or an instruction's target, and the white space XML allows, leave the XML key as it is.
/// Regression: The check for characters XML does not allow took a tab or an accented letter for one, so the file was hashed and its vault did not open.
/// Owner: domain
#[test]
fn names_and_characters_both_readers_take_leave_the_xml_key() {
    for (what, piece) in [
        (
            "UTF-8 letters in a comment",
            "<!-- \u{e9}\u{4e2d} -->".as_bytes(),
        ),
        ("tab, line feed and carriage return", b"<!--\t\r\n-->"),
        ("target of a letter with an accent", "<?\u{e9}?>".as_bytes()),
        ("target a-b.c1", b"<?a-b.c1?>"),
        ("target ending in a middle dot", "<?a\u{b7}?>".as_bytes()),
    ] {
        for (name, file) in everywhere(what, piece) {
            assert_eq!(*keyfile::read(&file).unwrap(), key(), "{name}");
        }
    }
}

/// Invariant: A key file document nested deeper than the vault's reader goes is refused, not hashed.
/// Regression: The depth had no limit, so a crafted key file grew the list of open elements with its length.
/// Owner: domain
#[test]
fn a_key_file_nested_deeper_than_a_vault_is_refused() {
    // Never closed: without the limit it is not well formed, and hashed.
    let unclosed = format!("<KeyFile>{}", "<a>".repeat(100));
    assert_eq!(
        keyfile::read(unclosed.as_bytes()),
        Err(KeyFileError::Damaged)
    );
}

/// Invariant: A key file document with a DOCTYPE, or with CDATA after its root, is refused.
/// Regression: The DOCTYPE was skipped and the key taken, which KeePassXC does and pykeepass does not.
/// Owner: domain
#[test]
fn a_document_a_strict_reader_rejects_is_refused_where_another_takes_it() {
    // Refused whole: KeePassXC reads these as XML, a strict parser does not.
    for (name, file) in [
        (
            "cdata after the root",
            format!("{}<![CDATA[x]]>", v1_with("")),
        ),
        ("doctype", format!("<!DOCTYPE KeyFile>{}", v1_with(""))),
    ] {
        assert_eq!(
            keyfile::read(file.as_bytes()),
            Err(KeyFileError::Damaged),
            "{name}"
        );
    }
}

/// Invariant: A key file document in UTF-16 is refused in either byte order, while 32 bytes that begin with the same mark are a key.
/// Regression: The UTF-16 document was hashed, where KeePassXC reads its key, or a raw key beginning FF FE was refused.
/// Owner: domain
#[test]
fn a_utf_16_key_file_document_is_refused() {
    let text = String::from_utf8(xml("2.0", KEY_HEX, Some(KEY_HASH))).unwrap();
    for (name, le) in [("little endian", true), ("big endian", false)] {
        let mut file = if le {
            vec![0xFF, 0xFE]
        } else {
            vec![0xFE, 0xFF]
        };
        for u in text.encode_utf16() {
            file.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
        }
        assert_eq!(keyfile::read(&file), Err(KeyFileError::Damaged), "{name}");
    }
    // 32 bytes that happen to begin with a byte order mark are the key.
    let mut raw = [7u8; 32];
    raw[..2].copy_from_slice(&[0xFF, 0xFE]);
    assert_eq!(*keyfile::read(&raw).unwrap(), raw);
}

/// Invariant: A key file's version is taken only as KeePassXC reads it: 1.0, 1.00 and 2.0, with no space around it.
/// Regression: The version was trimmed or read as a number, so a file KeePassXC refuses was taken.
/// Owner: domain
#[test]
fn only_the_versions_keepassxc_reads_are_taken() {
    for version in [" 2.0 ", "2.00", "1.0 "] {
        let file = if version.trim().starts_with('2') {
            xml(version, KEY_HEX, Some(KEY_HASH))
        } else {
            xml(version, KEY_B64, None)
        };
        assert_eq!(
            keyfile::read(&file),
            Err(KeyFileError::Damaged),
            "{version:?}"
        );
    }
    assert_eq!(
        keyfile::read(&xml("1.00", KEY_B64, None)).map(|k| *k),
        Ok(key())
    );
}

/// Invariant: A vault made with a key file opens with it and not under its passphrase alone, and a vault made without one does not open with one.
/// Regression: The key file was left out of the composite key, so a vault its owner believes needs two things opened with one.
/// Owner: domain
#[test]
fn a_vault_with_a_key_file_opens_only_with_it() {
    let bytes = make(&with_key(), &random(2));
    assert!(open(&bytes, with_key()).is_ok());
    assert!(is_wrong_credentials(open(&bytes, Components::none())));
    // The same passphrase alone is a different vault.
    assert!(is_wrong_credentials(open(
        &make(&Components::none(), &random(2)),
        with_key()
    )));
}

/// Invariant: A vault opened with a key file still needs it after a seal.
/// Regression: A seal was made under the passphrase alone, so one change took the key file out of the vault without a word.
/// Owner: domain
#[test]
fn a_seal_keeps_what_the_vault_was_opened_with() {
    // About a second in a debug build: a seal runs Argon2 twice at the cost Faraday writes.
    let first = make(&with_key(), &random(3));
    let opened = open(&first, with_key()).unwrap();
    let second = file::seal(&compute(), &opened, &[], &random(4), Some(1_700_000_100)).unwrap();
    assert!(open(&second, with_key()).is_ok());
    assert!(is_wrong_credentials(open(&second, Components::none())));
}

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// `keyed.py` with `args`: its output, or none where pykeepass is not
/// installed (said, not silent).
fn keyed_py(args: &[&str]) -> Option<std::process::Output> {
    let out = Command::new("python3")
        .args(["-I", "-B"])
        .arg(repo("tools/vectors/kdbx/keyed.py"))
        .args(args)
        .output();
    let out = judges::started("python3", out)?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() && (err.contains("ModuleNotFoundError") || err.contains("ImportError"))
    {
        judges::missing("pykeepass");
        return None;
    }
    Some(out)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("faraday-keyed-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn key_file_v2(dir: &Path) -> PathBuf {
    let path = dir.join("vault.keyx");
    std::fs::write(&path, xml("2.0", KEY_HEX, Some(KEY_HASH))).unwrap();
    path
}

/// Invariant: pykeepass opens a vault Faraday sealed with a passphrase and a key file.
/// Regression: The key file went into the composite key in another order or form than KeePass's, so no other program opened the vault.
/// Owner: domain
#[test]
fn pykeepass_opens_a_vault_faraday_sealed_with_a_key_file() {
    let dir = scratch("keyfile");
    let key_path = key_file_v2(&dir);
    let key_arg = key_path.to_str().unwrap();
    // Over a second: pykeepass derives the key in its own process.
    let sealed = dir.join("faraday.kdbx");
    std::fs::write(&sealed, make(&with_key(), &random(6))).unwrap();
    let Some(out) = keyed_py(&[
        "read",
        sealed.to_str().unwrap(),
        PASSPHRASE,
        "--keyfile",
        key_arg,
    ]) else {
        return;
    };
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn vector(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/kdbx")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The passphrase of the keepassxc-cli vectors (`tools/vectors/kdbx/README.md`).
const KEEPASSXC_PASSPHRASE: &str = "kdbx vector passphrase";

fn opens_to_example_and_other(bytes: &[u8], passphrase: &str, components: Components) {
    let o = open_as(bytes, passphrase, components).expect("opens");
    let mut titles: Vec<&str> = o
        .document()
        .root()
        .entries()
        .filter_map(|e| e.field("Title").map(|f| f.value()))
        .collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Example", "Other"]);
}

fn keepassxc_key() -> Components {
    let key = keyfile::read(&vector("keepassxc.keyx")).expect("a key file");
    Components::with_key_file(key)
}

/// Invariant: A vault KeePassXC locked with a passphrase and a key file opens with both, to its entries.
/// Regression: KeePassXC's key file was read to another key than KeePassXC uses, so a person's own database did not open here.
/// Owner: domain
#[test]
fn a_vault_keepassxc_locked_with_a_passphrase_and_a_key_file_opens_with_both() {
    let bytes = vector("keepassxc-keyfile-password.kdbx");
    opens_to_example_and_other(&bytes, KEEPASSXC_PASSPHRASE, keepassxc_key());
}

/// Invariant: A database KeePassXC locked with a key file alone is refused for having no passphrase (VAULT §3.2).
/// Regression: An empty passphrase was left out of the key, as KeePass does, so a vault with no passphrase could be opened and sealed.
/// Owner: domain
#[test]
fn a_vault_keepassxc_locked_with_a_key_file_alone_is_refused_for_having_no_passphrase() {
    let bytes = vector("keepassxc-keyfile-only.kdbx");
    let refused = open_as(&bytes, "", keepassxc_key());
    assert!(matches!(
        refused,
        Err(Error::Kdbx(kdbx::Error::EmptyPassphrase))
    ));
}

/// Invariant: A vault kdbxweb locked with a passphrase and a security key's answer is refused as wrong credentials, not as damaged.
/// Regression: A file whose key needs more than is asked for was reported as damaged, so its owner took a good file for a lost one.
/// Owner: domain
#[test]
fn a_vault_locked_with_a_passphrase_and_a_yubikey_is_refused_as_wrong_credentials() {
    let bytes = vector("kdbxweb-yubikey-password.kdbx");
    assert!(is_wrong_credentials(open(&bytes, Components::none())));
}

fn open_as(bytes: &[u8], passphrase: &str, components: Components) -> Result<Opened, Error> {
    file::open_with(
        &compute(),
        bytes,
        passphrase,
        components,
        &mut |_| Ok(()),
        &mut |_, _| Ok(None),
        None,
    )
}

/// Invariant: A key file document whose elements are out of place, out of order, stated twice, unknown or under a prefix is refused.
/// Regression: An element was read wherever it stood, where KeePassXC stops at the first it does not expect, so the two took different keys.
/// Owner: domain
#[test]
fn a_key_file_with_its_elements_out_of_place_or_order_is_refused() {
    let part = |data: &str| format!("<Key><Data>{data}</Data></Key>");
    let meta = "<Meta><Version>1.0</Version></Meta>";
    for (name, body) in [
        ("key before meta", format!("{}{meta}", part(KEY_B64))),
        (
            "key inside meta",
            format!("<Meta><Version>1.0</Version>{}</Meta>", part(KEY_B64)),
        ),
        (
            "data inside a wrapper",
            format!("{meta}<Key><X><Data>{KEY_B64}</Data></X></Key>"),
        ),
        (
            "version beside meta",
            format!("<Version>1.0</Version>{}", part(KEY_B64)),
        ),
        (
            "an unknown element in meta",
            format!("<Meta><Version>1.0</Version><X/></Meta>{}", part(KEY_B64)),
        ),
        (
            "a second empty key",
            format!("{meta}{}<Key/>", part(KEY_B64)),
        ),
        (
            "a second empty meta",
            format!("{meta}<Meta/>{}", part(KEY_B64)),
        ),
    ] {
        let file = format!("<KeyFile>{body}</KeyFile>").into_bytes();
        assert_eq!(keyfile::read(&file), Err(KeyFileError::Damaged), "{name}");
    }
    let prefixed = format!(
        "<k:KeyFile xmlns:k=\"urn:x\">{meta}{}</k:KeyFile>",
        part(KEY_B64)
    );
    assert_eq!(
        keyfile::read(prefixed.as_bytes()),
        Err(KeyFileError::Damaged),
        "a prefixed root"
    );
    let good = format!("<KeyFile>{meta}{}</KeyFile>", part(KEY_B64));
    assert_eq!(keyfile::read(good.as_bytes()).map(|k| *k), Ok(key()));
}
