//! The wallet each kind makes: against the addresses Bitcoin Core derives, and every seed's key
//! at the path the step shows.

use faraday_app_test::{TestView, changed, seen};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{FlowMsg, route, session};
use faraday_organisms::content::Block;
use faraday_present::ShowFlow;
use faraday_testkit::test_seeds;
use faraday_text::secret::SecretText;

use super::{KEY, KEY_B, press, say, scanned, without_description};
use crate::{Count, Kind, Own, Restore, State, Step};

/// Make the wallet: the wallet the session is asked for.
fn made(flow: &mut State, tv: &TestView) -> WalletPolicy {
    let mut asked = seen(route::<Restore>(flow, FlowMsg::Forward, &tv.ctx()));
    match changed(asked.changes.remove(0)).0 {
        AnyChange::Session(session::Change::AddWallet(add)) => add.policy,
        _ => panic!("Make the wallet adds a wallet"),
    }
}

/// `path` set on the Custom path row.
fn at_path(flow: &mut State, tv: &TestView, path: &str) {
    let _ = say(flow, tv, Own::CustomPath);
    let fill = faraday_text_field::Msg::Fill(SecretText::of(path));
    let _ = say(flow, tv, Own::Field(fill));
    let _ = press(flow, tv, "Use this path", 0);
}

/// Invariant: A 2 of 3 made from cosigners' keys is the wallet of its kind: for nested, native and legacy SegWit scripts and for Taproot, its first receive address is the one Bitcoin Core derives for those keys (`tools/vectors/multisig-check`).
/// Regression: A kind is wrapped in another kind's script, or a Taproot multisig keeps a key that spends alone, so the wallet made is not the one that was backed up.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a test reads the repository's vector files"
)]
fn each_multisig_kind_is_the_wallet_bitcoin_core_derives() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tools/vectors/multisig-check/vectors.json");
    let text = std::fs::read_to_string(file).expect("the vectors");
    let rows = faraday_bip::json::parse(&text).expect("json");
    let rows = rows.as_array().expect("rows");
    let tv = TestView::device_on(Network::Testnet);
    for (name, kind) in [
        ("wsh sortedmulti 2 of 3", Kind::Multi),
        ("sh wsh sortedmulti 2 of 3", Kind::MultiNested),
        ("sh sortedmulti 2 of 3", Kind::MultiLegacy),
        ("tr sortedmulti_a 2 of 3", Kind::TapMulti),
    ] {
        let of = |row: &faraday_bip::json::Value, field: &str| {
            row.get(field)
                .and_then(|v| v.as_str())
                .map(|v| v.to_string())
        };
        let row = rows
            .iter()
            .find(|r| of(r, "name").as_deref() == Some(name))
            .expect("the kind's row");
        let descriptor = of(row, "descriptor").expect("a descriptor");
        let keys: Vec<&str> = descriptor
            .split([',', ')'])
            .filter(|p| p.starts_with('['))
            .collect();
        assert_eq!(keys.len(), 3);
        let path = keys[0]
            .split_once('/')
            .and_then(|(_, rest)| rest.split_once(']'))
            .expect("an origin")
            .0;
        let mut flow = without_description(&tv, kind);
        at_path(&mut flow, &tv, path);
        for key in keys {
            let taken = scanned(&mut flow, &tv, key);
            assert!(taken.notes.is_empty(), "{name}: {key}");
        }
        let first = made(&mut flow, &tv)
            .address_at(tv.ctx().compute, Network::Testnet, false, 0)
            .expect("an address");
        assert_eq!(Some(format!("{first}")), of(row, "address"), "{name}");
    }
}

/// Invariant: A MuSig2 wallet is every key's together, in BIP-390's form: the wallet's two chains derive from the keys' aggregate, not from each key.
/// Regression: Each key is written with chains of its own, or as a script of several signatures, so the wallet has other addresses than the one backed up.
/// Owner: app
#[test]
fn a_musig_wallet_derives_from_the_keys_together() {
    let tv = TestView::device();
    let keys = [
        format!("[9a6a2580/86h/0h/0h]{KEY}"),
        format!("[5d388376/86h/0h/0h]{KEY_B}"),
    ];
    let mut flow = super::started(&tv);
    let _ = say(&mut flow, &tv, Own::Kind(8));
    let _ = say(&mut flow, &tv, Own::Keys(Count::Fewer));
    let _ = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
    let _ = press(&mut flow, &tv, "I do not have it", 0);
    for key in &keys {
        let _ = scanned(&mut flow, &tv, key);
    }
    let want = format!("tr(musig({},{})/<0;1>/*)", keys[0], keys[1]);
    let want = WalletPolicy::parse_any(tv.ctx().compute, &want).expect("a wallet");
    assert!(made(&mut flow, &tv).same_text() == want.same_text());
}

/// Invariant: Every seed's key is taken at the path Keys shows, for every kind and at the account chosen; a kind whose path has no account (`m/45'`) offers none.
/// Regression: A kind's keys are taken at another script's path, or at account 0 whatever was chosen, while the row shows the path the person meant.
/// Owner: app
#[test]
fn every_kinds_seeds_are_taken_at_the_path_shown() {
    let tv = test_seeds()
        .into_iter()
        .fold(TestView::device(), |tv, s| tv.with_key(s));
    let cx = tv.ctx();
    let fps: Vec<_> = cx
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .collect();
    for (i, kind) in (0u8..).zip(Kind::ALL) {
        let mut flow = super::started(&tv);
        let _ = say(&mut flow, &tv, Own::Kind(i));
        let stepped = |flow: &mut State| {
            let _ = say(flow, &tv, Own::Account(None));
            for _ in 0..2 {
                let _ = say(flow, &tv, Own::Account(Some(Count::More)));
            }
        };
        if kind.multi() {
            stepped(&mut flow);
            let _ = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &cx));
        }
        let _ = say(&mut flow, &tv, Own::Seeds);
        assert_eq!(flow.inner().at, Step::Seeds);
        if !kind.multi() {
            stepped(&mut flow);
        }
        for fp in &fps[..flow.inner().filled().1] {
            let _ = say(&mut flow, &tv, Own::Took(*fp));
        }
        let shown = tv
            .showing(|view, show| {
                let card = ShowFlow::card(flow.inner(), view, show).0;
                card.into_iter().find_map(|b| match b {
                    Block::Fact { label, value, .. } if label.as_str() == "Custom path" => {
                        Some(value.as_str().to_owned())
                    }
                    _ => None,
                })
            })
            .expect("the path is shown");
        assert_eq!(shown.contains("/2'"), kind != Kind::MultiLegacy, "{shown}");
        let shown: faraday_bip::bitcoin::bip32::DerivationPath = shown.parse().expect("a path");
        for key in made(&mut flow, &tv).keys() {
            assert_eq!(key.path(), Some(&shown));
        }
    }
}
