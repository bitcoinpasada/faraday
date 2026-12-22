//! The sample wallets and the Core Lightning samples: a wallet is one the
//! sample keys it names can sign for, its spend is its own, and a
//! `hsm_secret` gives the node it states. The keys are worked out by the
//! `bip39` and `bitcoin` crates.

#![expect(
    clippy::disallowed_types,
    reason = "a test or example builds keys and seeds directly and is not shipped (docs/KEYS.md)"
)]

use crate::common::{PASSPHRASE, compute, unhex};
use faraday_bip::bip39::Language;
use faraday_bip::bitcoin::bip32::{Xpriv, Xpub};
use faraday_bip::bitcoin::secp256k1::Secp256k1;
use faraday_bip::bitcoin::{NetworkKind, ScriptBuf};
use faraday_bip::policy::WalletPolicy;
use faraday_forms::Form;
use faraday_keys::hsm_node::node_from_words;
use faraday_keys::hsm_secret::{needs_passphrase, node_from_file};
use faraday_samples::SAMPLES;
use faraday_samples::types::{SampleForm, SampleKey, SampleKind, SampleWallet};
use faraday_text::secret::SecretText;

fn policy(w: &SampleWallet) -> WalletPolicy {
    faraday_intake::wallet::read_wallet(&compute(), w.text)
        .unwrap_or_else(|e| panic!("{}: {e:?}", w.name))
}

/// The master key of a sample loaded with no passphrase, by the `bip39`
/// and `bitcoin` crates.
#[expect(
    clippy::disallowed_methods,
    reason = "another implementation's master key, to check the samples against (docs/COMPUTE.md §7)"
)]
fn master(sample: &SampleKey) -> Xpriv {
    let seed = match sample.form {
        SampleForm::Form(Form::Words) => {
            bip39::Mnemonic::parse_in_normalized(bip39::Language::English, sample.parts[0])
                .expect("English words")
                .to_seed_normalized("")
                .to_vec()
        }
        SampleForm::Form(Form::HexSeed) => unhex(sample.parts[0]),
        _ => panic!("{}: a wallet's key is words or a hex seed", sample.name),
    };
    Xpriv::new_master(NetworkKind::Test, &seed).expect("a master key")
}

/// Invariant: Each key of a sample wallet is the account key of the sample key it names, and a multisig is of as many keys as its row says.
/// Regression: A sample wallet or a sample key is remade alone, so Load samples adds a wallet its keys cannot sign for.
/// Owner: domain
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "another implementation's account keys, to check the samples against (docs/COMPUTE.md §7)"
)]
fn every_sample_wallet_is_made_of_the_sample_keys_it_names() {
    let secp = Secp256k1::new();
    for w in SAMPLES.wallets {
        let policy = policy(w);
        let mut named: Vec<[u8; 4]> = policy
            .keys()
            .iter()
            .map(|k| k.fingerprint().expect("an origin").0)
            .collect();
        named.sort_unstable();
        let mut loaded = w.keys.to_vec();
        loaded.sort_unstable();
        assert_eq!(named, loaded, "{}", w.name);
        for key in policy.keys() {
            let fp = key.fingerprint().expect("an origin").0;
            let sample = SAMPLES
                .keys
                .iter()
                .find(|k| k.plain == Some(fp))
                .unwrap_or_else(|| panic!("{}: {fp:02x?} is no sample key", w.name));
            let account = master(sample)
                .derive_priv(&secp, key.path().expect("an origin"))
                .expect("an account key");
            assert_eq!(*key.xpub(), Xpub::from_priv(&secp, &account), "{}", w.name);
        }
        match w.kind {
            SampleKind::Multisig { need, total } => {
                let quorum = policy.quorum().or(policy.tapscript_quorum());
                let said = (usize::from(need), usize::from(total));
                assert_eq!(quorum, Some(said), "{}", w.name);
            }
            SampleKind::MuSig(n) => {
                assert_eq!(policy.keys().len(), usize::from(n), "{}", w.name);
            }
            SampleKind::Single | SampleKind::Timelock => {}
        }
    }
}

/// Invariant: Every coin a sample wallet's spend spends is at one of that wallet's addresses.
/// Regression: A wallet is remade and its spend is not, so the sample transaction is another wallet's and cannot be signed.
/// Owner: domain
#[test]
fn every_sample_spend_spends_its_own_wallets_coins() {
    let c = compute();
    for w in SAMPLES.wallets.iter().filter(|w| !w.spend.is_empty()) {
        let policy = policy(w);
        let psbt = faraday_psbt::Psbt::read(&c, w.spend).expect(w.name);
        let own: Vec<ScriptBuf> = [false, true]
            .into_iter()
            .flat_map(|change| (0..10).map(move |i| (change, i)))
            .map(|(change, i)| policy.script_at(&c, change, i).expect("a script"))
            .collect();
        let inputs = &psbt.inner().inputs;
        assert!(!inputs.is_empty(), "{}", w.name);
        for (input, txin) in inputs.iter().zip(&psbt.unsigned_tx().input) {
            let out = input.witness_utxo.as_ref().or_else(|| {
                let vout = txin.previous_output.vout as usize;
                input.non_witness_utxo.as_ref()?.output.get(vout)
            });
            let script = &out.expect("the coin spent").script_pubkey;
            assert!(own.contains(script), "{}", w.name);
        }
    }
}

/// Invariant: Each pair Practice offers to Check a signer is one transaction, sent unsigned and returned signed on every input.
/// Regression: One of a pair is remade alone, so the sample signer is shown as having changed the transaction.
/// Owner: domain
#[test]
fn each_signer_sample_returns_the_transaction_it_was_sent() {
    let c = compute();
    let s = &SAMPLES.inputs;
    for (sent, returned) in [
        (s.signer_sent, s.signer_returned),
        (s.signer_elsewhere_sent, s.signer_elsewhere_returned),
    ] {
        let read = |bytes| faraday_psbt::Psbt::read(&c, bytes).expect("a transaction");
        let (sent, returned) = (read(sent), read(returned));
        assert_eq!(sent.unsigned_tx(), returned.unsigned_tx());
        let signed = |psbt: &faraday_psbt::Psbt| -> Vec<bool> {
            let inputs = psbt.inner().inputs.iter();
            inputs.map(|i| !i.partial_sigs.is_empty()).collect()
        };
        assert!(signed(&sent).iter().all(|s| !s));
        assert!(signed(&returned).iter().all(|s| *s));
    }
}

/// Invariant: Each Core Lightning sample gives the node it states: the files, and the words of every English sample with no passphrase and with `faraday`.
/// Regression: An hsm_secret sample or a words sample is remade and its stated node is not, so Practice refuses its own sample.
/// Owner: domain
#[test]
fn every_core_lightning_sample_gives_the_node_it_states() {
    let c = compute();
    for h in SAMPLES.inputs.hsm {
        let passphrase = if needs_passphrase(h.bytes) {
            PASSPHRASE
        } else {
            ""
        };
        let node = node_from_file(&c, h.bytes, &SecretText::of(passphrase)).expect("a node");
        assert_eq!(*node.public(), h.node);
    }
    let mut derived = Vec::new();
    for k in SAMPLES.keys {
        // The words a person can type: a Seed XOR set's are those its parts make.
        let words = match k.form {
            SampleForm::Form(Form::Words) if k.name != "sample_japanese" => k.parts[0],
            SampleForm::Form(Form::Xor) => k.combined,
            _ => continue,
        };
        for passphrase in ["", PASSPHRASE] {
            let node = node_from_words(&c, Language::English, words, passphrase);
            derived.push(*node.expect(k.name).public());
        }
    }
    derived.sort_unstable();
    let mut stated = SAMPLES.inputs.hsm_words_nodes.to_vec();
    stated.sort_unstable();
    assert_eq!(derived, stated);
}
