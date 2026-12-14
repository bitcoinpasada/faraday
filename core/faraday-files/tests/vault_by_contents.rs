//! A vault on a stick is told by its contents, whatever its name: the
//! KDBX 4 signature and a vault's length (`docs/VAULT.md` §1.1).
//! A copy made by a tool that writes short names only is still a vault,
//! and no write goes over it as over any other file.

use std::collections::BTreeMap;

use faraday_codec::vault_file::SIGNATURE;
use faraday_crypto::work::Compute;
use faraday_files::{
    OnTaken, Place, Unrenamed, WriteRefused, Zeroed, finish_vault_writes, rename, vault_names,
    write_any, write_replacing, write_vault, write_vault_over,
};
use faraday_text::Text;

#[derive(Default)]
struct Memory {
    files: BTreeMap<String, Vec<u8>>,
    /// A stick that keeps a hidden part file cut short, so its read-back
    /// differs.
    cuts_parts: bool,
}

impl Place for Memory {
    fn files(&mut self) -> Result<Vec<(Text, u64)>, faraday_files::Failed> {
        Ok(self
            .files
            .iter()
            .map(|(n, b)| (Text::of(n), b.len() as u64))
            .collect())
    }
    fn read(&mut self, name: &str, _max: u64) -> Result<Vec<u8>, faraday_files::Failed> {
        self.files
            .get(name)
            .cloned()
            .ok_or_else(|| faraday_files::Failed::from(Text::of("no such file")))
    }
    fn create(&mut self, name: &str, bytes: &[u8]) -> Result<(), faraday_files::Failed> {
        if self.files.contains_key(name) {
            return Err(Text::of("taken").into());
        }
        let kept = if self.cuts_parts && name.starts_with(".faraday-") {
            &bytes[..bytes.len() - 1]
        } else {
            bytes
        };
        self.files.insert(name.into(), kept.to_vec());
        Ok(())
    }
    fn remove(&mut self, name: &str) -> Result<(), faraday_files::Failed> {
        self.files
            .remove(name)
            .map(|_| ())
            .ok_or_else(|| faraday_files::Failed::from(Text::of("no such file")))
    }
    fn wipe(&mut self, name: &str) -> Result<faraday_files::Wiped, faraday_files::Failed> {
        self.remove(name).map(|()| faraday_files::Wiped::Zeroed)
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), faraday_files::Failed> {
        if self.files.contains_key(to) {
            return Err(Text::of("taken").into());
        }
        let b = self
            .files
            .remove(from)
            .ok_or_else(|| faraday_files::Failed::from(Text::of("no such file")))?;
        self.files.insert(to.into(), b);
        Ok(())
    }
    fn space(&mut self) -> Result<(u64, u64), faraday_files::Failed> {
        Ok((0, 0))
    }
    fn zero_free(&mut self, _from: u32) -> Result<Zeroed, faraday_files::Failed> {
        Ok(Zeroed {
            next: 2,
            total: 0,
            done: true,
        })
    }
    fn make_empty(&mut self) -> Result<(), faraday_files::Failed> {
        self.files.clear();
        Ok(())
    }
}

/// A whole KDBX 4 file of a vault's shape: the signatures and version,
/// a header that ends at once, 64 bytes where its hash and HMAC are
/// (`salt` tells two vaults apart) and a stream of one block and the
/// empty block.
fn kdbx4(salt: u8, body: usize) -> Vec<u8> {
    let mut v = SIGNATURE.to_vec();
    v.extend_from_slice(&[0, 0, 4, 0]);
    v.extend_from_slice(&[0, 0, 0, 0, 0]);
    v.extend_from_slice(&[salt; 64]);
    v.extend_from_slice(&[9; 32]);
    v.extend_from_slice(&(body as u32).to_le_bytes());
    v.resize(v.len() + body, 5);
    v.extend_from_slice(&[9; 32]);
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

/// A vault of the smallest size.
fn vault(salt: u8) -> Vec<u8> {
    kdbx4(salt, 65_536)
}

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-files' tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

/// Invariant: A vault on a stick is found by its KDBX 4 signature and a vault's length, under any name, and a file of another shape is not, whatever its name.
/// Regression: Vaults are found by their .kdbx name, so a short-name copy is missed and a renamed file is taken for a vault.
/// Owner: domain
#[test]
fn a_vault_is_found_by_its_contents_under_any_name() {
    let mut place = Memory::default();
    place.files.insert("VAULT~1.KDB".into(), vault(1));
    place.files.insert("vault".into(), vault(2));
    place.files.insert("named.kdbx".into(), vault(3));
    // Named `.kdbx` and holding other bytes: not a vault.
    place.files.insert("fake.kdbx".into(), vec![7; 65_800]);
    // Other bytes of a vault's length, and the signature at another length.
    place.files.insert("data.bin".into(), vec![7; 65_800]);
    let mut short = SIGNATURE.to_vec();
    short.extend_from_slice(&[0, 0, 4, 0]);
    short.extend_from_slice(&[0; 100]);
    place.files.insert("short.bin".into(), short);
    let files = place.files().unwrap();
    assert_eq!(
        vault_names(&compute(), &mut place, &files),
        ["VAULT~1.KDB", "named.kdbx", "vault"]
    );
}

/// Invariant: A vault whose block stream does not end where the file ends is not written back.
/// Regression: The write-back checks the signature and length only, so a vault with a block running past its end goes over a good copy.
/// Owner: domain
#[test]
fn a_vault_whose_stream_does_not_end_with_the_file_is_not_written_back() {
    let mut place = Memory::default();
    let mut odd = vault(1);
    odd[113..117].copy_from_slice(&70_000u32.to_le_bytes());
    assert!(write_vault(&compute(), &mut place, "v.kdbx", &odd, &[]).is_err());
    assert!(place.files.is_empty());
}

/// A part file as an interrupted write-back leaves it.
fn part(name: &str) -> String {
    format!(".faraday-{name}.part")
}

/// Invariant: An interrupted write-back's part file finishes only under a name a vault may have, ending in its own suffix.
/// Regression: A part file takes whatever name it carries, so a planted part becomes autorun.inf or a name Windows cannot open (main 11967b85c).
/// Owner: domain
#[test]
fn an_interrupted_write_back_finishes_only_under_a_name_a_vault_may_have() {
    let mut place = Memory::default();
    // Its original is gone: the copy takes the name.
    place.files.insert(part("mine.kdbx"), vault(1));
    // A crafted part file for a name no vault is written under.
    place.files.insert(part("autorun.inf"), vault(2));
    place.files.insert(part("a:b.kdbx"), vault(3));
    // The short name of a vault that was replaced: kept as a `.kdbx`.
    place.files.insert(part("VAULT~1.KDB"), vault(4));
    finish_vault_writes(&mut place);
    assert_eq!(place.files["mine.kdbx"], vault(1));
    assert!(!place.files.contains_key("autorun.inf"));
    assert!(!place.files.contains_key("a:b.kdbx"));
    assert_eq!(place.files["VAULT~1.KDB.kdbx"], vault(4));
}

/// Invariant: A replacing write never goes over a vault kept under another name.
/// Regression: A file write replaces any file of its length, so a vault's short-name copy is overwritten.
/// Owner: domain
#[test]
fn a_replacing_write_never_goes_over_a_vault_under_another_name() {
    let mut place = Memory::default();
    place.files.insert("VAULT~1.KDB".into(), vault(1));
    let wrote = write_replacing(&mut place, "VAULT~1.KDB", b"notes").unwrap();
    assert_ne!(wrote, "VAULT~1.KDB");
    assert_eq!(place.files["VAULT~1.KDB"], vault(1));
}

/// Invariant: A replacing write of any name or contents leaves every vault on the stick and goes beside it.
/// Regression: A replacing write of the same name removes the vault already there.
/// Owner: domain
#[test]
fn a_replacing_write_never_removes_or_overwrites_a_vault() {
    // Another vault of the same name: the old one stays, the new one goes
    // beside it.
    let mut place = Memory::default();
    place.files.insert("vault.kdbx".into(), vault(1));
    let wrote = write_any(&compute(), &mut place, "vault.kdbx", &vault(2), true).unwrap();
    assert_eq!(wrote, "vault-2.kdbx");
    assert_eq!(place.files["vault.kdbx"], vault(1));
    // Whatever name's case or contents the write carries, a vault on the
    // stick stays, and the new file goes beside it.
    let old = b"KDBX vault bytes".to_vec();
    for (name, bytes) in [
        ("VAULT.KDBX", b"KDBX other".as_slice()),
        ("vault.kdbx", b"not a vault".as_slice()),
    ] {
        let mut place = Memory::default();
        place.files.insert("vault.kdbx".into(), old.clone());
        let wrote = write_any(&compute(), &mut place, name, bytes, true).unwrap();
        assert_ne!(wrote.to_ascii_lowercase(), "vault.kdbx", "{name}");
        assert_eq!(place.files["vault.kdbx"], old, "{name}");
    }
}

/// Invariant: A sealed vault goes back over its own copy kept under a short name.
/// Regression: The write-back looks for the vault's long name only, so a copy under its short name gets a second file beside it.
/// Owner: domain
#[test]
fn a_sealed_vault_goes_back_over_its_own_copy_under_a_short_name() {
    let mut place = Memory::default();
    place.files.insert("VAULT~1.KDB".into(), vault(1));
    let mut sealed = vault(1);
    sealed[60] = 9;
    let wrote = write_vault(
        &compute(),
        &mut place,
        "vault.kdbx",
        &sealed,
        &[sha(&vault(1))],
    )
    .unwrap();
    assert_eq!(wrote, "VAULT~1.KDB");
    assert_eq!(place.files["VAULT~1.KDB"], sealed);
    assert_eq!(place.files.len(), 1);
}

/// The SHA-256 of a file, as the app keeps it for a copy it has seen.
fn sha(bytes: &[u8]) -> [u8; 32] {
    faraday_crypto::sha256(bytes)
}

/// A vault of the same salt as `vault(salt)`, sealed again: other bytes.
fn sealed_again(salt: u8, mark: u8) -> Vec<u8> {
    let mut v = vault(salt);
    v[60] = mark;
    v
}

/// Invariant: Only the copy of a vault the session has seen is replaced, not another vault of the same length and salt.
/// Regression: The copy to replace is chosen by length and header, so another vault sharing them by chance is overwritten.
/// Owner: domain
#[test]
fn only_the_copy_the_session_has_seen_is_replaced_and_not_a_vault_of_the_same_length() {
    let mut place = Memory::default();
    // An old copy, a later seal of the same vault, and another vault of
    // the same length, which shares the vault's salt by chance.
    place.files.insert("old.kdbx".into(), sealed_again(1, 1));
    place.files.insert("other.kdbx".into(), sealed_again(1, 7));
    let new = sealed_again(1, 3);
    let seen = [sha(&sealed_again(1, 1)), sha(&sealed_again(1, 2))];
    let wrote = write_vault(&compute(), &mut place, "vault.kdbx", &new, &seen).unwrap();
    assert_eq!(wrote, "old.kdbx");
    assert_eq!(place.files["old.kdbx"], new);
    assert_eq!(place.files["other.kdbx"], sealed_again(1, 7));
    assert_eq!(place.files.len(), 2);
}

/// Invariant: A vault none of whose copies is on the stick is written as a new file beside what is there.
/// Regression: A vault with no copy on the stick goes over the file of its name.
/// Owner: domain
#[test]
fn a_vault_no_copy_of_which_is_on_the_stick_is_written_as_a_new_file() {
    let mut place = Memory::default();
    place.files.insert("vault.kdbx".into(), sealed_again(1, 7));
    let new = sealed_again(1, 3);
    let wrote = write_vault(
        &compute(),
        &mut place,
        "vault.kdbx",
        &new,
        &[sha(&sealed_again(1, 1))],
    )
    .unwrap();
    assert_eq!(wrote, "vault-2.kdbx");
    assert_eq!(place.files["vault.kdbx"], sealed_again(1, 7));
    assert_eq!(place.files["vault-2.kdbx"], new);
}

/// Invariant: A write-back that finds two copies of the vault on the stick is refused, naming both.
/// Regression: The write-back picks the first copy it lists and leaves the other stale.
/// Owner: domain
#[test]
fn two_copies_on_the_stick_are_refused_naming_both() {
    let mut place = Memory::default();
    place.files.insert("a.kdbx".into(), sealed_again(1, 1));
    place.files.insert("b.kdbx".into(), sealed_again(1, 2));
    let seen = [sha(&sealed_again(1, 1)), sha(&sealed_again(1, 2))];
    let why = write_vault(
        &compute(),
        &mut place,
        "vault.kdbx",
        &sealed_again(1, 3),
        &seen,
    )
    .unwrap_err()
    .into_words();
    assert!(
        why.contains("a.kdbx") && why.contains("b.kdbx"),
        "{}",
        why.as_str()
    );
    assert_eq!(place.files["a.kdbx"], sealed_again(1, 1));
    assert_eq!(place.files["b.kdbx"], sealed_again(1, 2));
    assert_eq!(place.files.len(), 2);
}

/// Invariant: A write-back cut short by a pulled stick leaves the old copy or the new file whole, and both when both are.
/// Regression: The original is removed before the new copy is known whole, so a pulled stick loses the vault.
/// Owner: domain
#[test]
fn a_write_back_a_pulled_stick_cut_short_leaves_the_copy_or_the_new_file_whole() {
    // Pulled after the new file was written and the original removed.
    let mut place = Memory::default();
    place.files.insert(part("vault.kdbx"), sealed_again(1, 3));
    finish_vault_writes(&mut place);
    assert_eq!(place.files["vault.kdbx"], sealed_again(1, 3));
    // Pulled before: both copies are whole, and both stay, under two names.
    let mut place = Memory::default();
    place.files.insert("vault.kdbx".into(), sealed_again(1, 1));
    place.files.insert(part("vault.kdbx"), sealed_again(1, 3));
    finish_vault_writes(&mut place);
    assert_eq!(place.files["vault.kdbx"], sealed_again(1, 1));
    assert_eq!(place.files["vault-2.kdbx"], sealed_again(1, 3));
    assert_eq!(place.files.len(), 2);
}

/// Invariant: A rename onto a name another file holds is treated as the same vault only when both are copies the session knows.
/// Regression: Two files with the same header are taken for copies of one vault, so a rename goes over another vault.
/// Owner: domain
#[test]
fn a_rename_onto_a_name_is_the_same_vault_only_for_copies_the_session_knows() {
    let mut place = Memory::default();
    place.files.insert("a.kdbx".into(), sealed_again(1, 1));
    place.files.insert("b.kdbx".into(), sealed_again(1, 2));
    place.files.insert("c.kdbx".into(), sealed_again(2, 2));
    let one = vec![sha(&sealed_again(1, 1)), sha(&sealed_again(1, 2))];
    let c = compute();
    // Both are copies of one vault the session knows.
    assert_eq!(
        rename(
            &c,
            &mut place,
            "a.kdbx",
            "B.kdbx",
            std::slice::from_ref(&one)
        ),
        Err(Unrenamed::SameVault)
    );
    // The same header, but the session knows no copies: the name is taken.
    assert_eq!(
        rename(&c, &mut place, "a.kdbx", "B.kdbx", &[]),
        Err(Unrenamed::Taken)
    );
    // One is a copy and the other is not: taken.
    assert_eq!(
        rename(&c, &mut place, "a.kdbx", "c.kdbx", &[one]),
        Err(Unrenamed::Taken)
    );
    assert_eq!(place.files.len(), 3);
}

/// Invariant: Bytes that begin with the KDBX 4 signature but are no vault are written as an ordinary file.
/// Regression: Any bytes with the signature are written by the vault rules, which refuse a file that is not whole.
/// Owner: domain
#[test]
fn bytes_that_begin_with_the_signature_but_are_no_vault_are_written_as_a_file() {
    let mut place = Memory::default();
    let mut bytes = SIGNATURE.to_vec();
    bytes.extend_from_slice(&[0, 0, 4, 0]);
    bytes.extend_from_slice(b"just text");
    write_any(&compute(), &mut place, "x.kdbx", &bytes, false).unwrap();
    assert_eq!(place.files["x.kdbx"], bytes);
}

/// A file of exactly `len` bytes that begins as a KDBX 4 file does.
fn of_len(len: usize) -> Vec<u8> {
    let mut v = SIGNATURE.to_vec();
    v.extend_from_slice(&[0, 0, 4, 0]);
    v.resize(len, 7);
    v
}

/// Invariant: The shortest and longest vault lengths are told as vaults, and one byte shorter or longer is not.
/// Regression: The vault length bounds are off by one, so the smallest vault is missed or a longer file is taken for one.
/// Owner: domain
#[test]
fn the_shortest_and_longest_vault_are_told_and_one_byte_either_side_is_not() {
    // The header with its hash and HMAC and the stream's empty block; the
    // longest is the largest plaintext (128 MiB) stored as a program may
    // have left it, too long to build here: its length is asked of the
    // rule.
    let least = 349;
    let mut place = Memory::default();
    place.files.insert("Passwords.kdbx".into(), of_len(least));
    place.files.insert("short.kdbx".into(), of_len(least - 1));
    let files = place.files().unwrap();
    assert_eq!(
        vault_names(&compute(), &mut place, &files),
        ["Passwords.kdbx"]
    );
    let most = faraday_files::MAX_VAULT_READ;
    assert!(faraday_codec::vault_file::is_vault_len(most));
    assert!(!faraday_codec::vault_file::is_vault_len(most + 1));
}

/// A write of `new` as `vault.kdbx`, no copy of it proved, `on_taken` said.
fn taken_write(place: &mut Memory, new: &[u8], on_taken: OnTaken) -> Result<Text, WriteRefused> {
    write_vault_over(
        &compute(),
        place,
        "vault.kdbx",
        new,
        &[sha(&sealed_again(1, 1))],
        true,
        false,
        on_taken,
    )
}

fn stick_with_stale() -> Memory {
    let mut place = Memory::default();
    place.files.insert("Vault.kdbx".into(), sealed_again(1, 7));
    place
}

/// Invariant: A write that asks about a file already under the name changes nothing and gives the file's SHA-256.
/// Regression: An asking write replaces the file of the name before the person has answered.
/// Owner: domain
#[test]
fn asking_about_a_same_name_file_changes_nothing_and_gives_its_sha() {
    let mut place = stick_with_stale();
    let refused = taken_write(&mut place, &sealed_again(1, 3), OnTaken::Ask).unwrap_err();
    assert_eq!(
        refused,
        WriteRefused::NameTaken {
            on_stick: Text::of("Vault.kdbx"),
            sha: Some(sha(&sealed_again(1, 7)))
        },
        "the name matches ignoring case"
    );
    assert_eq!(place.files.len(), 1);
    assert_eq!(place.files["Vault.kdbx"], sealed_again(1, 7));
}

/// Invariant: A write that asks, with no file of the name on the stick, writes the file.
/// Regression: An asking write refuses whenever the stick holds any vault, even under another name.
/// Owner: domain
#[test]
fn asking_with_no_file_of_the_name_writes_it() {
    let mut place = Memory::default();
    place.files.insert("other.kdbx".into(), sealed_again(1, 7));
    let new = sealed_again(1, 3);
    assert_eq!(
        taken_write(&mut place, &new, OnTaken::Ask).unwrap(),
        "vault.kdbx"
    );
    assert_eq!(place.files["vault.kdbx"], new);
}

/// Invariant: A write that asks replaces a copy the session proved its own without a question.
/// Regression: Every file of the name asks, so a person is asked about their own copy at each seal.
/// Owner: domain
#[test]
fn a_proved_copy_is_replaced_under_asking_with_no_question() {
    let mut place = Memory::default();
    place.files.insert("vault.kdbx".into(), sealed_again(1, 1));
    let new = sealed_again(1, 3);
    assert_eq!(
        taken_write(&mut place, &new, OnTaken::Ask).unwrap(),
        "vault.kdbx"
    );
    assert_eq!(place.files["vault.kdbx"], new);
    assert_eq!(place.files.len(), 1);
}

/// Invariant: Going over a file whose SHA-256 was shown replaces it.
/// Regression: The SHA-256 the person was shown is compared with the new bytes rather than the file's.
/// Owner: domain
#[test]
fn going_over_a_file_with_the_sha_shown_replaces_it() {
    let mut place = stick_with_stale();
    let new = sealed_again(1, 3);
    let wrote = taken_write(&mut place, &new, OnTaken::Over(sha(&sealed_again(1, 7)))).unwrap();
    assert_eq!(wrote, "Vault.kdbx");
    assert_eq!(place.files.len(), 1);
    assert_eq!(place.files["Vault.kdbx"], new);
}

/// Invariant: Going over a file that changed since it was shown is refused.
/// Regression: The answer to the question is acted on without reading the file again, so a file changed meanwhile is overwritten.
/// Owner: domain
#[test]
fn going_over_a_file_that_changed_since_it_was_shown_is_refused() {
    let mut place = stick_with_stale();
    let refused = taken_write(
        &mut place,
        &sealed_again(1, 3),
        OnTaken::Over(sha(b"other")),
    );
    assert!(
        matches!(refused, Err(WriteRefused::Failed(_))),
        "{refused:?}"
    );
    assert_eq!(place.files.len(), 1);
    assert_eq!(place.files["Vault.kdbx"], sealed_again(1, 7));
}

/// Invariant: Going beside leaves the old file and writes under a free name.
/// Regression: Writing beside takes a numbered name that another file already holds.
/// Owner: domain
#[test]
fn going_beside_leaves_the_old_file_and_takes_a_free_name() {
    let mut place = stick_with_stale();
    let new = sealed_again(1, 3);
    let wrote = taken_write(&mut place, &new, OnTaken::Beside).unwrap();
    assert_eq!(wrote, "vault-2.kdbx");
    assert_eq!(place.files["Vault.kdbx"], sealed_again(1, 7));
    assert_eq!(place.files["vault-2.kdbx"], new);
}

/// Invariant: A write over a file whose new copy fails to read back leaves the old file.
/// Regression: The old file is deleted before the new copy is read back from the stick, so a stick that drops writes loses the vault (main 535390cc8).
/// Owner: domain
#[test]
fn a_failed_read_back_going_over_leaves_the_old_file() {
    let mut place = stick_with_stale();
    place.cuts_parts = true;
    let over = OnTaken::Over(sha(&sealed_again(1, 7)));
    assert!(taken_write(&mut place, &sealed_again(1, 3), over).is_err());
    assert_eq!(place.files["Vault.kdbx"], sealed_again(1, 7));
    assert_eq!(place.files.len(), 1, "no part file is left");
}

/// Invariant: A write-back under a new name the stick cannot hold is refused before anything is written.
/// Regression: The new name is checked after the part file is written, so a bad name leaves a part file and a removed original.
/// Owner: domain
#[test]
fn a_write_back_under_a_bad_new_name_is_refused_and_the_stick_is_unchanged() {
    let c = compute();
    let mut place = Memory::default();
    place.files.insert("mine.kdbx".into(), vault(1));
    let sha = faraday_crypto::sha256_whole(&c, &vault(1));
    let before = place.files.clone();
    let r = write_vault_over(
        &c,
        &mut place,
        "bad:name.kdbx",
        &vault(2),
        &[sha],
        true,
        true,
        OnTaken::Beside,
    );
    assert!(r.is_err());
    assert_eq!(place.files, before);
}
