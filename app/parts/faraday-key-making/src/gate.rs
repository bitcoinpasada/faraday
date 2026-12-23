//! Lock in: what must hold before the words are added to the session as a key, and the change
//! that adds them (`main`'s `keygen_lock`, `faraday/faraday-core/src/keygen/mod.rs:2016`).

use faraday_kernel::Public;
use faraday_kernel::SelfTest;
use faraday_kernel::View;
use faraday_kernel::session::{AddKey, KeyInput};

use crate::state::State;

/// Why Lock in is refused. None of them is a message of its own on `main`: the passphrase pair's
/// line says it once the second field is begun, and a refused button is drawn dimmed.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum LockRefusal {
    /// The words are not made yet.
    NotMade,
    /// The key is added already.
    Locked,
    /// The self-test has not passed (`Facts::may_load_keys`).
    SelfTest,
    /// A stick is in the way: keys load with none (`docs/SECURITY-MODEL.md`).
    Stick,
    /// Practice makes no key a person could take away (`main`'s `demo_refuses(KLock)`); the
    /// samples that stand in for a made key are open work, so every Lock in is refused there.
    Practice,
    /// The passphrase and the one typed again differ.
    PassphrasesDiffer,
    /// A passphrase typed with hardware keys waits for the eye to show it once.
    EyeWaits,
}

/// Why no key is accepted now, if none is: before the self-test has passed, and with a stick in
/// the way.
pub(crate) fn keys_refused(view: &View<'_>) -> Option<LockRefusal> {
    if !matches!(view.facts.selftest, SelfTest::Passed) {
        return Some(LockRefusal::SelfTest);
    }
    view.facts.stick_in().then_some(LockRefusal::Stick)
}

/// The reason Lock in is refused now, if it is.
pub fn lock_refusal(state: &State, view: &View<'_>) -> Option<LockRefusal> {
    if state.locked() {
        return Some(LockRefusal::Locked);
    }
    if !state.made() {
        return Some(LockRefusal::NotMade);
    }
    if view.mode.practice {
        return Some(LockRefusal::Practice);
    }
    if let Some(why) = keys_refused(view) {
        return Some(why);
    }
    if state.asks_passphrase() {
        let pass = state.pass();
        if pass.waits() {
            return Some(LockRefusal::EyeWaits);
        }
        if pass.differ() {
            return Some(LockRefusal::PassphrasesDiffer);
        }
    }
    None
}

/// The change that adds the key the words made, with the passphrase typed where the key asks one
/// and none otherwise (a key made on its own has no passphrase, `main`'s decision 4). Nothing
/// when the words are not made. The words and the passphrase are copied into wiping types and
/// move into the change. A key made as SLIP-39 shares goes in as its master secret, with no
/// passphrase.
pub fn add_key(state: &State) -> Option<AddKey> {
    if state.shares() {
        let secret = state.secret()?;
        return Some(AddKey {
            key: KeyInput::Seed(faraday_port::bytes::Bytes::new(secret.to_vec())),
            passphrase: None,
        });
    }
    let words = state.phrase()?;
    let passphrase =
        (state.asks_passphrase() && !state.pass().is_empty()).then(|| state.pass().job_copy());
    Some(AddKey {
        key: KeyInput::Words(words),
        passphrase,
    })
}
