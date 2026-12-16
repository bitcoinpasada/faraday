//! A silent payments record against the loaded keys, the page's refusals and what a lock wipes.

use faraday_app_test::{TestView, changed, seen, test_compute};
use faraday_bip::bitcoin::{
    Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Witness, absolute::LockTime,
    consensus::encode::serialize, transaction::Version,
};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::vaults::{self, Change as VaultChange, LabelsRefusal, NotRaised, Unraised};
use faraday_kernel::{
    AtLock, Carried, Edits, Feature, FileId, FlowMsg, StepFlow, WalletId, Worded,
};
use faraday_keys::Keys;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_port::bytes::Bytes;
use faraday_testkit::test_seeds;
use faraday_vault::records::{field, kind};

use crate::label::stepped;
use crate::{Own, Press, Refusal, Silent, Step};
use faraday_kernel::shared::silent::{RecordCheck, check_record};

fn keys_of(n: usize) -> Keys {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    for s in test_seeds().into_iter().take(n) {
        assert!(keys.add_words(c, s.words, s.name, None).is_ok());
    }
    keys
}

/// The record key `place` of `keys` states, at account 0.
fn record_of(keys: &Keys, place: usize) -> SilentWallet {
    let r = keys
        .silent_receiver(test_compute(), place, 0)
        .expect("a receiver");
    SilentWallet {
        network: Network::Testnet,
        fingerprint: keys.info(place).expect("a key").fingerprint,
        account: 0,
        scan: r.scan_public_key(),
        spend: r.spend_public_key(),
        labels: 0,
    }
}

/// Invariant: A record whose key is loaded and gives its points is checked, and one whose points the key of its fingerprint does not give differs: it gets no receiver, so no address, scan key or record goes out for it.
/// Regression: A record was added unchecked with its address shown although the loaded key under its fingerprint gave other points (main b255b6291).
/// Owner: app
#[test]
fn a_record_that_the_key_does_not_give_differs() {
    let c = test_compute();
    let keys = keys_of(2);
    let mut w = record_of(&keys, 0);
    let (check, r) = check_record(c, &keys, &w);
    assert_eq!(check, RecordCheck::Matches);
    assert!(r.is_some());
    // Key 0's fingerprint over key 1's points.
    let other = record_of(&keys, 1);
    w.scan = other.scan;
    w.spend = other.spend;
    let (check, r) = check_record(c, &keys, &w);
    assert_eq!(check, RecordCheck::Differs);
    assert!(r.is_none());
}

/// Invariant: A record under a fingerprint no loaded key has is unchecked when no loaded key gives its points, and differs when a loaded key of another fingerprint gives them.
/// Regression: A record under another fingerprint over a loaded key's points was added unchecked, with its address shown (main f7b186d26).
/// Owner: app
#[test]
fn a_record_under_another_fingerprint_over_a_loaded_keys_points_differs() {
    let c = test_compute();
    let keys = keys_of(2);
    let mut w = record_of(&keys, 1);
    w.fingerprint = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    assert_eq!(check_record(c, &keys, &w).0, RecordCheck::Differs);
    // The same record with only the first key loaded: nothing gives its points.
    let one = keys_of(1);
    assert_eq!(check_record(c, &one, &w).0, RecordCheck::Unchecked);
}

/// Invariant: From no label "+" is the first label not yet handed out, no label can pass the most there are, and "-" at none stays at none.
/// Regression: A label stepped past the count the record had handed out reused one a coordinator already held.
/// Owner: app
#[test]
fn the_label_steps_past_those_handed_out() {
    assert_eq!(stepped(0, 3, 1), 4);
    assert_eq!(stepped(0, 0, -1), 0);
    assert_eq!(stepped(20, 20, 1), 20);
    assert_eq!(stepped(5, 5, -1), 4);
}

fn started(view: &TestView) -> crate::State {
    let cx = view.ctx();
    <Silent as Feature>::start(&mut Carried::empty(), &cx).0
}

fn first_fp(view: &TestView) -> faraday_bip::keys::Fingerprint {
    view.ctx()
        .view
        .session
        .keys()
        .info(0)
        .expect("a key")
        .fingerprint
}

fn pick(state: &mut crate::State, view: &TestView, press: Press) {
    let cx = view.ctx();
    let _ = Silent::update(state, FlowMsg::Own(Own::Press(press)), &cx);
}

/// Invariant: Picking a loaded key opens its address page with the address of the key, and the first "+" shows the first label.
/// Regression: The page showed no address until a second press, since what it shows was worked out in drawing.
/// Owner: app
#[test]
fn a_key_picked_gives_its_address_and_labels() {
    let seed = test_seeds().into_iter().next().expect("a seed");
    let cx_view = TestView::device().with_key(seed);
    let mut state = started(&cx_view);
    pick(&mut state, &cx_view, Press::Key(first_fp(&cx_view)));
    assert_eq!(state.inner().at(), Step::Address);
    let plain = state
        .inner()
        .shown(&cx_view.ctx().view)
        .and_then(|s| s.address.clone());
    assert!(plain.is_some_and(|a| a.starts_with("sp1") || a.starts_with("tsp1")));
    pick(&mut state, &cx_view, Press::LabelUp);
    let labelled = state
        .inner()
        .shown(&cx_view.ctx().view)
        .and_then(|s| s.address.clone());
    assert!(labelled.is_some());
}

/// Invariant: In Practice the scan key does not go into a vault, and the press is refused with the practice words.
/// Regression: Silent payments' scan-key outputs were left out of Practice's refusals, so a secret could be taken away from a demo.
/// Owner: app
#[test]
fn practice_refuses_the_scan_key_to_a_vault() {
    let view = TestView::demo();
    let state = started(&view);
    let cx = view.ctx();
    let why = <Silent as Feature>::refuses(
        &state,
        &FlowMsg::Own(Own::Press(Press::ScanVault)),
        &cx.view,
    );
    assert!(matches!(
        why,
        Some(faraday_kernel::flow::FlowRefusal::Own(Refusal::Practice))
    ));
    let fx = seen(Silent::update(
        &mut { state },
        FlowMsg::Own(Own::Press(Press::ScanVault)),
        &cx,
    ));
    assert!(fx.changes.is_empty());
}

/// Invariant: The page holds nothing a lock must wipe once it shows an address: no receiver, scan key or typed secret is kept, only the key's fingerprint, a label count and the address.
/// Regression: The receiver, which holds the scan private key, was kept in the page's cache between frames.
/// Owner: app
#[test]
fn the_page_holds_no_secret_once_it_shows_an_address() {
    let seed = test_seeds().into_iter().next().expect("a seed");
    let view = TestView::device().with_key(seed);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    pick(&mut state, &view, Press::LabelUp);
    assert!(
        state
            .inner()
            .shown(&view.ctx().view)
            .is_some_and(|s| s.address.is_some())
    );
    assert!(!state.holds().any());
}

/// Whether the page refuses the press.
fn refused(state: &crate::State, view: &TestView, press: Press) -> bool {
    <Silent as Feature>::refuses(state, &FlowMsg::Own(Own::Press(press)), &view.ctx().view)
        .is_some()
}

fn seed_view() -> TestView {
    TestView::device().with_key(test_seeds().into_iter().next().expect("a seed"))
}

/// The record the first test seed states, on the device's network.
fn record_on_device() -> SilentWallet {
    let mut keys = Keys::on(Network::Mainnet, true);
    let seed = test_seeds().into_iter().next().expect("a seed");
    assert!(
        keys.add_words(test_compute(), seed.words, seed.name, None)
            .is_ok()
    );
    let mut w = record_of(&keys, 0);
    w.network = Network::Mainnet;
    w
}

fn session_change(change: faraday_kernel::ChangeFor<crate::Msg>) -> session::Change {
    match changed(change).0 {
        AnyChange::Session(c) => c,
        _ => panic!("a session change"),
    }
}

/// Invariant: A key that waits for its backup shows no address and gives no label, record file, scan key or wallet.
/// Regression: The page of a key held for its backup gave its address, which a person could receive on before the backup was written (main 9f01d737c).
/// Owner: app
#[test]
fn a_key_that_waits_for_its_backup_gives_no_address() {
    let view = seed_view().with_held_key();
    let mut state = started(&view);
    let fp = first_fp(&view);
    pick(&mut state, &view, Press::Key(fp));
    let shown = state.inner().shown(&view.ctx().view).expect("shown");
    assert!(shown.held);
    assert!(shown.address.is_none());
    for press in [
        Press::LabelUp,
        Press::Record,
        Press::ScanVault,
        Press::AddWallet,
    ] {
        assert!(refused(&state, &view, press));
    }
}

/// Invariant: A change to the session that sends the page no notice (a file renamed, a backup marked checked) leaves the page showing its address and taking its presses.
/// Regression: The page's work was keyed on the session's whole edit count and read back only under it, so such a change blanked the Address card and refused "+" (the key held the count).
/// Owner: app
#[test]
fn a_session_change_the_page_is_not_told_of_leaves_it_as_it_was() {
    let mut view = seed_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    pick(&mut state, &view, Press::LabelUp);
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 2);
    view.edit_session();
    let shown = state.inner().shown(&view.ctx().view).expect("shown");
    assert!(shown.address.is_some());
    assert!(!refused(&state, &view, Press::LabelUp));
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 3);
}

/// Invariant: A wallet whose key is not loaded shows its own address, checked as unchecked, with no label, scan key or record file offered.
/// Regression: A wallet record with no key loaded was shown as checked, or without its address.
/// Owner: app
#[test]
fn a_wallet_whose_key_is_not_loaded_is_shown_unchecked() {
    let view = TestView::device().with_silent_wallet(record_on_device());
    let mut state = started(&view);
    let cx = view.ctx();
    let _ = Silent::update(
        &mut state,
        FlowMsg::Own(Own::Wallet(WalletId::minted(0))),
        &cx,
    );
    let shown = state.inner().shown(&view.ctx().view).expect("shown");
    assert_eq!(shown.check, Some(RecordCheck::Unchecked));
    assert!(shown.address.as_ref().is_some_and(|a| a.starts_with("sp1")));
    assert!(!shown.keyed);
    for press in [Press::LabelUp, Press::Record, Press::ScanVault] {
        assert!(refused(&state, &view, press));
    }
}

/// Invariant: Choosing a key by its fingerprint chooses that key whatever its place in the list, and a fingerprint no loaded key has chooses nothing.
/// Regression: The Key card chose by place among the loaded keys, so a list that changed moved the choice.
/// Owner: app
#[test]
fn a_key_is_chosen_by_its_fingerprint() {
    let mut seeds = test_seeds().into_iter();
    let view = TestView::device()
        .with_key(seeds.next().expect("a seed"))
        .with_key(seeds.next().expect("a seed"));
    let second = view
        .ctx()
        .view
        .session
        .keys()
        .info(1)
        .expect("a key")
        .fingerprint;
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(Fingerprint([9, 9, 9, 9])));
    assert_eq!(state.inner().at(), Step::Key);
    pick(&mut state, &view, Press::Key(second));
    assert_eq!(state.inner().at(), Step::Address);
    assert!(
        state
            .inner()
            .answer(Step::Key)
            .is_some_and(|a| matches!(a, crate::Answer::Key(f) if f == second))
    );
}

/// Invariant: The record file goes to the Outbox as `silent-<fingerprint>.txt`, as a file anyone may read, holding the record, and one note is told when the Outbox has taken it.
/// Regression: The record file went out without a name `main` gave it, or without a word that it was written.
/// Owner: app
#[test]
fn the_record_file_goes_to_the_outbox_and_the_person_is_told() {
    let view = seed_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let cx = view.ctx();
    let mut fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Record)),
        &cx,
    ));
    assert_eq!(fx.changes.len(), 1);
    let change = fx.changes.remove(0);
    let (any, reply) = changed(change);
    let AnyChange::Session(session::Change::PutOutbox(put)) = any else {
        panic!("a write to the Outbox");
    };
    assert_eq!(
        put.admit,
        faraday_kernel::session::Admit::Public(faraday_kernel::session::PublicFile::Wallet)
    );
    let fp = faraday_organisms::fp_text(first_fp(&view).0);
    assert_eq!(&*put.name, &*format!("silent-{}.txt", &*fp));
    let text = String::from_utf8(put.bytes.expose().clone()).expect("text");
    assert_eq!(SilentWallet::parse(&text), Some(record_on_device()));
    let (msg, _) = reply(Done::Session(session::Done::PutOutbox(Ok(FileId::minted(
        0,
    )))));
    let fx = seen(Silent::update(&mut state, msg, &cx));
    assert_eq!(fx.notes.len(), 1);
}

/// The label count the record file of the page states.
fn recorded_labels(state: &mut crate::State, view: &TestView) -> u32 {
    let cx = view.ctx();
    let mut fx = seen(Silent::update(
        state,
        FlowMsg::Own(Own::Press(Press::Record)),
        &cx,
    ));
    let (any, _) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::PutOutbox(put)) = any else {
        panic!("a write to the Outbox");
    };
    let text = String::from_utf8(put.bytes.expose().clone()).expect("text");
    SilentWallet::parse(&text).expect("a record").labels
}

/// Invariant: Add as a wallet sends the page's record to the session, and a refusal is told as not added and lets the press be made again.
/// Regression: A refused Add as a wallet left the page waiting for an answer that had come, or said nothing.
/// Owner: app
#[test]
fn a_refused_add_as_a_wallet_is_told_and_can_be_pressed_again() {
    let view = seed_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let cx = view.ctx();
    let mut fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::AddWallet)),
        &cx,
    ));
    let session::Change::AddWallet(add) = session_change(fx.changes.remove(0)) else {
        panic!("a wallet added");
    };
    assert_eq!(add.policy.silent(), Some(&record_on_device()));
    assert!(refused(&state, &view, Press::AddWallet));
    let refusal = Own::Added(Err(Box::new(session::AddRefusal::Refused(
        faraday_keys::Refusal::NoSuchFile,
    ))));
    let fx = seen(Silent::update(&mut state, FlowMsg::Own(refusal), &cx));
    assert_eq!(fx.notes.len(), 1);
    assert!(!refused(&state, &view, Press::AddWallet));
}

/// Invariant: A wallet the session refuses is told with the refusal's own words, naming the key it is about, not a generic line.
/// Regression: Every refused Add as a wallet toasted one fixed line, so a record that differs from its key looked like any other refusal.
/// Owner: app
#[test]
fn a_refused_add_as_a_wallet_says_why() {
    let words = |why: faraday_keys::Refusal| {
        faraday_app_test::with_show(|show| {
            match crate::update::not_added(session::AddRefusal::Refused(why)).words(show) {
                faraday_kernel::Line::Fixed(t) => t.to_string(),
                faraday_kernel::Line::Filled(t) => t.to_string(),
            }
        })
    };
    let differs = words(faraday_keys::Refusal::SilentDiffers(
        faraday_port::Text::of("0f056943"),
    ));
    assert!(differs.contains("0f056943") && differs.contains("does not match"));
    let moving = words(faraday_keys::Refusal::Moving);
    assert!(moving.contains("network is changing"));
}

/// Invariant: The scan key goes into the open vault as a note whose first line is the key's title and whose second is the BIP-392 scan key.
/// Regression: The scan key's note lost its title line, so a vault held an untitled secret.
/// Owner: app
#[test]
fn the_scan_key_goes_into_the_vault_under_its_title() {
    let view = seed_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let cx = view.ctx();
    let mut fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::ScanVault)),
        &cx,
    ));
    let (any, _) = changed(fx.changes.remove(0));
    let AnyChange::Vaults(faraday_kernel::vaults::Change::Put(put)) = any else {
        panic!("a record put in the vault");
    };
    assert_eq!(put.record.kind, kind::NOTE);
    let note = put.record.text(field::NOTE).expect("a note");
    let fp = faraday_organisms::fp_text(first_fp(&view).0);
    let (title, key) = note.split_once('\n').expect("two lines");
    assert_eq!(title, format!("Silent payments scan key \u{b7} {}", &*fp));
    assert!(key.starts_with("spscan1q"));
}

fn tx_of(prev: &Transaction, witness: Witness) -> Transaction {
    Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(prev.compute_txid(), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness,
        }],
        output: vec![TxOut {
            value: Amount::from_sat(1000),
            script_pubkey: ScriptBuf::new(),
        }],
    }
}

/// A transaction with one native SegWit output.
fn funding() -> Transaction {
    let mut script = vec![0u8, 20];
    script.extend([7u8; 20]);
    Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::null(),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(5000),
            script_pubkey: ScriptBuf::from_bytes(script),
        }],
    }
}

/// Presses Check on `file`, answers each file the flow asks the session for from `files`, and
/// returns how many it asked for.
fn check_press(
    state: &mut crate::State,
    view: &TestView,
    file: FileId,
    files: &[(FileId, Vec<u8>)],
) -> usize {
    let cx = view.ctx();
    let fx = seen(Silent::update(
        state,
        FlowMsg::Own(Own::Press(Press::Check(file))),
        &cx,
    ));
    let asked = fx.changes.len();
    let mut messages = Vec::new();
    for change in fx.changes {
        let (any, reply) = changed(change);
        let AnyChange::Session(session::Change::TakeFile(take)) = any else {
            panic!("a file taken");
        };
        let bytes = files
            .iter()
            .find(|(f, _)| *f == take.0)
            .map(|(_, b)| b.clone());
        let got = bytes
            .map(Bytes::new)
            .ok_or(faraday_keys::Refusal::NoSuchFile);
        messages.push(reply(Done::Session(session::Done::TakeFile(got))).0);
    }
    for m in messages {
        let _ = Silent::update(state, m, &cx);
    }
    asked
}

fn tx_file() -> FileId {
    FileId::minted(100)
}

fn prev_file() -> FileId {
    FileId::minted(101)
}

fn inbox_view() -> TestView {
    seed_view()
        .with_inbox_file("pay.txn", FileKind::Transaction)
        .with_inbox_file("earlier.txn", FileKind::Transaction)
        .with_inbox_file("notes.txt", FileKind::Message)
}

/// Invariant: A file that is no transaction is told so and leaves no answer.
/// Regression: A file that did not read as a transaction was checked as an empty one, or left the page waiting.
/// Owner: app
#[test]
fn a_file_that_is_no_transaction_is_told_so() {
    let view = inbox_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let asked = check_press(
        &mut state,
        &view,
        tx_file(),
        &[(tx_file(), b"not a transaction".to_vec())],
    );
    assert_eq!(asked, 2);
    assert!(state.inner().answered.is_none());
    assert!(state.inner().gather.is_none());
}

/// Invariant: A transaction whose previous output is in no file is not answered: the page names the transaction it needs.
/// Regression: A transaction with a missing previous output was answered as one that pays nothing here.
/// Owner: app
#[test]
fn a_transaction_missing_its_previous_output_says_what_it_needs() {
    let view = inbox_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let tx = tx_of(&funding(), Witness::new());
    check_press(&mut state, &view, tx_file(), &[(tx_file(), serialize(&tx))]);
    let v = state.inner().answered.as_ref().expect("an answer");
    assert!(v.checked.is_none());
    assert_eq!(
        v.needs.as_deref(),
        Some(&*funding().compute_txid().to_string())
    );
}

/// Invariant: The previous transaction another Inbox file holds is taken, and a spend of a key's output with no signature in it is told as not signed.
/// Regression: Only the chosen file was read, so a transaction whose previous one sat in Files stayed unanswered.
/// Owner: app
#[test]
fn a_previous_transaction_in_another_file_completes_the_check() {
    let view = inbox_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let tx = tx_of(&funding(), Witness::new());
    let files = [
        (tx_file(), serialize(&tx)),
        (prev_file(), serialize(&funding())),
    ];
    check_press(&mut state, &view, tx_file(), &files);
    let v = state.inner().answered.as_ref().expect("an answer");
    assert_eq!(v.checked, Some(crate::Checked::Unsigned));
    assert!(v.needs.is_none());
}

/// Invariant: A lock empties the transaction files read for a check that has not finished.
/// Regression: The bytes of files read for a check stayed in the page after a lock.
/// Owner: app
#[test]
fn a_lock_empties_the_files_read_for_a_check() {
    let view = inbox_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let cx = view.ctx();
    let fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Check(tx_file()))),
        &cx,
    ));
    let mut changes = fx.changes.into_iter();
    let (_, reply) = changed(changes.next().expect("a file asked for"));
    let got = Ok(Bytes::new(b"half".to_vec()));
    let (msg, _) = reply(Done::Session(session::Done::TakeFile(got)));
    let _ = Silent::update(&mut state, msg, &cx);
    assert!(state.holds().any());
    state.at_lock();
    assert!(!state.holds().any());
}

/// Invariant: A page left empties the transaction files read for a check that has not finished.
/// Regression: The bytes of files read for a check stayed in the page after it was left, because only the lock reached them.
/// Owner: app
#[test]
fn a_page_left_empties_the_files_read_for_a_check() {
    let view = inbox_view();
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let cx = view.ctx();
    let fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::Check(tx_file()))),
        &cx,
    ));
    let mut changes = fx.changes.into_iter();
    let (_, reply) = changed(changes.next().expect("a file asked for"));
    let got = Ok(Bytes::new(b"half".to_vec()));
    let (msg, _) = reply(Done::Session(session::Done::TakeFile(got)));
    let _ = Silent::update(&mut state, msg, &cx);
    assert!(state.holds().any());
    let _ =
        <Silent as faraday_kernel::Feature>::notice(&mut state, &faraday_kernel::Notice::Left, &cx);
    assert!(!state.holds().any());
}

fn handed_three() -> SilentWallet {
    SilentWallet {
        labels: 3,
        ..record_on_device()
    }
}

/// Invariant: A key's page gives the label after the highest its session wallet has handed out, and its record file states that count.
/// Regression: A wallet from a vault stating 3 labels left the key's page at label 1, which its coordinator already held.
/// Owner: app
#[test]
fn a_key_page_steps_past_the_labels_its_session_wallet_handed_out() {
    let view = seed_view().with_silent_wallet(handed_three());
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 4);
    assert_eq!(recorded_labels(&mut state, &view), 4);
}

/// Invariant: Check a payment scans every label handed out, so a payment to label 2 is found when the session's wallet for the key has handed out 3.
/// Regression: A payment to label 2 showed as paying nothing, since only label 0 was scanned on a key's page.
/// Owner: app
#[test]
fn check_a_payment_finds_a_label_the_session_wallet_handed_out() {
    let c = test_compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let seed = test_seeds().into_iter().next().expect("a seed");
    assert!(keys.add_words(c, seed.words, seed.name, None).is_ok());
    let address = keys
        .silent_receiver(c, 0, 0)
        .and_then(|r| r.address(2))
        .expect("an address");
    let paying = faraday_testkit::psbt_paying(&address);
    let paid = |view: TestView| {
        let mut state = started(&view);
        pick(&mut state, &view, Press::Key(first_fp(&view)));
        check_press(&mut state, &view, tx_file(), &[(tx_file(), paying.clone())]);
        let v = state.inner().answered.as_ref().expect("an answer");
        matches!(&v.checked, Some(crate::Checked::Paid(p)) if p.len() == 1 && p[0].label == Some(2))
    };
    assert!(!paid(inbox_view()));
    assert!(paid(inbox_view().with_silent_wallet(handed_three())));
}

/// Invariant: Opening a wallet's page keeps the count of labels the key's page already handed out.
/// Regression: Opening the wallet's page set the count to the record's, so the next "+" handed out a label twice.
/// Owner: app
#[test]
fn opening_a_wallets_page_keeps_the_count() {
    let view = seed_view().with_silent_wallet(record_on_device());
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    for _ in 0..3 {
        pick(&mut state, &view, Press::LabelUp);
    }
    let cx = view.ctx();
    let _ = Silent::update(
        &mut state,
        FlowMsg::Own(Own::Wallet(WalletId::minted(0))),
        &cx,
    );
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 4);
}

/// Invariant: A wallet's page left for its key's page, then used again, never hands out a label it handed out.
/// Regression: Pressing the key after a wallet's page reset the count to the wallet's own, so the next "+" gave label 3 again (the reset at a press of a key).
/// Owner: app
#[test]
fn leaving_a_wallets_page_keeps_the_labels_it_handed_out() {
    let view = seed_view().with_silent_wallet(record_on_device());
    let mut state = started(&view);
    let cx = view.ctx();
    let _ = Silent::update(
        &mut state,
        FlowMsg::Own(Own::Wallet(WalletId::minted(0))),
        &cx,
    );
    pick(&mut state, &view, Press::LabelUp);
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 2);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 3);
    let _ = Silent::update(
        &mut state,
        FlowMsg::Own(Own::Wallet(WalletId::minted(0))),
        &cx,
    );
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 4);
}

/// Invariant: A record no loaded key checks gives its address only at no label, never the unlabelled address under a label.
/// Regression: A wallet's page whose key was unloaded at label 2 showed the unlabelled address under "Label 2".
/// Owner: app
#[test]
fn an_unchecked_record_gives_no_address_under_a_label() {
    let keyed = seed_view().with_silent_wallet(record_on_device());
    let mut state = started(&keyed);
    let cx = keyed.ctx();
    let _ = Silent::update(
        &mut state,
        FlowMsg::Own(Own::Wallet(WalletId::minted(0))),
        &cx,
    );
    pick(&mut state, &keyed, Press::LabelUp);
    pick(&mut state, &keyed, Press::LabelUp);
    assert_eq!(state.inner().label, 2);
    // The key is unloaded: the same wallet, checked against no key, and the page is told.
    let bare = TestView::device().with_silent_wallet(record_on_device());
    let _ = told_opened(&mut state, &bare, vault_view_id(0).1);
    let shown = state.inner().shown(&bare.ctx().view).expect("shown");
    assert_eq!(state.inner().label, 2);
    assert_eq!(shown.check, Some(RecordCheck::Unchecked));
    assert!(shown.address.is_none());
}

/// Invariant: Choosing another key starts from that key's own label count, and its record file states only the labels it handed out.
/// Regression: The first key's labels were kept, so the second key's record stated labels it never handed out.
/// Owner: app
#[test]
fn another_key_starts_from_its_own_label_count() {
    let mut seeds = test_seeds().into_iter();
    let view = TestView::device()
        .with_key(seeds.next().expect("a seed"))
        .with_key(seeds.next().expect("a seed"));
    let second = view
        .ctx()
        .view
        .session
        .keys()
        .info(1)
        .expect("a key")
        .fingerprint;
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    for _ in 0..3 {
        pick(&mut state, &view, Press::LabelUp);
    }
    pick(&mut state, &view, Press::Key(second));
    assert_eq!(recorded_labels(&mut state, &view), 0);
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 1);
}

/// Invariant: Going back to a key after another never hands out a label the key already handed out in the session.
/// Regression: Choosing another key reset the count, so key A, "+" three times, key B, key A, "+" gave label 1 again (the reset at a press of a key).
/// Owner: app
#[test]
fn going_back_to_a_key_keeps_the_labels_it_handed_out() {
    let mut seeds = test_seeds().into_iter();
    let view = TestView::device()
        .with_key(seeds.next().expect("a seed"))
        .with_key(seeds.next().expect("a seed"));
    let second = view
        .ctx()
        .view
        .session
        .keys()
        .info(1)
        .expect("a key")
        .fingerprint;
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    for _ in 0..3 {
        pick(&mut state, &view, Press::LabelUp);
    }
    pick(&mut state, &view, Press::Key(second));
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 4);
}

struct Shelf(OpenVaults, VaultId);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// A view with the first key loaded and an open vault holding the key's wallet record at `labels`.
fn vault_view(labels: u32) -> TestView {
    vault_view_id(labels).0
}

/// `vault_view` and the id of its vault.
fn vault_view_id(labels: u32) -> (TestView, VaultId) {
    let record = SilentWallet {
        labels,
        ..record_on_device()
    };
    let (store, id) = faraday_testkit::open_vault_of(vec![
        faraday_vault::Record::new(kind::WALLET).with(field::WALLET, record.to_text().as_bytes()),
    ])
    .expect("a vault");
    (seed_view().with_vaults(Box::new(Shelf(store, id))), id)
}

/// Invariant: A key's page counts the labels an open vault's wallet record for the key holds, so a label given before a lock is not given again.
/// Regression: The page read only the session's wallets, so a vault record at 5 left the first "+" at label 1 (no read of the open vaults in the count) (main 9be40529a).
/// Owner: app
#[test]
fn a_key_page_starts_past_the_labels_an_open_vault_record_holds() {
    let view = vault_view(5);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    pick(&mut state, &view, Press::LabelUp);
    assert_eq!(state.inner().label, 6);
}

/// Invariant: A label handed out is raised in the open vaults' records with the new count, and a press that hands out none sends nothing.
/// Regression: Nothing was sent, so a record in an open vault kept its old count and a restart gave the label again (no `RaiseLabels` on "+").
/// Owner: app
#[test]
fn a_label_handed_out_is_raised_in_the_open_vaults() {
    let view = vault_view(5);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let cx = view.ctx();
    let mut fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::LabelUp)),
        &cx,
    ));
    let AnyChange::Vaults(VaultChange::RaiseLabels(raise)) = changed(fx.changes.remove(0)).0 else {
        panic!("a count raised");
    };
    assert_eq!(raise.labels, 6);
    assert_eq!(raise.policy.silent().map(|w| w.labels), Some(6));
    // Down and up again hands out nothing new.
    let _ = Silent::update(&mut state, FlowMsg::Own(Own::Press(Press::LabelDown)), &cx);
    let fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::LabelUp)),
        &cx,
    ));
    assert!(fx.changes.is_empty());
}

/// Invariant: A vault opened after the page began is counted at the next "+", so a label its record already gave is not given again.
/// Regression: The count came from a cache whose key does not move when a vault opens, so "+" gave label 1 over a record at 5 (the vaults read when the page was worked out).
/// Owner: app
#[test]
fn a_vault_opened_while_the_page_is_kept_is_counted() {
    let none = seed_view();
    let mut state = started(&none);
    pick(&mut state, &none, Press::Key(first_fp(&none)));
    assert_eq!(state.inner().label, 0);
    let later = vault_view(5);
    pick(&mut state, &later, Press::LabelUp);
    assert_eq!(state.inner().label, 6);
}

/// Tells the page that `vault` opened, and gives the raises it sent.
fn told_opened(state: &mut crate::State, view: &TestView, vault: VaultId) -> Vec<WalletPolicy> {
    let cx = view.ctx();
    let opened = faraday_kernel::shared::Changed::Vaults(vaults::Changed::Opened(vault));
    let fx = seen(<Silent as Feature>::notice(
        state,
        &faraday_kernel::Notice::Shared(&opened),
        &cx,
    ));
    fx.changes
        .into_iter()
        .filter_map(|c| match changed(c).0 {
            AnyChange::Vaults(VaultChange::RaiseLabels(raise)) => Some(raise.policy),
            _ => None,
        })
        .collect()
}

/// Invariant: A label handed out while no vault was open is sent again as a raise to the open vaults when one opens, at the count handed out, and none is sent for a key that handed out none.
/// Regression: The raise was sent only at the press, answered "no vault", and never again, so a label given before Unlock was given again after a restart (no catch-up at `Changed::Opened`).
/// Owner: app
#[test]
fn a_label_handed_out_before_a_vault_opened_is_raised_when_it_opens() {
    let none = seed_view();
    let mut state = started(&none);
    pick(&mut state, &none, Press::Key(first_fp(&none)));
    let sent = raised_by(&mut state, &none, Press::LabelUp);
    assert_eq!(sent.len(), 1);
    let _ = answer_raise(&mut state, &none, &sent[0], None);
    let (later, id) = vault_view_id(0);
    let again = told_opened(&mut state, &later, id);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].silent().map(|w| w.labels), Some(1));
    // A page that handed out nothing sends nothing.
    let mut fresh = started(&none);
    pick(&mut fresh, &none, Press::Key(first_fp(&none)));
    assert!(told_opened(&mut fresh, &later, id).is_empty());
}

/// Invariant: A vault that opens is raised to the count of a session wallet, though no label was handed out on a page this session.
/// Regression: The catch-up at `Changed::Opened` raised only the counts this session handed out, so a vault holding the wallet at 2 stayed at 2 under a session wallet at 5 (no session wallets in the catch-up).
/// Owner: app
#[test]
fn a_vault_that_opens_is_raised_to_a_session_wallets_count() {
    let none = seed_view().with_silent_wallet(SilentWallet {
        labels: 5,
        ..record_on_device()
    });
    let mut state = started(&none);
    let (later, id) = vault_view_id(2);
    let later = later.with_silent_wallet(SilentWallet {
        labels: 5,
        ..record_on_device()
    });
    let sent = told_opened(&mut state, &later, id);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].silent().map(|w| w.labels), Some(5));
}

/// Presses "+" and gives the raise it sent, as the vault owner would take it.
fn raised_by(state: &mut crate::State, view: &TestView, press: Press) -> Vec<WalletPolicy> {
    let cx = view.ctx();
    let fx = seen(Silent::update(state, FlowMsg::Own(Own::Press(press)), &cx));
    fx.changes
        .into_iter()
        .filter_map(|c| match changed(c).0 {
            AnyChange::Vaults(VaultChange::RaiseLabels(raise)) => Some(raise.policy),
            _ => None,
        })
        .collect()
}

fn answer_raise(
    state: &mut crate::State,
    view: &TestView,
    sent: &WalletPolicy,
    why: Option<(VaultId, Unraised)>,
) -> usize {
    let done = match why {
        None => Ok(()),
        Some((vault, why)) => Err(LabelsRefusal::NotAll(vec![NotRaised { vault, why }])),
    };
    let cx = view.ctx();
    let fx = seen(Silent::update(
        state,
        FlowMsg::Own(Own::Raised(Box::new(sent.clone()), done)),
        &cx,
    ));
    fx.notes.len()
}

/// Invariant: A read-only vault's refusal of the raised label count is told once, however many labels are given after it.
/// Regression: The answer to the raise was dropped, so a read-only vault gave its labels again after a restart with no word; then it was told at every new label.
/// Owner: app
#[test]
fn a_refused_label_count_is_told_once() {
    let (view, id) = vault_view_id(0);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let sent = raised_by(&mut state, &view, Press::LabelUp).remove(0);
    let why = Some((id, Unraised::ReadOnly));
    assert_eq!(answer_raise(&mut state, &view, &sent, why), 1);
    assert_eq!(answer_raise(&mut state, &view, &sent, why), 0);
    let next = raised_by(&mut state, &view, Press::LabelUp).remove(0);
    assert_eq!(answer_raise(&mut state, &view, &next, why), 0);
}

/// Invariant: A raise a vault could not take for want of memory is sent again at the next press, and a retry that succeeds tells nothing and is not sent again.
/// Regression: The count was never sent again, so it was lost at the restart where `main` saved it before the Lock sealed (no retry of a short refusal).
/// Owner: app
#[test]
fn a_raise_short_of_memory_is_sent_again_until_it_succeeds() {
    let (view, id) = vault_view_id(0);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let sent = raised_by(&mut state, &view, Press::LabelUp).remove(0);
    let short = Some((id, Unraised::Short(64)));
    assert_eq!(answer_raise(&mut state, &view, &sent, short), 1);
    let again = raised_by(&mut state, &view, Press::Record);
    assert_eq!(again, vec![sent.clone()]);
    assert_eq!(answer_raise(&mut state, &view, &sent, short), 0);
    assert_eq!(
        raised_by(&mut state, &view, Press::Record),
        vec![sent.clone()]
    );
    assert_eq!(answer_raise(&mut state, &view, &sent, None), 0);
    assert!(raised_by(&mut state, &view, Press::Record).is_empty());
}

/// Invariant: A raise a vault could not take for want of memory is sent again at a worker's answer too (a file written, memory asked), not only at a press, and not at the answer to a raise.
/// Regression: A count waiting for memory was sent only at the next press or storage notice, so a Lock that came after a worker's answer sealed without it.
/// Owner: app
#[test]
fn a_waiting_raise_is_sent_again_at_a_workers_answer() {
    let (view, id) = vault_view_id(0);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let sent = raised_by(&mut state, &view, Press::LabelUp).remove(0);
    answer_raise(&mut state, &view, &sent, Some((id, Unraised::Short(64))));
    let sent_by = |state: &mut crate::State, m: Own| -> Vec<WalletPolicy> {
        let cx = view.ctx();
        seen(Silent::update(state, FlowMsg::Own(m), &cx))
            .changes
            .into_iter()
            .filter_map(|c| match changed(c).0 {
                AnyChange::Vaults(VaultChange::RaiseLabels(raise)) => Some(raise.policy),
                _ => None,
            })
            .collect()
    };
    let written = Own::Written(faraday_port::Text::of("a.txt"), false);
    assert_eq!(sent_by(&mut state, written), vec![sent.clone()]);
    // The answer to the raise itself sends nothing: a refusal that holds would loop.
    let again = Own::Raised(
        Box::new(sent.clone()),
        Err(LabelsRefusal::NotAll(vec![NotRaised {
            vault: id,
            why: Unraised::Short(64),
        }])),
    );
    assert!(sent_by(&mut state, again).is_empty());
    answer_raise(&mut state, &view, &sent, None);
    assert!(sent_by(&mut state, Own::Memory(64, None)).is_empty());
}

/// Invariant: Each record's raise refused for want of memory waits and is sent again on its own, and one record's raise taken leaves the other's waiting, so two keys' labels are both saved once memory comes.
/// Regression: One waiting raise was kept for all records, so an answer for the second key replaced or dropped the first's (one `pending` for every record).
/// Owner: app
#[test]
fn raises_short_of_memory_wait_for_each_record() {
    let mut seeds = test_seeds().into_iter();
    let (store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let view = TestView::device()
        .with_key(seeds.next().expect("a seed"))
        .with_key(seeds.next().expect("a seed"))
        .with_vaults(Box::new(Shelf(store, id)));
    let second = view
        .ctx()
        .view
        .session
        .keys()
        .info(1)
        .expect("a key")
        .fingerprint;
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let a = raised_by(&mut state, &view, Press::LabelUp).remove(0);
    let short = Some((id, Unraised::Short(64)));
    answer_raise(&mut state, &view, &a, short);
    pick(&mut state, &view, Press::Key(second));
    let sent = raised_by(&mut state, &view, Press::LabelUp);
    assert_eq!(sent.len(), 2);
    let b = sent
        .iter()
        .find(|p| **p != a)
        .expect("the second key's")
        .clone();
    answer_raise(&mut state, &view, &b, short);
    answer_raise(&mut state, &view, &a, short);
    let again = raised_by(&mut state, &view, Press::Record);
    assert_eq!(again.len(), 2);
    assert!(again.contains(&a) && again.contains(&b));
    answer_raise(&mut state, &view, &a, None);
    assert_eq!(raised_by(&mut state, &view, Press::Record), vec![b.clone()]);
    answer_raise(&mut state, &view, &b, None);
    assert!(raised_by(&mut state, &view, Press::Record).is_empty());
}

/// Invariant: A scan key's Save the vault refuses says why in the words the vault gives everywhere: a full vault that it holds no more, and a vault that holds the key, by its name, that it already holds it; neither says no vault is open.
/// Regression: Every refusal of the vault's Put toasted "No vault is open" (the live `Own::Put` path drew it for a full vault), so a full vault or a key already held read as a vault never opened.
/// Owner: app
#[test]
fn a_scan_key_save_the_vault_refuses_says_why_in_the_vaults_words() {
    use faraday_kernel::vaults::PutRefusal;
    use faraday_strings::EN;
    let view = vault_view(0);
    let mut state = started(&view);
    let cx = view.ctx();
    let said = |why: PutRefusal| {
        faraday_app_test::with_show(|show| {
            match crate::update::put_refused(why, &cx.view).words(show) {
                faraday_kernel::Line::Fixed(t) => t.to_owned(),
                faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
            }
        })
    };
    assert_eq!(said(PutRefusal::NoRoom), EN.vaults_slot_too_small);
    assert_eq!(
        said(PutRefusal::Holds),
        faraday_port::Text::fill(EN.vault_holds_key, &[&faraday_port::Text::of("Test vault")])
            .as_str()
    );
    assert_eq!(said(PutRefusal::Unwritable), EN.vaults_cannot_write);
    assert_eq!(
        said(PutRefusal::Short(300)),
        faraday_port::Text::fill(EN.vault_error_memory, &[&faraday_port::Text::num(300)]).as_str()
    );
    assert_eq!(said(PutRefusal::NoVault), EN.vault_no_vault_is_open);
    let fp = first_fp(&view);
    let fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Put(fp, Err(PutRefusal::NoRoom))),
        &cx,
    ));
    assert_eq!(fx.notes.len(), 1, "the refusal is toasted");
    let drawn = faraday_app_test::with_show(|show| match fx.notes[0].words(show) {
        faraday_kernel::Line::Fixed(t) => t.to_owned(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
    });
    assert_eq!(drawn, EN.vaults_slot_too_small);
}

/// Invariant: A scan key the vault refuses for want of memory names both figures: Silent asks what this computer has free, then toasts what the record needs and what is free, in MiB.
/// Regression: The toast said only "Memory is short", with neither the need nor the free figure, so the person could not tell how much to free.
/// Owner: app
#[test]
fn a_put_refused_for_memory_names_the_need_and_the_free_figure() {
    use faraday_kernel::vaults::PutRefusal;
    use faraday_strings::EN;
    let view = vault_view(0);
    let mut state = started(&view);
    let cx = view.ctx();
    let fp = first_fp(&view);
    let mut fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Put(fp, Err(PutRefusal::Short(300)))),
        &cx,
    ));
    assert!(fx.notes.is_empty(), "the toast waits for the free figure");
    assert_eq!(fx.asks.len(), 1, "what is free is asked");
    let ask = fx.asks.remove(0);
    let msg = faraday_app_test::answer(ask, faraday_port::Answer::Memory(Some(200)));
    let fx = seen(Silent::update(&mut state, msg, &cx));
    assert_eq!(
        fx.notes.len(),
        1,
        "the refusal is toasted once the figure is in"
    );
    let drawn = faraday_app_test::with_show(|show| match fx.notes[0].words(show) {
        faraday_kernel::Line::Fixed(t) => t.to_owned(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
    });
    let mib = |n: u64| faraday_port::Text::fill(EN.vaults_mib, &[&faraday_port::Text::num(n)]);
    assert_eq!(
        drawn,
        faraday_port::Text::fill(EN.vaults_needs_this_computer, &[&mib(300), &mib(200)]).as_str()
    );
}

/// The raises the page sends when it is told `notice`.
fn raised_at(
    state: &mut crate::State,
    view: &TestView,
    notice: &faraday_kernel::Notice<'_>,
) -> Vec<WalletPolicy> {
    let cx = view.ctx();
    seen(<Silent as Feature>::notice(state, notice, &cx))
        .changes
        .into_iter()
        .filter_map(|c| match changed(c).0 {
            AnyChange::Vaults(VaultChange::RaiseLabels(raise)) => Some(raise.policy),
            _ => None,
        })
        .collect()
}

/// Invariant: A label count a vault refuses while it is being sealed is told once, in the words "The vault is being sealed", waits, and is sent again when the seal stops with the vault still open and at the next press, until a raise is taken.
/// Regression: A count refused while a vault was being sealed was neither told nor sent again, so the label was given again after a restart.
/// Owner: app
#[test]
fn a_count_refused_while_the_vault_seals_is_told_and_sent_again() {
    use faraday_strings::EN;
    let (view, id) = vault_view_id(0);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let sent = raised_by(&mut state, &view, Press::LabelUp).remove(0);
    let cx = view.ctx();
    let sealing = || {
        Err(LabelsRefusal::NotAll(vec![NotRaised {
            vault: id,
            why: Unraised::Sealing,
        }]))
    };
    let fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Raised(Box::new(sent.clone()), sealing())),
        &cx,
    ));
    assert_eq!(fx.notes.len(), 1, "the refusal is told");
    let drawn = faraday_app_test::with_show(|show| match fx.notes[0].words(show) {
        faraday_kernel::Line::Fixed(t) => t.to_owned(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
    });
    assert!(drawn.contains(EN.vault_save_sealing), "{drawn}");
    // The seal stops at a lock, the vault still open: the count is sent again.
    let stopped = raised_at(&mut state, &view, &faraday_kernel::Notice::LockStopped);
    assert_eq!(stopped, vec![sent.clone()]);
    // Refused again while it seals, it is not told twice, and waits for the next press.
    assert_eq!(
        answer_raise(&mut state, &view, &sent, Some((id, Unraised::Sealing))),
        0
    );
    assert_eq!(
        raised_by(&mut state, &view, Press::Record),
        vec![sent.clone()]
    );
    assert_eq!(answer_raise(&mut state, &view, &sent, None), 0);
    assert!(raised_at(&mut state, &view, &faraday_kernel::Notice::LockStopped).is_empty());
    assert!(raised_by(&mut state, &view, Press::Record).is_empty());
}

/// Invariant: A count that waits is no longer sent once no open vault holds its record (the vault that refused it closed); a vault that opens later is raised as any other.
/// Regression: A waiting count was sent again at every press for as long as the session lasted after its vault closed.
/// Owner: app
#[test]
fn a_waiting_count_ends_when_no_open_vault_holds_its_record() {
    let (view, id) = vault_view_id(0);
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let sent = raised_by(&mut state, &view, Press::LabelUp).remove(0);
    answer_raise(&mut state, &view, &sent, Some((id, Unraised::Sealing)));
    assert_eq!(
        raised_by(&mut state, &view, Press::Record),
        vec![sent.clone()]
    );
    let cx = view.ctx();
    let _ = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Raised(
            Box::new(sent.clone()),
            Err(LabelsRefusal::NoVault),
        )),
        &cx,
    ));
    assert!(raised_by(&mut state, &view, Press::Record).is_empty());
}

/// Invariant: A label handed out past the count of the session's own wallet of the key raises that wallet's count in the session to it, telling nothing; a label at or under the count raises nothing.
/// Regression: The session's silent payments wallet kept the count it came with, so what the session held of it (and wrote from it) gave its labels again.
/// Owner: app
#[test]
fn a_label_handed_out_raises_the_session_wallets_own_count() {
    let view = seed_view().with_silent_wallet(handed_three());
    let mut state = started(&view);
    pick(&mut state, &view, Press::Key(first_fp(&view)));
    let cx = view.ctx();
    let added = |fx: faraday_app_test::Seen<crate::Msg, crate::Out>| -> Vec<u32> {
        fx.changes
            .into_iter()
            .filter_map(|c| match changed(c).0 {
                AnyChange::Session(session::Change::AddWallet(add)) => {
                    add.policy.silent().map(|w| w.labels)
                }
                _ => None,
            })
            .collect()
    };
    let fx = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::LabelUp)),
        &cx,
    ));
    assert_eq!(state.inner().label, 4);
    assert_eq!(added(fx), vec![4], "the session's wallet is raised to 4");
    let answer = seen(Silent::update(&mut state, FlowMsg::Own(Own::Counted), &cx));
    assert!(answer.notes.is_empty(), "the raise tells nothing");
    let down = seen(Silent::update(
        &mut state,
        FlowMsg::Own(Own::Press(Press::LabelDown)),
        &cx,
    ));
    assert!(added(down).is_empty());
}
