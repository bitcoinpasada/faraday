//! The Secret out sheet as the device draws it (`main`'s `secret_out_sheet` and `plain_sheet`):
//! where a secret goes, and the hold that sends one out as a plain file. The part keeps the
//! state; this reads it and offers its presses.

use faraday_kernel::medium::Words;
use faraday_kernel::{Public, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Offered, Shown, Style};
use faraday_port::values::{Anchor, Medium};
use faraday_present::plain_sheet::{PlainPresses, plain_sheet};
use faraday_secrets::{Ack, Answer, Finished, InVault, Keep, SecretOut, Then};
use faraday_strings::EN;
use faraday_text::Text;

use crate::Press;

/// Where a secret went, told once the sheet has saved it (`main`'s toasts of `secret_to_vault` and
/// `secret_unprotected_now`).
#[derive(Public, PartialEq, Eq)]
pub enum Saved {
    /// The open vault keeps it.
    InVault {
        /// The file's name or the key's label.
        what: Text,
        /// The vault's name.
        vault: Text,
    },
    /// It waits in the Outbox, unprotected.
    Waits {
        /// The names of the files: one, or the shares of a set.
        names: Vec<Text>,
        /// An earlier file of one of those names could not be removed.
        old_stays: bool,
        /// Where the Outbox's files go.
        medium: Medium,
    },
}

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "device.Secrets.Scroll",
    n: 0,
};

pub(crate) const HOLD: Anchor = Anchor {
    scope: "device.Secrets.Hold",
    n: 0,
};

fn press(p: faraday_secrets::Press) -> Press {
    Press::Secrets(p)
}

fn button<'s>(label: Shown<'s>, style: Style, p: faraday_secrets::Press) -> ButtonModel<'s, Press> {
    ButtonModel {
        label,
        style,
        offered: Offered::Yes(press(p)),
        chosen: false,
        icon: None,
    }
}

/// Why the last press changed nothing, in words.
fn answer<'s>(answer: Option<&Answer>) -> Option<Block<'s, Press>> {
    let line = match answer? {
        Answer::NoVaultOpen => Text::of(EN.bip85_no_vault_is_open),
        Answer::VaultRefused(why) => faraday_present::vault_put::put_words(&EN, *why, None),
        Answer::OutboxRefused(why) => faraday_present::refused::refusal_words(&EN, why),
    };
    Some(Block::Heading(Shown::made(line)))
}

fn dialog<'s>(
    blocks: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(blocks),
            foot: ButtonsModel::row(foot),
            beside: Some(press(faraday_secrets::Press::Cancel)),
            close: faraday_organisms::Close::Press(press(faraday_secrets::Press::Cancel)),
            scroll: SCROLL,
        },
        want: 0.0,
    }
}

/// The sheet on show: the ask for the hold while one waits, else the secret waiting; none when
/// nothing is on it.
pub(crate) fn secrets<'s>(
    state: &'s faraday_secrets::State,
    view: &View<'s>,
) -> Option<DialogModel<'s, Press>> {
    let read = state.read();
    if let Some(plain) = read.plain() {
        let vault = read.out().is_some_and(|o| !matches!(o.keep, Keep::None))
            && view.vaults.current().is_some()
            && !read.held().key;
        return Some(plain_sheet(
            plain,
            view,
            PlainPresses {
                hold: press(faraday_secrets::Press::Hold),
                cancel: press(faraday_secrets::Press::Cancel),
                vault: (vault && plain.then == Then::Secret)
                    .then(|| press(faraday_secrets::Press::Vault)),
                id: HOLD,
                scroll: SCROLL,
            },
        ));
    }
    read.out()
        .map(|out| out_sheet(out, read.held(), read.answer(), view))
}

/// Whether the key a secret would be saved as has a passphrase or an extension the vault could
/// keep with it: a public fact of the key, never the text.
fn keeps_a_passphrase(keep: &Keep, view: &View<'_>) -> bool {
    let Keep::Key { fp, .. } = keep else {
        return false;
    };
    let keys = view.session.keys();
    keys.position(*fp)
        .is_some_and(|i| keys.find(*fp).is_some_and(|k| k.has_passphrase) || keys.has_extension(i))
}

/// **Keep its codex32 set** and **Keep its BIP-85 origin** for a seed the sheet saves into a
/// vault, each ticked while the record keeps it; none for another secret or a seed with neither.
fn keeps<'s>(keep: &Keep, view: &View<'_>) -> Option<Block<'s, Press>> {
    let Keep::Key { fp, left, .. } = keep else {
        return None;
    };
    let keeps: Vec<(u8, bool)> = faraday_present::keep::fields_of(view, *fp)
        .into_iter()
        .map(|n| (n, !left.contains(&n)))
        .collect();
    (!keeps.is_empty()).then(|| {
        faraday_present::keep::rows(&EN, &keeps, |k| {
            Offered::Yes(press(faraday_secrets::Press::Field(keeps[k].0)))
        })
    })
}

/// The secret waiting: what it is and who can use it, where it can go (the open vault, or
/// unprotected past a hold), and the forms the file can take. A key whose words the vault holds
/// reads "In" it, with no Save of them.
fn out_sheet<'s>(
    out: &'s SecretOut,
    held: InVault,
    said: Option<&Answer>,
    view: &View<'s>,
) -> DialogModel<'s, Press> {
    let head = if out.ack == Ack::Unknown {
        EN.secret_out_this_may
    } else {
        EN.secret_out_title
    };
    let names: Vec<&str> = out.names().iter().map(|n| n.as_str()).collect();
    let fact = |label: &'static str, value: Shown<'s>| Block::Fact {
        label: Shown::plain(label),
        value,
        mono: false,
    };
    let mut blocks = vec![
        Block::Headline(Shown::plain(head)),
        fact(EN.secret_out_file, Shown::made(Text::joined(&names, ", "))),
        fact(EN.secret_out_what_label, Shown::plain(&out.what)),
        fact(EN.secret_out_who_can, Shown::plain(&out.gives)),
    ];
    let mut foot = Vec::new();
    if !matches!(out.keep, Keep::None) {
        blocks.push(Block::Heading(Shown::plain(EN.secret_out_sealed)));
        if view.vaults.current().is_some() {
            if held.key {
                let vault = faraday_present::vault_put::vault_label(view)
                    .unwrap_or_else(|| Text::of(EN.vaults_vault));
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    EN.secret_out_in_vault,
                    &[vault.as_str()],
                ))));
            } else {
                // A seed's codex32 set and BIP-85 origin go in with it while ticked (`main`'s
                // `secret_keeps`).
                blocks.extend(keeps(&out.keep, view));
                foot.push(button(
                    Shown::plain(EN.plain_into_vault),
                    Style::Filled,
                    faraday_secrets::Press::Vault,
                ));
            }
            // A key with a passphrase, or an Electrum key with an extension, may keep it in the
            // vault too, by the person's choice (`docs/KEY-FORMS.md` §8.4).
            if !held.whole && keeps_a_passphrase(&out.keep, view) {
                foot.push(button(
                    Shown::plain(EN.vault_save_passphrase_button),
                    Style::Tonal,
                    faraday_secrets::Press::VaultWithPassphrase,
                ));
            }
        }
    }
    if out.forms.len() > 1 {
        blocks.push(Block::Buttons(
            out.forms
                .iter()
                .enumerate()
                .map(|(i, f)| ButtonModel {
                    label: Shown::plain(f.label),
                    style: Style::Outlined,
                    offered: Offered::Yes(press(faraday_secrets::Press::Form(i))),
                    chosen: i == out.form,
                    icon: None,
                })
                .collect(),
        ));
    }
    blocks.extend(answer(said));
    let unprotected = if out.to_visit {
        Text::fill(
            EN.secret_out_unprotected_medium,
            &[Words::of(&EN, view.facts.medium).noun()],
        )
    } else {
        Text::fill(
            EN.secret_out_unprotected,
            &[Words::of(&EN, view.facts.medium).for_the()],
        )
    };
    blocks.push(Block::Heading(Shown::made(unprotected)));
    if !out.to_visit {
        blocks.push(fact(
            EN.secret_out_stays_label,
            Shown::plain(EN.secret_out_stays),
        ));
    }
    foot.push(button(
        Shown::made(Text::fill(
            EN.secret_out_put_it_unprotected,
            &[Words::of(&EN, view.facts.medium).for_the()],
        )),
        Style::Tonal,
        faraday_secrets::Press::Unprotected,
    ));
    foot.push(button(
        Shown::plain(EN.secret_out_cancel),
        Style::Text,
        faraday_secrets::Press::Cancel,
    ));
    dialog(blocks, foot)
}

/// What a finished save says: the secret is in the open vault, or waits for the medium
/// unprotected. None for an end that saved nothing.
pub(crate) fn saved(done: &Finished, view: &View<'_>) -> Option<Saved> {
    match done {
        Finished::SavedToVault { what } => Some(Saved::InVault {
            what: what.clone(),
            vault: faraday_present::vault_put::vault_label(view)
                .unwrap_or_else(|| Text::of(EN.vaults_vault)),
        }),
        Finished::Unprotected { names, old_stays } => Some(Saved::Waits {
            names: names.clone(),
            old_stays: *old_stays,
            medium: view.facts.medium,
        }),
        Finished::ToVisit { .. }
        | Finished::Held(_)
        | Finished::Cancelled(_)
        | Finished::Closed => None,
    }
}

/// The medium's noun, mid-sentence, for the hold's ask the update hands on.
pub(crate) fn noun(view: &View<'_>) -> &'static str {
    Words::of(&EN, view.facts.medium).noun()
}
