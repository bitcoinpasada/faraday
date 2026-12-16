//! The navigation around a flow (spec 06 §4.3, §4.5; WORKSPACE §16): a step that must not be left
//! (a key being made) leads nowhere and says why, the tab a flow was opened from stays lit, a
//! press on a tab goes to its flow in progress and cycles flow, menu, flow, and a search or a
//! pill leaves a flow only by a press on it.

#![cfg(test)]

use faraday_create::NewKind;
use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_templates::screen::{Nav, nav_of};

use super::{
    AppPress, KeysPress, Page, Press, Run, create_flow, create_press, has, in_make_a_wallet,
    keys_press, open_keys_page,
};

/// The expanded rail's window, the phone's bar and the medium window's rail.
const SIDEBAR: (u16, u16, u16) = (1366, 768, 96);
const BAR: (u16, u16, u16) = (400, 800, 160);
const RAIL: (u16, u16, u16) = (1024, 600, 170);

fn open(page: faraday_device::Page) -> Press {
    Press::App(AppPress::Open(Page::Device(page)))
}

fn home() -> Press {
    open(faraday_device::Page::Home)
}

fn wallets() -> Press {
    open(faraday_device::Page::WALLETS)
}

fn tools() -> Press {
    open(faraday_device::Page::TOOLS)
}

fn more() -> Press {
    Press::App(AppPress::More)
}

fn on_card(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::KeyGen(p),
    )))
}

/// New key from the Tools catalog, This device chosen and its generator asked for the bytes of
/// the key: the system gives none in the fixtures, so the key stays being made.
fn making_a_key(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Start(0))))
    }));
    run.rest();
    run.touch_where(keys_press(|k| {
        matches!(
            k,
            KeysPress::KeyGen(FlowPress::Own(P::Making(M::Words(12))))
        )
    }));
    let device = Way::Device.index();
    run.touch_where(keys_press(
        |k| matches!(k, KeysPress::KeyGen(FlowPress::Own(P::Making(M::Way(w)))) if *w == device),
    ));
    run.rest();
    let draw = on_card(FlowPress::Own(P::Making(M::Draw)));
    run.scroll_to(&draw);
    run.touch(&draw);
    run.rest();
    run
}

fn says_why(run: &Run) -> bool {
    run.texts().iter().any(|t| t == EN.flow_refused_running)
}

/// Invariant: While a key is being made nothing on the bar, the rail or the sidebar leads away: a press on a destination changes nothing and the foot says to wait, on the sidebar, the rail and the phone's bar alike.
/// Regression: The destinations took the press, so a person walked away from a key half made and its generator's answer found no page.
/// Owner: app
#[test]
fn a_key_being_made_leads_nowhere_and_says_why() {
    for size in [SIDEBAR, RAIL, BAR] {
        let mut run = making_a_key(size);
        let here = run.page();
        assert!(!says_why(&run), "nothing was refused yet at {size:?}");
        for to in [home(), wallets(), tools()] {
            if !has(&run, &to) {
                continue;
            }
            run.touch(&to);
            run.rest();
            assert_eq!(run.page(), here, "the press led away at {size:?}");
            assert!(says_why(&run), "the press said nothing at {size:?}");
        }
    }
}

/// Invariant: While a key is being made the top app bar has no ⋮ and Escape, the hardware Back and the bar's Back lead nowhere and say to wait; before the key is asked for, the same bar has its ⋮.
/// Regression: The ⋮ stood over the step with Settings in it, and Escape left the page.
/// Owner: app
#[test]
fn a_key_being_made_has_no_menu_and_no_way_back() {
    let mut run = Run::start_at(BAR.0, BAR.1, BAR.2);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    assert!(
        has(&run, &more()),
        "the bar has its ⋮ before the key is made"
    );

    let mut run = making_a_key(BAR);
    let here = run.page();
    assert!(!has(&run, &more()), "no ⋮ over a key being made");
    for input in [Input::Back, Input::Key(Key::Escape)] {
        run.input(input);
        assert_eq!(run.page(), here, "the way back led away");
        assert!(says_why(&run), "the way back said nothing");
    }
    let back = on_card(FlowPress::Back);
    if has(&run, &back) {
        run.touch(&back);
        run.rest();
        assert_eq!(run.page(), here, "the bar's Back led away");
    }
}

/// Invariant: The step that must not be left holds only while the key is being made: on New key's first card the destinations lead away as ever.
/// Regression: Every New key page refused the navigation, so a key not begun could not be left.
/// Owner: app
#[test]
fn the_destinations_lead_away_before_the_key_is_asked_for() {
    let mut run = Run::start_at(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    let here = run.page();
    run.touch(&home());
    run.rest();
    assert_ne!(run.page(), here, "Home was left for");
    assert!(!says_why(&run));
}

/// The destinations' labels drawn in the colour of a lit one: the labels whose colour is not the
/// one most of them are drawn in.
fn lit(run: &Run) -> Vec<String> {
    let mut seen: Vec<(String, String)> = Vec::new();
    for p in [
        home(),
        open(faraday_device::Page::CHECK),
        wallets(),
        open(faraday_device::Page::FILES),
        Press::App(AppPress::Open(Page::Vaults(faraday_vaults::Page::Vaults))),
        tools(),
    ] {
        let Some(hit) = run.runtime.hits().iter().find(|h| h.press == p) else {
            continue;
        };
        let r = hit.rect;
        let found = faraday_app_test::ink_colours_in(run.runtime.seen().ink, (r.x, r.y, r.w, r.h));
        // The label: a count's badge on the destination is not.
        seen.extend(
            found
                .into_iter()
                .find(|(t, _)| t.chars().any(char::is_alphabetic)),
        );
    }
    let common = seen
        .iter()
        .map(|(_, c)| c)
        .max_by_key(|c| seen.iter().filter(|(_, d)| d == *c).count())
        .cloned()
        .unwrap_or_default();
    seen.into_iter()
        .filter(|(_, c)| *c != common)
        .map(|(t, _)| t)
        .collect()
}

/// A tool's tile on Tools, pressed from the Tools destination.
fn tool_from_tools(run: &mut Run, tool: faraday_kernel::Tool) {
    run.touch(&tools());
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(tool),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
}

/// Invariant: A tool opened from Tools keeps Tools lit on the expanded rail, whichever area holds it (New key is the keys area's, Explore the wallets'), and Make a new wallet opened from Home lights Wallets, its own.
/// Regression: New key and Explore lit nothing or Wallets while the person was working from Tools.
/// Owner: app
#[test]
fn a_flow_keeps_the_tab_it_was_opened_from_lit() {
    assert_eq!(nav_of(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2, 1.0), Nav::Sidebar);
    for tool in [faraday_kernel::Tool::NewKey, faraday_kernel::Tool::Explore] {
        let mut run = Run::start_at(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
        run.watch_text();
        tool_from_tools(&mut run, tool);
        assert_eq!(lit(&run), vec!["Tools".to_string()], "{tool:?}");
    }
    let mut run = Run::start_at(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    assert_eq!(lit(&run), vec!["Wallets".to_string()]);
    // Add a key opened from the Wallets page has no tab of its own: it keeps Wallets lit.
    let mut run = Run::start_at(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
    run.watch_text();
    run.touch(&wallets());
    let add_key = Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Wallets(faraday_wallets::Press::AddKey),
    )));
    run.scroll_to(&add_key);
    run.touch(&add_key);
    run.rest();
    assert_ne!(run.page().0, "faraday-wallets", "the Wallets page was left");
    assert_eq!(lit(&run), vec!["Wallets".to_string()]);
}

/// Make a new wallet begun by Home's tile with its kind chosen: the flow is in progress.
pub(super) fn begin_a_wallet(run: &mut Run) {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    for p in [
        faraday_create::Press::Vault(faraday_present::vault_first::VaultPress::No),
        faraday_create::Press::Kind(NewKind::NativeSegwit.index()),
    ] {
        let press = create_press(p);
        run.scroll_to(&press);
        run.touch(&press);
        run.rest();
    }
    assert!(in_make_a_wallet(run), "Make a new wallet is open");
}

/// Invariant: A press on Wallets goes to the flow in progress there; pressed on the flow it opens the tab's menu with the flow kept, and pressed once more it returns to the flow.
/// Regression: The tab always opened its menu, so a flow left for another page was found only by Home's tile.
/// Owner: app
#[test]
fn the_tabs_press_cycles_flow_menu_flow() {
    let mut run = Run::start_at(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
    run.watch_text();
    begin_a_wallet(&mut run);
    run.touch(&home());
    run.rest();
    assert!(!in_make_a_wallet(&mut run), "Home is shown");
    run.touch(&wallets());
    run.rest();
    assert!(in_make_a_wallet(&mut run), "the tab goes to its flow");
    assert_eq!(lit(&run), vec!["Wallets".to_string()]);
    run.touch(&wallets());
    run.rest();
    assert!(
        !in_make_a_wallet(&mut run),
        "pressed on the flow it opens the menu"
    );
    run.touch(&wallets());
    run.rest();
    assert!(in_make_a_wallet(&mut run), "pressed once more it returns");
}

/// Invariant: With no flow in progress a press on Wallets opens its menu, and a flow cancelled is no longer returned to.
/// Regression: The tab kept returning to a flow that was gone.
/// Owner: app
#[test]
fn a_tab_with_no_flow_in_progress_opens_its_menu() {
    let mut run = Run::start_at(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
    run.watch_text();
    begin_a_wallet(&mut run);
    run.touch(&home());
    run.rest();
    run.touch(&wallets());
    run.rest();
    run.touch(&create_flow(FlowPress::Cancel));
    run.rest();
    if has(&run, &create_flow(FlowPress::CancelSure)) {
        run.touch(&create_flow(FlowPress::CancelSure));
        run.rest();
    }
    run.touch(&home());
    run.rest();
    run.touch(&wallets());
    run.rest();
    assert!(!in_make_a_wallet(&mut run), "nothing is in progress");
}

/// Invariant: Typing a search while a flow is in progress leaves the flow standing, and only a press on a pill or a result goes back to it.
/// Regression: Typing on Home went to the flow or dropped it.
/// Owner: app
#[test]
fn a_search_or_a_pill_leaves_a_flow_only_by_a_press_on_it() {
    let mut run = Run::start_at(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
    run.watch_text();
    begin_a_wallet(&mut run);
    run.touch(&home());
    run.rest();
    for c in "wal".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    assert!(
        !in_make_a_wallet(&mut run),
        "typing leaves the page it is on"
    );
    run.touch(&wallets());
    run.rest();
    assert!(
        in_make_a_wallet(&mut run),
        "the flow stood in progress through the typing"
    );
    run.touch(&home());
    run.rest();
    // The typed search holds the menu pane with its results; clearing it brings the pills back.
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Find(
                faraday_present::SearchPress::Clear
            )))
        )
    });
    run.rest();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    assert!(in_make_a_wallet(&mut run), "the pill goes back to the flow");
}
