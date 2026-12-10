//! What a vault's refusal of a put says, the one wording of every page that saves a key, a wallet,
//! a node or a plan into a vault (A45): the vault owner's `PutRefusal` is a kind, and its words are
//! here, from the strings file.

use faraday_kernel::vaults::PutRefusal;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::help::memory_short;

/// Why a put went nowhere, `vault` naming the vault where the page knows its name (a held key or
/// share says which vault holds it; the word "Vault" stands where it does not).
#[must_use]
pub fn put_refusal_words(why: PutRefusal, vault: Option<&Text>, s: &Strings) -> Text {
    let named = || vault.map_or_else(|| Text::of(s.vaults_vault), Text::duplicate);
    match why {
        PutRefusal::NoVault => Text::of(s.vault_no_vault_is_open),
        PutRefusal::NoRoom => Text::of(s.vaults_slot_too_small),
        PutRefusal::Unwritable => Text::of(s.vaults_cannot_write),
        PutRefusal::Holds => Text::fill(s.vault_holds_key, &[&named()]),
        PutRefusal::AsksFirst => Text::fill(s.vault_holds_share, &[&named()]),
        PutRefusal::Short(need) => memory_short(s, need, None),
    }
}
