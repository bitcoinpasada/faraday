//! Bring in the sticks: a checked figure's sheet (`docs/STICK-SETUP.md` §5), opened by a press
//! on the figure and closed by its one press.

use faraday_app_test::{TestView, with_show};
use faraday_kernel::{StepFlow, View};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::storage::StickMake;
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::sticks::{Bound, Confirm, VaultRead};
use crate::{BackupFlow, Own, Press};

/// The stick Bring in the sticks read for the first figure.
fn read() -> Bound {
    Bound {
        label: Text::of("PLACE1"),
        make: StickMake {
            maker: Some(Text::of("Acme")),
            model: Some(Text::of("Flash 16")),
            size: Some(16_000_000_000),
        },
        serial: Some(0x1234_ABCD),
        listing: vec![
            (Text::of("notes.txt"), 2_000),
            (Text::of("vault-1.kdbx"), 9_000),
        ],
        vaults: vec![VaultRead {
            name: Text::of("vault-1.kdbx"),
            len: 9_000,
            sha: [7; 32],
        }],
        free: Some(3_000_000_000),
        at: None,
        confirm: Confirm::Tap,
        picks: Vec::new(),
        declined: Vec::new(),
        boot: false,
    }
}

/// The press each figure's row offers, by slot.
fn figure_presses(f: &BackupFlow, view: &View<'_>) -> Vec<Option<Press>> {
    let mut out = Vec::new();
    with_show(|show| {
        for b in f.card(view, show).0 {
            if let Block::Rows(rows) = b {
                out.extend(rows.into_iter().map(|r| match r.offered {
                    Offered::Yes(FlowPress::Own(p)) => Some(p),
                    _ => None,
                }));
            }
        }
    });
    out
}

/// Each line the sheet holds as "label: value", if a sheet stands.
fn sheet_lines(f: &BackupFlow, view: &View<'_>) -> Option<(Vec<String>, Press)> {
    let mut out = None;
    with_show(|show| {
        out = f.sheet(view, show).map(|sheet| {
            let lines = sheet
                .body
                .0
                .iter()
                .filter_map(|b| match b {
                    Block::Fact { label, value, .. } => {
                        Some(format!("{}: {}", label.as_str(), value.as_str()))
                    }
                    Block::Heading(h) => Some(h.as_str().to_string()),
                    _ => None,
                })
                .collect();
            (lines, sheet.close)
        });
    });
    out
}

/// Invariant: At Bring in the sticks a press on a checked figure opens its sheet, which shows what was read of the stick (its name, maker and model, size, volume serial, free room, files with their sizes and its vaults), and the sheet's Close closes it, changing nothing of the plan or the stick; a figure still waiting opens no sheet.
/// Regression: A checked figure took no press, or its press left the sheet unshown, so a person could not see which stick had been read for a place before the keys were made.
/// Owner: app
#[test]
fn a_checked_figure_opens_its_sheet_and_close_closes_it() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = BackupFlow::new(Kind::Gpg);
    f.step = Step::Sticks;
    f.slots[0].bound = Some(read());
    let presses = figure_presses(&f, &cx.view);
    assert_eq!(presses.first(), Some(&Some(Press::Want(0))));
    assert!(sheet_lines(&f, &cx.view).is_none());
    // A press on the waiting figure opens no sheet: the next stick is for it.
    let _ = f.own(Own::from(Press::Want(1)), &cx);
    assert!(sheet_lines(&f, &cx.view).is_none());
    assert_eq!(f.live.want, Some(1));
    // The checked figure's press opens its sheet.
    let plan = f.plan.clone();
    let _ = f.own(Own::from(Press::Want(0)), &cx);
    let (lines, close) = sheet_lines(&f, &cx.view).expect("the sheet stands");
    for (label, value) in [
        (EN.backup_flow_sheet_name, "PLACE1"),
        (EN.backup_flow_sheet_make, "Acme Flash 16"),
        (EN.backup_flow_sheet_size, "16.0"),
        (EN.backup_flow_sheet_serial, "1234-ABCD"),
        (EN.backup_flow_sheet_free, "3.0"),
        ("notes.txt", "2.0"),
        ("vault-1.kdbx", "9.0"),
        (EN.backup_flow_sheet_vaults, "vault-1.kdbx"),
    ] {
        let want = format!("{label}: {value}");
        assert!(
            lines.iter().any(|l| l.starts_with(&want)),
            "the sheet lacks {want}: {lines:?}"
        );
    }
    assert_eq!(close, Press::SheetClose);
    // Close closes it; the plan and the stick read stay as they were.
    let _ = f.own(Own::from(close), &cx);
    assert!(sheet_lines(&f, &cx.view).is_none());
    assert!(f.plan == plan);
    assert!(f.slots[0].bound == Some(read()));
}

/// Invariant: A checked figure's sheet stands only at Bring in the sticks: once the flow is past that step the sheet is not drawn and the figure takes no press.
/// Regression: The sheet stayed over a later card, where its presses beside it closed nothing the person could see, or a figure there reopened it.
/// Owner: app
#[test]
fn the_sheet_stands_only_at_bring_in_the_sticks() {
    let v = TestView::device();
    let cx = v.ctx();
    let mut f = BackupFlow::new(Kind::Gpg);
    f.step = Step::Sticks;
    f.slots[0].bound = Some(read());
    let _ = f.own(Own::from(Press::Want(0)), &cx);
    assert!(sheet_lines(&f, &cx.view).is_some());
    f.step = Step::Vaults;
    assert!(sheet_lines(&f, &cx.view).is_none());
    assert!(
        !figure_presses(&f, &cx.view)
            .iter()
            .any(|p| matches!(p, Some(Press::Want(_)))),
        "no figure takes a press past Bring in the sticks"
    );
}
