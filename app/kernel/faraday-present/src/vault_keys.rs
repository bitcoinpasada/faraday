//! The open vaults' key rows (04 §12.6, K22; WALLETS §14, "An open vault's keys on the Keys
//! card"): each key record of an open vault that the session does not hold, under the vault's
//! name, the record's label (or "Seed") over its fingerprint. A flow that offers such a key for a
//! slot draws them through `blocks`, so no screen builds a list of its own; what a press sends is
//! the flow's.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::FileKind;
use faraday_kernel::{FileId, View, WalletId};
use faraday_keys::vault::VaultId;
use faraday_organisms::content::Block;
use faraday_organisms::{ChoiceModel, Drawn, Offered, OptionRow, Shown};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

/// One key record of an open vault whose key the session does not hold. Nothing here is a secret.
pub struct VaultKeyRow {
    /// The vault that keeps the record.
    pub vault: VaultId,
    /// The record's place in the vault.
    pub record: usize,
    /// The key's fingerprint.
    pub fingerprint: Fingerprint,
    /// The record's label, as the vault's own list names it; empty where it has none.
    pub label: Text,
    /// The name the vault shows: its label, else the file it was opened from.
    pub vault_name: Text,
    /// A seed kept with no passphrase (`vaults::VaultKey::no_passphrase`).
    no_passphrase: bool,
}

/// The key records of the open vaults that the session does not hold, in the vaults' order, as
/// the vault owner read them (`vaults::Read::vault_keys`). Each fingerprint is listed once, under
/// the first vault that keeps it; a vault read at another version than the open one is left out
/// until the vault owner reads it again. A lookup, private to the kernel: a screen reads one row by
/// [`row_of`] or [`row_for`] and the list is drawn only by [`blocks`], so no screen can build the list itself.
#[must_use]
pub(crate) fn rows(view: &View<'_>) -> Vec<VaultKeyRow> {
    let mut out: Vec<VaultKeyRow> = Vec::new();
    for (row, _) in every(view) {
        if !out.iter().any(|o| o.fingerprint == row.fingerprint) {
            out.push(row);
        }
    }
    out
}

/// Every key record of the open vaults that the session does not hold, each with the session
/// wallets it is a key of.
fn every(view: &View<'_>) -> Vec<(VaultKeyRow, Vec<WalletId>)> {
    let open = view.vaults.open();
    let mut out = Vec::new();
    for read in view.vaults.vault_keys() {
        if !open.ids().any(|v| v == read.vault) || open.version(read.vault) != read.version {
            continue;
        }
        for key in &read.keys {
            let fingerprint = key.fingerprint;
            if view.session.keys().position(fingerprint).is_some() {
                continue;
            }
            let label = open
                .records(read.vault)
                .get(key.record)
                .and_then(|r| r.public_text(field::KEY_LABEL))
                .unwrap_or("")
                .trim();
            let of = read.wallet_keys.iter().filter(|k| k.0 == key.record);
            out.push((
                VaultKeyRow {
                    vault: read.vault,
                    record: key.record,
                    fingerprint,
                    label: Text::of(label),
                    vault_name: read.name.clone(),
                    no_passphrase: key.no_passphrase,
                },
                of.map(|k| k.1).collect(),
            ));
        }
    }
    out
}

/// The open vaults' key record of `fingerprint`, where the session does not hold it, as
/// [`rows`] lists it; `None` for a key no open vault offers. For a slot any key may fill; the key
/// of a wallet that is known is [`row_for`]'s. A lookup.
#[must_use]
pub fn row_of(view: &View<'_>, fingerprint: Fingerprint) -> Option<VaultKeyRow> {
    rows(view)
        .into_iter()
        .find(|r| r.fingerprint == fingerprint)
}

/// The open vaults' record of the key `fingerprint` of session wallet `wallet`, where the session
/// does not hold it (`main`'s `vault_key_for`): the first, in any open vault, whose key at the
/// wallet's path is the wallet's, public key and chain code both, as the vault owner worked it out
/// (`vaults::VaultKeys::wallet_keys`). The fingerprint only finds a candidate, so another key of
/// the same fingerprint is never it. A lookup.
#[must_use]
pub fn row_for(view: &View<'_>, wallet: WalletId, fingerprint: Fingerprint) -> Option<VaultKeyRow> {
    every(view)
        .into_iter()
        .find(|(row, of)| row.fingerprint == fingerprint && of.contains(&wallet))
        .map(|(row, _)| row)
}

/// The seeds the open vaults keep with no passphrase, which a wallet short of a key may use with
/// one (F62, **Load with a passphrase**): what the vault owner's sheet of them lists, and empty
/// where no page offers it. A lookup.
#[must_use]
pub fn passphrase_seeds(view: &View<'_>) -> Vec<VaultKeyRow> {
    let mut rows = rows(view);
    rows.retain(|r| r.no_passphrase);
    rows
}

/// The rows of `rows(view)` under their vaults' names: each vault's heading, then its keys, the
/// label (or "Seed") over the fingerprint. `offer(fingerprint)` is each row's press as the flow's
/// gate offers it (its refusal, 03 A10): a vault's rows take a press only while every row of it is
/// offered or refused drawn as usual (a press then reaches the flow, which answers its refusal);
/// a row the gate refuses dimmed dims its vault's list. A row offered nothing is not listed.
pub fn blocks<'s, A>(
    view: &View<'_>,
    s: &'static Strings,
    offer: impl Fn(Fingerprint) -> Offered<A>,
) -> Vec<Block<'s, A>> {
    let mut blocks = Vec::new();
    let mut list: Vec<OptionRow<'s, A>> = Vec::new();
    let mut enabled = true;
    let mut under: Option<Text> = None;
    let close =
        |blocks: &mut Vec<Block<'s, A>>, name: Text, list: Vec<OptionRow<'s, A>>, enabled| {
            if list.is_empty() {
                return;
            }
            blocks.push(Block::Heading(Shown::made(name)));
            blocks.push(Block::Choose(ChoiceModel {
                rows: list,
                more: None,
                enabled,
            }));
        };
    for row in rows(view) {
        if under.as_ref() != Some(&row.vault_name) {
            if let Some(name) = under.take() {
                close(&mut blocks, name, core::mem::take(&mut list), enabled);
            }
            under = Some(row.vault_name.clone());
            enabled = true;
        }
        let press = match offer(row.fingerprint) {
            Offered::Yes(p) | Offered::Refused(p, Drawn::AsUsual) => p,
            Offered::Refused(p, Drawn::Dimmed) => {
                enabled = false;
                p
            }
            Offered::No => continue,
        };
        let name = match faraday_keys::own_name(row.fingerprint, row.label.as_str()) {
            Some(name) => Shown::made(Text::of(name)),
            None => Shown::plain(s.vaults_seed),
        };
        list.push(OptionRow {
            name,
            line: Shown::made(faraday_organisms::fp_text(row.fingerprint.0)),
            on: false,
            press,
            tip: None,
        });
    }
    if let Some(name) = under {
        close(&mut blocks, name, list, enabled);
    }
    blocks
}

/// A vault file held that no open vault came from: what **Unlock {name}** opens.
pub struct LockedVault {
    /// The file in the Inbox or the Outbox.
    pub file: FileId,
    /// Its name, as Files shows it.
    pub name: Text,
}

/// An open vault and the file it was opened from: what **Load from {name}** loads.
pub struct OpenVault {
    /// The file in the Inbox or the Outbox.
    pub file: FileId,
    /// Its name, as Files shows it.
    pub name: Text,
}

/// The open vaults whose file is held and that keep a key or a wallet the session does not hold,
/// in Files' order, the Outbox's first. A lookup.
#[must_use]
pub fn to_load(view: &View<'_>) -> Vec<OpenVault> {
    let keys = every(view);
    let session = view.session;
    let files = session.outbox().iter().chain(session.inbox());
    let mut seen: Vec<VaultId> = Vec::new();
    let mut out = Vec::new();
    for file in files.filter(|f| f.kind == FileKind::Vault) {
        let Some(vault) = view.vaults.opened_from(file.id) else {
            continue;
        };
        if seen.contains(&vault) {
            continue;
        }
        seen.push(vault);
        if view.vaults.lends_wallet(file.id) || keys.iter().any(|(row, _)| row.vault == vault) {
            out.push(OpenVault {
                file: file.id,
                name: file.name.clone(),
            });
        }
    }
    out
}

/// Whether a vault is open and no open vault keeps a wallet: what they hold is seeds alone, so
/// the wallet's description comes from elsewhere. A lookup.
#[must_use]
pub fn only_seeds(view: &View<'_>) -> bool {
    let open = view.vaults.open();
    let mut vaults = open.ids().peekable();
    vaults.peek().is_some() && vaults.all(|v| open.records(v).of(kind::WALLET).next().is_none())
}

/// The vault files held, the Outbox's first, each name and each vault's copies once, and whether any is held at all
/// (an open vault's file counts): the ways to the keys of a vault not open now (`main`'s
/// `vault_files`). A lookup.
#[must_use]
pub fn locked(view: &View<'_>) -> (bool, Vec<LockedVault>) {
    let mut seen: Vec<(FileId, &Text)> = Vec::new();
    let mut out = Vec::new();
    let session = view.session;
    for file in session.outbox().iter().chain(session.inbox()) {
        if file.kind != FileKind::Vault
            || seen.iter().any(|(id, n)| {
                n.eq_ignore_ascii_case(&file.name) || view.vaults.same_vault(*id, file.id)
            })
        {
            continue;
        }
        seen.push((file.id, &file.name));
        if view.vaults.open_at(file.id).is_none() {
            out.push(LockedVault {
                file: file.id,
                name: file.name.clone(),
            });
        }
    }
    (!seen.is_empty(), out)
}
