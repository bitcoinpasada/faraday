//! A secret saved into the open vault, or put out unprotected: the one drawing of its buttons,
//! the one name of the vault, the one wording of a refused put (04 §12.6). A flow declares its
//! presses (`SaveOut`); it never names the vault, words a refusal of the put, or builds the way
//! to a vault where none is open (decision 10: that way takes Save's place, never a disabled
//! button).

use faraday_kernel::View;
use faraday_kernel::session::VaultFiles;
use faraday_kernel::vaults::{Name, Need, Part, PutRefusal};
use faraday_organisms::{ButtonModel, Offered, Pressed, Shown, Style};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::help::memory_short;

/// The name the open vault shows: the file it was opened from, else its label; none where it has
/// neither, or none is open. What Save's button and the refusals of a put name.
#[must_use]
pub fn vault_label(view: &View<'_>) -> Option<Text> {
    let id = view.vaults.current()?;
    if let Some(name) = view.vaults.name_of(id).filter(|n| !n.is_empty()) {
        return Some(name.clone());
    }
    view.vaults
        .open()
        .records(id)
        .of(kind::SLOT_LABEL)
        .find_map(|(_, r)| r.public_text(field::LABEL))
        .filter(|l| !l.is_empty())
        .map(Text::of)
}

/// One thing a backup plan puts in a vault, by name: `seed` names a seed by its number, and `keys`
/// is how many shares the description has.
#[must_use]
pub fn part_words(s: &Strings, need: &Need, seed: &dyn Fn(usize) -> Text, keys: usize) -> Text {
    match need.part {
        Part::Seed(i) => {
            let with = matches!(need.is, Some(Name::Key(_, true)));
            let words = if with {
                s.vault_item_seed_passphrase
            } else {
                s.vault_item_seed
            };
            Text::fill(words, &[&seed(i)])
        }
        Part::Passphrase(i) => Text::fill(s.plan_passphrase_label, &[&seed(i)]),
        Part::String(i, j) => Text::fill(s.c32_vault_row, &[&string_letter(j), &seed(i)]),
        Part::OldString(i, j) => Text::fill(s.c32_vault_old_row, &[&string_letter(j), &seed(i)]),
        Part::Share(j) => {
            let (n, of) = (Text::num(j as u64 + 1), Text::num(keys as u64));
            Text::fill(s.vault_item_share, &[&n, &of])
        }
        Part::Wallet => Text::of(s.vault_item_wallet_description),
        Part::Plan => Text::of(s.backup_flow_the_plan),
    }
}

/// A codex32 string's share index as it is read, in upper case, by the string's number.
#[must_use]
pub fn string_letter(j: usize) -> Text {
    Text::from_char(faraday_plan::codex32::index_char(j).to_ascii_uppercase()) // public text: a string's letter
}

/// What a put the vault refused says, naming the vault (`name`, or "vault" where it has none):
/// the one wording of every flow that saves a secret into the open vault.
#[must_use]
pub fn put_words(s: &Strings, why: PutRefusal, name: Option<&Text>) -> Text {
    let named = || name.cloned().unwrap_or_else(|| Text::of(s.vaults_vault));
    match why {
        PutRefusal::Holds => Text::fill(s.vault_holds_key, &[&named()]),
        PutRefusal::AsksFirst => Text::fill(s.vault_holds_share, &[&named()]),
        PutRefusal::NoRoom => Text::of(s.vaults_slot_too_small),
        PutRefusal::Unwritable => Text::of(s.vaults_cannot_write),
        PutRefusal::Short(need) => memory_short(s, need, None),
        PutRefusal::NoVault => Text::of(s.vault_no_vault_is_open),
    }
}

/// The way to a vault where none is open, worded from the session's read of its vault files
/// (decision 10): Make a new vault, Unlock {name} or Unlock a vault.
#[must_use]
pub fn vault_way(view: &View<'_>, s: &Strings) -> Text {
    match view.session.vault_files() {
        VaultFiles::None => Text::of(s.vaults_make_a_vault),
        VaultFiles::One(name) => Text::fill(s.vaults_unlock, &[name.as_str()]),
        VaultFiles::Several => Text::of(s.vaults_unlock_way),
    }
}

/// What a flow declares of a secret that can be saved: its presses, each as the flow's one gate
/// offers it, and the words of what puts it out.
pub struct SaveOut<'s, A> {
    /// Save into the open vault.
    pub save: Offered<A>,
    /// Open the vaults page, to make or unlock one: shown in Save's place where none is open.
    pub way: Offered<A>,
    /// What puts the secret out unprotected (the Secret out sheet asks first): the label of each
    /// and its press. Most flows have one, worded [`out_unprotected`].
    pub outs: Vec<(Shown<'s>, Offered<A>)>,
}

/// The label a secret's way out unprotected has.
#[must_use]
pub fn out_unprotected<'s>(s: &Strings) -> Shown<'s> {
    Shown::plain(s.vault_out_unprotected)
}

/// The buttons of a secret that can be saved: Save into {vault} and the ways out, or, where no
/// vault is open, the way to one in Save's place. The flow puts them in its row of buttons.
#[must_use]
pub fn save_out<'s, A: Pressed>(
    view: &View<'_>,
    s: &Strings,
    offers: SaveOut<'s, A>,
) -> Vec<ButtonModel<'s, A>> {
    let mut buttons = Vec::new();
    if view.vaults.current().is_some() {
        let name = vault_label(view).unwrap_or_else(|| Text::of(s.vaults_vault));
        buttons.push(ButtonModel::new(
            Shown::made(Text::fill(s.vault_save_into, &[&name])),
            Style::Filled,
            offers.save,
        ));
    } else {
        buttons.push(ButtonModel::new(
            Shown::made(vault_way(view, s)),
            Style::Tonal,
            offers.way,
        ));
    }
    for (label, offered) in offers.outs {
        buttons.push(ButtonModel::new(label, Style::Text, offered));
    }
    buttons
}
