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
fn key_says_so(run: &mut Run, panel: bool) -> bool {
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
    let marked = EN.codex32_correct_entry_corrected;
    says(run, marked) || run.page_lines().join(" ").contains(marked)
}

/// Invariant: A codex32 string with one wrong box, typed with Suggest corrections pressed, shows the box, gives the string back for editing at Back or Escape, takes the box typed again from the paper, by the keyboard on screen where there is no other, and loads the key; the key's row then says the entry was corrected, on a wide window's session pane and on the small panel, until a lock.
/// Regression: The correction stood in no form, so the string was only refused; or the re-entry took no key on the panel, or the key read as one typed right.
/// Owner: app
#[test]
fn a_wrong_box_of_a_codex32_string_is_typed_again_and_the_key_says_so() {
    let (string, paper) = mistyped();
    for (size, panel) in [((1366, 768, 96), false), ((480, 640, 286), true)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        open_keys_page(&mut run, faraday_kernel::Tool::Codex32);
        run.rest();
        run.bring_where(entry(|p| *p == A::Correct(Fix::Tick)));
        run.rest();
        run.bring_where(entry(|p| matches!(p, A::Ways(Ways::Field(_)))));
        run.typed(&string);
        run.input(Input::Key(Key::Enter));
        run.rest();
        // Back, and the keyboard's Escape, is Check the boxes: the string is back as typed.
        let mistyped = entry(|p| *p == A::Correct(Fix::Mistyped));
        run.input(if panel {
            Input::Back
        } else {
            Input::Key(Key::Escape)
        });
        run.rest();
        assert!(!run.draws_where(&mistyped), "Back closes the correction");
        run.bring_where(entry(|p| matches!(p, A::Ways(Ways::Field(_)))));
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
