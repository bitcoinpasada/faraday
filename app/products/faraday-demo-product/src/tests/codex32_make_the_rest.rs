//! Make the rest on the codex32 form in Faraday Demo's Practice, by drawn presses: BIP 93's
//! published set goes on to the codex32 cards, and any other set is refused as its key would be.

use faraday_add_key::{More, Press as A};
use faraday_port::event::{Input, Key};

use super::Run;
use crate::Press;

/// Two shares of a set that is not published: hand-made, any two of which make its key.
const OWN: [&str; 2] = [
    "ms12handannnnnnnnnnnnnnnnnnnnnnnnnnz469mdue22sgh",
    "ms12handc7ehtd2yc7ehtd2yc7ehtd2yc7whzczpgggnt640",
];
/// BIP 93's vector 2, shares A and C.
const PUBLISHED: [&str; 2] = [
    "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
    "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
];

fn keys(is: impl Fn(&faraday_keys_area::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(k))) if is(k)
        )
    }
}

fn entry(is: impl Fn(&A) -> bool) -> impl Fn(&Press) -> bool {
    keys(move |k| matches!(k, faraday_keys_area::Press::AddKey(a) if is(a)))
}

fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// The codex32 form opened from Tools, `set`'s first string in, Make the rest pressed, then its
/// second string.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn make_the_rest_of(set: [&str; 2]) -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    run.runtime.record_ink(true);
    settle(&mut run);
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        ) || *p
            == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            )))
    });
    let tile = |p: &Press| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::Codex32),
        )))
    };
    super::wheel_to(&mut run, &tile);
    run.touch_where(&tile);
    settle(&mut run);
    let line = entry(|p| matches!(p, A::Ways(faraday_ways_in::Press::Field(_))));
    for (i, string) in set.into_iter().enumerate() {
        super::wheel_to(&mut run, &line);
        run.touch_where(&line);
        for c in string.chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.input(Input::Key(Key::Enter));
        settle(&mut run);
        if i == 0 {
            let rest = entry(|p| *p == A::More(More::Rest));
            super::wheel_to(&mut run, &rest);
            run.touch_where(&rest);
            settle(&mut run);
        }
    }
    run
}

/// Whether the codex32 cards are up, and whether the page says the set is not a sample.
fn after(run: &Run) -> (bool, bool) {
    let cards = keys(|k| matches!(k, faraday_keys_area::Press::CodexShares(_)));
    let said = faraday_app_test::ink_texts(run.runtime.seen().ink).join(" ");
    let (_, refusal) = faraday_strings::EN
        .wallet_is_not_a_key
        .split_once("{}")
        .expect("the key's fingerprint, then why");
    (run.draws_where(&cards), said.contains(refusal))
}

/// Invariant: In Practice, two published shares with Make the rest pressed open the codex32 cards on them, and two shares of any other set are refused on the form as not a sample.
/// Regression: Practice made more strings of a person's own set, which its key would have been refused for.
/// Owner: app
#[test]
fn practice_makes_the_rest_of_a_published_set_alone() {
    assert_eq!(after(&make_the_rest_of(PUBLISHED)), (true, false));
    assert_eq!(after(&make_the_rest_of(OWN)), (false, true));
}
