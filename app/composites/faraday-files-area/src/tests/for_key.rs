//! A key a stick's files make, against the slot Add a key was begun for: every kind of key.

use faraday_app_test::TestView;
use faraday_kernel::session::KeyInput;
use faraday_keys::identity::{self, Material};
use faraday_keys::operations::{codex32_seed, slip39_seed};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::secret::SecretText;
use faraday_ways_in::{SlotKey, Wants};

use super::WORDS;
use crate::for_key::not_the_slots;

const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
const SEED: [u8; 16] = [0x55; 16];
const SLIP: [&str; 2] = [
    "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed",
    "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking",
];
const CODEX: [&str; 2] = [
    "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
    "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
];

fn shares(of: &[&str]) -> KeyInput {
    KeyInput::Shares(of.iter().map(|s| SecretText::of(s)).collect())
}

/// Invariant: Whatever kind of key a stick's files make (words, an extended private key, a hex seed, SLIP-39 shares, codex32 strings, corrected ones too), it is taken for a slot only as that slot's key, and a codex32 set short of its count is taken for none.
/// Regression: Only words were checked, so a key of any other kind loaded for the slot whosever it was; or a short set loaded as the key an open vault's strings complete it to.
/// Owner: app
#[test]
fn a_key_of_every_kind_is_taken_only_as_the_slots() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let c = cx.compute;
    let words = faraday_keys::words::parse_in_any_list(c, WORDS.trim()).expect("the words");
    let slip = SLIP.map(|s| faraday_intake::slip39_share(s).expect("a share"));
    let slip = slip39_seed(c, &slip, b"").expect("the set's seed");
    let codex = CODEX.map(|s| faraday_intake::codex32::share(s).expect("a string"));
    let codex = codex32_seed(&codex).expect("the set's seed");
    let network = cx.view.session.keys().network();
    let fp = |of: Material<'_>| identity::fingerprint(c, of, "", network).expect("a key");
    let by_words = (
        KeyInput::Words(SecretText::of(WORDS.trim())),
        fp(Material::Words(&words)),
    );
    let by_line = (
        KeyInput::Xprv(SecretText::of(XPRV)),
        fp(Material::Xprv(XPRV)),
    );
    let by_seed = (
        KeyInput::Seed(Bytes::new(SEED.to_vec())),
        fp(Material::Seed(&SEED)),
    );
    let by_slip39 = (shares(&SLIP), fp(Material::Seed(&slip)));
    let by_codex32 = (shares(&CODEX), fp(Material::Seed(&codex)));
    let set = by_codex32.1;
    let keys = [by_words, by_line, by_seed, by_slip39, by_codex32];
    let wants = |fingerprint| {
        Wants::Described(vec![SlotKey {
            fingerprint,
            key: None,
        }])
    };
    for (i, (key, _)) in keys.iter().enumerate() {
        for (j, (_, fp)) in keys.iter().enumerate() {
            let why = not_the_slots(&wants(*fp), key, "", &cx);
            assert_eq!(why.is_none(), i == j, "key {i} for the slot of key {j}");
        }
        assert!(not_the_slots(&Wants::Any, key, "", &cx).is_none());
    }
    let short = not_the_slots(&wants(set), &shares(&CODEX[..1]), "", &cx);
    assert!(short.is_some_and(|t| t.as_str() != EN.app_not_wallet_key));
    // A corrected string's key is told by the key inside.
    let corrected = shares(&CODEX).marked(Some(faraday_kernel::session::Mark::Corrected));
    assert!(not_the_slots(&wants(set), &corrected, "", &cx).is_none());
    assert!(not_the_slots(&wants(keys[0].1), &corrected, "", &cx).is_some());
}
