//! Krux code on Make a copy is offered only for a seed a Krux code is made of
//! (`docs/BACKUP-FLOW.md` §19.2, `docs/KEF.md` §6).

use faraday_app_test::{TestView, test_compute};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{WalletSource, WalletView};
use faraday_kernel::{StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_plan::Item;
use faraday_text::Text;

use super::quick_support::{begun_quick, quick};
use super::{Held, drawn, on, press_bar};
use crate::{From, Own, QuickPress, Refusal};

/// The first key of 15 words and its single-key wallet: no Krux code is made of it.
fn fifteen_words() -> Held {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon address";
    assert!(keys.add_words(c, words, "Fifteen", None).is_ok());
    let fp = keys.all().next().map(|k| k.fingerprint).expect("a key");
    let path = "m/84'/1'/0'";
    let derivation: faraday_bip::bitcoin::bip32::DerivationPath = path.parse().expect("a path");
    let xpub = keys.xpub_at(c, 0, &derivation).expect("an xpub");
    let descriptor = format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)");
    let policy = WalletPolicy::parse_any(c, &descriptor).expect("a wallet");
    Held::of(
        keys,
        vec![WalletView {
            id: WalletId::minted(0),
            name: Text::of("Fifteen"),
            policy,
            source: WalletSource::Made,
            checked: true,
            network: Network::Testnet,
            ticks: Vec::new(),
        }],
    )
}

/// Invariant: A seed of 15 words opens on Make a copy with no Krux code drawn, and a Krux code press is refused with the reason that only 12 or 24 English words make one, the plan left without a code.
/// Regression: Krux code was offered for any seed, so a press added a code the key store refuses to make and the backup waited on an item that could not be done.
/// Owner: app
#[test]
fn krux_code_is_refused_for_a_seed_no_code_is_made_of() {
    let view = TestView::device();
    let held = fifteen_words();
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    assert_eq!(state.inner().at(), crate::Step::Item(Item::Copy(0)));
    assert!(
        !drawn(&state, &cx, false)
            .1
            .contains(&quick(QuickPress::Kef))
    );
    assert!(matches!(
        state
            .inner()
            .refuses(&Own::Quick(QuickPress::Kef), &cx.view),
        Some(Refusal::KefNotOffered)
    ));
    let fx = press_bar(&mut state, &cx, quick(QuickPress::Kef));
    assert!(
        !fx.refused.is_empty(),
        "the press is refused with its reason"
    );
    assert!(
        !state
            .inner()
            .rows()
            .iter()
            .any(|r| r.item == Item::KefCode(0))
    );
}
