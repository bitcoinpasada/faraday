//! Signing through the session owner: when `Sign` is sent, what its refusals say and what a signed
//! answer leaves the spend showing.

use faraday_app_test::TestView;
use faraday_kernel::session::{NotSigned, SignRefusal, Signed};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::shared::session::Change;
use faraday_kernel::{Carried, Feature, FlowFx, FlowMsg, StepFlow, route};
use faraday_keys::Refusal as KeyRefusal;
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::{FlowPress, ShowFlow};
use faraday_psbt::{InputSignature, MusigSession, SigKind, SignResult, WarningKind};
use faraday_strings::EN;
use faraday_testkit::{kits, musig_unsigned, registrable, spend, test_seeds, unsigned};

use crate::review_tests::{at_review, drawn_lines, tweaked};
use crate::{Own, Press, Spend, State, Step};

/// The spend with Review gone through, as far as the steps before Sign, and Sign open.
pub(crate) fn reviewed(tv: &TestView, bytes: Vec<u8>) -> Spend {
    let mut s = at_review(tv, bytes);
    if let Some(o) = s.open.as_mut() {
        let w = &mut o.work;
        for step in w.steps.clone() {
            if step == Step::Sign {
                break;
            }
            w.done[step.index()] = true;
        }
        w.reviewed = Some(w.spend.psbt.clone());
    }
    assert!(StepFlow::open(&mut s, Step::Sign));
    s
}

/// A press of the card, which it must draw.
fn press(s: &mut Spend, tv: &TestView, p: Press) -> FlowFx<Spend> {
    let drawn = tv.showing(|view, show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(s, view, show).0 {
            let offered = match block {
                Block::Buttons(list) => list.into_iter().map(|b| b.offered).collect(),
                Block::Hold(h) => vec![h.offered],
                _ => Vec::new(),
            };
            for o in offered {
                if let Offered::Yes(FlowPress::Own(p)) | Offered::Refused(FlowPress::Own(p), _) = o
                {
                    out.push(p);
                }
            }
        }
        out
    });
    assert!(drawn.contains(&p), "a press the screen does not draw");
    s.own(Own::Press(p), &tv.ctx())
}

/// Whether the card's Sign button is drawn offered (`Some(true)`) or off (`Some(false)`); `None`
/// where none is drawn.
fn sign_offered(s: &Spend, tv: &TestView) -> Option<bool> {
    tv.showing(|view, show| {
        ShowFlow::card(s, view, show)
            .0
            .into_iter()
            .find_map(|block| match block {
                Block::Buttons(list) => list.into_iter().find_map(|b| match b.offered {
                    Offered::Yes(FlowPress::Own(Press::SignHere)) => Some(true),
                    Offered::Refused(FlowPress::Own(Press::SignHere), _) => Some(false),
                    _ => None,
                }),
                _ => None,
            })
    })
}

/// The signings a press asked of the session.
fn signings(fx: FlowFx<Spend>) -> Vec<faraday_kernel::session::Sign> {
    faraday_app_test::seen(fx)
        .changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Session(Change::Sign(sign)) => Some(sign),
            _ => None,
        })
        .collect()
}

fn lost(s: &Spend, tv: &TestView) -> Vec<String> {
    of_kind(s, tv, "lost")
}

/// The refusal lines the card draws, in the error role under what they refuse.
fn refusals(s: &Spend, tv: &TestView) -> Vec<String> {
    of_kind(s, tv, "refused")
}

fn of_kind(s: &Spend, tv: &TestView, kind: &str) -> Vec<String> {
    drawn_lines(s, tv)
        .into_iter()
        .filter(|(k, _)| *k == kind)
        .map(|(_, t)| t)
        .collect()
}

/// Invariant: Sign here asks the session for nothing while Review is still owed.
/// Regression: Sign here is pressed on a spend nobody went through Review for, and the session signs a transaction the person never read (main 8b62a00c8).
/// Owner: app
#[test]
fn nothing_is_signed_while_review_is_owed() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let mut s = at_review(&tv, unsigned(&kits()[1]).expect("a spend"));
    assert!(StepFlow::open(&mut s, Step::Sign));
    let fx = press(&mut s, &tv, Press::SignHere);
    assert!(signings(fx).is_empty());
    assert!(s.pending.is_none());
}

/// Invariant: A Collect that added only a cosigner's signature after Review does not hold Sign, as `main`: the spend is reviewed again only where Continue says so.
/// Regression: Sign is refused with "finish step N first" after every Collect, so a MuSig2 spend's second round and a cosigned spend detour through Review for nothing (main df92da3a6).
/// Owner: app
#[test]
fn sign_goes_on_after_a_collect_that_added_only_signatures() {
    let (unsigned_bytes, cosigned) = spend().expect("the Savings spend");
    // The cosigner's copy is signed by test key 2: the key held here is another of Savings', which
    // still signs after it.
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let mut s = reviewed(&tv, unsigned_bytes);
    let before = s.open().expect("opened").work.spend.psbt.clone();
    let _ = s.own(
        Own::Collect {
            name: Text::of("cosigner.psbt"),
            bytes: Bytes::new(cosigned),
        },
        &tv.ctx(),
    );
    let o = s.open().expect("opened");
    assert_ne!(o.work.spend.psbt, before, "the file merged");
    assert!(
        o.work.review_owed().is_some(),
        "the PSBT is no longer the one reviewed"
    );
    assert!(StepFlow::open(&mut s, Step::Sign));
    assert_eq!(signings(press(&mut s, &tv, Press::SignHere)).len(), 1);
}

/// Invariant: A spend whose wallet is not loaded is still signed: the session signs by the keys it holds and sends no wallet.
/// Regression: Sign is refused with "no signing key" for want of a loaded wallet, a spend `main` signed.
/// Owner: app
#[test]
fn a_spend_with_no_loaded_wallet_is_asked_of_the_session() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = reviewed(&tv, unsigned(&kits()[1]).expect("a spend"));
    assert_eq!(signings(press(&mut s, &tv, Press::SignHere)).len(), 1);
}

/// Invariant: Sign here asks the session for nothing while a warning stands that stops signing with no way past, and says why.
/// Regression: A transaction whose wallet is not registered, or that nothing signs, is sent to the session to sign because Review was gone through before the warning came (main 6dd1e7b1f).
/// Owner: app
#[test]
fn nothing_is_signed_while_a_blocked_warning_stands() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = reviewed(&tv, registrable(&kits()[0]).expect("a spend"));
    let fx = press(&mut s, &tv, Press::SignHere);
    assert!(signings(fx).is_empty());
    assert!(lost(&s, &tv).contains(&EN.step_review_register.to_string()));
}

/// Invariant: A danger not held stops Sign here with the hold's words and its button is drawn off; once held, the button is offered and the session is asked to sign with exactly the kinds held.
/// Regression: A fee far above the amount is signed without the person holding past it, the hold is not told to the session and it refuses, or Sign with stays live while Review's stop holds (main 85b47d69f).
/// Owner: app
#[test]
fn a_danger_is_signed_only_once_held_and_the_session_is_told_which() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let bytes = tweaked(&unsigned(&kits()[1]).expect("a spend"), |p| {
        p.unsigned_tx.output[1].value = faraday_bip::bitcoin::Amount::from_sat(1_000_000);
    });
    let mut s = reviewed(&tv, bytes);
    assert_eq!(sign_offered(&s, &tv), Some(false), "Sign with is drawn off");
    let fx = press(&mut s, &tv, Press::SignHere);
    assert!(signings(fx).is_empty());
    assert!(refusals(&s, &tv).contains(&EN.step_review_hold_first.to_string()));
    assert!(StepFlow::open(&mut s, Step::Transaction));
    let _ = press(&mut s, &tv, Press::Hold);
    assert!(StepFlow::open(&mut s, Step::Sign));
    assert_eq!(
        sign_offered(&s, &tv),
        Some(true),
        "Sign with is offered once held"
    );
    let sent = signings(press(&mut s, &tv, Press::SignHere));
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0]
            .accepted
            .iter()
            .all(|k| matches!(k, WarningKind::HighFee { .. } | WarningKind::AbsurdFeeRate))
    );
    assert!(!sent[0].accepted.is_empty());
}

/// Invariant: Review over a fee a hold accepts draws the fee, its rate and its share of what is sent, the cases such a fee is for, and Hold to pay this fee; once held, none of them is drawn.
/// Regression: Review drew only "Hold to pay this fee first." as the hold's label, with no figure to hold the fee against and no word of when such a fee is meant, or the hold stayed up after it was held.
/// Owner: app
#[test]
fn the_fee_hold_says_the_fee_and_its_cases_and_goes_once_held() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let bytes = tweaked(&unsigned(&kits()[1]).expect("a spend"), |p| {
        p.unsigned_tx.output[1].value = faraday_bip::bitcoin::Amount::from_sat(1_000_000);
    });
    let mut s = at_review(&tv, bytes);
    let facts = {
        let i = &s.open().expect("opened").work.inspection;
        Text::fill(
            EN.step_fee_hold_facts,
            &[
                faraday_organisms::thousands(i.fee.to_sat()).as_str(),
                &i.fee_rate_sat_vb
                    .map(|r| format!("{r:.1}"))
                    .unwrap_or_default(),
                &i.fee_share_pct().expect("a share").to_string(),
            ],
        )
    };
    let lines = drawn_lines(&s, &tv);
    let at = |kind: &str, text: &str| lines.iter().position(|(k, t)| *k == kind && t == text);
    let facts_at = at("lost", facts.as_str()).expect("the fee's facts");
    let cases_at = at("plain", EN.step_fee_hold_cases).expect("the cases");
    let hold_at = at("hold", EN.step_fee_hold).expect("the hold");
    assert!(facts_at < cases_at && cases_at < hold_at);
    let _ = press(&mut s, &tv, Press::Hold);
    let held = drawn_lines(&s, &tv);
    assert!(!held.iter().any(|(k, _)| *k == "hold"));
    assert!(
        !held
            .iter()
            .any(|(_, t)| t == facts.as_str() || t == EN.step_fee_hold_cases)
    );
    assert!(!held.iter().any(|(_, t)| t == EN.step_review_hold_first));
}

/// Invariant: Review over a fee a hold accepts, of a transaction that sends nothing, draws the fee and its rate and leaves out the share it cannot work out, never a blank or a zero share, and Sign is held until the hold is made.
/// Regression: The hold's facts read "… sat/vB · % of what it sends" with the share blank when every output was 0 sat.
/// Owner: app
#[test]
fn the_fee_hold_of_a_transaction_that_sends_nothing_leaves_the_share_out() {
    use faraday_bip::bitcoin::{Amount, TxOut, opcodes::all::OP_RETURN, script};
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let bytes = tweaked(&unsigned(&kits()[1]).expect("a spend"), |p| {
        let nothing = TxOut {
            value: Amount::ZERO,
            script_pubkey: script::Builder::new().push_opcode(OP_RETURN).into_script(),
        };
        p.unsigned_tx.output = vec![nothing.clone(), nothing];
        p.outputs = vec![Default::default(), Default::default()];
    });
    let s = at_review(&tv, bytes.clone());
    let facts = {
        let i = &s.open().expect("opened").work.inspection;
        assert_eq!(i.fee_share_pct(), None, "nothing is sent");
        Text::fill(
            EN.step_fee_hold_facts_unshared,
            &[
                faraday_organisms::thousands(i.fee.to_sat()).as_str(),
                &format!("{:.1}", i.fee_rate_sat_vb.expect("a rate")),
            ],
        )
    };
    let lines = drawn_lines(&s, &tv);
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "lost" && t == facts.as_str()),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|(_, t)| t.contains('%')), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "hold" && t == EN.step_fee_hold)
    );
    let mut s = reviewed(&tv, bytes);
    assert!(signings(press(&mut s, &tv, Press::SignHere)).is_empty());
    assert!(refusals(&s, &tv).contains(&EN.step_review_hold_first.to_string()));
}

/// What the card says after the session refused with `why`, the round given back or not.
fn refused(
    why: impl FnOnce(faraday_bip::keys::Fingerprint) -> SignRefusal,
    with_round: bool,
) -> (Vec<String>, bool, String) {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let mut s = reviewed(&tv, unsigned(&kits()[1]).expect("a spend"));
    let sent = signings(press(&mut s, &tv, Press::SignHere));
    assert_eq!(
        sent.len(),
        1,
        "the signing is asked: {:?} {:?}",
        s.open().map(|o| o.work.error.clone()),
        s.open().map(|o| o.work.wallet)
    );
    let ticket = s.pending.as_ref().expect("a signing out").ticket;
    let cx = tv.ctx();
    let fp = cx.view.session.keys().key_refs(cx.compute)[0].fingerprint;
    let round = with_round.then(|| {
        MusigSession::new(
            s.open()
                .map(|o| o.work.spend.psbt.unsigned_tx().compute_txid())
                .expect("a spend"),
            &[1; 32],
        )
    });
    let _ = s.own(
        Own::Signed {
            ticket,
            done: Err(NotSigned {
                why: why(fp),
                round,
            }),
        },
        &cx,
    );
    let held = s.open().is_some_and(|o| o.round_held());
    (refusals(&s, &tv), held, fp.to_string())
}

/// Invariant: Each way the session refuses to sign is said in `main`'s words: the keys whose backup is owed, no key signing, no randomness, the keys' own refusal and the signing's own.
/// Regression: A refusal reaches the person as a blank or as the wrong line, so they cannot tell a backup owed from a missing key.
/// Owner: app
#[test]
fn each_refusal_of_the_session_is_worded() {
    let (said, _, fp) = refused(|fp| SignRefusal::BackupFirst(vec![fp]), false);
    assert!(said.contains(&Text::fill(EN.sign_here_backup_first, &[&fp]).to_string()));
    let (said, _, _) = refused(|_| SignRefusal::NoSigningKey, false);
    assert!(said.contains(&EN.wallet_no_signing_key.to_string()));
    let (said, _, _) = refused(|_| SignRefusal::NoRandomness, false);
    assert!(said.contains(&EN.no_randomness.to_string()));
    let (said, _, _) = refused(|_| SignRefusal::Keys(KeyRefusal::SigningUnavailable), false);
    assert!(said.contains(&EN.wallet_signing_unavailable.to_string()));
    let (said, _, _) = refused(|_| SignRefusal::Psbt(faraday_psbt::Error::NotPsbt), false);
    assert!(said.contains(&EN.psbt_error_not_psbt.to_string()));
    let (said, _, _) = refused(|_| SignRefusal::OtherAmounts, false);
    assert!(said.contains(&EN.sign_here_this_transaction.to_string()));
}

/// Invariant: A refusal that brings back a MuSig2 round with every nonce signed away ends it, as a signing does: the next pass opens a new round.
/// Regression: A refused signing keeps an emptied round, so the next pass signs on a round that has no nonce left to use.
/// Owner: app
#[test]
fn a_refusal_ends_a_round_that_is_spent() {
    let (_, held, _) = refused(|_| SignRefusal::NoSigningKey, true);
    assert!(!held);
}

/// Invariant: A signed answer moves the spend on from Sign, and the Sign card names the key that signed as signed with it.
/// Regression: The signing is applied but the spend still reads "not signed", or the keys of the answer are not the ones shown.
/// Owner: app
#[test]
fn a_signed_answer_shows_its_keys_as_signed_here() {
    let (unsigned_bytes, cosigned) = spend().expect("the Savings spend");
    let tv = TestView::demo()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    let cx = tv.ctx();
    let fp = cx.view.session.keys().key_refs(cx.compute)[0].fingerprint;
    let mut s = reviewed(&tv, unsigned_bytes);
    let sent = signings(press(&mut s, &tv, Press::SignHere));
    assert_eq!(sent.len(), 1);
    let ticket = s.pending.as_ref().expect("a signing out").ticket;
    let _ = s.own(
        Own::Signed {
            ticket,
            done: Ok(Signed {
                psbt: Bytes::new(cosigned),
                round: None,
                signing: SignResult {
                    signed_inputs: vec![InputSignature {
                        index: 0,
                        fingerprint: fp,
                        kind: SigKind::Ecdsa,
                        sig_bytes: Vec::new(),
                        verified: true,
                        deterministic_ok: true,
                        musig: None,
                    }],
                    nonces_shared: 0,
                    nonces_written: Vec::new(),
                    complete: false,
                },
            }),
        },
        &cx,
    );
    assert_ne!(s.at(), Step::Sign);
    // A key has signed: Back does not reach Review again, and the key does not sign twice.
    assert!(StepFlow::back_stop(&s).is_some());
    assert!(StepFlow::open(&mut s, Step::Sign));
    let said = Text::fill(EN.step_signed_keys, &[&fp.to_string()]);
    assert!(drawn_lines(&s, &tv).contains(&("good", said.as_str().to_string())));
}

/// How many files a press or answer asked the Outbox to take.
fn puts(fx: FlowFx<Spend>) -> usize {
    let mut n = 0;
    for c in faraday_app_test::seen(fx).changes {
        if let AnyChange::Session(Change::PutOutbox(_)) = faraday_app_test::changed(c).0 {
            n += 1;
        }
    }
    n
}

/// The answer of a signing that wrote nothing: the bytes sent, no key signed, no round.
fn answered_with_nothing(tv: &TestView, s: &mut Spend, bytes: Vec<u8>) -> FlowFx<Spend> {
    let ticket = s.pending.as_ref().expect("a signing out").ticket;
    s.own(
        Own::Signed {
            ticket,
            done: Ok(Signed {
                psbt: Bytes::new(bytes),
                round: None,
                signing: SignResult {
                    signed_inputs: Vec::new(),
                    nonces_shared: 0,
                    nonces_written: Vec::new(),
                    complete: false,
                },
            }),
        },
        &tv.ctx(),
    )
}

/// Invariant: A signing that changed nothing in the PSBT and signed nothing puts no part file in the Outbox.
/// Regression: Every signing answer plans a part file, so a pass that wrote nothing leaves "-part.psbt" holding the PSBT as it came.
/// Owner: app
#[test]
fn a_signing_that_changed_nothing_puts_no_part_file() {
    let (unsigned_bytes, _) = spend().expect("the Savings spend");
    let tv = TestView::demo()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    let mut s = reviewed(&tv, unsigned_bytes.clone());
    assert_eq!(signings(press(&mut s, &tv, Press::SignHere)).len(), 1);
    let fx = answered_with_nothing(&tv, &mut s, unsigned_bytes);
    assert_eq!(puts(fx), 0);
}

/// Invariant: A signing that drew no nonce and wrote no signature does not open a round, though the spend is a MuSig2 one: the pass is a signing that was done before, and Sign is done.
/// Regression: A MuSig2 pass the answer says carries no round is read as one that opens a round, so Sign is never marked done and the spend is sent back to Nonces for good.
/// Owner: app
#[test]
fn a_musig_pass_that_returns_no_round_is_not_a_pass_of_nonces() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_key(test_seeds()[1])
        .with_key(test_seeds()[2])
        .with_seeded()
        .with_loaded_wallet(faraday_testkit::TestWallet {
            id: "musig",
            name: "MuSig2",
            descriptor: faraday_testkit::musig_policy()
                .expect("the MuSig2 policy")
                .to_descriptor_checksummed()
                .to_string(),
            cosigner: None,
            fee: 1_000,
        });
    let bytes = musig_unsigned().expect("a MuSig2 spend");
    let mut s = reviewed(&tv, bytes.clone());
    assert!(
        s.open()
            .is_some_and(|o| crate::kind::opens_round(&o.work.inspection)),
        "a spend that opens a round"
    );
    let sent = signings(press(&mut s, &tv, Press::SignHere));
    assert_eq!(
        sent.len(),
        1,
        "{:?}",
        s.open().map(|o| o.work.error.clone())
    );
    let _ = answered_with_nothing(&tv, &mut s, bytes);
    assert_ne!(StepFlow::at(&s), Step::Nonces);
}

/// The notes of amounts a press or an answer sent to the vaults.
fn notes(fx: FlowFx<Spend>) -> Vec<faraday_kernel::vaults::NoteAmounts> {
    faraday_app_test::seen(fx)
        .changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Vaults(faraday_kernel::shared::vaults::Change::NoteAmounts(n)) => Some(n),
            _ => None,
        })
        .collect()
}

/// Invariant: A signing that wrote signatures notes once what the transaction stated: the hash of its unsigned form and each input's amount; a pass of nonces alone notes nothing.
/// Regression: Spend never sends the note, so the session's refusal of the same transaction with other amounts never has a transaction to refuse, or a pass of nonces notes a transaction nothing signed.
/// Owner: app
#[test]
fn a_signing_notes_what_it_stated_and_a_pass_of_nonces_notes_nothing() {
    use faraday_bip::bitcoin::consensus::serialize;
    use faraday_bip::bitcoin::hashes::{Hash, sha256};
    let (unsigned_bytes, cosigned) = spend().expect("the Savings spend");
    let tv = TestView::demo()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    let cx = tv.ctx();
    let fp = cx.view.session.keys().key_refs(cx.compute)[0].fingerprint;
    let mut s = reviewed(&tv, unsigned_bytes);
    assert_eq!(signings(press(&mut s, &tv, Press::SignHere)).len(), 1);
    let sent = s.open().expect("a spend").work.spend.psbt.clone();
    let ticket = s.pending.as_ref().expect("a signing out").ticket;
    let fx = s.own(
        Own::Signed {
            ticket,
            done: Ok(Signed {
                psbt: Bytes::new(cosigned),
                round: None,
                signing: SignResult {
                    signed_inputs: vec![InputSignature {
                        index: 0,
                        fingerprint: fp,
                        kind: SigKind::Ecdsa,
                        sig_bytes: Vec::new(),
                        verified: true,
                        deterministic_ok: true,
                        musig: None,
                    }],
                    nonces_shared: 0,
                    nonces_written: Vec::new(),
                    complete: false,
                },
            }),
        },
        &cx,
    );
    let sent_notes = notes(fx);
    assert_eq!(sent_notes.len(), 1);
    let inner = sent.inner();
    assert_eq!(
        sent_notes[0].tx,
        sha256::Hash::hash(&serialize(&inner.unsigned_tx)).to_byte_array()
    );
    let stated: Vec<u64> = inner
        .inputs
        .iter()
        .map(|i| {
            i.witness_utxo
                .as_ref()
                .expect("a stated amount")
                .value
                .to_sat()
        })
        .collect();
    assert_eq!(sent_notes[0].amounts, stated);
}

/// Invariant: A pass of MuSig2 nonces that wrote no signature notes no amounts.
/// Regression: The note is sent for every answer, so a transaction nothing signed is remembered and refused later with other amounts.
/// Owner: app
#[test]
fn a_pass_of_nonces_alone_notes_nothing() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_key(test_seeds()[1])
        .with_key(test_seeds()[2])
        .with_seeded()
        .with_loaded_wallet(faraday_testkit::TestWallet {
            id: "musig",
            name: "MuSig2",
            descriptor: faraday_testkit::musig_policy()
                .expect("the MuSig2 policy")
                .to_descriptor_checksummed()
                .to_string(),
            cosigner: None,
            fee: 1_000,
        });
    let bytes = musig_unsigned().expect("a MuSig2 spend");
    let mut s = reviewed(&tv, bytes.clone());
    assert_eq!(signings(press(&mut s, &tv, Press::SignHere)).len(), 1);
    let ticket = s.pending.as_ref().expect("a signing out").ticket;
    let round = MusigSession::new(
        s.open()
            .map(|o| o.work.spend.psbt.unsigned_tx().compute_txid())
            .expect("a spend"),
        &[1; 32],
    );
    let fx = s.own(
        Own::Signed {
            ticket,
            done: Ok(Signed {
                psbt: Bytes::new(bytes),
                round: Some(round),
                signing: SignResult {
                    signed_inputs: Vec::new(),
                    nonces_shared: 0,
                    nonces_written: Vec::new(),
                    complete: false,
                },
            }),
        },
        &tv.ctx(),
    );
    assert!(notes(fx).is_empty());
}

/// Review gone through, every step before Sign done except Check, and Sign open.
fn reviewed_unchecked(tv: &TestView, bytes: Vec<u8>) -> Spend {
    let mut s = at_review(tv, bytes);
    let o = s.open.as_mut().expect("opened");
    for step in o.work.steps.clone() {
        if step == Step::Sign {
            break;
        }
        o.work.done[step.index()] = step != Step::Check;
    }
    o.work.reviewed = Some(o.work.spend.psbt.clone());
    assert!(o.work.wallet.is_some(), "the wallet is known");
    assert!(StepFlow::open(&mut s, Step::Sign));
    s
}

/// Invariant: Sign here asks the session for nothing while the Check step of a known wallet is not done, and the spend is not reviewed for the Outbox; once Check is done it signs.
/// Regression: A spend whose wallet nobody checked against its other copy is signed because Review alone was gone through.
/// Owner: app
#[test]
fn nothing_is_signed_until_the_wallets_check_is_done() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let mut s = reviewed_unchecked(&tv, unsigned(&kits()[0]).expect("a spend"));
    assert!(!s.open().expect("opened").work.reviewed_now());
    assert_eq!(
        s.open().expect("opened").work.review_owed().map(|(n, _)| n),
        Some(Step::Check)
    );
    assert!(signings(press(&mut s, &tv, Press::SignHere)).is_empty());
    assert!(s.pending.is_none());
    assert_eq!(s.open().expect("opened").work.open, Some(Step::Check));
    let o = s.open.as_mut().expect("opened");
    o.work.done[Step::Check.index()] = true;
    assert!(StepFlow::open(&mut s, Step::Sign));
    assert_eq!(signings(press(&mut s, &tv, Press::SignHere)).len(), 1);
}

/// The flow state with `bytes` offered, on its first step.
pub(crate) fn offered_flow(tv: &TestView, bytes: Vec<u8>) -> State {
    let cx = tv.ctx();
    let mut flow = <Spend as Feature>::start(&mut Carried::empty(), &cx).0;
    let _ = route::<Spend>(
        &mut flow,
        FlowMsg::Own(Own::Offer {
            name: Text::of("spend.psbt"),
            bytes: Bytes::new(bytes),
        }),
        &cx,
    );
    flow
}

/// Presses the Continue the open step's card draws, through the flow's root.
pub(crate) fn tap_continue(flow: &mut State, tv: &TestView) {
    let drawn = tv.showing(|view, show| {
        faraday_present::onward_button(flow.inner(), view, show)
            .is_some_and(|b| matches!(b.offered, Offered::Yes(_)))
    });
    assert!(drawn, "Continue is drawn");
    let _ = route::<Spend>(
        flow,
        FlowPress::<Step, Press>::continue_hit().into(),
        &tv.ctx(),
    );
}

/// The flow state of `bytes` offered and taken through every step before Sign by pressing each
/// step's drawn Continue, so Review's own Continue records what Review showed.
fn continued_to_sign(tv: &TestView, bytes: Vec<u8>) -> State {
    let mut flow = offered_flow(tv, bytes);
    for _ in 0..8 {
        if flow.inner().at() == Step::Sign {
            return flow;
        }
        tap_continue(&mut flow, tv);
    }
    panic!("Continue never reached Sign");
}

/// The Sign here press, which the card must draw, sent through the flow's root.
fn sign_here(flow: &mut State, tv: &TestView) -> FlowFx<Spend> {
    let drawn = tv.showing(|view, show| {
        let mut found = false;
        for block in ShowFlow::card(flow.inner(), view, show).0 {
            if let Block::Buttons(list) = block {
                found |= list
                    .into_iter()
                    .any(|b| matches!(b.offered, Offered::Yes(FlowPress::Own(Press::SignHere))));
            }
        }
        found
    });
    assert!(drawn, "Sign here is drawn");
    route::<Spend>(flow, FlowMsg::Own(Own::Press(Press::SignHere)), &tv.ctx())
}

/// Invariant: A re-inspection that shows a warning Review never showed undoes Review, and the person goes through it again before Sign; one that shows the same warnings and keys leaves it as it was. Review's baseline is recorded by its own Continue.
/// Regression: A wallet that is no longer loaded changes what the spend says after Review, and Sign goes on on a Review of a different transaction; or the baseline is never recorded, so Review never lapses.
/// Owner: app
#[test]
fn review_is_reopened_by_a_new_warning_and_not_by_the_same_ones() {
    let bytes = registrable(&kits()[0]).expect("a spend");
    let loaded = || {
        TestView::demo()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kits()[0].clone())
    };
    let mut flow = continued_to_sign(&loaded(), bytes);
    // The session changed and the inspection says the same: Review stands.
    let mut same = loaded();
    same.edit_session();
    let _ = sign_here(&mut flow, &same);
    let o = flow.inner().open().expect("opened");
    assert!(o.work.reviewed.is_some());
    assert!(o.work.done[Step::Transaction.index()]);
    // The wallet is gone from the session: the inspection shows a warning Review never showed.
    let mut gone = TestView::demo().with_key(test_seeds()[0]);
    gone.edit_session();
    gone.edit_session();
    let fx = sign_here(&mut flow, &gone);
    assert!(signings(fx).is_empty());
    let o = flow.inner().open().expect("opened");
    assert!(o.work.reviewed.is_none());
    assert!(!o.work.done[Step::Transaction.index()]);
    assert!(o.work.review_owed().is_some());
}

/// The change output of `kit`'s own unsigned spend: its transaction output and its PSBT map, which
/// state the wallet's keys at the change place.
fn change_of(
    kit: &faraday_testkit::TestWallet,
) -> (
    faraday_bip::bitcoin::TxOut,
    faraday_bip::bitcoin::psbt::Output,
) {
    let p = faraday_testkit::read_psbt(&unsigned(kit).expect("a spend")).expect("a PSBT");
    (p.unsigned_tx.output[1].clone(), p.outputs[1].clone())
}

/// Invariant: A wallet loaded after Review that receives a second output, a warning of a kind Review already showed for another output, undoes Review, and nothing is signed before the person goes through it again.
/// Regression: Review compares later inspections by the kinds of warning alone, so a second transfer into one of the person's wallets is signed on a Review that showed only the first; or a wallet loaded after Review adds a warning that is never shown (main b6e21a0f9, b7e59396f).
/// Owner: app
#[test]
fn review_is_reopened_by_a_second_warning_of_a_kind_it_showed() {
    let (spending, nested, savings, legacy) = (&kits()[1], &kits()[5], &kits()[0], &kits()[6]);
    // Spending pays into the Nested multisig's change and, from the same amount, Savings' and the
    // Legacy multisig's, whose change is never verified here: the fee stays as it was, and the
    // kinds of warning Review shows are the same before and after Savings is loaded.
    let bytes = tweaked(&unsigned(spending).expect("a spend"), |p| {
        let (mut first, first_map) = change_of(nested);
        let (mut second, second_map) = change_of(savings);
        let (mut third, third_map) = change_of(legacy);
        let sent = p.unsigned_tx.output[0].value.to_sat();
        first.value = faraday_bip::bitcoin::Amount::from_sat(sent - 20_000);
        second.value = faraday_bip::bitcoin::Amount::from_sat(10_000);
        third.value = faraday_bip::bitcoin::Amount::from_sat(10_000);
        p.unsigned_tx.output[0] = first;
        p.outputs[0] = first_map;
        p.unsigned_tx.output.extend([second, third]);
        p.outputs.extend([second_map, third_map]);
    });
    let with = |wallets: &[&faraday_testkit::TestWallet]| {
        wallets
            .iter()
            .fold(TestView::demo().with_key(test_seeds()[0]), |tv, w| {
                tv.with_loaded_wallet((*w).clone())
            })
    };
    let transfers = |flow: &State| {
        flow.inner()
            .open()
            .expect("opened")
            .work
            .inspection
            .warnings
            .iter()
            .filter(|w| w.kind == WarningKind::TransferToOwnWallet)
            .count()
    };
    let mut flow = continued_to_sign(&with(&[spending, nested]), bytes);
    assert_eq!(transfers(&flow), 1, "Review showed one transfer");
    assert!(flow.inner().open().expect("opened").work.reviewed.is_some());
    let mut later = with(&[spending, nested, savings]);
    later.edit_session();
    let fx = sign_here(&mut flow, &later);
    assert!(signings(fx).is_empty());
    assert_eq!(transfers(&flow), 2, "the second transfer is now said");
    let o = flow.inner().open().expect("opened");
    assert!(o.work.reviewed.is_none());
    assert!(!o.work.done[Step::Transaction.index()]);
    assert!(o.work.review_owed().is_some());
}

/// Invariant: A re-inspection that shows a key Review never showed (one that can sign an input) undoes Review, and nothing is signed before the person goes through it again.
/// Regression: A cosigner's key joins the session after Review, and Sign goes on on the Review the person read before it joined (main df92da3a6).
/// Owner: app
#[test]
fn review_is_reopened_by_a_key_that_joins_after_it() {
    let bytes = registrable(&kits()[0]).expect("a spend");
    let before = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let mut flow = continued_to_sign(&before, bytes);
    assert!(flow.inner().open().expect("opened").work.reviewed.is_some());
    let mut joined = TestView::demo()
        .with_key(test_seeds()[0])
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    joined.edit_session();
    let fx = sign_here(&mut flow, &joined);
    assert!(signings(fx).is_empty());
    let o = flow.inner().open().expect("opened");
    assert!(o.work.reviewed.is_none());
    assert!(!o.work.done[Step::Transaction.index()]);
    assert!(o.work.review_owed().is_some());
}

/// The labels of the buttons the card draws.
fn button_labels(s: &Spend, tv: &TestView) -> Vec<String> {
    tv.showing(|view, show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(s, view, show).0 {
            if let Block::Buttons(list) = block {
                out.extend(list.into_iter().map(|b| b.label.as_str().to_string()));
            }
        }
        out
    })
}

/// Invariant: The Sign card names the session's keys that sign this spend on its button ("Sign with" and their fingerprints); with none of them, it says no key in this session signs it and draws no Sign button.
/// Regression: The button read "Sign here" whatever the keys, so a person with the wrong seed loaded pressed it and learned only from a refusal that nothing here signs.
/// Owner: app
#[test]
fn the_sign_card_names_the_keys_that_sign_here_or_says_none_does() {
    let tv = TestView::demo()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    let fp = tv.ctx().view.session.keys().key_refs(tv.ctx().compute)[0].fingerprint;
    let (unsigned_bytes, _) = spend().expect("the Savings spend");
    let s = reviewed(&tv, unsigned_bytes.clone());
    let with = Text::fill(EN.step_sign_with_keys, &[&fp.to_string()]);
    assert!(button_labels(&s, &tv).contains(&with.as_str().to_string()));
    let none = TestView::demo().with_loaded_wallet(kits()[0].clone());
    let s = reviewed(&none, unsigned_bytes);
    assert!(
        drawn_lines(&s, &none).contains(&("plain", EN.step_no_signing_key.to_string())),
        "no key here: the card says so"
    );
    assert!(
        !button_labels(&s, &none)
            .iter()
            .any(|l| l.starts_with("Sign")),
        "and draws no Sign button"
    );
}

/// Invariant: A key that signed here but is still to sign (the file does not carry its signature on every open input) is offered "Sign with" again, and the card does not name it under "Signed with".
/// Regression: The card built "Signed with" from every key ever signed here, hid the Sign button, and showed a key as signed that the file does not carry on every open input.
/// Owner: app
#[test]
fn a_key_still_to_sign_after_signing_here_is_offered_sign_again() {
    let (unsigned_bytes, _) = spend().expect("the Savings spend");
    let tv = TestView::demo()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    let cx = tv.ctx();
    let fp = cx.view.session.keys().key_refs(cx.compute)[0].fingerprint;
    let mut s = reviewed(&tv, unsigned_bytes.clone());
    assert_eq!(signings(press(&mut s, &tv, Press::SignHere)).len(), 1);
    let ticket = s.pending.as_ref().expect("a signing out").ticket;
    // The answer says the key signed, but the file it brings back carries none of its signatures.
    let _ = s.own(
        Own::Signed {
            ticket,
            done: Ok(Signed {
                psbt: Bytes::new(unsigned_bytes),
                round: None,
                signing: SignResult {
                    signed_inputs: vec![InputSignature {
                        index: 0,
                        fingerprint: fp,
                        kind: SigKind::Ecdsa,
                        sig_bytes: Vec::new(),
                        verified: true,
                        deterministic_ok: true,
                        musig: None,
                    }],
                    nonces_shared: 0,
                    nonces_written: Vec::new(),
                    complete: false,
                },
            }),
        },
        &cx,
    );
    assert!(StepFlow::open(&mut s, Step::Sign));
    let signed = Text::fill(EN.step_signed_keys, &[&fp.to_string()]);
    assert!(
        !drawn_lines(&s, &tv).contains(&("good", signed.as_str().to_string())),
        "a key still to sign is not named as signed"
    );
    let with = Text::fill(EN.step_sign_with_keys, &[&fp.to_string()]);
    assert!(button_labels(&s, &tv).contains(&with.as_str().to_string()));
    assert_eq!(signings(press(&mut s, &tv, Press::SignHere)).len(), 1);
}

/// Invariant: A transaction opened from a file shows its sequence line at the card's head: with no stick in, the key is to be loaded (step 2 of 4); with a stick in and no key to sign with, the stick is to be pulled (step 1 of 4).
/// Regression: The sequence line left out of the card, or the same step shown whatever the stick does.
/// Owner: app
#[test]
fn the_card_head_shows_the_signing_sequence() {
    let line = |tv: &TestView| {
        let flow = offered_flow(tv, unsigned(&kits()[0]).expect("a spend"));
        tv.showing(|view, show| {
            let model = faraday_present::fill(&flow, view, show);
            faraday_app_test::texts_of((1000, 700), |ui| {
                <Spend as faraday_present::Page>::draw(&model, ui)
            })
        })
        .into_iter()
        .find(|t| t.starts_with("Step ") && t.contains(" of 4 · "))
    };
    assert_eq!(
        line(&TestView::device()).as_deref(),
        Some("Step 2 of 4 · Load the key")
    );
    let pulled = line(&TestView::device().with_stick_attached()).expect("a line");
    assert!(pulled.starts_with("Step 1 of 4 · Pull the "), "{pulled}");
}

/// What a worded line says.
fn said(line: &faraday_kernel::Line) -> String {
    match line {
        faraday_kernel::Line::Fixed(t) => (*t).to_string(),
        faraday_kernel::Line::Filled(t) => t.to_string(),
    }
}

/// Invariant: Under the step that holds the keys (Signers, else Sign once reached) Your choices lists each key taking part by its fingerprint, "Signs here" on the key held here that is to sign and "Signed" on one that has; no other step lists keys.
/// Regression: The keys listed under no step, or marked "Signs here" after the key signed, or listed under every row.
/// Owner: app
#[test]
fn the_keys_stand_under_their_step_marked_where_they_sign_or_signed() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let mut s = reviewed(&tv, registrable(&kits()[0]).expect("a spend"));
    let home = if s.open().expect("open").work.steps.contains(&Step::Signers) {
        Step::Signers
    } else {
        Step::Sign
    };
    let marks = |s: &Spend, step: Step| -> Vec<(String, Option<String>)> {
        tv.showing(|view, show| {
            ShowFlow::rows_under(s, step, view, show)
                .into_iter()
                .map(|k| (said(&k.fingerprint), k.mark.as_ref().map(said)))
                .collect()
        })
    };
    let before = marks(&s, home);
    assert!(!before.is_empty(), "the keys are listed");
    let here: Vec<&String> = before
        .iter()
        .filter(|(_, m)| m.as_deref() == Some(EN.step_signs_here))
        .map(|(f, _)| f)
        .collect();
    assert_eq!(here.len(), 1, "{before:?}");
    assert!(marks(&s, Step::Wallet).is_empty());
    let w = &mut s.open.as_mut().expect("open").work;
    let fp = w.held_keys[0];
    w.to_sign.retain(|k| *k != fp);
    w.spend.signed_here.push(fp);
    let after = marks(&s, home);
    assert!(
        after
            .iter()
            .any(|(f, m)| *f == faraday_organisms::fp_text(fp.0).to_string()
                && m.as_deref() == Some(EN.step_choice_signed)),
        "{after:?}"
    );
    assert!(
        !after
            .iter()
            .any(|(_, m)| m.as_deref() == Some(EN.step_signs_here))
    );
}

/// Invariant: From the Transaction step on the pane carries the review's six facts (Wallet, Sends, To, Fee, Change, Transaction ID) under Your choices' rows, plain lines with no press, and at Sign the signatures box after them; with no transaction open it carries none.
/// Regression: The review facts left out of the pane, or the signatures box standing before them, or the facts drawn where no transaction is open.
/// Owner: app
#[test]
fn the_review_facts_stand_under_the_rows_and_the_signatures_box_after_them() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let drawn = |flow: &State| {
        tv.showing(|view, show| {
            let model = faraday_present::fill(flow, view, show);
            faraday_app_test::texts_of((1000, 1400), |ui| {
                <Spend as faraday_present::Page>::draw(&model, ui)
            })
        })
    };
    let at = |texts: &[String], label: &str| texts.iter().rposition(|t| t == label);
    let nothing = <Spend as Feature>::start(&mut Carried::empty(), &tv.ctx()).0;
    let texts = drawn(&nothing);
    assert!(at(&texts, EN.spend_panel_sends).is_none(), "{texts:?}");
    assert!(at(&texts, EN.spend_panel_txid).is_none(), "{texts:?}");
    let flow = continued_to_sign(&tv, registrable(&kits()[0]).expect("a spend"));
    let texts = drawn(&flow);
    let labels = [
        EN.spend_panel_wallet,
        EN.spend_panel_sends,
        EN.spend_panel_to_label,
        EN.spend_panel_fee,
        EN.spend_panel_change,
        EN.spend_panel_txid,
        EN.spend_panel_signatures,
    ];
    let places: Vec<Option<usize>> = labels.iter().map(|l| at(&texts, l)).collect();
    assert!(
        places.iter().all(Option::is_some),
        "{places:?} in {texts:?}"
    );
    let places: Vec<usize> = places.into_iter().flatten().collect();
    assert!(places.windows(2).all(|w| w[0] < w[1]), "{places:?}");
}

/// Invariant: The last key leaving the session (Remove every key) ends the open spend with its MuSig2 round, as a lock does; a key gone while another stays keeps both.
/// Regression: Remove every key kept the spend and its round's secret nonces until a lock, after the person was told every key was removed.
/// Owner: app
#[test]
fn the_last_key_gone_ends_the_spend_with_its_round() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let mut s = reviewed(&tv, unsigned(&kits()[1]).expect("a spend"));
    let round = |s: &Spend| {
        MusigSession::new(
            s.open()
                .map(|o| o.work.spend.psbt.unsigned_tx().compute_txid())
                .expect("a spend"),
            &[1; 32],
        )
    };
    let r = round(&s);
    let o = s.open.as_mut().expect("a spend");
    let psbt = o.work.spend.psbt.clone();
    assert!(o.keep_round(&psbt, Some(r)));
    let gone = faraday_kernel::shared::Changed::Session(faraday_kernel::session::Changed::KeyGone(
        faraday_kernel::KeyId::minted(1),
    ));

    // A key went and one stays: the spend and its round stay.
    let _ = StepFlow::notice(&mut s, &faraday_kernel::Notice::Shared(&gone), &tv.ctx());
    assert!(s.open().is_some_and(|o| o.round_held()));

    // The last key went: nothing of the spend is left.
    let empty = TestView::demo().with_loaded_wallet(kits()[1].clone());
    let _ = StepFlow::notice(&mut s, &faraday_kernel::Notice::Shared(&gone), &empty.ctx());
    assert!(s.open().is_none());
    assert!(s.pending.is_none());
}
