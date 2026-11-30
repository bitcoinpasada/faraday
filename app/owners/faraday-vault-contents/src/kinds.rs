//! The kinds a vault's contents are listed by, and what is listed (`area.rs:3857`, `search.rs`).

use faraday_keys::vault::{OpenVaults, RecordView, VaultId, gpg_field};
use faraday_strings::Strings;
use faraday_vault::records::{field, kind};

/// The kinds a vault's contents are listed by, with the record types each shows: Bitcoin keys,
/// Wallets, Entries, Notes, GPG keys, Secure Boot.
pub(crate) const KINDS: [&[u8]; 6] = [
    &[kind::KEY, kind::PASSPHRASE, kind::CODEX32_SHARE],
    &[kind::WALLET, kind::WALLET_SHARE],
    &[kind::ENTRY],
    &[kind::NOTE, kind::SHEET],
    &[kind::GPG],
    &[kind::SECURE_BOOT],
];

/// The kind's name on its row.
pub(crate) fn name(s: &'static Strings, k: usize) -> &'static str {
    match k {
        0 => s.vaults_bitcoin_keys,
        1 => s.vaults_wallets,
        2 => s.vaults_entries,
        3 => s.vaults_notes,
        4 => s.vaults_gpg_keys,
        _ => s.vaults_secure_boot,
    }
}

/// Only Wallets, Entries and GPG keys are searched (`search.rs:73-75`).
pub(crate) fn searchable(k: usize) -> bool {
    matches!(k, 1 | 2 | 4)
}

/// The record's public title, the text a search matches: an entry's title, a wallet's name, a
/// wallet share's wallet name, a GPG key's user ID.
pub(crate) fn public_title<'a>(r: RecordView<'a>) -> Option<&'a str> {
    match r.kind() {
        kind::ENTRY => r.public_text(field::TITLE),
        kind::WALLET => r.public_text(field::WALLET_NAME),
        kind::WALLET_SHARE => r.public_text(field::SHARE_WALLET_NAME),
        kind::GPG => r.public_text(gpg_field::USER_ID),
        _ => None,
    }
}

/// Whether the record is shown for the query: live, case-insensitive, on the public title. An
/// empty query, or a kind that is not searched, matches every record.
fn matches(r: RecordView<'_>, k: usize, query: &str) -> bool {
    if query.is_empty() || !searchable(k) {
        return true;
    }
    let want = query.to_lowercase();
    public_title(r).is_some_and(|t| t.to_lowercase().contains(&want))
}

/// The records of kind `k` of vault `id`, by index, those the query leaves.
pub(crate) fn items(store: &OpenVaults, id: VaultId, k: usize, query: &str) -> Vec<usize> {
    let Some(kinds) = KINDS.get(k) else {
        return Vec::new();
    };
    store
        .records(id)
        .iter()
        .filter(|(_, r)| kinds.contains(&r.kind()) && matches(*r, k, query))
        .map(|(i, _)| i)
        .collect()
}

/// How many records of kind `k` vault `id` holds, whatever the query.
pub(crate) fn count(store: &OpenVaults, id: VaultId, k: usize) -> usize {
    items(store, id, k, "").len()
}

/// The kind a record of type `t` is listed under.
pub(crate) fn kind_of(t: u8) -> Option<usize> {
    KINDS.iter().position(|k| k.contains(&t))
}
