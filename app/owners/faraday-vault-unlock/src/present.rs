use faraday_kernel::medium::Words;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, RowModel, Shown, Style};
use faraday_pass_field::Which;
use faraday_present::{Present, offer, pass_model_keyed};
use faraday_text::Text;

use crate::words::problem_line;
use crate::{Model, Msg, Press, Refusal, State, VaultUnlock};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match *self {
            Refusal::Busy => Line::Filled(Text::of(show.strings().working_vault_open)),
        }
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, VaultUnlock>(state, &Msg::Press(press.clone()), press, view)
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel::new(Shown::plain(label), style, gate(state, view, press))
}

impl Present for VaultUnlock {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut blocks = Vec::new();
        let Some(pick) = state.picked() else {
            blocks.push(Block::Empty(EmptyModel {
                line: Shown::plain(s.vault_no_locked_vault),
                ways: Vec::new(),
            }));
            return Model(Content(blocks), None);
        };
        blocks.push(Block::Heading(Shown::plain(s.vault_unlock)));
        blocks.push(Block::Heading(Shown::made(pick.name.clone())));
        // A vault just made says why its passphrase is asked again.
        if pick.made && !state.busy() {
            blocks.push(Block::Heading(Shown::plain(s.vault_type_the_passphrase)));
        }
        let typing = crate::state::may_load(view) && !state.busy();
        blocks.push(Block::Pass(pass_model_keyed(
            state.pass.read(Which::First, typing, view),
            Press::Pass,
            faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::PassKey),
        )));
        let field = (
            state.pass.read(Which::First, typing, view),
            gate(state, view, Press::UseFaraday),
        );
        // The files a key file can be chosen from: those that are not vaults, one chosen.
        let chosen = state.key_file.as_ref().map(|k| k.file);
        let rows: Vec<RowModel<'_, Press>> = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind != FileKind::Vault)
            .map(|f| {
                RowModel::pick(
                    Shown::made(f.name.clone()),
                    Shown::plain(""),
                    gate(state, view, Press::KeyPick(f.id, f.name.clone())),
                )
                .chosen(chosen == Some(f.id))
            })
            .collect();
        blocks.push(Block::Heading(Shown::plain(s.vault_choose_key_file)));
        blocks.push(Block::List {
            rows,
            empty: EmptyModel {
                line: Shown::plain(s.vault_no_key_file_in_files),
                ways: Vec::new(),
            },
        });
        if let Some(p) = &state.problem {
            let noun = Words::of(s, view.facts.medium).noun();
            let line: Text = problem_line(p, noun, s);
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(line),
                size: CautionSize::Body,
            }));
        }
        if state.busy() {
            blocks.push(Block::Heading(Shown::plain(s.working_vault_open)));
        } else {
            let mut buttons = vec![button(
                state,
                view,
                s.vault_unlock,
                Style::Filled,
                Press::Unlock,
            )];
            // A flow waits for the vault: Cancel goes back to it, as the bar's way back does.
            if pick.waits {
                buttons.push(button(
                    state,
                    view,
                    s.vault_cancel,
                    Style::Tonal,
                    Press::Back,
                ));
            }
            blocks.push(Block::Buttons(buttons));
        }
        Model(Content(blocks), Some(field))
    }

    /// Practice's **Use faraday** while the passphrase field offers it (empty and untouched this
    /// visit, MODES §6.1): handed to the host strip, never drawn in the field. Unlock's own gate
    /// decides whether it is live, so it is drawn refused while an unlock is under way.
    fn aids<'s>(
        model: &Model<'s>,
        view: &View<'s>,
        show: &Show<'s>,
    ) -> faraday_present::aids::Aids<'s, Press> {
        let mut aids = faraday_present::aids::Aids::new(view);
        if let Some((field, offered)) = &model.1 {
            aids.pass_chip(field, offered.clone(), show);
        }
        aids
    }
}
