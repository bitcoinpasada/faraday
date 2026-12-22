//! The form's page: the fields typed in, the reason a Save was refused, Save and Cancel.
//! `main`'s `screen.rs` form drawing; the wording is `faraday-strings`'.

use faraday_kernel::View;
use faraday_organisms::content::Block;
use faraday_organisms::{ButtonModel, Offered, Shown, Style};
use faraday_present::offer;
use faraday_strings::Strings;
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
        Refused::Changed => s.vault_save_changed,
        Refused::Kind
        | Refused::NoRecord
        | Refused::LoadsWithWallet
        | Refused::NotLoadable
        | Refused::Holds
        | Refused::TrimRefused => "",
    }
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
    let typing = crate::loading::may_load(view) || !form.holds_secrets();
    for (i, f) in form.fields.iter().enumerate() {
        let focused = typing && form.focus == i;
        let label = Shown::plain(label(s, form.kind, f.number));
        let offered = if typing {
            gate(state, view, Press::FormFocus(i))
        } else {
            Offered::No
        };
        // One route for every field; Tab and Shift-Tab are the form's own walk through them.
        let keys =
            faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::FormKey)
                .tab(true);
        blocks.push(Block::Field(match &f.slot {
            Slot::Plain(t) => faraday_present::text_field_model(
                &t.read(0),
                Some(label),
                focused,
                offered,
                move |p| Press::FormName(i, p),
                keys,
            ),
            // A secret field, its caret and its dots are the part's, built by `present`.
            Slot::Secret(p) => faraday_present::pass_field_model(
                p.read(Form::WHICH, typing, view),
                label,
                focused,
                offered,
                keys,
            ),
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
