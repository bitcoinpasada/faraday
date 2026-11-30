use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, RowModel, Shown, Style};
use faraday_pass_field::Which;
use faraday_port::values::Medium;
use faraday_present::{Present, offer, pass_model};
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
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: gate(state, view, press),
        chosen: false,
        icon: None,
    }
}

impl Present for VaultUnlock {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut blocks = Vec::new();
        let Some(pick) = state.picked() else {
            blocks.push(Block::Heading(Shown::plain(s.vault_no_locked_vault)));
            blocks.push(Block::Buttons(vec![button(
                state,
                view,
                s.vault_back,
                Style::Text,
                Press::Back,
            )]));
            return Model(Content(blocks));
        };
        blocks.push(Block::Heading(Shown::plain(s.vault_unlock)));
        blocks.push(Block::Heading(Shown::made(pick.name.clone())));
        // A vault just made says why its passphrase is asked again.
        if pick.made && !state.busy() {
            blocks.push(Block::Heading(Shown::plain(s.vault_type_the_passphrase)));
        }
        let typing = crate::state::may_load(view) && !state.busy();
        blocks.push(Block::Pass(pass_model(
            state.pass.read(Which::First, typing, view.mode.practice),
            Press::Pass,
        )));
        // The files a key file can be chosen from: those that are not vaults, one chosen.
        let chosen = state.key_file.as_ref().map(|k| k.file);
        let rows: Vec<RowModel<'_, Press>> = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind != FileKind::Vault)
            .map(|f| RowModel {
                headline: Shown::made(f.name.clone()),
                supporting: Shown::plain(""),
                trailing: None,
                offered: gate(state, view, Press::KeyPick(f.id, f.name.clone())),
                chosen: chosen == Some(f.id),
                whole: false,
                chevron: false,
            })
            .collect();
        if !rows.is_empty() {
            blocks.push(Block::Heading(Shown::plain(s.vault_choose_key_file)));
            blocks.push(Block::Rows(rows));
        }
        if let Some(p) = &state.problem {
            let noun = match view.facts.medium {
                Medium::SdCard => s.medium_card_or_stick_inline,
                Medium::Stick | Medium::Desktop => s.medium_stick_inline,
            };
            let line: Text = problem_line(p, noun, s);
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(line),
                size: CautionSize::Body,
            }));
        }
        if state.busy() {
            blocks.push(Block::Heading(Shown::plain(s.working_vault_open)));
        } else {
            blocks.push(Block::Buttons(vec![
                button(state, view, s.vault_unlock, Style::Filled, Press::Unlock),
                button(state, view, s.vault_back, Style::Text, Press::Back),
            ]));
        }
        Model(Content(blocks))
    }
}
