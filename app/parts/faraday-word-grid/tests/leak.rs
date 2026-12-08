//! The wipe of the word grid's public secret type, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_bip::bip39::Language;
use faraday_leak_scan::Leak;
use faraday_word_grid::WordEntry;

#[global_allocator]
static LEAK: Leak = Leak::new();

/// Invariant: a `WordEntry` wipes the words committed in it when it drops.
/// Regression: `WordEntry`'s `Drop` stopped calling its wipe, so a seed's typed words stayed in their block.
/// Owner: app
#[test]
fn a_dropped_word_entry_wipes_its_words() {
    let make = || {
        let mut e = WordEntry::new(Language::English, 12);
        for c in ['m', 'b', 'w', 'f', 'g', 'h', 'j', 'k', 'l', 'n'] {
            assert!(e.type_char(c));
            assert!(e.commit_candidate(0));
        }
        e
    };
    let e = make();
    let form: Vec<u8> = e.committed_indices().flat_map(u16::to_le_bytes).collect();
    assert_eq!(form.len(), 20);
    drop(e);
    assert!(Leak::wiped(&form, make));
}
