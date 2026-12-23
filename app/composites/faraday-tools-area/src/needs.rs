//! What a tile needs first, as `main`'s `tile_need` reads it (`catalog.rs`): the line the tile
//! shows in its place, and for four tiles a refusal of the press.

use faraday_kernel::session::{FileKind, VaultFiles, WaitingItem, WalletView};
use faraday_kernel::{Tool, View};

/// What a tile needs before it opens.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Need {
    /// Back up a wallet with no wallet loaded.
    NoWallet,
    /// Sweep outside key-making mode.
    Practice,
    /// Sign a message with no single-key wallet whose key is here.
    NoSingleKey,
    /// Every wallet Sign a message would offer waits for its key's backup.
    WaitsBackup,
    /// Check a signed message with no message file and no sample to paste.
    CopySigned,
    /// A vault tile with no vault file: it leads into making one.
    MakeVault,
    /// A vault tile with a vault locked: it leads into unlocking it.
    UnlockVault,
    /// A key's tile whose backup flow is in progress: it leads back into it.
    Continue,
}

/// Which keys' backup flows are in progress with no key made yet (`main`'s `flows.resumable`),
/// given by the parent: their tiles say Continue.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Waits {
    /// A GPG key's.
    pub gpg: bool,
    /// Secure Boot keys'.
    pub secure_boot: bool,
}

impl Waits {
    /// Whether the flow behind this tile is one of them.
    fn of(self, tool: Tool) -> bool {
        (tool == Tool::GpgKey && self.gpg) || (tool == Tool::SecureBoot && self.secure_boot)
    }
}

/// What the tile needs first, if anything.
pub(crate) fn need(tool: Tool, waits: Waits, view: &View<'_>) -> Option<Need> {
    if waits.of(tool) {
        return Some(Need::Continue);
    }
    if tool == Tool::BackUpWallet && view.session.wallets().is_empty() {
        return Some(Need::NoWallet);
    }
    if tool == Tool::Sweep && view.mode.practice {
        return Some(Need::Practice);
    }
    if tool == Tool::SignMessage {
        return sign_message(view);
    }
    if tool == Tool::CheckMessage
        && !view
            .session
            .inbox()
            .iter()
            .any(|f| f.kind == FileKind::Message)
        && view.mode.samples.is_none()
    {
        return Some(Need::CopySigned);
    }
    // The keys the backup flow makes (GPG, Secure Boot) ask for no vault: they are the flow.
    if (tool == Tool::KeepassExport || tool == Tool::Codes)
        && view.vaults.open().ids().next().is_none()
    {
        let files = *view.session.vault_files() != VaultFiles::None;
        return Some(if files {
            Need::UnlockVault
        } else {
            Need::MakeVault
        });
    }
    None
}

/// Sign a message: a single-key wallet with its key here, and one whose key does not wait for
/// its backup.
fn sign_message(view: &View<'_>) -> Option<Need> {
    let mut any = false;
    for w in view.session.wallets() {
        if single(w) && key_loaded(view, w) {
            any = true;
            if !waits(view, w) {
                return None;
            }
        }
    }
    Some(if any {
        Need::WaitsBackup
    } else {
        Need::NoSingleKey
    })
}

/// Whether the wallet is a plain single key: one key and one of the four single-key templates.
fn single(w: &WalletView) -> bool {
    w.policy.silent().is_none()
        && w.policy.keys().len() == 1
        && matches!(
            &*w.policy.template_text(),
            "pkh(@0/**)" | "sh(wpkh(@0/**))" | "wpkh(@0/**)" | "tr(@0/**)"
        )
}

/// The first key's fingerprint bytes.
fn first_fingerprint(w: &WalletView) -> Option<[u8; 4]> {
    Some(w.policy.keys().first()?.fingerprint()?.0)
}

/// Whether the wallet's first key is loaded.
fn key_loaded(view: &View<'_>, w: &WalletView) -> bool {
    first_fingerprint(w).is_some_and(|fp| view.session.keys().position_of(fp).is_some())
}

/// Whether the wallet's first key is held for its backup.
fn waits(view: &View<'_>, w: &WalletView) -> bool {
    let Some(fp) = first_fingerprint(w) else {
        return false;
    };
    view.session.waiting().iter().any(|item| {
        matches!(item, WaitingItem::Held(id)
            if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint.0 == fp))
    })
}
