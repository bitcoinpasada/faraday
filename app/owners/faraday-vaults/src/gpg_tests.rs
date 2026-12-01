//! A GPG key's record edited in an open vault, and the composite's routes to the GPG owner.

use faraday_app_test::{TestView, seen};
use faraday_crypto::Zeroizing;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Change, GpgChange, GpgEdit, GpgRefusal};
use faraday_kernel::{AnyChange, ChangeId, Done, Feature, Top};
use faraday_keys::gpg::{Made, Restored, create};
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

/// Invariant: an edit of a key in a vault that is not open is refused as no vault, and nothing is counted.
/// Regression: an edit with no vault open went unanswered and the key's page waited for it.
/// Owner: app
#[test]
fn an_edit_with_no_vault_open_is_refused() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    // The identifier of a vault some other store opened second: this one holds only the first.
    let mut elsewhere = faraday_keys::vault::OpenVaults::default();
    let mut other = id;
    for n in 0..2 {
        let opened = opened_of("b.kdbx", 8, 2 + n);
        other = elsewhere
            .adopt(opened.stretched)
            .map(|(i, _)| i)
            .expect("opens");
    }
    assert_ne!(other, id);
    assert_eq!(
        edit(&mut state, &view, other, 0, GpgChange::MarkRevoked(THEN)),
        (Err(GpgRefusal::NoVault), false)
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

/// Invariant: a key restored from its paperkey is kept in the vault shown and counted as its change, and the same key restored again is not kept twice.
/// Regression: the restored key was sent up and dropped, so Restore the key finished with the key nowhere.
/// Owner: app
#[test]
fn a_restored_key_is_kept_once_in_the_vault_shown() {
    let view = TestView::device().with_selftest_passed();
    let mut state = start(&view);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1))),
        &view.ctx(),
    ));
    let id = state.open.each().first().map(|o| o.id).expect("a vault");
    let restored = |m| {
        Msg::Restored(Box::new(Restored {
            made: m,
            revoked: None,
            set_aside: 0,
        }))
    };
    let fx = seen(Vaults::update(
        &mut state,
        restored(made(0x31)),
        &view.ctx(),
    ));
    assert!(fx.outs.iter().any(
        |o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Edited(v))) if *v == id)
    ));
    assert_eq!(state.open.store.records(id).of(kind::GPG).count(), 1);
    let fx = seen(Vaults::update(
        &mut state,
        restored(made(0x31)),
        &view.ctx(),
    ));
    assert!(!fx.outs.iter().any(
        |o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Edited(v))) if *v == id)
    ));
    assert_eq!(state.open.store.records(id).of(kind::GPG).count(), 1);
}
