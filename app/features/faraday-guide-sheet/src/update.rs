use faraday_guide::glossary;
use faraday_kernel::Never;
use faraday_kernel::{Carried, Ctx, Effects, Feature, FrameSheet, View, ViewOrder};

use crate::{FIND, GuideSheet, Msg, Out, Place, Press, SCROLL, State, TARGET};

type Fx = Effects<Msg, Out>;

/// The text scrolls to the top, and to the section the guide was sent to, where it has one.
fn goto(state: &State) -> Fx {
    let fx = Effects::none().view(ViewOrder::Top(SCROLL));
    if state.to().is_some() {
        fx.view(ViewOrder::Reveal(TARGET))
    } else {
        fx
    }
}

fn top() -> Fx {
    Effects::none().view(ViewOrder::Top(SCROLL))
}

/// Keeps the guide where the window and the page put it (`main`'s `guide_place`): the sheet
/// becomes the pane once the window holds one, the pane the sheet once it does not, and the
/// pane follows the page. The parent sends a follow only while no other sheet is over the page.
fn placed(state: &mut State, place: &Place) -> Fx {
    state.place(place);
    let key = place.key.as_str();
    let mut fx = Effects::none();
    if state.drop_how_if_gone() {
        fx = top();
    }
    let room = place.room;
    if state.pane_open() {
        if room.strip() {
            state.move_to_strip(key);
            return fx.and(top());
        }
        if !room.wide() {
            state.move_to_sheet();
            return fx.and(top()).out(Out::Front(Some(FrameSheet::Guide)));
        }
        if room.place_free && state.follow(key) {
            return fx.and(goto(state));
        }
    } else if state.strip_open() {
        // The strip follows the window: the pane where one fits now, the sheet where the window
        // has none and no strip, else the page the strip names.
        if room.pane() {
            let was_sheet = state.sheet();
            state.move_to_pane(key);
            return if was_sheet {
                fx.and(top()).out(Out::Front(None))
            } else {
                fx.and(top())
            };
        }
        if !room.strip() {
            let was_sheet = state.sheet();
            state.move_to_sheet();
            return if was_sheet {
                fx
            } else {
                fx.and(top()).out(Out::Front(Some(FrameSheet::Guide)))
            };
        }
        if state.follow(key) {
            return fx.and(goto(state));
        }
    } else if state.sheet() && room.pane() {
        state.move_to_pane(key);
        return fx.out(Out::Front(None));
    }
    fx
}

/// The guide opens at `at` as the sheet, which becomes the pane where the window holds one;
/// the pane open and shown is put away instead.
fn open(state: &mut State, place: &Place, at: Option<&str>) -> Fx {
    state.place(place);
    if state.pane_shown() || state.strip_shown() {
        state.close_pane();
        state.close_strip();
        return Effects::none();
    }
    state.open_at(at.unwrap_or(place.key.as_str()));
    let fx = goto(state);
    if place.room.pane() {
        state.move_to_pane(place.key.as_str());
        fx
    } else if place.room.strip() {
        state.open_strip(at.unwrap_or(place.key.as_str()));
        state.follow_from(place.key.as_str());
        fx
    } else {
        fx.out(Out::Front(Some(FrameSheet::Guide)))
    }
}

fn close(state: &mut State) -> Fx {
    let was_sheet = state.sheet();
    state.close_sheet();
    state.close_pane();
    if was_sheet {
        Effects::none().out(Out::Front(None))
    } else {
        Effects::none()
    }
}

fn at(state: &mut State, place: &Place, key: &'static str) -> Fx {
    if state.open() {
        state.place(place);
        state.show_word(key);
        goto(state)
    } else {
        open(state, place, Some(key))
    }
}

fn word(state: &mut State, place: &Place, i: u32) -> Fx {
    let Some(w) = glossary().get(i as usize) else {
        return Effects::none();
    };
    if state.open() {
        state.place(place);
        state.show_word(w.key);
        goto(state)
    } else {
        open(state, place, Some(w.key))
    }
}

impl Feature for GuideSheet {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Fx) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, _cx: &Ctx<'_>) -> Fx {
        match msg {
            Msg::Open(place) => open(state, &place, None),
            Msg::OpenWord(place, i) => word(state, &place, i),
            Msg::OpenAt(place, key) => at(state, &place, key),
            Msg::Follow(place) if state.open() => placed(state, &place),
            Msg::Follow(_) => Effects::none(),
            Msg::Press(Press::TabGuide) => {
                state.tab_guide();
                goto(state)
            }
            Msg::Press(Press::TabHow) => {
                state.tab_how();
                top()
            }
            Msg::Press(Press::Contents | Press::ClearFind) => {
                state.show_contents();
                top()
            }
            Msg::Press(Press::Here) => {
                state.show_here();
                goto(state)
            }
            Msg::Press(Press::Page(n)) => {
                if state.show_page(n) {
                    goto(state)
                } else {
                    Effects::none()
                }
            }
            Msg::Press(Press::Word(i)) => match glossary().get(i as usize) {
                Some(w) => {
                    state.show_word(w.key);
                    goto(state)
                }
                None => Effects::none(),
            },
            Msg::Press(Press::Focus) => {
                state.set_find_focus(true);
                if state.sheet() {
                    return Effects::none();
                }
                // Beside a page the ring goes to Find; a press on a field of the page takes the
                // typing back.
                Effects::none().view(ViewOrder::Focus(FIND))
            }
            // The keys Find takes became messages of their own (`Msg::from`).
            Msg::Press(Press::FindKey(_)) => Effects::none(),
            Msg::Press(Press::Close) => close(state),
            Msg::Press(Press::Open(opens)) => open(state, &opens.place(), None),
            Msg::Press(Press::Expand) => {
                state.expand();
                Effects::none().out(Out::Front(Some(FrameSheet::Guide)))
            }
            Msg::Press(Press::Dismiss) => {
                let was_sheet = state.sheet();
                state.close_strip();
                state.close_sheet();
                if was_sheet {
                    Effects::none().out(Out::Front(None))
                } else {
                    Effects::none()
                }
            }
            Msg::Typed(c) => {
                if state.open() && state.contents() {
                    state.set_find_focus(true);
                    state.type_char(c);
                }
                Effects::none()
            }
            Msg::Erase => {
                if state.open() && state.contents() {
                    state.erase();
                }
                Effects::none()
            }
            Msg::Escape => {
                if state.open() && state.contents() && !state.find().is_empty() {
                    state.clear_find();
                } else if state.pane_open() && !state.sheet() {
                    state.close_pane();
                } else if state.strip_shown() {
                    state.close_strip();
                }
                Effects::none()
            }
            Msg::Cancel => {
                if state.open() && state.step_back() {
                    return goto(state);
                }
                close(state)
            }
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}

#[cfg(test)]
mod tests {
    use faraday_app_test::{TestView, seen};
    use faraday_kernel::route;
    use faraday_text::Text;

    use faraday_guide::{glossary, guide_groups};

    use super::*;
    use crate::Room;

    fn place(key: &str, room: Room) -> Place {
        Place {
            key: Text::of(key),
            how_screen: None,
            how_step: None,
            release: Text::default(),
            room,
        }
    }

    const SMALL: Room = Room {
        extra_large: false,
        compact: false,
        held: false,
        place_free: true,
        narrow: false,
    };
    const WIDE: Room = Room {
        extra_large: true,
        ..SMALL
    };

    fn run(state: &mut State, msg: Msg) -> faraday_app_test::Seen<Msg, Out> {
        let view = TestView::device();
        seen(route::<GuideSheet>(state, msg, &view.ctx()))
    }

    fn sheet_up(out: &[Out]) -> bool {
        matches!(out, [Out::Front(Some(FrameSheet::Guide))])
    }

    /// The page on show's place, where it is a page and not the contents.
    fn shown(state: &State) -> Option<&str> {
        state.shown_page().map(|p| p.place.as_str())
    }

    /// Invariant: Escape empties a Find with something in it before it puts the guide away.
    /// Regression: Escape puts the guide away with what was typed in Find.
    /// Owner: app
    #[test]
    fn escape_empties_find_before_it_puts_the_guide_away() {
        let mut state = State::new();
        run(&mut state, Msg::Open(place("nowhere", WIDE)));
        assert!(state.contents() && state.pane_shown());
        run(&mut state, Msg::Typed('a'));
        run(&mut state, Msg::Escape);
        assert!(state.find().is_empty());
        assert!(state.open());
        run(&mut state, Msg::Escape);
        assert!(!state.open());
    }

    /// Invariant: Cancel inside the guide goes back a step, from a page picked in the contents to the contents, from the contents and from a word's definition to the place's page, and closes only from there.
    /// Regression: Cancel closes the guide from a page or a word opened inside it, goes to the contents from a word, or never closes it.
    /// Owner: app
    #[test]
    fn cancel_steps_back_before_it_closes() {
        let mut state = State::new();
        run(&mut state, Msg::Open(place("home", SMALL)));
        run(&mut state, Msg::Press(Press::Contents));
        let other = guide_groups()
            .iter()
            .flat_map(|g| g.pages.iter())
            .position(|p| p.place != "home")
            .expect("a second page");
        let n = u32::try_from(other).expect("a short guide");
        run(&mut state, Msg::Press(Press::Page(n)));
        assert_ne!(shown(&state), Some("home"));
        run(&mut state, Msg::Cancel);
        assert!(state.contents(), "back to the contents");
        run(&mut state, Msg::Cancel);
        assert_eq!(shown(&state), Some("home"));

        let word = glossary()
            .iter()
            .position(|w| !w.key.starts_with("home"))
            .expect("a word");
        run(
            &mut state,
            Msg::Press(Press::Word(u32::try_from(word).expect("a short glossary"))),
        );
        assert_ne!(shown(&state), Some("home"));
        run(&mut state, Msg::Cancel);
        assert!(!state.contents() && shown(&state) == Some("home"));

        let out = run(&mut state, Msg::Cancel).outs;
        assert!(matches!(out.as_slice(), [Out::Front(None)]));
        assert!(!state.open());
    }

    /// Invariant: The side pane opens only on an extra-large window that is not compact or held and whose place is free; anywhere else the guide is the sheet.
    /// Regression: The pane opens on a window too small, held, or with its place taken by another pane.
    /// Owner: app
    #[test]
    fn the_pane_opens_only_where_the_window_and_the_place_hold_it() {
        for room in [
            SMALL,
            Room {
                compact: true,
                ..WIDE
            },
            Room { held: true, ..WIDE },
            Room {
                place_free: false,
                ..WIDE
            },
        ] {
            let mut state = State::new();
            let out = run(&mut state, Msg::Open(place("home", room))).outs;
            assert!(sheet_up(&out), "{room:?}");
            assert!(!state.pane_shown());
        }
        let mut state = State::new();
        let out = run(&mut state, Msg::Open(place("home", WIDE))).outs;
        assert!(out.is_empty());
        assert!(state.pane_shown());
    }

    /// Invariant: The Guide button puts a shown pane away, and Escape does the same.
    /// Regression: Guide opens a second guide over the pane, or Escape leaves the pane up.
    /// Owner: app
    #[test]
    fn the_button_and_escape_put_the_pane_away() {
        let mut state = State::new();
        run(&mut state, Msg::Open(place("home", WIDE)));
        run(&mut state, Msg::Open(place("home", WIDE)));
        assert!(!state.open());
        run(&mut state, Msg::Open(place("home", WIDE)));
        run(&mut state, Msg::Escape);
        assert!(!state.open());
    }

    /// Invariant: An open guide moves to where the window now holds it, the pane, the sheet or the strip, telling the frame when its sheet comes or goes.
    /// Regression: A window made wider or narrower leaves the guide where it no longer fits, or its sheet stays up with the pane beside the page.
    /// Owner: app
    #[test]
    fn a_window_that_changes_moves_the_open_guide() {
        const NARROW: Room = Room {
            narrow: true,
            ..SMALL
        };
        let mut state = State::new();
        run(&mut state, Msg::Open(place("home", SMALL)));
        let follow = |state: &mut State, room| run(state, Msg::Follow(place("home", room))).outs;
        // Sheet to pane, pane to sheet, sheet to pane again.
        let out = follow(&mut state, WIDE);
        assert!(matches!(out.as_slice(), [Out::Front(None)]));
        assert!(state.pane_shown() && !state.sheet());
        assert!(sheet_up(&follow(&mut state, SMALL)));
        assert!(state.sheet() && !state.pane_open());
        follow(&mut state, WIDE);
        // Pane to strip, strip to pane, strip to sheet.
        assert!(follow(&mut state, NARROW).is_empty());
        assert!(state.strip_shown() && !state.pane_open());
        assert!(follow(&mut state, WIDE).is_empty());
        assert!(state.pane_shown() && !state.strip_open());
        follow(&mut state, NARROW);
        assert!(sheet_up(&follow(&mut state, SMALL)));
        assert!(state.sheet() && !state.strip_open());
    }

    /// Invariant: On a wide-layout window too narrow for the pane the guide opens as the strip with no frame sheet, the strip opens the sheet, Escape leaves the sheet's page alone, Done returns to the strip, and its close puts the guide away; Escape and the ? put the strip away too.
    /// Regression: The guide opening as a sheet nothing can bring back to a strip, or a strip that stays after its close.
    /// Owner: app
    #[test]
    fn a_narrow_wide_window_holds_the_guide_as_the_strip() {
        const NARROW: Room = Room {
            narrow: true,
            ..SMALL
        };
        let mut state = State::new();
        let out = run(&mut state, Msg::Open(place("home", NARROW))).outs;
        assert!(out.is_empty());
        assert!(state.strip_shown() && !state.sheet());
        let out = run(&mut state, Msg::Press(Press::Expand)).outs;
        assert!(sheet_up(&out));
        assert!(state.sheet() && !state.strip_shown());
        run(&mut state, Msg::Escape);
        assert!(
            state.sheet() && state.strip_open(),
            "the sheet takes Escape itself"
        );
        run(&mut state, Msg::Press(Press::Close));
        assert!(state.strip_shown(), "Done returns to the strip");
        run(&mut state, Msg::Press(Press::Dismiss));
        assert!(!state.open());
        run(&mut state, Msg::Open(place("home", NARROW)));
        run(&mut state, Msg::Open(place("home", NARROW)));
        assert!(!state.open(), "the ? puts the strip away");
        run(&mut state, Msg::Open(place("home", NARROW)));
        run(&mut state, Msg::Escape);
        assert!(!state.open());
    }

    /// Invariant: An open pane follows the page: a new place opens its page, and a place that keeps the pane's place taken leaves it where it was.
    /// Regression: The pane stays on the first page, or follows a page that has taken its place.
    /// Owner: app
    #[test]
    fn the_pane_follows_the_page_unless_its_place_is_taken() {
        let mut state = State::new();
        run(&mut state, Msg::Open(place("home", WIDE)));
        run(&mut state, Msg::Follow(place("wallets", WIDE)));
        assert!(state.shown_page().is_some_and(|p| p.place == "wallets"));
        run(
            &mut state,
            Msg::Follow(place(
                "files",
                Room {
                    place_free: false,
                    ..WIDE
                },
            )),
        );
        assert!(state.shown_page().is_some_and(|p| p.place == "wallets"));

        // A guide opened on a word from a page with no key keeps the word until the page
        // changes from the one it first follows.
        let mut state = State::new();
        run(&mut state, Msg::OpenWord(place("", WIDE), 0));
        let word = shown(&state).map(str::to_string);
        run(&mut state, Msg::Follow(place("home", WIDE)));
        assert_eq!(shown(&state).map(str::to_string), word);
        run(&mut state, Msg::Follow(place("wallets", WIDE)));
        assert_eq!(shown(&state), Some("wallets"));
    }

    /// Invariant: On a flow of steps the How tab offers the blocks of the steps reached, the open step's first, and none of a step still ahead; on a page with no steps it offers every block of the page, and on one with none there is no tab.
    /// Regression: Nothing told the guide the page or its step, so no page offered the tab; or a spend's first card explained the signing that comes four cards later.
    /// Owner: app
    #[test]
    fn the_how_blocks_follow_the_flows_step() {
        let mut state = State::new();
        run(&mut state, Msg::Follow(place("spend", SMALL)));
        let _ = open(&mut state, &place("spend", SMALL), None);
        assert!(!state.how_offered(), "a page that names no screen");
        let ids =
            |state: &State| -> Vec<&str> { state.how_blocks().iter().map(|b| b.id).collect() };
        // Spend's own numbers: the wallet, the transaction, the check, then signing.
        let at = |state: &mut State, step: u8| {
            let place = Place {
                how_screen: Some(Text::of("faraday-spend")),
                how_step: Some((step, vec![0, 2, 1, 4, 5, 7])),
                ..place("spend", SMALL)
            };
            assert!(state.follows(&place), "another step's blocks");
            run(state, Msg::Follow(place));
        };
        at(&mut state, 2);
        let early = ids(&state);
        assert!(early.contains(&"psbt-read") && !early.contains(&"sign-ecdsa"));
        at(&mut state, 5);
        let signing = ids(&state);
        assert!(signing.contains(&"psbt-read"), "a step gone by");
        assert!(!signing.contains(&"finalize"), "a step still ahead");
        let place_of = |id: &str| signing.iter().position(|b| *b == id);
        assert!(
            place_of("sign-ecdsa") < place_of("psbt-read"),
            "the open step's first: {signing:?}"
        );
        // A page with no steps.
        run(
            &mut state,
            Msg::Follow(Place {
                how_screen: Some(Text::of("faraday-lightning")),
                ..place("lightning", SMALL)
            }),
        );
        assert_eq!(
            ids(&state).len(),
            faraday_guide::how::for_screen("faraday-lightning").len()
        );
        assert!(state.how_offered());
    }
}
