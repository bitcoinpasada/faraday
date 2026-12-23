//! The chart's backup row and the card's line on its checks, from the plan an open vault keeps
//! for the wallet (`docs/BACKUP-FLOW.md` §18.3): read as the wallet comes, drawn with each
//! place's age, and the places due named on the card.

use faraday_app_test::TestView;
use faraday_organisms::chart::NodeModel;
use faraday_organisms::{Offered, Role};
use faraday_strings::EN;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{came, on_the_card, savings_policy, savings_with, shelf_of};
use crate::Press;

/// A plan as a vault keeps it: the first seed's words and a split sheet at the first place, a
/// split sheet at each of two more, and the wallet's files.
const PLAN: &str = "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 10\nomit 1\nvault 0 100\nsticks 0 000\nspot place0 w0 share0\nspot place1 share1\nspot place2 share2\nspot files wallet\n";

/// The notes it keeps: when each thing was checked, and the second place's sheet lost since.
const NOTES: [&str; 5] = [
    "checked place0 w0 2025-01-20",
    "checked place0 share0 2025-12-01",
    "checked place1 share1 2025-12-01",
    "checked place2 share2 2025-12-01",
    "lost place1 share1",
];

/// 2026-01-10, midnight UTC: every check above is within a year.
const WITHIN: u64 = 1_767_225_600 + 9 * 86_400;
/// Thirty days on: the first place's older check is not.
const PAST: u64 = WITHIN + 30 * 86_400;

/// The plan record of the Savings wallet, whose first place is Home.
fn plan() -> Record {
    plan_of(PLAN, &NOTES)
}

/// The plan record of the Savings wallet with these answers and notes.
fn plan_of(answers: &str, notes: &[&str]) -> Record {
    let savings = savings_policy().to_descriptor_checksummed();
    let mut record = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, savings.as_bytes())
        .with(field::PLAN_ANSWERS, answers.as_bytes());
    record.push(field::PLAN_PLACE, b"Home");
    for note in notes {
        record.push(field::PLAN_NOTE, note.as_bytes());
    }
    record
}

/// What the card and the chart say of the backup: the places whose first line is marked, the
/// places with a line struck through, whether the card names Home, says a line in the tone of a
/// thing in order, and offers to set the time.
#[derive(Debug, PartialEq)]
struct Says {
    due: Vec<usize>,
    struck: Vec<usize>,
    names_home: bool,
    in_order: bool,
    set_time: bool,
}

/// Invariant: The chart's backup row draws the places of the plan an open vault keeps for the wallet; by a checked clock a place whose oldest check is over 12 months old is marked To check and named on the card, and with none due the card says so; with the clock not checked no age is told and the card asks for the time. A thing marked lost is struck through, and a line runs from the key held here to the place that keeps its seed.
/// Regression: No place, its age or its due check was shown; or ages were worked out from a clock the person never set or from a place's newest check, so a place long overdue read as in order.
/// Owner: app
#[test]
fn a_place_checked_over_a_year_ago_is_marked_and_named_on_the_card() {
    let mut view: TestView = savings_with(&[0]).with_vaults(shelf_of(vec![plan()]));
    let says = |due: &[usize], names_home, in_order, set_time| Says {
        due: due.to_vec(),
        struck: vec![1],
        names_home,
        in_order,
        set_time,
    };
    for (clock, says) in [
        (None, says(&[], false, false, true)),
        (Some(WITHIN), says(&[], false, true, false)),
        (Some(PAST), says(&[0], true, false, false)),
    ] {
        if let Some(now) = clock {
            view = view.with_checked_clock(now);
        }
        let cx = view.ctx();
        on_the_card(&came(&cx), &cx, |card, chart, _| {
            let nodes = &chart.rows[2];
            assert_eq!(nodes[0].title.as_str(), "Home");
            let places = |is: &dyn Fn(&NodeModel<'_, Press>) -> bool| {
                (0..nodes.len())
                    .filter(|i| is(&nodes[*i]))
                    .collect::<Vec<_>>()
            };
            let ok = Role::Ok.paint();
            let lines = &card.lines;
            let said = Says {
                due: places(&|n| n.lines[0].mark.is_some()),
                struck: places(&|n| n.lines.iter().any(|l| l.struck)),
                names_home: lines.iter().any(|l| l.text.as_str().contains("Home")),
                in_order: lines.iter().any(|l| l.tone == ok),
                set_time: lines
                    .iter()
                    .any(|l| matches!(l.press, Some(Offered::Yes(Press::SetTime)))),
            };
            assert_eq!(said, says, "at {clock:?}");
            // The seed held here is kept at Home and in no other place.
            let line = chart.sources.iter().find(|s| s.from == (1, 0));
            let to = &line.expect("the key's line").to;
            assert!(to.contains(&(2, 0)) && !to.contains(&(2, 1)) && !to.contains(&(2, 2)));
        });
    }
}

/// The plan above with parts of sets since replaced still kept: part 2 of an old Seed XOR set at
/// the second place, and share 2 of an old SLIP-39 set at the third.
const KEPT: &str = "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 10\nomit 1\nvault 0 100\nsticks 0 000\nxorold 0 01010100,01010101\nslip39old 0 5 0 1 2/3:0,1,2\nspot place0 w0 share0\nspot place1 share1 xork0.01010101\nspot place2 share2 slipk0.5.0.1\nspot files wallet\n";

/// Invariant: On the chart a kept old Seed XOR part and a kept old SLIP-39 share carry the number Back up gives them, and each place says what it gives whoever finds it alone.
/// Regression: The part was named by a fingerprint Back up never shows, so the person could not tell which sheet to destroy (main f8c207ab9); or a place said nothing of what a finder gets.
/// Owner: app
#[test]
fn a_kept_old_part_has_back_ups_number_and_each_place_says_what_it_gives() {
    let view: TestView = savings_with(&[0]).with_vaults(shelf_of(vec![plan_of(KEPT, &[])]));
    let cx = view.ctx();
    on_the_card(&came(&cx), &cx, |_, chart, _| {
        let nodes = &chart.rows[2];
        let says = |n: usize, part: &str| {
            nodes[n]
                .lines
                .iter()
                .any(|l| l.text.as_str().contains(part))
        };
        assert!(says(1, "Old part 2 "), "the second part");
        assert!(says(2, "Old group 1 share 2 "), "the second share");
        let last = |n: usize| nodes[n].lines.last().expect("a line").text.as_str();
        for place in 0..3 {
            assert_eq!(last(place), EN.plan_nothing, "place {place}");
        }
        let files = nodes.last().expect("the files' node or the software's");
        let given = files.lines.last().expect("a line").text.as_str();
        assert_eq!(given, EN.plan_sees_balance);
    });
}
