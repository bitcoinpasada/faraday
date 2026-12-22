//! The plan record as a wallet's Copy the key takes it from a vault that holds it into one added
//! after the lock (`docs/BACKUP-FLOW.md` §15.7, §15.8): copied whole, its extras and notes with
//! it, then given the answers as they are now.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_plan::text::{SealLine, held_in, seals_in, with_seals};
use faraday_text::{Text, text};
use faraday_vault::Record;
use faraday_vault::records::field;

use crate::plan::kept;

/// Costs a parse per plan record. The first plan record of open vault `id` whose wallet `is` the
/// one asked for: a copy of it, and the policy it was kept for.
pub fn held_plan(
    store: &OpenVaults,
    c: &Compute,
    id: VaultId,
    is: &dyn Fn(&WalletPolicy) -> bool,
) -> Option<(Record, WalletPolicy)> {
    kept(store, c, id)
        .into_iter()
        .find(|(_, _, d)| is(&d.policy))
        .and_then(|(_, r, d)| Some((r.to_public()?, d.policy)))
}

/// Costs a parse per plan record. The places of the plan records open vault `id` keeps for `w`,
/// in whichever key order, each with whether `is` tells it apart as kept in another one.
pub fn places(
    store: &OpenVaults,
    c: &Compute,
    id: VaultId,
    w: &WalletPolicy,
    is: &dyn Fn(&WalletPolicy) -> bool,
) -> Vec<(usize, bool)> {
    kept(store, c, id)
        .into_iter()
        .filter(|(_, _, d)| d.is_of(w))
        .map(|(i, _, d)| (i, !is(&d.policy)))
        .collect()
}

/// The answers `answers` as a plan record that held the answers `old` keeps them: with the keys
/// it says wait for their backup and the seal counts of other vaults.
#[must_use]
pub fn answers_over(answers: &str, old: Option<&str>) -> Text {
    let old = old.unwrap_or_default();
    let mut out = Text::of(answers);
    for fp in held_in(old) {
        out.push_str(&text!("held {}\n", &*fp));
    }
    with_seals(&out, &seals_in(old))
}

/// Gives plan record `record` the longest `seals` line each vault of `others` can have in it: for
/// asking whether the record fits once they are sealed, never written.
pub fn room_for_seals(record: &mut Record, others: &[[u8; 32]]) {
    if others.is_empty() {
        return;
    }
    let text = Text::of(record.text(field::PLAN_ANSWERS).unwrap_or_default());
    let mut lines = seals_in(&text);
    for &id in others {
        let longest = SealLine {
            id,
            count: u64::MAX,
            digest: [0; 32],
        };
        match lines.iter_mut().find(|l| l.same_vault(&longest)) {
            Some(line) => *line = longest,
            None => lines.push(longest),
        }
    }
    record.set(field::PLAN_ANSWERS, with_seals(&text, &lines).as_bytes());
}
