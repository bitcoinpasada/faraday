//! What the backup of a GPG key or of Secure Boot keys leaves on its sticks, read off the sticks
//! (`docs/BACKUP-FLOW.md` §4.6): the process after Lock and write, an empty stick put in for each
//! one the Write card asks for, and each file then read with the test kit's reader, never as
//! Faraday says it.
//!
//! These walks start the app twice and make a key, so each takes over a second.

#![cfg(test)]

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::storage::StickId;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_make::forward_press;
use super::backup_flow_way_in::{backup_flow_page, kept_by};
use super::secure_boot_keys::reads;
use super::{Kit, Run};

/// A stick as its write left it: each file's name and bytes, in the order written.
pub(super) type Stick = Vec<(String, Vec<u8>)>;

/// The process after the lock `run` made, its flow on Write: the empty sticks `names` put in and
/// pulled one after another, each written. Returns what each holds, the flow at Done.
pub(super) fn every_stick_written(run: &Run, names: &[&str]) -> Vec<Stick> {
    at_done(run, names, |run| {
        names.iter().map(|name| on(run, name)).collect()
    })
}

/// The same process at its Done card, handed to `then` while its sticks are about.
pub(super) fn at_done<T>(run: &Run, names: &[&str], then: impl FnOnce(&mut Run) -> T) -> T {
    let kit = Kit::with_empty_sticks(names);
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(kept_by(run));
    let mut next = Run::start_with(fixtures, 480, 640);
    for name in names {
        plug(&mut next, name, false);
    }
    next.watch_text();
    assert_eq!(next.page(), backup_flow_page(), "{:?}", next.texts());
    for (n, name) in names.iter().enumerate() {
        assert!(
            reads(&mut next, EN.medium_write_the_sticks),
            "stick {n} is still to write: {:?}",
            next.texts()
        );
        plug(&mut next, name, true);
        // An empty stick not read before is the plan's by a tap; a vault's second copy by a hold.
        next.touch(&forward_press());
        written(&mut next);
        if on(&next, name).is_empty() {
            next.hold(&forward_press());
            written(&mut next);
        }
        plug(&mut next, name, false);
    }
    // The last stick out, Continue goes on to Done.
    if !reads(&mut next, EN.backup_flow_done_button) {
        next.touch(&forward_press());
        next.rest();
    }
    assert!(
        reads(&mut next, EN.backup_flow_done_button),
        "every stick is written: {:?}",
        next.texts()
    );
    then(&mut next)
}

/// The stick `name` put in, or pulled.
fn plug(run: &mut Run, name: &str, put_in: bool) {
    let id = StickId(Text::of(name));
    run.fixtures.input(&[Scripted::Stick(id, put_in)]);
    run.settle();
    run.rest();
}

/// The files of a stick are written and read back one after another.
fn written(run: &mut Run) {
    for _ in 0..20 {
        run.settle();
        run.rest();
    }
}

/// Every file written to the stick `name`, with the bytes it holds now.
fn on(run: &Run, name: &str) -> Stick {
    run.fixtures
        .written()
        .iter()
        .filter(|(id, _, _)| id.0.as_str() == name)
        .map(|(id, file, _)| {
            let bytes = run.fixtures.on_stick(id, file.as_str());
            let bytes = bytes.expect("a file written is on the stick");
            (file.as_str().to_owned(), bytes.to_vec())
        })
        .collect()
}

/// What the one vault file of `stick` keeps of a backup, opened by the test vaults' passphrase.
pub(super) fn vault_on(stick: &Stick) -> Vec<String> {
    vault_under(stick, faraday_testkit::VAULT_PASSPHRASE)
}

/// [`vault_on`], opened by `passphrase`.
pub(super) fn vault_under(stick: &Stick, passphrase: &str) -> Vec<String> {
    let mut vaults = stick.iter().filter(|(n, _)| n.ends_with(".kdbx"));
    let (name, file) = vaults.next().expect("a vault on the stick");
    assert!(vaults.next().is_none(), "one vault on the stick");
    faraday_testkit::backup_lines_under(file, passphrase)
        .unwrap_or_else(|e| panic!("{name} opens: {e:?}"))
}

/// The files of `stick` whose name ends with `end`.
pub(super) fn files_ending<'s>(stick: &'s Stick, end: &str) -> Vec<&'s (String, Vec<u8>)> {
    stick.iter().filter(|(n, _)| n.ends_with(end)).collect()
}

/// The one line of `vault` that `is` a key made in the test, not one the vault held before.
pub(super) fn the_key<'v>(vault: &'v [String], is: &str) -> &'v str {
    let mut keys = vault.iter().filter(|l| l.starts_with(is));
    let key = keys.next().unwrap_or_else(|| panic!("no {is}: {vault:?}"));
    assert!(keys.next().is_none(), "one {is}: {vault:?}");
    assert!(!key.contains("no key"), "its private keys are there: {key}");
    key
}

/// Whether `bytes` hold the bytes of `hex` in a row.
pub(super) fn holds(bytes: &[u8], hex: &str) -> bool {
    let want = super::backup_copy_scan::hex(hex);
    !want.is_empty() && bytes.windows(want.len()).any(|w| w == want)
}

/// What each vault file the lock of `run` kept holds of a backup, in the order of the Outbox: the
/// bytes a stick is written with.
pub(super) fn vaults_kept(run: &Run) -> Vec<Vec<String>> {
    let kept = run.fixtures.kept().expect("the lock kept the session");
    let vaults = kept.outbox.iter();
    vaults
        .filter(|(name, _)| name.as_str().ends_with(".kdbx"))
        .map(|(name, file)| {
            faraday_testkit::backup_lines(file.expose())
                .unwrap_or_else(|e| panic!("{name:?} opens: {e:?}"))
        })
        .collect()
}

/// The one file of the sticks written in `next` whose name ends with `end`: the stick it is on and
/// its bytes, which are those the lock of `run` kept under that name.
pub(super) fn the_kept_file(run: &Run, next: &Run, end: &str) -> (StickId, Vec<u8>) {
    let written = next.fixtures.written().iter();
    let mut named = written.filter(|(_, name, _)| name.as_str().ends_with(end));
    let (stick, name, _) = named
        .next()
        .unwrap_or_else(|| panic!("{end} is on no stick: {:?}", next.texts()));
    assert!(named.next().is_none(), "{end} is written once");
    let bytes = next.fixtures.on_stick(stick, name.as_str());
    let bytes = bytes.expect("a file written is on the stick").to_vec();
    let kept = run.fixtures.kept().expect("the lock kept the session");
    let kept = kept.outbox.iter().find(|(n, _)| n == name);
    let (_, kept) = kept.expect("the file was kept for the stick");
    assert!(
        !bytes.is_empty() && bytes == *kept.expose(),
        "{name:?} is whole"
    );
    (stick.clone(), bytes)
}
