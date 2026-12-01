//! The strip and the Samples sheet: a menu opens and closes on its control, Load ticked puts the
//! ticked samples into the session, and Mainnet and a stick in the way refuse them.

use faraday_app_test::{TestView, changed, seen, work};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{Feature, PracticeSamples, route, session};
use faraday_port::Order;

use crate::{LOAD, Menu, Msg, Out, Press, Refusal, State, Strip};

/// What Practice takes is the session's to check; the strip is given the set and nothing in it.
static TAKEN: PracticeSamples = PracticeSamples {
    handouts: &[],
    public: &[],
    nodes: &[],
};

fn practice() -> TestView {
    TestView::demo().with_samples(&TAKEN).with_selftest_passed()
}

fn press(state: &mut State, view: &TestView, p: Press) -> faraday_app_test::Seen<Msg, Out> {
    seen(route::<Strip>(state, Msg::Press(p), &view.ctx()))
}

/// Invariant: A press on a menu's control opens the menu, a second press on the same control closes it, and the Samples sheet lists the wallets and keys with every wallet not yet loaded ticked.
/// Regression: Pressing Samples again leaves its sheet open, or opens it with no rows to tick.
/// Owner: app
#[test]
fn a_menu_opens_and_its_control_closes_it() {
    let view = practice();
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    assert_eq!(state.menu(), Some(Menu::Samples));
    assert!(state.any_ticked());
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    assert_eq!(state.menu(), None);
    let _ = press(&mut state, &view, Press::Menu(Menu::Size));
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    assert_eq!(state.menu(), Some(Menu::Samples));
}

/// Invariant: A preview size chosen closes the menu and orders the window to that size, and the window itself orders none.
/// Regression: Choosing a size changes the strip but not the preview, or leaves the menu open over the page.
/// Owner: app
#[test]
fn a_size_is_ordered_and_closes_its_menu() {
    let view = practice();
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::Menu(Menu::Size));
    let sized = press(
        &mut state,
        &view,
        Press::Size(Some(faraday_organisms_online::PREVIEW_SIZES[1])),
    );
    assert_eq!(state.menu(), None);
    let want = faraday_organisms_online::PREVIEW_SIZES[1];
    assert!(matches!(
        sized.orders.as_slice(),
        [Order::PreviewSize(Some(got))] if *got == want
    ));
    let window = press(&mut state, &view, Press::Size(None));
    assert!(matches!(
        window.orders.as_slice(),
        [Order::PreviewSize(None)]
    ));
}

/// Invariant: Load ticked reads the ticked wallets in a job, then sends each wallet read to the session as a kept wallet and each sample key it needs as a key, and nothing else.
/// Regression: Load ticked sends nothing, or sends a wallet the job did not read, or a key twice.
/// Owner: app
#[test]
fn load_ticked_sends_the_wallets_and_their_keys_to_the_session() {
    let view = practice();
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    let started = press(&mut state, &view, Press::Load);
    assert_eq!(state.menu(), None);
    let mut jobs = started.jobs;
    assert_eq!(jobs.len(), 1);
    let job = jobs.remove(0);
    let (kind, read) = work(job);
    assert_eq!(kind, LOAD);
    let Msg::Read(wallets) = &read else {
        unreachable!("the job ends in the wallets read");
    };
    let read_ok = wallets.iter().filter(|(_, p)| p.is_some()).count();
    assert!(read_ok > 0);
    let sent = seen(Strip::update(&mut state, read, &view.ctx()));
    assert!(sent.notes.is_empty());
    let mut kept = 0;
    let mut keys = 0;
    for change in sent.changes {
        match changed(change).0 {
            AnyChange::Session(session::Change::AddKept(_)) => kept += 1,
            AnyChange::Session(session::Change::AddKey(_)) => keys += 1,
            _ => unreachable!("Load sends only wallets and keys"),
        }
    }
    assert_eq!(kept, read_ok);
    assert!(keys > 0);
}

/// Invariant: On Mainnet, where a public sample is never kept, the Samples sheet does not open and Load ticked sends nothing: the press is answered by the one note.
/// Regression: A Mainnet session loads a published sample, whose coins anyone can take.
/// Owner: app
#[test]
fn a_sample_is_refused_on_mainnet() {
    let view = TestView::device_on(faraday_bip::keys::Network::Mainnet)
        .with_samples(&TAKEN)
        .with_selftest_passed();
    let mut state = State::new();
    let opened = press(&mut state, &view, Press::Menu(Menu::Samples));
    assert_eq!(state.menu(), None);
    assert_eq!(opened.notes.len(), 1);
    let loaded = press(&mut state, &view, Press::Load);
    assert!(loaded.jobs.is_empty() && loaded.changes.is_empty());
    assert_eq!(
        Strip::refuses(&state, &Msg::Press(Press::Load), &view.ctx().view),
        Some(Refusal::NotPractice)
    );
}

/// Invariant: Load ticked is refused while a stick is in, while nothing is ticked and while it already runs, each with its own refusal and no job.
/// Regression: Load ticked starts with a stick attached, or a second load starts over the first.
/// Owner: app
#[test]
fn load_is_refused_with_a_stick_in_nothing_ticked_or_a_load_running() {
    let view = practice();
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::Menu(Menu::Samples));
    let _ = press(&mut state, &view, Press::All);
    assert!(!state.any_ticked());
    let refuse = |view: &TestView, state: &State| {
        Strip::refuses(state, &Msg::Press(Press::Load), &view.ctx().view)
    };
    assert_eq!(refuse(&view, &state), Some(Refusal::NoneTicked));
    let _ = press(&mut state, &view, Press::All);
    assert_eq!(refuse(&view, &state), None);
    let stuck = practice().with_stick_attached();
    assert!(matches!(refuse(&stuck, &state), Some(Refusal::Stick(_))));
    let busy = practice().with_running(LOAD);
    assert_eq!(refuse(&busy, &state), Some(Refusal::Busy));
    assert!(press(&mut state, &stuck, Press::Load).jobs.is_empty());
}
