//! What the Lock card lists: what the lock keeps and what it wipes, worked out from the session
//! and the flows, never while drawing (`main`'s `kept_wiped_now`, `backup_flow/screen.rs`
//! `lock_body`).
//!
//! Kept: each backup in progress (the shown one and those beside it, `main`'s `power_lines`) and
//! the files for the stick. Wiped: a key made and held until its backup is written, each vault a
//! sealing lock would lose, each key by its name and where else it is, each wallet; what is
//! nowhere else is first and drawn in the error colour. The vaults' own lines with their currency
//! come from the backups list's receipts, which no feature reads; they are not here.

use faraday_kernel::View;
use faraday_kernel::session::{WaitingItem, WalletSource};
use faraday_port::values::Medium;
use faraday_strings::{Strings, fill};
use faraday_text::Text;

use crate::BackupFlow;

/// One line of what the lock wipes, and whether it is kept nowhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wiped {
    pub line: Text,
    pub nowhere: bool,
}

/// The two lists of the Lock card.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct LockList {
    pub kept: Vec<Text>,
    pub wiped: Vec<Wiped>,
}

/// Where a file waits to go, mid-sentence, by the medium the device boots from.
fn for_the(medium: Medium, s: &Strings) -> &'static str {
    match medium {
        Medium::SdCard => s.medium_for_the_card_or_stick_inline,
        Medium::Stick | Medium::Desktop => s.medium_for_the_stick_inline,
    }
}

impl BackupFlow {
    /// The flows a lock carries: this one and the ones beside it.
    fn all_flows(&self) -> impl Iterator<Item = &BackupFlow> {
        std::iter::once(self).chain(self.beside.iter())
    }

    /// What the lock keeps and wipes from `view`.
    pub(crate) fn lock_list(&self, view: &View<'_>, s: &Strings) -> LockList {
        let mut out = LockList::default();
        // A backup made and not yet written is carried across the lock.
        for f in self.all_flows().filter(|f| f.waiting()) {
            let (n, m) = f.written_of();
            let name = f.subject.as_ref().map_or_else(
                || Text::of(crate::present::kind_name(s, f.kind)),
                |sub| sub.name.clone(),
            );
            out.kept.push(Text::fill(
                s.backup_flow_power,
                &[&name, &Text::num(n as u64), &Text::num(m as u64)],
            ));
        }
        let files = view.session.outbox().len();
        if files > 0 {
            let noun = if files == 1 {
                s.vaults_file
            } else {
                s.vaults_files
            };
            out.kept.push(Text::of(&format!(
                "{files} {noun} {}",
                for_the(view.facts.medium, s)
            )));
        }
        // A key held until its backup is written is Make a new wallet under way.
        if view
            .session
            .waiting()
            .iter()
            .any(|w| matches!(w, WaitingItem::Held(_)))
        {
            out.wiped.push(Wiped {
                line: Text::of(s.lock_held_ends),
                nowhere: true,
            });
        }
        // A vault a sealing lock cannot seal loses its changes; one short of memory is tried
        // again and one whose item moved out waits for the file it moved to.
        for b in view.vaults.lock_blocks().iter().filter(|b| b.loses()) {
            out.wiped.push(Wiped {
                line: Text::of(&format!(
                    "{} \u{b7} {}",
                    b.name.as_str(),
                    s.vaults_changes_not_sealed
                )),
                nowhere: true,
            });
        }
        for key in view.session.keys().all() {
            let fp: String = key
                .fingerprint
                .0
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            // A key with no name of its own goes by "Seed {fingerprint}".
            let name =
                if key.label.as_str().is_empty() || key.label.as_str().eq_ignore_ascii_case(&fp) {
                    Text::of(&fill(s.vaults_seed_n, &[&fp]))
                } else {
                    key.label.clone()
                };
            // No copy of a key is checked on `next` yet (`main`'s `seed_copy_checked`), and no
            // vault is open to hold it.
            out.wiped.push(Wiped {
                line: Text::of(&format!(
                    "{} \u{b7} {}",
                    name.as_str(),
                    s.vaults_nowhere_else
                )),
                nowhere: true,
            });
        }
        let in_files = |name: &str| {
            view.session
                .inbox()
                .iter()
                .chain(view.session.outbox())
                .any(|f| f.name.as_str() == name)
        };
        for wallet in view.session.wallets() {
            let (state, nowhere) = match &wallet.source {
                WalletSource::Vault(v) => (fill(s.vaults_kept_in_vault, &[v.as_str()]), false),
                WalletSource::Named(file) if in_files(file.as_str()) => {
                    (String::from(s.vaults_in_files), false)
                }
                _ => (String::from(s.vaults_nowhere_else), true),
            };
            out.wiped.push(Wiped {
                line: Text::of(&format!("{} \u{b7} {state}", wallet.name.as_str())),
                nowhere,
            });
        }
        // What is nowhere else first, where it is read.
        out.wiped.sort_by_key(|l| !l.nowhere);
        out
    }
}
