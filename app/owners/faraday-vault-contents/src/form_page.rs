//! The form's page: the fields typed in, the reason a Save was refused, Save and Cancel.
//! `main`'s `screen.rs` form drawing; the wording is `faraday-strings`'.

use faraday_kernel::View;
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, FieldModel, Offered, Shown, Style};
use faraday_present::offer;
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::edit::Refused;
use crate::form::{Form, Slot};
use crate::{Msg, Press, State, VaultContents};

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, VaultContents>(state, &Msg::Press(press.clone()), press, view)
}

/// The label of the field typed in as `number` of a record of type `k`.
fn label(s: &'static Strings, k: u8, number: u8) -> &'static str {
    match (k, number) {
        (kind::ENTRY, field::TITLE) => s.vaults_title,
        (kind::ENTRY, field::USERNAME) => s.vaults_username,
        (kind::ENTRY, field::PASSWORD) => s.vaults_password,
        (kind::ENTRY, field::URL) => s.vaults_url,
        (kind::ENTRY, field::NOTES) => s.vaults_notes,
        (kind::ENTRY, field::TOTP) => s.vaults_totp_secret,
        (kind::NOTE, _) => s.vaults_text,
        _ => s.vault_name,
    }
}

/// The words for why a Save was refused, as the line under the form.
pub(crate) fn why(s: &'static Strings, refused: Refused) -> &'static str {
    match refused {
        Refused::NoteEmpty => s.vaults_note_empty,
        Refused::EntryNeedsTitle => s.vaults_an_entry_needs,
        Refused::NotATotpKey => s.vaults_not_a_totp_key,
        Refused::Full => s.vaults_slot_too_small,
        Refused::Unwritable | Refused::Locked => s.vaults_cannot_write,
        Refused::Short(_) => s.vaults_memory_short,
        Refused::Kind
        | Refused::NoRecord
        | Refused::LoadsWithWallet
        | Refused::NotLoadable
        | Refused::Holds
        | Refused::TrimRefused => "",
    }
}

/// The dots a hidden secret field shows: one for each character typed, never the text.
fn dots(n: usize) -> Text {
    Text::of(&"\u{2022}".repeat(n))
}

pub(crate) fn page<'s>(
    state: &'s State,
    view: &View<'s>,
    form: &'s Form,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    blocks.push(Block::Headline(Shown::plain(
        match (form.kind, form.record) {
            (kind::SLOT_LABEL, _) => s.vault_rename_the_vault,
            (kind::NOTE, None) => s.vault_add_a_note,
            (kind::ENTRY, None) => s.vault_add_an_entry,
            _ => s.vault_edit,
        },
    )));
    let typing = crate::loading::takes_typing(view) || !form.holds_secrets();
    for (i, f) in form.fields.iter().enumerate() {
        let focused = typing && form.focus == i;
        // A secret field's caret is its part's: its keys move it, so the field draws it there.
        let (text, edit) = match &f.slot {
            Slot::Plain(t) => (Shown::plain(t), None),
            Slot::Secret(p) => {
                let r = p.read(Form::WHICH, typing, view);
                let e = r.edit();
                let edit = faraday_organisms::FieldEdit {
                    first: 0,
                    caret: e.caret,
                    anchor: e.anchor,
                };
                let text = match r.revealed() {
                    Some(t) => Shown::secret(t),
                    None => Shown::made(dots(r.count())),
                };
                (text, Some(edit))
            }
        };
        blocks.push(Block::Field(FieldModel {
            keys: faraday_organisms::KeyFn::root(),
            edit,
            label: Some(Shown::plain(label(s, form.kind, f.number))),
            text,
            focused,
            error: None,
            offered: if typing {
                gate(state, view, Press::FormFocus(i))
            } else {
                Offered::No
            },
        }));
    }
    if form
        .fields
        .iter()
        .any(|f| matches!(f.slot, Slot::Secret(_)))
    {
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            if form.eye_open() {
                s.tip_hide
            } else {
                s.tip_show
            },
            Style::Text,
            Press::FormEye,
        )]));
    }
    if let Some(m) = form.memory.as_ref().filter(|m| m.free.is_some()) {
        blocks.push(Block::Heading(Shown::made(faraday_present::memory_short(
            s, m.need, m.free,
        ))));
    } else if let Some(e) = form.error.map(|e| why(s, e)).filter(|t| !t.is_empty()) {
        blocks.push(Block::Heading(Shown::plain(e)));
    }
    blocks.push(Block::Buttons(vec![
        button(state, view, s.vault_cancel, Style::Tonal, Press::FormCancel),
        ButtonModel {
            label: Shown::plain(s.vault_save),
            style: Style::Filled,
            offered: if form.saving {
                Offered::No
            } else {
                gate(state, view, Press::FormSave)
            },
            chosen: false,
            icon: None,
        },
    ]));
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: gate(state, view, press),
        chosen: false,
        icon: None,
    }
}
