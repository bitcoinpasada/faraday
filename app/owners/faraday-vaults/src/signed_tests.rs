//! The vault owner's signed amounts (03 §7.7).

use faraday_app_test::{TestView, seen};
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Before, Change, Close, NoteAmounts, SignedAmounts};
use faraday_kernel::{AnyChange, AtLock, ChangeId, Feature, Top};
use faraday_keys::vault::VaultId;
use faraday_vault::records::kind;
use faraday_vault_seal::amounts;

use crate::tests::{opened_of, reopened, start};
use crate::{Msg, State, Vaults};

type Seen = faraday_app_test::Seen<Msg, Top>;

fn settings(on: bool) -> faraday_kernel::settings::Settings {
    faraday_kernel::settings::Settings {
        seal_amounts: on,
        ..Default::default()
    }
}

fn given(state: &mut State, cx: &faraday_kernel::Ctx<'_>, change: Change) -> Seen {
    seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(change),
        ),
        cx,
    ))
}

/// A transaction noted as signed with these amounts; the answer is `()` whatever came of it.
fn note(state: &mut State, cx: &faraday_kernel::Ctx<'_>, tx: u8, amounts: &[u64]) {
    let fx = given(
        state,
        cx,
        Change::NoteAmounts(NoteAmounts {
            tx: [tx; 32],
            amounts: amounts.to_vec(),
        }),
    );
    assert_eq!(fx.dones.len(), 1);
}

fn open(
    state: &mut State,
    cx: &faraday_kernel::Ctx<'_>,
    name: &str,
    vault: u8,
    file: u32,
) -> VaultId {
    let _ = seen(Vaults::update(
        state,
        Msg::Opened(Box::new(opened_of(name, vault, file))),
        cx,
    ));
    state
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!())
}

fn written(state: &State, id: VaultId) -> Vec<SignedAmounts> {
    amounts::read(&state.open.store, id)
}

fn sealing_close(state: &mut State, cx: &faraday_kernel::Ctx<'_>) {
    let _ = given(
        state,
        cx,
        Change::Close(Close {
            seal: true,
            idle: false,
        }),
    );
}

fn choices(state: &mut State, cx: &faraday_kernel::Ctx<'_>) {
    let _ = seen(Vaults::notice(
        state,
        &faraday_kernel::Notice::Shared(&Changed::Settings(
            faraday_kernel::settings::Changed::Choices,
        )),
        cx,
    ));
}

fn refused(state: &State, tx: u8, amounts: &[u64]) -> Option<Before> {
    vaults::Read::amounts(state).refused(&[tx; 32], amounts)
}

/// Invariant: a transaction signed here is written into the vault at a sealing lock, read from that file when it is opened again, and the same transaction stating other amounts is then refused, naming the vault.
/// Regression: a vault's signed-amount records were read at no open, so a transaction shown with other amounts in a later session was signed twice (the two-round attack).
/// Owner: app
#[test]
fn a_noted_transaction_is_refused_with_other_amounts_after_a_seal_and_a_reopen() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    note(&mut state, &cx, 9, &[5000, 700]);
    // Refused here, with the same amounts and another transaction let through.
    assert_eq!(refused(&state, 9, &[5000, 701]), Some(Before::Here));
    assert_eq!(refused(&state, 9, &[5000, 700]), None);
    assert_eq!(refused(&state, 8, &[1]), None);
    // The vault is changed by the note alone: the Lock sheet asks about it.
    assert!(state.open.changed(id));
    sealing_close(&mut state, &cx);
    assert_eq!(written(&state, id).len(), 1);
    // A later session opens the sealed file through Unlock's answer.
    let mut later = start(&view);
    let _ = seen(Vaults::update(
        &mut later,
        Msg::Opened(Box::new(reopened(&mut state, id, "a.kdbx", 1))),
        &cx,
    ));
    let id = later
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!());
    assert_eq!(refused(&later, 9, &[5000, 701]), Some(Before::Vault(id)));
    assert_eq!(refused(&later, 9, &[5000, 700]), None);
    assert_eq!(
        vaults::Read::amounts(&later).signed(&[9; 32]),
        Some((vec![5000, 700], Before::Vault(id)))
    );
}

/// Invariant: with the setting off a transaction is still compared and noted, and only the write into a vault stops; turned on again, what waited is written at the next seal.
/// Regression: the setting also switched the comparison and the note off, so with it off a coordinator got a second signature over one transaction with other amounts, which `main` refused.
/// Owner: app
#[test]
fn with_the_setting_off_amounts_are_compared_and_noted_but_not_written() {
    let (on, off) = (settings(true), settings(false));
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &off;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    note(&mut state, &cx, 9, &[10]);
    assert_eq!(refused(&state, 9, &[11]), Some(Before::Here));
    assert_eq!(
        vaults::Read::amounts(&state).signed(&[9; 32]),
        Some((vec![10], Before::Here))
    );
    choices(&mut state, &cx);
    note(&mut state, &cx, 8, &[20]);
    assert_eq!(refused(&state, 8, &[21]), Some(Before::Here));
    assert_eq!(vaults::Read::amounts(&state).remembered(), 2);
    // A sealing lock writes nothing, and the vault is not changed by what waits.
    assert!(!state.open.changed(id));
    sealing_close(&mut state, &cx);
    assert!(written(&state, id).is_empty());
    // On again: what waits is written at the next seal.
    cx.view.settings = &on;
    choices(&mut state, &cx);
    sealing_close(&mut state, &cx);
    assert_eq!(written(&state, id).len(), 2);
}

/// Invariant: a session that never opens a vault notes what it signs and refuses the same transaction with other amounts.
/// Regression: the memory was off until a vault opened or a setting changed, so a device that signed with no vault open signed the same transaction again with other amounts.
/// Owner: app
#[test]
fn a_session_with_no_vault_notes_and_refuses() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    assert!(state.open.each().is_empty());
    note(&mut state, &cx, 9, &[5000, 700]);
    assert_eq!(refused(&state, 9, &[5000, 701]), Some(Before::Here));
    assert_eq!(refused(&state, 9, &[5000, 700]), None);
}

/// Invariant: a vault locked alone from its card is sealed holding the signed amounts noted before, so the next session finds them.
/// Regression: only the lock of every vault wrote what waited, so a vault locked alone from its card was sealed without the noted amounts and the next session signed the transaction again with other amounts.
/// Owner: app
#[test]
fn a_vault_locked_alone_gets_the_signed_amounts_that_wait() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    note(&mut state, &cx, 9, &[10]);
    assert!(written(&state, id).is_empty());
    let _ = crate::lock_one(&mut state, id, &cx);
    assert_eq!(written(&state, id).len(), 1);
}

/// Invariant: the first amounts a transaction was signed with stay: a second note of it, or a seal, never replaces what the memory or the vault holds, so the refusal keeps comparing against the first signature.
/// Regression: a later note replaced the first, so a coordinator that got one signature then showed other amounts twice was refused only once.
/// Owner: app
#[test]
fn the_first_amounts_stay_and_a_vault_record_is_never_replaced() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    state.open.store.insert(
        id,
        amounts::record_of(&SignedAmounts {
            tx: [9; 32],
            amounts: vec![1],
        }),
    );
    note(&mut state, &cx, 9, &[2]);
    note(&mut state, &cx, 8, &[3]);
    note(&mut state, &cx, 8, &[4]);
    sealing_close(&mut state, &cx);
    let mut kept = written(&state, id);
    kept.sort_by_key(|e| e.tx);
    assert_eq!(
        kept,
        vec![
            SignedAmounts {
                tx: [8; 32],
                amounts: vec![3]
            },
            SignedAmounts {
                tx: [9; 32],
                amounts: vec![1]
            },
        ]
    );
    assert_eq!(state.open.store.records(id).of(kind::AMOUNTS).count(), 2);
}

/// Invariant: a vault closed lets go of what was read from it, what waits stays through the close and is carried across a lock and read back at the next start, and what a vault held is not carried; what waits alone holds nothing a lock would lose.
/// Regression: a lock dropped what waited, so a transaction shown with other amounts after a lock was signed twice (`main` carried it), and what waited kept the idle power-off from running.
/// Owner: app
#[test]
fn what_waits_is_carried_across_a_lock_and_read_back_at_start() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    state.open.store.insert(
        id,
        amounts::record_of(&SignedAmounts {
            tx: [9; 32],
            amounts: vec![1],
        }),
    );
    crate::signed::opened(&mut state, true, id);
    assert_eq!(refused(&state, 9, &[2]), Some(Before::Vault(id)));
    note(&mut state, &cx, 8, &[3]);
    // The seal ended the vault and closed it in the store.
    state.open.store.close(id);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Seal(faraday_vault_seal::Msg::Put(Ok(
            faraday_kernel::session::Placed {
                file: faraday_kernel::FileId::minted(0),
                name: faraday_text::Text::of("a.kdbx"),
            },
        ))),
        &cx,
    ));
    assert_eq!(refused(&state, 9, &[2]), None);
    assert_eq!(refused(&state, 8, &[4]), Some(Before::Here));
    assert!(!state.holds().session);
    let mut carried = faraday_kernel::Carried::empty();
    Vaults::carry(&mut state, &mut carried);
    state.at_lock();
    assert_eq!(refused(&state, 8, &[4]), None);
    let later = State::start(&mut carried, &cx);
    assert_eq!(refused(&later, 8, &[4]), Some(Before::Here));
    assert_eq!(refused(&later, 8, &[3]), None);
    assert_eq!(refused(&later, 9, &[2]), None);
}

/// Invariant: a vault sealed with a transaction's record is read when opened with the setting off, and the same transaction stating other amounts is refused naming the vault.
/// Regression: the open read a vault only with the setting on, so a person who turned the memory off for one session signed a transaction again with other amounts.
/// Owner: app
#[test]
fn a_vault_opened_with_the_setting_off_is_still_read() {
    let (on, off) = (settings(true), settings(false));
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &on;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    note(&mut state, &cx, 9, &[5000, 700]);
    sealing_close(&mut state, &cx);
    assert_eq!(written(&state, id).len(), 1);
    cx.view.settings = &off;
    let mut later = start(&view);
    let _ = seen(Vaults::update(
        &mut later,
        Msg::Opened(Box::new(reopened(&mut state, id, "a.kdbx", 1))),
        &cx,
    ));
    let id = later
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!());
    assert_eq!(refused(&later, 9, &[5000, 701]), Some(Before::Vault(id)));
}

/// Invariant: a carried entry of what waits that cannot be read (cut short) starts the next build with nothing noted and nothing refused, and a whole one is read.
/// Regression: a cut entry was half applied, so a start noted a transaction with amounts that were never signed (rule R22).
/// Owner: app
#[test]
fn a_carried_entry_that_cannot_be_read_notes_nothing() {
    use faraday_kernel::CarryValue;
    use faraday_vault_seal::amounts::Waiting;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let good = Waiting(vec![SignedAmounts {
        tx: [9; 32],
        amounts: vec![1, 2],
    }])
    .encode();
    let bytes = good.expose().to_vec();
    assert!(Waiting::decode(&bytes[..bytes.len() - 1]).is_none());
    let carry = |kept: Vec<u8>| {
        faraday_kernel::Carried::from_carry(
            faraday_port::storage::Carry {
                inbox: Vec::new(),
                outbox: Vec::new(),
                kept: vec![(
                    faraday_text::Text::of(WAITING_NAME),
                    faraday_port::bytes::Bytes::new(kept),
                )],
            },
            false,
        )
        .0
    };
    let mut cut = carry(bytes[..bytes.len() - 1].to_vec());
    let later = State::start(&mut cut, &cx);
    assert_eq!(vaults::Read::amounts(&later).remembered(), 0);
    assert_eq!(refused(&later, 9, &[3]), None);
    let mut whole = carry(bytes);
    let later = State::start(&mut whole, &cx);
    assert_eq!(refused(&later, 9, &[3]), Some(Before::Here));
}

const WAITING_NAME: &str = "vault-seal.signed-amounts";

/// Invariant: the signed amounts read from one vault are that vault's: a sealing lock with a second vault open writes them into neither, and only what was signed here since waits for a seal.
/// Regression: an open vault's remembered signed amounts were sealed into another vault, so a vault carried records of transactions it never saw (main 07209d73a).
/// Owner: app
#[test]
fn a_vaults_signed_amounts_are_not_sealed_into_another_vault() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    note(&mut state, &cx, 9, &[5000, 700]);
    sealing_close(&mut state, &cx);
    assert_eq!(written(&state, id).len(), 1);
    // A later session opens that vault and an empty one beside it, and signs nothing.
    let mut later = start(&view);
    let _ = seen(Vaults::update(
        &mut later,
        Msg::Opened(Box::new(reopened(&mut state, id, "a.kdbx", 1))),
        &cx,
    ));
    let a = later
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!());
    let b = open(&mut later, &cx, "b.kdbx", 8, 2);
    assert_eq!(refused(&later, 9, &[5000, 701]), Some(Before::Vault(a)));
    sealing_close(&mut later, &cx);
    assert!(
        written(&later, b).is_empty(),
        "vault a's amounts were sealed into b"
    );
    assert_eq!(written(&later, a).len(), 1);
}

/// Another vault than the flow asked for, opened from its file: whether the flow is told so.
fn opened_for_another(state: &mut State, cx: &faraday_kernel::Ctx<'_>) -> bool {
    let ask = Change::FlowUnlock(vaults::FlowUnlock {
        file: faraday_kernel::FileId::minted(1),
        name: faraday_text::Text::of("a.kdbx"),
        passphrase: faraday_text::secret::SecretText::of("abc"),
        known: Some([9; 32]),
        others: Vec::new(),
    });
    let _ = given(state, cx, ask);
    let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1)));
    let fx = seen(Vaults::update(state, opened, cx));
    fx.dones.iter().any(|(_, done)| {
        matches!(
            done,
            faraday_kernel::Done::Vaults(vaults::Done::FlowUnlock(Err(
                faraday_kernel::feature::UnlockAnswer::Another
            )))
        )
    })
}

/// Invariant: with a transaction signed here still waiting for a seal, a backup flow's unlock that opens another vault than the one asked for closes it again all the same, nothing written into it; the transaction goes on waiting and is written into the next vault sealed.
/// Regression: what waits for any vault's seal counted as a change of the vault just opened, so the wrong vault stayed open and the next lock wrote into it; or the close dropped what waited.
/// Owner: app
#[test]
fn a_noted_transaction_does_not_keep_another_vault_open() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    note(&mut state, &cx, 9, &[5000, 700]);
    assert!(opened_for_another(&mut state, &cx));
    assert!(state.open.each().is_empty(), "the other vault is closed");
    let right = open(&mut state, &cx, "b.kdbx", 8, 2);
    sealing_close(&mut state, &cx);
    assert_eq!(written(&state, right).len(), 1, "it went on waiting");
}

/// Invariant: another vault than the one asked for that was edited since it opened stays open, its edit not sealed yet.
/// Regression: the vault was closed with what had just been put in it.
/// Owner: app
#[test]
fn another_vault_with_an_edit_of_its_own_stays_open() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    state.open.edited(id);
    state.flow_unlock = Some(crate::flow_unlock::Asked::of_another(1));
    let _ = state.flow_live.begin();
    let file = faraday_kernel::FileId::minted(1);
    let _ = seen(crate::flow_unlock::opened(&mut state, file, &cx));
    assert_eq!(state.open.each().len(), 1);
}
