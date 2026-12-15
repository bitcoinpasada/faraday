//! Home's first actions on the wide layout (`docs/HOME.md` §5, F350 point 10): New wallet,
//! Restore, Spend and Tips stand as pills in the menu pane, the top bar holds the search alone,
//! and each pill opens what it names.

use faraday_home::Press as H;
use faraday_present::SearchPress;

use super::{AppPress, Press, Run, home_press, in_make_a_wallet};

/// The wide windows: the sidebar's smallest and a large one with the guide beside the pair.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 96), (1920, 1080, 160)];

/// The search field's press, drawn in the top bar.
fn search() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Find(
        SearchPress::Focus,
    )))
}

/// Whether the press is one of the session pane's rows.
fn session_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Home(H::Session(_))))
    )
}

/// Invariant: On the wide Home the first actions New wallet, Restore and Tips stand in the menu pane, at the right of the session pane and under the top bar, and the bar holds the search with none of them beside it.
/// Regression: The first actions go on standing in the top bar beside the search on the wide layout, or the menu pane stays blank and Tips has no button.
/// Owner: app
#[test]
fn the_first_actions_stand_in_the_menu_pane_and_not_in_the_bar() {
    for (w, h, dpi) in SIZES {
        let run = Run::start_at(w, h, dpi);
        let hits = run.runtime.hits();
        let field = hits
            .iter()
            .find(|hit| hit.press == search())
            .expect("the search is drawn in the bar");
        let rows_end = hits
            .iter()
            .filter(|hit| session_row(&hit.press))
            .map(|hit| hit.rect.x + hit.rect.w)
            .max()
            .unwrap_or(0);
        for (name, press) in [
            ("New wallet", H::Make),
            ("Restore", H::Restore),
            ("Tips", H::Tips),
        ] {
            let pill = hits
                .iter()
                .find(|hit| hit.press == home_press(press.clone()))
                .unwrap_or_else(|| panic!("{name} is drawn at {w}x{h}"));
            assert!(
                pill.rect.y >= field.rect.y + field.rect.h,
                "{name} stands under the bar at {w}x{h}"
            );
            assert!(
                pill.rect.x >= rows_end,
                "{name} stands right of the session pane at {w}x{h}"
            );
        }
        // The bar's search has nothing beside it where it ends.
        let beside = hits.iter().any(|hit| {
            hit.rect.y < field.rect.y + field.rect.h
                && hit.rect.x >= field.rect.x + field.rect.w
                && matches!(
                    &hit.press,
                    Press::App(AppPress::Device(faraday_device::Press::Home(_)))
                )
        });
        assert!(!beside, "a Home action beside the search at {w}x{h}");
    }
}

/// Invariant: A press on New wallet and on Restore in the menu pane opens that flow, with Home's session pane left as it was.
/// Regression: The moved pills sent their press to nothing, or New wallet began Restore.
/// Owner: app
#[test]
fn new_wallet_and_restore_open_their_flows_from_the_menu_pane() {
    for (w, h, dpi) in SIZES {
        let mut making = Run::start_at(w, h, dpi);
        making.touch(&home_press(H::Make));
        assert!(in_make_a_wallet(&mut making), "New wallet at {w}x{h}");

        let bare = Run::start_at(w, h, dpi);
        let home = bare.page();
        let mut restoring = Run::start_at(w, h, dpi);
        restoring.touch(&home_press(H::Restore));
        assert_ne!(restoring.page(), home, "Restore opens its flow at {w}x{h}");
        assert!(
            !in_make_a_wallet(&mut restoring),
            "Restore is not New wallet at {w}x{h}"
        );
    }
}

/// Invariant: Tips opens the guide at its Tips page, over Home, which stays the page shown; the guide's page holds the Tips sections.
/// Regression: The Tips button opens nothing, or the guide's contents or Home's own page, because the guide has no place for it.
/// Owner: app
#[test]
fn tips_opens_the_guide_at_its_tips_page() {
    for (w, h, dpi) in SIZES {
        let mut run = Run::start_at(w, h, dpi);
        run.watch_text();
        let home = run.page();
        assert!(
            !run.texts().iter().any(|t| t == "Emergency power off"),
            "the page is not shown before the press"
        );
        run.touch(&home_press(H::Tips));
        run.rest();
        assert!(
            run.texts().iter().any(|t| t == "Emergency power off"),
            "the Tips page is shown at {w}x{h}: {:?}",
            run.texts()
        );
        assert_eq!(run.page(), home, "Home stays the page at {w}x{h}");
    }
}

/// Invariant: While something is typed in the search the menu pane holds its results and none of the first actions, and clearing the search brings them back.
/// Regression: The pills drawn over or under the search's results in the menu pane.
/// Owner: app
#[test]
fn a_typed_search_takes_the_menu_pane_from_the_first_actions() {
    let mut run = Run::start_at(1920, 1080, 160);
    assert!(run.draws_where(|p| *p == home_press(H::Tips)));
    run.touch(&search());
    run.typed("wallet");
    run.rest();
    assert!(
        !run.draws_where(|p| *p == home_press(H::Tips)),
        "the pills stand while the results do"
    );
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Find(
                SearchPress::Clear
            )))
        )
    });
    run.rest();
    assert!(
        run.draws_where(|p| *p == home_press(H::Tips)),
        "the pills come back with the page"
    );
}
