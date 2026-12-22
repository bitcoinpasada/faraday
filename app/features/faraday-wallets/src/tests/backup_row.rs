//! The chart's backup row and the card's line on its checks, from the plan an open vault keeps
//! for the wallet (`docs/BACKUP-FLOW.md` §18.3): read as the wallet comes, drawn with each
//! place's age, and the places due named on the card.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{Feature, Notice, WalletId};
use faraday_organisms::chart::{ChartModel, WalletCardModel};
use faraday_organisms::content::{Block, Organism};
use faraday_plan::{Answers, At, Note, place_map};
use faraday_strings::Strings;
use faraday_templates::menu_page::Body;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{Held, savings_held, savings_policy, shelf_of};
use crate::{Press, State, Wallets};

/// 2026-01-10, midnight UTC.
const TODAY: u64 = 1_767_225_600 + 9 * 86_400;

/// The plan record of the savings wallet an open vault keeps: the answers a plan starts from,
/// place 1 named Home, and a check of each thing at each place, dated `home` at Home and `rest`
/// elsewhere (a part or share of a set is never marked checked).
fn plan(held: &Held, home: &str, rest: &str) -> Record {
    let view = TestView::demo();
    let mut cx = view.ctx();
    cx.view.session = held;
    let p = savings_policy();
    let (shape, _) = crate::backup_row::shape_of(&cx.view, &p);
    let answers = Answers::defaults(&shape);
    let map = place_map(test_compute(), &shape, &answers);
    assert!(
        map.iter().any(|s| s.at == At::Place(0)),
        "the plan has a place"
    );
    let mut record = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, p.to_descriptor_checksummed().as_bytes())
        .with(field::PLAN_ANSWERS, answers.to_text().as_bytes());
    record.push(field::PLAN_PLACE, b"Home");
    for spot in &map {
        let At::Place(n) = spot.at else { continue };
        for (what, _) in &spot.holds {
            if crate::chart::of_a_set(*what) {
                continue;
            }
            let date = if n == 0 { home } else { rest };
            let note = Note::Checked(spot.at, *what, Text::of(date)).to_text();
            record.push(field::PLAN_NOTE, note.as_bytes());
        }
    }
    record
}

/// The wallet comes to a fresh state on `view`, and its card and chart are checked.
fn drawn(
    held: &Held,
    id: WalletId,
    view: &TestView,
    check: impl FnOnce(&WalletCardModel<'_, Press>, &ChartModel<'_, Press>, &Strings),
) {
    let mut state = State::new();
    let mut cx = view.ctx();
    cx.view.session = held;
    let _ = Wallets::notice(
        &mut state,
        &Notice::Shared(&Changed::Session(session::Changed::WalletCame(id))),
        &cx,
    );
    faraday_app_test::with_show(|show| {
        let page = crate::page(
            &state,
            crate::Page::Wallets,
            crate::Ways::default(),
            &cx.view,
            show,
        );
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let [
            Block::Part(Organism::WalletCard(card)),
            Block::Part(Organism::Chart(chart)),
            ..,
        ] = content.0.as_slice()
        else {
            panic!("a card, then its chart");
        };
        check(card, chart, show.strings());
    });
}

/// The texts of the card's lines.
fn card_lines(card: &WalletCardModel<'_, Press>) -> Vec<String> {
    card.lines
        .iter()
        .map(|l| l.text.as_str().to_owned()) // public text: a card's line
        .collect()
}

/// Invariant: With the clock checked, the chart's backup row draws a node for each place of the plan an open vault keeps, named as the plan names it, its age under its name; a place checked over 12 months ago is marked To check and named on the card's To check line, and a line runs from the key held here to each place that keeps its seed.
/// Regression: The chart's backup row was empty, so no place, its age or its due check was shown and the card never said a place was due.
/// Owner: app
#[test]
fn a_place_checked_over_a_year_ago_is_marked_and_named_on_the_card() {
    let (held, _, id) = savings_held();
    let record = plan(&held, "2024-06-01", "2025-12-01");
    let view = TestView::demo()
        .with_vaults(Box::new(shelf_of(vec![record])))
        .with_checked_clock(TODAY);
    let mine = held.keys.all().next().expect("a key").fingerprint;
    let key = savings_policy()
        .keys()
        .iter()
        .position(|k| k.fingerprint() == Some(mine))
        .expect("the key is the wallet's");
    drawn(&held, id, &view, |card, chart, s| {
        let home = chart.rows[2]
            .iter()
            .position(|n| n.title.as_str() == "Home")
            .expect("the place the plan names");
        let node = &chart.rows[2][home];
        let age = &node.lines[0];
        assert!(
            age.text.as_str().starts_with("Last checked"),
            "{}",
            age.text.as_str()
        );
        assert_eq!(
            age.mark.as_ref().map(|(m, _)| m.as_str()),
            Some(s.glance_to_check)
        );
        // Every other place was checked within the year: none is marked.
        for (i, n) in chart.rows[2].iter().enumerate() {
            if i != home {
                assert!(
                    n.lines.iter().all(|l| l.mark.is_none()),
                    "{}",
                    n.title.as_str()
                );
            }
        }
        let due = Text::fill(s.glance_to_check_places, &["Home"]);
        assert!(card_lines(card).iter().any(|l| l == due.as_str()));
        // The key held here draws its line to the places that keep its seed.
        let line = chart
            .sources
            .iter()
            .find(|src| src.from == (1, key))
            .expect("the key's line");
        assert!(!line.to.is_empty());
        assert!(line.to.iter().all(|(row, _)| *row == 2));
        assert!(line.to.contains(&(2, home)));
    });
}

/// Invariant: With every place checked within the interval, no place is marked To check and the card says every place was checked in the last 12 months.
/// Regression: The card's line on the backup checks was missing, so a wallet whose places were all checked said nothing of it.
/// Owner: app
#[test]
fn every_place_checked_within_the_year_reads_so_on_the_card() {
    let (held, _, id) = savings_held();
    let record = plan(&held, "2025-12-01", "2025-11-20");
    let view = TestView::demo()
        .with_vaults(Box::new(shelf_of(vec![record])))
        .with_checked_clock(TODAY);
    drawn(&held, id, &view, |card, chart, s| {
        assert!(!chart.rows[2].is_empty());
        assert!(
            chart.rows[2]
                .iter()
                .flat_map(|n| &n.lines)
                .all(|l| l.mark.is_none())
        );
        let within = faraday_plan::age::Interval::of(None).text();
        let every = Text::fill(s.glance_every_checked, &[within.as_str()]);
        assert!(card_lines(card).iter().any(|l| l == every.as_str()));
    });
}

/// Invariant: With the clock not checked, a place's line gives the date of its oldest check and no place is marked due; the card asks to set the time to see what is due, and its line sets it.
/// Regression: Ages and due marks were worked out from a clock the person never set, so a wrong date could hide a place long overdue.
/// Owner: app
#[test]
fn with_the_clock_not_checked_the_dates_show_and_the_card_asks_for_the_time() {
    let (held, _, id) = savings_held();
    let record = plan(&held, "2024-06-01", "2025-12-01");
    let view = TestView::demo().with_vaults(Box::new(shelf_of(vec![record])));
    drawn(&held, id, &view, |card, chart, s| {
        let node = chart.rows[2]
            .iter()
            .find(|n| n.title.as_str() == "Home")
            .expect("the place the plan names");
        assert!(node.lines[0].text.as_str().contains("2024-06-01"));
        assert!(
            chart.rows[2]
                .iter()
                .flat_map(|n| &n.lines)
                .all(|l| l.mark.is_none())
        );
        let line = card
            .lines
            .iter()
            .find(|l| l.text.as_str() == s.glance_set_time_to_see)
            .expect("the line that asks for the time");
        assert!(matches!(
            line.press,
            Some(faraday_organisms::Offered::Yes(Press::SetTime))
        ));
    });
}

/// Invariant: With no open vault keeping the wallet's plan, the chart has no backup row and the card no line on its checks.
/// Regression: A backup row drawn from nothing, or a card claiming every place was checked with no plan to say so.
/// Owner: app
#[test]
fn no_plan_kept_draws_no_backup_row() {
    let (held, _, id) = savings_held();
    let view = TestView::demo().with_checked_clock(TODAY);
    drawn(&held, id, &view, |card, chart, s| {
        assert!(chart.rows[2].is_empty());
        let lines = card_lines(card);
        assert!(!lines.iter().any(|l| l.starts_with("Every place")));
        assert!(!lines.iter().any(|l| l == s.glance_set_time_to_see));
    });
}
