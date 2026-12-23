//! The board as the board organism is given it: the drawn view and what the board holds, as a
//! model of the kit (`faraday-organisms` `board`). Reads and does not work anything out; each press
//! is the owner's: what it makes of a press of the board (`faraday_board::act`).

use faraday_board::menu::MenuRow;
use faraday_board::plans::read_only_buttons;
use faraday_board::view::{BoardView, CardView, ChipView, Entry, StickView, VaultView, ZoneView};
use faraday_board::{BoardPress, BoardState, Chip, Thing, Zone};
use faraday_organisms::board::{
    BoardModel, ButtonRow, ChipModel, ChipTone, Fact, FormModel, GroupModel, KeepsModel, Narrow,
    PlaceModel, SheetModel, SheetRow, SoftwareModel, StickModel, VaultModel, ZoneModel,
};
use faraday_organisms::{FieldEdit, FieldModel, Icon, KeyFn, Look, Offered, Shown};
use faraday_plan::{AloneKind, Found, Lost};
use faraday_port::event::Typed;
use faraday_strings::EN;
use faraday_text::Text;

/// What the board's presses are to the page that shows it.
pub struct Presses<A> {
    /// A press on the board.
    pub board: fn(BoardPress) -> A,
    /// **Add a passphrase**, where the page takes it.
    pub passphrase: Option<fn() -> A>,
}

/// Where the places' names can be typed: with a vault of the flow open (before the lock), and the
/// field of the one being typed, as its owner holds it.
pub struct Naming<'s, A> {
    /// A name is typed by a press on it.
    pub open: bool,
    /// The place being typed, with its field.
    pub field: Option<(usize, &'s faraday_text_field::State)>,
    /// The name of a place pressed.
    pub rename: fn(usize) -> A,
    /// A press in the field.
    pub at: fn(faraday_text_field::Press) -> A,
    /// A key typed in the field.
    pub key: fn(Typed) -> A,
}

/// The name's field: its text with the caret and the selection in it, as the part reads them.
fn name_field<'s, A: 'static>(
    f: &'s faraday_text_field::State,
    n: &Naming<'s, A>,
) -> FieldModel<'s, A> {
    let r = f.read(0);
    let e = r.edit();
    FieldModel {
        label: None,
        text: Shown::secret(r.text()),
        focused: true,
        error: None,
        offered: Offered::Yes((n.at)(faraday_text_field::Press::Field)),
        edit: Some(FieldEdit {
            first: 0,
            caret: e.caret,
            anchor: e.anchor,
        }),
        keys: KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
            n.key,
        ),
    }
}

/// Where a zone's label reads, if it has one of its own.
fn zone_label(z: Zone) -> Shown<'static> {
    match z {
        Zone::Paper(_) => Shown::plain(EN.board_paper),
        Zone::Scanned => Shown::plain(EN.board_scanned_zone),
        Zone::Files(..) | Zone::Empty(..) | Zone::SoftStick => {
            Shown::plain(EN.board_files_not_sealed)
        }
        Zone::Vault(..) | Zone::NewStick(_) | Zone::Card(_) | Zone::List => Shown::plain(""),
    }
}

/// The glyph before a thing's name: the fingerprint before a seed, the passphrase glyph before a
/// passphrase, the closed lock before a vault; the description and a share have none.
fn glyph(t: Thing) -> Option<Icon> {
    match t {
        Thing::Seed(_) => Some(Icon::Fingerprint),
        Thing::Pass(_) => Some(Icon::Passphrase),
        Thing::Vault(_) => Some(Icon::Lock),
        _ => None,
    }
}

fn chip<'s, A>(c: &'s ChipView, state: &BoardState, act: fn(BoardPress) -> A) -> ChipModel<'s, A> {
    let tone = if state.held == Some(c.chip) {
        ChipTone::Held
    } else if c.warn {
        ChipTone::Warn
    } else {
        ChipTone::Plain
    };
    let (off, forms) = match c.chip {
        Chip::Placed(z, t) => (
            c.off.then(|| act(BoardPress::Off(z, t))),
            c.forms
                .iter()
                .enumerate()
                .filter_map(|(k, (label, on))| {
                    u8::try_from(k).ok().map(|k| FormModel {
                        label: Shown::plain(label),
                        on: *on,
                        press: act(BoardPress::Form(z, t, k)),
                    })
                })
                .collect(),
        ),
        Chip::List(_) => (None, Vec::new()),
    };
    ChipModel {
        name: Shown::plain(&c.name),
        line: Shown::plain(if c.marks.is_empty() {
            &c.written
        } else {
            &c.marks
        }),
        tone,
        glyph: glyph(c.chip.thing()),
        locked: matches!(c.chip, Chip::Placed(Zone::Vault(..), _)),
        linked: c.link,
        vault: matches!(c.chip.thing(), Thing::Vault(_)),
        press: Some(act(BoardPress::Chip(c.chip))),
        off,
        menu: c.menu.then(|| act(BoardPress::Menu(c.chip))),
        forms,
        asks: None,
        keeps: None,
    }
}

fn entry<'s, A>(
    e: &'s Entry,
    v: &BoardView,
    state: &BoardState,
    act: fn(BoardPress) -> A,
) -> ChipModel<'s, A> {
    let vault = match e.chip.thing() {
        Thing::Vault(n) => Some(n),
        _ => None,
    };
    let tone = if state.held == Some(e.chip) {
        ChipTone::Held
    } else if e.dim || e.faint {
        ChipTone::Dim
    } else {
        ChipTone::Plain
    };
    ChipModel {
        name: Shown::plain(&e.name),
        line: Shown::plain(&e.count),
        tone,
        glyph: glyph(e.chip.thing()),
        locked: false,
        linked: false,
        vault: vault.is_some(),
        press: Some(act(BoardPress::Chip(e.chip))),
        off: vault.map(|n| act(BoardPress::RemoveVault(n))),
        menu: (e.menu && !e.dim).then(|| act(BoardPress::Menu(e.chip))),
        forms: Vec::new(),
        asks: vault.zip(e.holds.as_ref()).map(|(n, line)| {
            (
                Shown::plain(line),
                Shown::plain(EN.board_take_off),
                act(BoardPress::RemoveVaultSure(n)),
            )
        }),
        keeps: vault.and_then(|n| {
            let on = v.vault_keeps.iter().find(|(k, _)| *k == n)?.1;
            Some(KeepsModel {
                label: Shown::plain(EN.board_keeps_plan),
                on,
                press: act(BoardPress::VaultKeeps(n)),
            })
        }),
    }
}

/// Whether the chip held can be placed in zone `z`: the box is edged in the accent.
fn takes_held(z: Zone, v: &BoardView, state: &BoardState) -> bool {
    state
        .held
        .is_some_and(|c| faraday_board::takes(&v.shape, z, c.thing(), v.locked))
}

fn zone<'s, A>(
    z: &'s ZoneView,
    v: &BoardView,
    state: &BoardState,
    act: fn(BoardPress) -> A,
) -> ZoneModel<'s, A> {
    ZoneModel {
        label: zone_label(z.zone),
        chips: z.chips.iter().map(|c| chip(c, state, act)).collect(),
        drop: Some(act(BoardPress::Zone(z.zone))),
        takes: takes_held(z.zone, v, state),
    }
}

fn vault<'s, A>(
    v: &'s VaultView,
    view: &BoardView,
    state: &BoardState,
    act: fn(BoardPress) -> A,
) -> VaultModel<'s, A> {
    VaultModel {
        head: chip(&v.head, state, act),
        sealed: Shown::plain(&v.sealed),
        sealed_short: Shown::plain(&v.sealed_short),
        inside: zone(&v.inside, view, state, act),
    }
}

fn stick<'s, A>(
    s: &'s StickView,
    v: &BoardView,
    state: &BoardState,
    act: fn(BoardPress) -> A,
) -> StickModel<'s, A> {
    StickModel {
        label: Shown::plain(&s.label),
        remove: (v.custom && !(v.locked && !s.files.chips.is_empty())).then(|| act(s.remove)),
        vaults: s.vaults.iter().map(|x| vault(x, v, state, act)).collect(),
        files: zone(&s.files, v, state, act),
    }
}

fn place<'s, A: 'static>(
    c: &'s CardView,
    v: &BoardView,
    state: &BoardState,
    naming: Option<&Naming<'s, A>>,
    act: fn(BoardPress) -> A,
) -> PlaceModel<'s, A> {
    let asks = (state.removing_place == Some(c.p))
        .then_some(c.holds.as_ref())
        .flatten()
        .map(|line| {
            (
                Shown::plain(line),
                Shown::plain(EN.board_take_off),
                act(BoardPress::RemovePlaceSure(c.p)),
            )
        });
    PlaceModel {
        name: Shown::plain(&c.name),
        rename: naming
            .filter(|n| n.open && !v.locked && n.field.is_none_or(|(p, _)| p != c.p))
            .map(|n| (n.rename)(c.p)),
        field: naming.and_then(|n| {
            let (_, f) = n.field.filter(|(p, _)| *p == c.p)?;
            Some(name_field(f, n))
        }),
        remove: (v.custom && v.places.len() > 1 && (!v.locked || c.p + 1 == v.places.len()))
            .then(|| act(BoardPress::RemovePlace(c.p))),
        paper: zone(&c.paper, v, state, act),
        sticks: c.sticks.iter().map(|s| stick(s, v, state, act)).collect(),
        add_stick: v.custom.then(|| {
            (
                Shown::plain(EN.board_add_stick),
                act(BoardPress::Zone(Zone::NewStick(c.p))),
            )
        }),
        add_takes: takes_held(Zone::NewStick(c.p), v, state),
        facts: c
            .facts
            .iter()
            .map(|(t, k)| {
                let fact = match k {
                    AloneKind::CanSpend => Fact::Warns,
                    AloneKind::Nothing => Fact::Good,
                    AloneKind::Sealed | AloneKind::SeesBalance | AloneKind::NeedsVault => {
                        Fact::Neutral
                    }
                };
                (Shown::plain(t), fact)
            })
            .collect(),
        asks,
    }
}

/// The sheet the board has open, if one: a chip's menu, then the question after a drop, then the
/// one after partial descriptions.
fn sheet<'s, A>(state: &'s BoardState, act: fn(BoardPress) -> A) -> Option<SheetModel<'s, A>> {
    if let Some(m) = &state.menu {
        let rows = m
            .rows
            .iter()
            .filter_map(|r| match r {
                MenuRow::Head(t) => Some(SheetRow::Head(Shown::plain(t))),
                MenuRow::Item(t, p) => Some(SheetRow::Item(Shown::plain(t), act(*p))),
                MenuRow::Off(t, why) => Some(SheetRow::Off(Shown::plain(t), Shown::plain(why))),
                MenuRow::Divider => None,
            })
            .collect();
        return Some(SheetModel {
            title: Shown::plain(&m.title),
            line: Shown::plain(""),
            rows,
            buttons: vec![ButtonRow {
                label: Shown::plain(EN.board_menu_cancel),
                look: Look::Secondary,
                press: act(BoardPress::MenuClose),
            }],
            close: act(BoardPress::MenuClose),
        });
    }
    if let Some(s) = &state.sees {
        return Some(SheetModel {
            title: Shown::plain(&s.title),
            line: Shown::plain(&s.line),
            rows: Vec::new(),
            buttons: vec![
                ButtonRow {
                    label: Shown::plain(EN.board_keep_button),
                    look: Look::Secondary,
                    press: act(BoardPress::SeesKeep),
                },
                ButtonRow {
                    label: Shown::plain(EN.board_take_it_off),
                    look: Look::Tonal,
                    press: act(BoardPress::SeesUndo),
                },
            ],
            close: act(BoardPress::SeesKeep),
        });
    }
    if let Some((line, off)) = &state.partials {
        let mut buttons = vec![ButtonRow {
            label: Shown::plain(EN.board_keep_button),
            look: Look::Secondary,
            press: act(BoardPress::PartialsKeep),
        }];
        if *off {
            buttons.push(ButtonRow {
                label: Shown::plain(EN.board_take_it_off_every),
                look: Look::Tonal,
                press: act(BoardPress::PartialsWholeOff),
            });
        }
        return Some(SheetModel {
            title: Shown::plain(EN.board_partials_add),
            line: Shown::plain(line),
            rows: Vec::new(),
            buttons,
            close: act(BoardPress::PartialsKeep),
        });
    }
    None
}

fn group<'s, A>(
    head: Shown<'s>,
    entries: &'s [Entry],
    v: &BoardView,
    state: &BoardState,
    act: fn(BoardPress) -> A,
) -> GroupModel<'s, A> {
    GroupModel {
        head,
        chips: entries.iter().map(|e| entry(e, v, state, act)).collect(),
    }
}

/// The plan's three checks, each its label, its value and its tone: a place lost, a place found
/// that can spend, a place found that sees the balance. The board draws them under the plan and
/// the quick paper backup's end card as its strip.
#[must_use]
pub fn check_lines(c: &faraday_plan::Check) -> [(&'static str, &'static str, Fact); 3] {
    let [lost, spend, balance] = faraday_plan::CHECK_LINES;
    let lost_value = if c.single {
        (EN.plan_no_single_place, Fact::Neutral)
    } else {
        (
            c.lost.text(),
            match c.lost {
                Lost::Yes => Fact::Good,
                Lost::WithVault | Lost::No => Fact::Warns,
            },
        )
    };
    [
        (lost, lost_value.0, lost_value.1),
        (
            spend,
            c.spend.text(),
            match c.spend {
                Found::Yes => Fact::Warns,
                Found::OnlyWithVault => Fact::Neutral,
                Found::No => Fact::Good,
            },
        ),
        (balance, c.balance.text(), Fact::Neutral),
    ]
}

/// The plan's three checks as the board draws them, a line each.
fn checks(v: &BoardView) -> Vec<(Shown<'static>, Fact)> {
    check_lines(&v.check)
        .into_iter()
        .map(|(label, value, tone)| (Shown::made(Text::joined(&[label, value], ": ")), tone))
        .collect()
}

/// The board's model: the read-only board's buttons, or, once opened for changes, the places,
/// the software and the list of what can be placed.
pub fn model<'s, A: 'static>(
    v: &'s BoardView,
    state: &'s BoardState,
    naming: Option<&Naming<'s, A>>,
    presses: &Presses<A>,
) -> BoardModel<'s, A> {
    let act = presses.board;
    let mut buttons: Vec<ButtonRow<'s, A>> = Vec::new();
    if !v.custom {
        buttons.extend(read_only_buttons(v).into_iter().map(|b| ButtonRow {
            label: Shown::plain(b.label),
            look: if b.selected {
                Look::Tonal
            } else if b.press == BoardPress::Customize {
                Look::Primary
            } else {
                Look::Secondary
            },
            press: act(b.press),
        }));
    } else if v.splits == Some(None) {
        buttons.push(ButtonRow {
            label: Shown::plain(if v.partials {
                EN.board_partials_remove
            } else {
                EN.board_partials_add
            }),
            look: Look::Secondary,
            press: act(BoardPress::Partials),
        });
    }
    let mut warnings: Vec<Shown<'s>> = v.warnings.iter().map(Shown::plain).collect();
    if let Some(Some(why)) = v.splits {
        warnings.push(Shown::plain(why));
    }
    let mut list = Vec::new();
    if v.custom {
        list.push(group(Shown::plain(EN.board_seeds), &v.seeds, v, state, act));
        list.push(group(
            Shown::plain(EN.board_passphrases),
            &v.passes,
            v,
            state,
            act,
        ));
        list.push(group(
            Shown::plain(EN.board_wallet_description),
            &v.description,
            v,
            state,
            act,
        ));
        list.push(group(
            Shown::plain(EN.board_vaults),
            &v.vaults,
            v,
            state,
            act,
        ));
        for g in v.c32.iter().chain(&v.parts) {
            list.push(group(Shown::plain(&g.head), &g.strings, v, state, act));
        }
        if let Some(e) = &v.software_entry {
            list.push(GroupModel {
                head: Shown::plain(EN.board_watch_only),
                chips: vec![entry(e, v, state, act)],
            });
        }
        if v.vault_room {
            buttons.push(ButtonRow {
                label: Shown::plain(EN.board_add_vault),
                look: Look::Secondary,
                press: act(BoardPress::AddVault),
            });
        }
    }
    BoardModel {
        buttons,
        sheet: sheet(state, act),
        places: v
            .places
            .iter()
            .map(|c| place(c, v, state, naming, act))
            .collect(),
        add_place: (v.custom && v.room)
            .then(|| (Shown::plain(EN.board_add_place), act(BoardPress::AddPlace))),
        software: v.software.as_ref().map(|s| SoftwareModel {
            title: Shown::plain(&s.title),
            remove: (v.custom && !v.locked).then(|| act(BoardPress::RemoveSoftware)),
            scanned: zone(&s.scanned, v, state, act),
            stick: s
                .stick
                .as_ref()
                .map(|z| (Shown::plain(&s.stick_label), zone(z, v, state, act))),
        }),
        list,
        narrow: v.custom.then(|| {
            Box::new(Narrow {
                add: ButtonRow {
                    label: Shown::plain(EN.board_add),
                    look: Look::Secondary,
                    press: act(BoardPress::OpenList),
                },
                open: state.list_open.then(|| {
                    (
                        Shown::plain(EN.board_add),
                        Shown::plain(EN.board_menu_cancel),
                        act(BoardPress::CloseList),
                    )
                }),
            })
        }),
        checks: checks(v),
        warnings,
        // A single key with no passphrase: the line and its action, which open Create on the
        // key's slot (`docs/BACKUP-FLOW.md` §10.3).
        advice: presses
            .passphrase
            .filter(|_| v.check.passphrase_apart)
            .map(|add| {
                Box::new((
                    Shown::plain(EN.plan_passphrase_apart),
                    Shown::plain(EN.plan_add_passphrase),
                    add(),
                ))
            }),
        let_go: state
            .held
            .map(|_| (Shown::plain(EN.board_menu_cancel), act(BoardPress::LetGo))),
    }
}
