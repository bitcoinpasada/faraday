//! A wallet whose seed was loaded from Electrum's seed words (`docs/KEY-FORMS.md` §8.4): its copy
//! by hand is Electrum's words on paper, and nothing of BIP-39's.

use faraday_crypto::work::Compute;
use faraday_plan::{
    Answers, At, Item, Lost, Seed, Shape, What, check, checklist, seeds, stored_map, wallet,
};
use faraday_text::Text;

#[expect(clippy::disallowed_methods, reason = "a mint: the plan's tests")]
pub(crate) fn c() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn single(electrum: bool, passphrase: bool) -> Shape {
    Shape {
        m: 1,
        paths: Vec::new(),
        keys: 1,
        splits: false,
        seeds: vec![Seed {
            name: Text::of("b2e35a7d"),
            here: true,
            shares: false,
            passphrase,
            electrum,
        }],
        vaults: 0,
        seed_alone_fails: false,
        text_files: false,
        silent: false,
        said: false,
    }
}

/// What place 0 of the plan keeps.
fn at_place(shape: &Shape, a: &Answers) -> Vec<What> {
    stored_map(shape, a)
        .into_iter()
        .filter(|s| s.at == At::Place(0))
        .flat_map(|s| s.holds.into_iter().map(|(w, _)| w))
        .collect()
}

/// Invariant: An Electrum seed's plan puts Electrum's words on paper, never BIP-39 words, a SeedQR or a seed file even where the answers tick them; its checklist copies the seed by hand, its passphrase line follows where it has an extension, its words count as the seed in the rebuild check, and no passphrase is advised to be added.
/// Regression: The plan writes an Electrum seed as BIP-39 words or a SeedQR, which its key cannot show or check, or offers to add a BIP-39 passphrase to a key whose extension is fixed when it is made.
/// Owner: domain
#[test]
fn an_electrum_seed_is_planned_as_its_own_words_on_paper() {
    let c = c();
    let shape = single(true, false);
    let mut a = Answers::defaults(&shape);
    a.seeds[seeds::SEEDQR] = true;
    a.seeds[seeds::FILE] = true;
    let held = at_place(&shape, &a);
    assert!(held.contains(&What::electrum_words(0)), "{held:?}");
    assert!(!held.contains(&What::words(0)));
    assert!(!held.contains(&What::seed_qr(0)));
    assert!(
        !stored_map(&shape, &a)
            .iter()
            .any(|s| s.holds.iter().any(|(w, _)| *w == What::seed_file(0))),
        "no file of an Electrum seed's words"
    );
    assert!(checklist(&c, &shape, &a).contains(&Item::Copy(0)));
    assert!(!check(&c, &shape, &a).passphrase_apart);
    // Its words at two places count as the seed, as a BIP-39 seed's do.
    let mut twice = Answers::defaults(&shape);
    twice.set_places(&shape, 2);
    twice.wallet[wallet::PAPER] = false;
    assert_eq!(check(&c, &shape, &twice).lost, Lost::Yes);
    // The same wallet of BIP-39 words is advised a passphrase, and its SeedQR goes on paper.
    let bip39 = single(false, false);
    let mut b = Answers::defaults(&bip39);
    b.seeds[seeds::SEEDQR] = true;
    assert!(check(&c, &bip39, &b).passphrase_apart);
    assert!(at_place(&bip39, &b).contains(&What::seed_qr(0)));

    let extended = single(true, true);
    let list = checklist(&c, &extended, &Answers::defaults(&extended));
    assert!(list.contains(&Item::Passphrase(0)), "{list:?}");
}
