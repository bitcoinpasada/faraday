//! Spend's rules: what opens as a spend, what a collected file is refused for, what finishing
//! needs, when Review is owed again, and what a lock or a leave does to the spend and its round.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, Ctx, Notice, StepFlow};
use faraday_port::bytes::Bytes;
use faraday_psbt::MusigSession;
use faraday_strings::EN;
use faraday_testkit::{kits, spend, unsigned};

use crate::{Cause, Own, Press, Problem, Spend};

fn offered(cx: &Ctx<'_>, bytes: Vec<u8>) -> Spend {
    offered_as(cx, "spend.psbt", bytes)
}

fn offered_as(cx: &Ctx<'_>, name: &str, bytes: Vec<u8>) -> Spend {
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of(name),
            bytes: Bytes::new(bytes),
        },
        cx,
    );
    s
}

/// Invariant: A file that is no PSBT opens no spend, and the reason said is "not a PSBT".
/// Regression: A garbled file is opened as a spend with an empty transaction and offered for signing.
/// Owner: app
#[test]
fn a_file_that_is_no_psbt_opens_no_spend() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let s = offered(&cx, b"not a psbt".to_vec());
    assert!(s.open().is_none());
    assert_eq!(
        Spend::why_not(&cx, b"not a psbt"),
        crate::NotOpened::NotAPsbt
    );
}

/// Invariant: No PSBT of BIP-375's vectors, valid or invalid, opens as a spend, and each valid one is refused as a silent payment's.
/// Regression: Spend opens a silent payment's PSBT, its silent payment output reviewed as a plain script and signed without the ECDH shares the sender needs, or says "not a PSBT" of one.
/// Owner: app
#[test]
fn no_bip375_psbt_opens_and_a_valid_one_is_refused_as_a_silent_payments() {
    let file: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../tools/vectors/bip375/bip375_test_vectors.json"
    ))
    .unwrap();
    let tv = TestView::device();
    let cx = tv.ctx();
    for kind in ["invalid", "valid"] {
        for entry in file[kind].as_array().expect("entries") {
            let what = entry["description"].as_str().unwrap();
            let bytes = entry["psbt"].as_str().unwrap().as_bytes();
            assert!(
                crate::read_psbt_kept(&cx, bytes).is_none(),
                "opened: {kind}: {what}"
            );
            if kind == "valid" {
                assert_eq!(
                    Spend::why_not(&cx, bytes),
                    crate::NotOpened::SilentPayments,
                    "{what}"
                );
            }
        }
    }
}

/// Invariant: A version 0 PSBT carrying one BIP-375 field (global 0x07, input 0x1d or output 0x09, which version 0 holds only among its unknown fields) opens no spend and is refused as a silent payment's, each field alone.
/// Regression: Spend's version 0 refusal of silent payment fields is removed or narrowed to one kind of field, so a version 0 file carrying BIP-375 fields opens, and signs without the ECDH shares the sender needs.
/// Owner: app
#[test]
fn a_version_0_psbt_with_a_bip375_field_opens_no_spend() {
    use faraday_psbt::bitcoin::psbt::raw::Key;
    let file: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../tools/vectors/bip375/bip375_test_vectors.json"
    ))
    .unwrap();
    let tv = TestView::device();
    let cx = tv.ctx();
    // A valid vector's transaction as version 0, which leaves the version 2 silent fields out.
    let plain = file["valid"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|e| {
            faraday_psbt::v2::PsbtV2::parse_base64(cx.compute, e["psbt"].as_str().unwrap())
                .ok()?
                .to_v0(cx.compute)
                .ok()
        })
        .expect("a valid vector with a script on every output");
    assert!(crate::read_psbt_kept(&cx, &plain.to_bytes()).is_some());
    for (field, kind) in [("global", 0x07u8), ("input", 0x1d), ("output", 0x09)] {
        let mut p = plain.clone();
        let key = Key {
            type_value: kind,
            key: vec![],
        };
        let inner = p.inner_mut();
        match field {
            "global" => inner.unknown.insert(key, vec![0]),
            "input" => inner.inputs[0].unknown.insert(key, vec![0]),
            _ => inner.outputs[0].unknown.insert(key, vec![0]),
        };
        let bytes = p.to_bytes();
        assert!(crate::read_psbt_kept(&cx, &bytes).is_none(), "{field}");
        assert_eq!(
            Spend::why_not(&cx, &bytes),
            crate::NotOpened::SilentPayments,
            "{field}"
        );
    }
}

/// Invariant: A PSBT opens as a spend with Review owed, and its wallet step done.
/// Regression: A spend opens already reviewed, so its signed file could go out without Review.
/// Owner: app
#[test]
fn a_psbt_opens_with_review_owed() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let s = offered(&cx, unsigned(&kits()[0]).expect("a spend"));
    let open = s.open().expect("opened");
    assert!(open.work.review_owed().is_some());
    assert!(!open.work.reviewed_now());
}

/// Invariant: Review is owed again once the PSBT changes after it was gone through.
/// Regression: A Collect changes the PSBT after Review and the spend goes on reviewed, so signatures of a file nobody read reach the Outbox.
/// Owner: app
#[test]
fn review_is_owed_again_after_the_psbt_changes() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let (unsigned, cosigned) = spend().expect("the savings spend");
    let mut s = offered(&cx, unsigned);
    let open = s.open.as_mut().expect("opened");
    open.work.mark_reviewed();
    assert!(open.work.reviewed_now());
    let (other, _) = faraday_psbt::Psbt::parse_bytes(cx.compute, &cosigned)
        .map(|p| (p, ()))
        .expect("a PSBT");
    let original = std::mem::replace(&mut open.work.spend.psbt, other);
    // The comparison alone: the PSBT is not the one Review was gone through for.
    assert!(!open.work.reviewed_now());
    // The lapse alone: what Review vouched for is dropped, so the first PSBT back is not vouched
    // for either.
    open.work.review_lapse();
    assert!(open.work.reviewed.is_none());
    open.work.spend.psbt = original;
    assert!(!open.work.reviewed_now());
    assert!(open.work.review_owed().is_some());
}

/// Invariant: A file for another transaction is refused and the spend stays as it was.
/// Regression: Another transaction's PSBT is merged and its signatures read as this transaction's.
/// Owner: app
#[test]
fn a_file_for_another_transaction_is_refused() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let kits = kits();
    let mut s = offered(&cx, unsigned(&kits[0]).expect("a spend"));
    let other = unsigned(&kits[1]).expect("another spend");
    let _ = s.own(
        Own::Collect {
            name: faraday_port::Text::of("other.psbt"),
            bytes: Bytes::new(other),
        },
        &cx,
    );
    let open = s.open().expect("opened");
    assert_eq!(
        open.work.error,
        Some(Problem::Refused(Cause::OtherTransaction(
            "other.psbt".into()
        )))
    );
    assert!(
        open.work
            .error
            .as_ref()
            .is_some_and(|e| e.words(&EN).contains("other.psbt"))
    );
    assert!(open.work.spend.collected.is_empty());
}

/// Invariant: A spend with no signature is not finished, and says it lacks signatures.
/// Regression: Finish makes a transaction of a PSBT that carries too few signatures.
/// Owner: app
#[test]
fn an_unsigned_spend_is_not_finished() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = offered(&cx, unsigned(&kits()[0]).expect("a spend"));
    let open = s.open.as_mut().expect("opened");
    let why = open.work.spend.finish().expect_err("not finished");
    assert_eq!(why, Cause::NotEnoughSignatures);
    assert_eq!(why.words(&EN).as_str(), EN.wallet_not_enough_signatures);
    assert!(open.work.spend.finished.is_none());
}

/// Invariant: Leaving the page keeps the spend and its MuSig2 round; a lock drops both and nothing is held after it.
/// Regression: The round's secret nonces outlive a lock in the spend's state, or the page left drops a round that is never made again.
/// Owner: app
#[test]
fn a_lock_drops_the_spend_and_its_round_but_leaving_keeps_them() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = offered(&cx, unsigned(&kits()[0]).expect("a spend"));
    let psbt = s.open().expect("opened").work.spend.psbt.clone();
    let txid = psbt.unsigned_tx().compute_txid();
    let open = s.open.as_mut().expect("opened");
    assert!(open.keep_round(&psbt, Some(MusigSession::new(txid, &[7; 32]))));
    let _ = StepFlow::notice(&mut s, &Notice::Left, &cx);
    assert!(s.open().is_some_and(|o| o.round_held()));
    assert!(s.holds().typed);
    s.at_lock();
    assert!(s.open().is_none());
    assert!(!s.holds().any());
}

/// Invariant: A signing's answer under another ticket than the one asked is dropped and leaves the spend as it was.
/// Regression: A stale answer replaces the PSBT or the round of a spend that moved on.
/// Owner: app
#[test]
fn an_answer_under_another_ticket_is_dropped() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = offered(&cx, unsigned(&kits()[0]).expect("a spend"));
    let psbt = s.open().expect("opened").work.spend.psbt.clone();
    let stale = s.signing.begin();
    let live = s.signing.begin();
    s.pending = Some(crate::state::Pending {
        ticket: live,
        from: psbt.clone(),
    });
    let _ = s.own(
        Own::Signed {
            ticket: stale,
            done: Ok(faraday_kernel::session::Signed {
                psbt: Bytes::new(psbt.to_bytes()),
                round: Some(MusigSession::new(
                    psbt.unsigned_tx().compute_txid(),
                    &[1; 32],
                )),
                signing: faraday_psbt::SignResult {
                    signed_inputs: Vec::new(),
                    nonces_shared: 0,
                    nonces_written: Vec::new(),
                    complete: false,
                },
            }),
        },
        &cx,
    );
    assert!(s.pending.is_some() && s.signing.live());
    assert!(!s.open().is_some_and(|o| o.round_held()));
}

/// Invariant: A miniscript wallet whose only way to spend needs two seeds asks for two signatures, not one.
/// Regression: `needed` returns 1 for a miniscript wallet, so a spend counts as signed with one of two required seeds.
/// Owner: app
#[test]
fn a_miniscript_wallet_needs_the_seeds_of_its_fewest_way() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let kits = kits();
    let inheritance = kits
        .iter()
        .find(|k| k.id == "inheritance")
        .expect("the kit");
    let both = inheritance
        .descriptor
        .replacen("or_d(pk(", "and_v(v:pk(", 1);
    let policy = faraday_bip::policy::WalletPolicy::parse_any(cx.compute, &both).expect("parses");
    assert_eq!(crate::needed(&policy), 2);
    let policy = faraday_bip::policy::WalletPolicy::parse_any(cx.compute, &inheritance.descriptor)
        .expect("parses");
    assert_eq!(crate::needed(&policy), 1);
}

/// Invariant: A way of a wallet with a relative wait is open to a transaction only when its first input's sequence counts blocks and has reached the wait.
/// Regression: A spend whose input sequence is final or too low is shown as able to take the waiting way, and the person signs a transaction no node relays.
/// Owner: app
#[test]
fn a_way_with_a_wait_is_open_only_to_a_sequence_that_reaches_it() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let kits = kits();
    let inheritance = kits
        .iter()
        .find(|k| k.id == "inheritance")
        .expect("the kit");
    let bytes = unsigned(inheritance).expect("a spend");
    let ways_at = |sequence: u32| {
        let (psbt, _) = faraday_psbt::Psbt::parse_bytes(cx.compute, &bytes)
            .map(|p| (p, ()))
            .expect("a PSBT");
        let mut inner = psbt.into_inner();
        inner.unsigned_tx.input[0].sequence = faraday_bip::bitcoin::Sequence(sequence);
        let held = crate::held::Held::of(&cx);
        let policy =
            faraday_bip::policy::WalletPolicy::parse_any(cx.compute, &inheritance.descriptor)
                .expect("parses");
        crate::paths::paths(&held, &policy, &faraday_psbt::Psbt::from(inner))
            .into_iter()
            .map(|p| (p.locks.is_empty(), p.sequence_ok))
            .collect::<Vec<_>>()
    };
    // The way with no wait is always open; the waiting one counts blocks of its sequence.
    let open = |ways: &[(bool, bool)]| ways.iter().filter(|(_, ok)| *ok).count();
    assert_eq!(open(&ways_at(0xffff_ffff)), 1);
    assert_eq!(open(&ways_at(52_559)), 1);
    assert_eq!(open(&ways_at(52_560)), 2);
    assert_eq!(open(&ways_at(52_560 | 1 << 22)), 1);
}

/// What the effects of an update put in the Outbox: each file's name and bytes, and whether it was held as a secret.
fn put_in_outbox(fx: faraday_kernel::FlowFx<Spend>) -> Vec<(String, Vec<u8>, bool)> {
    use faraday_kernel::shared::AnyChange;
    use faraday_kernel::shared::session::Change;
    faraday_app_test::seen(fx)
        .changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Session(Change::PutOutbox(put)) => Some((
                String::from(put.name.as_str()),
                put.bytes.expose().to_vec(),
                !put.secret.is_none(),
            )),
            _ => None,
        })
        .collect()
}

/// Invariant: The signed PSBT goes to the Outbox under its source's name with `-signed` only once Review is gone through, and as a file anyone may take, never as a secret.
/// Regression: A press on "to the Outbox" before Review puts a signature set nobody read in the files for the stick.
/// Owner: app
#[test]
fn the_signed_file_goes_to_the_outbox_only_after_review() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let (_, cosigned) = spend().expect("the savings spend");
    let mut s = offered_as(&cx, "pay-unsigned.psbt", cosigned);
    let fx = s.own(Own::Press(Press::SignedToOutbox), &cx);
    assert!(put_in_outbox(fx).is_empty());
    s.open.as_mut().expect("opened").work.mark_reviewed();
    let fx = s.own(Own::Press(Press::SignedToOutbox), &cx);
    let put = put_in_outbox(fx);
    let [(name, bytes, secret)] = put.as_slice() else {
        panic!("one file expected, got {}", put.len());
    };
    assert_eq!(name, "pay-signed.psbt");
    assert_eq!(*bytes, s.open().expect("opened").work.spend.psbt.to_bytes());
    assert!(!secret);
}

/// Invariant: A finished, reviewed spend puts its signed PSBT and its transaction in the Outbox once each, and a nonce hold takes them back so that lifting it puts them again.
/// Regression: Finish puts the files again at every refresh, or a held spend keeps the transaction in the Outbox where it can be written to a stick.
/// Owner: app
#[test]
fn a_finished_spend_puts_each_file_once_and_a_nonce_hold_takes_them_back() {
    let tv = TestView::device().with_wallet(kits()[0].clone());
    let cx2 = tv.ctx();
    let (_, cosigned) = spend().expect("the savings spend");
    let mut s = offered_as(&cx2, "pay-unsigned.psbt", cosigned);
    let o = s.open.as_mut().expect("opened");
    // Whether this transaction is complete with the keys of the test session is its own matter:
    // the rule is on the files of a spend that is.
    o.work.spend.finished = Some(faraday_bip::bitcoin::Transaction {
        version: faraday_bip::bitcoin::transaction::Version::TWO,
        lock_time: faraday_bip::bitcoin::absolute::LockTime::ZERO,
        input: Vec::new(),
        output: Vec::new(),
    });
    o.work.mark_reviewed();
    let mut names = Vec::new();
    let fx = faraday_app_test::seen(s.own(Own::NonceHold(false), &cx2));
    for (n, change) in fx.changes.into_iter().enumerate() {
        use faraday_kernel::shared::AnyChange;
        use faraday_kernel::shared::session::{Change, Done};
        let (any, reply) = faraday_app_test::changed(change);
        let AnyChange::Session(Change::PutOutbox(put)) = any else {
            panic!("a put in the Outbox expected");
        };
        names.push(String::from(put.name.as_str()));
        let (msg, _) = reply(faraday_kernel::shared::Done::Session(Done::PutOutbox(Ok(
            faraday_kernel::FileId::minted(n as u32),
        ))));
        if let faraday_kernel::FlowMsg::Own(own) = msg {
            let _ = s.own(own, &cx2);
        }
    }
    assert_eq!(names, ["pay-signed.psbt", "pay-final.txn"]);
    assert!(put_in_outbox(s.own(Own::NonceHold(false), &cx2)).is_empty());
    let o = s.open.as_mut().expect("opened");
    let (taken_back, lifted) = o.work.apply_nonce_hold(true);
    assert!(!lifted);
    assert!(o.work.spend.finished.is_none());
    let back: Vec<&str> = taken_back.iter().map(|t| t.as_str()).collect();
    assert_eq!(back, ["pay-signed.psbt", "pay-final.txn"]);
}

/// Invariant: A file goes beside a different file of its name under the first free name, in letters of either case, and over none.
/// Regression: A second spend's signed PSBT replaces the first one's still waiting in the Outbox.
/// Owner: app
#[test]
fn a_file_of_a_taken_name_goes_beside_it() {
    use faraday_kernel::FileId;
    use faraday_kernel::session::{FileKind, FileView};
    let file = |n: u32, name: &str| FileView {
        id: FileId::minted(n),
        name: faraday_port::Text::of(name),
        kind: FileKind::Psbt,
        secret: false,
    };
    let waiting = [file(0, "Pay-signed.psbt"), file(1, "pay-signed-2.psbt")];
    assert_eq!(
        crate::outbox::free_name(&waiting, "pay-signed.psbt"),
        "pay-signed-3.psbt"
    );
    assert_eq!(
        crate::outbox::free_name(&waiting, "other.psbt"),
        "other.psbt"
    );
}

/// Invariant: The register sheet opens only where the PSBT carries the wallet it defines, offers the file's name in words as the wallet's name, and takes typed characters only once its field is pressed.
/// Regression: A press on Register opens a sheet with nothing to register, or a key typed before the field was pressed changes the name.
/// Owner: app
#[test]
fn the_register_sheet_opens_only_for_an_offer_and_types_into_its_field() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = offered_as(
        &cx,
        "savings-unsigned.psbt",
        unsigned(&kits()[0]).expect("a spend"),
    );
    // This PSBT carries no cosigner keys to register.
    let _ = s.own(Own::Press(Press::RegisterOpen), &cx);
    assert!(s.open().expect("opened").work.register.is_none());
    // The sheet as an offer would open it.
    let ask = crate::RegisterAsk::new("savings-unsigned.psbt");
    assert_eq!(ask.name, "Savings Unsigned");
    let mut ask = ask;
    assert!(!ask.key(faraday_port::event::Key::Char('x')));
    ask.typing = true;
    assert!(ask.key(faraday_port::event::Key::Char('x')));
    assert_eq!(ask.name, "Savings Unsignedx");
    assert!(ask.key(faraday_port::event::Key::Backspace));
    assert_eq!(ask.name, "Savings Unsigned");
}
