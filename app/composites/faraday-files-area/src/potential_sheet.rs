//! The sheet that makes a wallet of a seed or an account key found in Files (`main`'s
//! `potential_sheet`): what the seed is from, its passphrase typed twice or none, the key it
//! makes, and the wallet here it opens or else the kind of single-key wallet; an account key's
//! kind, chosen where its path does not say it.

use faraday_kernel::View;
use faraday_organisms::content::Block;
use faraday_organisms::sheet::DialogModel;
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, KeyFn, PassModel, Shown, Style, Typing,
};
use faraday_pass_field::{Refused, Which};
use faraday_strings::EN;
use faraday_text::Text;

use crate::potential::{Kind, Of, Potential, Problem, Takes};
use crate::potential_words as words;
use crate::present::gate;
use crate::sheets::{button, dialog};
use crate::{FilesPress, Press, State};

/// One of the two fields, focused only once one was pressed.
fn field<'s>(p: &'s Potential, which: Which, view: &View<'s>) -> Block<'s, Press> {
    let mut model: PassModel<'s, Press> = faraday_present::pass_model_keyed(
        p.pass.read(which, true, view),
        |x| Press::Files(FilesPress::Pass(x)),
        KeyFn::new(Typing::Private, |t| Press::Files(FilesPress::PassKey(t))),
    );
    model.focused &= p.typing;
    Block::Pass(model)
}

/// Why nothing is made, under what it is about.
fn lost<'s>(text: Shown<'s>) -> Block<'s, Press> {
    let size = CautionSize::Body;
    Block::Lost(CautionModel { text, size })
}

/// The four kinds, the one chosen marked.
fn kinds<'s>(state: &State, view: &View<'_>, p: &Potential) -> Block<'s, Press> {
    Block::Buttons(
        Kind::ALL
            .into_iter()
            .map(|kind| {
                let label = Shown::plain(words::kind_name(kind));
                let offered = gate(state, view, FilesPress::Kind(kind));
                ButtonModel::new(label, Style::Outlined, offered).chosen(p.kind == kind)
            })
            .collect(),
    )
}

/// The sheet, while it is up.
pub(crate) fn sheet<'s>(
    state: &'s State,
    p: &'s Potential,
    view: &View<'s>,
) -> DialogModel<'s, Press> {
    let mut blocks = Vec::new();
    let mut foot = vec![button(
        state,
        view,
        EN.potential_cancel,
        Style::Text,
        FilesPress::Close,
    )];
    let matched = p.matched(view);
    match &p.of {
        Of::Seed { fingerprint, alone } => {
            let name = words::fingerprint(*fingerprint);
            blocks.push(Block::Headline(Shown::made(Text::fill(
                EN.potential_a_wallet,
                &[name.as_str()],
            ))));
            let inbox = view.session.inbox().iter();
            let names: Vec<&str> = inbox
                .filter(|f| p.files.contains(&f.id))
                .map(|f| f.name.as_str())
                .collect();
            blocks.push(Block::Heading(Shown::made(Text::fill(
                EN.potential_sources,
                &[&names.join(" · ")],
            ))));
            if let Some(takes) = p.takes {
                blocks.push(Block::Heading(Shown::plain(match takes {
                    Takes::Bip39 => EN.potential_bip_39_passphrase,
                    Takes::Slip39 => EN.potential_slip_39_passphrase,
                })));
                blocks.push(field(p, Which::First, view));
                blocks.push(Block::Heading(Shown::plain(EN.vault_passphrase_again)));
                blocks.push(field(p, Which::Again, view));
                if p.pass.differs_now() {
                    blocks.push(lost(Shown::plain(EN.pass_pair_differ)));
                }
            }
            if let Some(with) = p.with {
                blocks.push(Block::Fact {
                    label: Shown::plain(EN.potential_fingerprint),
                    value: Shown::made(words::fingerprint(with)),
                    mono: true,
                });
            }
            match &matched {
                Some(wallet) => blocks.push(Block::Heading(Shown::made(Text::fill(
                    EN.potential_key_of_wallet,
                    &[wallet.as_str()],
                )))),
                None => {
                    if *alone {
                        foot.push(button(
                            state,
                            view,
                            EN.inbox_actions_load,
                            Style::Outlined,
                            FilesPress::LoadAlone,
                        ));
                    }
                    blocks.push(Block::Heading(Shown::plain(EN.potential_single_key)));
                    blocks.push(kinds(state, view, p));
                }
            }
        }
        Of::Account {
            fingerprint,
            key,
            fixed,
        } => {
            let name = words::fingerprint(*fingerprint);
            blocks.push(Block::Headline(Shown::made(Text::fill(
                EN.potential_a_watch_only_wallet,
                &[name.as_str()],
            ))));
            blocks.push(Block::Heading(Shown::made(key.clone())));
            if *fixed {
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    EN.potential_as_its_path,
                    &[words::kind_name(p.kind)],
                ))));
            } else {
                blocks.push(kinds(state, view, p));
            }
        }
    }
    match &p.problem {
        Some(Problem::Said(why)) => blocks.push(lost(Shown::made(why.clone()))),
        Some(Problem::Typing(why)) => blocks.push(lost(Shown::plain(match why {
            Refused::Ascii => EN.passphrase_ascii_only,
            Refused::TooLong => EN.passphrase_too_long,
            // The sheet ends as a stick comes in, so no key is refused for one.
            Refused::Stick => EN.vault_pass_stick_in,
        }))),
        None => {}
    }
    let label = match matched {
        Some(wallet) => Shown::made(Text::fill(EN.potential_load, &[wallet.as_str()])),
        None => Shown::plain(EN.potential_make_wallet),
    };
    let offered = gate(state, view, FilesPress::Make);
    foot.push(ButtonModel::new(label, Style::Filled, offered));
    dialog(blocks, foot)
}
