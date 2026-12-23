//! The Krux code item's Options (`docs/KEF.md` §10 and §15.1): the version, rounds and id its code
//! is made with.

use faraday_app_test::TestView;
use faraday_kernel::Ctx;
use faraday_kernel::session::{Change, Done, KefId};
use faraday_pass_field::Msg as PassMsg;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::kef_options::OptionPress;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use super::{Pressing, Run, drawn, held, on, press_bar, press_drawn};
use crate::tests_kef::{asked, kef, on_the_code, route};
use crate::{KefMsg, Press};

fn option(p: OptionPress) -> Pressing {
    Pressing::Own(Press::KefOption(p))
}

fn key(key: Key) -> Typed {
    Typed {
        key,
        by: KeyBy::Hardware,
    }
}

/// The item open and its passphrase typed twice.
fn ready_to_make(cx: &Ctx<'_>) -> Run {
    let mut state = on_the_code(cx);
    for fill in [PassMsg::FillFirst, PassMsg::FillAgain] {
        let _ = kef(
            &mut state,
            cx,
            KefMsg::Pass(fill(SecretText::of("correct horse"))),
        );
    }
    state
}

/// Invariant: Options on a seed's Krux code item opens the choices, and the code is sealed with those made there: version 5 and the label typed; the item's row then names them.
/// Regression: The item sealed every code at version 20 with the fingerprint as its id, whatever a person wanted on paper.
/// Owner: app
#[test]
fn the_code_is_sealed_with_the_options_chosen() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = ready_to_make(&cx);
    let _ = press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::Own(Press::KefOptions(true)),
    );
    let _ = press_drawn(&mut state, &cx, false, option(OptionPress::Version(5)));
    let _ = press_drawn(&mut state, &cx, false, option(OptionPress::Label));
    for ch in "cash".chars() {
        let typed = Pressing::Own(Press::KefLabelKey(key(Key::Char(ch))));
        let _ = press_bar(&mut state, &cx, typed);
    }
    let _ = press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::Own(Press::KefOptions(false)),
    );
    let (texts, _) = drawn(&state, &cx, false);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("5") && t.contains(EN.kef_id_label_fact)),
        "{texts:?}"
    );
    let (draw, answer) = asked(press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::continue_hit(),
    ));
    let Change::Draw(draw) = draw else {
        panic!("random bytes are drawn first")
    };
    let drawn_bytes = Bytes::new(vec![1; draw.n]);
    let (seal, _) = asked(route(&mut state, &cx, answer(Done::Draw(Ok(drawn_bytes)))));
    let Change::SealKef(seal) = seal else {
        panic!("a seal")
    };
    assert_eq!(seal.version, 5);
    assert!(matches!(&seal.id, KefId::Bytes(b) if b == b"cash"));
}

/// Invariant: Rounds outside what Krux takes refuse Make the code with the count's words, and nothing is asked of the session.
/// Regression: The item made a code Krux's own setting has no rounds for.
/// Owner: app
#[test]
fn rounds_krux_does_not_take_refuse_make() {
    let view = TestView::device();
    let held = held("Spending", true, 0).with_first_key();
    let cx = on(&view, &held);
    let mut state = ready_to_make(&cx);
    let _ = press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::Own(Press::KefOptions(true)),
    );
    // 100000 with its last two digits taken off.
    for _ in 0..2 {
        let back = Pressing::Own(Press::KefRoundsKey(key(Key::Backspace)));
        let _ = press_bar(&mut state, &cx, back);
    }
    let _ = press_drawn(
        &mut state,
        &cx,
        false,
        Pressing::Own(Press::KefOptions(false)),
    );
    let fx = press_drawn(&mut state, &cx, false, Pressing::continue_hit());
    assert!(fx.changes.is_empty(), "a refused Make asks nothing");
    let (texts, _) = drawn(&state, &cx, false);
    assert!(texts.iter().any(|t| t == EN.kef_refuse_count), "{texts:?}");
}
