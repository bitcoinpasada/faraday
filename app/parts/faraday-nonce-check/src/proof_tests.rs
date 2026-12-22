//! The history's rule on what is an entry, over a signed spend of the test kit: only a signature
//! under a key proved here is remembered (`docs/FLOWS.md`, Nonce history; F227).

use faraday_app_test::TestView;
use faraday_psbt::Psbt;
use faraday_testkit::{kits, read_psbt, spend, test_seeds};

use crate::check_here;

/// The cosigned Savings spend, and the test seed that signed it.
fn cosigned() -> (Psbt, usize) {
    let (_, bytes) = spend().expect("the savings spend");
    let n = kits()[0].cosigner.expect("Savings has a cosigner");
    (Psbt::from(read_psbt(&bytes).expect("a psbt")), n)
}

/// The file's stated place of every key moved one index on: the same signatures, each under a
/// key the stated master does not derive there.
fn moved(mut psbt: Psbt) -> Psbt {
    use faraday_bip::bitcoin::bip32::ChildNumber;
    for input in &mut psbt.inner_mut().inputs {
        for (_, path) in input.bip32_derivation.values_mut() {
            let mut steps: Vec<ChildNumber> = path.into_iter().copied().collect();
            if let Some(ChildNumber::Normal { index }) = steps.last_mut() {
                *index += 1;
            }
            *path = steps.into();
        }
    }
    psbt
}

/// Invariant: A valid signature is remembered only under a key proved here: the master it names is loaded and derives the signing key at the place the file states. The same signatures, the file stating a place that master does not derive them at, add nothing to the history, and nor does a file whose master is not here.
/// Regression: A file fills the history with keys of its own (a loaded fingerprint stated beside a key it does not derive, or a master not here), so its entries push the device's own out at the cap or let a file claim a key was given away, against F227's proof.
/// Owner: app
#[test]
fn a_file_signed_by_keys_of_its_own_adds_nothing_to_the_history() {
    let (psbt, n) = cosigned();
    let loaded = TestView::device().with_key(test_seeds()[n]);
    let cx = loaded.ctx();
    let proved = check_here(cx.compute, cx.view.session, &psbt);
    assert!(
        !proved.entries().is_empty(),
        "the cosigner's own signatures are entries with its master loaded"
    );
    let false_place = check_here(cx.compute, cx.view.session, &moved(psbt.clone()));
    assert!(
        false_place
            .rows
            .iter()
            .any(|r| r.verdict == faraday_psbt::verify::Verdict::Valid),
        "the signatures still verify"
    );
    assert!(false_place.entries().is_empty());
    let empty = TestView::device();
    let cx = empty.ctx();
    assert!(
        check_here(cx.compute, cx.view.session, &psbt)
            .entries()
            .is_empty()
    );
}

/// Invariant: An ECDSA signature is remembered under its key's x and the x of its nonce point, the signature's first half, so the same nonce in another transaction is met again.
/// Regression: The entry takes the signature's second half, or the key's parity byte with its x, and a key given away by a reused nonce is never found.
/// Owner: app
#[test]
fn an_ecdsa_signature_is_remembered_by_its_keys_x_and_its_nonces() {
    let (psbt, n) = cosigned();
    let (key, sig) = psbt.inner().inputs[0]
        .partial_sigs
        .iter()
        .next()
        .map(|(k, s)| (*k, *s))
        .expect("the cosigner's signature");
    let tv = TestView::device().with_key(test_seeds()[n]);
    let cx = tv.ctx();
    let entries = check_here(cx.compute, cx.view.session, &psbt).entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].key, key.inner.x_only_public_key().0.serialize());
    assert_eq!(entries[0].r[..], sig.signature.serialize_compact()[..32]);
}
