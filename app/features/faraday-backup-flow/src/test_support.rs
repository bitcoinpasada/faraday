//! What a product's test starts from: a backup kept in the carry, as a lock leaves it.

use faraday_kernel::CarryValue;
use faraday_port::bytes::Bytes;
use faraday_text::Text;

use crate::BackupFlow;
use crate::kept::{KEPT_NAME, Kept};
use crate::kind::{Kind, Step};
use crate::sticks::{Sealed, Subject, Written};

/// The carry's kept entry, name and body, of one Secure Boot keys flow on screen at its Lock
/// card: two places, each keeping Vault 1's stick, the keys made in Vault 1 and sealed there.
#[must_use]
pub fn kept_secure_boot_at_lock() -> (Text, Bytes) {
    let mut f = BackupFlow::new(Kind::SecureBoot);
    f.made = true;
    f.made_in = vec![0];
    f.subject = Some(Subject {
        id: Text::of("ab12"),
        name: Text::of("Owner"), // not wording: a test subject's name
    });
    f.plan.vaults[0].salt = Some([9; 32]);
    f.plan.vaults[0].file = Some(Text::of("vault.fvault"));
    f.sealing = vec![Sealed {
        vault: 0,
        name: Text::of("vault.fvault"),
        len: 12,
        sha: [3; 32],
    }];
    f.step = Step::Lock;
    (Text::of(KEPT_NAME), Kept::of(&[&f]).encode())
}

/// The carry's kept entry, name and body, of one Secure Boot keys flow at Done, on screen: two
/// places, each keeping Vault 1's stick, both written to a stick labelled `label` with no volume
/// serial, each holding `files`.
#[must_use]
pub fn kept_secure_boot_done_on(label: &str, files: &[&str]) -> (Text, Bytes) {
    let mut f = BackupFlow::new(Kind::SecureBoot);
    f.made = true;
    f.made_in = vec![0];
    f.subject = Some(Subject {
        id: Text::of("ab12"),
        name: Text::of("Owner"), // not wording: a test subject's name
    });
    f.plan.vaults[0].salt = Some([9; 32]);
    f.plan.vaults[0].file = Some(Text::of("vault.fvault"));
    f.sealing = vec![Sealed {
        vault: 0,
        name: Text::of("vault.fvault"),
        len: 12,
        sha: [3; 32],
    }];
    for slot in &mut f.slots {
        slot.written = Some(Written {
            stick: Text::new(),
            label: Text::of(label),
            serial: None,
            time: None,
            files: files.iter().map(|n| (Text::of(n), [4; 32])).collect(),
        });
    }
    f.step = Step::Done;
    (Text::of(KEPT_NAME), Kept::of(&[&f]).encode())
}

/// The carry's kept entry, name and body, of one Secure Boot keys flow on screen at its Vaults
/// card: two places, each keeping Vault 1's stick, Vault 1 an existing vault with no file tried
/// for it yet, and nothing made.
#[must_use]
pub fn kept_secure_boot_at_vaults() -> (Text, Bytes) {
    let mut f = BackupFlow::new(Kind::SecureBoot);
    f.plan.vaults[0].existing = true;
    f.step = Step::Vaults;
    (Text::of(KEPT_NAME), Kept::of(&[&f]).encode())
}
