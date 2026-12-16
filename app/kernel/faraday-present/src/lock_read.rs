//! What a lock keeps and wipes, said once for the Lock card and the Power sheet: each key by its
//! name and where else it is, each wallet likewise, and whether the seals wait for randomness
//! (`main`'s `kept_wiped_now`, `key_vault`, `wallets_wiped` and `seal_waits`). A line reads "in
//! {vault}" only while an open vault still holds a copy, from the vault owner's read
//! (`vaults::Read::kept_in`, worked out where a vault or the session changed); this module only
//! words it.

use faraday_kernel::View;
use faraday_kernel::session::ANSWER_POOL;
use faraday_kernel::vaults::KeptOf;
use faraday_strings::{Strings, fill};
use faraday_text::Text;

/// One line of what a lock wipes, and whether it is kept nowhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wiped {
    /// The line that says it.
    pub line: Text,
    /// Whether nothing was held at all.
    pub nowhere: bool,
}

/// Whether the session's random answers do not hold what the seals of the changed vaults draw:
/// the seed has not arrived, or fewer answers wait than the seals take (`main`'s `seal_waits`).
/// The need is capped at the pool's size: the pool refills as the seals draw, so a lock of more
/// vaults than it holds is no reason to wait for ever (`main`'s `answers_ready`).
#[must_use]
pub fn seal_waits(view: &View<'_>) -> bool {
    let need = view.vaults.seal_answers();
    need > 0 && (!view.session.seeded() || view.session.answers() < need.min(ANSWER_POOL))
}

/// Each session key by its name and where else it is: in the open vault that holds a record of
/// it, with a copy by hand checked in the backup under way (`main`'s `seed_copy_checked`), or
/// nowhere else; then each
/// wallet: in the open vault that holds a record of its descriptor, in a file held, or nowhere
/// else. Not sorted.
#[must_use]
pub fn keys_and_wallets(view: &View<'_>, s: &Strings) -> Vec<Wiped> {
    let kept = view.vaults.kept_in();
    let mut lines = keys(view, s);
    for wallet in view.session.wallets() {
        let vault = vault_of(kept, KeptOf::Wallet(wallet.id));
        let (state, nowhere) = match (vault, wallet_in_files(view, wallet)) {
            (Some(k), _) => (fill(s.vaults_kept_in_vault, &[k.vault.as_str()]), false),
            (None, true) => (String::from(s.vaults_in_files), false),
            (None, false) => (String::from(s.vaults_nowhere_else), true),
        };
        lines.push(Wiped {
            line: Text::of(&format!("{} \u{b7} {state}", wallet.name.as_str())),
            nowhere,
        });
    }
    lines
}

/// Each session key by its name and where else it is, as `keys_and_wallets` words it: the list
/// Remove every key reads, which keeps the wallets.
#[must_use]
pub fn keys(view: &View<'_>, s: &Strings) -> Vec<Wiped> {
    let kept = view.vaults.kept_in();
    let mut lines = Vec::new();
    for key in view.session.keys().all() {
        // A key with no name of its own goes by "Seed {fingerprint}".
        let name = match key.own_name() {
            Some(name) => Text::of(name),
            None => Text::of(&fill(
                s.vaults_seed_n,
                &[faraday_keys::fp_text(key.fingerprint).as_str()],
            )),
        };
        let vault = vault_of(kept, KeptOf::Key(key.id));
        let copied = view.facts.backups.copied(key.fingerprint);
        let (state, nowhere) = match (vault, copied) {
            (Some(k), true) => (fill(s.vaults_in_copy_checked, &[k.vault.as_str()]), false),
            (Some(k), false) => (fill(s.vaults_kept_in_vault, &[k.vault.as_str()]), false),
            (None, true) => (String::from(s.vaults_copy_checked), false),
            (None, false) => (String::from(s.vaults_nowhere_else), true),
        };
        lines.push(Wiped {
            line: Text::of(&format!("{} \u{b7} {state}", name.as_str())),
            nowhere,
        });
    }
    lines
}

fn vault_of(
    kept: &[faraday_kernel::vaults::KeptIn],
    of: KeptOf,
) -> Option<&faraday_kernel::vaults::KeptIn> {
    kept.iter().find(|k| k.of == of)
}

/// Whether a wallet loaded from a file has that file in the Files held.
fn wallet_in_files(view: &View<'_>, wallet: &faraday_kernel::session::WalletView) -> bool {
    match &wallet.source {
        faraday_kernel::session::WalletSource::Named(file) => view
            .session
            .inbox()
            .iter()
            .chain(view.session.outbox())
            .any(|f| f.name.as_str() == file.as_str()),
        _ => false,
    }
}

/// Whether the session holds a key that is in no open vault, with or without a vault open, and
/// has no copy by hand checked: Remove every key asks first then (`main`'s `keys_kept_nowhere`).
#[must_use]
pub fn key_kept_nowhere(view: &View<'_>) -> bool {
    let kept = view.vaults.kept_in();
    view.session.keys().all().any(|key| {
        vault_of(kept, KeptOf::Key(key.id)).is_none() && !view.facts.backups.copied(key.fingerprint)
    })
}

/// Whether the session holds a key or a wallet that is kept nowhere else: in no open vault and,
/// for a wallet, in no file held (`main`'s `unsaved_now`, `idle.rs:228`). The same reads
/// `keys_and_wallets` words, so that the Lock sheet asks first exactly where it lists a line in
/// the error tone.
#[must_use]
pub fn kept_nowhere(view: &View<'_>) -> bool {
    let kept = view.vaults.kept_in();
    key_kept_nowhere(view)
        || view
            .session
            .wallets()
            .iter()
            .any(|w| vault_of(kept, KeptOf::Wallet(w.id)).is_none() && !wallet_in_files(view, w))
}
