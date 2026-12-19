//! The file vault (`faraday_vault::file`, `docs/VAULT.md` §2 to §5, §7.1,
//! §8): made, opened, changed and sealed again, its count going up; the
//! lengths of a file at its step and at the ceiling; a file a KeePass app saved opened and sealed
//! as Faraday writes a vault; a read-only vault refused; a seal that does
//! not fit named by the bytes over.

use crate::judges;

use std::cell::Cell;
use std::path::PathBuf;

use faraday_crypto::work::Compute;
use faraday_vault::file::{
    self, CEILING, Change, Error, Opened, ReadOnly, Rekey, STEP, STEPS_KIB, file_len,
};
use faraday_vault::kdbx::items::{Body, Format, Place, Unwritable};
use faraday_vault::kdbx::xml::{Document, Entry};
use faraday_vault::kdbx::{self, Components, RANDOM_LEN, items};
use faraday_vault::records::{field, kind};
use faraday_vault::{Cost, Record};

const PASSPHRASE: &str = "kdbx vector passphrase";
const ID: [u8; 16] = [0x5a; 16];
/// Argon2 at the least a reader accepts: 8 MiB, one pass, one lane.
const CHEAP: Cost = Cost {
    memory_kib: 8 * 1024,
    passes: 1,
    lanes: 1,
};
/// 2023-11-14T22:13:20Z.
const NOW: u64 = 1_700_000_000;
/// A plaintext length for the tests that seal by hand: two steps.
const SMALL: usize = 2 * STEP;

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

fn vector(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/vectors/kdbx")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn made() -> Vec<u8> {
    file::create(
        &compute(),
        ID,
        "Savings",
        CHEAP,
        "correct horse",
        &random(1),
        Some(NOW),
    )
    .expect("creates")
}

/// A vault holding `changes` from its first seal, at the least cost.
fn holding(changes: &[Change<'_>]) -> Vec<u8> {
    file::create_holding(
        &compute(),
        ID,
        "Savings",
        CHEAP,
        "correct horse",
        &Components::none(),
        &random(1),
        Some(NOW),
        changes,
    )
    .expect("creates")
}

fn open(bytes: &[u8], passphrase: &str) -> Opened {
    match file::open(&compute(), bytes, passphrase) {
        Ok(o) => o,
        Err(e) => panic!("does not open: {e:?}"),
    }
}

fn note(n: u8, text: &str) -> (Record, [u8; 16]) {
    (
        Record::new(kind::NOTE).with(field::NOTE, text.as_bytes()),
        [n; 16],
    )
}

fn place(uuid: [u8; 16]) -> Place<'static> {
    Place {
        uuid,
        group: "Notes",
        group_uuid: [200; 16],
        title: "Note",
        now: None,
    }
}

/// Invariant: A vault opens under its passphrase with the name and identifier it was made with, and each seal raises its count, states its time or none, and takes the cost Faraday writes.
/// Regression: The count was not raised at a seal, so an older copy of a vault could not be told from a newer one.
/// Owner: domain
#[test]
fn a_vault_is_made_opened_and_sealed_again_with_its_count_going_up() {
    let o = open(&made(), "correct horse");
    assert_eq!(o.read().seals, 1);
    assert_eq!(o.read().sealed.as_deref(), Some("2023-11-14T22:13:20Z"));
    assert_eq!(o.read().label, "Savings");
    assert_eq!(o.vault_id(), *b"5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a");
    // Slow: two seals at the cost Faraday writes.
    let second = file::seal(&compute(), &o, &[], &random(2), Some(NOW + 100)).expect("seals");
    let o = open(&second, "correct horse");
    assert_eq!(o.read().seals, 2);
    assert_eq!(o.read().sealed.as_deref(), Some("2023-11-14T22:15:00Z"));
    let third = file::seal(&compute(), &o, &[], &random(3), None).expect("seals");
    let o = open(&third, "correct horse");
    assert_eq!(o.read().seals, 3);
    assert_eq!(o.read().sealed, None);
    let written = Cost {
        memory_kib: STEPS_KIB[0],
        passes: 3,
        lanes: 4,
    };
    assert_eq!(o.facts().header.cost, written);
}

/// Invariant: The time of a seal is written as the UTC date and time it was, across a leap day, a year's end and a century that has no leap day.
/// Regression: The day was worked out without the century rule, so dates from March 2100 were a day off.
/// Owner: domain
#[test]
fn the_clock_is_written_as_utc_across_a_leap_day() {
    for (unix, text) in [
        (951_868_799, "2000-02-29T23:59:59Z"),
        (1_767_225_599, "2025-12-31T23:59:59Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
    ] {
        assert_eq!(items::utc_time(unix).as_deref(), Some(text));
    }
}

/// Invariant: A new vault is 33,153 bytes and the largest 134,222,685, as the vault document says, and a new one states its size and Faraday's settings.
/// Regression: The room for the header or a block's frame was counted wrong, so a vault's size was not known from its length.
/// Owner: domain
#[test]
fn a_new_vault_is_one_step_and_the_largest_has_the_length_the_spec_gives() {
    let bytes = made();
    assert_eq!(bytes.len(), 33_153);
    assert_eq!(file_len(STEP), 33_153);
    assert_eq!(file_len(CEILING), 134_222_685);
    let facts = file::inspect(&bytes).expect("inspects");
    assert_eq!(facts.size, Some(STEP));
    assert_eq!(facts.len, 33_153);
    assert!(!facts.other_settings());
}

/// Invariant: A seal of contents past the largest vault is refused with the bytes they are over.
/// Regression: Attachments were left out of the count, so a vault past the ceiling was sealed and then refused at every open.
/// Owner: domain
#[test]
fn contents_past_the_largest_vault_are_refused_by_the_bytes_over() {
    // Slow: the file holds the largest vault's 128 MiB, inflated here.
    // One attachment of zeros, 64 KiB under the ceiling (a gzip-compressed
    // file pykeepass wrote), and three notes that do not fit in the room
    // left.
    let o = open(
        &vector("pykeepass-chacha20-argon2id-gzip-nearly-full.kdbx"),
        PASSPHRASE,
    );
    let held = notes(3);
    let changes = puts(&held);
    let err = file::seal(&compute(), &o, &changes, &random(7), Some(NOW)).err();
    let Some(Error::Full { over }) = err else {
        panic!("not refused as full: {err:?}");
    };
    // Three notes of 30,000 bytes, less the 64 KiB that were free.
    assert!(
        (90_000 - 65_536..CEILING).contains(&over),
        "{over} bytes over"
    );
}

/// `n` notes of 30,000 bytes each, as changes to put in it.
fn notes(n: u8) -> Vec<(Body, [u8; 16])> {
    (1..=n)
        .map(|i| {
            let (r, u) = note(i, &char::from(b'a' + i).to_string().repeat(30_000));
            (Body::Record(r), u)
        })
        .collect()
}

fn puts(held: &[(Body, [u8; 16])]) -> Vec<Change<'_>> {
    held.iter()
        .map(|(body, u)| Change::Put {
            place: place(*u),
            body,
        })
        .collect()
}

/// Invariant: A vault file is the length of the smallest step that holds its contents, and is smaller again once they are removed.
/// Regression: The size of the opened file was kept as the least, so a vault never shrank and its length told what it once held.
/// Owner: domain
#[test]
fn a_seal_pads_to_the_smallest_step_that_holds_it_and_the_vault_shrinks_with_what_it_holds() {
    let c = compute();
    let held = notes(2);
    let two = puts(&held);
    // 60,000 bytes and the document: three steps.
    let used = open(&made(), "correct horse").used(&c, &two).unwrap();
    assert!(used > 2 * STEP && used <= 3 * STEP, "{used}");
    let big = holding(&two);
    assert_eq!(big.len(), file_len(3 * STEP));
    assert_eq!(file::inspect(&big).unwrap().size, Some(3 * STEP));
    let o = open(&big, "correct horse");
    let gone = [Change::Remove(held[1].1)];
    assert_eq!(o.next_size(&c, &gone, Some(NOW)), Ok(2 * STEP));
    let smaller = file::seal(&c, &o, &gone, &random(8), Some(NOW)).unwrap();
    assert_eq!(smaller.len(), file_len(2 * STEP));
    assert_eq!(open(&smaller, "correct horse").read().items.len(), 1);
}

/// Invariant: A compressed file states no size, even where its length is one a Faraday vault has.
/// Regression: The size was read from the length alone, so a KeePass file was shown with room it may not have.
/// Owner: domain
#[test]
fn a_compressed_file_the_length_of_a_size_does_not_state_that_size() {
    let mut bytes = vector("pykeepass-aes-argon2d-gzip.kdbx");
    let head = kdbx::head_len(&bytes).unwrap();
    // Two block frames follow a plaintext of the smallest size.
    let want = head + SMALL + 72;
    assert!(bytes.len() < want);
    bytes.resize(want, 0);
    assert_eq!(file::inspect(&bytes).unwrap().size, None);
}

/// Invariant: A vault a KeePass app saved opens with its items, and its first seal makes it a vault as Faraday writes one.
/// Regression: A seal kept the app's cipher or compression, so the vault stayed one Faraday says is saved in other settings.
/// Owner: domain
#[test]
fn a_file_a_keepass_app_saved_opens_and_is_sealed_as_faraday_writes_one() {
    let bytes = vector("pykeepass-aes-argon2d-gzip.kdbx");
    let facts = file::inspect(&bytes).unwrap();
    assert_eq!(facts.size, None);
    assert!(facts.other_settings());
    let o = open(&bytes, PASSPHRASE);
    assert_eq!(o.read().format, Format::Foreign);
    assert_eq!(o.read().seals, 0);
    assert_eq!(o.read().items.len(), 1);
    assert_eq!(o.next_size(&compute(), &[], Some(NOW)), Ok(STEP));
    let sealed = file::seal(&compute(), &o, &[], &random(5), Some(NOW)).unwrap();
    assert_eq!(sealed.len(), file_len(STEP));
    let facts = file::inspect(&sealed).unwrap();
    assert!(!facts.other_settings());
    assert_eq!(facts.size, Some(STEP));
    let o = open(&sealed, PASSPHRASE);
    assert_eq!(o.read().format, Format::Faraday);
    assert_eq!(o.read().seals, 1);
    assert_eq!(o.read().items.len(), 1);
}

/// Invariant: A seal never lowers a vault's passes, and raises a smaller memory to the first step Faraday writes.
/// Regression: Every seal wrote three passes, so a vault made to cost more was made weaker by its first save.
/// Owner: domain
#[test]
fn a_file_with_more_than_three_passes_keeps_them_and_a_small_memory_takes_the_first_step() {
    let cost = Cost {
        memory_kib: 8 * 1024,
        passes: 5,
        lanes: 1,
    };
    let bytes = file::create(&compute(), ID, "x", cost, "p", &random(1), None).unwrap();
    let o = open(&bytes, "p");
    let next = o.next_cost();
    assert_eq!((next.memory_kib, next.passes, next.lanes), (65_536, 5, 4));
    let o = open(&made(), "correct horse");
    assert_eq!(o.next_cost().passes, 3);
}

/// Invariant: What a vault is said to take counts its entries' history and recycle bin.
/// Regression: The size was counted from the items shown, so a vault with a long history was refused at its ceiling with room still shown.
/// Owner: domain
#[test]
fn history_and_the_recycle_bin_count_toward_the_size() {
    let bytes = vector("pykeepass-chacha20-argon2id-plain-history.kdbx");
    let o = open(&bytes, PASSPHRASE);
    let held = kdbx::open(&compute(), &bytes, PASSPHRASE)
        .expect("opens")
        .document
        .len();
    let used = o.used(&compute(), &[]).unwrap();
    assert!(used >= held, "{used} bytes used of {held} in the document");
}

/// Invariant: An entry in the recycle bin or in another's history is counted there and never shown as an item.
/// Regression: The reader walked the bin as any other group, so a deleted key was loaded at the unlock.
/// Owner: domain
#[test]
fn a_note_in_the_recycle_bin_or_in_a_history_is_not_an_item() {
    let (r, u) = note(1, "in the bin");
    let mut doc = Document::new(ID, "Savings");
    items::put(&compute(), &mut doc, &place(u), &Body::Record(r)).unwrap();
    let random = random(9);
    let text = String::from_utf8(doc.write(kdbx::inner_key_of(&random)).to_vec()).unwrap();
    let seal = |xml: &str| {
        let contents = kdbx::Contents {
            document: xml.as_bytes(),
            binaries: faraday_vault::kdbx::Binaries::all(&[]),
            public_custom_data: None,
        };
        kdbx::seal(&compute(), "p", CHEAP, &random, &contents, SMALL).unwrap()
    };
    assert_eq!(open(&seal(&text), "p").read().items.len(), 1);
    // The group the note is in becomes the recycle bin.
    let name = text.find("<Name>Notes</Name>").unwrap();
    let from = text[..name].rfind("<UUID>").unwrap();
    let group = &text[from..name];
    let in_bin = text.replacen(
        "<RecycleBinUUID>AAAAAAAAAAAAAAAAAAAAAA==</RecycleBinUUID>",
        &format!(
            "<RecycleBinUUID>{}</RecycleBinUUID>",
            group
                .trim_start_matches("<UUID>")
                .trim_end_matches("</UUID>")
        ),
        1,
    );
    assert_ne!(in_bin, text);
    let o = open(&seal(&in_bin), "p");
    assert!(o.read().items.is_empty(), "a key in the bin loaded");
    assert_eq!(o.read().recycle_bin, 1);

    // The note's entry becomes a history version of a plain entry.
    let at = text.find("<Entry>").unwrap();
    let end = text.find("</Entry>").unwrap() + "</Entry>".len();
    let entry = &text[at..end];
    let in_history = format!(
        "{}<Entry><UUID>AwMDAwMDAwMDAwMDAwMDAw==</UUID><History>{entry}</History></Entry>{}",
        &text[..at],
        &text[end..]
    );
    let o = open(&seal(&in_history), "p");
    // The plain entry around it is the one item; the note in its history is not.
    assert_eq!(o.read().items.len(), 1, "a key in a history loaded");
    assert!(
        o.read().items.iter().all(|i| i.uuid != u),
        "the note in a history is an item"
    );
    assert_eq!(o.read().history, 1);
}

/// Invariant: What an opened vault takes as it is, counted in place, is what its seal takes, and counting changes nothing in it.
/// Regression: The count left its own stamp in the document, so a vault only looked at held a seal count it was never sealed with.
/// Owner: domain
#[test]
fn the_size_of_a_file_as_it_is_counted_in_place_is_what_a_seal_takes() {
    let bytes = vector("pykeepass-chacha20-argon2id-plain-history.kdbx");
    let mut o = open(&bytes, PASSPHRASE);
    assert_eq!((o.read().history, o.read().recycle_bin), (1, 1));
    let items = |o: &Opened| -> Vec<(String, String)> {
        o.document()
            .custom()
            .items()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    };
    let before = items(&o);
    let used = o.used(&compute(), &[]).unwrap();
    assert_eq!(o.base_used().unwrap(), used);
    assert_eq!(items(&o), before);
}

/// Invariant: An entry's history and the recycle bin of a vault a KeePass app saved are still there after a seal that adds to it.
/// Regression: A seal wrote only the items Faraday shows, so old versions and deleted entries were lost.
/// Owner: domain
#[test]
fn history_and_the_recycle_bin_survive_a_seal_that_grows() {
    let c = compute();
    let bytes = vector("pykeepass-chacha20-argon2id-plain-history.kdbx");
    let o = open(&bytes, PASSPHRASE);
    let before = o.read().items.len();
    let held = notes(2);
    let two = puts(&held);
    let sealed = file::seal(&c, &o, &two, &random(7), Some(NOW)).unwrap();
    assert_eq!(sealed.len(), file_len(3 * STEP));
    let o = open(&sealed, PASSPHRASE);
    assert_eq!((o.read().history, o.read().recycle_bin), (1, 1));
    assert_eq!(o.read().items.len(), before + 2);
}

/// A vault file whose document is `doc`, sealed here.
fn sealed_document(doc: &Document) -> Vec<u8> {
    let random = random(9);
    let xml = doc.write(kdbx::inner_key_of(&random));
    let contents = kdbx::Contents {
        document: &xml,
        binaries: faraday_vault::kdbx::Binaries::all(&[]),
        public_custom_data: None,
    };
    kdbx::seal(&compute(), "p", CHEAP, &random, &contents, SMALL).unwrap()
}

/// Invariant: A vault of a newer format, or one that reads two ways, refuses every change and every seal.
/// Regression: One kind of change did not look at why a vault is read-only, so a newer vault was written back without what it held.
/// Owner: domain
#[test]
fn a_read_only_vault_refuses_every_change_for_either_reason() {
    let mut newer = Document::new(ID, "Newer");
    newer.custom_mut().set("faraday.format", "2").unwrap();
    let mut text = String::from_utf8(Document::new(ID, "Two").write(&[0; 64]).to_vec()).unwrap();
    let at = text.find("</DatabaseName>").unwrap() + "</DatabaseName>".len();
    text.insert_str(at, "<DatabaseName>second</DatabaseName>");
    let ambiguous = Document::read(text.as_bytes(), &[0; 64]).unwrap();

    let (r, u) = note(1, "x");
    let body = Body::Record(r);
    let plan = Record::new(kind::PLAN)
        .with(field::PLAN_PLACE, b"Home")
        .with(field::PLAN_ANSWERS, b"seeds 1");
    let signed = Record::new(kind::AMOUNTS)
        .with(field::AMOUNTS_TX, &[1; 32])
        .with(field::AMOUNTS_INPUT, &5u64.to_le_bytes());
    for (doc, is_newer) in [(&newer, true), (&ambiguous, false)] {
        let o = open(&sealed_document(doc), "p");
        match (o.read_only(), is_newer) {
            (Some(ReadOnly::Newer(f)), true) => assert_eq!(f, "2"),
            (Some(ReadOnly::Ambiguous(_)), false) => {}
            (other, _) => panic!("{other:?}"),
        }
        for change in [
            Change::Put {
                place: place(u),
                body: &body,
            },
            Change::Plan {
                n: 1,
                record: &plan,
            },
            Change::Signed(&signed),
            Change::Label("Renamed"),
        ] {
            let changes = [change];
            assert_eq!(o.used(&compute(), &changes).err(), Some(Error::ReadOnly));
        }
        assert_eq!(
            file::seal(&compute(), &o, &[], &random(1), None).err(),
            Some(Error::ReadOnly)
        );
    }
}

/// Invariant: An open says what a vault's document and attachments take before it reads them, and ends there when the caller has not the memory.
/// Regression: The caller was asked after the document was parsed, so a large vault took the memory it was to be refused for.
/// Owner: domain
#[test]
fn an_open_is_asked_what_the_document_and_attachments_take_before_it_reads_on() {
    let bytes = made();
    let asked = Cell::new(None);
    let refused = file::open_within(
        &compute(),
        &bytes,
        "correct horse",
        &mut |_| Ok(()),
        &mut |document, attachments| {
            asked.set(Some((document, attachments)));
            Err(7777)
        },
        None,
    );
    assert!(matches!(refused, Err(Error::Memory(7777))));
    let (document, attachments) = asked.get().expect("asked");
    assert_eq!(attachments, 0);
    // The document is what the opened vault says it holds.
    let opened = open(&bytes, "correct horse");
    assert_eq!(document, opened.held().0);
}

/// What pykeepass reads of `file` under `passphrase`: its output, or none
/// where pykeepass is not installed (said, and a failure when judges are required).
fn pykeepass_reads(file: &[u8], passphrase: &str) -> Option<String> {
    let dir = std::env::temp_dir().join(format!("faraday-file-rekey-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("vault.kdbx");
    std::fs::write(&path, file).unwrap();
    let out = std::process::Command::new("python3")
        .args(["-I", "-B"])
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/vectors/kdbx/reread.py"))
        .arg(&path)
        .arg(passphrase)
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

/// Invariant: A vault sealed under a new passphrase and memory step opens under the new one alone, with all it held, here and in pykeepass.
/// Regression: The new file was sealed under the passphrase the vault was opened with, so a changed passphrase did not take.
/// Owner: domain
#[test]
fn a_seal_under_a_new_passphrase_and_step_opens_under_the_new_and_not_the_old() {
    // Slow: the second memory step, 128 MiB, derived for the seal and for each open.
    let (record, uuid) = note(9, "kept");
    let body = Body::Record(record);
    let put = Change::Put {
        place: place(uuid),
        body: &body,
    };
    let o = open(&holding(&[put]), "correct horse");
    let rekey = Rekey {
        passphrase: Some("battery staple"),
        memory_kib: Some(STEPS_KIB[1]),
        ..Default::default()
    };
    let sealed = file::seal_with(&compute(), &o, &[], rekey, &random(3), Some(NOW + 5)).unwrap();
    let n = open(&sealed, "battery staple");
    assert_eq!(n.facts().header.cost.memory_kib, STEPS_KIB[1]);
    assert_eq!(n.read().seals, 2);
    assert_eq!(n.read().items.len(), 1);
    assert_eq!(
        file::open(&compute(), &sealed, "correct horse").err(),
        Some(Error::Kdbx(kdbx::Error::Passphrase))
    );
    if let Some(text) = pykeepass_reads(&sealed, "battery staple") {
        assert!(text.contains("Note"), "{text}");
    }
}

/// Invariant: A seal refuses an empty new passphrase, and a memory that is not one of the steps Faraday writes.
/// Regression: An empty new passphrase was taken as none given, so the vault kept the old one while the person was told it changed.
/// Owner: domain
#[test]
fn a_seal_refuses_an_empty_passphrase_and_a_step_that_is_none() {
    let o = open(&made(), "correct horse");
    let empty = Rekey {
        passphrase: Some(""),
        memory_kib: None,
        ..Default::default()
    };
    assert!(matches!(
        file::seal_with(&compute(), &o, &[], empty, &random(2), None),
        Err(Error::Kdbx(kdbx::Error::EmptyPassphrase))
    ));
    let odd = Rekey {
        passphrase: None,
        memory_kib: Some(100_000),
        ..Default::default()
    };
    assert_eq!(
        file::seal_with(&compute(), &o, &[], odd, &random(2), None).err(),
        Some(Error::Kdbx(kdbx::Error::Cost))
    );
}

/// The text of the entry titled `title` in a sealed file's document.
fn entry_text(sealed: &[u8], passphrase: &str, title: &str) -> String {
    let k = kdbx::open(&compute(), sealed, passphrase).expect("opens");
    let doc = Document::read(&k.document, &k.inner_key).unwrap();
    let text = String::from_utf8(doc.write(&[0; 64]).to_vec()).unwrap();
    let at = text
        .find(&format!("<Value>{title}</Value>"))
        .expect("title");
    let start = text[..at].rfind("<Entry>").unwrap();
    let end = at + text[at..].find("</Entry>").unwrap() + "</Entry>".len();
    text[start..end].to_string()
}

/// Invariant: An entry Faraday cannot read is never changed or removed, alone or among other changes, and a seal keeps it as it was.
/// Regression: Only the first change of a batch was checked, so an entry of a newer kind was overwritten by the one after it.
/// Owner: domain
#[test]
fn an_unreadable_entry_is_not_changed_among_readable_ones_and_is_kept_as_it_was() {
    // A note, then an entry Faraday cannot read, then another note.
    let mut doc = Document::new(ID, "Vault");
    let (r, first) = note(1, "before");
    let (r2, last) = note(3, "after");
    for (r, u) in [(r, first), (r2, last)] {
        items::put(&compute(), &mut doc, &place(u), &Body::Record(r)).unwrap();
        if u == first {
            let mut bad = Entry::new([2; 16]);
            bad.set_field("Title", "unreadable one", false).unwrap();
            bad.custom_mut().set("faraday.kind", "rocket").unwrap();
            doc.root_mut().push_entry(bad).unwrap();
        }
    }
    let sealed = sealed_document(&doc);
    let o = open(&sealed, "p");
    assert_eq!(o.read().items.len(), 2);
    assert!(o.read().unreadable.iter().any(|u| u.uuid == Some([2; 16])));
    let kept = entry_text(&sealed, "p", "unreadable one");

    let (r, _) = note(2, "overwritten");
    let (fine, _) = note(9, "a good change");
    let body = Body::Record(r);
    let fine = Body::Record(fine);
    let refused = Some(Error::Unwritable(Unwritable::Unreadable));
    let attempts: Vec<Vec<Change<'_>>> = vec![
        vec![Change::Put {
            place: place([2; 16]),
            body: &body,
        }],
        vec![Change::Remove([2; 16])],
        // A readable item is changed first, the unreadable one after it.
        vec![
            Change::Put {
                place: place([3; 16]),
                body: &fine,
            },
            Change::Put {
                place: place([2; 16]),
                body: &body,
            },
        ],
        vec![
            Change::Remove([1; 16]),
            Change::Put {
                place: place([9; 16]),
                body: &fine,
            },
            Change::Remove([2; 16]),
        ],
    ];
    for changes in &attempts {
        assert_eq!(o.used(&compute(), changes).err(), refused);
    }

    assert_eq!(
        file::seal(&compute(), &o, &attempts[2], &random(5), Some(NOW)).err(),
        refused
    );

    // The readable ones around it change, and it comes out byte for byte.
    let changes = [
        Change::Put {
            place: place(first),
            body: &fine,
        },
        Change::Remove(last),
    ];
    let next = file::seal(&compute(), &o, &changes, &random(6), Some(NOW)).unwrap();
    assert_eq!(entry_text(&next, "p", "unreadable one"), kept);
    let o = open(&next, "p");
    assert_eq!(o.read().items.len(), 1);
    assert!(o.read().unreadable.iter().any(|u| u.uuid == Some([2; 16])));
}

/// Invariant: What items are said to take in a vault not yet made is what they take in it once it is made.
/// Regression: The count for a new vault left out its name or the stamp of its seal, so items said to fit did not.
/// Owner: domain
#[test]
fn items_take_in_a_new_vault_what_they_were_said_to() {
    let held = notes(2);
    let said = file::used_new(&compute(), "Savings", &puts(&held)).unwrap();
    let o = open(&holding(&puts(&held)), "correct horse");
    assert_eq!(o.used(&compute(), &[]), Ok(said));
}
