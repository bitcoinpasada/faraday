//! The vaults the lock before this build sealed, read back with the SHA-256 of each file
//! (`Read::sealed_at_lock`): what a later stick write checks a file against.

use faraday_app_test::TestView;
use faraday_kernel::vaults::{Known, KnownRecord, Name, Read, SealedCopy};
use faraday_kernel::{Carried, Feature};
use faraday_text::Text;
use faraday_vault_seal::{How, Kept, Outcome, Outcomes, SEALED, Why};

use crate::Vaults;

/// Invariant: each vault the last lock sealed is read back by its Outbox file with the SHA-256 written, the vault it is a copy of and what it holds; a vault the lock closed or lost is not.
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
        kept: (digest == 1).then(|| Kept {
            vault: [b'a'; 32],
            holds: vec![KnownRecord::of(Name::key("73c5da0a", false), Known::Plans)],
        }),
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
                kept: None,
            },
            sealed("c.kdbx", 3),
            Outcome {
                id: None,
                name: Text::of("d.kdbx"),
                how: How::Lost(Why::Declined),
                kept: None,
            },
        ]),
    );
    let state = Vaults::start(&mut carried, &view.ctx()).0;
    assert_eq!(
        state.sealed_at_lock(),
        vec![
            SealedCopy {
                name: Text::of("a.kdbx"),
                sha: [1; 32],
                vault: Some([b'a'; 32]),
                holds: Some(vec![KnownRecord::of(
                    Name::key("73c5da0a", false),
                    Known::Plans
                )]),
            },
            SealedCopy {
                name: Text::of("c.kdbx"),
                sha: [3; 32],
                vault: None,
                holds: None,
            },
        ]
    );
}
