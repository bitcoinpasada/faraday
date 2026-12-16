//! The items the vault could not read, under its records (`docs/VAULT.md` §7): each by its title,
//! with the field or key at fault and what is wrong with it. No actions.

use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_organisms::content::Block;
use faraday_organisms::{Offered, RowModel, Shown};
use faraday_strings::Strings;
use faraday_text::{Text, text};
use faraday_vault::kdbx::items::Fault;

use crate::Press;

/// The heading "Not read here · n" and a row for each item the store could not read; nothing
/// where it read them all.
pub(crate) fn rows<'s>(
    store: &OpenVaults,
    id: VaultId,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let unread = store.unreadable(id);
    if unread.is_empty() {
        return;
    }
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.vault_not_read,
        &[&Text::num(unread.len() as u64)],
    ))));
    let rows = unread
        .iter()
        .map(|u| RowModel {
            headline: if u.title.as_str().is_empty() {
                Shown::plain(s.vault_no_title)
            } else {
                Shown::made(Text::of(u.title.as_str()))
            },
            supporting: Shown::made(text!(
                "{} · {}",
                u.what.at.as_str(),
                fault(&u.what.fault, s).as_str()
            )),
            trailing: None,
            offered: Offered::No,
            chosen: false,
            whole: true,
            chevron: false,
        })
        .collect();
    blocks.push(Block::Rows(rows));
}

/// What is wrong with the item, in a few words; a wallet's says why its policy is refused, as
/// adding the same text does.
fn fault(f: &Fault, s: &'static Strings) -> Text {
    Text::of(match f {
        Fault::UnknownKind => s.vault_fault_unknown_kind,
        Fault::UnknownField => s.vault_fault_unknown_field,
        Fault::Missing => s.vault_fault_missing,
        Fault::Value => s.vault_fault_value,
        Fault::Twice => s.vault_fault_twice,
        Fault::Format => s.vault_fault_format,
        Fault::SameUuid => s.vault_fault_same_uuid,
        Fault::SameField => s.vault_fault_same_field,
        Fault::Ambiguous => s.vault_fault_ambiguous,
        Fault::Wallet(e) => {
            return Text::fill(
                s.vault_fault_wallet_why,
                &[
                    s.vault_fault_wallet,
                    faraday_strings::bip::policy_error(e).as_str(),
                ],
            );
        }
    })
}
