//! Which seeds of a plan a stick keeps anything of (`docs/BACKUP-FLOW.md` §10.2): a key made here
//! is held until that stick is written.

use faraday_plan::codex32::C32;
use faraday_plan::{Answers, At, Seed, Shape, Spot, Tag, What};
use faraday_text::Text;

/// Invariant: A seed is on a stick where a vault keeps any piece of it, a passphrase kept alone or a codex32 string too, and not where all of it is on paper.
/// Regression: Only a seed whole in a vault counted, so the key was released with its passphrase or its strings in no written backup.
/// Owner: domain
#[test]
fn a_piece_of_a_seed_in_a_vault_is_on_a_stick() {
    let c = crate::electrum_seed::c();
    let shape = Shape {
        m: 1,
        paths: Vec::new(),
        keys: 1,
        seeds: vec![Seed {
            name: Text::of("b2e35a7d"),
            here: true,
            shares: false,
            passphrase: true,
            electrum: false,
        }],
        splits: false,
        vaults: 0,
        seed_alone_fails: false,
        text_files: false,
        silent: false,
        said: false,
    };
    let kept = |in_vault: Vec<What>| {
        let mut answers = Answers::defaults(&shape);
        answers.codex32 = vec![C32 {
            seed: 0,
            k: 2,
            length: 48,
            indices: vec![1, 2],
            identifier: *b"test",
            unknown: 0,
        }];
        let paper = [What::words(0), What::Passphrase(0)];
        answers.map = Some(vec![
            Spot {
                at: At::Place(0),
                holds: paper.map(|w| (w, Tag::Secret)).into(),
            },
            Spot {
                at: At::Vault(0),
                holds: in_vault.into_iter().map(|w| (w, Tag::Sealed)).collect(),
            },
            Spot {
                at: At::Stick(0, 0),
                holds: vec![(What::VaultStick(0), Tag::Sealed)],
            },
        ]);
        answers.seed_on_stick(&c, &shape, 0)
    };
    assert!(kept(vec![What::PassphraseSealed(0)]));
    assert!(kept(vec![What::codex32_share(0, 1)]));
    assert!(!kept(vec![What::Wallet]));
}
