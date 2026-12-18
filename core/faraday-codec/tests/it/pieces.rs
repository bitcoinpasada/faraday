//! The pieces of a wallet's description put back together (`docs/WALLETS.md` §2, §3.2), against
//! Bitcoin Core's addresses for the multisig kinds (`tools/vectors/multisig-check`), Sparrow's
//! published Coldcard config and its share (`tools/vectors/interop/sparrow`), and Coldcard's
//! generic export (`tools/vectors/interop/bluewallet`).

use faraday_bip::keys::Network;
use faraday_bip::multisig_config;
use faraday_bip::policy::WalletPolicy;
use faraday_bip::slip132::{Script, encode};
use faraday_codec::pieces::{Format, Piece, Pieces, Refusal, read};
use faraday_crypto::work::Compute;
use faraday_text::Text;

const VECTORS: &str = include_str!("../../../../tools/vectors/multisig-check/vectors.json");
const CC_WHOLE: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/cc-multisig-export-1.txt");
const CC_SHARE: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/cc-multisig-export-missingkey.txt");
const CC_EXPORT: &str =
    include_str!("../../../../tools/vectors/interop/bluewallet/coldcardmk4-generic.json");

const KEY: &str = "xpub6EeqK2JLwngrHJEQ4X4iqrySZV9qU3TgwMgf6NStLZa37AfNiHTtTE9ji1F9YQDLArJMLy8sw3Q2samVj5VQQjaaUHr5z2Hz57NWHJCfh31";
const KEY_B: &str = "xpub6EFjRTDekDh2sARTm1vbBFeVFb8srMNspMpgypVTSRnzabCbm5ch3oqiw5K9ah7mo9gLub8yU6ciBnrbFwtrXRJY93CThvb9oqVCK47dBEx";
const KEY_C: &str = "xpub6EvbTisSw8RtWaatFV6xEgY1v1TymXwGfu4kn8PfYcdbPthFWK8McYnVQwxF5EfQQeu6bYpgQ9vG3wgSREeeQSkUzvcidGMjujQroTd1VrT";
const PATH: &str = "m/48'/0'/0'/2'";

/// One Core vector: its name, descriptor and first receive address.
fn vectors() -> Vec<(String, String, String)> {
    let all: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    all.as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let s = |k: &str| v[k].as_str().unwrap().to_owned();
            (s("name"), s("descriptor"), s("address"))
        })
        .collect()
}

/// The key expressions `[origin]tpub` of a descriptor, in its order.
fn key_expressions(descriptor: &str) -> Vec<String> {
    descriptor
        .split('[')
        .skip(1)
        .map(|k| {
            let end = k.find("/0/*").unwrap();
            format!("[{}", &k[..end])
        })
        .collect()
}

/// A descriptor of Core's file as the multipath wallet it is the receive half of.
fn multipath(descriptor: &str) -> String {
    descriptor
        .split('#')
        .next()
        .unwrap()
        .replace("/0/*", "/<0;1>/*")
}

/// The first receive address of a rebuilt wallet: a config, or a Taproot descriptor.
fn first_address(c: &Compute, whole: &str) -> String {
    let policy = multisig_config::parse(c, whole)
        .or_else(|_| WalletPolicy::parse_any(c, whole))
        .unwrap_or_else(|e| panic!("{e:?}: {whole}"));
    policy
        .address_at(c, Network::Testnet, false, 0)
        .unwrap()
        .to_string()
}

/// Every order of `items`.
fn orders<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..items.len() {
        let mut rest = items.to_vec();
        let first = rest.remove(i);
        for mut o in orders(&rest) {
            o.insert(0, first.clone());
            out.push(o);
        }
    }
    out
}

/// Invariant: the keys of a sorted multisig wallet arriving as pieces (a share stating its quorum and format, a key line under a `Derivation:` line, key expressions with and without `/<0;1>/*`), in any order and with any piece repeated, rebuild the wallet whose first receive address is Bitcoin Core's, and nothing rebuilds before the last key.
/// Regression: a piece is dropped, guessed or read in the wrong format, so the rebuilt wallet's addresses are not the backup's, or a wallet is offered before every key is in hand.
/// Owner: domain
#[test]
fn pieces_in_any_order_rebuild_the_wallet_core_derives() {
    let c = Compute::unchecked();
    let mut checked = 0;
    for (name, descriptor, address) in vectors() {
        let format = match name.as_str() {
            "wsh sortedmulti 2 of 3" => "P2WSH",
            "sh wsh sortedmulti 2 of 3" => "P2WSH-P2SH",
            "sh sortedmulti 2 of 3" => "P2SH",
            "tr sortedmulti_a 2 of 3" => "P2TR",
            _ => continue,
        };
        let keys = key_expressions(&descriptor);
        assert_eq!(keys.len(), 3, "{name}");
        // The second key as a config's key line under its derivation.
        let (origin, xpub) = keys[1][1..].split_once(']').unwrap();
        let (fp, path) = origin.split_once('/').unwrap();
        let pieces = [
            format!("Policy: 2 of 3\nFormat: {format}\n"),
            keys[0].clone(),
            format!("Derivation: m/{path}\n{}: {xpub}\n", fp.to_uppercase()),
            format!("{}/<0;1>/*", keys[2]),
        ];
        for order in orders(&pieces) {
            let mut all = Pieces::new();
            for (i, p) in order.iter().enumerate() {
                all.add(read(p).unwrap()).unwrap();
                // A piece again changes nothing.
                all.add(read(p).unwrap()).unwrap();
                if i < 3 {
                    assert!(all.whole().is_none(), "{name}: not every key is in hand");
                }
            }
            assert_eq!(all.missing(), Some(0));
            let whole = all.whole().expect("every key is in hand");
            assert_eq!(first_address(&c, &whole), address, "{name}");
        }
        checked += 1;
    }
    assert_eq!(checked, 4);
}

/// Invariant: a whole description is kept exactly as it arrived, its own keys arriving again deduplicate, and a piece stating another script (a sortedmulti share beside a `multi()` wallet) or bringing another key is refused.
/// Regression: `multi()` is rebuilt as `sortedmulti()` from its keys, a wallet whose addresses are not Core's, or a share of another wallet joins a description.
/// Owner: domain
#[test]
fn a_whole_description_is_kept_as_it_arrived() {
    let c = Compute::unchecked();
    let all = vectors();
    for (name, descriptor, address) in &all {
        let text = multipath(descriptor);
        let policy = WalletPolicy::parse_any(&c, &text).unwrap();
        let mut held = Pieces::new();
        for k in key_expressions(descriptor) {
            held.add(read(&k).unwrap()).unwrap();
        }
        held.add(Piece::whole(&policy, &text, None).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(held.whole().as_deref(), Some(text.as_str()), "{name}");
        let back = WalletPolicy::parse_any(&c, &held.whole().unwrap()).unwrap();
        assert_eq!(
            back.address_at(&c, Network::Testnet, false, 0)
                .unwrap()
                .to_string(),
            *address
        );
        if name == "wsh multi 2 of 3" {
            // Its keys under a sorted 2 of 3: another wallet.
            let sorted = read("Policy: 2 of 3\nFormat: P2WSH\n").unwrap();
            assert_eq!(held.add(sorted), Err(Refusal::OtherWallet));
        }
        // A key of another wallet (the same seed's other account, from another vector).
        let other = all.iter().find(|v| v.0 == "sh sortedmulti 2 of 3").unwrap();
        if !name.starts_with("sh ") {
            let stranger = &key_expressions(&other.1)[0];
            assert_eq!(
                held.add(read(stranger).unwrap()),
                Err(Refusal::OtherWallet),
                "{name}"
            );
        }
        assert_eq!(held.whole().as_deref(), Some(text.as_str()));
    }
}

/// Invariant: Sparrow's published Coldcard share (three keys of a 2 of 4) and the missing key's line rebuild the wallet of the whole config Sparrow publishes beside it.
/// Regression: a share of a real Coldcard file is not read, or rebuilds another wallet than the file it is a share of.
/// Owner: domain
#[test]
fn a_published_share_and_its_missing_key_rebuild_the_published_config() {
    let c = Compute::unchecked();
    let mut held = Pieces::new();
    held.add(read(CC_SHARE).unwrap()).unwrap();
    assert_eq!(held.quorum(), Some((2, 4)));
    assert_eq!(held.missing(), Some(1));
    assert!(held.whole().is_none());
    let missing = CC_WHOLE
        .lines()
        .find(|l| {
            l.split_once(':')
                .is_some_and(|(fp, _)| !CC_SHARE.contains(fp))
                && l.contains("xpub")
        })
        .unwrap();
    held.add(read(&format!("Derivation: {PATH}\n{missing}\n")).unwrap())
        .unwrap();
    let rebuilt = multisig_config::parse(&c, &held.whole().unwrap()).unwrap();
    let published = multisig_config::parse(&c, CC_WHOLE).unwrap();
    assert_eq!(rebuilt.same_text(), published.same_text());
    assert_eq!(held.name(), Some("CC-2-of-4"));
}

/// Invariant: a Coldcard export, one key per script type, is taken only once the format is known, as the one multisig account (BIP-45, BIP-48) of that format; before, it is refused and nothing is held, and a single-key account (BIP-86 beside a Taproot multisig) is never taken.
/// Regression: the export's first key, of another script, is taken into the wallet, and its addresses are not the wallet's.
/// Owner: domain
#[test]
fn a_coldcard_export_gives_the_key_of_the_wallets_format() {
    let mut held = Pieces::new();
    assert_eq!(held.add(read(CC_EXPORT).unwrap()), Err(Refusal::Ambiguous));
    assert!(held.keys().is_empty());
    for (format, path) in [
        ("P2WSH", "m/48h/0h/0h/2h"),
        ("P2SH-P2WSH", "m/48h/0h/0h/1h"),
        ("P2SH", "m/45h"),
    ] {
        let mut held = Pieces::new();
        held.add(read(&format!("Policy: 2 of 3\nFormat: {format}\n")).unwrap())
            .unwrap();
        held.add(read(CC_EXPORT).unwrap()).unwrap();
        let key = &held.keys()[0];
        assert_eq!(key.fingerprint(), "086ee178");
        assert_eq!(key.derivation().replace('\'', "h"), path, "{format}");
    } // A single-key Taproot account is no cosigner's key of a Taproot multisig.
    let single = format!(
        "{{\"xfp\": \"086EE178\", \"bip86\": {{\"name\": \"p2tr\", \"xfp\": \"086EE178\", \"deriv\": \"m/86h/0h/0h\", \"xpub\": \"{KEY}\"}}}}"
    );
    let piece = read(&single).unwrap();
    let mut held = Pieces::new();
    held.add(read("Policy: 2 of 3\nFormat: P2TR\n").unwrap())
        .unwrap();
    assert_eq!(held.add(piece), Err(Refusal::NotAPiece));
    assert!(held.keys().is_empty());
}

/// A share of the 2 of 3 of KEY, KEY_B and KEY_C holding the keys at `which`.
fn share(which: &[usize]) -> String {
    let keys = [("9a6a2580", KEY), ("5d388376", KEY_B), ("cf2e083d", KEY_C)];
    let mut s = "# Partial\nName: T\nPolicy: 2 of 3\nFormat: P2WSH\n".to_owned();
    for &i in which {
        s.push_str(&format!(
            "\nDerivation: {PATH}\n{}: {}\n",
            keys[i].0, keys[i].1
        ));
    }
    s
}

/// Pieces put together, or the first refusal.
fn merged(texts: &[String]) -> Result<Pieces, Refusal> {
    let mut all = Pieces::new();
    for t in texts {
        all.add(read(t)?)?;
    }
    Ok(all)
}

/// Invariant: pieces that give one fingerprint two keys or two derivations, carry two names, state two quorums or two formats, bring more keys than the quorum, mix networks, hold a key of another script than the format, or name one fingerprint twice are refused, and a refused piece leaves what is in hand as it was; one key in two encodings (`xpub` and `Zpub`) is one key.
/// Regression: sheets of two wallets are combined into one, a share's repeated fingerprint is taken for the wallet's, or a SLIP-132 spelling of a key in hand is refused as another key (main 09a60d6d0)
/// Owner: domain
#[test]
fn pieces_of_two_wallets_are_refused() {
    assert!(merged(&[share(&[0, 1]), share(&[1, 2])]).is_ok());
    let line = |fp: &str, key: &str, path: &str| format!("Derivation: {path}\n{fp}: {key}\n");
    let refused = [
        (line("9a6a2580", KEY_B, PATH), Refusal::OtherWallet),
        (
            line("9a6a2580", KEY, "m/48'/0'/1'/2'"),
            Refusal::OtherWallet,
        ),
        (
            share(&[2]).replace("Name: T", "Name: U"),
            Refusal::OtherWallet,
        ),
        (
            share(&[2]).replace("2 of 3", "3 of 3"),
            Refusal::OtherWallet,
        ),
        (share(&[2]).replace("P2WSH", "P2SH"), Refusal::OtherWallet),
        (line("0badf00d", KEY_C, PATH), Refusal::OtherWallet),
        (
            line(
                "0badf00d",
                &encode(KEY_C, Script::NestedMultisig).unwrap(),
                PATH,
            ),
            Refusal::WrongScript(Text::of("0badf00d")),
        ),
    ];
    for (piece, why) in refused {
        let mut held = merged(&[share(&[0, 1])]).unwrap();
        if why == Refusal::OtherWallet
            && piece.starts_with("Derivation")
            && piece.contains("0badf00d")
        {
            // A fourth key in a 2 of 3, once the three are in hand.
            held.add(read(&share(&[2])).unwrap()).unwrap();
        }
        let before = held.whole();
        let n = held.keys().len();
        assert_eq!(held.add(read(&piece).unwrap()), Err(why), "{piece}");
        assert_eq!((held.keys().len(), held.whole()), (n, before), "{piece}");
    }
    let twice = format!("{}\n9a6a2580: {KEY}\n", share(&[0]));
    assert_eq!(
        merged(&[twice]).err(),
        Some(Refusal::KeyTwice(Text::of("9a6a2580")))
    );
    // One key, written `Zpub` here and `xpub` there.
    let zpub = encode(KEY, Script::NativeMultisig).unwrap();
    let mut held = merged(&[share(&[0, 1])]).unwrap();
    held.add(read(&line("9A6A2580", &zpub, "m/48h/0h/0h/2h")).unwrap())
        .unwrap();
    assert_eq!(held.keys().len(), 2);
    // A test-network key beside main-network ones.
    let test = "[0badf00d/48h/1h/0h/2h]tpubDETh2uT6eTESPsiZ3kr5451qbbUqgBwxd95QErZyL5gZv4VCtrENttiMnoECbo3bSRXpwzKrbvx6n54oYFsNRMLttVhUTCn4iMzAVvUB3Ly";
    assert_eq!(held.add(read(test).unwrap()), Err(Refusal::Networks));
    assert_eq!(read(KEY).err(), Some(Refusal::NoOrigin));
    assert_eq!(read("not a description").err(), Some(Refusal::NotAPiece));
    assert_eq!(Format::read("p2wsh-p2sh"), Some(Format::P2shP2wsh));
}

/// A config of `lines` key lines under `Policy: 2 of n`, in the derivation given.
fn config(n: usize, lines: usize, derivation: &str) -> String {
    let mut s = format!("Policy: 2 of {n}\nFormat: P2WSH\nDerivation: {derivation}\n");
    for i in 0..lines {
        s.push_str(&format!("{i:08x}: {KEY}\n"));
    }
    s
}

/// Invariant: A derivation is read only as `m` and 1 to 255 steps of digits with no leading zero, each below 2^31, with one `'` or `h` at most; a config with any other is not read.
/// Regression: A derivation with a leading zero, a step past 2^31, two hardening marks or 256 steps is written into the rebuilt wallet as read, and the wallet is another wallet's path (main dbb38f02b)
/// Owner: domain
#[test]
fn a_derivation_is_read_only_in_its_one_form() {
    let deepest = format!("m{}", "/2147483647h".repeat(255));
    assert!(read(&config(3, 3, &deepest)).is_ok());
    for bad in [
        format!("{deepest}/0"),
        "m/01".to_owned(),
        "m/2147483648".to_owned(),
        "m/1''".to_owned(),
        "m/1h'".to_owned(),
        "m/-1".to_owned(),
        "m//1".to_owned(),
        "M/1".to_owned(),
    ] {
        assert!(read(&config(3, 3, &bad)).is_err(), "{bad}");
    }
    for good in ["", "m", "m/", "m/0", "m/48'/0'/0'/2'", "m/45h/0h"] {
        assert!(read(&config(3, 3, good)).is_ok(), "{good}");
    }
}

/// Invariant: A config of fifteen keys is read; a file with a sixteenth key line, a policy over fifteen keys, a quorum of none or of more keys than it has, or more key lines than its policy names is not; shares adding up to more keys than the policy names are refused.
/// Regression: A long file is copied into every key, or a wallet of sixteen keys is rebuilt that no signer can sign (main 866f4847d, 42e7ced21)
/// Owner: domain
#[test]
fn a_config_is_read_up_to_fifteen_keys_and_refused_past_them() {
    assert_eq!(read(&config(15, 15, PATH)).map(|p| p.keys().len()), Ok(15));
    assert_eq!(
        read(&config(15, 16, PATH)).err(),
        Some(Refusal::TooManyKeys)
    );
    assert!(read(&config(16, 16, PATH)).is_err());
    assert!(read(&config(3, 4, PATH)).is_err());
    assert!(read(&config(3, 3, PATH).replace("2 of", "0 of")).is_err());
    assert!(read(&config(3, 3, PATH).replace("2 of 3", "4 of 3")).is_err());
    let share = |first: usize| {
        let mut s = "Policy: 2 of 3\nFormat: P2WSH\nDerivation: m/0\n".to_owned();
        for i in first..first + 2 {
            s.push_str(&format!("{i:08x}: {KEY}\n"));
        }
        s
    };
    assert!(merged(&[share(0), share(1)]).is_ok());
    assert_eq!(
        merged(&[share(0), share(2)]).err(),
        Some(Refusal::OtherWallet),
        "four keys in a 2 of 3"
    );
}

/// Invariant: a BSMS signer record (BIP 129's round 1) is a piece bringing the one key it carries, with its origin, only when its signature holds for that key and description; a record changed after signing is refused and what is held stays as it was.
/// Regression: a cosigner's record is refused as no piece or its key taken at another path, or a forged record (another key, or another description, under a signer's signature) is taken.
/// Owner: domain
#[test]
fn a_bsms_signer_record_brings_its_key_only_when_signed() {
    // BIP 129's `signer_1_key.bsms` for an extended key (`tools/vectors/bip129`).
    const RECORD: &str = "BSMS 1.0\n00\n[1cf0bf7e/48'/0'/0'/2']xpub6FL8FhxNNUVnG64YurPd16AfGyvFLhh7S2uSsDqR3Qfcm6o9jtcMYwh6DvmcBF9qozxNQmTCVvWtxLpKTnhVLN3Pgnu2D3pAoXYFgVyd8Yz\nSigner 1 key\nIB7v+qi1b+Xrwm/3bF+Rjl8QbIJ/FMQ40kUsOOQo1SqUWn5QlFWbBD8BKPRetfo1L1N7DmYjVscZNsmMrqRJGWw=\n";
    const SIGNED_KEY: &str = "[1cf0bf7e/48'/0'/0'/2']xpub6FL8FhxNNUVnG64YurPd16AfGyvFLhh7S2uSsDqR3Qfcm6o9jtcMYwh6DvmcBF9qozxNQmTCVvWtxLpKTnhVLN3Pgnu2D3pAoXYFgVyd8Yz";
    // The BIP's signer 2 key in the same session: a key that parses, under signer 1's signature.
    const OTHER_KEY: &str = "[4fc1dd4a/48'/0'/0'/2']xpub6EebMbEps7ZcV3FYEnddRsvrFWDrt2tiPmCeM7pPXQEmphvq9ZfJ1LWFUDjf3vxCeBuPrfyGrMazWUsYsetrnHatQZVLJH7LsgCjtMqdzgj";
    assert!(RECORD.contains(SIGNED_KEY));

    let piece = read(RECORD).unwrap();
    assert_eq!(piece.keys().len(), 1);
    assert_eq!(piece.keys()[0].fingerprint(), "1cf0bf7e");
    assert_eq!(piece.keys()[0].derivation(), "m/48h/0h/0h/2h");

    let mut held = Pieces::new();
    held.add(piece).unwrap();
    let before: Vec<String> = held.keys().iter().map(|k| k.xpub().to_owned()).collect();
    for forged in [
        RECORD.replace(SIGNED_KEY, OTHER_KEY),
        RECORD.replace("Signer 1 key", "Signer 2 key"),
    ] {
        assert_eq!(read(&forged).err(), Some(Refusal::NotAPiece), "{forged}");
        let after: Vec<String> = held.keys().iter().map(|k| k.xpub().to_owned()).collect();
        assert_eq!(after, before);
    }
}
