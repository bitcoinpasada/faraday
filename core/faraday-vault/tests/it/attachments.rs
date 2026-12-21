//! Attachments at a seal (`docs/VAULT.md` §7.1): one nothing refers to any
//! more is emptied in place and the trailing ones are left off, so an entry
//! deleted takes its attachment out of the file; every one still referred
//! to, by an entry, a history entry or a recycle bin entry, is kept.

use crate::judges;

use std::path::PathBuf;

use faraday_crypto::work::Compute;
use faraday_vault::file::{self, Change, Opened, STEP};
use faraday_vault::kdbx::items::{Body, Place};
use faraday_vault::kdbx::xml::Document;
use faraday_vault::kdbx::{self, Binaries, Binary, RANDOM_LEN, items};
use faraday_vault::records::{field, kind};
use faraday_vault::{Cost, Record};

const PASSPHRASE: &str = "attachments passphrase";
const CHEAP: Cost = Cost {
    memory_kib: 8 * 1024,
    passes: 1,
    lanes: 1,
};
const A: [u8; 16] = [1; 16];
const B: [u8; 16] = [2; 16];
const C: [u8; 16] = [3; 16];
const A64: &str = "AQEBAQEBAQEBAQEBAQEBAQ==";
const B64: &str = "AgICAgICAgICAgICAgICAg==";
const C64: &str = "AwMDAwMDAwMDAwMDAwMDAw==";
const D64: &str = "BAQEBAQEBAQEBAQEBAQEBA==";
/// The `RecycleBinUUID` of a new document.
const BIN64: &str = "AAAAAAAAAAAAAAAAAAAAAA==";

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-vault's tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn random(seed: u8) -> [u8; RANDOM_LEN] {
    std::array::from_fn(|i| (i as u8).wrapping_mul(7).wrapping_add(seed))
}

fn data(n: u8) -> Vec<u8> {
    format!("attachment number {n} with bytes only it has").into_bytes()
}

fn binary(n: u8, protected: bool) -> Binary {
    Binary {
        protected,
        data: faraday_vault::kdbx::Shared::new(zeroize::Zeroizing::new(data(n))),
    }
}

/// An entry titled `title` with the attachments `refs` (file names `fN`).
fn entry(uuid: &str, title: &str, refs: &[&str], history: &str) -> String {
    let mut s = format!(
        "<Entry><UUID>{uuid}</UUID><String><Key>Title</Key><Value>{title}</Value></String>"
    );
    for (i, r) in refs.iter().enumerate() {
        s += &format!("<Binary><Key>f{i}-{title}</Key><Value {r}/></Binary>");
    }
    if !history.is_empty() {
        s += &format!("<History>{history}</History>");
    }
    s + "</Entry>"
}

fn by_ref(n: usize) -> String {
    format!("Ref=\"{n}\"")
}

/// A vault file whose root group holds `entries` and whose recycle bin
/// holds `bin`, with `binaries`, at `size`.
fn vault(entries: &str, bin: &str, binaries: &[Binary], size: usize) -> Vec<u8> {
    let mut doc = Document::new([9; 16], "Attached");
    items::stamp(&mut doc, 1, None).unwrap();
    let random = random(3);
    let text = String::from_utf8(doc.write(kdbx::inner_key_of(&random)).to_vec()).unwrap();
    let bin = if bin.is_empty() {
        String::new()
    } else {
        format!("<Group><UUID>{BIN64}</UUID><Name>Recycle Bin</Name>{bin}</Group>")
    };
    let text = text.replace("</Group></Root>", &format!("{entries}{bin}</Group></Root>"));
    assert!(text.contains(entries), "the entries went in");
    let contents = kdbx::Contents {
        document: text.as_bytes(),
        binaries: Binaries::all(binaries),
        public_custom_data: None,
    };
    kdbx::seal(&compute(), PASSPHRASE, CHEAP, &random, &contents, size).unwrap()
}

fn open(file: &[u8]) -> Opened {
    file::open(&compute(), file, PASSPHRASE).expect("opens")
}

/// What a seal of `file` with `changes` writes: the attachments (protected,
/// bytes) and the document, read back from the file.
type Sealed = (Vec<u8>, Vec<(bool, Vec<u8>)>, String);

fn sealed(file: &[u8], changes: &[Change<'_>]) -> Sealed {
    let o = open(file);
    let out = file::seal(&compute(), &o, changes, &random(5), None).expect("seals");
    let k = kdbx::open(&compute(), &out, PASSPHRASE).expect("opens again");
    let held = k
        .binaries
        .iter()
        .map(|b| (b.protected, b.data.to_vec()))
        .collect();
    let doc = Document::read(&k.document, &k.inner_key).expect("reads");
    let text = String::from_utf8(doc.write(&[0u8; 64]).to_vec()).unwrap();
    (out, held, text)
}

fn three() -> Vec<Binary> {
    vec![binary(0, false), binary(1, true), binary(2, false)]
}

/// What a seal of a document holding `entries` keeps of three attachments.
fn kept(entries: &str) -> Vec<(bool, Vec<u8>)> {
    let all = three();
    let document = format!("<KeePassFile>{entries}</KeePassFile>");
    let kept = kdbx::kept_binaries(&all, document.as_bytes());
    kept.iter().map(|(p, d)| (p, d.to_vec())).collect()
}

/// Invariant: The attachment of the last entry deleted from a vault is cut off the file at the next seal.
/// Regression: An entry's removal left its attachment in the file, so a deleted secret stayed in the vault (main 866e789ba).
/// Owner: domain
#[test]
fn an_entry_deleted_takes_its_attachment_out_of_the_file() {
    let entries = [
        entry(A64, "first", &[&by_ref(0)], ""),
        entry(C64, "third", &[&by_ref(1)], ""),
    ]
    .concat();
    let file = vault(&entries, "", &three()[..2], STEP);
    let (_, held, text) = sealed(&file, &[Change::Remove(C)]);
    assert_eq!(held, vec![(false, data(0))]);
    assert!(!text.contains("third"));
}

/// Invariant: an attachment an entry, a history entry or a recycle bin entry still refers to is kept at a seal when another entry is deleted.
/// Regression: the seal counted only the entries in the groups as referring to attachments, so one a history or the bin still used was emptied.
/// Owner: domain
#[test]
fn an_attachment_still_used_by_another_entry_or_a_history_or_the_bin_is_kept() {
    // 0 is shared, 1 a history's, 2 the deleted entry's alone, 3 the bin's.
    let old = entry(D64, "old", &[&by_ref(1)], "");
    let entries = [
        entry(A64, "first", &[&by_ref(0)], &old),
        entry(B64, "second", &[&by_ref(0), &by_ref(2)], ""),
    ]
    .concat();
    let binned = entry(D64, "binned", &[&by_ref(3)], "");
    let mut four = three();
    four.push(binary(3, false));
    let file = vault(&entries, &binned, &four, STEP);
    let (_, held, _) = sealed(&file, &[Change::Remove(B)]);
    let want = [
        (false, data(0)),
        (true, data(1)),
        (false, Vec::new()),
        (false, data(3)),
    ];
    assert_eq!(held, want);
}

/// Invariant: a seal of a file holding an attachment reference it does not understand keeps every attachment.
/// Regression: a reference that did not read as a number was taken as no reference, so an attachment it named was emptied.
/// Owner: domain
#[test]
fn a_reference_that_is_not_understood_keeps_every_attachment() {
    let ok = entry(A64, "first", &[&by_ref(0)], "");
    assert_eq!(kept(&ok).len(), 1);
    let odd = |value: &str| format!("<Binary><Key>k</Key><Value {value}/></Binary>");
    for odd in [
        odd("Ref=\"x\""),
        odd("Ref=\" 1\""),
        odd("Ref=\"\""),
        // A Binary that is not a Key and a Value with a Ref.
        "<Binary/>".into(),
        "<Binary><Key>k</Key></Binary>".into(),
        "<Binary><Key>k</Key><Value>AAAA</Value></Binary>".into(),
        "<Binary><Key>k</Key><Value Ref=\"0\"/><Value Ref=\"1\"/></Binary>".into(),
        "<Binary><Key>k</Key><Other/></Binary>".into(),
    ] {
        assert_eq!(kept(&format!("{ok}{odd}")).len(), 3, "{odd}");
    }
    let file = vault(
        &[ok, entry(B64, "odd", &["Ref=\"x\""], "")].concat(),
        "",
        &three(),
        STEP,
    );
    let (_, held, _) = sealed(&file, &[]);
    assert_eq!(held.len(), 3);
}

/// Invariant: an attachment reference written with entities or spaces reads as the number it spells, and one past the last attachment changes nothing for the others.
/// Regression: a reference in another spelling was not matched, or one past the end shifted which attachments were kept.
/// Owner: domain
#[test]
fn a_reference_in_another_spelling_or_to_nothing_is_read_right() {
    let held = kept("<Binary><Key>k</Key><Value  Ref = '&#49;' /></Binary>");
    assert_eq!(held, [(false, Vec::new()), (true, data(1))]);
    let past = entry(A64, "past", &[&by_ref(77), &by_ref(0)], "");
    assert_eq!(kept(&past), [(false, data(0))]);
}

/// Invariant: an attachment no entry refers to in a file a KeePass app saved is emptied in place at the next seal, the others keeping their place.
/// Regression: only an attachment of an entry deleted in Faraday was dropped, so one a KeePass app left unreferenced stayed in the file.
/// Owner: domain
#[test]
fn a_file_with_an_attachment_nothing_refers_to_loses_it_at_the_next_seal() {
    let file = vault(&entry(A64, "first", &[&by_ref(1)], ""), "", &three(), STEP);
    let (_, held, _) = sealed(&file, &[]);
    assert_eq!(held, vec![(false, Vec::new()), (true, data(1))]);
}

/// Invariant: the size a vault's next seal writes counts only the attachments kept, so deleting the entry of a large attachment makes room for a note.
/// Regression: the size worked out before a seal counted an attachment the seal would leave out, so the vault grew for a note there was room for.
/// Owner: domain
#[test]
fn a_vault_grows_for_an_added_note_and_deleting_a_large_attachment_keeps_it_small() {
    let size = STEP;
    let big = Binary {
        protected: false,
        data: faraday_vault::kdbx::Shared::new(zeroize::Zeroizing::new(vec![0x5a; size - 12_000])),
    };
    let file = vault(&entry(A64, "big", &[&by_ref(0)], ""), "", &[big], size);
    let o = open(&file);
    let text = "x".repeat(20_000);
    let body = Body::Record(Record::new(kind::NOTE).with(field::NOTE, text.as_bytes()));
    let place = Place {
        uuid: [7; 16],
        group: "Notes",
        group_uuid: [200; 16],
        title: "Note",
        now: None,
    };
    let add = Change::Put { place, body: &body };
    let c = compute();
    let grown = o.next_size(&c, std::slice::from_ref(&add), None).unwrap();
    assert!(grown > size);
    let full = o.used(&c, &[]).unwrap();
    let gone = o.used(&c, &[Change::Remove(A)]).unwrap();
    assert!(gone + size / 2 < full, "{gone} bytes against {full}");
    assert_eq!(o.next_size(&c, &[Change::Remove(A)], None).unwrap(), size);
    let changes = [Change::Remove(A), add];
    let out = file::seal(&c, &o, &changes, &random(5), None).expect("seals once it is gone");
    assert_eq!(out.len(), file.len());
    assert_eq!(open(&out).read().items.len(), 1);
}

/// What pykeepass reads of `file`, or none where it is not installed.
fn pykeepass_reads(file: &[u8]) -> Option<String> {
    let dir = std::env::temp_dir().join(format!("faraday-attachments-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("vault.kdbx");
    std::fs::write(&path, file).unwrap();
    let out = std::process::Command::new("python3")
        .args(["-I", "-B"])
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/vectors/kdbx/reread.py"))
        .arg(&path)
        .arg(PASSPHRASE)
        .arg("more")
        .output();
    let _ = std::fs::remove_dir_all(&dir);
    let out = judges::started("python3", out)?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() && (err.contains("ModuleNotFoundError") || err.contains("ImportError"))
    {
        judges::missing("pykeepass");
        return None;
    }
    assert!(out.status.success(), "pykeepass: {err}");
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `keepassxc-cli` with the passphrase on stdin; none where it is not
/// installed (said, not silent).
fn keepassxc(
    args: &[&str],
    file: &std::path::Path,
    after: &[&str],
) -> Option<std::process::Output> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let child = Command::new("keepassxc-cli")
        .args(args)
        .arg(file)
        .args(after)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = judges::started("keepassxc-cli", child)?;
    let _ = child
        .stdin
        .take()?
        .write_all(format!("{PASSPHRASE}\n").as_bytes());
    child.wait_with_output().ok()
}

/// Invariant: A vault sealed with an attachment in the middle emptied in place still opens in pykeepass and KeePassXC, which read the others' bytes unchanged.
/// Regression: The attachment was removed from the middle of the list instead of emptied in place, so the others' references pointed at the wrong bytes.
/// Owner: domain
#[test]
fn other_readers_read_a_file_with_an_attachment_emptied_in_the_middle() {
    let entries = [
        entry(A64, "first", &[&by_ref(0)], ""),
        entry(B64, "second", &[&by_ref(1)], ""),
        entry(C64, "third", &[&by_ref(2)], ""),
    ]
    .concat();
    let file = vault(&entries, "", &three(), STEP);
    let (out, held, _) = sealed(&file, &[Change::Remove(B)]);
    let want = [(false, data(0)), (true, Vec::new()), (false, data(2))];
    assert_eq!(held, want);
    if let Some(text) = pykeepass_reads(&out) {
        for (title, n) in [("first", 0), ("third", 2)] {
            let line = format!("attachment: f0-{title}={}", hex(&data(n)));
            assert!(text.contains(&line), "{text}");
        }
        assert!(!text.contains(&hex(&data(1))), "{text}");
    }
    let dir = std::env::temp_dir().join(format!("faraday-attachments-xc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("vault.kdbx");
    std::fs::write(&path, out).unwrap();
    let listed = keepassxc(&["ls", "-q", "-R"], &path, &[]);
    let Some(listed) = listed else {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    };
    let text = String::from_utf8_lossy(&listed.stdout).into_owned();
    assert!(listed.status.success(), "{text} {:?}", listed.stderr);
    assert!(text.contains("first") && text.contains("third"), "{text}");
    for (title, n) in [("first", 0u8), ("third", 2)] {
        let name = format!("f0-{title}");
        let got = keepassxc(
            &["attachment-export", "-q", "--stdout"],
            &path,
            &[title, &name],
        )
        .expect("runs");
        assert!(got.status.success(), "{:?}", got.stderr);
        assert_eq!(got.stdout, data(n), "{title}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
