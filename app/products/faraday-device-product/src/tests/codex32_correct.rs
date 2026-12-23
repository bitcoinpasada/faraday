//! A codex32 string typed from worn paper, from presses: Suggest corrections, the box the person
//! types again, and the line the key's rows carry until a lock.
//!
//! A test here can take over a second in a debug build: it starts the whole app for each window and
//! walks it press by press.

use faraday_add_key::Press as A;
use faraday_port::event::{Input, Key, KeyBy};
use faraday_strings::EN;
use faraday_ways_in::Press as Ways;
use faraday_ways_in::correct::Press as Fix;

use super::backup_flow_way_in::{after_the_lock, lock_now};
use super::backup_kef_paper::plug;
use super::create_codex32::{HAND_MADE, rest_made, rest_shown, sheet};
use super::stick_return::to_home;
use super::{KeysPress, Run, keys_press, open_keys_page};
use crate::Press;

/// The place, from 0, of the box mistyped.
const WRONG: usize = 19;

/// A whole codex32 secret of a key of the test's own (BIP 93's are published, and their keys ask
/// to be removed), with one box mistyped, and what the paper has there.
#[expect(
    clippy::disallowed_methods,
    reason = "a test makes its own string; nothing here is a person's key"
)]
fn mistyped() -> (String, char) {
    let made = faraday_bip::codex32::Codex32::from_seed(0, *b"hand", &[0x5a; 16]);
    let mut text = made.expect("a secret").encode().as_str().to_owned();
    let paper = char::from(text.as_bytes()[WRONG]);
    let typed = if paper == 'q' { "p" } else { "q" };
    text.replace_range(WRONG..=WRONG, typed);
    (text, paper)
}

fn entry(is: impl Fn(&A) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, KeysPress::AddKey(p) if is(p)))
}

fn says(run: &Run, what: &str) -> bool {
    run.texts().join(" ").contains(what)
}

/// Whether a key's row says its entry was corrected, where the window lists the keys: on a wide
/// window the session pane beside Home, on the small panel Wallets.
fn key_says(run: &mut Run, panel: bool, marked: &str) -> bool {
    // Home draws no way to itself.
    let home = faraday_device::anchor(faraday_device::Page::Home);
    if run.page() != (home.scope, home.n) {
        to_home(run);
        run.rest();
    }
    if panel {
        super::go_to(
            run,
            faraday_device::Page::Wallets(faraday_wallets_area::Page::Wallets),
            faraday_home::Place::Wallets,
        );
        run.rest();
    }
    page_says(run, marked)
}

fn key_says_so(run: &mut Run, panel: bool) -> bool {
    key_says(run, panel, EN.codex32_correct_entry_corrected)
}

/// Whether the page says `what`, on screen or further down it.
fn page_says(run: &mut Run, what: &str) -> bool {
    says(run, what) || run.page_lines().join(" ").contains(what)
}

/// A key of the keyboard on screen.
fn on_screen(key: Key) -> impl Fn(&Press) -> bool {
    entry(move |p| matches!(p, A::Line(t) if t.by == KeyBy::Screen && t.key == key))
}

/// `text` with the boxes at `at` (from 0) each as `other` says.
fn boxes_as(text: &str, at: &[usize], other: impl Fn(char) -> char) -> String {
    let boxes = text.chars().enumerate();
    boxes
        .map(|(i, c)| if at.contains(&i) { other(c) } else { c })
        .collect()
}

/// Invariant: A codex32 string with one wrong box is refused as before with nothing proposed; with Suggest corrections pressed it shows the box, gives the string back for editing at Back or Escape, takes the box typed again from the paper, by the keyboard on screen where there is no other, and loads the key; the key's row then says the entry was corrected, on a wide window's session pane and on the small panel, until a lock.
/// Regression: The correction stood in no form, so the string was only refused, or one was offered unasked; or the re-entry took no key on the panel, or the key read as one typed right.
/// Owner: app
#[test]
fn a_wrong_box_of_a_codex32_string_is_typed_again_and_the_key_says_so() {
    let (string, paper) = mistyped();
    for (size, panel) in [((1366, 768, 96), false), ((480, 640, 286), true)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        open_keys_page(&mut run, faraday_kernel::Tool::Codex32);
        run.rest();
        let line = entry(|p| matches!(p, A::Ways(Ways::Field(_))));
        let mistyped = entry(|p| *p == A::Correct(Fix::Mistyped));
        run.bring_where(&line);
        run.typed(&string);
        run.input(Input::Key(Key::Enter));
        run.rest();
        assert!(page_says(&mut run, EN.codex32_form_secret_fails));
        assert!(!run.draws_where(&mistyped), "nothing is proposed unasked");
        run.bring_where(entry(|p| *p == A::Correct(Fix::Tick)));
        run.rest();
        run.bring_where(&line);
        run.input(Input::Key(Key::Enter));
        run.rest();
        // Back, and the keyboard's Escape, is Check the boxes: the string is back as typed.
        run.input(if panel {
            Input::Back
        } else {
            Input::Key(Key::Escape)
        });
        run.rest();
        assert!(!run.draws_where(&mistyped), "Back closes the correction");
        run.bring_where(&line);
        run.input(Input::Key(Key::Enter));
        run.rest();
        run.bring_where(&mistyped);
        run.rest();
        if panel {
            run.touch_where(entry(move |p| {
                matches!(p, A::Line(t) if t.by == KeyBy::Screen && t.key == Key::Char(paper))
            }));
        } else {
            run.input(Input::Key(Key::Char(paper)));
        }
        run.rest();
        assert!(
            key_says_so(&mut run, panel),
            "at {size:?}: {:?}",
            run.texts()
        );
        lock_now(&mut run);
        let mut next = after_the_lock(&run);
        assert!(!key_says_so(&mut next, true), "a lock drops the line");
    }
}

/// Invariant: On the small panel, by touch: `?` is on the keyboard while Suggest corrections is on and not otherwise, a string typed whole with it is taken from the checksum after its caution and says it is not checked; a string of a damaged paper is typed again after its repairs, by Enter over them, a wrong box refused and the right one taken, with no `?` on that keyboard; the key's row then says the repairs are unchecked.
/// Regression: A box nobody can read had no key a person could find, or the `ms1` every string begins with had none; Enter did nothing over the repairs; or a string nothing checked read as one typed right.
/// Owner: app
#[test]
fn unreadable_and_damaged_strings_are_repaired_by_touch_on_the_panel() {
    let mut run = Run::start_at(480, 640, 286);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::Codex32);
    run.rest();
    let line = entry(|p| matches!(p, A::Ways(Ways::Field(_))));
    let fix = |f: Fix| entry(move |p| *p == A::Correct(f));
    let unread = on_screen(Key::Char('?'));
    run.bring_where(&line);
    run.rest();
    assert!(
        run.draws_where(on_screen(Key::Char('1'))),
        "the keyboard is up"
    );
    assert!(!run.draws_where(&unread), "no box is unreadable unasked");
    run.bring_where(fix(Fix::Tick));
    run.rest();
    run.bring_where(&line);
    run.rest();
    for c in boxes_as(HAND_MADE[0], &[WRONG, 29], |_| '?').chars() {
        run.touch_where(on_screen(Key::Char(c)));
    }
    run.touch_where(on_screen(Key::Enter));
    run.rest();
    run.bring_where(fix(Fix::Unreadable));
    run.rest();
    assert!(page_says(&mut run, EN.codex32_correct_from_checksum));
    run.bring_where(fix(Fix::Take));
    run.rest();
    assert!(page_says(&mut run, EN.codex32_correct_repaired_not_checked));

    let paper = char::from(HAND_MADE[1].as_bytes()[WRONG]);
    let typed = if paper == 'q' { 'p' } else { 'q' };
    run.bring_where(&line);
    run.typed(&boxes_as(HAND_MADE[1], &[WRONG], |_| typed));
    run.input(Input::Key(Key::Enter));
    run.rest();
    run.bring_where(fix(Fix::Damaged));
    run.rest();
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(!run.draws_where(&unread), "the paper is read again");
    run.touch_where(on_screen(Key::Char(typed)));
    run.rest();
    assert!(page_says(&mut run, EN.codex32_correct_differs));
    run.touch_where(on_screen(Key::Char(paper)));
    run.rest();
    assert!(key_says(
        &mut run,
        true,
        EN.codex32_correct_repairs_unchecked
    ));
}

/// Invariant: With a proposal up, Back closes the sheet a Krux code read there opened and the proposal stays; Back again gives the string back as typed.
/// Regression: Back over the sheet closed the proposal under it, or Back over the proposal left the page.
/// Owner: app
#[test]
fn back_closes_a_sheet_over_a_proposal_before_the_proposal() {
    let (string, _) = mistyped();
    let mut run = Run::start_cameras(480, 640, 286, &["Camera"]);
    open_keys_page(&mut run, faraday_kernel::Tool::Codex32);
    run.rest();
    run.bring_where(entry(|p| *p == A::Correct(Fix::Tick)));
    run.rest();
    run.bring_where(entry(|p| matches!(p, A::Ways(Ways::Field(_)))));
    run.typed(&string);
    run.input(Input::Key(Key::Enter));
    run.rest();
    super::seed_forms::tap(&mut run, entry(|p| *p == A::Ways(Ways::Scan)));
    run.fixtures.camera_sees_qr(&super::krux_sheet::code());
    run.rest();
    let asked = super::krux_sheet::sheet(|_| true);
    assert!(run.draws_where(&asked), "the code's sheet asks");
    run.input(Input::Back);
    run.rest();
    assert!(!run.draws_where(&asked), "the sheet is away");
    let mistyped = entry(|p| *p == A::Correct(Fix::Mistyped));
    run.scroll_where(&mistyped);
    assert!(run.draws_where(&mistyped), "the proposal stays");
    run.input(Input::Back);
    run.rest();
    assert!(!run.draws_where(&mistyped), "Back again closes it");
    let line = entry(|p| matches!(p, A::Ways(Ways::Field(_))));
    run.scroll_where(&line);
    assert!(run.draws_where(&line), "the string is back, on the page");
}

/// Invariant: On the codex32 form a string checked is told of and its worksheet opens, with nothing taken in; then two shares of a split set, one of them corrected, with Make the rest pressed after the first, bring up the codex32 cards on them, and Lock in there loads the key with the line that says its entry was corrected. At a wide window and on the Pi's panel.
/// Regression: The form had no Check a string and no Make the rest, so the strings could only load the key; or the key made on the cards read as one typed right.
/// Owner: app
#[test]
fn strings_typed_are_checked_and_make_the_rest_of_their_set() {
    use faraday_add_key::More;
    use faraday_ways_in::check::Press as Check;
    for (size, panel) in [((1366, 768, 96), false), ((480, 640, 286), true)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        open_keys_page(&mut run, faraday_kernel::Tool::Codex32);
        run.rest();
        let line = entry(|p| matches!(p, A::Ways(Ways::Field(_))));
        let enter = |run: &mut Run, text: &str| {
            run.bring_where(&line);
            run.typed(text);
            run.input(Input::Key(Key::Enter));
            run.rest();
        };
        run.bring_where(entry(|p| *p == A::Check(Check::Toggle)));
        run.rest();
        enter(&mut run, HAND_MADE[0]);
        assert!(run.page_lines().join(" ").contains(EN.codex32_form_holds));
        run.bring_where(entry(|p| *p == A::Check(Check::Sheet)));
        run.rest();
        assert!(run.page_lines().join(" ").contains(EN.c32r_final_row_only));
        run.bring_where(entry(|p| *p == A::Check(Check::Toggle)));
        run.rest();
        assert!(run.page_lines().join(" ").contains(EN.entry_form_nothing));

        enter(&mut run, HAND_MADE[0]);
        run.bring_where(entry(|p| *p == A::More(More::Rest)));
        run.rest();
        run.bring_where(entry(|p| *p == A::Correct(Fix::Tick)));
        run.rest();
        let paper = char::from(HAND_MADE[1].as_bytes()[WRONG]);
        let mut wrong = HAND_MADE[1].to_owned();
        wrong.replace_range(WRONG..=WRONG, if paper == 'q' { "p" } else { "q" });
        enter(&mut run, &wrong);
        run.bring_where(entry(|p| *p == A::Correct(Fix::Mistyped)));
        run.rest();
        if panel {
            run.touch_where(on_screen(Key::Char(paper)));
        } else {
            run.input(Input::Key(Key::Char(paper)));
        }
        run.rest();
        rest_made(&mut run);
        run.touch(&sheet(faraday_codex_shares::Press::Next));
        run.rest();
        assert!(
            key_says_so(&mut run, panel),
            "at {size:?}: {:?}",
            run.texts()
        );
    }
}

/// Two shares of `set` typed on the codex32 form opened from Tools, Make the rest pressed after the
/// first.
fn rest_of(run: &mut Run, set: [&str; 2]) {
    open_keys_page(run, faraday_kernel::Tool::Codex32);
    run.rest();
    for (n, text) in set.into_iter().enumerate() {
        run.bring_where(entry(|p| matches!(p, A::Ways(Ways::Field(_)))));
        run.typed(text);
        run.input(Input::Key(Key::Enter));
        run.rest();
        if n == 0 {
            run.bring_where(entry(|p| *p == A::More(faraday_add_key::More::Rest)));
            run.rest();
        }
    }
}

/// Invariant: Make the rest pressed on the strings of one set while the codex32 cards hold another set's asks before that one goes: Keep going leaves the cards on the set they hold, and Discard brings them up on the set just typed, whose strings they make. At a wide window and on the Pi's panel.
/// Regression: The cards of the old set came up with no question, so the person who had typed one set wrote down strings of another.
/// Owner: app
#[test]
fn make_the_rest_of_another_set_asks_before_the_one_begun_goes() {
    use faraday_codex_shares::Press as S;
    // BIP 93's vector 2, shares A and C.
    const NAME: [&str; 2] = [
        "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
        "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
    ];
    for size in [(1366, 768, 96), (480, 640, 286)] {
        for discard in [false, true] {
            let kit = super::Kit::with_an_empty_stick();
            let mut run = Run::start_kit(&kit.0, size.0, size.1, size.2);
            plug(&mut run, false);
            run.watch_text();
            rest_of(&mut run, HAND_MADE);
            run.scroll_to(&sheet(S::Next));
            assert!(run.draws_where(|p| *p == sheet(S::Next)), "the first set");
            // The cards cover the bar: a stick put in opens Files over them, and Home from there
            // leaves them with what they hold.
            plug(&mut run, true);
            to_home(&mut run);
            run.rest();
            plug(&mut run, false);
            rest_of(&mut run, NAME);
            assert!(
                run.draws_where(|p| *p == sheet(S::Discard)),
                "asked first at {size:?}: {:?}",
                run.texts()
            );
            run.touch(&sheet(if discard { S::Discard } else { S::Keep }));
            run.rest();
            assert!(!run.draws_where(|p| *p == sheet(S::Discard)));
            // The set made says which it is.
            rest_shown(&mut run);
            let page = run.page_lines();
            let set = page
                .iter()
                .position(|t| t == EN.codex32_identifier)
                .and_then(|n| page.get(n + 1));
            let typed = if discard { "name" } else { "hand" };
            assert_eq!(
                set.map(String::as_str),
                Some(typed),
                "at {size:?}: {page:?}"
            );
        }
    }
}
