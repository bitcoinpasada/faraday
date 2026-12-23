//! What a file of the Inbox is to Check a timestamp, told from its bytes once when it comes in
//! (`main`'s `is_proof` and `header_bytes`, which read each file as its cards drew it).

use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{ProofFile, TimestampFile};
use faraday_ots::{Header, Proof};

fn network_of(network: Network) -> faraday_ots::Network {
    match network {
        Network::Mainnet => faraday_ots::Network::Mainnet,
        Network::Testnet => faraday_ots::Network::Testnet3,
        Network::Signet => faraday_ots::Network::Signet,
        Network::Regtest => faraday_ots::Network::Regtest,
    }
}

/// Costs a `Proof::parse` of a file that starts as a proof does: a real one of 3.8 kB came into the
/// Inbox in under 0.1 ms by the clock, this read included, in a release build on the build machine.
/// Whether the bytes are a proof
/// and whether they are a block header; `compared` is the caller's to say. A header is told by its
/// shape, as `main` told it, so that one refused says why; of a file held as a secret, which the
/// caller has found to be binary, only a header `network` takes is one. Both answers let the
/// file's bytes out of the session (`Files::timestamp_bytes`).
pub(crate) fn read(c: &Compute, network: Network, bytes: &[u8], secret: bool) -> TimestampFile {
    let proof = faraday_ots::is_proof(bytes).then(|| match Proof::parse(c, bytes) {
        Ok(_) => ProofFile::Whole,
        Err(e) => ProofFile::Broken(e),
    });
    let header = faraday_ots::header_bytes(bytes, true)
        .is_some_and(|raw| !secret || Header::parse(network_of(network), &raw).is_ok());
    TimestampFile {
        proof,
        header,
        compared: false,
    }
}
