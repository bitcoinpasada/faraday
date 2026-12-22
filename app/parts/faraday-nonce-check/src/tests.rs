//! The nonce check's rules, over explicit inputs.

use faraday_kernel::vaults::{History, NonceEntry, Nonces};
use faraday_psbt::SigKind;
use faraday_psbt::musig::VerifiedPartial;
use faraday_psbt::verify::{
    Determinism, InputSignatures, NonceMode, NonceReuse, SigKey, SignaturePresent, Unchecked,
    Verdict,
};
use faraday_text::Text;

use super::*;
use crate::check::{NonceCheck, NonceRow, Rest, Unmatched, UsedBefore};
use crate::compare::{Held, Kind, Review, counting, judge_others, shares};
use crate::make::{Worked, make};
use faraday_bip::bitcoin::hashes::Hash as _;

fn row(input: usize, verdict: Verdict) -> NonceRow {
    NonceRow {
        input,
        name: Text::of("abcd"),
        verdict,
        preimage: false,
        recomputed: None,
        unmatched: None,
        entry: None,
    }
}

fn check() -> NonceCheck {
    NonceCheck {
        rows: Vec::new(),
        reused: Vec::new(),
        mismatched: Vec::new(),
        unread: 0,
        disagree: 0,
        not_evaluated: Vec::new(),
        fields_refused: Vec::new(),
        tx: [0; 32],
        partials: Vec::new(),
        used_before: Vec::new(),
        history: History::Off,
        history_gen: 0,
    }
}

fn reuse(inputs: Vec<usize>) -> NonceReuse {
    NonceReuse {
        keys: Vec::new(),
        unread: Vec::new(),
        kind: SigKind::Ecdsa,
        nonce: Text::of("00"),
        inputs,
    }
}

/// Invariant: What the check says of a set of inputs does not depend on their order or repeats, and a finding on an input outside the set changes nothing.
/// Regression: `rest` was made one pass over the rows and a warning's inputs were once read per input, so an order or a repeat could change the answer (main c287628be).
/// Owner: app
#[test]
fn rest_answers_alike_in_any_order_for_every_kind_of_finding() {
    let valid = |i| row(i, Verdict::Valid);
    let mut cases: Vec<(NonceCheck, Rest)> = Vec::new();
    let mut c = check();
    c.rows = vec![valid(0), valid(5), valid(6)];
    cases.push((c, Rest::Fine));
    let mut c = check();
    c.rows = vec![valid(5), row(6, Verdict::Invalid)];
    cases.push((c, Rest::Wrong));
    let mut c = check();
    c.mismatched = vec![6];
    cases.push((c, Rest::Wrong));
    let mut c = check();
    c.reused = vec![reuse(vec![1, 6])];
    cases.push((c, Rest::Wrong));
    let mut c = check();
    c.used_before = vec![UsedBefore {
        key: [1; 32],
        name: Text::of("k"),
        inputs: vec![5],
    }];
    cases.push((c, Rest::Wrong));
    let mut c = check();
    c.not_evaluated = vec![5];
    cases.push((c, Rest::Unknown));
    let mut c = check();
    c.rows = vec![row(6, Verdict::Unchecked(Unchecked::NoPrevout))];
    cases.push((c, Rest::Unknown));
    let mut c = check();
    c.unread = 1;
    cases.push((c, Rest::Unknown));
    let mut c = check();
    c.unread = 1;
    c.mismatched = vec![5];
    cases.push((c, Rest::Wrong));
    let mut c = check();
    c.not_evaluated = vec![5];
    c.rows = vec![row(6, Verdict::Invalid)];
    cases.push((c, Rest::Wrong));
    // Findings on inputs outside the set change nothing.
    let mut c = check();
    c.mismatched = vec![1];
    c.reused = vec![reuse(vec![2])];
    c.not_evaluated = vec![3];
    c.rows = vec![
        row(0, Verdict::Invalid),
        row(4, Verdict::Unchecked(Unchecked::NoPrevout)),
    ];
    cases.push((c, Rest::Fine));
    for (n, (c, want)) in cases.iter().enumerate() {
        for set in [vec![5, 6, 7], vec![7, 6, 5], vec![6, 5, 7, 6, 5]] {
            assert_eq!(c.rest(set.iter().copied()), *want, "case {n} {set:?}");
        }
        // Of no input, only an unread one anywhere is left to say.
        let none = if c.unread > 0 {
            Rest::Unknown
        } else {
            Rest::Fine
        };
        assert_eq!(c.rest([]), none, "case {n}");
    }
}

fn hex32(s: &str) -> [u8; 32] {
    let v = faraday_crypto::hex::decode_vec(s).unwrap();
    v.try_into().unwrap()
}

/// BIP-340's test vector 0 (the key, the message of zeros and the signature), as a signature
/// row that verified.
fn bip340_vector_0() -> SignaturePresent {
    let key = faraday_psbt::bitcoin::secp256k1::XOnlyPublicKey::from_slice(&hex32(
        "F9308A019258C31049344F85F89D5229B531C845836F99B08601F113BCE036F9",
    ))
    .unwrap();
    SignaturePresent {
        input: 0,
        key: SigKey::Schnorr(key),
        fingerprint: None,
        ours: false,
        kind: SigKind::Schnorr,
        sighash: faraday_psbt::SighashKind::NonStandard(0),
        bytes: faraday_crypto::hex::decode_vec(concat!(
            "E907831F80848D1069A5371B402410364BDF1C5F8307B0084C55F1CE2DCA8215",
            "25F66A4A85EA8B71E482A74F382D2CE5EBEEE8FDB2172F477DF4900D310536C0"
        ))
        .unwrap(),
        leaf: None,
        finalized: false,
        verdict: Verdict::Valid,
        message: Some([0; 32]),
        preimage: false,
        origin_left_out: false,
    }
}

/// Invariant: A signature that verified is kept under its key's x, its nonce's x (the first half of a Schnorr signature) and the message it verified over, and no other row is kept.
/// Regression: An entry made from the wrong half of a signature, or from a row that did not verify, would match another transaction's nonce or accuse an honest one.
/// Owner: app
#[test]
fn a_verified_signature_is_kept_by_key_nonce_and_message() {
    let sig = bip340_vector_0();
    let e = entry_of_signature(&sig).unwrap();
    assert_eq!(
        e.key,
        hex32("F9308A019258C31049344F85F89D5229B531C845836F99B08601F113BCE036F9")
    );
    assert_eq!(
        e.r,
        hex32("E907831F80848D1069A5371B402410364BDF1C5F8307B0084C55F1CE2DCA8215")
    );
    assert_eq!(e.msg, [0; 32]);
    let mut invalid = sig.clone();
    invalid.verdict = Verdict::Invalid;
    assert_eq!(entry_of_signature(&invalid), None);
    let mut unchecked = sig.clone();
    unchecked.verdict = Verdict::Unchecked(Unchecked::NoPrevout);
    unchecked.message = None;
    assert_eq!(entry_of_signature(&unchecked), None);
    let mut unread = sig;
    unread.key = SigKey::Unknown;
    assert_eq!(entry_of_signature(&unread), None);
}

/// Invariant: A MuSig2 partial signature is kept under its participant's x, the x of its first public nonce point and its round, and is named by the first eight hex characters of the participant.
/// Regression: A partial kept under the aggregate key or the second nonce point would never meet the same participant's nonce reused in another round.
/// Owner: app
#[test]
fn a_verified_partial_is_kept_by_participant_nonce_and_round() {
    // BIP-327's first public key (the key of BIP-340's vector 0, even y).
    let participant = faraday_psbt::bitcoin::secp256k1::PublicKey::from_slice(
        &faraday_crypto::hex::decode_vec(
            "02F9308A019258C31049344F85F89D5229B531C845836F99B08601F113BCE036F9",
        )
        .unwrap(),
    )
    .unwrap();
    let p = VerifiedPartial {
        participant,
        nonce_x: [7; 32],
        round: [9; 32],
    };
    let e = entry_of_partial(&p);
    assert_eq!(
        e.key,
        hex32("F9308A019258C31049344F85F89D5229B531C845836F99B08601F113BCE036F9")
    );
    assert_eq!((e.r, e.msg), ([7; 32], [9; 32]));
    assert_eq!(partial_name(&p).as_str(), "f9308a01");
}

fn entry(key: u8, r: u8, msg: u8) -> NonceEntry {
    NonceEntry {
        key: [key; 32],
        r: [r; 32],
        msg: [msg; 32],
    }
}

fn with_row(e: NonceEntry, input: usize) -> NonceRow {
    NonceRow {
        entry: Some(e),
        ..row(input, Verdict::Valid)
    }
}

/// Invariant: A key whose nonce an open vault holds over another message is named with the inputs that carry it, and held back; the same message again, or a nonce of this file's own, is not.
/// Regression: Comparing a file with the history it was itself noted into would refuse every transaction signed a second time (main's `NonceCheck::against`, F227).
/// Owner: app
#[test]
fn a_nonce_used_before_over_another_message_is_named_and_the_same_message_is_not() {
    let history = Nonces::of_entries(&[entry(1, 2, 3)]);

    let mut again = check();
    again.rows = vec![with_row(entry(1, 2, 3), 0)];
    again.against(&history);
    assert!(again.used_before.is_empty() && !again.held_back());
    assert!(matches!(history.history(), History::Clean { vaults: 1 }));
    assert_eq!(again.history, history.history());

    let mut other = check();
    other.rows = vec![with_row(entry(1, 2, 4), 5), with_row(entry(1, 2, 4), 2)];
    other.against(&history);
    assert_eq!(other.used_before.len(), 1);
    assert_eq!(other.used_before[0].key, [1; 32]);
    assert_eq!(other.used_before[0].inputs, vec![2, 5]);
    assert!(other.held_back() && other.wrong() && !other.sound());
    assert_eq!(other.rest([2]), Rest::Wrong);
    assert_eq!(other.rest([3]), Rest::Fine);

    // The file's own entry for the other message is its own reuse rule's, not the history's.
    let mut own = check();
    own.rows = vec![with_row(entry(1, 2, 3), 0), with_row(entry(1, 2, 4), 1)];
    own.against(&history);
    assert_eq!(own.used_before.len(), 0);
}

/// Invariant: A key found stays named by a check whatever the history says later, and a history that is off changes nothing.
/// Regression: A check compared again after its vault closed lost the warning and offered the transaction (F227).
/// Owner: app
#[test]
fn a_key_found_stays_named_when_the_history_goes_off() {
    let history = Nonces::of_entries(&[entry(1, 2, 3)]);
    let mut c = check();
    c.rows = vec![with_row(entry(1, 2, 4), 0)];
    c.against(&history);
    assert!(c.held_back());
    c.against(&Nonces::default());
    assert_eq!(c.history, History::Off);
    assert!(c.held_back());
    assert_eq!(c.used_before[0].inputs, vec![0]);
}

/// Invariant: A nonce used twice in one transaction or before holds the check back, and a fresh transaction with every signature valid does not.
/// Regression: A check with a reused nonce was offered as sound (a reused nonce gives the key away).
/// Owner: app
#[test]
fn a_reused_nonce_holds_the_check_back() {
    let mut c = check();
    c.rows = vec![with_row(entry(1, 2, 3), 0)];
    assert!(c.sound() && !c.held_back() && !c.refused(true));
    assert_eq!(c.headline(), Headline::Valid { total: 1, here: 0 });
    c.reused = vec![reuse(vec![0])];
    assert!(c.held_back() && !c.sound() && c.refused(true));
    assert_eq!(c.headline(), Headline::Wrong);
}

/// Invariant: The check's headline names the gravest thing it found: a wrong signature or a reused nonce over any other finding, then a stated output that is false, fields that do not match, an output not known, a script not run, and a signature not checked; "valid" only where nothing of these stands.
/// Regression: A milder finding is said first, so a transaction with a wrong signature or a reused nonce reads as one with an output not known, or as valid.
/// Owner: app
#[test]
fn the_headline_names_the_gravest_finding() {
    let valid = || row(0, Verdict::Valid);
    let unchecked = || row(1, Verdict::Unchecked(Unchecked::NoPrevout));
    // Every finding that is no wrong signature, taken away one at a time from the gravest on.
    let mut c = check();
    c.rows = vec![valid(), unchecked()];
    c.not_evaluated = vec![2];
    c.unread = 1;
    c.mismatched = vec![3];
    c.fields_refused = vec![3];
    c.disagree = 1;
    let mut forged = c.clone();
    forged.rows.push(row(4, Verdict::Invalid));
    assert_eq!(forged.headline(), Headline::Wrong);
    let mut reused = c.clone();
    reused.reused = vec![reuse(vec![0, 1])];
    assert_eq!(reused.headline(), Headline::Wrong);

    assert_eq!(c.headline(), Headline::Disagree(1));
    c.disagree = 0;
    assert_eq!(c.headline(), Headline::FieldsRefused);
    c.mismatched = vec![3, 5];
    assert_eq!(c.headline(), Headline::WitnessWrong);
    (c.mismatched, c.fields_refused) = (Vec::new(), Vec::new());
    assert_eq!(c.headline(), Headline::Unread(1));
    c.unread = 0;
    assert_eq!(c.headline(), Headline::ScriptNotRun);
    c.not_evaluated = Vec::new();
    let one = Headline::Unchecked {
        unchecked: 1,
        total: 2,
    };
    assert_eq!(c.headline(), one);
    c.rows = vec![valid()];
    assert_eq!(c.headline(), Headline::Valid { total: 1, here: 0 });
    c.rows = Vec::new();
    assert_eq!(c.headline(), Headline::NoSignatures);
}

/// A PSBT of one input whose taproot key path states the key of `bip340_vector_0` and its place.
fn one_input_psbt(states_place: bool) -> faraday_psbt::Psbt {
    use faraday_psbt::bitcoin::{
        Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Witness, absolute, bip32,
        transaction,
    };
    let tx = Transaction {
        version: transaction::Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::null(),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::MAX,
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(1000),
            script_pubkey: ScriptBuf::new(),
        }],
    };
    let mut inner = faraday_psbt::bitcoin::Psbt::from_unsigned_tx(tx).unwrap();
    if states_place {
        let SigKey::Schnorr(x) = bip340_vector_0().key else {
            unreachable!()
        };
        inner.inputs[0].tap_internal_key = Some(x);
        inner.inputs[0].tap_key_origins.insert(
            x,
            (
                Vec::new(),
                (
                    bip32::Fingerprint::from([1, 2, 3, 4]),
                    bip32::DerivationPath::master(),
                ),
            ),
        );
    }
    faraday_psbt::Psbt::parse_bytes(faraday_app_test::test_compute(), &inner.serialize()).unwrap()
}

/// Invariant: A signature enters the nonce history only where its key is proved here at the place the input states: a file's own key with a fingerprint it states is never kept on its word.
/// Regression: A file could fill the history with keys of its own, or cost a derivation with a signature that is false (main's `Session::nonce_check`, the filter on `of_signature`).
/// Owner: app
#[test]
fn a_signature_is_kept_only_where_its_key_is_proved_here() {
    let mut sig = bip340_vector_0();
    sig.fingerprint = Some(faraday_bip::keys::Fingerprint([1, 2, 3, 4]));
    fn work<'a>(psbt: &'a faraday_psbt::Psbt, sig: &SignaturePresent) -> Worked<'a> {
        Worked {
            psbt,
            signatures: vec![InputSignatures {
                index: 0,
                signatures: vec![sig.clone()],
            }],
            made: &[],
        }
    }

    let psbt = one_input_psbt(true);
    let mut asked = 0;
    let proved = make(work(&psbt, &sig), |fp, _, _| {
        asked += 1;
        assert_eq!(fp, faraday_bip::keys::Fingerprint([1, 2, 3, 4]));
        true
    });
    assert_eq!((asked, proved.rows.len()), (1, 1));
    assert!(proved.rows[0].entry.is_some());

    let refused = make(work(&psbt, &sig), |_, _, _| false);
    assert!(refused.rows[0].entry.is_none());

    // An input that states no place is never asked, and its signature is not kept.
    let unplaced = one_input_psbt(false);
    let none = make(work(&unplaced, &sig), |_, _, _| panic!("asked"));
    assert!(none.rows[0].entry.is_none());
}

/// Invariant: The record of a check's nonces is keyed by the SHA-256 of the unsigned transaction, as `main` keyed it, so a transaction checked again finds its record.
/// Regression: The key taken from elsewhere (the txid, a double SHA-256 shown reversed) wrote a second record for a transaction already remembered (main's `memory::tx_hash`).
/// Owner: app
#[test]
fn the_records_key_is_the_hash_of_the_unsigned_transaction() {
    let psbt = one_input_psbt(true);
    let check = make(
        Worked {
            psbt: &psbt,
            signatures: Vec::new(),
            made: &[],
        },
        |_, _, _| false,
    );
    let serialized = faraday_psbt::bitcoin::consensus::encode::serialize(&psbt.inner().unsigned_tx);
    assert_eq!(check.tx, faraday_crypto::sha256(&serialized));
    assert_ne!(check.tx, psbt.unsigned_tx().compute_txid().to_byte_array());
}

/// Invariant: A signature a key held here recomputed is read as made by that nonce rule, one no rule reproduces is wrong, and one nobody could match says why (no origin, finalized, not run).
/// Regression: A signature matched to a recompute of another input, key or signature would be passed as made here (main's `Session::nonce_check`).
/// Owner: app
#[test]
fn a_recomputed_signature_is_matched_by_input_key_leaf_and_bytes() {
    let psbt = one_input_psbt(false);
    let sig = bip340_vector_0();
    let determinism = |input: usize, signature: Vec<u8>, mode| Determinism {
        input,
        key: sig.key.clone(),
        leaf: None,
        fingerprint: faraday_bip::keys::Fingerprint([1, 2, 3, 4]),
        signature,
        hashed: true,
        mode,
    };
    let rows_of = |made: &[Determinism], sig: &SignaturePresent| {
        make(
            Worked {
                psbt: &psbt,
                signatures: vec![InputSignatures {
                    index: 0,
                    signatures: vec![sig.clone()],
                }],
                made,
            },
            |_, _, _| false,
        )
        .rows
        .remove(0)
    };

    let made = [determinism(0, sig.bytes.clone(), Some(NonceMode::Bip340))];
    let row = rows_of(&made, &sig);
    assert_eq!(row.recomputed, Some(Some(NonceMode::Bip340)));
    assert_eq!(row.unmatched, None);
    assert!(!row.wrong());

    let made = [determinism(0, sig.bytes.clone(), None)];
    assert!(rows_of(&made, &sig).wrong());

    // Another input's, or another signature's, recompute does not match.
    let made = [
        determinism(1, sig.bytes.clone(), Some(NonceMode::Bip340)),
        determinism(0, vec![0; 64], Some(NonceMode::Bip340)),
    ];
    let row = rows_of(&made, &sig);
    assert_eq!(row.recomputed, None);
    assert_eq!(row.unmatched, Some(Unmatched::NoOrigin));

    let mut left_out = sig.clone();
    left_out.origin_left_out = true;
    assert_eq!(rows_of(&[], &left_out).unmatched, Some(Unmatched::NotRun));

    let mut finalized = sig;
    finalized.fingerprint = Some(faraday_bip::keys::Fingerprint([1, 2, 3, 4]));
    finalized.ours = true;
    finalized.finalized = true;
    assert_eq!(
        rows_of(&[], &finalized).unmatched,
        Some(Unmatched::Finalized)
    );
}

const ORIGINAL: &str = include_str!("../../../../tools/vectors/psbt/bump-core-original.psbt");
const REPLACEMENT: &str = include_str!("../../../../tools/vectors/psbt/bump-core-replacement.psbt");
const ORIGINAL_TX: &str = include_str!("../../../../tools/vectors/psbt/bump-core-original.tx");

fn read(text: &str) -> faraday_psbt::Psbt {
    faraday_psbt::Psbt::read(faraday_app_test::test_compute(), text.trim().as_bytes()).unwrap()
}

fn spent(p: &faraday_psbt::Psbt) -> Vec<faraday_psbt::bitcoin::OutPoint> {
    let mut v: Vec<_> = p
        .unsigned_tx()
        .input
        .iter()
        .map(|i| i.previous_output)
        .collect();
    v.sort();
    v
}

fn review<'a>(
    open: &'a faraday_psbt::Psbt,
    seen: &'a faraday_psbt::Inspection,
    files: &'a [Held<'a>],
) -> Review<'a> {
    Review {
        open,
        open_v2: false,
        inspection: seen,
        files,
        loaded: &[],
    }
}

/// Bitcoin Core's original payment as a file of Files, whose facts are those kept when it came in.
fn held<'a>(
    name: &'a str,
    kind: Kind<'a>,
    outpoints: &'a [faraday_psbt::bitcoin::OutPoint],
    p: &faraday_psbt::Psbt,
) -> Held<'a> {
    Held {
        name,
        kind,
        outpoints,
        unsigned_txid: Some(p.unsigned_tx().compute_txid()),
    }
}

/// Invariant: Only another transaction that spends one of the review's outpoints counts, once for each transaction (a PSBT standing for a finished one), never the review's own, and in Files' order.
/// Regression: A file that spends nothing in common, the review's own file, or a transaction held twice listed as another transaction (main's `check_others::counting`, COMPARE.md §4.1).
/// Owner: app
#[test]
fn only_other_transactions_sharing_an_outpoint_count_once_each() {
    let original = read(ORIGINAL);
    let replacement = read(REPLACEMENT);
    let (o_spent, r_spent) = (spent(&original), spent(&replacement));
    let o_id = original.unsigned_tx().compute_txid();
    let r_id = replacement.unsigned_tx().compute_txid();
    let unrelated = [faraday_psbt::bitcoin::OutPoint::null()];
    let files = [
        held("tx.txt", Kind::Transaction(b""), &o_spent, &original),
        held("replacement.psbt", Kind::Psbt(b""), &r_spent, &replacement),
        held("original.psbt", Kind::Psbt(b""), &o_spent, &original),
        held("again.psbt", Kind::Psbt(b""), &o_spent, &original),
        held("other.psbt", Kind::Psbt(b""), &unrelated, &original),
        Held {
            kind: Kind::Other,
            ..held("note.txt", Kind::Psbt(b""), &o_spent, &original)
        },
        Held {
            unsigned_txid: None,
            ..held("unread.psbt", Kind::Psbt(b""), &o_spent, &original)
        },
    ];
    // Reviewing the replacement: the original counts once, as its PSBT (place 2) and not the
    // finished transaction before it (place 0), and the replacement's own file never does.
    assert_eq!(counting(&files, r_id, &r_spent), vec![(2, o_id)]);
    // Nothing in common: none.
    assert!(counting(&files, r_id, &unrelated[..0]).is_empty());
    // A review that is neither: both count, in Files' order.
    let third = faraday_psbt::bitcoin::Txid::from_byte_array([9; 32]);
    assert_eq!(
        counting(&files, third, &r_spent),
        vec![(1, r_id)]
            .into_iter()
            .chain([(2, o_id)])
            .collect::<Vec<_>>()
    );
    assert!(shares(&o_spent, &r_spent) && !shares(&o_spent, &unrelated));
}

/// Invariant: Bitcoin Core's pair is judged as it is without the key loaded (it cannot be told), from the original's PSBT or from its finished transaction, and the result names the file it came from.
/// Regression: The original read from the wrong bytes or as the wrong version (a finished transaction as a PSBT, a PSBT as a finished one), or its result filed under another file, gave no result or another one (main's `check_others::make`; `faraday-psbt`'s bump tests on the same vectors).
/// Owner: app
#[test]
fn bitcoin_cores_original_is_judged_from_its_psbt_and_from_its_finished_transaction() {
    let c = faraday_app_test::test_compute();
    let original = read(ORIGINAL);
    let replacement = read(REPLACEMENT);
    let o_spent = spent(&original);
    let look = |p: &faraday_psbt::Psbt| {
        faraday_psbt::inspect(
            faraday_app_test::test_compute(),
            p,
            &faraday_psbt::Context {
                network: faraday_bip::keys::Network::Regtest,
                keys: &[],
                wallets: &[],
                musig_session: None,
            },
        )
    };
    let seen = look(&replacement);
    let tx_bytes = faraday_crypto::hex::decode_vec(ORIGINAL_TX.trim()).unwrap();
    let files = [
        held(
            "a.psbt",
            Kind::Psbt(ORIGINAL.trim().as_bytes()),
            &o_spent,
            &original,
        ),
        held("a.tx", Kind::Transaction(&tx_bytes), &o_spent, &original),
    ];
    let mut by_psbt = judge_others(c, &review(&replacement, &seen, &files[..1]), look, |_| {
        Vec::new()
    });
    assert_eq!(by_psbt.len(), 1);
    let one = by_psbt.remove(0);
    assert_eq!((one.index, one.name.as_str()), (0, "a.psbt"));
    assert_eq!(one.txid, original.unsigned_tx().compute_txid());
    assert_eq!(one.outcome, faraday_psbt::bump::Outcome::CannotTell);

    // The same transaction, finished: its amounts come from the review.
    let by_tx = judge_others(c, &review(&replacement, &seen, &files[1..]), look, |_| {
        Vec::new()
    });
    assert_eq!(by_tx.len(), 1);
    assert_eq!(by_tx[0].outcome, one.outcome);
    assert_eq!(by_tx[0].bump.original_fee, one.bump.original_fee);
    assert!(by_tx[0].bump.original_fee.is_some());

    // A file that is neither reads as nothing.
    let junk = [held("j", Kind::Psbt(b"junk"), &o_spent, &original)];
    assert!(judge_others(c, &review(&replacement, &seen, &junk), look, |_| Vec::new()).is_empty());
}
