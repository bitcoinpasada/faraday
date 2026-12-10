//! The path steps the domain's readers of key origins refuse since they
//! read through the one grammar (`faraday_bip::origin`): a step with a
//! sign or a leading zero, a doubled or upper-case `m` head. Each is
//! tried on a real file or key with one field changed; the forms those
//! readers took before (a bare `/` head among them) still read.

use faraday_bip::coldcard::{self, Cosigner};
use faraday_bip::keys::MultisigScriptType;
use faraday_bip::multisig_config;
use faraday_bip::musig::parse_tr_musig;
use faraday_crypto::work::Compute;

const CCXP: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/cc-multisig-keystore-1.json");
const CC_CONFIG: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/cc-multisig-export-1.txt");

/// Invariant: A Coldcard key file's account path with a signed step, a step with a leading zero or a doubled `m/` head gives no cosigner key; one written with no head or a bare `/` gives the key the file states.
/// Regression: Coldcard's reader took the steps of `deriv` as text, so `+0'`, `00'` or `mm//` passed through into a wallet's key origin.
/// Owner: domain
#[test]
fn a_coldcard_account_path_out_of_the_grammar_gives_no_cosigner_key() {
    let p2wsh = Cosigner::Multisig(MultisigScriptType::NativeSegwit);
    let read = coldcard::cosigner_key(CCXP, p2wsh).unwrap();
    for bad in ["m/48'/+1'/0'/2'", "m/48'/01'/0'/2'", "mm//48'/1'/0'/2'"] {
        let file = CCXP.replace("\"m/48'/1'/0'/2'\"", &format!("\"{bad}\""));
        assert_ne!(file, CCXP);
        assert!(coldcard::cosigner_key(&file, p2wsh).is_err(), "{bad}");
    }
    for good in ["48'/1'/0'/2'", "/48'/1'/0'/2'"] {
        let file = CCXP.replace("\"m/48'/1'/0'/2'\"", &format!("\"{good}\""));
        assert_eq!(
            coldcard::cosigner_key(&file, p2wsh).unwrap(),
            read,
            "{good}"
        );
    }
}

/// Invariant: A multisig config whose `Derivation:` has a signed step, a step with a leading zero, an upper-case `M/` or a doubled `m/` head is refused; one with no head or a bare `/` reads as the same wallet.
/// Regression: The config reader trimmed any run of `m`, `M` and `/` and passed the steps through, so a path no other reader takes built a wallet.
/// Owner: domain
#[test]
fn a_multisig_config_derivation_out_of_the_grammar_is_refused() {
    let c = Compute::unchecked();
    let wallet = multisig_config::parse(&c, CC_CONFIG).unwrap();
    let line = "Derivation: m/48'/0'/0'/2'";
    assert!(CC_CONFIG.contains(line));
    for bad in [
        "m/48'/+0'/0'/2'",
        "m/48'/00'/0'/2'",
        "M/48'/0'/0'/2'",
        "mm//48'/0'/0'/2'",
    ] {
        let config = CC_CONFIG.replace(line, &format!("Derivation: {bad}"));
        assert!(multisig_config::parse(&c, &config).is_err(), "{bad}");
    }
    for good in ["48'/0'/0'/2'", "/48'/0'/0'/2'"] {
        let config = CC_CONFIG.replace(line, &format!("Derivation: {good}"));
        let read = multisig_config::parse(&c, &config).unwrap();
        assert_eq!(read.to_descriptor(), wallet.to_descriptor(), "{good}");
    }
}

/// Invariant: A `musig()` participant whose origin has a signed step, a step with a leading zero or an `m/` inside the brackets is refused.
/// Regression: The participant's origin was read by rust-bitcoin's path reader, which takes `+0'`, `00'` and an `m/` head that BIP-380 does not write.
/// Owner: domain
#[test]
fn a_musig_participant_origin_out_of_the_grammar_is_refused() {
    const XPUB: &str = "xpub6FC1fXFP1GXLX5TKtcjHGT4q89SDRehkQLtbKJ2PzWcvbBHtyDsJPLtpLtkGqYNYZdVVAjRQ5kug9CsapegmmeRutpP7PW4u4wVF9JfkDhw";
    const OTHER: &str = "[b2b1f0cf/48'/0'/0'/2']xpub6EWhjpPa6FqrcaPBuGBZRJVjzGJ1ZsMygRF26RwN932Vfkn1gyCiTbECVitBjRCkexEvetLdiqzTcYimmzYxyR1BZ79KNevgt61PDcukmC7";
    let wallet = |origin: &str| format!("tr(musig([6738736c/{origin}]{XPUB},{OTHER})/**)");
    assert!(parse_tr_musig(&wallet("48'/0'/0'/2'")).is_ok());
    for bad in ["48'/+0'/0'/2'", "48'/00'/0'/2'", "m/48'/0'/0'/2'"] {
        assert!(parse_tr_musig(&wallet(bad)).is_err(), "{bad}");
    }
}
