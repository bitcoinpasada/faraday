//! Back up's copy item on the small panel, from a wallet made by presses: the seed shown behind
//! the device check, and gone once the item is left.
//!
//! Each test makes a wallet by its presses, so each takes over a second.

use faraday_backup::board::{BoardPress, Thing, Zone};
use faraday_plan::Item;
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::{ORDINARY, Run, back_up, back_up_continue, back_ups_plan_at, has, understood};
use crate::{AppPress, Press};

/// The last word of the key the wallet is made from, drawn just above Show the seed.
const LAST: &str = "crucial";

/// The small panel, a new wallet's checklist made and walked by its own presses to the copy item.
fn on_the_copy() -> Run {
    on_the_copy_with(&[])
}

/// As [`on_the_copy`], the board's `plan` pressed on the plan before the checklist is made.
fn on_the_copy_with(plan: &[BoardPress]) -> Run {
    let mut run = back_ups_plan_at((480, 640, 286));
    for p in plan {
        let p = back_up(FlowPress::Own(faraday_backup::Press::Board(Box::new(*p))));
        run.scroll_to(&p);
        run.touch(&p);
        run.rest();
    }
    let forward = back_up_continue();
    let show = back_up(FlowPress::Own(faraday_backup::Press::CopyShow));
    let copy = back_up(FlowPress::Own(faraday_backup::Press::Open(Item::Copy(0))));
    // Make the checklist.
    run.scroll_to(&forward);
    run.touch(&forward);
    let row = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Backup(FlowPress::Own(faraday_backup::Press::Open(_)))
            )))
        )
    };
    // A control anywhere on the page: the wheel up to the top, then down, as a person looks.
    let seek = |run: &mut Run, is: &dyn Fn(&Press) -> bool| {
        run.wheel_until(is, -40);
        run.wheel_until(is, 40);
        run.draws_where(is)
    };
    for _ in 0..6 {
        run.rest();
        if seek(&mut run, &|p| *p == show) {
            return run;
        }
        if seek(&mut run, &|p| *p == copy) {
            run.touch(&copy);
        } else if seek(&mut run, &row) {
            // The checklist: the one row that opens, the item before the copy.
            run.touch_where(row);
        } else {
            // That item's own Done, which goes on to the next.
            seek(&mut run, &|p| *p == forward);
            run.touch(&forward);
        }
    }
    panic!("the checklist reaches the copy item");
}

fn asks(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Devices(
            faraday_devices::Press::Understood
        )))
    )
}

/// Invariant: On the small panel, Show the seed on the copy item draws the seed's words once the device check lets it, and Back leaves the item with the words gone; opened again it shows nothing until Show is pressed again.
/// Regression: The copy item opened to a title and a Continue with no way to see the seed, or the seed stayed on show after the item was left.
/// Owner: app
#[test]
fn show_the_seed_draws_the_words_and_back_puts_them_away() {
    let mut run = on_the_copy();
    run.watch_text();
    assert!(
        !run.texts().iter().any(|t| t == LAST),
        "the seed starts hidden"
    );
    let show = back_up(FlowPress::Own(faraday_backup::Press::CopyShow));
    run.scroll_to(&show);
    run.touch(&show);
    run.rest();
    assert!(
        !run.texts().iter().any(|t| t == LAST),
        "nothing shows before the device check"
    );
    assert!(run.draws_where(asks), "Show the seed asks the device check");
    understood(&mut run);
    run.rest();
    run.scroll_to(&show);
    assert!(
        run.texts().iter().any(|t| t == LAST),
        "Show the seed draws its words: {:?}",
        run.texts()
    );
    run.input(Input::Back);
    run.rest();
    let copy = back_up(FlowPress::Own(faraday_backup::Press::Open(Item::Copy(0))));
    run.scroll_to(&copy);
    run.touch(&copy);
    run.rest();
    run.wheel_until(&|p| *p == show, -40);
    run.scroll_to(&show);
    assert!(has(&run, &show), "the copy item is open again");
    assert!(
        !run.texts().iter().any(|t| t == LAST),
        "the seed is not on show after the item was left"
    );
}

/// Invariant: On a copy that is a SeedQR as well, Show the SeedQR with the seed's words on show asks the device check, and once it lets the code through the code is on the page and the words are nowhere on it.
/// Regression: The copy's SeedQR came up beside its words, so a camera pointed at the code read the words as well.
/// Owner: app
#[test]
fn show_the_seedqr_takes_the_shown_words_off_the_screen() {
    let mut run = on_the_copy_with(&[
        BoardPress::Customize,
        BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
    ]);
    run.watch_text();
    let show = back_up(FlowPress::Own(faraday_backup::Press::CopyShow));
    run.scroll_to(&show);
    run.touch(&show);
    run.rest();
    understood(&mut run);
    run.rest();
    run.scroll_to(&show);
    assert!(
        run.texts().iter().any(|t| t == LAST),
        "the words show: {:?}",
        run.texts()
    );
    let code = back_up(FlowPress::Own(faraday_backup::Press::CopySeedQr));
    run.scroll_to(&code);
    run.touch(&code);
    run.rest();
    if run.draws_where(asks) {
        understood(&mut run);
    }
    run.rest();
    // The whole page, from its top: the words stand above the code.
    let page = run.page_lines();
    assert!(
        page.iter().any(|t| t == EN.copy_grid_next),
        "the code is on show: {page:?}"
    );
    assert!(
        !page.iter().any(|t| t == LAST),
        "the words are off the page: {page:?}"
    );
}

/// Invariant: Under the seed on show, Seed XOR, 2 parts makes the parts and shows them with where the plan keeps them; put away, the section offers Make new parts, whose set of three takes their place while the old parts are listed as kept on the checklist.
/// Regression: No press made Seed XOR parts, or the set reached the plan and not the key, so the key was offered a first set again and its old parts were forgotten.
/// Owner: app
#[test]
fn a_seed_is_split_and_split_again_from_its_copy_card() {
    use faraday_backup::Press as B;
    let mut run = on_the_copy();
    super::at_rest::with_randomness(&mut run);
    run.watch_text();
    let press = |run: &mut Run, p: B| {
        let p = back_up(FlowPress::Own(p));
        run.wheel_until(&|q| *q == p, -40);
        run.scroll_to(&p);
        run.touch(&p);
        run.rest();
    };
    press(&mut run, B::CopyShow);
    understood(&mut run);
    run.rest();
    let says = |run: &mut Run, text: &str| {
        let flat = |s: &str| s.split_whitespace().collect::<String>();
        flat(&run.page_lines().join(" ")).contains(&flat(text))
    };
    let made = |n: &str| faraday_strings::fill(EN.paper_section_parts, &[n]);
    assert!(!says(&mut run, EN.paper_make_new_parts), "no set yet");
    press(&mut run, B::MakeParts(0, 2));
    assert!(says(&mut run, &made("2")), "{:?}", run.page_lines());
    assert!(!says(&mut run, EN.paper_section_not_on_plan));
    // Not checked: the first press says so, the second puts them away.
    press(&mut run, B::PartsAway);
    assert!(says(&mut run, EN.keygen_quiz_skipped));
    press(&mut run, B::PartsAway);
    assert!(!says(&mut run, &made("2")));
    assert!(
        says(&mut run, EN.paper_make_new_parts),
        "the key has the set"
    );
    press(&mut run, B::MakeParts(0, 3));
    assert!(says(&mut run, &made("3")), "{:?}", run.page_lines());
    run.input(Input::Back);
    run.rest();
    assert!(
        says(&mut run, EN.paper_old_destroyed),
        "{:?}",
        run.page_lines()
    );
}

/// Invariant: Check my copy ends by a press on the last word's pill: the copy typed back is compared at once and found to match.
/// Regression: The pill took the word and nothing compared the copy, so on a screen with no Space or Enter the check never ended.
/// Owner: app
#[test]
fn the_last_words_pill_ends_check_my_copy() {
    let mut run = on_the_copy();
    run.watch_text();
    let check = back_up_continue();
    run.scroll_to(&check);
    run.touch(&check);
    run.rest();
    // All of the last word but its end, which is typed by its pill.
    let short = ORDINARY
        .strip_suffix("ial")
        .expect("the last word is crucial");
    for c in short.chars() {
        run.input(Input::Key(faraday_port::event::Key::Char(c)));
    }
    run.rest();
    let matches = |run: &mut Run| {
        run.page_lines()
            .iter()
            .any(|t| EN.copy_check_your_copy.starts_with(t.as_str()))
    };
    assert!(!matches(&mut run), "not compared before the last word");
    let pill = back_up(FlowPress::Own(faraday_backup::Press::CopyPick(0)));
    run.bring_where(|p| *p == pill);
    run.rest();
    assert!(matches(&mut run), "{:?}", run.page_lines());
}

/// Invariant: Check my copy with a box emptied and its word typed at the end says that the box is empty and keeps the words; the word typed in its box and the one at the end erased, the copy matches.
/// Regression: The check stopped with nothing said, so a person whose copy is right could not tell why it did not end.
/// Owner: app
#[test]
fn an_empty_box_of_the_copy_is_said() {
    use faraday_port::event::Key;
    let mut run = on_the_copy();
    run.watch_text();
    let check = back_up_continue();
    run.scroll_to(&check);
    run.touch(&check);
    run.rest();
    let keys = |run: &mut Run, text: &str| {
        for c in text.chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.rest();
    };
    let press = |run: &mut Run, key: Key, times: usize| {
        for _ in 0..times {
            run.input(Input::Key(key));
        }
        run.rest();
    };
    let (first, last) = ("leader", "crucial");
    keys(
        &mut run,
        ORDINARY.strip_suffix(last).expect("the last word"),
    );
    // The first word erased from its end, and typed after the eleventh.
    press(&mut run, Key::Home, 1);
    press(&mut run, Key::Right, first.len());
    press(&mut run, Key::Backspace, first.len());
    press(&mut run, Key::End, 1);
    keys(&mut run, last);
    keys(&mut run, first);
    let empty = faraday_strings::fill(EN.forms_word_box_empty, &["1"]);
    let lines = run.page_lines();
    assert!(lines.contains(&empty), "{lines:?}");
    // The word at the end goes, with the Space after it, and is typed in its box.
    press(&mut run, Key::Backspace, first.len() + 1);
    press(&mut run, Key::Home, 1);
    keys(&mut run, first);
    press(&mut run, Key::Char(' '), 1);
    let lines = run.page_lines();
    assert!(!lines.contains(&empty), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|t| EN.copy_check_your_copy.starts_with(t.as_str())),
        "{lines:?}"
    );
}
