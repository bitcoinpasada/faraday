//! Save a key and Save a wallet's panel: what it offers of the session for the vault shown.

use faraday_organisms::Offered;

use super::*;

/// What the panel offers: each key's Save, with whether the passphrase goes with it, each wallet's
/// Save, and the line that says there is nothing left.
fn offered(h: &Held, state: &State) -> (Vec<bool>, usize, Vec<String>) {
    h.view.showing(|view, show| {
        let model = <VaultContents as faraday_present::Present>::present(state, view, show);
        let (mut keys, mut wallets, mut lines) = (Vec::new(), 0, Vec::new());
        let mut of = |o: &Offered<Press>| match o {
            Offered::Yes(Press::SaveKey(_, _, with)) => keys.push(*with),
            Offered::Yes(Press::SaveWallet(_)) => wallets += 1,
            _ => {}
        };
        for b in &model.0.0 {
            match b {
                Block::Wrapped(each) => each.iter().for_each(|b| of(&b.offered)),
                Block::Action(a) => of(&a.action.offered),
                Block::Empty(e) => lines.push(e.line.as_str().to_owned()),
                _ => {}
            }
        }
        (keys, wallets, lines)
    })
}

/// The first test seed's key record, with `passphrase` where it has one.
fn record(passphrase: Option<&str>) -> Record {
    let seed = faraday_testkit::test_seeds()[0];
    let m = faraday_keys::words::parse(test_compute(), Language::English, seed.words)
        .unwrap_or_else(|_| unreachable!());
    let r = Record::new(kind::KEY).with(field::KEY, &words_payload(&m));
    match passphrase {
        Some(p) => r.with(field::KEY_PASSPHRASE, p.as_bytes()),
        None => r,
    }
}

/// Invariant: The panel offers a key with a passphrase Save while the vault lacks its words and Save with its passphrase while it lacks them with it, a key with none Save alone, and with every key held says so.
/// Regression: Save a key drew its heading and nothing under it.
/// Owner: app
#[test]
fn a_key_is_offered_only_in_the_form_the_vault_lacks() {
    let words = || {
        TestView::device()
            .with_selftest_passed()
            .with_key(faraday_testkit::test_seeds()[0])
    };
    let both = || words().with_passphrase_key(0, "correct horse");
    for (view, held, want) in [
        (words(), None, vec![false]),
        (words(), Some(record(None)), vec![]),
        // The words' own key, then the one with the passphrase.
        (both(), None, vec![false, false, true]),
        (both(), Some(record(None)), vec![true]),
    ] {
        let h = held_in(view, held, None);
        let mut state = open(&h);
        assert_eq!(offered(&h, &state).0, Vec::<bool>::new(), "no panel yet");
        press(&h, &mut state, Press::Kind(0));
        press(&h, &mut state, Press::Add);
        let (keys, _, lines) = offered(&h, &state);
        assert_eq!(keys, want);
        let said = lines
            .iter()
            .any(|l| l == faraday_strings::EN.vault_every_key_saved);
        assert_eq!(said, want.is_empty(), "{lines:?}");
    }
}

/// Invariant: A key recovered from codex32 strings, which has no words, is offered as any key is.
/// Regression: Only a key of words was offered, so a seed held as codex32 or SLIP-39 shares could not be kept.
/// Owner: app
#[test]
fn a_key_of_a_master_seed_is_offered() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&[
            "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
            "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
        ]);
    let h = held_in(view, None, None);
    let mut state = open(&h);
    press(&h, &mut state, Press::Kind(0));
    press(&h, &mut state, Press::Add);
    assert_eq!(offered(&h, &state).0, vec![false]);
}

/// Invariant: A wallet the vault lacks is offered with Save, and one it holds is not: with none left the panel says so.
/// Regression: Save a wallet drew its heading and nothing under it.
/// Owner: app
#[test]
fn a_wallet_is_offered_while_the_vault_lacks_it() {
    for held in [false, true] {
        let kit = faraday_testkit::kits()[0].clone();
        let policy = faraday_bip::policy::WalletPolicy::parse_any(test_compute(), &kit.descriptor)
            .expect("the kit's wallet");
        let record = held.then(|| {
            Record::new(kind::WALLET)
                .with(field::WALLET, policy.to_descriptor_checksummed().as_bytes())
                .with(field::WALLET_NAME, b"Mine")
        });
        let view = TestView::device()
            .with_selftest_passed()
            .with_loaded_wallet(kit);
        let h = held_in(view, record, None);
        let mut state = open(&h);
        press(&h, &mut state, Press::Kind(1));
        press(&h, &mut state, Press::Add);
        let (_, wallets, lines) = offered(&h, &state);
        assert_eq!(wallets, usize::from(!held));
        let said = lines
            .iter()
            .any(|l| l == faraday_strings::EN.vault_every_wallet);
        assert_eq!(said, held, "{lines:?}");
    }
}
