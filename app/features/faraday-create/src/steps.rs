//! Make a new wallet's steps and the answers Your choices shows (`main`'s `cstep` and the
//! cards `create_steps` lists).
//!
//! The cards a flow lists are Vault (asked first, F351 point 10), Kind, Quorum (a multisig) or
//! Backup form (a single key), Keys and Check. `main`'s other card numbers (Where, Sticks, Vaults,
//! How many) are never reached: no kind makes `into_vaults()` true.

use faraday_kernel::{CarryValue, Public, WalletId};

use crate::kind::NewKind;
use faraday_forms::Form;
use faraday_present::vault_first::VaultAnswer;

/// The flow's steps, in order.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub enum Step {
    /// Use a vault you already have on a stick? Asked first, loaded keys or not (F351 point 10).
    Vault,
    /// Which kind: single key, multisig and the address types behind More kinds.
    Kind,
    /// A multisig's m and n, its path and its account.
    Quorum,
    /// A single key's backup: words or codex32 shares.
    BackupForm,
    /// A key for every slot; Continue makes the wallet.
    Keys,
    /// The descriptor and the paths; Continue marks the wallet checked.
    Check,
}

/// The value an answered step shows in Your choices: never a secret, a kind, a count or a
/// handle.
#[derive(Public)]
pub enum Answer {
    /// The Vault question's answer: none, or a vault open in Faraday.
    Vault(VaultAnswer),
    /// The kind chosen.
    Kind(NewKind),
    /// m of n, and the account where the creation is not at account 0.
    Quorum {
        /// How many keys sign.
        m: usize,
        /// How many keys the wallet has.
        n: usize,
    },
    /// The backup form chosen.
    Backup(Form),
    /// How many slots hold a key, how many there are and how many wait for a cosigner.
    Keys {
        /// How many slots hold a key.
        filled: usize,
        /// How many slots there are.
        of: usize,
        /// How many slots wait for a cosigner.
        waiting: usize,
    },
    /// The wallet made, by its handle: its name is the session's, drawn from the view.
    Check(WalletId),
}
