//! Home's first actions on the wide layout (`docs/HOME.md` §5, F350 point 10): New wallet,
//! Restore, Spend and Tips stand as pills in the menu pane, the top bar holds the search alone,
//! and each pill opens what it names.

use faraday_home::Press as H;
use faraday_present::SearchPress;

use super::{AppPress, Press, Run, home_press, in_make_a_wallet};

/// The sidebar's smallest wide window.
const SIZE: (u16, u16, u16) = (1280, 800, 96);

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

/// Invariant: A press on New wallet and on Restore in the menu pane opens that flow, with Home's session pane left as it was.
/// Regression: The moved pills sent their press to nothing, or New wallet began Restore.
/// Owner: app
#[test]
fn new_wallet_and_restore_open_their_flows_from_the_menu_pane() {
    let (w, h, dpi) = SIZE;
    let mut making = Run::start_at(w, h, dpi);
    making.touch(&home_press(H::Make));
    assert!(in_make_a_wallet(&mut making), "New wallet");

    let mut restoring = Run::start_at(w, h, dpi);
    let home = restoring.page();
    restoring.touch(&home_press(H::Restore));
    assert_ne!(restoring.page(), home, "Restore opens its flow");
    assert!(!in_make_a_wallet(&mut restoring), "Restore is not New wallet");
}

/// Invariant: Tips opens the guide at its Tips page, over Home, which stays the page shown; the guide's page holds the Tips sections.
/// Regression: The Tips button opens nothing, or the guide's contents or Home's own page, because the guide has no place for it.
/// Owner: app
#[test]
fn tips_opens_the_guide_at_its_tips_page() {
    let guide = faraday_guide::page_of(include_str!("../../../../../docs/guide/tips.md"));
    let first = guide.sections[0].heading;
    let shown = |run: &Run| run.texts().iter().any(|t| t == first);
    let mut run = Run::start_at(SIZE.0, SIZE.1, SIZE.2);
    run.watch_text();
    let home = run.page();
    assert!(!shown(&run), "the page is not shown before the press");
    run.touch(&home_press(H::Tips));
    run.rest();
    assert!(shown(&run), "the Tips page is shown: {:?}", run.texts());
    assert_eq!(run.page(), home, "Home stays the page");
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
