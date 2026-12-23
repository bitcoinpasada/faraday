//! What a product's test starts from: a backup kept in the carry, as a lock leaves it.

use faraday_kernel::{CarryValue, View};
use faraday_port::bytes::Bytes;
use faraday_text::Text;

use crate::BackupFlow;
use crate::kept::{KEPT_NAME, Kept};
use crate::kind::{Kind, Step};
use crate::sticks::{Problem, Sealed, Subject, Written};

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

/// The same at its Vaults card, a plan of `vaults` existing vaults (one kept at two places, or two
/// at a place each), no file tried for any yet.
#[must_use]
pub fn kept_secure_boot_in(vaults: usize) -> (Text, Bytes) {
    let mut f = BackupFlow::with_plan(Kind::SecureBoot, existing_vaults(vaults));
    f.step = Step::Vaults;
    (Text::of(KEPT_NAME), Kept::of(&[&f]).encode())
}

/// A plan of `vaults` existing vaults, one or two, each with no file tried for it yet: one vault
/// kept at two places, or two vaults at a place each.
fn existing_vaults(vaults: usize) -> crate::Plan {
    let mut plan = crate::Plan::key_default();
    if vaults > 1 {
        plan.places = (0..vaults).map(|v| vec![v]).collect();
        plan.vaults = vec![crate::VaultPlan::default(); vaults];
    }
    for vp in &mut plan.vaults {
        vp.existing = true;
    }
    plan
}

/// The carry's kept entry, name and body, of one GPG key flow on screen at its Vaults card: a
/// plan of `vaults` existing vaults (one kept at two places, or two at a place each), no file
/// tried for any yet, and nothing made.
#[must_use]
pub fn kept_gpg_at_vaults(vaults: usize) -> (Text, Bytes) {
    let mut f = BackupFlow::with_plan(Kind::Gpg, existing_vaults(vaults));
    f.step = Step::Vaults;
    (Text::of(KEPT_NAME), Kept::of(&[&f]).encode())
}

/// The same of a GPG key restored from its paperkey, for the armoured public key `cert`.
#[must_use]
pub fn kept_gpg_restore_at_vaults(cert: &[u8], vaults: usize) -> (Text, Bytes) {
    let mut f = BackupFlow::with_plan(Kind::Gpg, existing_vaults(vaults));
    f.restore = faraday_paperkey::RestoreFrom::read(cert).ok();
    f.step = Step::Vaults;
    (Text::of(KEPT_NAME), Kept::of(&[&f]).encode())
}

/// The carry's kept entry, name and body, of one GPG key flow on screen at its Vaults card in the
/// round for a vault added after the key was made: two existing vaults at a place each, the key
/// made in Vault 1 and known by the fingerprint of the test kit's GPG key (the one its GPG vault
/// holds), Vault 2 added since; no file tried for either yet.
#[must_use]
pub fn kept_gpg_round() -> (Text, Bytes) {
    let made = faraday_keys::gpg::create(
        &faraday_crypto::Zeroizing::new([0x31; 32]),
        &faraday_crypto::Zeroizing::new([0x42; 32]),
        1_700_000_000,
        Text::of("Test <test@example.org>"), // not wording: the test key's user ID
        0,
    );
    let mut f = BackupFlow::with_plan(Kind::Gpg, existing_vaults(2));
    f.made = true;
    f.made_in = vec![0];
    f.subject = Some(Subject {
        id: crate::make::hex(&made.facts.fingerprint),
        name: Text::of("Test <test@example.org>"), // not wording: the test key's user ID
    });
    f.adding = true;
    f.step = Step::Vaults;
    (Text::of(KEPT_NAME), Kept::of(&[&f]).encode())
}

/// A stick's files as the flow says it wrote them: each name and the SHA-256 of its bytes.
pub type WroteFiles = Vec<(Text, [u8; 32])>;

/// What a wallet's backup flow tells the person now, for the backup model test
/// (`tools/faraday-backup-model`), which holds it against its own reading of the sticks.
pub struct WalletSaid {
    /// Where the flow is.
    pub step: Step,
    /// The plan's answers, as text.
    pub answers: Text,
    /// Each vault of the plan that is made or known, by its number, with its identifier.
    pub vaults: Vec<(usize, [u8; 32])>,
    /// The vaults the next step needs open.
    pub needed: Vec<usize>,
    /// The vaults of the plan to be made now, each by its **Make {vault}**.
    pub to_make: Vec<usize>,
    /// The files each stick said to be written holds, by name and SHA-256; `None` for a stick
    /// still to write.
    pub sticks: Vec<Option<WroteFiles>>,
    /// What tells each stick of `sticks` from the others, whatever its place among them.
    pub targets: Vec<String>,
    /// The keys, by fingerprint, that wait for the last stick.
    pub held: Vec<Text>,
    /// What each vault was last sealed without is named on the card, by the plan's number.
    pub lacks: Vec<usize>,
    /// Why each stick cannot be written now; `None` for one that can.
    pub why: Vec<Option<Problem>>,
    /// The stick that is written next, by its place in `sticks`.
    pub next: Option<usize>,
    /// What is amiss with the stick that is in.
    pub amiss: Option<Problem>,
    /// The round's copy asks what the seeds' records keep.
    pub asks: bool,
    /// Why the round's copy stopped.
    pub stopped: Option<faraday_kernel::vaults::CopyStop>,
}

/// What `state`'s wallet flow says; `None` with none in progress.
#[must_use]
pub fn wallet_said(state: &crate::State, view: &View<'_>) -> Option<WalletSaid> {
    let f = state.inner();
    let f = core::iter::once(f)
        .chain(&f.beside)
        .find(|f| f.kind == Kind::Wallet && f.wallet.is_some())?;
    let w = f.wallet.as_ref()?;
    Some(WalletSaid {
        step: f.step,
        answers: w.answers.clone(),
        vaults: {
            let used = f.plan.used_vaults().into_iter();
            used.filter_map(|v| Some((v, f.plan.vaults.get(v)?.salt?)))
                .collect()
        },
        needed: f.needed_vaults(),
        to_make: {
            let used = f.plan.used_vaults().into_iter();
            used.filter(|&v| f.can_create(v)).collect()
        },
        sticks: f
            .slots
            .iter()
            .map(|s| s.written.as_ref().map(|w| w.files.clone()))
            .collect(),
        targets: f.slots.iter().map(|s| format!("{:?}", s.target)).collect(),
        held: w.held.clone(),
        lacks: w.lacks.iter().map(|l| l.0).collect(),
        why: (0..f.slots.len()).map(|s| f.sends(s, view).err()).collect(),
        next: f.write_slot(),
        amiss: f
            .live
            .reading
            .as_ref()
            .map_or_else(|| f.live.problem.clone(), |r| r.problem.clone()),
        asks: !f.live.keeping.is_empty(),
        stopped: match &f.live.make_why {
            Some(crate::make::MakeWhy::Copy(why)) => Some((**why).clone()),
            _ => None,
        },
    })
}
