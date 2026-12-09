//! The text file coordinators hand a signer to register a multisig
//! wallet: Coldcard's format, which Sparrow, Nunchuk and Specter all
//! write and read.
//!
//! ```text
//! Name: My wallet
//! Policy: 2 of 3
//! Derivation: m/48'/1'/0'/2'
//! Format: P2WSH
//!
//! 73c5da0a: tpub…
//! 3f635a63: tpub…
//! b8688df1: tpub…
//! ```
//!
//! The file states the quorum, the script form (a file with no `Format:`
//! line is P2SH, as Coldcard reads it) and one
//! `fingerprint: xpub` line per cosigner. A `Derivation:` line applies
//! to every key after it, so a wallet whose cosigners sit at different
//! paths writes one before each key. `#` comments and blank lines are
//! ignored, and `Name:` is the wallet's name, which the device shows
//! on Home in place of the wallet's shape.
//!
//! Every coordinator that writes this file sorts the keys in the script,
//! so the policy built here is always `sortedmulti`.
//!
//! The keys may be written as plain `xpub`/`tpub`, or with SLIP-132
//! version bytes: the single-signature `ypub`/`zpub`/`upub`/`vpub`, or
//! the multisignature `Ypub`/`Zpub`/`Upub`/`Vpub` Coldcard, Nunchuk and
//! Specter write for P2SH-P2WSH and P2WSH. Each is read back to its
//! BIP-32 form before the policy is built, so the wallet is the same
//! whichever spelling the file used; but a version that names another
//! script than the `Format:` line's (a `zpub`, a single-key version, in
//! a P2WSH file; a `Ypub` in a P2WSH one) is refused as [`Error::Key`],
//! never converted silently ([`slip132_mismatch`] says which key).

use alloc::vec::Vec;

use faraday_text::{Text, text};

use faraday_crypto::work::Compute;

use crate::origin::{KeyOrigin, Path};
use crate::policy::{Error, WalletPolicy};
use crate::slip132::{self, Mismatch, Script};

/// The most cosigner lines read: fifteen, the most keys a multisig
/// policy takes (`OP_CHECKMULTISIG`'s limit, [`Error::Threshold`]). A
/// file with more is refused at the sixteenth, before its other keys
/// are decoded, so a long file costs no more than a wallet does.
pub const MAX_KEYS: usize = 15;

/// Costs a parse of the policy and its keys: reads a coordinator's
/// multisig config as a wallet policy.
pub fn parse(c: &Compute, text: &str) -> Result<WalletPolicy, Error> {
    parse_named(c, text).map(|(policy, _)| policy)
}

/// Costs a parse of the policy and its keys: the same, with the `Name:`
/// line the file carries, where it has one and it is not empty.
pub fn parse_named(c: &Compute, text: &str) -> Result<(WalletPolicy, Option<Text>), Error> {
    let mut name: Option<Text> = None;
    let mut threshold = 0usize;
    let mut total = 0usize;
    let mut wrapper: Option<&str> = None;
    let mut derivation: Option<Text> = None;
    let mut keys: Vec<Text> = Vec::new();
    let mut named: Vec<Option<Script>> = Vec::new();

    let mut seen = [false; 3];
    let mut once = |i: usize| -> Result<(), Error> {
        // A header that repeats is ambiguous, and is refused rather than
        // overwritten. `Derivation` is not one: a config may give each
        // cosigner its own.
        if core::mem::replace(&mut seen[i], true) {
            return Err(Error::Key);
        }
        Ok(())
    };

    for line in text.lines() {
        let line = match line.split_once('#') {
            Some((head, _)) => head,
            None => line,
        }
        .trim();
        if line.is_empty() {
            continue;
        }
        let Some((label, value)) = line.split_once(':') else {
            return Err(Error::Key);
        };
        let (label, value) = (label.trim(), value.trim());
        if label.eq_ignore_ascii_case("name") {
            once(0)?;
            if !value.is_empty() {
                name = Some(Text::of(value));
            }
            continue;
        } else if label.eq_ignore_ascii_case("policy") {
            once(1)?;
            let (m, n) = quorum(value).ok_or(Error::Threshold)?;
            threshold = m;
            total = n;
        } else if label.eq_ignore_ascii_case("derivation") {
            derivation = Some(Text::of(path_body(value)));
        } else if label.eq_ignore_ascii_case("format") {
            once(2)?;
            wrapper = Some(wrapper_of(value).ok_or(Error::Template)?);
        } else if is_fingerprint(label) {
            if keys.len() == MAX_KEYS {
                return Err(Error::Threshold);
            }
            let path = derivation.as_deref().ok_or(Error::Derivation)?;
            // A key at the master has no steps and is written `[fp]`,
            // which a config's `Derivation: m` does not say.
            let path = Path::parse_steps(path).map_err(|_| Error::Derivation)?;
            let fingerprint = label.parse().map_err(|_| Error::Key)?;
            let key = slip132::decode(value).map_err(|_| Error::Key)?;
            keys.push(text!(
                "{}{}",
                KeyOrigin::new(fingerprint, path),
                key.plain.as_str()
            ));
            named.push(key.named);
        } else {
            return Err(Error::Key);
        }
    }

    // No `Format:` line is P2SH, as Coldcard reads it.
    let wrapper = wrapper.unwrap_or("sh");
    if keys.is_empty() {
        return Err(Error::Placeholder);
    }
    if total != keys.len() {
        return Err(Error::Placeholder);
    }
    if threshold == 0 || threshold > keys.len() {
        return Err(Error::Threshold);
    }

    let mut args = Text::new();
    for i in 0..keys.len() {
        if i > 0 {
            args.push(',');
        }
        args.push_str(&text!("@{i}{}", crate::policy::TEMPLATE_SUFFIX));
    }
    let template = match wrapper {
        "sh(wsh" => text!("sh(wsh(sortedmulti({threshold},{})))", args.as_str()),
        "sh" => text!("sh(sortedmulti({threshold},{}))", args.as_str()),
        _ => text!("wsh(sortedmulti({threshold},{}))", args.as_str()),
    };
    let refs: Vec<&str> = keys.iter().map(Text::as_str).collect();
    let policy = WalletPolicy::from_parts(c, &template, &refs)?;
    let around = script_of(wrapper);
    if named.iter().any(|n| !slip132::agrees(*n, around)) {
        return Err(Error::Key);
    }
    Ok((policy, name))
}

/// The script type a `Format:` wrapper is.
fn script_of(wrapper: &str) -> Script {
    match wrapper {
        "sh(wsh" => Script::NestedMultisig,
        "sh" => Script::LegacyMultisig,
        _ => Script::NativeMultisig,
    }
}

/// The first key of a config whose SLIP-132 version names another
/// script than its `Format:` line, which [`parse`] refuses as
/// [`Error::Key`]; `None` when there is none, or the `Format:` is one
/// no script here is (a file with no `Format:` line is P2SH). Costs a
/// base58 decode per key, of the first [`MAX_KEYS`].
pub fn slip132_mismatch(text: &str) -> Option<Mismatch> {
    let mut around = Some(Script::LegacyMultisig);
    let mut keys = Vec::new();
    for line in text.lines() {
        let line = match line.split_once('#') {
            Some((head, _)) => head,
            None => line,
        };
        let Some((label, value)) = line.split_once(':') else {
            continue;
        };
        let label = label.trim();
        if label.eq_ignore_ascii_case("format") {
            around = wrapper_of(value).map(script_of);
        } else if is_fingerprint(label) && keys.len() < MAX_KEYS {
            keys.push(value.trim());
        }
    }
    let around = around?;
    keys.into_iter().find_map(|k| {
        let named = slip132::decode(k).ok()?.named?;
        (!slip132::agrees(Some(named), around)).then(|| Mismatch {
            key: Text::of(k),
            named,
            around,
        })
    })
}

/// Whether `text` reads as one of these files: the first line that says
/// anything is one of the four headers the format defines.
pub fn looks_like_config(text: &str) -> bool {
    for line in text.lines() {
        let line = match line.split_once('#') {
            Some((head, _)) => head,
            None => line,
        }
        .trim();
        if line.is_empty() {
            continue;
        }
        let Some((label, _)) = line.split_once(':') else {
            return false;
        };
        return ["name", "policy", "derivation", "format"]
            .iter()
            .any(|h| label.trim().eq_ignore_ascii_case(h));
    }
    false
}

/// `2 of 3`, and the `2/3` some coordinators write instead.
fn quorum(value: &str) -> Option<(usize, usize)> {
    let (m, n) = match value.split_once(" of ") {
        Some(parts) => parts,
        None => value.split_once('/')?,
    };
    Some((m.trim().parse().ok()?, n.trim().parse().ok()?))
}

/// The path without its `m/` head, which is how a key origin writes it;
/// empty for the master's own, `m`.
fn path_body(value: &str) -> &str {
    let value = value.trim();
    if value == "m" {
        return "";
    }
    value.strip_prefix("m/").unwrap_or(value)
}

/// The wrapper a `Format:` value names.
fn wrapper_of(value: &str) -> Option<&'static str> {
    let value = value.trim();
    for (name, wrapper) in [
        ("P2WSH", "wsh"),
        ("P2SH-P2WSH", "sh(wsh"),
        ("P2WSH-P2SH", "sh(wsh"),
        ("P2SH", "sh"),
    ] {
        if value.eq_ignore_ascii_case(name) {
            return Some(wrapper);
        }
    }
    None
}

/// Whether a label is a master fingerprint: eight hex characters.
fn is_fingerprint(label: &str) -> bool {
    label.len() == 8 && label.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "\
Name: Demo
Policy: 2 of 2
Derivation: m/48'/1'/0'/2'

73c5da0a: tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ
3f635a63: tpubDFPtPArj4GzBEFHohegg1Xatrc1Fi9oSox5LzuSRX91miwQxuUrEpBxpvDRsmZYJKYFhgdK3UStsjC8JKXfUbMinjFqiEM4uNwzVaCaHpys
";

    fn with_format(format: &str) -> Text {
        Text::replaced(CONFIG, "Policy:", &text!("Format: {format}\nPolicy:"))
    }

    /// Invariant: A multisig config's P2WSH, P2SH-P2WSH and P2SH formats wrap the same keys and quorum in their own scripts.
    /// Regression: A format name is mapped to another script, so the wallet's addresses are not the coordinator's.
    /// Owner: domain
    #[test]
    fn the_three_script_forms_wrap_the_same_keys() {
        let c = Compute::unchecked();
        for (format, head) in [
            ("P2WSH", "wsh(sortedmulti(2,"),
            ("P2SH-P2WSH", "sh(wsh(sortedmulti(2,"),
            ("P2WSH-P2SH", "sh(wsh(sortedmulti(2,"),
            ("P2SH", "sh(sortedmulti(2,"),
        ] {
            let policy = parse(&c, &with_format(format)).expect(format);
            assert!(
                policy.to_descriptor().starts_with(head),
                "{format}: {}",
                &*policy.to_descriptor()
            );
            assert_eq!(policy.quorum(), Some((2, 2)));
        }
    }

    /// Invariant: A multisig config with no format line reads as P2SH.
    /// Regression: A config with no format is read as P2WSH, so a legacy wallet's addresses are not its own.
    /// Owner: domain
    #[test]
    fn a_config_without_a_format_reads_as_p2sh() {
        // F263.
        let c = Compute::unchecked();
        let policy = parse(&c, CONFIG).expect("no Format line");
        assert_eq!(policy, parse(&c, &with_format("P2SH")).unwrap());
        assert!(
            policy.to_descriptor().starts_with("sh(sortedmulti(2,"),
            "{}",
            &*policy.to_descriptor()
        );
        assert_eq!(policy.quorum(), Some((2, 2)));
    }

    /// Invariant: A multisig config whose quorum its keys cannot meet, or whose format names no multisig script, is refused.
    /// Regression: The quorum is not compared with the keys listed, or an unknown format falls back to a script.
    /// Owner: domain
    #[test]
    fn a_config_with_a_quorum_it_cannot_meet_or_a_format_no_script_matches_is_refused() {
        let c = Compute::unchecked();
        assert_eq!(
            parse(
                &c,
                &Text::replaced(&with_format("P2WSH"), "2 of 2", "3 of 2")
            ),
            Err(Error::Threshold)
        );
        assert_eq!(
            parse(
                &c,
                &Text::replaced(&with_format("P2WSH"), "2 of 2", "2 of 3")
            ),
            Err(Error::Placeholder),
            "a quorum that names more keys than the file lists"
        );
        assert_eq!(
            parse(&c, &with_format("P2TR")),
            Err(Error::Template),
            "a format no multisig script here pays to"
        );
    }

    /// A P2WSH config of `n` distinct cosigners, two of them needed.
    fn config_of(n: usize) -> Text {
        use bitcoin::NetworkKind;
        use bitcoin::bip32::{Xpriv, Xpub};
        let secp = bitcoin::secp256k1::Secp256k1::new();
        let mut text = text!("Policy: 2 of {n}\nDerivation: m/48'/1'/0'/2'\nFormat: P2WSH\n");
        for i in 0..n {
            let xpriv = Xpriv::new_master(NetworkKind::Test, &[i as u8 + 1; 32]).unwrap();
            let xpub = Xpub::from_priv(&secp, &xpriv);
            text.push_str(&text!("{}: {xpub}\n", xpub.fingerprint()));
        }
        text
    }

    /// Invariant: A multisig config of more cosigners than a multisig script takes is refused, however long the file.
    /// Regression: The cosigner count is not bounded, so a long file is read key by key at a cost that stalls the device.
    /// Owner: domain
    /// A config of the most cosigners a multisig takes is read; one more
    /// is refused at that key, and so is a file of thousands.
    #[test]
    fn a_config_of_more_cosigners_than_a_multisig_takes_is_refused() {
        let c = Compute::unchecked();
        let most = parse(&c, &config_of(MAX_KEYS)).expect("fifteen cosigners");
        assert_eq!(most.quorum(), Some((2, MAX_KEYS)));
        assert_eq!(parse(&c, &config_of(MAX_KEYS + 1)), Err(Error::Threshold));
        let mut long = config_of(MAX_KEYS + 1);
        let last = Text::of(long.lines().last().unwrap());
        for _ in 0..5000 {
            long.push_str(&last);
            long.push('\n');
        }
        assert_eq!(parse(&c, &long), Err(Error::Threshold));
        assert_eq!(slip132_mismatch(&long), None);
    }

    /// Invariant: A multisig config's key spelled in the SLIP-132 version of the config's own script reads as the same wallet, and one of another script is refused and named.
    /// Regression: A config's SLIP-132 key is converted without checking its version against the format, so a key made for another script is taken (main b0010427e)
    /// Owner: domain
    /// The same key spelled `Vpub` (SLIP-132's P2WSH multisig prefix for a
    /// test network) reads as the same wallet with the same checksum. A
    /// version naming another script, `vpub` (single-key native SegWit)
    /// or `Upub` (P2SH-P2WSH), is refused in a P2WSH file: SLIP-132 says
    /// what the key is for, and a disagreement is not guessed past.
    #[test]
    fn slip132_spellings_of_a_key_read_as_the_same_wallet() {
        let c = Compute::unchecked();
        use bitcoin::base58;

        use crate::xkey;

        let plain = parse(&c, &with_format("P2WSH")).unwrap();
        let tpub = "tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ";
        let respell = |version: [u8; 4]| {
            let mut bytes = xkey::payload(tpub).unwrap();
            bytes[..4].copy_from_slice(&version);
            base58::encode_check(&bytes)
        };
        let vpub_multi = respell([0x02, 0x57, 0x54, 0x83]);
        let vpub_single = respell([0x04, 0x5f, 0x1c, 0xf6]);
        let upub_multi = respell([0x02, 0x42, 0x89, 0xef]);
        assert!(vpub_multi.starts_with("Vpub"), "{vpub_multi}");
        assert!(vpub_single.starts_with("vpub"), "{vpub_single}");
        assert!(upub_multi.starts_with("Upub"), "{upub_multi}");
        let policy = parse(
            &c,
            &Text::replaced(&with_format("P2WSH"), tpub, &vpub_multi),
        )
        .unwrap();
        assert_eq!(policy, plain);
        assert_eq!(policy.checksum(), plain.checksum());
        for other in [&vpub_single, &upub_multi] {
            let text = Text::replaced(&with_format("P2WSH"), tpub, other);
            assert_eq!(parse(&c, &text), Err(Error::Key), "{other}");
            let m = slip132_mismatch(&text).expect("the key that disagrees");
            assert_eq!(m.key, other.as_str());
            assert_eq!(m.around, Script::NativeMultisig);
        }
        // In a P2SH-P2WSH file the `Upub` is the one that agrees.
        let nested = parse(
            &c,
            &Text::replaced(&with_format("P2SH-P2WSH"), tpub, &upub_multi),
        )
        .unwrap();
        assert_eq!(nested, parse(&c, &with_format("P2SH-P2WSH")).unwrap());
        // With no `Format:` line the file is P2SH, so a P2WSH `Vpub` disagrees.
        let bare = Text::replaced(CONFIG, tpub, &vpub_multi);
        assert_eq!(parse(&c, &bare), Err(Error::Key));
        let m = slip132_mismatch(&bare).expect("the key that disagrees");
        assert_eq!(m.around, Script::LegacyMultisig);
        // A `Format:` no script here is has nothing to compare a key with.
        let unknown = Text::replaced(&with_format("P2TR"), tpub, &vpub_multi);
        assert_eq!(slip132_mismatch(&unknown), None);
        assert_eq!(parse(&c, &unknown), Err(Error::Template));
        assert_eq!(slip132_mismatch(&with_format("P2WSH")), None);
        assert_eq!(
            parse(
                &c,
                &Text::replaced(&with_format("P2WSH"), tpub, "tpubnotakey")
            ),
            Err(Error::Key)
        );
    }

    /// Invariant: Only text that starts with a multisig config's own headers or a comment is taken for a config.
    /// Regression: Any text holding a key is taken for a config, so a descriptor file is read by the config reader.
    /// Owner: domain
    #[test]
    fn only_the_four_headers_start_one_of_these_files() {
        assert!(looks_like_config(CONFIG));
        assert!(looks_like_config("# a comment\n\nFormat: P2WSH\n"));
        assert!(!looks_like_config(
            "wsh(sortedmulti(2,@0/**,@1/**))\n[73c5da0a/48'/1'/0'/2']tpub"
        ));
        assert!(!looks_like_config(""));
    }
}
