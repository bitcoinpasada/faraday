//! The computer's one die beside New key's dice in Faraday Demo (`docs/CODEX32.md` §5.6,
//! `docs/DESKTOP-HOST.md` §3.2): in the host strip, in Practice, its rolls landing on the entries.

use faraday_key_making::{Act, PerClick, Press as M, Way};
use faraday_keygen::Press as P;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::Run;
use super::new_key_result::{new_key, on_new_key_at, settle, texts};
use crate::Press;

fn making(m: M) -> Press {
    new_key(FlowPress::Own(P::Making(m)))
}

fn touch(run: &mut Run, press: &Press) {
    run.touch_where(&|p| p == press);
    settle(run);
}

/// New key of twelve words on the entries of dice hashed, on a wide window.
fn on_the_dice() -> Run {
    let mut run = on_new_key_at(1280, 800, 96);
    for press in [
        new_key(FlowPress::Own(P::Start(0))),
        making(M::Words(12)),
        making(M::Way(Way::DiceHashed.index())),
    ] {
        touch(&mut run, &press);
    }
    run
}

fn rolls_menu() -> Press {
    Press::App(faraday_online::Press::Strip(faraday_strip::Press::Menu(
        faraday_strip::Menu::Rolls,
    )))
}

/// Opens Rolls per click in the strip and chooses `act`.
fn choose(run: &mut Run, act: Act) {
    touch(run, &rolls_menu());
    touch(run, &making(M::Roller(act)));
    assert!(
        !run.draws_where(&|p| *p == making(M::Roller(Act::Count))),
        "the choices close once one is made"
    );
}

fn says(run: &Run, line: &str) -> bool {
    texts(run).iter().any(|t| t == line)
}

/// How many rolls the pad's count says are in.
fn rolls_in(run: &Run) -> usize {
    texts(run)
        .iter()
        .find_map(|t| t.split_once(" of ")?.0.parse().ok())
        .unwrap_or(0)
}

/// Invariant: In Practice the strip holds a die beside New key's dice: Roll enters one roll, To the end the rest, and the key's entropy line then says its dice were simulated.
/// Regression: Next had no die on New key, so a person trying Faraday Demo rolled fifty dice by hand (`main`'s one die).
/// Owner: app
#[test]
fn the_strips_die_rolls_new_keys_dice() {
    let mut run = on_the_dice();
    let roll = making(M::Roller(Act::Roll));
    assert!(says(&run, EN.roller_by_this_computer), "{:?}", texts(&run));
    touch(&mut run, &roll);
    assert_eq!(rolls_in(&run), 1, "{:?}", texts(&run));
    choose(&mut run, Act::Per(PerClick::ToEnd));
    touch(&mut run, &roll);
    assert_eq!(rolls_in(&run), 50, "{:?}", texts(&run));
    assert!(
        !run.draws_where(&|p| *p == roll),
        "Roll takes no press once the rolls are in"
    );
    touch(&mut run, &new_key(FlowPress::continue_hit()));
    assert!(says(&run, EN.roller_entropy_simulated), "{:?}", texts(&run));
    assert!(
        !says(&run, EN.roller_by_this_computer),
        "the die goes with the dice's step"
    );
}

/// Invariant: Number, chosen in the strip, takes the digits typed, shows them and is what a click then rolls, Enter ending the number and not the step; with a roll of the person's own the entropy line names both dice.
/// Regression: The digits typed for the number went to the rolls' box, which has the keys on a wide window, and stood on the key.
/// Owner: app
#[test]
fn the_number_typed_is_what_a_click_rolls() {
    let mut run = on_the_dice();
    run.input(Input::Key(Key::Char('3')));
    settle(&mut run);
    assert_eq!(rolls_in(&run), 1);
    choose(&mut run, Act::Count);
    for key in [Key::Char('4'), Key::Char('9'), Key::Enter] {
        run.input(Input::Key(key));
        settle(&mut run);
    }
    assert_eq!(rolls_in(&run), 1, "no roll was typed: {:?}", texts(&run));
    let per = faraday_strings::fill(EN.host_rolls_per_click, &["49"]);
    assert!(says(&run, &per), "{:?}", texts(&run));
    touch(&mut run, &making(M::Roller(Act::Roll)));
    assert_eq!(rolls_in(&run), 50, "{:?}", texts(&run));
    // By the buttons no box has the keys and Enter is Next, which would be taken now: it still
    // ends the number alone.
    touch(&mut run, &making(M::Typing(false)));
    choose(&mut run, Act::Count);
    for key in [Key::Char('7'), Key::Enter] {
        run.input(Input::Key(key));
        settle(&mut run);
    }
    assert!(says(&run, EN.roller_by_this_computer), "{:?}", texts(&run));
    touch(&mut run, &new_key(FlowPress::continue_hit()));
    assert!(says(&run, EN.roller_entropy_both), "{:?}", texts(&run));
}
