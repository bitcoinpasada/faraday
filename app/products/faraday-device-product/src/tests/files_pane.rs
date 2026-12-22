//! Files' left pane is the session pane in its Files mode: it stands where Check's session pane
//! stands, holds In Faraday, and a press on a row of it is the row's own. Read from the picture
//! the page drew and run by presses on what it drew.

use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Scripted;
use faraday_port::storage::{BootMedium, StickId};
use faraday_port::values::Point;
use faraday_strings::EN;
use faraday_text::Text;

use super::pane_shape::{pane_round, session_pane};
use super::{Kit, ORDINARY, Press, Run, files_press, files_press_visit, go_to, with_typed_at};

/// The sizes the wide layout is read at.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (1920, 1080, 160)];

/// The product with a stick in and a file on it, on Files at `size`; the file is copied into the
/// Inbox and the stick taken out, so In Faraday holds the file with its row.
fn with_a_file_in_faraday(kit: &Kit, size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_kit(&kit.0, size.0, size.1, size.2);
    run.paint();
    run.watch_text();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy(_))
    }));
    run.rest();
    run.fixtures
        .input(&[Scripted::Stick(StickId(Text::of("stick")), false)]);
    run.rest();
    run
}

/// The row of the file In Faraday holds, from its left edge out to its ⋮'s end: what it and its
/// ⋮ press, its menu or the menu's first offer.
fn file_row(run: &Run) -> (i32, i32, i32, i32) {
    let hits = run.runtime.hits();
    let parts = || {
        hits.iter()
            .filter(|h| {
                files_press(|f| matches!(f, FilesPress::Menu(_) | FilesPress::Offer(_)))(&h.press)
            })
            .map(|h| h.rect)
    };
    let row = parts()
        .min_by_key(|r| r.x)
        .expect("In Faraday draws the file's row");
    let right = parts().map(|r| r.right()).max().unwrap_or(row.right());
    (row.x, row.y, right, row.y + row.h)
}

/// Invariant: On Files at 1280 by 800 and at 1920 by 1080, In Faraday stands in the session pane's place, the pane's left, right, top and bottom the same as on Check, and the file's row stands inside it with On the stick in the menu pane to its right; the same while the boot-medium line shows, which stands in the menu pane and moves nothing of the session pane.
/// Regression: Files drew In Faraday as a pane of its own, outside the session pane's container, so the left pane did not move or fade with the session pane of every other page; then the boot-medium line stood across both panes and pushed the session pane down while it showed.
/// Owner: app
#[test]
fn in_faraday_stands_where_the_session_pane_stands_on_check() {
    for size in SIZES {
        let mut check = with_typed_at(size, ORDINARY);
        check.paint();
        go_to(
            &mut check,
            faraday_device::Page::CHECK,
            faraday_home::Place::Check,
        );
        check.rest();
        let on_check = session_pane(&check);

        let kit = Kit::with_a_psbt();
        for line in [false, true] {
            let mut run = with_a_file_in_faraday(&kit, size);
            run.paint();
            if line {
                run.fixtures.input(&[Scripted::BootMedium(BootMedium::Two)]);
                run.settle();
                run.rest();
                assert!(
                    run.texts().iter().any(|t| t.contains(EN.files_boot_two)),
                    "{size:?}: the boot-medium line shows"
                );
            }
            let (x, y, right, bottom) = file_row(&run);
            let probe = Point {
                x: x - 2,
                y: (y + bottom) / 2,
            };
            let on_files = pane_round(&run, probe, right + 2);
            assert_eq!(
                on_files, on_check,
                "{size:?}, line {line}: In Faraday stands where Check's session pane does"
            );
            let (_, pane_right, _, _) = on_files;
            let stick_card = run
                .runtime
                .hits()
                .iter()
                .filter(|h| matches!(h.press, Press::App(_)) && h.rect.x > pane_right)
                .count();
            assert!(
                stick_card > 0,
                "{size:?}, line {line}: On the stick stands in the menu pane"
            );
        }
    }
}

/// Invariant: A press on a file's row in In Faraday's pane, drawn at the session pane's place on a wide window, opens the file's menu and its Decode opens the Decode page on the file.
/// Regression: The rows of Files' left pane were declared and drawn by the page, so moving them into the session pane's container could drop their presses.
/// Owner: app
#[test]
fn a_press_on_a_file_row_in_the_session_pane_opens_its_menu() {
    for size in SIZES {
        let kit = Kit::with_a_psbt();
        let mut run = with_a_file_in_faraday(&kit, size);
        run.paint();
        let (_, pane_right, _, _) = {
            let (x, y, right, bottom) = file_row(&run);
            pane_round(
                &run,
                Point {
                    x: x - 2,
                    y: (y + bottom) / 2,
                },
                right + 2,
            )
        };
        let (x, _, right, _) = file_row(&run);
        assert!(
            right <= pane_right && x > 0,
            "{size:?}: the row is in the pane"
        );
        run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
        run.touch_where(files_press(|f| {
            matches!(f, FilesPress::Offer(Offer::Decode(_)))
        }));
        run.rest();
        let decode = faraday_device::anchor(faraday_device::Page::Signing(
            faraday_signing_area::Page::Decode,
        ));
        assert_eq!(
            run.page(),
            (decode.scope, decode.n),
            "{size:?}: Decode is open"
        );
        assert!(
            run.texts().iter().any(|t| t.contains("spend.psbt")),
            "{size:?}: Decode took the file: {:?}",
            run.texts()
        );
    }
}
