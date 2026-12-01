//! Convert a seed: the rows and what they refuse, the SeedQR read back, the randomness ask's
//! answers by ticket, what a lock and the idle warning leave, and the copy typed to check.

use faraday_app_test::{TestView, done, seen};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::session::{Done, NoRandomness};
use faraday_kernel::{AtLock, Back, Done as Answer, FlowMsg, Gate, Line, Notice, StepFlow};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::TestSeed;

use crate::target::{ROWS, Slip, slip_fits};
use crate::value::{Eye, copy_is};
use crate::{Convert, Out, Own, Press, Refusal, Step, Target};

const TWELVE: &str = "approve fruit lens brass ring actual stool coin doll boss strong rate";
/// The standard SeedQR of `ABOUT`: each word's number on the list, four digits (SeedQR's own spec).
const SEEDQR: &str = "000000000000000000000000000000000000000000000003";
const EIGHTEEN: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon agent";
const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn seed(words: &'static str) -> TestSeed {
    TestSeed {
        name: "Test key",
        words,
    }
}

fn view(words: &[&'static str]) -> TestView {
    let mut v = TestView::device().with_selftest_passed();
    for w in words {
        v = v.with_key(seed(w));
    }
    v
}

type Seen = faraday_app_test::Seen<FlowMsg<Step, Own>, Out>;

fn fp(v: &TestView, i: usize) -> Fingerprint {
    v.ctx()
        .view
        .session
        .keys()
        .all()
        .nth(i)
        .map(|k| k.fingerprint)
        .expect("a key")
}

fn press(c: &mut Convert, v: &TestView, p: Press) -> Seen {
    seen(StepFlow::own(c, Own::from(p), &v.ctx()))
}

fn row(t: Target) -> u8 {
    ROWS.iter()
        .position(|r| r.target() == Some(t))
        .expect("a row") as u8
}

fn refused(c: &Convert, v: &TestView, p: Press) -> Option<Refusal> {
    StepFlow::refuses(c, &Own::from(p), &v.ctx().view)
}

fn own_of(msg: FlowMsg<Step, Own>) -> Own {
    match msg {
        FlowMsg::Own(own) => own,
        _ => panic!("an answer is the flow's own message"),
    }
}

/// Show pressed and the device check's answer given, as the product does.
fn opened(c: &mut Convert, v: &TestView) {
    let fx = press(c, v, Press::Show);
    let gate = match fx.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    let _ = StepFlow::own(c, Own::Cleared(gate), &v.ctx());
}

/// A flow on key `i`, the target made.
fn made(v: &TestView, i: usize, t: Target) -> Convert {
    let mut c = Convert::new(None);
    let _ = press(&mut c, v, Press::Key(fp(v, i)));
    let _ = press(&mut c, v, Press::To(row(t)));
    c
}

/// Invariant: A SeedQR row is offered only for English words, 12 or 24 of them, and a press on a row that does not apply to the key is refused and makes nothing.
/// Regression: An 18-word key is offered SeedQR, or a refused row is made anyway and a code of another length is shown.
/// Owner: app
#[test]
fn a_row_applies_only_to_the_keys_main_allows() {
    let v = view(&[TWELVE, EIGHTEEN]);
    let mut c = Convert::new(None);
    let _ = press(&mut c, &v, Press::Key(fp(&v, 0)));
    assert!(refused(&c, &v, Press::To(row(Target::SeedQr))).is_none());
    assert!(refused(&c, &v, Press::To(row(Target::Starts))).is_none());
    let _ = press(&mut c, &v, Press::Key(fp(&v, 1)));
    for t in [Target::SeedQr, Target::CompactSeedQr] {
        assert_eq!(
            refused(&c, &v, Press::To(row(t))),
            Some(Refusal::NotOffered)
        );
        let _ = press(&mut c, &v, Press::To(row(t)));
        assert!(!c.holds_value());
    }
    assert!(refused(&c, &v, Press::To(row(Target::Words))).is_none());
    // A row that is only a line is no press.
    assert_eq!(refused(&c, &v, Press::To(10)), Some(Refusal::NotOffered));
}

/// Invariant: The SeedQR and CompactSeedQR made of a key are read back through the scanner's decoder as that key's own digits, and a code of another key, or a compact one read as standard, is not the same wallet.
/// Regression: The read-back accepts a code that decodes to more or fewer than one code, to another key's words, or a compact code against the standard digits, so a wrong picture is shown as a backup.
/// Owner: app
#[test]
fn the_seedqr_is_shown_only_when_it_reads_back_as_the_same_seed() {
    let v = view(&[TWELVE, ABOUT]);
    let ctx = v.ctx();
    let keys = ctx.view.session.keys();
    let why = faraday_keys::Reveal::PaperForm;
    let (std0, _) = keys
        .seedqr_written(ctx.compute, 0, false, why)
        .expect("code");
    let (cmp0, _) = keys
        .seedqr_written(ctx.compute, 0, true, why)
        .expect("code");
    let reads = |i, g, compact| crate::make::scan_reads(keys, ctx.compute, i, g, compact);
    assert!(reads(0, &std0, false));
    assert!(reads(0, &cmp0, true));
    assert!(!reads(1, &std0, false), "another key's words");
    assert!(!reads(0, &cmp0, false), "compact read as standard");
    assert!(!reads(0, &std0, true), "standard read as compact");
    // The published SeedQR vector: its digits are what the picture holds.
    let (about, _) = keys
        .seedqr_written(ctx.compute, 1, false, why)
        .expect("code");
    let (w, h, luma) = about.to_luma(6, 4);
    let read = faraday_codec::decode::decode_luma(ctx.compute, w, h, &luma);
    assert_eq!(read.len(), 1);
    assert_eq!(&read[0].bytes[..], SEEDQR.as_bytes());
}

/// Invariant: A target that draws randomness asks the session once, by ticket, and only the live ticket's answer makes the result; an answer after Back, after a newer ask or with no randomness changes nothing but a note.
/// Regression: A late answer makes a result on a card the person has left, or the flow takes any answer, so another key or setting is converted.
/// Owner: app
#[test]
fn a_late_or_stale_randomness_answer_makes_nothing() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::SeedXor);
    assert_eq!(c.at, Step::Settings);
    let ask = |c: &mut Convert| {
        let mut s = press(c, &v, Press::Make);
        assert_eq!(s.changes.len(), 1);
        s.changes.remove(0)
    };
    let reply = |change, ok: bool| {
        let d = if ok {
            Ok(Bytes::new(vec![7; 64]))
        } else {
            Err(NoRandomness::System)
        };
        own_of(done(change, Answer::Session(Done::Draw(d))))
    };
    // Back forgets the ask: its answer is dropped.
    let first = reply(ask(&mut c), true);
    assert!(matches!(StepFlow::back(&mut c), Back::Stepped));
    let _ = StepFlow::own(&mut c, first, &v.ctx());
    assert!(!c.holds_value());
    // A newer ask drops the older answer; the newer one makes the result.
    let _ = press(&mut c, &v, Press::To(row(Target::SeedXor)));
    let old = reply(ask(&mut c), true);
    let newer = reply(ask(&mut c), true);
    let _ = StepFlow::own(&mut c, old, &v.ctx());
    assert!(!c.holds_value());
    let _ = StepFlow::own(&mut c, newer, &v.ctx());
    assert!(c.holds_value());
    assert_eq!(c.at, Step::Result);
    // No randomness: a note, and nothing changes.
    let mut c = made(&v, 0, Target::SeedXor);
    let none = reply(ask(&mut c), false);
    let s = seen(StepFlow::own(&mut c, none, &v.ctx()));
    assert_eq!(
        (s.notes.len(), c.holds_value(), c.at),
        (1, false, Step::Settings)
    );
    // While the ask is live, the card's presses are refused.
    let _ = ask(&mut c);
    assert_eq!(refused(&c, &v, Press::Parts(1)), Some(Refusal::Waiting));
}

/// Invariant: After a lock the value, what the eye shows and the copy typed are gone and the flow holds nothing; at the idle warning the eye closes and the value stays.
/// Regression: A lock leaves the converted form or the typed copy in the flow, or the idle warning leaves the text on screen.
/// Owner: app
#[test]
fn a_lock_wipes_the_value_and_the_idle_warning_only_closes_the_eye() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::Words);
    assert!(c.holds_value());
    opened(&mut c, &v);
    assert!(c.shown().is_some_and(|t| t == TWELVE));
    let _ = press(&mut c, &v, Press::Check);
    let _ = StepFlow::own(&mut c, Own::Typed(Key::Char('a')), &v.ctx());
    assert_eq!(c.typed(), Some("a"));
    AtLock::hide(&mut c);
    assert!(c.shown().is_none() && c.holds_value());
    assert!(matches!(c.eye, Eye::Shut));
    opened(&mut c, &v);
    assert!(c.shown().is_some());
    AtLock::at_lock(&mut c);
    assert!(!AtLock::holds(&c).any());
    assert!(c.shown().is_none() && !c.holds_value() && c.typed().is_none());
    // The eye shows nothing after the lock.
    assert_eq!(refused(&c, &v, Press::Show), Some(Refusal::NotOffered));
}

/// Invariant: A typed copy matches a word-number result as the bare numbers or as every pair shown, with any white space between, and a copy that differs in one character does not.
/// Regression: Word numbers are compared as one exact string, so a copy of the numbers alone is called different, or a copy one character off is called the same.
/// Owner: app
#[test]
fn a_copy_of_word_numbers_matches_bare_or_paired() {
    let shown = "1 (0)\n2 (1)\n2048 (2047)";
    let t = Some(Target::WordNumbers);
    assert!(copy_is(t, "1 2 2048", shown));
    assert!(copy_is(t, "1  (0)\n2 (1) 2048 (2047)", shown));
    assert!(!copy_is(t, "1 2 2047", shown));
    assert!(!copy_is(t, "1 2", shown));
    assert!(!copy_is(Some(Target::Words), "a b", "a  b"));
}

/// Invariant: Comparing a typed copy closes the check on a match, wipes what was typed on a difference, does nothing with nothing typed, and is refused to type or compare while a stick is attached.
/// Regression: A wrong copy stays typed after Compare, a match leaves the check open, or typing goes on with a stick attached.
/// Owner: app
#[test]
fn compare_closes_on_a_match_and_wipes_on_a_difference() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::Words);
    let _ = press(&mut c, &v, Press::Check);
    let _ = press(&mut c, &v, Press::Compare);
    assert_eq!(c.found, None);
    for ch in "wrong".chars() {
        let _ = StepFlow::own(&mut c, Own::Typed(Key::Char(ch)), &v.ctx());
    }
    let _ = press(&mut c, &v, Press::Compare);
    assert_eq!((c.found, c.typed()), (Some(false), Some("")));
    for ch in TWELVE.chars() {
        let _ = StepFlow::own(&mut c, Own::Typed(Key::Char(ch)), &v.ctx());
    }
    let _ = StepFlow::own(&mut c, Own::Typed(Key::Enter), &v.ctx());
    assert_eq!((c.found, c.typed()), (Some(true), None));
    let stuck = view(&[TWELVE]).with_stick_attached();
    let mut c = made(&stuck, 0, Target::Words);
    assert_eq!(refused(&c, &stuck, Press::Check), Some(Refusal::Stick));
    let _ = press(&mut c, &v, Press::Check);
    assert!(StepFlow::refuses(&c, &Own::Typed(Key::Char('a')), &stuck.ctx().view).is_some());
}

/// Invariant: The settings stay within Seed XOR 2 to 4 parts, and a SLIP-39 press the draw cannot pay for is not taken; each is pressed only where its Settings card draws it.
/// Regression: A press steps a setting out of range, or a SLIP-39 shape the randomness cannot pay for is taken so Make never works.
/// Owner: app
#[test]
fn the_settings_keep_to_their_bounds() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::SeedXor);
    assert_eq!(c.at, Step::Settings);
    let drawn_live = |c: &Convert, p: Press| drawn(c, &v).contains(&(p, true));
    for _ in 0..6 {
        assert!(drawn_live(&c, Press::Parts(1)));
        let _ = press(&mut c, &v, Press::Parts(1));
    }
    assert_eq!(c.parts, 4);
    for _ in 0..6 {
        assert!(drawn_live(&c, Press::Parts(-1)));
        let _ = press(&mut c, &v, Press::Parts(-1));
    }
    assert_eq!(c.parts, 2);
    // Groups and shares grow to 16 at most, and a press the draw cannot pay for is not taken: the
    // shape stays as it was, and some press is refused before every group holds 16.
    // A key made of words has no 16 or 32 byte seed in this view, so the card is put at Settings
    // as the press on the row of a key that has one leaves it (32 bytes without a key chosen).
    let mut c = Convert::new(None);
    (c.target, c.settings, c.at) = (Some(Target::SlipSet), true, Step::Settings);
    for _ in 0..20 {
        let before = c.slip.len();
        assert!(
            drawn(&c, &v)
                .iter()
                .any(|(p, _)| *p == Press::Slip(Slip::Groups(1)))
        );
        let _ = press(&mut c, &v, Press::Slip(Slip::Groups(1)));
        assert_eq!(c.slip.len(), (before + 1).min(16));
    }
    // A share's count or threshold press is made only while the card draws it live, and then the
    // draw can pay for it; once it cannot, the card does not draw it live.
    let mut left_out = false;
    for g in 0..16u8 {
        for by in [Slip::N(g, 1), Slip::K(g, 1)] {
            for _ in 0..16 {
                let fits = slip_fits(32, c.slip_t, &c.slip, by);
                let live = drawn(&c, &v).contains(&(Press::Slip(by), true));
                assert!(fits || !live, "{g}");
                left_out |= !live && !fits && usize::from(g) < c.slip.len();
                if live {
                    let _ = press(&mut c, &v, Press::Slip(by));
                    assert!(
                        crate::target::slip_need(32, c.slip_t, &c.slip) <= crate::target::TAKE_MAX
                    );
                }
            }
        }
    }
    assert!(left_out, "the draw could pay for every share");
}

/// Invariant: The Settings gate refuses each SLIP-39 press the card does not draw live, and none it does draw.
/// Regression: The gate lets an unfit SLIP-39 press through, so only the card's drawing and the update's own check keep a shape the randomness cannot pay for out.
/// Owner: app
#[test]
fn the_settings_gate_refuses_a_slip_press_the_card_does_not_draw() {
    let v = view(&[TWELVE]);
    let mut c = Convert::new(None);
    (c.target, c.settings, c.at) = (Some(Target::SlipSet), true, Step::Settings);
    let mut refused_one = false;
    // The shape grows by the first plus the card draws, until the draw cannot pay for more. Each
    // plus the card would show (a count always, a threshold where the card has one) is refused
    // exactly when it is not drawn.
    for _ in 0..1000 {
        let live = |c: &Convert, by: Slip| drawn(c, &v).contains(&(Press::Slip(by), true));
        let mut plus = vec![Slip::Groups(1)];
        if c.slip.len() > 1 {
            plus.push(Slip::GroupK(1));
        }
        for (g, &(_, n)) in c.slip.iter().enumerate() {
            plus.push(Slip::N(g as u8, 1));
            if n > 1 {
                plus.push(Slip::K(g as u8, 1));
            }
        }
        let mut next = None;
        for by in plus {
            let gate = refused(&c, &v, Press::Slip(by));
            if live(&c, by) {
                assert_eq!(gate, None);
                // A press that leaves the shape as it is does not grow it.
                if crate::target::slip_after(c.slip_t, &c.slip, by) != (c.slip_t, c.slip.clone()) {
                    next = next.or(Some(by));
                }
            } else {
                assert_eq!(gate, Some(Refusal::NotOffered));
                refused_one = true;
                // Pressed anyway, the update takes nothing either.
                let (t, slip) = (c.slip_t, c.slip.clone());
                let _ = press(&mut c, &v, Press::Slip(by));
                assert_eq!((c.slip_t, c.slip.clone()), (t, slip));
            }
        }
        match next {
            Some(by) => {
                let _ = press(&mut c, &v, Press::Slip(by));
            }
            None => break,
        }
    }
    assert!(refused_one, "the draw could pay for every press");
}

/// Every press a card draws as live or refused, with whether it is live.
fn drawn(c: &Convert, v: &TestView) -> Vec<(Press, bool)> {
    let cx = v.ctx();
    faraday_app_test::with_show(|show| {
        let mut out = Vec::new();
        for block in c.card(&cx.view, show).0 {
            match block {
                Block::Choose(choice) => {
                    for row in choice.rows {
                        if let FlowPress::Own(p) = row.press {
                            out.push((p, choice.enabled));
                        }
                    }
                }
                Block::Rows(rows) => {
                    for row in rows {
                        match row.offered {
                            Offered::Yes(FlowPress::Own(p)) => out.push((p, true)),
                            Offered::Refused(FlowPress::Own(p), _) => out.push((p, false)),
                            _ => {}
                        }
                    }
                }
                Block::Buttons(list) => {
                    for b in list {
                        match b.offered {
                            Offered::Yes(FlowPress::Own(p)) => out.push((p, true)),
                            Offered::Refused(FlowPress::Own(p), _) => out.push((p, false)),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        out
    })
}

/// Every text a card shows as a fact's value.
fn facts(c: &Convert, v: &TestView) -> Vec<String> {
    let cx = v.ctx();
    faraday_app_test::with_show(|show| {
        c.card(&cx.view, show)
            .0
            .into_iter()
            .filter_map(|b| match b {
                Block::Fact { value, .. } => Some(value.as_str().to_string()),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: The From card draws a row for each loaded key and the To card a row for each target the chosen key allows; a press the cards draw live is one the flow takes, and the rows that only say why a form is not offered take none.
/// Regression: The To card draws SeedQR for an 18-word key, a row that presses another key, or a line-only row as a press.
/// Owner: app
#[test]
fn the_from_and_to_cards_draw_only_what_the_key_allows() {
    let v = view(&[TWELVE, EIGHTEEN]);
    let mut c = Convert::new(None);
    let keys: Vec<_> = drawn(&c, &v).into_iter().map(|(p, _)| p).collect();
    assert!(keys == vec![Press::Key(fp(&v, 0)), Press::Key(fp(&v, 1))]);
    let _ = press(&mut c, &v, Press::Key(fp(&v, 1)));
    let rows = drawn(&c, &v);
    assert!(!rows.is_empty());
    for (p, live) in &rows {
        assert_eq!(refused(&c, &v, p.clone()).is_none(), *live);
        assert!(*p != Press::To(row(Target::SeedQr)));
        assert!(*p != Press::To(row(Target::CompactSeedQr)));
    }
    assert!(
        rows.iter()
            .any(|(p, _)| *p == Press::To(row(Target::Words)))
    );
    assert!(
        rows.iter()
            .all(|(p, _)| matches!(p, Press::To(i) if ROWS[usize::from(*i)].target().is_some()))
    );
}

/// Invariant: A codex32 split is not offered: Settings draws no threshold or count, and a replayed press on either is refused.
/// Regression: The port splits a codex32 set without the identifiers other sets on the device carry, which `main` passed, so it may repeat one.
/// Owner: app
#[test]
fn a_codex32_split_is_not_offered_without_the_identifiers_in_use() {
    let v = view(&[TWELVE]);
    let mut c = Convert::new(None);
    // A key made of words has no 16 or 32 byte seed, so the card is put at Settings as the press
    // on the row of a key loaded from codex32 leaves it.
    (c.target, c.settings, c.at) = (Some(Target::Codex32), true, Step::Settings);
    let presses = drawn(&c, &v);
    assert!(presses.iter().any(|(p, _)| *p == Press::Make));
    assert!(
        presses
            .iter()
            .all(|(p, _)| !matches!(p, Press::K(_) | Press::N(_)))
    );
    for p in [Press::K(1), Press::N(1)] {
        assert_eq!(refused(&c, &v, p), Some(Refusal::NotOffered));
    }
}

/// Invariant: The value is on no card until Show is pressed and the device check has answered that press; the answer of another gate, or one that comes after Back, shows nothing, and Hide takes no check.
/// Regression: Show opens the value at once, or a stale answer after Back shows a value the card no longer holds.
/// Owner: app
#[test]
fn the_value_shows_only_after_the_device_check_clears_show() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::Words);
    assert!(!facts(&c, &v).iter().any(|f| f.contains("approve")));
    let fx = press(&mut c, &v, Press::Show);
    let gate = match fx.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    assert!(c.shown().is_none());
    let _ = StepFlow::own(&mut c, Own::Cleared(Gate::app(9)), &v.ctx());
    assert!(c.shown().is_none());
    let _ = press(&mut c, &v, Press::Show);
    let _ = StepFlow::own(&mut c, Own::Cleared(gate), &v.ctx());
    assert!(facts(&c, &v).iter().any(|f| f.contains("approve")));
    // Hide asks nothing.
    let fx = press(&mut c, &v, Press::Show);
    assert!(fx.outs.is_empty() && c.shown().is_none());
    // An ask that waits while the card is left is dropped: Back, a new result, and the old
    // gate's answer opens nothing.
    let fx = press(&mut c, &v, Press::Show);
    let waiting = match fx.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    let _ = StepFlow::back(&mut c);
    assert!(!c.holds_value());
    let _ = press(&mut c, &v, Press::To(row(Target::Words)));
    assert!(c.holds_value() && c.at == Step::Result);
    let _ = StepFlow::own(&mut c, Own::Cleared(waiting), &v.ctx());
    assert!(c.shown().is_none());
}

/// Invariant: Leaving the page (`Notice::Left`) drops every converted form: the value, the open eye, the copy typed to check and the card stand on From again.
/// Regression: A converted seed stays held or shown after the person leaves Convert, and opens again unasked.
/// Owner: app
#[test]
fn leaving_the_page_drops_every_converted_form() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::Words);
    opened(&mut c, &v);
    assert!(c.holds_value() && c.shown().is_some());
    let _ = press(&mut c, &v, Press::Check);
    let _ = StepFlow::own(&mut c, Own::Typed(Key::Char('a')), &v.ctx());
    assert!(c.check.as_ref().is_some_and(|t| !t.text.is_empty()));
    let _ = StepFlow::notice(&mut c, &Notice::Left, &v.ctx());
    assert!(!c.holds_value());
    assert!(c.check.is_none() && c.at == Step::From);
    assert!(c.shown().is_none());
    assert!(!facts(&c, &v).iter().any(|f| f.contains("approve")));
}

/// Invariant: The answered To step in Your choices names the extended key as the session's network writes it, "tprv" on a test network and "xprv" on mainnet, as the To card's row does.
/// Regression: Your choices says "xprv" on a test network while the row said "tprv".
/// Owner: app
#[test]
fn the_choice_names_the_extended_key_by_the_networks_form() {
    let named = |network: Network| {
        let v = TestView::device_on(network)
            .with_selftest_passed()
            .with_key(seed(TWELVE));
        let c = made(&v, 0, Target::Xprv);
        faraday_app_test::with_show(|show| {
            match c.choice(&crate::Answer::Target(Target::Xprv), show).0 {
                Line::Fixed(t) => t,
                Line::Filled(_) => panic!("a fixed name"),
            }
        })
    };
    assert_eq!(named(Network::Mainnet), "xprv");
    assert_eq!(named(Network::Testnet), "tprv");
}
