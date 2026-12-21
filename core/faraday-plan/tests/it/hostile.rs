//! The plan's text as a vault file keeps it, damaged (`docs/spec/07-tests.md` §7.4).

use faraday_plan::{Answers, Note, Seed, Shape};
use faraday_text::Text;

const PLAN: &[u8] = include_bytes!("../../../../fuzz/faraday/corpus/plan_text/plan.txt");
const NOTE: &[u8] = include_bytes!("../../../../fuzz/faraday/corpus/plan_text/note.txt");
const MOVED: &[u8] = include_bytes!("../../../../fuzz/faraday/corpus/plan_text/note2.txt");
const MOVED_UNCLEAN: &[u8] =
    include_bytes!("../../../../fuzz/faraday/corpus/plan_text/moved-unclean.txt");
const VAULTNAME_UNCLEAN: &[u8] =
    include_bytes!("../../../../fuzz/faraday/corpus/plan_text/vaultname-unclean.txt");

/// The fuzz target's wallet shapes: one seed here or not, a silent
/// wallet, and two-of-three wallets with passphrases, shares, vaults and
/// spending paths.
fn shapes() -> [Shape; 4] {
    fn shape(m: usize, seeds: &[(bool, bool, bool)], vaults: usize, paths: Vec<u64>) -> Shape {
        Shape {
            m,
            paths,
            keys: seeds.len(),
            seeds: seeds
                .iter()
                .enumerate()
                .map(|(i, &(here, shares, passphrase))| Seed {
                    name: Text::of(&format!("{i:08x}")),
                    here,
                    shares,
                    passphrase,
                    electrum: false,
                })
                .collect(),
            splits: seeds.len() > 1,
            vaults,
            seed_alone_fails: seeds.len() > 1,
            text_files: false,
            silent: false,
            said: false,
        }
    }
    let mut silent = shape(1, &[(true, false, false)], 0, vec![]);
    silent.silent = true;
    [
        silent,
        shape(1, &[(false, false, false)], 0, vec![]),
        shape(
            2,
            &[
                (true, false, true),
                (true, false, false),
                (false, false, false),
            ],
            2,
            vec![],
        ),
        shape(
            2,
            &[
                (true, false, false),
                (false, true, false),
                (true, false, false),
            ],
            3,
            vec![0b011, 0b101],
        ),
    ]
}

/// Invariant: No damaged copy of a saved backup plan or of its notes makes the plan's reader panic or hang.
/// Regression: A row number read from the plan's text indexes past the rows the wallet has.
/// Owner: domain
#[test]
fn hostile_plan_text() {
    faraday_test_support::sweep(
        "plan_text",
        &[PLAN, NOTE, MOVED, MOVED_UNCLEAN, VAULTNAME_UNCLEAN],
        |bytes| {
            let text = String::from_utf8_lossy(bytes);
            for shape in &shapes() {
                let _ = Answers::from_text(shape, &text);
            }
            for seeds in [0, 1, 4, usize::MAX] {
                let _ = Note::from_text(&text, seeds);
            }
        },
    );
}
