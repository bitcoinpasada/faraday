//! A key file on Make a new vault (`docs/VAULT.md` §3.2, `main`'s `vault/create_key.rs`): under
//! the passphrases, **Add a key file**, which opens a dialog with the warning and two ways to have
//! one, make one or choose a file of Files that is not a vault. Once one is chosen its name stands
//! there, the name a made one will get, with **Remove key file**. Nothing is drawn or read before
//! Create vault. Cancel, Escape, Back and a press beside the dialog close it, changing nothing.

use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, RowModel, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::{FlowPress, offer};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::form::{CreateForm, KeyChoice, KeySheet};
use crate::steps::P;
use crate::{CreatePress, Msg, NewVault, Press, State, VaultList};

/// **Add a key file**'s dialog over Make a new vault.
pub const KEY_SHEET: Anchor = Anchor {
    scope: "vaults.CreateKeyFile",
    n: 4,
};

/// Where the dialog's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "vaults.CreateKeyFile",
    n: 5,
};

/// What stands for the key file chosen: the file's name, or the name Create gives the one it
/// makes, the vault's own stem with `.keyx` (`main`'s `chip`). `None` with no key file.
fn chosen(form: &CreateForm, view: &View<'_>, s: &Strings) -> Option<Text> {
    match &form.key {
        KeyChoice::None => None,
        KeyChoice::Make => {
            let name = crate::name::key_file_name(form.name_text(), view);
            let stem = name.strip_suffix(".keyx").unwrap_or(&name);
            Some(Text::fill(s.vault_keyx_made_at_create, &[stem]))
        }
        KeyChoice::File(_, name) => Some(name.clone()),
    }
}

impl NewVault {
    /// The key file's place under the passphrases: **Add a key file**, or the one chosen and
    /// **Remove key file**.
    pub(crate) fn key_slot<'s>(
        &self,
        form: &CreateForm,
        view: &View<'s>,
        s: &'static Strings,
    ) -> Vec<Block<'s, P>> {
        let button = |label: &'static str, press: CreatePress| {
            Block::Buttons(vec![ButtonModel::new(
                Shown::plain(label),
                Style::Text,
                self.offer(view, press),
            )])
        };
        match chosen(form, view, s) {
            None => vec![button(s.vault_add_key_file, CreatePress::KeyAsk)],
            Some(name) => vec![
                Block::Heading(Shown::made(name)),
                button(s.vault_remove_key_file, CreatePress::KeyNone),
            ],
        }
    }
}

/// **Add a key file**'s dialog while it is up, with its anchor.
pub fn sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<(Anchor, DialogModel<'s, Press>)> {
    let up = state.inner().create.key_sheet?;
    state.inner().create.form.as_ref()?;
    let s = show.strings();
    let gate = |press: CreatePress| {
        let press = Press::Flow(FlowPress::Own(press));
        offer::<Press, VaultList>(state, &Msg::from(press.clone()), press, view)
    };
    let row =
        |label: Shown<'s>, press: CreatePress| RowModel::pick(label, Shown::plain(""), gate(press));
    let body = match up {
        KeySheet::Ways => vec![
            Block::Headline(Shown::plain(s.vault_add_key_file)),
            Block::Heading(Shown::plain(s.vault_key_file_warning)),
            Block::Rows(vec![
                row(Shown::plain(s.vault_make_key_file), CreatePress::KeyMake),
                row(Shown::plain(s.vault_choose_a_file), CreatePress::KeyChoose),
            ]),
        ],
        KeySheet::Pick => vec![
            Block::Headline(Shown::plain(s.vault_choose_a_file)),
            Block::Rows(
                view.session
                    .inbox()
                    .iter()
                    .filter(|f| f.kind != faraday_kernel::session::FileKind::Vault)
                    .map(|f| {
                        row(
                            Shown::made(f.name.clone()),
                            CreatePress::KeyFile(f.id, f.name.clone()),
                        )
                    })
                    .collect(),
            ),
        ],
    };
    let cancel = Press::Flow(FlowPress::Own(CreatePress::KeyCancel));
    let foot = vec![ButtonModel::new(
        Shown::plain(s.vault_cancel),
        Style::Tonal,
        gate(CreatePress::KeyCancel),
    )];
    Some((
        KEY_SHEET,
        DialogModel {
            sheet: SheetModel {
                head: None,
                body: Content(body),
                foot: ButtonsModel::row(foot),
                beside: Some(cancel.clone()),
                close: faraday_organisms::Close::Press(cancel),
                scroll: SCROLL,
            },
            want: 0.0,
        },
    ))
}
