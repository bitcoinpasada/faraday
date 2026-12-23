//! The chart's sheets (`main`'s `glance/sheet.rs`): a node of the backup row, one thing it keeps,
//! what follows from a mark, and the check of a passphrase, each from the press the sheet draws.

use faraday_app_test::TestView;
use faraday_kernel::Ctx;
use faraday_kernel::session::PassCheck;
use faraday_organisms::content::Block;
use faraday_organisms::{Offered, RowModel};
use faraday_plan::{At, Item, Mark, What};
use faraday_port::event::Key;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{
    came, check_asked, id, key, on_the_card, press, savings_policy, savings_with, seed_fp, send,
    shelf_of, typed, words,
};
use crate::node_sheet::{Parts, parts};
use crate::{Act, Field, Msg, NoteChange, Out, Press, State};

/// The first seed's words, its passphrase and a kept old Seed XOR part at the first place, the
/// wallet's files, and the first seed in a vault named Safe.
const PLAN: &str = "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 10\nomit 1\nvault 0 100\nsticks 0 010\nxorold 0 09090909,08080808\nspot place0 w0 p0 xork0.09090909\nspot place1 share1 stick0\nspot place2 share2\nspot vault0 seed0\nspot files wallet\n";

fn kept(notes: &[&str]) -> TestView {
    kept_as(&[0], PLAN, notes)
}

/// The Savings wallet with `seeds` loaded, and an open vault that keeps `answers` and `notes`.
fn kept_as(seeds: &[usize], answers: &str, notes: &[&str]) -> TestView {
    let savings = savings_policy().to_descriptor_checksummed();
    let mut record = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, savings.as_bytes())
        .with(field::PLAN_ANSWERS, answers.as_bytes());
    for note in notes {
        record.push(field::PLAN_NOTE, note.as_bytes());
    }
    savings_with(seeds).with_vaults(shelf_of(vec![record]))
}

/// What the open sheet draws, handed to `f`.
fn sheet<R>(state: &State, cx: &Ctx<'_>, f: impl FnOnce(&Parts<'_>) -> R) -> R {
    let (wallet, field) = state.chart().expect("a sheet is open");
    f(&parts(state, &cx.view, (wallet, field), &EN).expect("it draws"))
}

fn rows<'a, 's>(p: &'a Parts<'s>) -> Vec<&'a RowModel<'s, Press>> {
    p.body
        .iter()
        .filter_map(|b| match b {
            Block::Rows(r) => Some(r.iter()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The press of the open sheet's row that reads `label`, if it draws one.
fn row(state: &State, cx: &Ctx<'_>, label: &str) -> Option<Press> {
    sheet(state, cx, |p| {
        rows(p)
            .into_iter()
            .find(|r| r.headline.as_str() == label)
            .and_then(|r| match &r.offered {
                Offered::Yes(p) => Some(p.clone()),
                _ => None,
            })
    })
}

/// The press of node `n` of the drawn backup row.
fn node(state: &State, cx: &Ctx<'_>, n: usize) -> Press {
    on_the_card(state, cx, |_, chart, _| match &chart.rows[2][n].press {
        Some(Offered::Yes(p)) => p.clone(),
        _ => panic!("node {n} opens nothing"),
    })
}

fn notes(outs: Vec<Out>) -> Vec<NoteChange> {
    outs.into_iter()
        .filter_map(|o| match o {
            Out::Notes(w, n) if w == id() => Some(n),
            _ => None,
        })
        .collect()
}

/// Invariant: A place on the chart opens its sheet, whose Mark checked dates all it keeps but a set's part, and whose Mark exposed marks all of it; the answer to the mark opens what follows.
/// Regression: The chart showed marks and dates that no press could set.
/// Owner: app
#[test]
fn a_places_sheet_marks_what_it_keeps_and_shows_what_follows() {
    let view = kept(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let open = node(&state, &cx, 0);
    let _ = press(&mut state, &cx, open);
    let check = row(&state, &cx, EN.glance_sheet_mark_checked).expect("Mark checked");
    let said = notes(press(&mut state, &cx, check).outs);
    let [
        NoteChange::Check {
            things,
            pressed: true,
            ..
        },
    ] = said.as_slice()
    else {
        panic!("the place is dated: {said:?}");
    };
    let at = At::Place(0);
    assert_eq!(things, &[(at, words(0)), (at, What::Passphrase(0))]);
    let mark = row(&state, &cx, EN.glance_sheet_mark_exposed).expect("Mark exposed");
    let said = notes(press(&mut state, &cx, mark).outs);
    let [
        NoteChange::Marked {
            things,
            mark: Mark::Exposed,
            ..
        },
    ] = said.as_slice()
    else {
        panic!("the place is marked: {said:?}");
    };
    assert_eq!(things.len(), 3);
    let _ = send(
        &mut state,
        &cx,
        Msg::Marked {
            wallet: id(),
            at,
            what: None,
        },
    );
    assert!(matches!(state.chart(), Some((_, Field::Marked(a, None))) if *a == at));
}

/// Invariant: One thing's sheet offers Lost and Exposed only while it has no mark, and a kept old part's sheet goes by its name on the chart, its I destroyed it naming that part.
/// Regression: A thing marked lost was offered the mark again, or the part destroyed could not be taken off the plan from the chart.
/// Owner: app
#[test]
fn a_things_sheet_offers_its_marks_once_and_an_old_part_its_destruction() {
    let view = kept(&["lost place0 w0"]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let on = |state: &mut State, what: What| {
        let field = Field::Line(At::Place(0), what);
        let _ = press(
            state,
            &cx,
            Press::Chart {
                wallet: id(),
                field,
            },
        );
    };
    on(&mut state, words(0));
    assert!(row(&state, &cx, EN.glance_sheet_lost).is_none());
    assert!(row(&state, &cx, EN.glance_sheet_exposed).is_none());
    let old = What::XorKept(0, [9; 4]);
    on(&mut state, old);
    assert!(row(&state, &cx, EN.glance_sheet_lost).is_some());
    // The sheet calls the part what the chart's own line does.
    let title = sheet(&state, &cx, |p| match &p.body[0] {
        Block::Headline(t) => t.as_str().to_owned(),
        _ => String::new(),
    });
    let named = on_the_card(&state, &cx, |_, chart, _| {
        let lines = &chart.rows[2][0].lines;
        lines.iter().any(|l| l.text.as_str() == title)
    });
    assert!(named, "{title}");
    let gone = row(&state, &cx, EN.glance_sheet_destroyed_it).expect("I destroyed it");
    assert_eq!(
        notes(press(&mut state, &cx, gone).outs),
        [NoteChange::Destroyed(old)]
    );
}

/// Invariant: A vault's Rename opens on the name the plan keeps for it, and the name typed is kept trimmed.
/// Regression: The field opened empty, so Save took the vault's name away.
/// Owner: app
#[test]
fn a_vaults_rename_opens_on_its_name() {
    let view = kept(&["vaultname 0 Safe"]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let n = on_the_card(&state, &cx, |_, chart, _| {
        chart.rows[2]
            .iter()
            .position(|n| n.title.as_str() == "Safe")
    });
    let open = node(&state, &cx, n.expect("the vault's node"));
    let _ = press(&mut state, &cx, open);
    let rename = row(&state, &cx, EN.glance_sheet_rename).expect("Rename");
    let _ = press(&mut state, &cx, rename);
    assert_eq!(state.chart_name(), Some("Safe"));
    typed(&mut state, &cx, " 2 ");
    let said = notes(key(&mut state, &cx, Key::Enter).outs);
    assert_eq!(said, [NoteChange::VaultName(0, Text::of("Safe 2"))]);
}

/// Invariant: A passphrase checked from its key marks nothing and shows whether it made the key; the line goes once more is typed.
/// Regression: A wrong passphrase was answered with nothing, or the match of a check no line was named for asked the vault to keep an empty note.
/// Owner: app
#[test]
fn a_check_from_the_key_shows_its_result_and_dates_nothing() {
    let view = savings_with(&[0]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let field = Field::Passphrase {
        key: super::FP,
        things: Vec::new(),
    };
    let _ = press(
        &mut state,
        &cx,
        Press::Chart {
            wallet: id(),
            field,
        },
    );
    for (found, shown) in [(PassCheck::Differs, false), (PassCheck::Matches, true)] {
        typed(&mut state, &cx, "faraday");
        assert_eq!(state.chart_pass().and_then(|p| p.1), None);
        let answer = check_asked(&mut state, &cx)(found);
        assert!(send(&mut state, &cx, answer).outs.is_empty());
        assert_eq!(state.chart_pass().and_then(|p| p.1), Some(shown));
    }
    let _ = seed_fp(&view, 0);
}

/// Two of the three keys' words and two sheets of the wallet's file, at two places.
const TWO: &str = "seeds 1100\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 10\nomit 1\nvault 0 000\nsticks 0 000\nspot place0 w0 p0 share0\nspot place1 w1 p1 share1\nspot place2 share2\nspot files wallet\n";

/// Invariant: What follows from things exposed that together spend offers Move the money, whose press hands on the wallet and closes the sheet; with too little exposed to spend it is not offered.
/// Regression: The sheet said that someone can now spend and offered nothing to do about it.
/// Owner: app
#[test]
fn a_mark_that_lets_someone_spend_offers_to_move_the_money() {
    let first = [
        "exposed place0 w0",
        "exposed place0 p0",
        "exposed place0 share0",
    ];
    let second = [
        "exposed place1 w1",
        "exposed place1 p1",
        "exposed place1 share1",
    ];
    let both = [first, second].concat();
    for (notes, offered) in [(first.as_slice(), false), (both.as_slice(), true)] {
        let view = kept_as(&[0, 1], TWO, notes);
        let cx = view.ctx();
        let mut state = came(&cx);
        let field = Field::Marked(At::Place(0), None);
        let opens = Press::Chart {
            wallet: id(),
            field,
        };
        let _ = press(&mut state, &cx, opens);
        let moves = row(&state, &cx, EN.glance_sheet_move_money);
        assert_eq!(moves.is_some(), offered);
        let Some(moves) = moves else { continue };
        assert!(
            moves
                == Press::Act {
                    wallet: id(),
                    act: Act::MoveMoney
                }
        );
        let outs = press(&mut state, &cx, moves).outs;
        assert!(matches!(outs.as_slice(), [Out::MoveMoney(w)] if *w == id()));
        assert!(state.chart().is_none());
    }
}

/// What the open sheet's row that reads `label` sends once pressed, if it draws one that takes a
/// press; the sheet has closed.
fn way(state: &mut State, cx: &Ctx<'_>, field: Field, label: &str) -> Option<Vec<Out>> {
    let wallet = id();
    let _ = press(state, cx, Press::Chart { wallet, field });
    let row = row(state, cx, label)?;
    let sent = press(state, cx, row).outs;
    assert!(state.chart().is_none(), "the sheet closes");
    Some(sent)
}

/// The way to `item` of the checklist of the Savings wallet's backup.
fn to(item: Item) -> Option<Vec<Out>> {
    Some(vec![Out::BackUpItem(id(), item)])
}

/// Invariant: Each node of the chart leads to the items of the checklist that make what it keeps: a place to its envelope, a vault to its seeds, the files to the public files.
/// Regression: The chart's sheets had no way to the checklist, and the files' node took no press.
/// Owner: app
#[test]
fn a_nodes_sheet_leads_to_the_items_that_make_what_it_keeps() {
    let view = kept(&["vaultname 0 Safe"]);
    let cx = view.ctx();
    let mut state = came(&cx);
    for at in [At::Place(0), At::Place(1)] {
        let sent = way(&mut state, &cx, Field::Node(at), EN.glance_sheet_what_goes);
        assert_eq!(sent, to(Item::Envelopes));
    }
    let vault = Field::Node(At::Vault(0));
    let sent = way(&mut state, &cx, vault, EN.glance_sheet_save_seeds);
    assert_eq!(sent, to(Item::Vault(0)));
    // The files' own node opens its sheet, which offers only what the plan keeps there.
    let files = on_the_card(&state, &cx, |_, chart, _| {
        chart.rows[2].iter().position(|n| {
            matches!(&n.press, Some(Offered::Yes(Press::Chart { field, .. })) if *field == Field::Node(At::Files))
        })
    });
    assert!(files.is_some(), "the files' node opens");
    let files = || Field::Node(At::Files);
    let label = EN.glance_sheet_rewrite_public;
    let sent = way(&mut state, &cx, files(), label);
    assert_eq!(sent, to(Item::PublicFiles));
    let label = EN.glance_sheet_write_the_seed;
    assert_eq!(way(&mut state, &cx, files(), label), None);
}

/// Invariant: A key held here opens its sheet from its node: where its seed is kept, and another backup of it in each vault that keeps it; a key not here opens none.
/// Regression: A key's node opened nothing, so no press led from a key to another backup of its seed.
/// Owner: app
#[test]
fn a_keys_sheet_leads_to_another_backup_of_its_seed() {
    let view = kept(&["vaultname 0 Safe"]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let fp = seed_fp(&view, 0).0;
    let opening = on_the_card(&state, &cx, |_, chart, _| {
        let opens = chart.rows[1].iter().filter_map(|n| match &n.press {
            Some(Offered::Yes(p)) => Some(p.clone()),
            _ => None,
        });
        opens.collect::<Vec<_>>()
    });
    let wallet = id();
    let field = Field::Key(fp);
    assert_eq!(opening, [Press::Chart { wallet, field }]);
    let into = Text::fill(EN.glance_sheet_into, &["Safe"]);
    let sent = way(&mut state, &cx, Field::Key(fp), &into);
    assert_eq!(sent, to(Item::Vault(0)));
    // The plan keeps no file of the seed, and Practice makes no fresh Seed XOR parts.
    for label in [EN.glance_sheet_as_a_file, EN.glance_sheet_seed_xor] {
        assert_eq!(way(&mut state, &cx, Field::Key(fp), label), None, "{label}");
    }
}

/// Invariant: One thing's sheet leads to the item that makes or checks it: a file at a place to its stick, one on the stick of files to the seed files, a codex32 string to its set, a share to the keys left off it.
/// Regression: A file, a string and a share on the chart led nowhere.
/// Owner: app
#[test]
fn a_things_sheet_leads_to_the_item_that_makes_it() {
    let string = What::codex32_share(0, 0);
    let file = What::seed_file(0);
    let code = faraday_plan::what_code;
    let plan = format!(
        "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 10\nomit 1\nspot place0 {} {}\nspot place1 share1 {}\nspot place2 share2\nspot files {}\n",
        code(string),
        code(What::codex32_share(0, 1)),
        code(file),
        code(file),
    );
    let view = kept_as(&[0], &plan, &[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let again = EN.glance_sheet_rewrite;
    let set = EN.c32_glance_set;
    for (at, what, label, item) in [
        (At::Place(0), string, EN.c32_glance_check, Item::Codex32(0)),
        (At::Place(0), string, set, Item::Codex32(0)),
        (At::Place(1), file, again, Item::Sticks),
        (At::Files, file, again, Item::SeedFiles),
        (
            At::Place(1),
            What::Share(1),
            EN.glance_sheet_keys_left,
            Item::Sheets,
        ),
    ] {
        let sent = way(&mut state, &cx, Field::Line(at, what), label);
        assert_eq!(sent, to(item), "{label}");
    }
}

/// Invariant: A way to an item the plan no longer has does nothing.
/// Regression: none, first written here.
/// Owner: app
#[test]
fn a_way_to_an_item_the_plan_has_not_is_refused() {
    let view = kept(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let wallet = id();
    let item = Item::SeedFiles;
    let sent = press(&mut state, &cx, Press::ChartItem { wallet, item });
    assert_eq!(sent.outs, []);
}
