//! The mutation sweep of the proof and header readers (docs/spec/07-tests.md §7.4).

use faraday_crypto::work::{Compute, Hooks};
use faraday_ots::{Header, Network, Proof};
use faraday_test_support::sweep;

/// Invariant: No damaged proof or header makes the readers panic, and a proof that reads matches its own file and no other.
/// Regression: A length read from the proof takes bytes past its end, or a value is hashed past the limits the reader set.
/// Owner: domain
#[test]
fn hostile_ots() {
    sweep(
        "ots",
        &[
            include_bytes!("../../../../fuzz/faraday/corpus/ots/06-incomplete.txt.ots"),
            include_bytes!(
                "../../../../fuzz/faraday/corpus/ots/07-known-and-unknown-notary.txt.ots"
            ),
            include_bytes!("../../../../fuzz/faraday/corpus/ots/05-hello-world.txt.ots"),
        ],
        |bytes| {
            let c = Compute::new(Hooks {
                count: |_| {},
                stop: || false,
                progress: |_, _| {},
            });
            let _ = Header::parse(Network::Regtest, bytes);
            let _ = faraday_ots::header_bytes(bytes, true);
            if let Ok(proof) = Proof::parse(&c, bytes) {
                let text =
                    include_str!("../../../../tools/vectors/opentimestamps/headers/358391.hex");
                let raw =
                    faraday_crypto::hex::decode_vec(text.trim()).expect("the recorded header");
                let header = Header::parse(Network::Mainnet, &raw).expect("a real header");
                assert!(proof.verify(&c, proof.file_digest(), &header).file_matches);
                let mut wrong = proof.file_digest().to_vec();
                wrong[0] ^= 1;
                let other = proof.verify(&c, &wrong, &header);
                assert!(!other.file_matches && other.paths.is_empty() && !other.committed());
            }
        },
    );
}
