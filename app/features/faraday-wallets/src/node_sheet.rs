//! The chart's sheets that offer what is done with a backup (`main`'s `glance/sheet.rs`): a
//! node of the backup row, one thing it keeps, what follows from a mark, and the check of a
//! passphrase; and a key node's lines on its passphrase and its holder's check. The words and
//! what each press does; the drawing is the kit's.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::medium::Words;
use faraday_kernel::session::WalletView;
use faraday_kernel::{View, WalletId};
use faraday_organisms::chart::LineModel;
use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, KeyFn, KeyKind, Offered, Role, RowModel, Shown, Style,
    Typing,
};
use faraday_plan::age::NodeAge;
use faraday_plan::{At, Found, Item, KeyForm, Lost, Mark, What};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::backup_row::{Backup, Spot};
use crate::card::{age_of, interval, spot_name};
use crate::chart::{Field, Say, Thing, checkable, today};
use crate::present::gate;
use crate::{Act, Press, State};

/// What a sheet shows: its blocks, and the buttons at its foot.
pub(crate) struct Parts<'s> {
    pub(crate) body: Vec<Block<'s, Press>>,
    pub(crate) foot: Vec<ButtonModel<'s, Press>>,
}

/// A button of a sheet's foot.
fn button<'s>(
    label: &'static str,
    style: Style,
    offered: Offered<Press>,
) -> ButtonModel<'s, Press> {
    ButtonModel::new(Shown::plain(label), style, offered)
}

/// The foot of a sheet that only offers: Back to the sheet it came from, if one, and Close.
fn foot<'s>(back: Option<Press>, s: &'s Strings) -> Vec<ButtonModel<'s, Press>> {
    back.map(|p| button(s.glance_sheet_back, Style::Text, Offered::Yes(p)))
        .into_iter()
        .chain([button(
            s.glance_sheet_close,
            Style::Text,
            Offered::Yes(Press::ChartCancel),
        )])
        .collect()
}

/// A row that opens another sheet of the chart.
fn opens<'s>(
    label: Shown<'s>,
    detail: &'static str,
    offered: Offered<Press>,
) -> RowModel<'s, Press> {
    RowModel {
        chevron: true,
        ..RowModel::pick(label, Shown::plain(detail), offered)
    }
}

/// A key node's lines: when its holder last said its backup was checked, and, for a key held here
/// with a passphrase, the way to check it.
pub(crate) fn key_lines<'s>(
    state: &State,
    view: &View<'_>,
    w: &WalletView,
    fp: Fingerprint,
    s: &'s Strings,
) -> Vec<LineModel<'s, Press>> {
    let mut lines = Vec::new();
    if let Some(date) = state.backup(w.id).and_then(|b| b.key_checked(fp.0)) {
        let dates = [Some(String::from(date.as_str()))]; // public text: a date the plan keeps
        if let Some(age) = NodeAge::of(&dates, false, &today(&view.clock), interval(state, w.id)) {
            lines.push(LineModel::label(
                Shown::made(Text::of(&age.line().0)),
                Role::OnSurfaceVariant,
            ));
        }
    }
    if view
        .session
        .keys()
        .find(fp)
        .is_some_and(|k| k.has_passphrase)
    {
        let mut check =
            LineModel::label(Shown::plain(s.glance_check_its_passphrase), Role::Primary);
        check.press = Some(gate(
            state,
            view,
            Press::Chart {
                wallet: w.id,
                field: Field::Passphrase {
                    key: fp.0,
                    things: Vec::new(),
                },
            },
        ));
        lines.push(check);
    }
    lines
}

/// When what `spot` keeps was last checked, as a fact.
fn checked<'s>(age: &NodeAge, s: &'s Strings) -> Block<'s, Press> {
    let (value, warn) = age.line();
    let (label, value) = (
        Shown::plain(s.glance_sheet_last_checked),
        Shown::made(Text::of(&value)),
    );
    if warn {
        Block::Warned { label, value }
    } else {
        Block::fact(label, value)
    }
}

/// The sheet of `field`, one of the chart's that offers; `None` for a name's, and where the plan
/// no longer keeps the thing.
pub(crate) fn parts<'s>(
    state: &'s State,
    view: &View<'s>,
    (wallet, field): (WalletId, &Field),
    s: &'s Strings,
) -> Option<Parts<'s>> {
    match field {
        Field::Holder(_) | Field::VaultName(_) => None,
        Field::Passphrase { key, things } => pass_check(state, view, wallet, (*key, things), s),
        Field::Key(fp) => key(state, view, (wallet, state.backup(wallet)?), *fp, s),
        Field::Node(at) => {
            let b = state.backup(wallet)?;
            Some(node(state, view, (wallet, b, b.spot(*at)?), s))
        }
        Field::Line(at, what) => {
            let b = state.backup(wallet)?;
            line(state, view, (wallet, b, b.spot(*at)?), *what, s)
        }
        Field::Marked(at, what) => {
            let b = state.backup(wallet)?;
            Some(marked(state, view, (wallet, b, b.spot(*at)?), *what, s))
        }
    }
}

/// A press that says `say` of `what` at the node, or of all it keeps.
fn says(wallet: WalletId, at: At, what: Option<What>, say: Say) -> Press {
    Press::ChartSay {
        wallet,
        at,
        what,
        say,
    }
}

/// The row to `item` of the checklist of the wallet's backup, where the plan's checklist has it.
fn to_item<'s>(
    state: &State,
    view: &View<'_>,
    (wallet, b): (WalletId, &Backup),
    item: Item,
    (label, detail): (Shown<'s>, &'static str),
) -> Option<RowModel<'s, Press>> {
    b.items.contains(&item).then(|| {
        let press = Press::ChartItem { wallet, item };
        opens(label, detail, gate(state, view, press))
    })
}

/// A key held here: where its seed is kept, and the ways to another backup of it (`main`'s `key`):
/// by hand, into each vault that keeps it, and as a file.
fn key<'s>(
    state: &State,
    view: &View<'_>,
    (wallet, b): (WalletId, &Backup),
    fp: [u8; 4],
    s: &'s Strings,
) -> Option<Parts<'s>> {
    let i = b.seed_here(fp)?;
    let place = view
        .session
        .wallet(wallet)?
        .policy
        .keys()
        .iter()
        .position(|k| k.fingerprint() == Some(Fingerprint(fp)))?;
    let medium = Words::of(s, view.facts.medium).cap();
    let of_seed = |w: What| match w {
        What::Seed(j) | What::SeedPassphrase(j) => j == i,
        What::Written(c) => c.form == KeyForm::Words && c.seed == i,
        _ => false,
    };
    let keeps = |spot: &&Spot| spot.things.iter().any(|t| of_seed(t.what));
    let mut body = vec![Block::Headline(Shown::made(Text::fill(
        s.glance_key_fingerprint,
        &[
            &faraday_text::text!("{}", place + 1),
            &Fingerprint(fp).to_string(), // public text: a key's fingerprint
        ],
    )))];
    let at: Vec<Text> = b
        .spots
        .iter()
        .filter(keeps)
        .map(|spot| spot_name(b, spot.at, medium, s))
        .collect();
    if !at.is_empty() {
        body.push(Block::fact(
            Shown::plain(s.glance_sheet_its_seed),
            Shown::made(Text::joined(&at, " · ")),
        ));
    }
    let to = |item: Item, words: (Shown<'s>, &'static str)| {
        to_item(state, view, (wallet, b), item, words)
    };
    let by_hand = (
        Shown::plain(s.glance_sheet_seed_xor),
        s.glance_sheet_by_hand,
    );
    let mut make: Vec<_> = to(Item::Copy(i), by_hand)
        .map(|row| RowModel {
            // Seed XOR's parts are fresh randomness: dimmed in Practice (`docs/DEMO.md` §4).
            offered: if view.mode.practice {
                Offered::No
            } else {
                row.offered
            },
            ..row
        })
        .into_iter()
        .collect();
    make.extend(b.spots.iter().filter(keeps).filter_map(|spot| {
        let At::Vault(v) = spot.at else {
            return None;
        };
        let into = Text::fill(s.glance_sheet_into, &[&spot_name(b, spot.at, medium, s)]);
        to(Item::Vault(v), (Shown::made(into), ""))
    }));
    let mut things = b.spots.iter().flat_map(|spot| &spot.things);
    if things.any(|t| t.what == What::seed_file(i)) {
        let file = Shown::plain(s.glance_sheet_as_a_file);
        make.extend(to(Item::SeedFiles, (file, s.glance_sheet_stick_detail)));
    }
    if !make.is_empty() {
        body.push(Block::Heading(Shown::plain(
            s.glance_sheet_make_another_backup,
        )));
        body.push(Block::Rows(make));
    }
    Some(Parts {
        body,
        foot: foot(None, s),
    })
}

/// A node: what it keeps, each opening its own sheet, then a place's Mark checked, Mark lost and
/// Mark exposed, or a vault's Rename, and the ways to the items of the checklist that make what it
/// keeps.
fn node<'s>(
    state: &State,
    view: &View<'s>,
    (wallet, b, spot): (WalletId, &Backup, &Spot),
    s: &'s Strings,
) -> Parts<'s> {
    let medium = Words::of(s, view.facts.medium).cap();
    let mut body = vec![Block::Headline(Shown::made(spot_name(
        b, spot.at, medium, s,
    )))];
    let age = age_of(spot, &today(&view.clock), interval(state, wallet));
    body.extend(age.map(|a| checked(&a, s)));
    if !spot.things.is_empty() {
        body.push(Block::Heading(Shown::plain(s.glance_sheet_contents_group)));
        let rows = spot.things.iter().map(|t| {
            let press = Press::Chart {
                wallet,
                field: Field::Line(spot.at, t.what),
            };
            opens(
                Shown::made(t.label(&b.shape, medium)),
                t.mark.map_or("", Mark::label),
                gate(state, view, press),
            )
        });
        body.push(Block::Rows(rows.collect()));
    }
    let say = |label: &'static str, say: Say| {
        RowModel::pick(
            Shown::plain(label),
            Shown::plain(""),
            gate(state, view, says(wallet, spot.at, None, say)),
        )
    };
    let to = |item: Item, label: &'static str| {
        to_item(state, view, (wallet, b), item, (Shown::plain(label), ""))
    };
    let envelope = || to(Item::Envelopes, s.glance_sheet_what_goes);
    let mut rows = Vec::new();
    match spot.at {
        At::Place(_) | At::Stick(..) if !spot.things.is_empty() => {
            let things: Vec<Thing> = spot.things.iter().map(|t| (spot.at, t.what)).collect();
            // A place of set parts alone is never marked checked (F276).
            if !checkable(&things).is_empty() {
                rows.push(say(s.glance_sheet_mark_checked, Say::Checked));
            }
            rows.extend(envelope());
            rows.push(say(s.glance_sheet_mark_lost, Say::Lost));
            rows.push(say(s.glance_sheet_mark_exposed, Say::Exposed));
        }
        At::Vault(v) => {
            rows.push(opens(
                Shown::plain(s.glance_sheet_rename),
                "",
                gate(
                    state,
                    view,
                    Press::Chart {
                        wallet,
                        field: Field::VaultName(v),
                    },
                ),
            ));
            rows.extend(to(Item::Vault(v), s.glance_sheet_save_seeds));
        }
        At::Place(_) | At::Stick(..) => rows.extend(envelope()),
        At::Files => {
            let mut things = spot.things.iter();
            if things.any(|t| t.what.words_file_seed().is_some()) {
                rows.extend(to(Item::SeedFiles, s.glance_sheet_write_the_seed));
            }
            if spot.things.iter().any(|t| t.what == What::Wallet) {
                rows.extend(to(Item::PublicFiles, s.glance_sheet_rewrite_public));
            }
        }
        At::Software => rows.extend(to(Item::PublicFiles, s.glance_sheet_public)),
        At::Away => {}
    }
    if !rows.is_empty() {
        body.push(Block::Rows(rows));
    }
    Parts {
        body,
        foot: foot(None, s),
    }
}

/// One thing a node keeps: where, its last check and its mark, then a passphrase's Check it, a
/// kept old part's I destroyed it, and at a place Lost and Exposed while it has no mark.
fn line<'s>(
    state: &State,
    view: &View<'s>,
    (wallet, b, spot): (WalletId, &Backup, &Spot),
    what: What,
    s: &'s Strings,
) -> Option<Parts<'s>> {
    let kept = spot.things.iter().find(|t| t.what == what)?;
    let medium = Words::of(s, view.facts.medium).cap();
    let mut body = vec![
        Block::Headline(Shown::made(kept.label(&b.shape, medium))),
        Block::fact(
            Shown::plain(s.glance_sheet_kept_at_label),
            Shown::made(spot_name(b, spot.at, medium, s)),
        ),
    ];
    if kept.checked.is_some() {
        let dates = [kept.checked.clone()];
        let age = NodeAge::of(&dates, false, &today(&view.clock), interval(state, wallet));
        body.extend(age.map(|a| checked(&a, s)));
    }
    if let Some(mark) = kept.mark {
        body.push(Block::Warned {
            label: Shown::plain(s.glance_sheet_marked),
            value: Shown::plain(mark.label()),
        });
    }
    let say = |label: &'static str, detail: &'static str, say: Say| {
        RowModel::pick(
            Shown::plain(label),
            Shown::plain(detail),
            gate(state, view, says(wallet, spot.at, Some(what), say)),
        )
    };
    let mut rows = Vec::new();
    // A SeedQR drawn in part has nothing to check and takes no mark over the plan's own.
    if kept.mark != Some(Mark::Part) {
        match what {
            What::Passphrase(i) => {
                let held = b.seeds.get(i).copied().filter(|f| {
                    view.session
                        .keys()
                        .find(*f)
                        .is_some_and(|k| k.has_passphrase)
                });
                if let Some(f) = held {
                    let press = Press::Chart {
                        wallet,
                        field: Field::Passphrase {
                            key: f.0,
                            things: vec![(spot.at, what)],
                        },
                    };
                    rows.push(opens(
                        Shown::plain(s.glance_sheet_check_row),
                        s.glance_sheet_by_derived_key,
                        gate(state, view, press),
                    ));
                }
            }
            What::XorKept(..) | What::Slip39Kept(..) => rows.push(say(
                s.glance_sheet_destroyed_it,
                s.glance_sheet_destroyed_detail,
                Say::Destroyed,
            )),
            _ => rows.extend(line_items(state, view, (wallet, b, spot.at), what, s)),
        }
        if matches!(spot.at, At::Place(_)) && kept.mark.is_none() {
            rows.push(say(s.glance_sheet_lost, "", Say::Lost));
            rows.push(say(s.glance_sheet_exposed, "", Say::Exposed));
        }
    }
    if !rows.is_empty() {
        body.push(Block::Rows(rows));
    }
    let back = Press::Chart {
        wallet,
        field: Field::Node(spot.at),
    };
    Some(Parts {
        body,
        foot: foot(Some(back), s),
    })
}

/// The ways from one thing to the items of the checklist that make or check it (`main`'s `line`): a
/// file's Write it again, a codex32 string's check and its set, and a split description's share's
/// Keys left off each share. A file at a place is made and written with its stick, one on the stick
/// of files by the seed files' item.
fn line_items<'s>(
    state: &State,
    view: &View<'_>,
    (wallet, b, at): (WalletId, &Backup, At),
    what: What,
    s: &'s Strings,
) -> Vec<RowModel<'s, Press>> {
    let to = |item: Item, label: &'static str, detail: &'static str| {
        to_item(
            state,
            view,
            (wallet, b),
            item,
            (Shown::plain(label), detail),
        )
    };
    let again = || {
        let item = if matches!(at, At::Place(_) | At::Stick(..)) {
            Item::Sticks
        } else {
            Item::SeedFiles
        };
        to(item, s.glance_sheet_rewrite, s.glance_sheet_stick_detail)
    };
    let rows = match what {
        What::Written(c) => match c.form {
            KeyForm::Words if !c.on_paper() => [again(), None],
            KeyForm::Codex32 => [
                to(
                    Item::Codex32(c.seed),
                    s.c32_glance_check,
                    s.c32_glance_strings,
                ),
                to(Item::Codex32(c.seed), s.c32_glance_set, ""),
            ],
            // A Krux code is made in its item and no check counts it; a SLIP-39 share keeps no
            // fingerprint; no copy is written of an extended key or a hex seed.
            _ => [None, None],
        },
        What::PassphraseFile(_)
        | What::WalletFile(_)
        | What::ShareFile(..)
        | What::SoftwareFile => [again(), None],
        What::Share(_) => [to(Item::Sheets, s.glance_sheet_keys_left, ""), None],
        _ => [None, None],
    };
    rows.into_iter().flatten().collect()
}

/// What follows from what is marked at the node, or on its one thing `what` (`main`'s `marked`):
/// what a finder can do, whether the wallet is still rebuilt, and Back up again where it is not.
fn marked<'s>(
    state: &State,
    view: &View<'s>,
    (wallet, b, spot): (WalletId, &Backup, &Spot),
    what: Option<What>,
    s: &'s Strings,
) -> Parts<'s> {
    let medium = Words::of(s, view.facts.medium).cap();
    let title = what
        .and_then(|w| spot.things.iter().find(|t| t.what == w))
        .map_or_else(
            || spot_name(b, spot.at, medium, s),
            |t| t.label(&b.shape, medium),
        );
    let mut body = vec![Block::Headline(Shown::made(title))];
    let has = |mark: Mark| {
        spot.things
            .iter()
            .any(|t| t.mark == Some(mark) && what.is_none_or(|w| w == t.what))
    };
    let (lost, exposed) = (has(Mark::Lost), has(Mark::Exposed));
    let bad = |line: &'static str| {
        Block::Lost(CautionModel {
            text: Shown::plain(line),
            size: CautionSize::Body,
        })
    };
    let good = |line: &'static str| {
        Block::Good(CautionModel {
            text: Shown::plain(line),
            size: CautionSize::Body,
        })
    };
    let before = body.len();
    if let Some(f) = &b.follows {
        let (spend, balance) = if exposed {
            (f.found.spend, f.found.balance)
        } else {
            (Found::No, Found::No)
        };
        match spend {
            Found::Yes => body.push(bad(s.glance_sheet_someone_can)),
            Found::OnlyWithVault => body.push(bad(s.glance_sheet_someone_could)),
            Found::No => {}
        }
        if spend != Found::No {
            let press = Press::Act {
                wallet,
                act: Act::MoveMoney,
            };
            body.push(Block::Rows(vec![opens(
                Shown::plain(s.glance_sheet_move_money),
                s.glance_sheet_new_wallet,
                gate(state, view, press),
            )]));
        }
        if f.any_lost && lost && f.rebuilds == Lost::No {
            body.push(bad(s.glance_sheet_the_wallet));
            let press = Press::Act {
                wallet,
                act: Act::BackUp,
            };
            body.push(Block::Rows(vec![opens(
                Shown::plain(s.glance_sheet_back_up),
                "",
                gate(state, view, press),
            )]));
        }
        if spend == Found::No && balance != Found::No {
            body.push(Block::Caution(CautionModel {
                text: Shown::plain(s.glance_sheet_someone),
                size: CautionSize::Body,
            }));
        }
        if f.any_lost && lost && f.elsewhere {
            body.push(good(s.glance_sheet_nothing_lost));
        }
    }
    if body.len() == before && exposed {
        body.push(good(s.glance_sheet_nothing));
    }
    let back = Press::Chart {
        wallet,
        field: Field::Node(spot.at),
    };
    Parts {
        body,
        foot: foot(Some(back), s),
    }
}

/// The check of a passphrase by the key it makes: the field, what the last check found, and
/// Check, offered once something is typed.
fn pass_check<'s>(
    state: &'s State,
    view: &View<'s>,
    wallet: WalletId,
    (key, things): ([u8; 4], &[Thing]),
    s: &'s Strings,
) -> Option<Parts<'s>> {
    let (pass, matched) = state.chart_pass()?;
    let fp = Fingerprint(key);
    let place = view
        .session
        .wallet(wallet)?
        .policy
        .keys()
        .iter()
        .position(|k| k.fingerprint() == Some(fp))?;
    let mut body = vec![
        Block::Headline(Shown::made(Text::fill(
            s.glance_sheet_passphrase_n,
            &[&faraday_text::text!("{}", place + 1)],
        ))),
        Block::Pass(faraday_present::help::pass_model_keyed(
            pass.read(faraday_pass_field::Which::First, true, view),
            Press::ChartPass,
            KeyFn::new(Typing::Private, Press::ChartPassKey).of(KeyKind::Text),
        )),
    ];
    let checking = state.chart_checking();
    match matched {
        _ if checking => body.push(Block::Heading(Shown::plain(s.glance_checking_passphrase))),
        Some(true) => body.push(Block::Good(CautionModel {
            text: Shown::made(Text::fill(s.glance_sheet_matches, &[&fp.to_string()])), // public text: a key's fingerprint
            size: CautionSize::Body,
        })),
        Some(false) => body.push(Block::Refused(Shown::plain(s.glance_sheet_mismatch))),
        None => {}
    }
    let typed = !pass.is_empty() && !checking;
    let back = things.first().map(|(at, what)| Press::Chart {
        wallet,
        field: Field::Line(*at, *what),
    });
    let mut foot = foot(back, s);
    foot.push(button(
        s.glance_sheet_check_button,
        Style::Filled,
        if typed {
            Offered::Yes(Press::ChartSave)
        } else {
            Offered::No
        },
    ));
    Some(Parts { body, foot })
}
