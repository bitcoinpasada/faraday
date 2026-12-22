//! What a file does to the spend it is collected into: a signature that is wrong, a key's origin
//! that is false, statements that cannot be told apart, and the version the PSBT goes out in.

use faraday_app_test::{TestView, test_compute};
use faraday_bip::bitcoin::{self, ScriptBuf, Witness};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::StepFlow;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_testkit::{kits, spend, test_seeds};

use crate::finish_tests::put_and_checked;
use crate::review_tests::{at_review, tweaked};
use crate::{Cause, Own, Problem, Spend};

/// A taproot multisig spend with a signature on its script path (`tools/vectors/psbt/`).
const TAPMULTI: &str = include_str!("../../../../tools/vectors/psbt/wallet-tapmulti-signed.psbt");

/// The Savings wallet, one of its keys loaded.
fn savings() -> TestView {
    TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone())
}

/// `bytes` collected as "cosigner.psbt": why it was refused, and the files it put out.
fn collected(s: &mut Spend, tv: &TestView, bytes: Vec<u8>) -> (Option<Problem>, Vec<String>) {
    let fx = s.own(
        Own::Collect {
            name: Text::of("cosigner.psbt"),
            bytes: Bytes::new(bytes),
        },
        &tv.ctx(),
    );
    let puts = put_and_checked(fx).0;
    let open = Spend::open(s).expect("opened");
    (open.work.error.clone(), puts)
}

/// The masters the open spend counts as having signed, and those still to sign.
fn tally(s: &Spend) -> (Vec<Fingerprint>, Vec<Fingerprint>) {
    let w = &s.open().expect("opened").work;
    (w.signers.clone(), w.to_sign.clone())
}

/// Invariant: A cosigner's file with a signature that does not verify is refused by its name: the spend's PSBT stays as it was, no one is counted as having signed, and no part file goes out.
/// Regression: The merged file is kept before its signatures are checked, so a wrong signature goes on to the next signer in the part file.
/// Owner: app
#[test]
fn a_file_with_a_wrong_signature_changes_nothing() {
    let tv = savings();
    let (plain, cosigned) = spend().expect("the Savings spend");
    let wrong = tweaked(&cosigned, |p| {
        for sig in p.inputs[0].partial_sigs.values_mut() {
            let mut raw = sig.signature.serialize_compact();
            raw[63] ^= 1;
            sig.signature = bitcoin::secp256k1::ecdsa::Signature::from_compact(&raw)
                .expect("a signature's form");
        }
    });
    let mut s = at_review(&tv, plain);
    let before = s.open().expect("opened").work.spend.psbt.clone();
    let (why, puts) = collected(&mut s, &tv, wrong);
    let named = Cause::BadSignature("cosigner.psbt".into());
    assert_eq!(why, Some(Problem::Refused(named)));
    assert!(puts.is_empty(), "{puts:?}");
    assert_eq!(s.open().expect("opened").work.spend.psbt, before);
    assert!(tally(&s).0.is_empty());
}

/// Invariant: A valid signature counts for a cosigner only where the wallet's own key of that cosigner is the one that signed: one stated under another cosigner's origin counts for neither, and that cosigner is still to sign.
/// Regression: The tally takes the master a file states beside a key, so one signature is counted as another cosigner's and a spend reads as further along than it is.
/// Owner: app
#[test]
fn a_signature_under_another_cosigners_origin_is_not_counted() {
    let tv = savings();
    let (_, cosigned) = spend().expect("the Savings spend");
    let (signed, _) = tally(&at_review(&tv, cosigned.clone()));
    let [signer] = signed[..] else {
        panic!("one cosigner signed: {signed:?}");
    };
    let mut other = None;
    let false_origin = tweaked(&cosigned, |p| {
        let input = &mut p.inputs[0];
        let key = input.partial_sigs.keys().next().expect("a signature").inner;
        let origin = input
            .bip32_derivation
            .iter()
            .find(|(k, _)| **k != key)
            .map(|(_, origin)| origin.clone())
            .expect("another cosigner");
        other = Some(Fingerprint::from(origin.0));
        input.bip32_derivation.insert(key, origin);
    });
    let (signers, to_sign) = tally(&at_review(&tv, false_origin));
    assert!(signers.is_empty(), "{signers:?}");
    let other = other.expect("another cosigner");
    assert_ne!(other, signer);
    assert!(to_sign.contains(&other), "{to_sign:?}");
}

/// The taproot spend with its first input changed by `f`.
fn taproot(f: impl FnOnce(&mut bitcoin::psbt::Input)) -> Vec<u8> {
    let psbt = faraday_psbt::Psbt::parse_base64(test_compute(), TAPMULTI.trim()).expect("a PSBT");
    tweaked(&psbt.to_bytes(), |p| f(&mut p.inputs[0]))
}

/// The first input states no output: nothing on it can be checked.
fn unstated(input: &mut bitcoin::psbt::Input) {
    input.witness_utxo = None;
    input.non_witness_utxo = None;
}

/// Invariant: Where the spend and a file differ on an input and nothing states the output it spends, so neither can be told right, the file is refused for what differs (a signature the spend lacks, the script of a control block, a final witness) and the spend keeps its own.
/// Regression: The merge takes the file's value where two differ, so a file from the online side replaces a signature, a script or a final witness of the spend's own unseen.
/// Owner: app
#[test]
fn a_file_that_differs_where_nothing_can_tell_is_refused() {
    let tv = TestView::demo();
    let final_witness = |item: u8| {
        move |i: &mut bitcoin::psbt::Input| {
            unstated(i);
            i.final_script_witness = Some(Witness::from_slice(&[[item; 64]]));
        }
    };
    let named = || String::from("cosigner.psbt");
    let cases = [
        (
            taproot(|i| {
                unstated(i);
                i.tap_script_sigs.clear();
            }),
            taproot(unstated),
            Cause::SignatureUnchecked(named(), 0),
        ),
        (
            taproot(unstated),
            taproot(|i| {
                unstated(i);
                for (script, _) in i.tap_scripts.values_mut() {
                    *script = ScriptBuf::from_bytes(vec![0x51]);
                }
            }),
            Cause::ScriptsDiffer(named(), 0),
        ),
        (
            taproot(final_witness(1)),
            taproot(final_witness(2)),
            Cause::FinalsDiffer(named(), 0),
        ),
    ];
    for (own, file, why) in cases {
        let mut s = at_review(&tv, own);
        let before = s.open().expect("opened").work.spend.psbt.clone();
        let (said, _) = collected(&mut s, &tv, file);
        assert_eq!(said, Some(Problem::Refused(why)));
        assert_eq!(s.open().expect("opened").work.spend.psbt, before);
    }
}

/// Invariant: A script a file gives for a control block of the spend's that the output does not commit to does not take the place of the spend's own, which it does commit to.
/// Regression: The merge keeps the file's script, so the spend holds a script no node accepts beside a good signature and is never finished.
/// Owner: app
#[test]
fn a_files_false_script_does_not_replace_the_spends_own() {
    let tv = TestView::demo();
    let mut s = at_review(&tv, taproot(|_| {}));
    let scripts = |s: &Spend| {
        let w = &s.open().expect("opened").work;
        w.spend.psbt.inner().inputs[0].tap_scripts.clone()
    };
    let before = scripts(&s);
    assert!(!before.is_empty());
    let file = taproot(|i| {
        for (script, _) in i.tap_scripts.values_mut() {
            *script = ScriptBuf::from_bytes(vec![0x51]);
        }
    });
    let _ = collected(&mut s, &tv, file);
    assert_eq!(scripts(&s), before);
}

/// Invariant: A spend opened from a version 2 PSBT gives its part file as version 2, with the signature a cosigner's version 0 copy brought.
/// Regression: The spend is written as the version 0 PSBT it is signed as, which the coordinator that made a version 2 one does not read.
/// Owner: app
#[test]
fn a_version_2_psbt_goes_out_as_version_2_with_its_signatures() {
    use faraday_psbt::v2::PsbtV2;
    let c = test_compute();
    let tv = savings();
    let (plain, cosigned) = spend().expect("the Savings spend");
    let read = |bytes: &[u8]| faraday_psbt::Psbt::parse_bytes(c, bytes).expect("a PSBT");
    let mut s = at_review(&tv, PsbtV2::from_v0(c, &read(&plain)).to_bytes());
    let (why, puts) = collected(&mut s, &tv, cosigned.clone());
    assert_eq!(why, None);
    assert_eq!(puts, ["spend-part.psbt"]);
    let out = s.open().expect("opened").work.spend.out_bytes();
    let out = PsbtV2::parse_bytes(c, &out.expect("written")).expect("a version 2 PSBT");
    let signed = out.to_v0(c).expect("its version 0 form");
    let want = read(&cosigned).inner().inputs[0].partial_sigs.clone();
    assert_eq!(signed.inner().inputs[0].partial_sigs, want);
}

/// Invariant: A wallet loaded after Check was passed without it owes its Check: Sign here asks the session for nothing and opens Check.
/// Regression: Check stays done from before the wallet came, so a spend is signed for a wallet whose addresses nobody compared.
/// Owner: app
#[test]
fn a_wallet_that_comes_after_check_owes_its_own() {
    use crate::Step;
    use faraday_kernel::shared::{AnyChange, session::Change};
    let kit = kits()[1].clone();
    let key = || TestView::demo().with_key(test_seeds()[0]);
    let mut s =
        crate::sign_tests::reviewed(&key(), faraday_testkit::unsigned(&kit).expect("a spend"));
    let signs = |s: &mut Spend, tv: &TestView| {
        let fx = s.own(Own::Press(crate::Press::SignHere), &tv.ctx());
        let changes = faraday_app_test::seen(fx).changes.into_iter();
        changes
            .map(|c| faraday_app_test::changed(c).0)
            .any(|c| matches!(c, AnyChange::Session(Change::Sign(_))))
    };
    let mut with = key().with_loaded_wallet(kit);
    with.edit_session();
    assert!(!signs(&mut s, &with));
    assert_eq!(s.at(), Step::Check);
    // Without the wallet the same spend signs.
    let same = key();
    let bytes = faraday_testkit::unsigned(&kits()[1]).expect("a spend");
    assert!(signs(&mut crate::sign_tests::reviewed(&same, bytes), &same));
}
