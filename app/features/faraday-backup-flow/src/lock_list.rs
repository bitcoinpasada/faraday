//! What the Lock card lists: what the lock keeps and what it wipes, worked out from the session
//! and the flows, never while drawing (`main`'s `kept_wiped_now`, `backup_flow/screen.rs`
//! `lock_body`).
//!
//! Kept: each backup in progress (the shown one and those beside it, `main`'s `power_lines`) and
//! the files for the stick. Wiped: each vault a sealing lock would lose, the seals waiting for
//! randomness, each key by its name and where else it is, each wallet (the last two the one read
//! the Power sheet shares, `faraday_present::lock_read`); what is nowhere else is first and drawn
//! in the error colour. No line says Make a new wallet ends: nothing the session holds says which
//! feature held a key. The vaults' own lines with their currency
//! come from the backups list's receipts, which no feature reads; they are not here.

use faraday_kernel::View;
use faraday_port::values::Medium;
use faraday_present::lock_read::{Wiped, keys_and_wallets, seal_waits};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::BackupFlow;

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
        // The seals wait for the session's randomness: the changes of every vault that has any
        // would be lost.
        if seal_waits(view) {
            out.wiped.push(Wiped {
                line: Text::of(s.waiting_for_randomness),
                nowhere: true,
            });
            // Each vault with changes that wait for it, unless a line above names it already
            // (`main`'s `kept_wiped_now`).
            // A vault named by two blocks of one name takes two lines; each block removes one.
            let mut named: Vec<&Text> = view
                .vaults
                .lock_blocks()
                .iter()
                .filter(|b| b.loses())
                .map(|b| &b.name)
                .collect();
            for name in view.vaults.unsealed() {
                if let Some(at) = named.iter().position(|n| **n == *name) {
                    named.remove(at);
                    continue;
                }
                out.wiped.push(Wiped {
                    line: Text::of(&format!(
                        "{} \u{b7} {}",
                        name.as_str(),
                        s.vaults_changes_not_sealed
                    )),
                    nowhere: true,
                });
            }
        }
        // Each key and wallet by where else it is, the read the Power sheet shares.
        out.wiped.extend(keys_and_wallets(view, s));
        // What is nowhere else first, where it is read.
        out.wiped.sort_by_key(|l| !l.nowhere);
        out
    }
}
