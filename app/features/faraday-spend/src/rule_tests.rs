//! Spend's rules on what a signature set is worth: the tally of a MuSig2 input's participants, a
//! file that lies about an input, the aggregate, and the part file the Outbox keeps for the next
//! signer.

use faraday_app_test::TestView;
use faraday_bip::bitcoin::{Amount, ScriptBuf, Transaction, TxOut};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::shared::session::{Change, Done};
use faraday_kernel::shared::{AnyChange, Done as Reply};
use faraday_kernel::{FileId, FlowMsg, StepFlow};
use faraday_port::bytes::Bytes;
use faraday_testkit::{kits, musig_unsigned, unsigned};

use crate::collect::file_lies;
use crate::spend::{Partial, Tally};
use crate::{Own, Spend};

fn fp(n: u8) -> Fingerprint {
    Fingerprint([n; 4])
}

/// Invariant: A master counts as signed only when every one of its keys has signed on every input; one whose partial is only the file's word is not counted, and one whose partial fails is still to sign.
/// Regression: A master with one key signed and another open, or whose partial does not verify, is counted as signed, so a transaction is shown complete that no node accepts.
/// Owner: app
#[test]
fn a_master_counts_only_as_far_as_its_worst_key() {
    let t = Tally::of(&[
        (fp(1), Partial::Here),
        (fp(1), Partial::Open),
        (fp(2), Partial::Aggregate),
        (fp(3), Partial::Word),
        (fp(4), Partial::Fails),
        (fp(4), Partial::Here),
    ]);
    assert_eq!(t.counted, [fp(2)]);
    assert_eq!(t.to_sign, [fp(1), fp(4)]);
    assert_eq!(t.in_file, [fp(3)]);
    assert_eq!(t.failed, [fp(4)]);
}

fn parsed(tv: &TestView, bytes: &[u8]) -> faraday_psbt::Psbt {
    faraday_psbt::Psbt::parse_bytes(tv.ctx().compute, bytes).expect("a PSBT")
}

/// Invariant: A file whose output for an input differs from the spend's is refused as lying, naming whether its statement was bare (neither side proved it) or false against a previous transaction the spend holds; a file that agrees is not refused.
/// Regression: A collected file states another amount for an input and its signatures are merged under it, so the person signs a fee they never saw.
/// Owner: app
#[test]
fn a_file_stating_another_output_for_an_input_is_refused() {
    let tv = TestView::device();
    let psbt = parsed(&tv, &unsigned(&kits()[0]).expect("a spend"));
    let mut own = psbt.inner().clone();
    let out = TxOut {
        value: Amount::from_sat(50_000),
        script_pubkey: ScriptBuf::new(),
    };
    own.inputs[0].non_witness_utxo = None;
    own.inputs[0].witness_utxo = Some(out.clone());
    let mut file = own.clone();
    assert_eq!(file_lies(&own, &file), None);
    // Neither side holds the previous transaction: the statements differ, and nothing proves one.
    file.inputs[0].witness_utxo = Some(TxOut {
        value: Amount::from_sat(60_000),
        ..out.clone()
    });
    assert_eq!(file_lies(&own, &file), Some((0, true)));
    // The spend holds the previous transaction its input names: the file's statement is false.
    let prev = Transaction {
        version: faraday_bip::bitcoin::transaction::Version::TWO,
        lock_time: faraday_bip::bitcoin::absolute::LockTime::ZERO,
        input: Vec::new(),
        output: vec![out],
    };
    own.unsigned_tx.input[0].previous_output.txid = prev.compute_txid();
    own.unsigned_tx.input[0].previous_output.vout = 0;
    own.inputs[0].non_witness_utxo = Some(prev);
    assert_eq!(file_lies(&own, &file), Some((0, false)));
}

/// Invariant: No aggregate signature is written for a MuSig2 input where a participant has no partial signature in the file.
/// Regression: The aggregate is made from the partials that are there, writes a signature that does not verify and the input reads as signed.
/// Owner: app
#[test]
fn no_aggregate_is_written_for_a_round_missing_a_partial() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of("musig.psbt"),
            bytes: Bytes::new(musig_unsigned().expect("the MuSig2 spend")),
        },
        &cx,
    );
    let o = s.open.as_mut().expect("opened");
    let before = o.work.spend.psbt.clone();
    let inspection = o.work.inspection.clone();
    assert!(!o.work.spend.aggregate_musig(&cx, &inspection));
    assert_eq!(o.work.spend.psbt, before);
}

/// The reads asked of the Outbox, each answered at once with `file`'s bytes (the answer the
/// session would send, as the spend's own message), and the number of puts.
fn takes(fx: faraday_kernel::FlowFx<Spend>, file: &[u8]) -> (Vec<(FileId, Own)>, usize) {
    let seen = faraday_app_test::seen(fx);
    let mut reads = Vec::new();
    let mut puts = 0;
    for change in seen.changes {
        let (any, reply) = faraday_app_test::changed(change);
        match any {
            AnyChange::Session(Change::TakeFile(t)) => {
                let (msg, _) = reply(Reply::Session(Done::TakeFile(Ok(Bytes::new(
                    file.to_vec(),
                )))));
                let FlowMsg::Own(own) = msg else {
                    panic!("the read's answer is the flow's own message")
                };
                reads.push((t.0, own));
            }
            AnyChange::Session(Change::PutOutbox(_)) => puts += 1,
            _ => {}
        }
    }
    (reads, puts)
}

/// Invariant: The part file waiting in the Outbox is read, and what is done with it holds only while that same file still waits under the name; where it was replaced or taken meanwhile, the spend reads again and puts nothing on the old read.
/// Regression: The part file is put over (or beside) a file that is no longer the one that was read, so another spend's file is replaced or a name is taken twice.
/// Owner: app
#[test]
fn the_part_files_answer_is_dropped_when_the_waiting_file_changed() {
    let first = TestView::device().with_outbox_named("pay-part.psbt");
    let cx = first.ctx();
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of("pay-unsigned.psbt"),
            bytes: Bytes::new(unsigned(&kits()[0]).expect("a spend")),
        },
        &cx,
    );
    // More signatures are needed, a file waits under the part name: it is read.
    let (mut reads, puts) = takes(s.part_out(&cx), b"not a psbt");
    assert_eq!((reads.len(), puts), (1, 0));
    let (_, answer) = reads.remove(0);
    // The file was replaced meanwhile (another handle under the same name): read again, no put.
    let later = TestView::device()
        .with_outbox_named("other.psbt")
        .with_outbox_named("pay-part.psbt");
    let (mut reads, puts) = takes(s.own(answer, &later.ctx()), b"not a psbt");
    assert_eq!((reads.len(), puts), (1, 0));
    let (_, answer) = reads.remove(0);
    // The file read again is the one that waits: it is a file of another transaction, and the
    // part goes beside it.
    let (reads, puts) = takes(s.own(answer, &later.ctx()), b"not a psbt");
    assert_eq!((reads.len(), puts), (0, 1));
}

/// The unsigned spend of `kit` with its first input stating `extra` more distinct key places
/// (chain 0, indexes from 5000) under keys of no wallet.
fn with_more_places(kit: &faraday_testkit::TestWallet, extra: u32) -> Vec<u8> {
    use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
    use faraday_bip::bitcoin::secp256k1::{PublicKey, Scalar, Secp256k1};
    let secp = Secp256k1::new();
    let generator = PublicKey::from_slice(&[
        0x02, 0x79, 0xbe, 0x66, 0x7e, 0xf9, 0xdc, 0xbb, 0xac, 0x55, 0xa0, 0x62, 0x95, 0xce, 0x87,
        0x0b, 0x07, 0x02, 0x9b, 0xfc, 0xdb, 0x2d, 0xce, 0x28, 0xd9, 0x59, 0xf2, 0x81, 0x5b, 0x16,
        0xf8, 0x17, 0x98,
    ])
    .expect("the generator");
    let mut psbt = parsed_for(&unsigned(kit).expect("a spend"));
    let (fp, path) = psbt.inputs[0]
        .bip32_derivation
        .values()
        .next()
        .map(|(f, p)| (*f, p.clone()))
        .or_else(|| {
            psbt.inputs[0]
                .tap_key_origins
                .values()
                .next()
                .map(|(_, (f, p))| (*f, p.clone()))
        })
        .expect("an origin");
    let parent: Vec<ChildNumber> = path.into_iter().copied().collect();
    let parent = &parent[..parent.len() - 1];
    for i in 0..extra {
        let key = generator
            .mul_tweak(
                &secp,
                &Scalar::from_be_bytes([(i + 1) as u8; 32]).expect("a scalar"),
            )
            .expect("a key");
        let mut p = parent.to_vec();
        p.push(ChildNumber::from_normal_idx(5000 + i).expect("an index"));
        psbt.inputs[0]
            .bip32_derivation
            .insert(key, (fp, DerivationPath::from(p)));
    }
    psbt.serialize()
}

fn parsed_for(bytes: &[u8]) -> faraday_bip::bitcoin::Psbt {
    faraday_psbt::Psbt::parse_bytes(faraday_app_test::test_compute(), bytes)
        .expect("a PSBT")
        .inner()
        .clone()
}

/// Invariant: An input that states more than twenty distinct key places has no wallet read from it, and an input within the cap still finds its wallet.
/// Regression: A PSBT whose input states thousands of key places makes the device derive a script for each one before the person sees anything, stalling an offline device on a file from the online side (main 02835fe88).
/// Owner: app
#[test]
fn an_input_with_too_many_key_places_finds_no_wallet() {
    let kit = &kits()[0];
    let tv = TestView::demo()
        .with_key(faraday_testkit::test_seeds()[1])
        .with_loaded_wallet(kit.clone());
    let real = faraday_psbt::verify::input_place(&parsed_for(&unsigned(kit).expect("a spend")), 0)
        .expect("a place")
        .1
        .len() as u32;
    let wallet_of = |extra: u32| {
        let mut flow = crate::sign_tests::offered_flow(&tv, with_more_places(kit, extra));
        crate::sign_tests::tap_continue(&mut flow, &tv);
        let work = &flow.inner().open().expect("opened").work;
        (work.wallet, work.review_owed(), work.reviewed_now())
    };
    // Twenty places in all: still read.
    assert!(wallet_of(20 - real).0.is_some());
    // Twenty-one: none is read, so no wallet is found.
    let (wallet, owed, reviewed) = wallet_of(21 - real);
    assert!(wallet.is_none());
    assert!(owed.is_none() && reviewed);
}

/// The unsigned spend of `kit` as `inputs` inputs, each spending its own outpoint of the same
/// output and stating the same twenty distinct key places under keys of no wallet.
fn with_many_inputs_of_twenty_places(kit: &faraday_testkit::TestWallet, inputs: u32) -> Vec<u8> {
    use faraday_bip::bitcoin::bip32::{DerivationPath, Fingerprint as Fp};
    use faraday_bip::bitcoin::secp256k1::{PublicKey, Scalar, Secp256k1};
    let secp = Secp256k1::new();
    let generator = PublicKey::from_slice(&[
        0x02, 0x79, 0xbe, 0x66, 0x7e, 0xf9, 0xdc, 0xbb, 0xac, 0x55, 0xa0, 0x62, 0x95, 0xce, 0x87,
        0x0b, 0x07, 0x02, 0x9b, 0xfc, 0xdb, 0x2d, 0xce, 0x28, 0xd9, 0x59, 0xf2, 0x81, 0x5b, 0x16,
        0xf8, 0x17, 0x98,
    ])
    .expect("the generator");
    let mut origins = std::collections::BTreeMap::new();
    for i in 0..20u32 {
        let key = generator
            .mul_tweak(
                &secp,
                &Scalar::from_be_bytes([(i + 1) as u8; 32]).expect("a scalar"),
            )
            .expect("a key");
        let path: DerivationPath = format!("m/84'/1'/0'/0/{}", 5000 + i)
            .parse()
            .expect("a path");
        origins.insert(key, (Fp::from([9, 9, 9, 9]), path));
    }
    let mut psbt = parsed_for(&unsigned(kit).expect("a spend"));
    let (tx_in, mut input) = (psbt.unsigned_tx.input[0].clone(), psbt.inputs[0].clone());
    input.bip32_derivation = origins;
    input.tap_key_origins.clear();
    // The previous transaction holds only output 0: each input is read by its stated output.
    input.non_witness_utxo = None;
    psbt.unsigned_tx.input = (0..inputs)
        .map(|vout| {
            let mut one = tx_in.clone();
            one.previous_output.vout = vout;
            one
        })
        .collect();
    psbt.inputs = vec![input; inputs as usize];
    psbt.serialize()
}

/// Invariant: Opening a spend whose thousand inputs each state twenty key places derives fewer scripts to find their wallets than the places the file states.
/// Regression: Each input's wallet is looked for at every place it states, so a file of a thousand such inputs makes each spend check derive twenty thousand scripts and the device stalls (main 072d8578f).
/// Owner: app
#[test]
fn a_spend_of_many_inputs_stating_places_derives_a_bounded_number_of_scripts() {
    let kit = &kits()[1];
    let tv = TestView::demo()
        .with_key(faraday_testkit::test_seeds()[0])
        .with_loaded_wallet(kit.clone());
    let stated = 1_000 * 20;
    let bytes = with_many_inputs_of_twenty_places(kit, 1_000);
    faraday_app_test::forget_counts();
    let flow = crate::sign_tests::offered_flow(&tv, bytes);
    assert!(flow.inner().open().is_some(), "the spend opened");
    let derived = faraday_app_test::counted()
        .into_iter()
        .filter(|w| *w == faraday_crypto::work::Work::Address)
        .count();
    assert!(
        derived < stated,
        "{derived} scripts derived for {stated} places"
    );
}
