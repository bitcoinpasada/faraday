//! The sheets of this feature over the vault's page: the Load sheet an unlock offers, and the
//! sheet of seeds kept with no passphrase (F62). `main`'s `load_screen.rs`.

use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Offered, RowModel, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::{offer, pass_model_keyed};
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
/// The sheet of vaults an item can be copied or moved to, and the dialog that confirms it.
pub const COPY_SHEET: Anchor = Anchor {
    scope: "vault-contents.CopyTo",
    n: 5,
};
/// The dialog that asks before a second share of a set is saved.
pub const SAVE_ALSO_SHEET: Anchor = Anchor {
    scope: "vault-contents.SaveAlso",
    n: 6,
};
/// Save to a stick's popup.
pub const SAVE_SHEET: Anchor = Anchor {
    scope: "vault-contents.SaveToStick",
    n: 7,
};
/// The hold that saves a key's words or SeedQR without encryption.
pub const SAVE_HOLD: Anchor = Anchor {
    scope: "vault-contents.SaveHold",
    n: 8,
};
/// The open vault's ⋮ menu, its Key file dialog and the list a key file is chosen from.
pub const KEY_SHEET: Anchor = Anchor {
    scope: "vault-contents.KeyFile",
    n: 9,
};
/// The hold that saves a made key file without encryption.
pub const KEY_HOLD: Anchor = Anchor {
    scope: "vault-contents.KeyHold",
    n: 10,
};
/// Change passphrase's and Memory's dialogs.
pub const REKEY_SHEET: Anchor = Anchor {
    scope: "vault-contents.Rekey",
    n: 11,
};
/// The sheet that asks what a seed's record keeps before it is saved.
pub const KEEP_SHEET: Anchor = Anchor {
    scope: "vault-contents.Keep",
    n: 12,
};
/// Where the sheets' scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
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
    if state.rekey.up.is_some() {
        return Some((REKEY_SHEET, rekey_sheet(state, view, s)));
    }
    if state.stick.save.is_some() {
        return Some((SAVE_SHEET, save_sheet(state, view, s)));
    }
    if state.key.more.is_some() {
        return Some((KEY_SHEET, key_sheet(state, view, s)));
    }
    if state.copy.hold.is_some() {
        return Some((SAVE_ALSO_SHEET, save_also(state, view, s)));
    }
    if state.saving.ask.is_some() {
        return Some((KEEP_SHEET, keep_sheet(state, view, s)));
    }
    if state.copy.sheet.is_some() {
        return Some((COPY_SHEET, copy_sheet(state, view, s)));
    }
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
        return dialog(Vec::new(), Vec::new(), Press::TrimCancel, false);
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
    dialog(body, foot, Press::TrimCancel, true)
}

/// The dialog that asks before a second share of a set is saved: it names the vault.
fn save_also<'s>(state: &'s State, view: &View<'s>, s: &'static Strings) -> DialogModel<'s, Press> {
    let Some(h) = state.copy.hold.as_ref() else {
        return dialog(Vec::new(), Vec::new(), Press::SaveAlsoCancel, false);
    };
    let body = vec![
        Block::Headline(Shown::plain(s.vault_save_also_head)),
        Block::Heading(Shown::made(Text::fill(s.vault_holds_share, &[&h.name]))),
    ];
    let foot = vec![
        button(
            state,
            view,
            s.vault_save_also_cancel,
            Style::Tonal,
            Press::SaveAlsoCancel,
            true,
        ),
        button(
            state,
            view,
            s.vault_save_also_continue,
            Style::Filled,
            Press::SaveAlsoContinue,
            true,
        ),
    ];
    dialog(body, foot, Press::SaveAlsoCancel, true)
}

/// What a seed's record can leave out, each ticked while it is kept.
fn keep_rows<'s>(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
    keeps: &[(u8, bool)],
    press: fn(usize) -> Press,
) -> Block<'s, Press> {
    let rows = keeps
        .iter()
        .enumerate()
        .map(|(k, &(number, kept))| {
            row(
                Shown::plain(if number == faraday_vault::records::field::KEY_CODEX32 {
                    s.vault_copy_keep_codex32
                } else {
                    s.vault_copy_keep_child
                }),
                Text::new(),
                None,
                gate(state, view, press(k)),
                kept,
            )
        })
        .collect();
    Block::Rows(rows)
}

/// The sheet a seed with a codex32 set or a BIP-85 origin is asked at before it is saved: the vault
/// it goes into and what the record keeps (`main`'s `draw_keep`).
fn keep_sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
) -> DialogModel<'s, Press> {
    let Some(a) = state.saving.ask.as_ref() else {
        return dialog(Vec::new(), Vec::new(), Press::KeepCancel, false);
    };
    let name = crate::present::vault_name(state, view, a.save.vault);
    let body = vec![
        Block::Headline(Shown::made(Text::fill(s.secret_out_save_into, &[&name]))),
        keep_rows(state, view, s, &a.keeps, Press::KeepTick),
    ];
    let foot = vec![
        button(
            state,
            view,
            s.vault_copy_cancel,
            Style::Tonal,
            Press::KeepCancel,
            true,
        ),
        button(
            state,
            view,
            s.vault_save,
            Style::Filled,
            Press::KeepSave,
            true,
        ),
    ];
    dialog(body, foot, Press::KeepCancel, true)
}

/// The sheet of vaults the item can go to, each with why it cannot where it cannot, the seed's keep
/// choices above them; or, with a row pressed that needs it, the dialog that asks first.
fn copy_sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
) -> DialogModel<'s, Press> {
    let Some(c) = state.copy.sheet.as_ref() else {
        return dialog(Vec::new(), Vec::new(), Press::CopyCancel, false);
    };
    if let Some(name) = c.asked() {
        return copy_ask(state, view, s, c, name);
    }
    let mut body = vec![Block::Headline(Shown::plain(if c.mv {
        s.vault_move_title
    } else {
        s.vault_copy_title
    }))];
    if !c.keeps.is_empty() {
        body.push(keep_rows(state, view, s, &c.keeps, Press::CopyKeep));
    }
    let rows = c
        .rows
        .iter()
        .enumerate()
        .map(|(n, r)| {
            let name = match r.to {
                crate::copy::Dest::Open(_) => r.name.clone(),
                crate::copy::Dest::Locked(_) => Text::fill(s.vaults_unlock, &[&r.name]),
                crate::copy::Dest::New => Text::of(s.vault_copy_new),
            };
            let why = r
                .why
                .as_ref()
                .map(|w| w.words(s, &r.name))
                .unwrap_or_default();
            row(
                Shown::made(name),
                why,
                None,
                if r.why.is_none() {
                    gate(state, view, Press::CopyPick(n))
                } else {
                    Offered::No
                },
                false,
            )
        })
        .collect();
    body.push(Block::Rows(rows));
    let foot = vec![button(
        state,
        view,
        s.vault_copy_cancel,
        Style::Tonal,
        Press::CopyCancel,
        true,
    )];
    dialog(body, foot, Press::CopyCancel, true)
}

/// The dialog a move always puts up, and a copy that leaves data behind.
fn copy_ask<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    c: &crate::copy::CopyTo,
    name: &Text,
) -> DialogModel<'s, Press> {
    let name = if name.is_empty() {
        Text::of(s.vault_copy_new)
    } else {
        name.clone()
    };
    let line = if c.mv {
        let mut line = Text::fill(s.vault_move_line, &[&name, &c.from_name, &c.from_name]);
        for &(number, _) in c.keeps.iter().filter(|k| !k.1) {
            let said = if number == faraday_vault::records::field::KEY_CODEX32 {
                s.vault_move_no_codex32
            } else {
                s.vault_move_no_child
            };
            line = Text::formatted(format_args!(
                "{} {}",
                line.as_str(),
                Text::fill(said, &[&c.from_name]).as_str()
            ));
        }
        if c.unread {
            line = Text::formatted(format_args!(
                "{} {}",
                line.as_str(),
                Text::fill(s.vault_move_unread, &[&c.from_name]).as_str()
            ));
        }
        line
    } else {
        Text::fill(s.vault_copy_unread, &[&c.from_name])
    };
    let body = vec![
        Block::Headline(Shown::plain(if c.mv {
            s.vault_move_head
        } else {
            s.vault_copy_unread_head
        })),
        Block::Heading(Shown::made(line)),
    ];
    let foot = vec![
        button(
            state,
            view,
            s.vault_copy_cancel,
            Style::Tonal,
            Press::CopyCancel,
            true,
        ),
        button(
            state,
            view,
            if c.mv {
                s.vault_move_go
            } else {
                s.vault_copy_go
            },
            Style::Filled,
            Press::CopyGo,
            true,
        ),
    ];
    dialog(body, foot, Press::CopyCancel, true)
}

/// A dialog of the item's: `close` is its way out, which Back and Escape press (04 §12.6.5,
/// V29), and a press beside it too where `beside`.
fn dialog<'s>(
    body: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
    close: Press,
    beside: bool,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(foot),
            beside: beside.then(|| close.clone()),
            close: faraday_organisms::Close::Press(close),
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
        return dialog(Vec::new(), Vec::new(), Press::LoadNotNow, false);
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
    dialog(body, foot, Press::LoadNotNow, true)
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
        return dialog(Vec::new(), Vec::new(), Press::PassCancel, false);
    };
    let mut body = vec![Block::Headline(Shown::plain(s.pass_seeds_title))];
    if let (Some(prompt), Some(k)) = (state.loads.prompt.as_ref(), p.picked) {
        if let Some(seed) = p.seeds.get(k) {
            body.push(Block::Heading(Shown::made(seed.line.clone())));
        }
        body.push(Block::Heading(Shown::plain(s.pass_seeds_passphrase)));
        body.push(Block::Pass(pass_model_keyed(
            prompt
                .pass
                .read(faraday_pass_field::Which::First, true, view),
            Press::Pass,
            faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::PassKey),
        )));
        let back = if p.seeds.len() > 1 {
            (s.pass_seeds_other_seed, Press::PassOther)
        } else {
            (s.pass_seeds_cancel, Press::PassCancel)
        };
        let foot = vec![
            button(state, view, back.0, Style::Tonal, back.1, true),
            button(
                state,
                view,
                s.pass_seeds_load,
                Style::Filled,
                Press::PassLoad,
                !prompt.pass.is_empty(),
            ),
        ];
        return dialog(body, foot, Press::PassCancel, false);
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
    dialog(body, foot, Press::PassCancel, true)
}

/// What a line of Save to a stick's popup is called.
fn save_label(what: crate::stick::What, s: &'static Strings) -> Text {
    use crate::stick::What;
    match what {
        What::Words => Text::of(s.board_words),
        What::SeedQr => Text::of(s.board_seedqr),
        What::Descriptor => Text::of(s.vault_descriptor),
        What::Core => Text::fill(s.board_software_file, &[s.app_bitcoin_core]),
        What::Bsms => Text::fill(s.board_software_file, &[s.app_nunchuk]),
    }
}

/// Save to a stick (`stick_save_sheet`): for a key, the line that says what the stick gives
/// whoever finds it, first; then each form with its files' names, ticked or not; Save and Cancel.
/// With a secret ticked, Save asks the hold that saves without encryption first (F129).
fn save_sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
) -> DialogModel<'s, Press> {
    let Some(save) = state.stick.save.as_ref() else {
        return dialog(Vec::new(), Vec::new(), Press::SaveCancel, false);
    };
    if save.asking {
        let names = Text::joined(&save.secret_names(), ", ");
        let body = faraday_present::plain_hold(
            s,
            view.facts.medium,
            &names,
            SAVE_HOLD,
            gate(state, view, Press::SaveHold),
        );
        let foot = vec![button(
            state,
            view,
            s.vault_cancel,
            Style::Tonal,
            Press::SaveCancel,
            true,
        )];
        return dialog(body, foot, Press::SaveCancel, true);
    }
    let mut body = vec![Block::Headline(Shown::plain(s.vault_save_to_a_stick))];
    if save.seed {
        body.push(Block::Heading(Shown::plain(s.vault_anyone_who_finds)));
    }
    let rows = save
        .lines
        .iter()
        .enumerate()
        .map(|(k, l)| {
            row(
                Shown::made(save_label(l.what, s)),
                Text::joined(&l.names, ", "),
                None,
                gate(state, view, Press::SaveTick(k)),
                l.ticked,
            )
        })
        .collect();
    body.push(Block::Rows(rows));
    let foot = vec![
        button(
            state,
            view,
            s.vault_cancel,
            Style::Tonal,
            Press::SaveCancel,
            true,
        ),
        button(
            state,
            view,
            s.vault_save,
            Style::Filled,
            Press::SaveGo,
            save.any_ticked(),
        ),
    ];
    dialog(body, foot, Press::SaveCancel, true)
}

/// The open vault's ⋮ (`more::menu_sheet`, `more::dialog`): the menu's one line, **Key file**;
/// then what the next seal writes, the warning, the three ways to change it and **Cancel**; or
/// the list of the files of Files a key file can be chosen from.
fn key_sheet<'s>(state: &'s State, view: &View<'s>, s: &'static Strings) -> DialogModel<'s, Press> {
    use crate::key_file::More;
    let Some(more) = state.key.more else {
        return dialog(Vec::new(), Vec::new(), Press::KeyCancel, false);
    };
    let cancel = || {
        button(
            state,
            view,
            s.vault_cancel,
            Style::Tonal,
            Press::KeyCancel,
            true,
        )
    };
    let plain_row = |label: &'static str, press: Press| {
        row(
            Shown::plain(label),
            Text::new(),
            None,
            gate(state, view, press),
            false,
        )
    };
    match more {
        More::Menu => {
            let name = state
                .current()
                .map(|id| crate::present::vault_name(state, view, id))
                .unwrap_or_default();
            let body = vec![
                Block::Headline(Shown::made(name)),
                Block::Rows(vec![plain_row(s.vault_key_file, Press::KeyAsk)]),
            ];
            dialog(body, vec![cancel()], Press::KeyCancel, true)
        }
        More::Key => {
            let has = state
                .current()
                .is_some_and(|id| view.vaults.open().needs(id) == Some(true));
            let next = Text::fill(
                s.vault_next_seal_key_file,
                &[if has {
                    s.vault_next_seal_a_key_file
                } else {
                    s.vault_next_seal_none
                }],
            );
            let mut rows = vec![
                plain_row(s.vault_make_key_file, Press::KeyMake),
                plain_row(s.vault_choose_a_file, Press::KeyChoose),
            ];
            if has {
                rows.push(plain_row(s.vault_remove_key_file, Press::KeyRemove));
            }
            let body = vec![
                Block::Headline(Shown::plain(s.vault_key_file)),
                Block::Heading(Shown::made(next)),
                Block::Heading(Shown::plain(s.vault_key_file_warning)),
                Block::Rows(rows),
            ];
            dialog(body, vec![cancel()], Press::KeyCancel, true)
        }
        More::Hold => {
            let names = state
                .current()
                .and_then(|id| crate::key_file::keyx_name(state, view, id))
                .unwrap_or_default();
            let body = faraday_present::plain_hold(
                s,
                view.facts.medium,
                &names,
                KEY_HOLD,
                gate(state, view, Press::KeyHold),
            );
            dialog(body, vec![cancel()], Press::KeyCancel, true)
        }
        More::Pick => {
            let rows: Vec<RowModel<'s, Press>> = view
                .session
                .inbox()
                .iter()
                .filter(|f| f.kind != faraday_kernel::session::FileKind::Vault)
                .map(|f| {
                    row(
                        Shown::made(f.name.clone()),
                        Text::new(),
                        None,
                        gate(state, view, Press::KeyPick(f.id, f.name.clone())),
                        false,
                    )
                })
                .collect();
            let body = vec![
                Block::Headline(Shown::plain(s.vault_choose_a_file)),
                Block::Rows(rows),
            ];
            dialog(body, vec![cancel()], Press::KeyCancel, true)
        }
    }
}

/// Change passphrase (the new passphrase and the same again, Save and Cancel) or Memory (the
/// file's five steps, the next seal's marked, the machines they are weighed for, the weakest one's
/// limit, and Cancel) (`main`'s `rekey_screen.rs`).
fn rekey_sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
) -> DialogModel<'s, Press> {
    use crate::rekey::{Dialog, Rekeyed};
    use faraday_organisms::{CautionModel, CautionSize};
    use faraday_pass_field::Which;
    let cancel = button(
        state,
        view,
        s.vault_cancel,
        Style::Tonal,
        Press::RekeyCancel,
        true,
    );
    let caution = |text: Shown<'s>| {
        Block::Caution(CautionModel {
            text,
            size: CautionSize::Body,
        })
    };
    let Some(crate::rekey::Up {
        vault: id,
        dialog: up,
    }) = state.rekey.up.as_ref()
    else {
        return dialog(Vec::new(), Vec::new(), Press::RekeyCancel, false);
    };
    match up {
        Dialog::Pass(pass) => {
            let mut body = vec![Block::Headline(Shown::plain(s.vault_change_passphrase))];
            for (which, label) in [
                (Which::First, s.vault_new_passphrase),
                (Which::Again, s.vault_passphrase_again),
            ] {
                body.push(Block::Heading(Shown::plain(label)));
                body.push(Block::Pass(pass_model_keyed(
                    pass.read(which, true, view),
                    Press::RekeyPass,
                    faraday_organisms::KeyFn::new(
                        faraday_organisms::Typing::Private,
                        Press::RekeyKey,
                    ),
                )));
            }
            if pass.differs_now() {
                body.push(caution(Shown::plain(s.pass_pair_differ)));
            }
            let save = button(
                state,
                view,
                s.vault_save,
                Style::Filled,
                Press::RekeySave,
                true,
            );
            dialog(body, vec![cancel, save], Press::RekeyCancel, true)
        }
        Dialog::Memory(w) => {
            use faraday_present::vault_machines::{here_limit, name_of, rows, weakest_of};
            let store = view.vaults.open();
            let next = store.next_cost(*id);
            let len = store.facts(*id).map_or_else(
                || faraday_vault::file::file_len(faraday_vault::file::STEP),
                |f| f.len,
            );
            // The same limit Make a new vault states: the weakest machine ticked's.
            let here = here_limit(w.free, len);
            let (weakest, limit) = weakest_of(here, w.ticks);
            let weakest = name_of(weakest, false, s);
            let warning = faraday_organisms::Role::Warning.paint();
            let muted = faraday_organisms::Role::OnSurfaceVariant.paint();
            let mut steps = Vec::new();
            for (k, kib) in faraday_vault::file::STEPS_KIB.iter().copied().enumerate() {
                let on = next.is_some_and(|c| c.memory_kib == kib);
                let passes = next.map_or(faraday_vault::file::PASSES, |c| c.passes);
                let mib = kib / 1024;
                let bits = (f64::from(mib) * 1024.0 * f64::from(passes)).log2();
                let detail = Text::fill(
                    s.vault_passes_bits,
                    &[
                        &Text::num(u64::from(passes)),
                        &Text::formatted(format_args!("{bits:.1}")),
                    ],
                );
                // The next seal's, one that fits every machine ticked, or the machine it is too
                // large for: this computer where it could not unlock it, ticked or not.
                let (note, paint) = if on {
                    (Text::of(s.vault_next_seal), muted)
                } else if mib > here {
                    (
                        Text::fill(s.vault_too_large, &[&Text::of(s.vaults_this_computer_name)]),
                        warning,
                    )
                } else if mib <= limit {
                    (Text::of(s.vault_fits), muted)
                } else {
                    (Text::fill(s.vault_too_large, &[&weakest]), warning)
                };
                steps.push(
                    row(
                        Shown::made(faraday_present::mib(mib, s)),
                        detail,
                        None,
                        gate(state, view, Press::MemoryStep(k)),
                        on,
                    )
                    .trailing(Shown::made(note), paint),
                );
            }
            // Why a step was refused stands above the steps, where it is seen without a scroll.
            let mut body = vec![Block::Headline(Shown::plain(s.vault_memory))];
            if let Some(Rekeyed::Memory(why)) = state.rekey.said.as_ref() {
                let noun = faraday_kernel::medium::Words::of(s, view.facts.medium).noun();
                body.push(caution(Shown::made(faraday_present::unlock_why(
                    why, noun, s,
                ))));
            }
            body.push(Block::Rows(steps));
            // The machines the steps are weighed for, ticked here alone.
            body.push(Block::Rows(rows(w.free, here, w.ticks, s, &|k| {
                gate(
                    state,
                    view,
                    k.map_or(Press::MemoryHere, Press::MemoryMachine),
                )
            })));
            body.push(Block::Heading(Shown::made(Text::fill(
                s.vault_memory_limit,
                &[&weakest, &faraday_present::mib(limit, s)],
            ))));
            if let Some(c) = next.filter(|c| c.memory_kib / 1024 > limit) {
                body.push(caution(Shown::made(Text::fill(
                    s.vault_memory_mismatch,
                    &[
                        &Text::of(s.vault_memory),
                        &faraday_present::mib(c.memory_kib / 1024, s),
                        &weakest,
                        &faraday_present::mib(limit, s),
                    ],
                ))));
            }
            dialog(body, vec![cancel], Press::RekeyCancel, true)
        }
    }
}
