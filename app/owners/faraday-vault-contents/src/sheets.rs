//! The sheets of this feature over the vault's page: the Load sheet an unlock offers, and the
//! sheet of seeds kept with no passphrase (F62). `main`'s `load_screen.rs`.

use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Offered, RowModel, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::{offer, pass_model};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::load::LoadView;
use crate::{Msg, Press, State, VaultContents};

/// The Load sheet (06 §4.2).
pub const LOAD_SHEET: Anchor = Anchor {
    scope: "vault-contents.Load",
    n: 0,
};
/// The sheet of seeds kept with no passphrase.
pub const PASS_SHEET: Anchor = Anchor {
    scope: "vault-contents.PassSeeds",
    n: 1,
};
/// The dialog that asks before a seed's codex32 set or BIP-85 origin is taken off.
pub const TRIM_SHEET: Anchor = Anchor {
    scope: "vault-contents.Trim",
    n: 3,
};
/// The hold that deletes the record shown.
pub const DELETE_HOLD: Anchor = Anchor {
    scope: "vault-contents.DeleteHold",
    n: 4,
};
/// Where the sheets' scroll stands.
const SCROLL: Anchor = Anchor {
    scope: "vault-contents.SheetScroll",
    n: 2,
};

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, VaultContents>(state, &Msg::Press(press.clone()), press, view)
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
    enabled: bool,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: if enabled {
            gate(state, view, press)
        } else {
            Offered::No
        },
        chosen: false,
        icon: None,
    }
}

fn row<'s>(
    headline: Shown<'s>,
    supporting: Text,
    loaded: Option<&'static str>,
    offered: Offered<Press>,
    chosen: bool,
) -> RowModel<'s, Press> {
    // What the row says of the session, after what it says of itself.
    let supporting = match loaded {
        Some(l) if supporting.is_empty() => Text::of(l),
        Some(l) => Text::formatted(format_args!("{} \u{b7} {l}", supporting.as_str())),
        None => supporting,
    };
    RowModel {
        headline,
        supporting: Shown::made(supporting),
        trailing: None,
        offered,
        chosen,
        whole: false,
        chevron: false,
    }
}

/// The sheet on show, by its anchor, none when none is. The Load sheet is under the sheet of
/// seeds, which is opened from a wallet and is the only one up then.
pub fn sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<(Anchor, DialogModel<'s, Press>)> {
    let s = show.strings();
    if state.forms.trim.is_some() {
        return Some((TRIM_SHEET, trim_sheet(state, view, s)));
    }
    if state.loads.pass_seeds.is_some() {
        return Some((PASS_SHEET, pass_seeds(state, view, s)));
    }
    state
        .loads
        .sheet
        .as_ref()
        .map(|_| (LOAD_SHEET, load_sheet(state, view, s)))
}

/// The Trim dialog: what is removed, from which vault, and that copies sealed before still hold
/// it (`trim::draw`).
fn trim_sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
) -> DialogModel<'s, Press> {
    let Some(t) = state.forms.trim.as_ref() else {
        return dialog(Vec::new(), Vec::new(), None);
    };
    let name = crate::present::vault_name(state, view, t.vault);
    let (title, line) = if t.field == faraday_vault::records::field::KEY_CODEX32 {
        (s.vault_trim_codex32, s.vault_trim_codex32_line)
    } else {
        (s.vault_trim_child, s.vault_trim_child_line)
    };
    let body = vec![
        Block::Headline(Shown::plain(title)),
        Block::Heading(Shown::made(Text::fill(line, &[&name, &name]))),
    ];
    let foot = vec![
        button(
            state,
            view,
            s.vault_copy_cancel,
            Style::Tonal,
            Press::TrimCancel,
            true,
        ),
        button(
            state,
            view,
            s.vault_trim_go,
            Style::Filled,
            Press::TrimGo,
            true,
        ),
    ];
    dialog(body, foot, Some(Press::TrimCancel))
}

fn dialog<'s>(
    body: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
    beside: Option<Press>,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(foot),
            beside,
            scroll: SCROLL,
        },
        want: 0.0,
    }
}

fn load_sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
) -> DialogModel<'s, Press> {
    let Some(load) = state.loads.sheet.as_ref() else {
        return dialog(Vec::new(), Vec::new(), None);
    };
    let v: LoadView = load.view(view);
    let mut body = vec![
        Block::Headline(Shown::made(Text::fill(s.load_sheet_title, &[&load.name]))),
        Block::Heading(Shown::made(v.count(s))),
    ];
    let tick = |loaded: bool, done: bool, press: Press, ticked: bool| {
        let _ = loaded;
        (
            if done {
                Offered::No
            } else {
                gate(state, view, press)
            },
            ticked,
        )
    };
    for c in &v.cards {
        let mut line = c.shape.clone();
        if c.watch_only {
            line = Text::formatted(format_args!(
                "{} \u{b7} {}",
                line.as_str(),
                s.load_sheet_watch_only
            ));
        } else if let Some((k, n)) = c.elsewhere {
            let said = Text::fill(
                s.load_sheet_kept_elsewhere,
                &[&Text::num(k as u64), &Text::num(n as u64)],
            );
            line = Text::formatted(format_args!("{} \u{b7} {}", line.as_str(), said.as_str()));
        }
        let (offered, chosen) = tick(c.loaded, c.done, Press::LoadTick(c.record), c.ticked);
        let mut rows = vec![row(
            Shown::made(c.name.clone()),
            line,
            c.loaded.then_some(s.load_sheet_loaded),
            offered,
            chosen,
        )];
        for seed in &c.seeds {
            rows.extend(seed_rows(state, view, s, seed, false));
        }
        body.push(Block::Rows(rows));
    }
    if !v.keys.is_empty() {
        body.push(Block::Heading(Shown::plain(s.load_sheet_keys_card)));
        let mut rows = Vec::new();
        for seed in &v.keys {
            rows.extend(seed_rows(state, view, s, seed, true));
        }
        body.push(Block::Rows(rows));
    }
    if v.tickable() {
        body.push(Block::Buttons(vec![button(
            state,
            view,
            if v.any_ticked() {
                s.visit_unselect_all
            } else {
                s.visit_select_all
            },
            Style::Text,
            Press::LoadTickAll,
            true,
        )]));
    }
    let label = v.label(s);
    let foot = vec![
        button(
            state,
            view,
            s.load_sheet_not_now,
            Style::Tonal,
            Press::LoadNotNow,
            true,
        ),
        ButtonModel {
            label: Shown::made(label),
            style: Style::Filled,
            offered: if v.any_ticked() {
                gate(state, view, Press::LoadTicked)
            } else {
                Offered::No
            },
            chosen: false,
            icon: None,
        },
    ];
    dialog(body, foot, Some(Press::LoadNotNow))
}

/// A seed's row, and below it a row for each passphrase kept for it where several are, the one
/// that loads chosen. A seed on a wallet's card has no tick of its own: it loads with its card.
fn seed_rows<'s>(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
    seed: &crate::load::LoadSeed,
    own_tick: bool,
) -> Vec<RowModel<'s, Press>> {
    let offered = if own_tick && !seed.loaded {
        gate(state, view, Press::LoadTick(seed.record))
    } else {
        Offered::No
    };
    let mut rows = vec![row(
        Shown::made(seed.line.clone()),
        seed.also_line(s).unwrap_or_default(),
        seed.loaded.then_some(s.load_sheet_loaded),
        offered,
        own_tick && seed.ticked,
    )];
    if seed.passphrases.len() > 1 {
        for (n, text) in seed.passphrases.iter().enumerate() {
            rows.push(row(
                Shown::made(text.clone()),
                Text::new(),
                None,
                gate(state, view, Press::LoadPassphrase(seed.record, n)),
                n == seed.passphrase,
            ));
        }
    }
    rows
}

fn pass_seeds<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
) -> DialogModel<'s, Press> {
    let Some(p) = state.loads.pass_seeds.as_ref() else {
        return dialog(Vec::new(), Vec::new(), None);
    };
    let mut body = vec![Block::Headline(Shown::plain(s.pass_seeds_title))];
    if let (Some(prompt), Some(k)) = (state.loads.prompt.as_ref(), p.picked) {
        if let Some(seed) = p.seeds.get(k) {
            body.push(Block::Heading(Shown::made(seed.line.clone())));
        }
        body.push(Block::Heading(Shown::plain(s.pass_seeds_passphrase)));
        body.push(Block::Pass(pass_model(
            prompt.pass.read(
                faraday_pass_field::Which::First,
                crate::loading::takes_typing(view),
                view.mode.practice,
            ),
            Press::Pass,
        )));
        let foot = vec![
            button(
                state,
                view,
                s.pass_seeds_other_seed,
                Style::Tonal,
                Press::PassCancel,
                true,
            ),
            button(
                state,
                view,
                s.pass_seeds_load,
                Style::Filled,
                Press::PassLoad,
                !prompt.pass.is_empty(),
            ),
        ];
        return dialog(body, foot, None);
    }
    let rows = p
        .seeds
        .iter()
        .enumerate()
        .map(|(k, seed)| {
            row(
                Shown::made(seed.line.clone()),
                seed.vault_name.clone(),
                None,
                gate(state, view, Press::SeedPick(k)),
                false,
            )
        })
        .collect();
    body.push(Block::Rows(rows));
    let foot = vec![button(
        state,
        view,
        s.pass_seeds_cancel,
        Style::Tonal,
        Press::PassCancel,
        true,
    )];
    dialog(body, foot, Some(Press::PassCancel))
}
