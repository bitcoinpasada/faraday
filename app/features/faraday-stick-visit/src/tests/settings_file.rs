//! The settings file's row in In Faraday: drawn with its tick while a choice differs from the
//! boot stick's file, and written to the stick by Write only on the person's tick.

use faraday_app_test::{Seen, TestView, asked, hits_of, seen, with_show};
use faraday_kernel::settings::Settings;
use faraday_kernel::{Ctx, FactsChanged, Feature, Notice, View, route};
use faraday_port::Ask as PortAsk;
use faraday_port::storage::StorageAsk;
use faraday_present::Present as _;
use faraday_text::Text;

use super::{id, stick, write_answered};
use crate::{Msg, Out, Press, State, StickVisit};

/// The settings file's text, as the settings owner writes it.
const TEXT: &str = "faraday-settings 1\nidle_lock_min 5\n";

/// Runs `f` with the view's context, where a choice of the settings differs from the boot
/// stick's file as `differs` says.
fn with_settings<R>(view: &TestView, differs: bool, f: impl FnOnce(&Ctx<'_>) -> R) -> R {
    let settings = Settings {
        differs_from_stick: differs,
        ..Settings::default()
    };
    let base = view.ctx();
    let cx = Ctx {
        view: View {
            settings: &settings,
            ..base.view
        },
        ..base
    };
    f(&cx)
}

/// The presses In Faraday's card draws on a wide panel.
fn drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    let (card, _) = with_show(|show| StickVisit::present(state, &cx.view, show).into_cards());
    hits_of((1400, 3000), |ui| {
        let _ = faraday_organisms::content::draw(&card, ui, (0.0, 0.0, 1400.0));
    })
    .into_iter()
    .map(|h| h.press)
    .collect()
}

/// A press on the visit's page.
fn press(state: &mut State, cx: &Ctx<'_>, p: Press) -> Seen<Msg, Out> {
    seen(route::<StickVisit>(state, Msg::Press(p), cx))
}

/// Whether the parent was asked for the settings file's text.
fn asked_text(s: &Seen<Msg, Out>) -> bool {
    s.outs.iter().any(|o| matches!(o, Out::Settings))
}

/// The write an ask carries: the file's name, whether it replaces, and the bytes.
fn write_of(ask: faraday_kernel::AskFor<Msg>) -> (Text, bool, Vec<u8>) {
    match asked(ask).0 {
        PortAsk::Storage(StorageAsk::Write {
            name,
            replace,
            bytes,
            ..
        }) => (name, replace, bytes.expose().to_vec()),
        _ => panic!("a write to the stick"),
    }
}

/// The visit as a stick "a" arrives, where a choice of the settings differs from the boot stick's
/// file as `cx` has it.
fn arrived(cx: &Ctx<'_>) -> State {
    let mut state = State::new(None);
    let _ = seen(StickVisit::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        cx,
    ));
    state
}

/// The parent gives the settings file's text: what the visit asked of the disk process.
fn given(state: &mut State, cx: &Ctx<'_>) -> Seen<Msg, Out> {
    let text = Msg::Settings(Text::of(TEXT));
    seen(route::<StickVisit>(state, text, cx))
}

/// Invariant: While a choice differs from the boot stick's file, In Faraday draws the settings file's row with its tick, not ticked by the visit; with the row unticked, Write asks for no settings text, and text that no Write asked for writes nothing.
/// Regression: The settings file's row was drawn with no press, so a changed setting could not be written to the stick from Files, where `main` ticked the row and wrote it with Write.
/// Owner: app
#[test]
fn the_settings_row_is_drawn_with_its_tick_and_writes_nothing_unticked() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[])]);
    with_settings(&view, true, |cx| {
        let mut state = arrived(cx);
        assert!(drawn(&state, cx).contains(&Press::Settings));
        assert!(!state.settings_on(&cx.view), "another stick: not ticked");
        assert!(!asked_text(&press(&mut state, cx, Press::Write(id("a")))));
        assert!(given(&mut state, cx).asks.is_empty());
    });
}

/// Invariant: Write with the settings file's row ticked asks the parent for the file's text and writes that text whole over the stick's settings file, once for the one press, and not for a Write that followed with the row unticked; the row is unticked once written and the write's receipt names the file.
/// Regression: The settings file's row was drawn with no press, so a changed setting could not be written to the stick from Files, where `main` ticked the row and wrote it with Write.
/// Owner: app
#[test]
fn write_with_the_settings_row_ticked_writes_the_settings_file() {
    let view = TestView::device().with_sticks(vec![stick("a", false, &[])]);
    with_settings(&view, true, |cx| {
        let mut state = arrived(cx);
        let _ = press(&mut state, cx, Press::Settings);
        assert!(state.settings_on(&cx.view));
        assert!(asked_text(&press(&mut state, cx, Press::Write(id("a")))));
        let mut write = given(&mut state, cx);
        assert_eq!(write.asks.len(), 1);
        assert!(
            given(&mut state, cx).asks.is_empty(),
            "one write for one press"
        );
        let ask = write.asks.remove(0);
        let (name, replace, bytes) = write_of(ask);
        assert_eq!(
            (name.as_str(), replace, bytes.as_slice()),
            (crate::SETTINGS_FILE, true, TEXT.as_bytes())
        );
    });
    with_settings(&view, true, |cx| {
        let mut state = arrived(cx);
        let _ = press(&mut state, cx, Press::Settings);
        assert!(asked_text(&press(&mut state, cx, Press::Write(id("a")))));
        let _ = press(&mut state, cx, Press::Settings);
        assert!(!asked_text(&press(&mut state, cx, Press::Write(id("a")))));
        assert!(
            given(&mut state, cx).asks.is_empty(),
            "the Write that asked was followed by one that did not"
        );
    });
    with_settings(&view, true, |cx| {
        let mut state = arrived(cx);
        let _ = press(&mut state, cx, Press::Settings);
        assert!(asked_text(&press(&mut state, cx, Press::Write(id("a")))));
        let mut write = given(&mut state, cx);
        let wrote = write_answered(write.asks.remove(0));
        let _ = seen(route::<StickVisit>(&mut state, wrote, cx));
        assert!(!state.settings_on(&cx.view), "written, the row is unticked");
        let receipt = state.receipt.as_ref().expect("the write's receipt");
        assert!(
            receipt
                .files
                .iter()
                .any(|f| f.name.as_str() == crate::SETTINGS_FILE && f.failed.is_none())
        );
    });
}

/// Invariant: With no choice differing from the boot stick's file, that stick in, In Faraday draws no settings row, its press ticks nothing and Write asks for no settings text.
/// Regression: A row ticked with no choice differing would have had Write put the stick's own settings back over its settings file.
/// Owner: app
#[test]
fn no_settings_row_where_no_choice_differs() {
    let view = TestView::device().with_sticks(vec![stick("a", true, &[])]);
    with_settings(&view, false, |cx| {
        let mut state = arrived(cx);
        assert!(!drawn(&state, cx).contains(&Press::Settings));
        let _ = press(&mut state, cx, Press::Settings);
        assert!(!state.settings_on(&cx.view));
        assert!(!asked_text(&press(&mut state, cx, Press::Write(id("a")))));
    });
}

/// Invariant: A settings file written over the boot stick's tells the parent the boot stick now holds the settings as they are, so the row stops standing; one written to another stick tells it nothing, and a write that failed tells it nothing.
/// Regression: The settings owner was never told the boot stick held its file once written, so the settings row stood in Files after the write and offered to write the same file again (`main`'s `settings_on_stick_known`).
/// Owner: app
#[test]
fn a_settings_file_written_to_the_boot_stick_ends_its_row() {
    let wrote = |boot: bool, fails: bool| {
        let view = TestView::device().with_sticks(vec![stick("a", boot, &[])]);
        with_settings(&view, true, |cx| {
            let mut state = arrived(cx);
            if !boot {
                let _ = press(&mut state, cx, Press::Settings);
            }
            let _ = press(&mut state, cx, Press::Write(id("a")));
            let mut write = given(&mut state, cx);
            let ask = write.asks.remove(0);
            let msg = if fails {
                let (_, reply) = asked(ask);
                reply(faraday_port::Answer::Storage(
                    faraday_port::storage::StorageAnswer::Written(Err(faraday_port::Failure::Gone)),
                ))
                .0
            } else {
                write_answered(ask)
            };
            seen(route::<StickVisit>(&mut state, msg, cx))
                .outs
                .iter()
                .any(|o| matches!(o, Out::SettingsWritten))
        })
    };
    assert!(wrote(true, false), "the boot stick holds the file now");
    assert!(!wrote(false, false), "another stick says nothing of it");
    assert!(!wrote(true, true), "a write that failed holds nothing");
}

/// Invariant: Where the person has not set the settings file's row, it goes with a Write to the boot stick alone, whichever stick is shown when the press is taken.
/// Regression: The row's default was the shown stick's, so a Write drawn for another stick put the settings file on it.
/// Owner: app
#[test]
fn the_settings_file_goes_of_itself_to_the_boot_stick_alone() {
    let both = vec![stick("a", true, &[]), stick("b", false, &[])];
    let view = TestView::device().with_sticks(both);
    with_settings(&view, true, |cx| {
        let mut state = arrived(cx);
        assert!(!asked_text(&press(&mut state, cx, Press::Write(id("b")))));
        assert!(asked_text(&press(&mut state, cx, Press::Write(id("a")))));
    });
}

/// Invariant: What became of the settings file's write is told though another Write followed it before the answer: the write's receipt names the file and the parent is told the boot stick holds it.
/// Regression: The later Write made the answer stale, so the file was on the stick with no word of it and its row still offered it.
/// Owner: app
#[test]
fn a_settings_write_is_told_though_another_write_followed() {
    let boot = TestView::device().with_sticks(vec![stick("a", true, &[])]);
    with_settings(&boot, true, |cx| {
        let mut state = arrived(cx);
        let _ = press(&mut state, cx, Press::Write(id("a")));
        let mut write = given(&mut state, cx);
        let _ = press(&mut state, cx, Press::Settings);
        let _ = press(&mut state, cx, Press::Write(id("a")));
        let wrote = write_answered(write.asks.remove(0));
        let told = seen(route::<StickVisit>(&mut state, wrote, cx));
        assert!(matches!(told.outs.as_slice(), [Out::SettingsWritten]));
        assert!(state.wrote(crate::SETTINGS_FILE));
    });
}

/// Invariant: On the boot stick the settings file's row is ticked of itself while a choice differs, so Write writes it, and the person's own untick keeps it out.
/// Regression: The visit never ticked the row, so a changed setting was not written to the boot stick unless the person found the row, where `main` ticked it by default there (`visit_settings_on`).
/// Owner: app
#[test]
fn the_settings_row_is_ticked_of_itself_on_the_boot_stick() {
    let boot = TestView::device().with_sticks(vec![stick("a", true, &[])]);
    with_settings(&boot, true, |cx| {
        let mut state = arrived(cx);
        assert!(state.settings_on(&cx.view));
        assert!(asked_text(&press(&mut state, cx, Press::Write(id("a")))));
    });
    with_settings(&boot, true, |cx| {
        let mut state = arrived(cx);
        let _ = press(&mut state, cx, Press::Settings);
        assert!(!state.settings_on(&cx.view), "the person's untick");
        assert!(!asked_text(&press(&mut state, cx, Press::Write(id("a")))));
    });
}
