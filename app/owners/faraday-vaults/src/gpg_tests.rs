//! A GPG key's record edited in an open vault, and the composite's routes to the GPG owner.

use faraday_app_test::{TestView, seen};
use faraday_crypto::Zeroizing;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Change, GpgChange, GpgEdit, GpgRefusal};
use faraday_kernel::{AnyChange, ChangeId, Done, Feature, Top};
use faraday_keys::gpg::{Made, create};
use faraday_keys::vault::{VaultId, gpg_facts, gpg_field, gpg_revocation_kept_at};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::kind;

use crate::tests::{kept_open_for_tests, opened_of, start};
use crate::{Msg, State, Vaults};

const THEN: u32 = 1_700_000_000;

fn made(seed: u8) -> Made {
    create(
        &Zeroizing::new([seed; 32]),
        &Zeroizing::new([seed + 1; 32]),
        THEN,
        Text::of("Ann <ann@example.org>"),
        0,
    )
}

/// The key's record as an older Faraday kept it: no revocation certificate.
fn without_revocation(key: &Made) -> Record {
    let facts = &key.facts;
    Record::new(kind::GPG)
        .with(gpg_field::PRIMARY, &[0x51; 32])
        .with(gpg_field::CREATED, &facts.created.to_le_bytes())
        .with(gpg_field::SUBKEY, &[0x52; 32])
        .with(
            gpg_field::SUBKEY_CREATED,
            &facts.subkey_created.to_le_bytes(),
        )
        .with(gpg_field::USER_ID, facts.user_ids[0].as_str().as_bytes())
        .with(gpg_field::EXPIRY, &facts.expiry.to_le_bytes())
        .with(gpg_field::CERTIFICATE, &key.certificate)
}

fn edit(
    state: &mut State,
    view: &TestView,
    vault: VaultId,
    record: usize,
    edit: GpgChange,
) -> (Result<(), GpgRefusal>, bool) {
    // The key in that place, as its page was opened on it.
    let key = state.open.store.records(vault).get(record);
    let fingerprint = key.and_then(gpg_facts).map_or([0; 20], |f| f.fingerprint);
    edit_of(state, view, vault, record, fingerprint, edit)
}

/// [`edit`] of the key `fingerprint`, as the page that showed that key sends it.
fn edit_of(
    state: &mut State,
    view: &TestView,
    vault: VaultId,
    record: usize,
    fingerprint: [u8; 20],
    edit: GpgChange,
) -> (Result<(), GpgRefusal>, bool) {
    let fx = seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 3,
            },
            AnyChange::Vaults(Change::GpgEdit(GpgEdit {
                vault,
                record,
                fingerprint,
                edit,
            })),
        ),
        &view.ctx(),
    ));
    let Some((_, Done::Vaults(vaults::Done::GpgEdit(answer)))) = fx.dones.into_iter().next() else {
        panic!("every edit is answered once")
    };
    let counted = fx.outs.iter().any(
        |o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Edited(v))) if *v == vault),
    );
    (answer, counted)
}

fn changes(state: &State, id: VaultId) -> u32 {
    state
        .open
        .each()
        .iter()
        .find(|o| o.id == id)
        .map_or(0, |o| u32::try_from(o.changes).unwrap_or(u32::MAX))
}

/// Invariant: a key's record in a vault being sealed is not edited, the refusal names the sealing, and nothing is written or counted; a vault that is read-only is refused first and is not tested here, for `opened_of` makes no ambiguous file.
/// Regression: a vault being sealed was edited, so the seal wrote a file that did not hold the edit.
/// Owner: app
#[test]
fn a_key_in_a_vault_being_sealed_is_not_edited() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let at = state
        .open
        .store
        .insert(id, &made(0x31).key)
        .expect("the key goes in");
    let job = state.open.store.seal_job(
        id,
        &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
        &[0; 16 * 64],
        None,
    );
    assert!(job.is_some());
    assert_eq!(
        edit(&mut state, &view, id, at, GpgChange::MarkRevoked(THEN)),
        (Err(GpgRefusal::Sealing), false)
    );
    let key = state.open.store.records(id).get(at).expect("the key");
    assert!(!key.has(gpg_field::REVOKED));
    assert_eq!(changes(&state, id), 0);
}

/// Invariant: a key's record in an open vault is edited only where the vault is open and holds a GPG key at that place; a renewal writes a new term and a new certificate, marking revoked is written once, a revoked key is not renewed, and the revocation certificate a record lacks is made once; each write is counted as a change of the vault and an edit that writes nothing is not.
/// Regression: a vault owner offering only Put left Renew, marking a key revoked and keeping its revocation unwritable, or counted an edit that wrote nothing and told the Lock sheet there was something to seal.
/// Owner: app
#[test]
fn a_keys_record_is_edited_only_where_the_vault_holds_it() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let key = made(0x31);
    let at = state
        .open
        .store
        .insert(id, &key.key)
        .expect("the key goes in");
    let note = state
        .open
        .store
        .insert(id, Record::new(kind::NOTE).with(1, b"n"))
        .expect("a note goes in");
    // Not there: no such place, a record that is no key.
    assert_eq!(
        edit(&mut state, &view, id, 99, GpgChange::MarkRevoked(THEN)),
        (Err(GpgRefusal::NoRecord), false)
    );
    assert_eq!(
        edit(&mut state, &view, id, note, GpgChange::MarkRevoked(THEN)),
        (Err(GpgRefusal::NoRecord), false)
    );
    assert_eq!(changes(&state, id), 0);
    // A renewal: a term of one year and a new certificate.
    let before = state
        .open
        .store
        .records(id)
        .get(at)
        .and_then(|r| r.public(gpg_field::CERTIFICATE).map(<[u8]>::to_vec));
    let year = 365 * 86_400;
    let (answer, counted) = edit(
        &mut state,
        &view,
        id,
        at,
        GpgChange::Renew {
            at: THEN + 86_400,
            expiry: year,
        },
    );
    assert_eq!((answer, counted), (Ok(()), true));
    let facts = gpg_facts(state.open.store.records(id).get(at).expect("the key")).expect("facts");
    assert_eq!(facts.expiry, year);
    let cert = state
        .open
        .store
        .records(id)
        .get(at)
        .and_then(|r| r.public(gpg_field::CERTIFICATE).map(<[u8]>::to_vec))
        .expect("a certificate");
    assert_ne!(Some(cert), before, "a new certificate is written");
    assert_eq!(changes(&state, id), 1);
    // Marked revoked once; again it is answered and nothing is written.
    let (answer, counted) = edit(&mut state, &view, id, at, GpgChange::MarkRevoked(THEN + 5));
    assert_eq!((answer, counted), (Ok(()), true));
    let (answer, counted) = edit(&mut state, &view, id, at, GpgChange::MarkRevoked(THEN + 9));
    assert_eq!((answer, counted), (Ok(()), false));
    let revoked = state
        .open
        .store
        .records(id)
        .get(at)
        .and_then(|r| r.public(gpg_field::REVOKED).map(<[u8]>::to_vec));
    assert_eq!(revoked, Some((THEN + 5).to_le_bytes().to_vec()));
    assert_eq!(changes(&state, id), 2);
    // A revoked key renews nothing.
    let (answer, counted) = edit(
        &mut state,
        &view,
        id,
        at,
        GpgChange::Renew {
            at: THEN + 90_000,
            expiry: 0,
        },
    );
    assert_eq!((answer, counted), (Err(GpgRefusal::Revoked), false));
    // The revocation certificate: one a record keeps is left as it is.
    assert_eq!(
        edit(
            &mut state,
            &view,
            id,
            at,
            GpgChange::KeepRevocation(THEN + 100)
        ),
        (Ok(()), false)
    );
    let old = state
        .open
        .store
        .insert(id, without_revocation(&made(0x51)))
        .expect("an older key goes in");
    assert_eq!(
        gpg_revocation_kept_at(state.open.store.records(id).get(old).expect("old")),
        None
    );
    assert_eq!(
        edit(
            &mut state,
            &view,
            id,
            old,
            GpgChange::KeepRevocation(THEN + 100)
        ),
        (Ok(()), true)
    );
    assert_eq!(
        gpg_revocation_kept_at(state.open.store.records(id).get(old).expect("old")),
        Some(THEN + 100)
    );
}

/// Invariant: an edit of a key whose place in the vault another GPG key has taken since its page was opened is refused, and the key in that place keeps its term, its certificate and no mark.
/// Regression: the edit went to whatever key stood in the place, so a key the person never chose was marked revoked or renewed.
/// Owner: app
#[test]
fn an_edit_never_reaches_another_key_that_took_the_place() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let (shown, other) = (made(0x31), made(0x51));
    let store = &mut state.open.store;
    let at = store.insert(id, &shown.key).expect("the key goes in");
    store.insert(id, &other.key).expect("another goes in");
    assert!(store.remove(id, at));
    for change in [
        GpgChange::MarkRevoked(THEN),
        GpgChange::Renew {
            at: THEN + 86_400,
            expiry: 86_400,
        },
    ] {
        assert_eq!(
            edit_of(&mut state, &view, id, at, shown.facts.fingerprint, change),
            (Err(GpgRefusal::NoRecord), false)
        );
    }
    let key = state.open.store.records(id).get(at).expect("the other key");
    assert!(!key.has(gpg_field::REVOKED));
    assert_eq!(
        key.public(gpg_field::CERTIFICATE),
        Some(&other.certificate[..])
    );
}

/// Gives `msg` and every message it leads to, as the runtime does; the device check's asks that
/// went up.
fn drive(state: &mut State, msg: Msg, cx: &faraday_kernel::Ctx<'_>) -> Vec<faraday_kernel::Gate> {
    let mut asks = Vec::new();
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        for out in fx.outs {
            if let Top::Reveal(g) = out {
                asks.push(g);
            }
        }
        queue.extend(fx.thens);
    }
    asks
}

fn open_with_key(view: &TestView) -> (State, VaultId, usize) {
    let mut state = start(view);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1))),
        &view.ctx(),
    ));
    let id = state.open.each().first().map(|o| o.id).expect("a vault");
    let at = state
        .open
        .store
        .insert(id, &made(0x31).key)
        .expect("the key goes in");
    (state, id, at)
}

/// Invariant: the paperkey's eye on the GPG page asks the device check through the composite and its answer reaches the page alone; an answer for a gate never asked, or the same one again, shows nothing.
/// Regression: the composite dropped every message for the GPG owner, so no page could ask the device check or show a paperkey.
/// Owner: app
#[test]
fn the_eye_is_asked_through_the_composite_and_answered_once() {
    let view = TestView::device().with_selftest_passed();
    let (mut state, id, at) = open_with_key(&view);
    let cx = view.ctx();
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Gpg(faraday_gpg::Msg::Show(id, at)),
        &cx,
    ));
    let asks = drive(&mut state, Msg::Gpg(faraday_gpg::Press::Eye.into()), &cx);
    let [gate] = asks[..] else {
        panic!("the device check is asked once")
    };
    assert!(!state.gpg.shows_paperkey());
    let stranger = faraday_kernel::Gate::app(7);
    let _ = seen(Vaults::update(&mut state, Msg::Cleared(stranger), &cx));
    assert!(
        !state.gpg.shows_paperkey(),
        "a gate never asked shows nothing"
    );
    let _ = seen(Vaults::update(&mut state, Msg::Cleared(gate), &cx));
    assert!(state.gpg.shows_paperkey());
    // Taken off and answered again by the same gate: it was answered once.
    let _ = drive(&mut state, Msg::Gpg(faraday_gpg::Press::Eye.into()), &cx);
    assert!(!state.gpg.shows_paperkey());
    let _ = seen(Vaults::update(&mut state, Msg::Cleared(gate), &cx));
    assert!(!state.gpg.shows_paperkey(), "a late answer is dropped");
}

/// Every certificate offered up to the app's Secret out sheet while `msg` and what it queued
/// were run, by file name.
fn offered_up(state: &mut State, msg: Msg, cx: &faraday_kernel::Ctx<'_>) -> Vec<String> {
    let mut names = Vec::new();
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        for out in fx.outs {
            if let Top::SecretOffered(secret) = out {
                names.push(secret.name.as_str().to_string());
            }
        }
        queue.extend(fx.thens);
    }
    names
}

/// Invariant: the kept revocation and a new one made on the GPG page reach the app's Secret out sheet as one offer each, and while the revocation's form is open the keyboard types its description and Enter makes it.
/// Regression: the composite dropped the GPG owner's offer, so the page had no way to export a revocation, or sent a typed key to the vault list under the form.
/// Owner: app
#[test]
fn a_revocation_is_offered_up_to_the_secret_sheet() {
    let view = TestView::device().with_selftest_passed();
    let (mut state, id, at) = open_with_key(&view);
    let mut cx = view.ctx();
    cx.view.clock.unix_secs = 1_700_000_000;
    cx.view.clock.offset_secs = 0;
    // A revocation is made only at a clock checked this power-on.
    cx.view.clock.set = true;
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Gpg(faraday_gpg::Msg::Show(id, at)),
        &cx,
    ));
    let kept = offered_up(
        &mut state,
        Msg::Gpg(faraday_gpg::Press::ExportRevocation.into()),
        &cx,
    );
    assert_eq!(kept.len(), 1);
    assert!(kept[0].ends_with(".rev"));
    let _ = drive(
        &mut state,
        Msg::Gpg(faraday_gpg::Press::MakeRevocation.into()),
        &cx,
    );
    assert!(state.gpg.is_revoking());
    let key = |k| {
        Msg::Gpg(
            faraday_gpg::Press::Key(faraday_port::event::Typed {
                key: k,
                by: faraday_port::event::KeyBy::Hardware,
            })
            .into(),
        )
    };
    let _ = drive(&mut state, key(faraday_port::event::Key::Char('x')), &cx);
    assert!(state.gpg.is_revoking(), "a typed key stays on the form");
    let made = offered_up(&mut state, key(faraday_port::event::Key::Enter), &cx);
    assert_eq!(made, kept);
    assert!(!state.gpg.is_revoking());
}

/// Invariant: opening a GPG key's item shows the key's page in place of the item's, Back on it shows the item's page again, and leaving the contents (another kind, Back) puts the key's page away.
/// Regression: the composite never sent the GPG owner the key opened, so the key's page, its paperkey and its signing were unreachable.
/// Owner: app
#[test]
fn a_gpg_keys_item_opens_the_keys_page_and_back_shows_the_item_again() {
    use faraday_vault_contents::{Msg as C, Press as P};
    let view = TestView::device().with_selftest_passed();
    let (mut state, id, at) = open_with_key(&view);
    let cx = view.ctx();
    let on_gpg_page = |state: &State| {
        view.showing(|v, s| {
            matches!(
                <Vaults as faraday_present::Present>::present(state, v, s),
                crate::Model::Gpg(_)
            )
        })
    };
    let _ = drive(&mut state, Msg::Contents(C::Show(id)), &cx);
    assert!(
        !on_gpg_page(&state),
        "the list of keys is not the key's page"
    );
    let _ = drive(&mut state, Msg::Contents(C::Press(P::Kind(4))), &cx);
    let _ = drive(&mut state, Msg::Contents(C::Press(P::Item(at))), &cx);
    assert_eq!(state.gpg.shown(), Some((id, at)));
    assert!(on_gpg_page(&state));
    // Back on the key's page: the item's page again, and the key is no longer shown.
    let _ = drive(&mut state, Msg::Gpg(faraday_gpg::Press::Back.into()), &cx);
    assert_eq!(state.gpg.shown(), None);
    assert!(!on_gpg_page(&state));
    // Opened again, then the kind left by its list: the key's page goes.
    let _ = drive(&mut state, Msg::Contents(C::Press(P::Item(at))), &cx);
    assert!(on_gpg_page(&state));
    let _ = drive(&mut state, Msg::Contents(C::Press(P::Kind(0))), &cx);
    assert_eq!(state.gpg.shown(), None);
    // A press on the key's row under another kind opens no page of the contents, so no key's page.
    let _ = drive(&mut state, Msg::Contents(C::Press(P::Item(at))), &cx);
    assert_eq!(state.gpg.shown(), None);
    // Opened again, then the contents left by Back: the key's page goes too.
    let _ = drive(&mut state, Msg::Contents(C::Show(id)), &cx);
    let _ = drive(&mut state, Msg::Contents(C::Press(P::Kind(4))), &cx);
    let _ = drive(&mut state, Msg::Contents(C::Press(P::Item(at))), &cx);
    assert!(on_gpg_page(&state));
    let _ = drive(&mut state, Msg::Contents(C::Press(P::Back)), &cx);
    assert_eq!(state.gpg.shown(), None);
}

/// Invariant: Unlock asked for a key ends on that key's page, with no Load sheet over it, and an open vault shows it at once; an Unlock left forgets the key, so the vault opened next from the same file shows its contents.
/// Regression: Unlock on a backup's Done card ended in the vault's contents, the key to be found there by hand.
/// Owner: app
#[test]
fn an_unlock_asked_for_a_key_ends_on_its_page() {
    use faraday_kernel::FileId;
    use faraday_kernel::feature::{KeyMark, VaultAsk};
    use faraday_vault_unlock::{Msg as U, Press as P};
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let opened = || {
        let mut opened = opened_of("a.kdbx", 7, 1);
        opened.stretched = crate::tests::stretched(
            faraday_testkit::gpg_vault().expect("the vault"),
            faraday_testkit::VAULT_PASSPHRASE,
        );
        Msg::Opened(Box::new(opened))
    };
    let key = create(
        &Zeroizing::new([0x31; 32]),
        &Zeroizing::new([0x42; 32]),
        THEN,
        Text::of("Test <test@example.org>"),
        0,
    );
    let send = |state: &mut State, msg| {
        let _ = seen(Vaults::update(state, msg, &cx));
    };
    let ask = || {
        let mark = KeyMark::Gpg(key.facts.fingerprint);
        Msg::FileAsked(
            FileId::minted(1),
            Text::of("a.kdbx"),
            VaultAsk::KeyPage(mark),
        )
    };
    let on_the_key = |state: &State| {
        let shown = state.gpg.shown().filter(|_| state.gpg.is_up());
        shown.is_some_and(|(id, at)| {
            let facts = state.open.store.records(id).get(at).and_then(gpg_facts);
            facts.is_some_and(|f| f.fingerprint == key.facts.fingerprint)
        })
    };

    let mut state = start(&view);
    send(&mut state, ask());
    assert!(state.unlock.picked().is_some() && !on_the_key(&state));
    send(&mut state, opened());
    assert!(on_the_key(&state) && !state.contents.sheet_is_up());
    send(&mut state, Msg::Gpg(faraday_gpg::Press::Back.into()));
    assert!(!on_the_key(&state));
    send(&mut state, ask());
    assert!(on_the_key(&state), "an open vault shows it at once");

    let mut state = start(&view);
    send(&mut state, ask());
    send(&mut state, Msg::Unlock(U::Press(P::Back)));
    let again = VaultAsk::Unlock;
    send(
        &mut state,
        Msg::FileAsked(FileId::minted(1), Text::of("a.kdbx"), again),
    );
    send(&mut state, opened());
    assert!(state.contents.is_up() && !on_the_key(&state));
}
