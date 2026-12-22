//! Practice takes every sample the way a person would load it, and nothing
//! else: the public set is complete and no other key is in it.

use crate::common::{PASSPHRASE, compute, reference_fingerprint, unhex};
use faraday_bip::bip39::Language;
use faraday_bip::keys::{Fingerprint, Network};
use faraday_forms::Form;
use faraday_intake::{Part, part_of};
use faraday_keys::{Handout, Keys};
use faraday_samples::SAMPLES;
use faraday_samples::types::{SampleForm, SampleKey};

/// What New key hands out: the words samples made of one word (any
/// length), in the order of `keys`.
fn handouts() -> Vec<Handout> {
    SAMPLES
        .keys
        .iter()
        .filter(|k| k.form == SampleForm::Form(Form::Words) && !k.word.is_empty())
        .filter_map(|k| {
            Some(Handout {
                name: k.word,
                words: k.count,
                plain: Fingerprint(k.plain?),
                with_passphrase: Fingerprint(k.with_passphrase?),
            })
        })
        .collect()
}

fn demo_keys() -> Keys {
    let mut keys = Keys::on(Network::Testnet, true);
    keys.set_demo(&handouts(), &public(), &[lnd_node()]);
    keys
}

/// Every fingerprint the samples state: what Practice takes.
fn public() -> Vec<Fingerprint> {
    SAMPLES
        .keys
        .iter()
        .flat_map(|k| [k.plain, k.with_passphrase])
        .flatten()
        .map(Fingerprint)
        .collect()
}

/// The node LND's sample cipher seed states.
fn lnd_node() -> [u8; 33] {
    crate::common::key("sample_aezeed").node.expect("a node")
}

/// The word indices of LND's sample cipher seed.
fn cipher_seed() -> [u16; faraday_keys::lightning::AEZEED_WORDS] {
    let words: Vec<u16> = crate::common::key("sample_aezeed").parts[0]
        .split_whitespace()
        .map(|w| Language::English.index_of(w).expect("an English word"))
        .collect();
    words.try_into().expect("a cipher seed's words")
}

/// Loads `sample` into `keys` through the path its form takes, with
/// `passphrase` where the form takes one.
fn load(keys: &mut Keys, sample: &SampleKey, passphrase: &str) -> Result<Fingerprint, String> {
    let c = compute();
    let refused = |e: faraday_keys::Refusal| format!("{e:?}");
    match sample.form {
        SampleForm::Form(Form::Words) => keys
            .add_words_with(&c, sample.parts[0], passphrase, "", None)
            .map_err(refused),
        SampleForm::Form(Form::Xor) => keys
            .add_words_with(&c, sample.combined, passphrase, "", None)
            .map_err(refused),
        SampleForm::Form(Form::Slip39) => {
            let shares: Vec<_> = sample
                .parts
                .iter()
                .map(|p| match part_of(p) {
                    Some(Part::Slip39(s)) => s,
                    _ => panic!("a SLIP-39 share"),
                })
                .collect();
            let seed = faraday_keys::slip39_seed(&c, &shares, passphrase.as_bytes())
                .map_err(|e| format!("{e:?}"))?;
            keys.add_seed(&c, &seed, "").map_err(refused)
        }
        SampleForm::Form(Form::Codex32) => {
            let parts: Vec<_> = sample
                .parts
                .iter()
                .map(|p| match part_of(p) {
                    Some(Part::Codex32(s)) => s,
                    _ => panic!("a codex32 string"),
                })
                .collect();
            let seed = faraday_keys::codex32_seed(&parts).map_err(|e| format!("{e:?}"))?;
            keys.add_seed(&c, &seed, "").map_err(refused)
        }
        SampleForm::Form(Form::HexSeed) => {
            let seed = faraday_keys::xprv::parse_hex_seed(sample.parts[0])
                .map_err(|e| format!("{e:?}"))?;
            keys.add_seed(&c, &seed, "").map_err(refused)
        }
        SampleForm::Aezeed | SampleForm::Form(Form::Krux | Form::Xprv | Form::Electrum) => {
            Err("loads no key".to_string())
        }
    }
}

/// Invariant: Faraday Demo takes every sample key in the form it comes in, read by that form's reader, and it loads as the fingerprint the sample states.
/// Regression: A sample's data or its form drifts from the key it states, so Practice loads another key or refuses a sample.
/// Owner: domain
#[test]
fn demo_takes_every_sample_key_in_the_form_it_comes_in() {
    for sample in SAMPLES.keys.iter().filter(|k| k.plain.is_some()) {
        let mut keys = demo_keys();
        let fp = load(&mut keys, sample, "").unwrap_or_else(|e| panic!("{}: {e}", sample.name));
        assert_eq!(
            Some(fp.0),
            sample.plain,
            "{}: {:?}",
            sample.name,
            sample.parts
        );
    }
}

/// Invariant: A sample key whose form takes a passphrase loads with `faraday` as the fingerprint it states, and a form that takes none states none.
/// Regression: A sample with a passphrase is refused in Practice, or a form that takes none is listed with one.
/// Owner: domain
#[test]
fn demo_takes_the_keys_that_take_a_passphrase_with_it_too() {
    for sample in SAMPLES.keys.iter().filter(|k| k.with_passphrase.is_some()) {
        let mut keys = demo_keys();
        let fp = load(&mut keys, sample, PASSPHRASE)
            .unwrap_or_else(|e| panic!("{} with the passphrase: {e}", sample.name));
        assert_eq!(Some(fp.0), sample.with_passphrase, "{}", sample.name);
    }
    // And the forms that take none have none.
    for sample in SAMPLES.keys.iter() {
        let takes = sample.form.takes_passphrase();
        assert_eq!(sample.with_passphrase.is_some(), takes, "{}", sample.name);
    }
}

/// Invariant: Faraday Demo refuses a key that is no sample, and a sample's words under a passphrase no sample has.
/// Regression: The Demo's public set takes a key that is not a sample, so a person's own key is loaded on an online computer.
/// Owner: domain
#[test]
fn demo_refuses_a_key_that_is_not_a_sample_and_a_sample_with_another_passphrase() {
    let c = compute();
    let mut keys = demo_keys();
    let abandon = crate::common::key("sample_abandon").parts[0];
    assert!(
        keys.add_words_with(&c, abandon, "TREZOR", "", None)
            .is_err()
    );
    let other = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
    assert!(keys.add_words(&c, other, "", None).is_err());
}

/// Invariant: The words New key hands out in Practice are the words the sample loads.
/// Regression: A sample's word or its count is changed and its words are not, so New key shows words of another key than the one it adds.
/// Owner: domain
#[test]
fn the_words_practice_hands_out_are_the_words_of_the_sample() {
    let of_one_word = SAMPLES.keys.iter().filter(|k| !k.word.is_empty());
    for k in of_one_word {
        let handed = vec![k.word; usize::from(k.count)].join(" ");
        assert_eq!(k.parts, [handed], "{} of {}", k.count, k.word);
    }
}

/// Invariant: The LND sample cipher seed makes its stated node, and is refused in Practice where the set does not list that node.
/// Regression: The Demo takes any Lightning node as public, or refuses the sample's own.
/// Owner: domain
#[test]
fn the_lnd_cipher_seed_makes_its_node_and_is_refused_where_it_is_not_listed() {
    let c = compute();
    let node = demo_keys()
        .node_from_aezeed(&c, &cipher_seed(), b"")
        .expect("the public node");
    assert_eq!(*node.public(), lnd_node());
    let mut none = Keys::on(Network::Testnet, true);
    none.set_demo(&handouts(), &public(), &[]);
    assert!(none.node_from_aezeed(&c, &cipher_seed(), b"").is_err());
}

/// Invariant: The size a key sample's type line states is what its data holds: its words, shares, parts, bytes or threshold.
/// Regression: A sample's size is written by hand and drifts from its data, so the Samples sheet states a wrong size.
/// Owner: domain
#[test]
fn the_size_a_key_sample_records_is_what_its_data_holds() {
    use faraday_samples::types::SampleSize as S;
    let words = |t: &str| u8::try_from(t.split_whitespace().count()).expect("a count");
    for k in SAMPLES.keys {
        let parts = u8::try_from(k.parts.len()).expect("a count");
        match k.size {
            S::Words(n) | S::JapaneseWords(n) => assert_eq!(n, words(k.parts[0]), "{}", k.name),
            S::Shares(n) | S::GroupShares(n) | S::Parts(n) => assert_eq!(n, parts, "{}", k.name),
            S::Secret => assert_eq!(parts, 1, "{}", k.name),
            S::Bytes(n) => assert_eq!(usize::from(n), unhex(k.parts[0]).len(), "{}", k.name),
            S::Threshold { need, total } => {
                // A share states how many shares recover its key; the set
                // it came from is as large as the vector says.
                let share = match part_of(k.parts[0]) {
                    Some(Part::Slip39(s)) => s,
                    _ => panic!("a SLIP-39 share"),
                };
                assert_eq!(need, share.member_threshold(), "{}", k.name);
                assert!(total >= need && parts >= need, "{}", k.name);
            }
        }
    }
}

/// Every BIP-85 words child at index 0 that the BIP-85 screen offers for
/// every sample key, as its fingerprint with no passphrase: what a person
/// types bare. Sorted, without repeats.
fn index_zero_children() -> Vec<[u8; 4]> {
    use faraday_keys::bip85::App;
    let c = compute();
    let mut out = Vec::new();
    for sample in SAMPLES.keys {
        for (passphrase, held) in [("", sample.plain), (PASSPHRASE, sample.with_passphrase)] {
            if held.is_none() {
                continue;
            }
            let mut keys = Keys::on(Network::Testnet, true);
            load(&mut keys, sample, passphrase).unwrap_or_else(|e| panic!("{}: {e}", sample.name));
            for n in faraday_bip::bip85::WORD_COUNTS {
                let words = keys
                    .bip85_child(&c, 0, App::Words(n), 0, faraday_keys::Reveal::Bip85Child)
                    .expect("a child");
                out.push(reference_fingerprint(
                    bip39::Language::English,
                    words.as_str(),
                    "",
                ));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Invariant: The device's list of sample BIP-85 children is exactly every index-0 words child the sample keys give.
/// Regression: A sample is added without its children, so the device takes a published child typed bare on Mainnet (main c9c0e9199)
/// Owner: domain
#[test]
fn the_devices_list_of_sample_children_is_every_index_zero_child_the_samples_give() {
    let derived = index_zero_children();
    let listed = faraday_keys::published::sample_children();
    let literal: String = derived
        .iter()
        .map(|f| {
            format!(
                "    [{:#04x}, {:#04x}, {:#04x}, {:#04x}],\n",
                f[0], f[1], f[2], f[3]
            )
        })
        .collect();
    assert!(listed == derived.as_slice(), "the list is:\n{literal}");
}

/// Invariant: The device's list of sample Lightning nodes is LND's cipher seed's node on Mainnet and Core Lightning's hsm_secret and words nodes.
/// Regression: A sample node is left off the device's list, so a published node is taken on Mainnet (main c9c0e9199)
/// Owner: domain
#[test]
fn the_devices_list_of_sample_nodes_is_the_lnd_node_on_mainnet_and_the_hsm_and_words_nodes() {
    let c = compute();
    let lnd = faraday_keys::lightning::node_from_aezeed(&c, &cipher_seed(), b"", Network::Mainnet)
        .expect("the node");
    let mut derived: Vec<[u8; 33]> = SAMPLES.inputs.hsm.iter().map(|h| h.node).collect();
    derived.extend(SAMPLES.inputs.hsm_words_nodes.iter().copied());
    derived.push(*lnd.public());
    derived.sort_unstable();
    derived.dedup();
    let mut listed = faraday_keys::published::sample_nodes().to_vec();
    listed.sort_unstable();
    let literal: String = derived.iter().map(|n| format!("    {n:?},\n")).collect();
    assert!(listed == derived, "the list is:\n{literal}");
}

/// Invariant: Convert refuses LND's public sample cipher seed as a source on Mainnet with its published-sample line and holds it on Testnet.
/// Regression: Convert holds a published cipher seed on Mainnet, whose funds anyone can take (main c9c0e9199)
/// Owner: domain
#[test]
fn lnds_sample_cipher_seed_is_not_held_for_convert_on_mainnet_but_is_on_testnet() {
    use faraday_text::secret::SecretText;
    let c = compute();
    for (network, held) in [(Network::Mainnet, false), (Network::Testnet, true)] {
        let mut keys = Keys::on(network, true);
        let read = keys
            .aezeed_seed_job(&cipher_seed(), SecretText::of(""))
            .run(&c);
        let got = keys.aezeed_hold(read);
        assert_eq!(got.is_ok(), held, "{network:?}");
        if !held {
            let said = got.expect_err("a refusal");
            assert_eq!(said.as_str(), faraday_strings::EN.published_sample_node);
        }
    }
}

/// Invariant: The device's list of SLIP-39 sample sets is every identifier and iteration exponent the sample shares give.
/// Regression: A sample SLIP-39 set is left off the device's list, so it is taken on Mainnet (main bcf651f80)
/// Owner: domain
#[test]
fn the_devices_list_of_slip39_sample_sets_is_every_identifier_the_samples_give() {
    let mut derived: Vec<(u16, u8)> = SAMPLES
        .keys
        .iter()
        .filter(|k| matches!(k.form, SampleForm::Form(Form::Slip39)))
        .flat_map(|k| k.parts.iter())
        .map(|p| match part_of(p) {
            Some(Part::Slip39(s)) => {
                assert!(!s.is_extendable(), "the samples are not extendable");
                (s.identifier(), s.iteration_exponent())
            }
            _ => panic!("a SLIP-39 share"),
        })
        .collect();
    derived.sort_unstable();
    derived.dedup();
    let mut listed = faraday_keys::published::sample_slip39_sets().to_vec();
    listed.sort_unstable();
    assert!(listed == derived, "the list is: {derived:?}");
}

/// Invariant: Convert refuses a sample SLIP-39 set as a source on Mainnet, holding nothing, and holds it on Testnet.
/// Regression: Convert holds a published SLIP-39 set on Mainnet, or keeps its facts after refusing it (main bcf651f80)
/// Owner: domain
#[test]
fn a_sample_slip39_set_is_not_held_for_convert_on_mainnet_but_is_on_testnet() {
    use faraday_keys::slip39_set::SetRefused;
    for k in SAMPLES
        .keys
        .iter()
        .filter(|k| matches!(k.form, SampleForm::Form(Form::Slip39)))
    {
        let mut main = Keys::on(Network::Mainnet, true);
        assert_eq!(
            main.slip39_set_hold(k.parts[0]).err(),
            Some(SetRefused::Sample),
            "{}",
            k.name
        );
        assert!(main.slip39_set_facts().is_none(), "{}", k.name);
        let mut test = Keys::on(Network::Testnet, true);
        assert!(test.slip39_set_hold(k.parts[0]).is_ok(), "{}", k.name);
        assert!(test.slip39_set_facts().is_some(), "{}", k.name);
    }
}
