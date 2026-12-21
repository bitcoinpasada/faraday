//! The vaults the lock before this build sealed, read back with the SHA-256 of each file
//! (`Read::sealed_at_lock`): what a later stick write checks a file against.

use faraday_app_test::TestView;
use faraday_kernel::vaults::{Read, SealedCopy};
use faraday_kernel::{Carried, Feature};
use faraday_text::Text;
use faraday_vault_seal::{How, Outcome, Outcomes, SEALED, Why};

use crate::Vaults;
use crate::summaries::{SUMMARIES, Summaries, Summary};

/// Invariant: each vault the last lock sealed is read back by its Outbox file with the SHA-256 written and the vault a summary names for that copy; a vault the lock closed or lost is not.
/// Regression: nothing outside the vault owner could read which file a lock sealed each vault into, so a stick write after the lock could not check the file it copied.
/// Owner: app
#[test]
fn each_vault_sealed_at_the_lock_is_read_back_with_its_hash() {
    let view = TestView::device().with_selftest_passed();
    let sealed = |name: &str, digest: u8| Outcome {
        id: None,
        name: Text::of(name),
        how: How::Sealed {
            count: 1,
            digest: [digest; 32],
            step_dropped: false,
        },
    };
    let mut carried = Carried::empty();
    carried.put(
        SEALED,
        &Outcomes(vec![
            sealed("a.kdbx", 1),
            Outcome {
                id: None,
                name: Text::of("b.kdbx"),
                how: How::Closed,
            },
            sealed("c.kdbx", 3),
            Outcome {
                id: None,
                name: Text::of("d.kdbx"),
                how: How::Lost(Why::Declined),
            },
        ]),
    );
    let mut summaries = Summaries::default();
    summaries.merge(Summary {
        file: Text::of("a.kdbx"),
        id: [b'a'; 32],
        name: Text::of("Vault A"),
        entries: 1,
        copies: vec![[1; 32]],
        parents: Vec::new(),
        seen: None,
        wallets: Vec::new(),
    });
    carried.put(SUMMARIES, &summaries);
    let state = Vaults::start(&mut carried, &view.ctx()).0;
    assert_eq!(
        state.sealed_at_lock(),
        vec![
            SealedCopy {
                name: Text::of("a.kdbx"),
                sha: [1; 32],
                vault: Some([b'a'; 32]),
            },
            SealedCopy {
                name: Text::of("c.kdbx"),
                sha: [3; 32],
                vault: None,
            },
        ]
    );
}
