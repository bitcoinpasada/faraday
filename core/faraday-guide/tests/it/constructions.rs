//! The constructions (`docs/CRYPTO-LEARN.md` §18) the Cryptography tab
//! draws after the blocks of the actions they belong to.

use faraday_guide::how;

/// Invariant: A construction several actions share is told once, after the last of their blocks shown.
/// Regression: The construction is drawn after each of its actions' blocks, or after the first of them.
/// Owner: domain
#[test]
fn a_construction_follows_the_last_block_of_its_actions_shown() {
    let shown: Vec<_> = ["vault-create", "vault-unlock", "vault-seal"]
        .iter()
        .map(|id| how::BLOCKS.iter().find(|b| b.id == *id).expect("a block"))
        .collect();
    let after = |at| -> Vec<&str> {
        how::constructions_after_block(&shown, at)
            .map(|c| c.id)
            .filter(|id| *id == "vault")
            .collect()
    };
    assert!(after(0).is_empty());
    assert!(after(1).is_empty());
    assert_eq!(after(2), ["vault"]);
}
