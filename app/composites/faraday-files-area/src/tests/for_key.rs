//! A key a stick's files make, against the slot Add a key was begun for: every kind of key.

use faraday_app_test::TestView;
use faraday_bip::codex32::Codex32;
use faraday_bip::slip39::Share;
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

/// Invariant: Whatever kind of key a stick's files make (words, an extended private key, a hex seed, SLIP-39 shares, codex32 strings), it is taken for a slot only as that slot's key, and a codex32 set short of its count is taken for none.
/// Regression: Only words were checked, so a key of any other kind loaded for the slot whosever it was; or a short set loaded as the key an open vault's strings complete it to.
/// Owner: app
#[test]
fn a_key_of_every_kind_is_taken_only_as_the_slots() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let c = cx.compute;
    let words = faraday_keys::words::parse_in_any_list(c, WORDS.trim()).expect("the words");
    let slip = SLIP.map(|s| Share::parse(s).expect("a share"));
    let slip = slip39_seed(c, &slip, b"").expect("the set's seed");
    let codex = CODEX.map(|s| Codex32::parse(s).expect("a string"));
    let codex = codex32_seed(&codex).expect("the set's seed");
    let kinds = [
        (
            KeyInput::Words(SecretText::of(WORDS.trim())),
            Material::Words(&words),
        ),
        (KeyInput::Xprv(SecretText::of(XPRV)), Material::Xprv(XPRV)),
        (
            KeyInput::Seed(Bytes::new(SEED.to_vec())),
            Material::Seed(&SEED),
        ),
        (shares(&SLIP), Material::Seed(&slip)),
        (shares(&CODEX), Material::Seed(&codex)),
    ];
    let network = cx.view.session.keys().network();
    let fps = kinds
        .iter()
        .map(|(_, m)| identity::fingerprint(c, again(m), "", network).expect("a key"))
        .collect::<Vec<_>>();
    let wants = |fingerprint| {
        Wants::Described(vec![SlotKey {
            fingerprint,
            key: None,
        }])
    };
    for (i, (key, _)) in kinds.iter().enumerate() {
        for (j, fp) in fps.iter().enumerate() {
            let why = not_the_slots(&wants(*fp), key, "", &cx);
            assert_eq!(why.is_none(), i == j, "key {i} for the slot of key {j}");
        }
        assert!(not_the_slots(&Wants::Any, key, "", &cx).is_none());
    }
    let short = not_the_slots(&wants(fps[4]), &shares(&CODEX[..1]), "", &cx);
    assert!(short.is_some_and(|t| t.as_str() != EN.app_not_wallet_key));
}

fn again<'a>(m: &Material<'a>) -> Material<'a> {
    match m {
        Material::Words(w) => Material::Words(w),
        Material::Slip39(s) => Material::Slip39(s),
        Material::Seed(s) => Material::Seed(s),
        Material::Xprv(x) => Material::Xprv(x),
        Material::Electrum(w) => Material::Electrum(w),
    }
}
