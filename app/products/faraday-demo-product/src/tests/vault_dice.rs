//! Generate with dice on Make a new vault in Faraday Demo, whose computer rolls the dice too
//! (`docs/DEMO.md` §5.2, §14; `main`'s `roller_offered`).

use faraday_randomness::{Act, Pad, PerClick};
use faraday_strings::EN;
use faraday_vault_list::{CreatePress, Press as List};

use super::Run;
use crate::Press;

/// A window with a rail and a keyboard.
const WIDE: (u16, u16, u16) = (1024, 600, 170);

fn create(p: CreatePress) -> Press {
    Press::Vaults(faraday_vaults::Press::List(List::Flow(
        faraday_present::FlowPress::Own(p),
    )))
}

/// Presses `p`: the wheel turned over the card, which Your choices stands beside, until the
/// control stands clear of the page's foot.
pub(super) fn press(run: &mut Run, p: Press) {
    let wheel = |run: &mut Run| {
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 300, y: 320 },
            dx: 0,
            dy: 60,
        });
        run.rest();
    };
    let drawn = run.draws_where(&|q| *q == p);
    for _ in 0..40 {
        if run.draws_where(&|q| *q == p) {
            break;
        }
        wheel(run);
    }
    if !drawn {
        wheel(run);
    }
    run.touch_where(&|q| *q == p);
    run.rest();
}

/// Make a new vault's Generate with dice open at this size, on a computer that rolls them.
fn at_the_dice((w, h, dpi): (u16, u16, u16)) -> Run {
    let mut fixtures = faraday_fixture_adapters::Fixtures::demo(std::path::Path::new(""));
    fixtures.display_of(w, h, dpi);
    fixtures.randomness([7; 32]);
    let mut run = Run::start_fixtures(fixtures);
    // The rail's Vaults on a wide window, Home's own tile where there is no rail.
    let vaults = [
        Press::App(faraday_online::Press::Open(faraday_online::Page::Vaults(
            faraday_kernel::vaults::Page::Vaults,
        ))),
        Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))),
    ];
    run.touch_where(&|p| vaults.contains(p));
    run.rest();
    press(
        &mut run,
        Press::Vaults(faraday_vaults::Press::List(List::Create)),
    );
    press(&mut run, create(CreatePress::Dice(0)));
    run
}

fn roller(run: &mut Run, act: Act) {
    press(run, create(CreatePress::Pad(Pad::Roller(act))));
}

/// The roller's clicks and their tumbles run to their end.
fn rolled(run: &mut Run) {
    for _ in 0..20 {
        run.rest();
    }
}

/// The computer's roller run to make a word, five dice a click.
fn rolled_a_word() -> Run {
    let mut run = at_the_dice(WIDE);
    for act in [Act::Per(PerClick::Five), Act::Roll] {
        roller(&mut run, act);
    }
    rolled(&mut run);
    run
}

/// Invariant: A word the dice made is a pill, and a press on it opens the word list over Make a new vault on the EFF list the dice read, at that word.
/// Regression: The words were drawn with no press, so a rolled word could not be looked up in its list as New key's words can (`main`'s dice words).
/// Owner: app
#[test]
fn a_rolled_word_opens_the_word_list_at_the_word() {
    let mut run = rolled_a_word();
    let is_word = |p: &Press| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(List::Flow(
                faraday_present::FlowPress::Own(CreatePress::Pad(Pad::Word(..)))
            )))
        )
    };
    assert!(run.draws_where(&is_word), "the word is a pill");
    let sheet_up = |run: &Run| {
        run.draws_where(&|p| {
            matches!(
                p,
                Press::App(faraday_online::Press::Device(
                    faraday_device::Press::WordList(_)
                ))
            )
        })
    };
    assert!(!sheet_up(&run));
    run.touch_where(&is_word);
    run.rest();
    assert!(sheet_up(&run), "the word list is up");
    // The end of "7776 words · word n of m marked".
    let marked = EN.wordlist_words_word.rsplit("{}").next().expect("a line");
    assert!(
        run.texts_now()
            .iter()
            .any(|t| t.starts_with("7776 ") && t.ends_with(marked)),
        "the EFF long list, a word marked: {:?}",
        run.texts_now()
    );
}

/// Invariant: On Make a new vault, keys typed after the roller's number of rolls is pressed are that number: Roll then makes that many.
/// Regression: The root hands the vault area no typed key, so Roll makes one roll whatever was typed.
/// Owner: app
#[test]
fn the_rollers_number_of_rolls_is_typed() {
    let mut run = at_the_dice(WIDE);
    roller(&mut run, Act::Count);
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Char('5'),
    ));
    roller(&mut run, Act::Roll);
    rolled(&mut run);
    let texts = run.texts_now();
    assert!(
        !texts.iter().any(|t| t == EN.vault_no_word_yet),
        "five rolls made a word: {texts:?}"
    );
}

/// Invariant: Number, pressed among the computer's rolls per click, shows the digits then typed, on a window with a keyboard and at the size of the Pi's panel by the keyboard on screen; Roll puts that many rolls in the rolls' box.
/// Regression: The number typed was drawn nowhere, so a person could not see how many dice a click would roll.
/// Owner: app
#[test]
fn the_number_of_rolls_typed_is_shown_and_rolled() {
    use faraday_port::event::{Input, Key, KeyBy};
    for size in [(1024, 600, 170), (480, 640, 286)] {
        let mut run = at_the_dice(size);
        press(&mut run, create(CreatePress::Pad(Pad::Roller(Act::Count))));
        // The keyboard on screen draws a 7 of its own: one more is the field's.
        let sevens = |run: &mut Run| run.texts_now().iter().filter(|t| *t == "7").count();
        let before;
        if size.0 == 480 {
            let seven = |p: &Press| {
                matches!(p, Press::Vaults(faraday_vaults::Press::List(List::Flow(
                    faraday_present::FlowPress::Own(CreatePress::Pad(Pad::Key(t)))
                ))) if t.by == KeyBy::Screen && t.key == Key::Char('7'))
            };
            if !run.draws_where(&seven) {
                run.touch(&Press::App(faraday_online::Press::Keyboard));
                run.rest();
            }
            before = sevens(&mut run);
            run.touch_where(&seven);
        } else {
            before = sevens(&mut run);
            run.input(Input::Key(Key::Char('7')));
        }
        run.rest();
        assert_eq!(
            sevens(&mut run),
            before + 1,
            "the number at {size:?}: {:?}",
            run.texts_now()
        );
        press(&mut run, create(CreatePress::Pad(Pad::Roller(Act::Roll))));
        for _ in 0..20 {
            run.rest();
        }
        // The rolls' box, over the buttons: on the small size the page is wheeled back to it.
        let said = |run: &mut Run| {
            let faces = |t: &String| t.len() == 7 && t.chars().all(|c| ('1'..='6').contains(&c));
            run.texts_now().iter().any(faces)
        };
        for _ in 0..20 {
            if said(&mut run) {
                break;
            }
            run.input(Input::Wheel {
                at: faraday_port::values::Point { x: 300, y: 320 },
                dx: 0,
                dy: -40,
            });
            run.rest();
        }
        assert!(
            said(&mut run),
            "seven rolls at {size:?}: {:?}",
            run.texts_now()
        );
    }
}
