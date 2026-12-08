//! The strip and the Samples sheet: a menu opens and closes on its control, Load ticked puts the
//! ticked samples into the session, and Mainnet and a stick in the way refuse them.

use faraday_app_test::{TestView, changed, seen, work};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::{Feature, PracticeSamples, route, session};
use faraday_organisms::{Offered, Shown};
use faraday_port::storage::{StickId, StickInfo, StickMake};
use faraday_port::{Order, Text};
use faraday_present::Present;

use crate::{LOAD, Menu, Msg, Out, Press, Refusal, State, Strip};

/// What Practice takes is the session's to check; the strip is given the set and nothing in it.
static TAKEN: PracticeSamples = PracticeSamples {
    handouts: &[],
    public: &[],
    nodes: &[],
    signer: None,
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

/// Invariant: On Mainnet, where a public sample is never kept, the Samples sheet does not open and Load ticked sends nothing: the press is answered by its one refusal.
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
    assert_eq!(opened.refused.len(), 1);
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

fn stick_in(folder: &str) -> StickInfo {
    StickInfo {
        id: StickId(Text::of(folder)),
        label: Text::of(folder),
        boot: folder == "BOOTSTICK",
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }
}

/// What each stick pill reads and what pressing it sends, in the strip's order.
fn pills_of(view: &TestView, state: &State) -> Vec<(String, Offered<Press>)> {
    view.showing(|v, show| {
        let model = Strip::present(state, v, show);
        model
            .bar
            .sticks
            .iter()
            .map(|b| (b.label.as_str().to_string(), b.offered.clone()))
            .collect()
    })
}

/// Invariant: Every stick folder has a pill, in or out, and pressing one that is out asks the adapter to plug that folder in.
/// Regression: A folder not plugged in has no pill, so a stick can never be attached from the strip.
/// Owner: app
#[test]
fn a_detached_stick_shows_as_a_pill_and_pressing_it_asks_to_attach() {
    let state = State::new();
    let view = practice();
    let pills = pills_of(&view, &state);
    let names: Vec<&str> = pills.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(names, ["Boot stick · out", "Stick 2 · out"]);
    let asked = Press::Stick(StickId(Text::of("STICK-2")));
    assert!(pills[1].1 == Offered::Yes(asked.clone()));
    let sent = press(&mut State::new(), &view, asked);
    assert!(matches!(
        sent.orders.as_slice(),
        [Order::ToggleStick(StickId(t))] if t.as_str() == "STICK-2"
    ));
    // Sticks that are in read so, and a third folder gets its pill.
    let held = practice().with_sticks(vec![stick_in("BOOTSTICK"), stick_in("STICK-3")]);
    let names: Vec<String> = pills_of(&held, &state)
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    assert_eq!(names, ["Boot stick · in", "Stick 2 · out", "Stick 3 · in"]);
}

/// What the bar holds once the frame hosts the aids a page on show hands it (one sample aid, or
/// none): how many aids stand, the first one's short words, and what More sends.
fn hosted(view: &TestView, state: &State, handed: bool) -> (usize, String, Option<Press>) {
    view.showing(|v, show| {
        let mut aids = faraday_present::aids::Aids::new(v);
        if handed {
            aids.offer(
                Shown::plain("Use a sample"),
                Shown::plain("Sample"),
                Offered::Yes(Press::All),
            );
        }
        let h = Strip::present(state, v, show).host(aids, |p| p);
        let short = h
            .bar
            .aids
            .buttons
            .first()
            .map(|a| a.short.as_str().to_string())
            .unwrap_or_default();
        let more = match h.bar.aids.more.as_ref().map(|b| &b.offered) {
            Some(Offered::Yes(p)) => Some(p.clone()),
            _ => None,
        };
        (h.aids(), short, more)
    })
}

/// Invariant: An aid a page hands the frame stands in the strip's bar, after Size beside More, only in the frame it is handed in: with another page on show, handing none, the bar holds none; off Practice the channel hands none.
/// Regression: An aid stays in the strip after its page has gone, so its press reaches a page no longer on show, or an aid shows outside Practice.
/// Owner: app
#[test]
fn a_pages_aid_stands_in_the_strip_only_while_that_page_is_on_show() {
    let state = State::new();
    let (aids, short, more) = hosted(&practice(), &state, true);
    assert_eq!((aids, short.as_str()), (1, "Sample"));
    assert!(more == Some(Press::Menu(Menu::More)), "More opens its menu");
    let (aids, _, _) = hosted(&practice(), &state, false);
    assert_eq!(aids, 0, "another page on show hands none");
    let (aids, _, _) = hosted(&TestView::device(), &state, true);
    assert_eq!(aids, 0, "off Practice the aids are gone");
}

/// Invariant: A press on a scroll arrow moves the row to the offset it carries, and the strip is drawn at that offset.
/// Regression: The arrows press but the row stays where it was, so a narrow window's later controls cannot be reached.
/// Owner: app
#[test]
fn the_strips_scroll_moves_to_the_offset_pressed() {
    let view = practice();
    let mut state = State::new();
    let _ = press(&mut state, &view, Press::Scroll(120));
    assert_eq!(state.scroll(), 120);
    let shown = view.showing(|v, show| Strip::present(&state, v, show).bar.scroll);
    assert_eq!(shown, 120);
}

/// Invariant: A sample master seed is a key of the registry's hex seed form: it is named by that form's name and goes to the session as the seed the form's reader makes of its hex, so each of the 3 of 5's keys loads as its 64 bytes 01…01 to 05…05.
/// Regression: Samples keep a master seed of their own beside the registry, so its key is named apart from the form Add a key types, or reads its hex another way and loads another key or none.
/// Owner: app
#[test]
fn a_sample_master_seed_is_the_hex_seed_form() {
    use faraday_forms::Form;
    use faraday_kernel::session::KeyInput;
    use faraday_samples::types::SampleForm;

    let seeds: Vec<_> = faraday_samples::SAMPLES
        .keys
        .iter()
        .filter(|k| k.form == SampleForm::Form(Form::HexSeed))
        .collect();
    assert_eq!(seeds.len(), 5);
    let s = &faraday_strings::EN;
    for (n, k) in (1u8..).zip(&seeds) {
        assert!(
            crate::labels::key_kind(s, k)
                .as_str()
                .starts_with(Form::HexSeed.name()),
            "{}",
            k.name
        );
        let Some(KeyInput::Seed(seed)) = crate::rows::key_input(k) else {
            panic!("{} loads as a seed", k.name);
        };
        assert_eq!(seed.expose().as_slice(), [n; 64].as_slice());
    }
}
