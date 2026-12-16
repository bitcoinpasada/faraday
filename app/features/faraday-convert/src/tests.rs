//! Convert a seed: the rows and what they refuse, the SeedQR read back, the randomness ask's
//! answers by ticket, what a lock and the idle warning leave, and the copy typed to check.

use faraday_app_test::{TestView, done, seen};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::reveal::Answer as Cleared;
use faraday_kernel::session::{Done, NoRandomness};
use faraday_kernel::{
    AtLock, Back, Done as Answer, FlowMsg, Gate, Line, Notice, Onward, StepFlow, Worded,
};
use faraday_organisms::content::{Block, Organism};
use faraday_organisms::{Offered, RevealForm};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::TestSeed;

use crate::target::{Slip, slip_fits};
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
    t.place()
}

/// Continue pressed, as the container's Continue does.
fn forward(c: &mut Convert, v: &TestView) -> Seen {
    seen(StepFlow::forward(c, &v.ctx()).expect("Continue is accepted"))
}

/// What the drawn Continue is refused with, if it is drawn refused.
fn forward_refused(c: &Convert, v: &TestView) -> Option<Refusal> {
    match StepFlow::onward(c, &v.ctx().view) {
        Onward::Refused(why) => Some(why),
        _ => None,
    }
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

/// Show pressed where the card draws it and the device check's answer given, as the product does.
fn opened(c: &mut Convert, v: &TestView) {
    assert!(
        drawn(c, v).contains(&(Press::Show, true)),
        "the card draws Show"
    );
    let fx = press(c, v, Press::Show);
    let gate = match fx.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    let _ = StepFlow::own(c, Own::Reveal(Cleared::cleared(gate)), &v.ctx());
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
    // A place that is no target is no press.
    assert_eq!(
        refused(&c, &v, Press::To(u8::MAX)),
        Some(Refusal::NotOffered)
    );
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

/// What Save offered, or none.
fn saved(c: &mut Convert, v: &TestView) -> Option<faraday_kernel::SecretOut> {
    let mut fx = press(c, v, Press::Save);
    match fx.outs.pop() {
        Some(Out::Secret(out)) if fx.outs.is_empty() => Some(*out),
        _ => None,
    }
}

/// Invariant: Save offers what was made to the Secret out sheet as main named it (the key's fingerprint, the form and the file's own ending), moves it up with the flow still holding it, and is refused where nothing is made.
/// Regression: Save sent nothing up, so a result could not be saved as a file or into a vault; or it offered with nothing made; or it dropped the value from the card.
/// Owner: app
#[test]
fn save_offers_what_was_made_to_the_secret_sheet_under_its_file_name() {
    let v = view(&[TWELVE]);
    let mut c = Convert::new(None);
    let _ = press(&mut c, &v, Press::Key(fp(&v, 0)));
    assert_eq!(refused(&c, &v, Press::Save), Some(Refusal::NotOffered));
    assert!(saved(&mut c, &v).is_none());
    let _ = press(&mut c, &v, Press::To(row(Target::Words)));
    assert_eq!(refused(&c, &v, Press::Save), None);
    let out = saved(&mut c, &v).expect("an offer");
    let f = fp(&v, 0).0;
    let name = format!("{:02x}{:02x}{:02x}{:02x}-words.txt", f[0], f[1], f[2], f[3]);
    assert_eq!(out.name.as_str(), name);
    assert_eq!(&out.bytes.expose()[..], TWELVE.as_bytes());
    assert!(matches!(out.keep, faraday_kernel::Keep::Note));
    assert!(out.made.is_none() && out.also.is_empty());
    // What the flow holds of it is what it held before.
    assert!(c.holds_value());
}

/// Invariant: Saving a Seed XOR set offers one file for each part, none into a vault, and carries the set's public facts for the key to record once the files are written.
/// Regression: Save puts the whole set in one file, or offers a part to a vault, or carries no facts so a saved set is never recorded on its key.
/// Owner: app
#[test]
fn saving_a_seed_xor_set_offers_a_file_for_each_part_with_its_facts() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::SeedXor);
    let mut s = forward(&mut c, &v);
    let change = s.changes.remove(0);
    let reply = own_of(done(
        change,
        Answer::Session(Done::Draw(Ok(Bytes::new(vec![7; 64])))),
    ));
    let _ = StepFlow::own(&mut c, reply, &v.ctx());
    assert!(c.holds_value());
    let out = saved(&mut c, &v).expect("an offer");
    assert!(out.name.as_str().ends_with("-1-of-2.txt"));
    assert_eq!(out.also.len(), 1);
    assert!(out.also[0].0.as_str().ends_with("-2-of-2.txt"));
    assert!(matches!(out.keep, faraday_kernel::Keep::None));
    let made = out.made.expect("the set's facts");
    assert_eq!(made.key, fp(&v, 0));
    assert!(matches!(
        made.made,
        faraday_kernel::session::SetMade::Xor(ref f) if f.parts.len() == 2
    ));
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
        let mut s = forward(c, &v);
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

/// Invariant: Comparing a typed copy closes the check on a match, wipes what was typed on a difference, does nothing with nothing typed, and the check is refused while a stick is attached.
/// Regression: A wrong copy stays typed after Compare, a match leaves the check open, or the check opens with a stick attached.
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
    let c = made(&stuck, 0, Target::Words);
    assert_eq!(refused(&c, &stuck, Press::Check), Some(Refusal::Stick));
}

/// Invariant: Checking a copy is refused while a stick is listed, as while storage is attached, and taken once neither is.
/// Regression: The stick rule reads only `attached`, so a stick the disk process still lists lets a copy of the words be typed.
/// Owner: app
#[test]
fn a_listed_stick_refuses_the_check_as_an_attached_one_does() {
    let stick = faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(faraday_text::Text::of("stick")),
        label: faraday_text::Text::of("stick"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    };
    let listed = view(&[TWELVE]).with_sticks_listed(vec![stick]);
    let attached = view(&[TWELVE]).with_stick_attached();
    let out = view(&[TWELVE]);
    for v in [&listed, &attached] {
        let c = made(v, 0, Target::Words);
        assert_eq!(refused(&c, v, Press::Check), Some(Refusal::Stick));
    }
    let c = made(&out, 0, Target::Words);
    assert_eq!(refused(&c, &out, Press::Check), None);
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

/// Invariant: Another key chosen on From starts the SLIP-39 set's shape again, one group of 2 of 3, with Make live on its Settings card, whatever shape was set for the key before it; the same key chosen again keeps its shape.
/// Regression: A shape raised for one key stayed for the next, which the fresh bytes cannot always pay for, so Make never worked on it (main 02c8e6bda).
/// Owner: app
#[test]
fn another_key_starts_the_slip39_shape_again() {
    let v = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&[NAME_A, NAME_C])
        .with_codex32_key(&CASH);
    let mut c = made(&v, 0, Target::SlipSet);
    assert_eq!(c.at, Step::Settings);
    for by in [Slip::Groups(1), Slip::N(0, 1)] {
        assert!(drawn(&c, &v).contains(&(Press::Slip(by), true)));
        let _ = press(&mut c, &v, Press::Slip(by));
    }
    let raised = (c.slip_t, c.slip.clone());
    assert_ne!(raised, (1, vec![(2, 3)]));
    let chosen = |c: &mut Convert, i: usize| {
        let _ = press(c, &v, Press::Key(fp(&v, i)));
        let _ = press(c, &v, Press::To(row(Target::SlipSet)));
        (c.slip_t, c.slip.clone())
    };
    assert_eq!(chosen(&mut c, 0), raised);
    assert_eq!(chosen(&mut c, 1), (1, vec![(2, 3)]));
    assert_eq!(forward_refused(&c, &v), None);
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
        // The step's pick, which the template draws before the card's blocks.
        if let Some(pick) = faraday_present::pick_of(c, StepFlow::at(c), &cx.view, show) {
            for row in pick.groups().iter().flat_map(|g| g.rows()) {
                match row.offered() {
                    Offered::Yes(FlowPress::Own(p)) => out.push((p.clone(), true)),
                    Offered::Refused(FlowPress::Own(p), _) => out.push((p.clone(), false)),
                    _ => {}
                }
            }
        }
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
                Block::Stepper(m) => {
                    for offered in [m.minus, m.plus] {
                        match offered {
                            Offered::Yes(FlowPress::Own(p)) => out.push((p, true)),
                            Offered::Refused(FlowPress::Own(p), _) => out.push((p, false)),
                            _ => {}
                        }
                    }
                }
                Block::Reveal(m) => match m.form() {
                    RevealForm::Button { offered, .. } | RevealForm::Masked { offered, .. } => {
                        match offered {
                            Offered::Yes(FlowPress::Own(p)) => out.push((p.clone(), true)),
                            Offered::Refused(FlowPress::Own(p), _) => {
                                out.push((p.clone(), false));
                            }
                            _ => {}
                        }
                    }
                },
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
            .flat_map(|b| match b {
                Block::Fact { value, .. } => vec![value.as_str().to_string()],
                Block::Reveal(m) => m.rows().map(|(_, v)| v.to_string()).collect(),
                _ => Vec::new(),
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
            .all(|(p, _)| matches!(p, Press::To(i) if Target::at(*i).is_some()))
    );
}

/// The presses the From card's ways in draw: the ways shown first, Other forms where it holds
/// a way, and its rows once it is open.
fn ways_drawn(c: &Convert, v: &TestView) -> Vec<Press> {
    let cx = v.ctx();
    faraday_app_test::with_show(|show| {
        let mut out = Vec::new();
        for block in c.card(&cx.view, show).0 {
            if let Block::Part(Organism::WaysIn(m)) = block {
                let mut ways: Vec<_> = m.first.into_iter().map(|w| w.press).collect();
                if !m.others.is_empty() {
                    if m.other_open {
                        ways.extend(m.others.into_iter().map(|w| w.press));
                    } else {
                        ways.push(m.open_others);
                    }
                }
                out.extend(ways.into_iter().filter_map(|p| match p {
                    FlowPress::Own(p) => Some(p),
                    _ => None,
                }));
            }
        }
        out
    })
}

/// Invariant: Convert's From card draws its ways in through the ways-in organism: Add a key, then under Other forms the SLIP-39 set and the aezeed, and nothing Convert does not take as a source (no scan, no other typed form).
/// Regression: The From card lists only what the session holds, so no key can be added from it; or it draws every registry form under Other forms, though Convert takes a form only as a loaded key; or it has no way to a SLIP-39 set or an aezeed.
/// Owner: app
#[test]
fn the_from_card_offers_add_a_key_then_a_set_and_an_aezeed() {
    let add = Press::Ways(faraday_ways_in::Press::AddAKey);
    let other = Press::Ways(faraday_ways_in::Press::OtherForms);
    let set = Press::Ways(faraday_ways_in::Press::Form(
        faraday_forms::Form::Slip39.code(),
    ));
    let aezeed = Press::Ways(faraday_ways_in::Press::Aezeed);
    for v in [view(&[]), view(&[TWELVE])] {
        let mut c = Convert::new(None);
        assert!(ways_drawn(&c, &v) == vec![add.clone(), other.clone()]);
        let _ = press(&mut c, &v, other.clone());
        assert!(ways_drawn(&c, &v) == vec![add.clone(), set.clone(), aezeed.clone()]);
    }
}

/// Invariant: A press on the From card's drawn Add a key asks the parent for Add a key and changes nothing in the flow, on the device and in Demo.
/// Regression: The drawn Add a key sends nothing out, so its press does nothing, or it is refused by the flow's gate.
/// Owner: app
#[test]
fn the_drawn_add_a_key_asks_for_add_a_key() {
    for v in [view(&[TWELVE]), TestView::demo()] {
        let mut c = Convert::new(None);
        let drawn = ways_drawn(&c, &v);
        let add = Press::Ways(faraday_ways_in::Press::AddAKey);
        assert!(drawn.first() == Some(&add), "Add a key is drawn first");
        assert!(refused(&c, &v, add.clone()).is_none());
        let fx = press(&mut c, &v, add);
        assert!(matches!(fx.outs.as_slice(), [Out::AddKey]));
        assert!(StepFlow::at(&c) == Step::From && c.key.is_none());
    }
}

/// BIP-93's second vector: two shares of the set `name`, threshold 2, a 16-byte seed.
const NAME_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const NAME_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
/// BIP-93's third vector: three shares of the set `cash`, threshold 3, a 16-byte seed.
const CASH: [&str; 3] = [
    "ms13casha320zyxwvutsrqpnmlkjhgfedca2a8d0zehn8a0t",
    "ms13cashcacdefghjklmnpqrstuvwxyz023949xq35my48dr",
    "ms13cashd0wsedstcdcts64cd7wvy4m90lm28w4ffupqs7rm",
];

/// A view whose only key is the one BIP-93's second vector recovers, its set `name` held.
fn codex32_view() -> TestView {
    TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&[NAME_A, NAME_C])
}

/// Convert on the codex32 key's codex32 row: its Settings card open.
fn at_codex32_settings(v: &TestView) -> Convert {
    let c = made(v, 0, Target::Codex32);
    assert!(c.at == Step::Settings && c.codex32_settings());
    c
}

/// Presses `p` where the card draws it; whether it was drawn live (else drawn refused).
fn step(c: &mut Convert, v: &TestView, p: Press) -> bool {
    let live = drawn(c, v)
        .iter()
        .find(|(d, _)| *d == p)
        .map(|(_, live)| *live)
        .expect("the card draws the press");
    let _ = press(c, v, p);
    live
}

/// Invariant: Settings of a codex32 split draws shares needed and shares made on steppers that keep to BIP-93: needed 0 (the secret alone) or 2 to 9, made from needed to 31 and one string while needed is 0; a step past them is drawn refused, says why and changes nothing; on another target the presses are refused as not offered.
/// Regression: The threshold and count are not drawn and every press on them is refused, so the split is never made, or a step leaves a shape BIP-93 does not take.
/// Owner: app
#[test]
fn the_codex32_steppers_keep_to_bip93_and_say_why() {
    let v = codex32_view();
    let mut c = at_codex32_settings(&v);
    assert_eq!((c.k, c.n), (0, 1));
    let words = |r: Refusal| {
        faraday_app_test::with_show(|show| match r.words(show) {
            Line::Fixed(t) => t.to_string(),
            Line::Filled(t) => t.as_str().to_string(),
        })
    };
    // The secret alone: needed cannot go down, made cannot move.
    for (p, why) in [
        (Press::K(-1), Refusal::Needed),
        (Press::N(1), Refusal::Alone),
        (Press::N(-1), Refusal::Alone),
    ] {
        assert!(!step(&mut c, &v, p.clone()));
        assert_eq!(refused(&c, &v, p), Some(why));
        assert_eq!((c.k, c.n), (0, 1));
    }
    assert_eq!(
        words(Refusal::Needed),
        faraday_strings::EN.convert_codex32_k_bounds
    );
    // Up from the secret alone is 2 of 2; made never falls under needed.
    assert!(step(&mut c, &v, Press::K(1)));
    assert_eq!((c.k, c.n), (2, 2));
    assert!(!step(&mut c, &v, Press::N(-1)));
    assert_eq!(refused(&c, &v, Press::N(-1)), Some(Refusal::Made));
    for _ in 0..29 {
        assert!(step(&mut c, &v, Press::N(1)));
    }
    assert_eq!(c.n, 31);
    assert!(!step(&mut c, &v, Press::N(1)));
    assert_eq!(refused(&c, &v, Press::N(1)), Some(Refusal::Made));
    for _ in 0..7 {
        assert!(step(&mut c, &v, Press::K(1)));
    }
    assert_eq!((c.k, c.n), (9, 31));
    assert!(!step(&mut c, &v, Press::K(1)));
    assert_eq!(refused(&c, &v, Press::K(1)), Some(Refusal::Needed));
    assert_eq!((c.k, c.n), (9, 31));
    // Down again: 2, then the secret alone, whose one string is made.
    for _ in 0..7 {
        assert!(step(&mut c, &v, Press::K(-1)));
    }
    assert!(step(&mut c, &v, Press::K(-1)));
    assert_eq!((c.k, c.n), (0, 1));
    // Not this card: Seed XOR's Settings refuses both as not offered and draws neither.
    let w = view(&[TWELVE]);
    let x = made(&w, 0, Target::SeedXor);
    assert!(
        drawn(&x, &w)
            .iter()
            .all(|(p, _)| !matches!(p, Press::K(_) | Press::N(_)))
    );
    for p in [Press::K(1), Press::N(1)] {
        assert_eq!(refused(&x, &w, p), Some(Refusal::NotOffered));
    }
}

/// The codex32 strings of the set held, each as the eye shows it with its number taken off.
fn set_strings(c: &Convert) -> Vec<String> {
    let held = c.held.as_ref().expect("a value held");
    (0..held.count())
        .map(|i| {
            let shown = held
                .display(&[], i, &crate::value::WORDS)
                .expect("a string of the set");
            let at = shown.as_str().find("ms1").expect("a codex32 string");
            shown.as_str()[at..].to_string()
        })
        .collect()
}

/// Invariant: A codex32 split made on Settings by its steppers and Make carries the shares needed and made chosen, and never the identifier of another set on the device: a draw that lands on a held key's set's identifier makes another.
/// Regression: `finish` passes the split an empty list of identifiers taken, so a draw that lands on another held set's identifier makes a second set of that header, whose shares combine with the first's into another seed with no error.
/// Owner: app
#[test]
fn a_split_made_on_settings_never_takes_a_held_sets_identifier() {
    // The source is the `cash` key; the `name` key is another key on the device.
    let v = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&CASH)
        .with_codex32_key(&[NAME_A, NAME_C]);
    let mut c = made(&v, 0, Target::Codex32);
    assert!(c.at == Step::Settings && c.codex32_settings());
    assert!(step(&mut c, &v, Press::K(1)));
    assert!(step(&mut c, &v, Press::N(1)));
    assert_eq!((c.k, c.n), (2, 3));
    let mut ask = forward(&mut c, &v);
    assert_eq!(ask.changes.len(), 1);
    // The identifier is drawn from the four bytes after the random share's symbols, five bits
    // each: these draw `name`, the other key's set's identifier.
    let need = faraday_bip::codex32::symbols_for(16);
    let mut bytes = vec![7u8; faraday_keys::codex32_random_len(2)];
    bytes[need..need + 4].copy_from_slice(&[19, 29, 27, 25]);
    let answer = own_of(done(
        ask.changes.remove(0),
        Answer::Session(Done::Draw(Ok(Bytes::new(bytes)))),
    ));
    let _ = StepFlow::own(&mut c, answer, &v.ctx());
    assert_eq!(c.at, Step::Result);
    let shares = set_strings(&c);
    assert_eq!(shares.len(), 3);
    for share in &shares {
        let parsed = faraday_bip::codex32::Codex32::parse(share).expect("a share");
        assert_eq!(parsed.threshold(), 2);
        assert_ne!(parsed.identifier(), *b"name");
        assert_ne!(parsed.identifier(), *b"cash");
    }
}

/// Invariant: The value is drawn masked (eight bullets, never the value nor its length) until Show is pressed and the device check has answered that press's own latest ask; an unasked answer, another gate's, an earlier ask's or one that comes after Back shows nothing, and Hide takes no check.
/// Regression: Show opens the value at once, a stray or stale answer shows it, or a stale answer after Back shows a value the card no longer holds.
/// Owner: app
#[test]
fn the_value_shows_only_after_the_device_check_clears_show() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::Words);
    let mask = "\u{2022}".repeat(8);
    let masked = |c: &Convert| facts(c, &v).contains(&mask);
    assert!(masked(&c) && !facts(&c, &v).iter().any(|f| f.contains("approve")));
    let _ = StepFlow::own(
        &mut c,
        Own::Reveal(Cleared::cleared(Gate::app(8))),
        &v.ctx(),
    );
    assert!(masked(&c) && c.shown().is_none());
    let fx = press(&mut c, &v, Press::Show);
    let gate = match fx.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    assert!(c.shown().is_none());
    let _ = StepFlow::own(
        &mut c,
        Own::Reveal(Cleared::cleared(Gate::app(9))),
        &v.ctx(),
    );
    assert!(c.shown().is_none());
    // Show again while the first ask waits (the Devices sheet's Cancel): a fresh ask replaces it.
    let fx = press(&mut c, &v, Press::Show);
    let again = match fx.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    assert_ne!(again, gate);
    let _ = StepFlow::own(&mut c, Own::Reveal(Cleared::cleared(gate)), &v.ctx());
    assert!(masked(&c) && c.shown().is_none());
    let _ = StepFlow::own(&mut c, Own::Reveal(Cleared::cleared(again)), &v.ctx());
    assert!(!masked(&c) && facts(&c, &v).iter().any(|f| f.contains("approve")));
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
    let _ = StepFlow::own(&mut c, Own::Reveal(Cleared::cleared(waiting)), &v.ctx());
    assert!(c.shown().is_none());
    // Asked, then the page left and the value made again: the late answer opens nothing.
    let fx = press(&mut c, &v, Press::Show);
    let waiting = match fx.outs.as_slice() {
        [Out::Reveal(g)] => *g,
        _ => panic!("one reveal asked"),
    };
    let _ = faraday_app_test::left(&mut c, &v.ctx());
    let _ = press(&mut c, &v, Press::Key(fp(&v, 0)));
    let _ = press(&mut c, &v, Press::To(row(Target::Words)));
    assert!(c.holds_value() && c.at == Step::Result);
    let _ = StepFlow::own(&mut c, Own::Reveal(Cleared::cleared(waiting)), &v.ctx());
    assert!(masked(&c) && c.shown().is_none());
}

/// The card's code blocks: each code it draws, and whether it stands in the reveal's block.
fn codes(c: &Convert, v: &TestView) -> Vec<bool> {
    let cx = v.ctx();
    faraday_app_test::with_show(|show| {
        c.card(&cx.view, show)
            .0
            .into_iter()
            .filter_map(|b| match b {
                Block::Code(_) => Some(false),
                Block::Reveal(m) => m.code().map(|_| true),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: A SeedQR made is drawn by the reveal's own block and only while it shows: shut, the reveal holds its masked row and no code; open after the device check, the code stands in the reveal above its Hide and nowhere else; Hide and a lock take it away.
/// Regression: The page places the open code itself beside the reveal, so it stands apart from its Hide or without its gate, or the code stays drawn after Hide or a lock.
/// Owner: app
#[test]
fn the_seedqr_is_drawn_by_the_reveal_only_while_it_shows() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::SeedQr);
    assert!(c.holds_value());
    let mask = "\u{2022}".repeat(8);
    assert!(codes(&c, &v).is_empty() && facts(&c, &v).contains(&mask));
    opened(&mut c, &v);
    assert_eq!(codes(&c, &v), [true]);
    assert!(!facts(&c, &v).contains(&mask));
    // Hide asks nothing and takes the code away.
    let fx = press(&mut c, &v, Press::Show);
    assert!(fx.outs.is_empty());
    assert!(codes(&c, &v).is_empty() && facts(&c, &v).contains(&mask));
    opened(&mut c, &v);
    assert_eq!(codes(&c, &v), [true]);
    AtLock::hide(&mut c);
    AtLock::at_lock(&mut c);
    assert!(codes(&c, &v).is_empty() && !c.holds_value());
}

/// Invariant: Leaving the page (`Notice::Left`) closes the open eye and keeps the converted form and the copy typed to check until a lock; the flow ended by the person drops them all and the card stands on From again.
/// Regression: A converted seed stays shown after the person leaves Convert and opens again unasked, it was gone when the person came back, or a cancel kept it.
/// Owner: app
#[test]
fn leaving_the_page_hides_and_a_discard_drops_every_converted_form() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::Words);
    opened(&mut c, &v);
    assert!(c.holds_value() && c.shown().is_some());
    let _ = press(&mut c, &v, Press::Check);
    let _ = StepFlow::own(&mut c, Own::Typed(Key::Char('a')), &v.ctx());
    assert!(c.check.as_ref().is_some_and(|t| !t.text.is_empty()));
    let _ = faraday_app_test::left(&mut c, &v.ctx());
    assert!(c.shown().is_none(), "the eye is closed");
    assert!(
        c.holds_value() && c.check.is_some(),
        "kept while the page is left"
    );
    let _ = faraday_app_test::discarded(&mut c);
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
            match c.choice(&crate::Answer::Target(Target::Xprv), show).line {
                Line::Fixed(t) => t,
                Line::Filled(_) => panic!("a fixed name"),
            }
        })
    };
    assert_eq!(named(Network::Mainnet), "xprv");
    assert_eq!(named(Network::Testnet), "tprv");
}

mod aezeed {
    use super::*;
    use crate::make::{Shape, convert};
    use faraday_app_test::test_compute;
    use faraday_kernel::session::{AezeedRefusal, Change};
    use faraday_kernel::{AnyChange, ChangeFor};
    use faraday_keys::Keys;
    use faraday_text::secret::SecretText;

    // A seed LND's own aezeed package made at the production cost (`tools/reference/aezeed`): a published node, held on the test network.
    const LND: &str = "above judge emerge veteran reform crunch system all snap please \
        shoulder vault hurt city quarter cover enlist swear success suggest drink wagon enrich body";
    const ENTROPY: &str = "81b637d86359e6960de795e41e0b4cfd";

    type Ask = ChangeFor<FlowMsg<Step, Own>>;

    /// The words typed to the flow: the one change it asks of the session.
    fn typed(c: &mut Convert, v: &TestView) -> Ask {
        let mut fx = seen(StepFlow::own(
            c,
            Own::ReadAezeed {
                words: SecretText::of(LND),
                passphrase: SecretText::of(""),
            },
            &v.ctx(),
        ));
        assert_eq!(fx.changes.len(), 1);
        fx.changes.remove(0)
    }

    /// The session's answer to a read the flow asked, sent back in as the runtime does.
    fn answered(
        c: &mut Convert,
        v: &TestView,
        ask: Ask,
        answer: Result<Fingerprint, AezeedRefusal>,
    ) -> Seen {
        let msg = done(ask, Answer::Session(Done::ReadAezeed(answer)));
        seen(StepFlow::own(c, own_of(msg), &v.ctx()))
    }

    /// A flow whose read was answered with the aezeed held.
    fn holding(v: &TestView, fp: Fingerprint) -> Convert {
        let mut c = Convert::new(None);
        let ask = typed(&mut c, v);
        let _ = answered(&mut c, v, ask, Ok(fp));
        c
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "A35: the session owner builds this job; the test holds the source it would hold, to convert from it"
    )]
    pub(super) fn held_keys() -> Keys {
        let mut keys = Keys::on(Network::Testnet, true);
        let mut idx = [0u16; 24];
        for (slot, w) in idx.iter_mut().zip(LND.split_whitespace()) {
            *slot = faraday_bip::bip39::Language::English
                .index_of(w)
                .expect("a word of the list");
        }
        let read = keys
            .aezeed_seed_job(&idx, SecretText::of(""))
            .run(test_compute());
        keys.aezeed_hold(read).expect("LND's sample is held");
        keys
    }

    fn forgets(fx: &mut Seen) -> bool {
        match fx.changes.pop() {
            Some(ask) => {
                let (any, _) = faraday_app_test::changed(ask);
                fx.changes.is_empty() && matches!(any, AnyChange::Session(Change::ForgetAezeed(_)))
            }
            None => false,
        }
    }

    /// Invariant: Typed aezeed words and their passphrase go to the session as one read, moved in; the answer of the live ticket makes the aezeed the source and opens To, an older ticket's answer or a refusal does not, and a refusal is a note.
    /// Regression: The flow opens on a source the session did not hold, takes the answer of a read asked before the last, or loses the refusal of the words.
    /// Owner: app
    #[test]
    fn a_read_is_asked_by_ticket_and_the_live_answer_opens_the_source() {
        let v = view(&[TWELVE]);
        let fp = Fingerprint([1, 2, 3, 4]);
        let mut c = Convert::new(None);
        let first = typed(&mut c, &v);
        let (any, _) = faraday_app_test::changed(first);
        let AnyChange::Session(Change::ReadAezeed(read)) = any else {
            panic!("the flow asks the session to read the aezeed");
        };
        assert_eq!((read.words.as_str(), read.passphrase.as_str()), (LND, ""));

        let old = typed(&mut c, &v);
        let newer = typed(&mut c, &v);
        let stale = answered(&mut c, &v, old, Ok(fp));
        assert!(stale.notes.is_empty() && c.key.is_none() && !c.aezeed);
        let refused = answered(&mut c, &v, newer, Err(AezeedRefusal::Count(23)));
        assert_eq!(refused.notes.len(), 1);
        assert!(c.key.is_none() && !c.aezeed && c.at == Step::From);

        let live = typed(&mut c, &v);
        let _ = answered(&mut c, &v, live, Ok(fp));
        assert_eq!((c.key, c.aezeed, c.at), (Some(fp), true, Step::To));
        assert!(c.done[Step::From.index()]);
    }

    /// Invariant: A flow that holds the aezeed (or has a read out) tells the session to forget it when another key is chosen, Another or Done is pressed, or the page is left; a flow that holds none asks nothing.
    /// Regression: The aezeed outlives the flow in the session's key store, or every press asks the session something it need not.
    /// Owner: app
    #[test]
    fn the_flow_forgets_the_aezeed_where_main_did() {
        let v = view(&[TWELVE]);
        let fp = Fingerprint([1, 2, 3, 4]);
        let mut c = holding(&v, fp);
        assert!(forgets(&mut press(&mut c, &v, Press::Another)));
        assert_eq!((c.key, c.aezeed, c.at), (None, false, Step::From));

        let mut c = holding(&v, fp);
        let key = super::fp(&v, 0);
        assert!(forgets(&mut press(&mut c, &v, Press::Key(key))));
        assert_eq!((c.key, c.aezeed), (Some(key), false));

        let mut c = holding(&v, fp);
        c.at = Step::Result;
        let mut fx = forward(&mut c, &v);
        assert!(matches!(fx.outs.as_slice(), [Out::Leave(_)]));
        assert!(forgets(&mut fx));

        // A page left keeps the aezeed for the flow resumed; the flow ended forgets it.
        let mut c = holding(&v, fp);
        assert!(
            seen(faraday_app_test::left(&mut c, &v.ctx()))
                .changes
                .is_empty()
        );
        let mut ended = seen(faraday_app_test::discarded(&mut c));
        assert!(forgets(&mut ended));

        // A read asked and not yet answered is forgotten too; a flow with neither asks nothing.
        let mut c = Convert::new(None);
        let _ask = typed(&mut c, &v);
        let mut ended = seen(faraday_app_test::discarded(&mut c));
        assert!(forgets(&mut ended));
        let mut plain = made(&v, 0, Target::SeedHex);
        assert!(press(&mut plain, &v, Press::Another).changes.is_empty());
    }

    /// Invariant: An aezeed the session holds converts from its own place as `main` did: its 16 bytes of entropy are the seed hex, its master key is the extended key, and the rows of the words and of a SeedQR do not apply to it.
    /// Regression: The aezeed is converted from a loaded key's place, from its cipher text, or offered a row that needs words.
    /// Owner: app
    #[test]
    fn the_aezeed_converts_from_its_own_source() {
        let keys = held_keys();
        let c = test_compute();
        let at = Keys::AEZEED_SOURCE;
        let shape = Shape {
            parts: 2,
            k: 0,
            n: 1,
            slip_t: 1,
            slip: &[(2, 3)],
            taken: &[],
        };
        let hex = convert(&keys, c, at, Target::SeedHex, &shape, &[]).ok();
        let shown = hex.and_then(|v| v.display(&[], 0, &crate::value::WORDS));
        assert_eq!(shown.as_ref().map(|t| t.as_str()), Some(ENTROPY));
        let xprv = convert(&keys, c, at, Target::Xprv, &shape, &[]).ok();
        let shown = xprv.and_then(|v| v.display(&[], 0, &crate::value::WORDS));
        assert!(shown.is_some_and(|t| t.as_str().starts_with("tprv")));
        let info = keys.source_info(at).expect("held");
        let offered = |t: Target| t.applies(info);
        assert!(offered(Target::SeedHex) && offered(Target::Xprv));
        assert!(!offered(Target::Words) && !offered(Target::SeedQr));
    }

    /// Invariant: A flow on the aezeed offers no row once the session no longer holds it (a lock, a forget by another flow), and offers the rows again for a loaded key.
    /// Regression: A row is made from a source that is gone, or from the loaded key of the same fingerprint.
    /// Owner: app
    #[test]
    fn a_source_the_session_dropped_offers_no_row() {
        let v = view(&[TWELVE]);
        let c = holding(&v, fp(&v, 0));
        assert_eq!(
            refused(&c, &v, Press::To(row(Target::SeedHex))),
            Some(Refusal::NotOffered)
        );
        let mut loaded = Convert::new(None);
        let _ = press(&mut loaded, &v, Press::Key(fp(&v, 0)));
        assert!(refused(&loaded, &v, Press::To(row(Target::SeedHex))).is_none());
    }

    /// The targets the To card draws as presses, in order.
    fn to_targets(c: &Convert, v: &TestView) -> Vec<Target> {
        drawn(c, v)
            .into_iter()
            .filter_map(|(p, _)| match p {
                Press::To(place) => Target::at(place),
                _ => None,
            })
            .collect()
    }

    /// Invariant: The targets a source is offered follow from what its form makes (`docs/KEY-FORMS.md` §3.4): words every target, a master seed the hex seed, xprv, codex32 and SLIP-39, a master key the xprv only; the To card draws them, less those the key's standard is not defined on.
    /// Regression: Convert decides its targets by hand again, so a key read from an xprv is offered the seed hex or codex32 it has no seed for, or a seed is offered a writing of words it has none of.
    /// Owner: app
    #[test]
    fn the_targets_offered_follow_what_the_source_makes() {
        use Target::{
            Codex32, CompactSeedQr, HexEntropy, SeedHex, SeedQr, SeedXor, SlipOne, SlipSet, Starts,
            WordNumbers, Words, Xprv,
        };
        use faraday_keys::Makes;
        let all: Vec<Target> = Target::in_order().collect();
        assert_eq!(crate::offered(Makes::Words).collect::<Vec<_>>(), all);
        let seed = vec![SlipOne, SlipSet, Codex32, SeedHex, Xprv];
        assert_eq!(crate::offered(Makes::MasterSeed).collect::<Vec<_>>(), seed);
        assert_eq!(
            crate::offered(Makes::Slip39Shares).collect::<Vec<_>>(),
            seed
        );
        assert_eq!(
            crate::offered(Makes::MasterKey).collect::<Vec<_>>(),
            vec![Xprv]
        );

        // Twelve English words: every writing of the words, the seed hex and the xprv; SLIP-39
        // and codex32 need a seed kept beside the key.
        let v = holding_view();
        let mut c = Convert::new(None);
        let _ = press(&mut c, &v, Press::Key(fp(&v, 0)));
        assert_eq!(
            to_targets(&c, &v),
            vec![
                Words,
                SeedQr,
                CompactSeedQr,
                HexEntropy,
                WordNumbers,
                Starts,
                SeedXor,
                SeedHex,
                Xprv
            ]
        );
        // The aezeed's 16-byte master seed: the seed targets.
        let c = on_aezeed(&v);
        assert_eq!(to_targets(&c, &v), seed);
        // A key loaded from an xprv holds a master key and nothing else: the xprv only.
        let mut xprv = v
            .ctx()
            .view
            .session
            .keys()
            .all()
            .next()
            .expect("a key")
            .clone();
        xprv.word_count = None;
        xprv.seed_len = None;
        let offered: Vec<Target> = crate::rows(&xprv)
            .filter_map(|w| match w {
                crate::What::Target(t) => Some(t),
                crate::What::Not(_) => None,
            })
            .collect();
        assert_eq!(offered, vec![Xprv]);
    }

    /// What `form`'s reader reads `parts` back as: the master key's fingerprint, or `None` where
    /// the reader refuses them.
    #[expect(
        clippy::disallowed_methods,
        reason = "the test reads what Convert wrote with each form's own reader, as another device would"
    )]
    fn read_back(
        c: &faraday_crypto::work::Compute,
        form: faraday_forms::Form,
        parts: &[&str],
        network: Network,
    ) -> Option<Fingerprint> {
        use faraday_bip::bip39::{Language, Mnemonic};
        use faraday_forms::Form;
        use faraday_keys::{Material, fingerprint};
        let seed = |bytes: &[u8]| fingerprint(c, Material::Seed(bytes), "", network);
        match form {
            Form::Words => {
                let m = Mnemonic::parse(c, Language::English, parts.first()?).ok()?;
                fingerprint(c, Material::Words(&m), "", network)
            }
            Form::Xor => {
                let mut xor = faraday_entropy::SeedXor::new();
                for p in parts {
                    let m = Mnemonic::parse(c, Language::English, p).ok()?;
                    xor.push(m.entropy().expose().as_bytes()).ok()?;
                }
                let entropy = xor.entropy().ok()?;
                let m = Mnemonic::from_entropy(Language::English, entropy.as_bytes()).ok()?;
                fingerprint(c, Material::Words(&m), "", network)
            }
            Form::Slip39 => {
                // A set is read from its group's threshold of shares, as a person gathers them.
                let mut shares: Vec<faraday_bip::slip39::Share> = Vec::new();
                for p in parts {
                    let share = faraday_bip::slip39::Share::parse(p).ok()?;
                    let mates = shares
                        .iter()
                        .filter(|s| s.group_index() == share.group_index())
                        .count();
                    if mates < usize::from(share.member_threshold()) {
                        shares.push(share);
                    }
                }
                fingerprint(c, Material::Slip39(&shares), "", network)
            }
            Form::Codex32 => {
                let strings = parts
                    .iter()
                    .map(|p| faraday_bip::codex32::Codex32::parse(p))
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?;
                let secret = match strings.as_slice() {
                    [one] if one.is_secret() => one.to_seed().ok()?,
                    _ => faraday_bip::codex32::Codex32::recover(&strings)
                        .ok()?
                        .to_seed()
                        .ok()?,
                };
                seed(secret.expose().bytes())
            }
            Form::HexSeed => seed(&faraday_keys::xprv::parse_hex_seed(parts.first()?).ok()?),
            Form::Xprv => fingerprint(c, Material::Xprv(parts.first()?), "", network),
            Form::Krux => None,
            Form::Electrum => fingerprint(c, Material::Electrum(parts.first()?), "", network),
        }
    }

    /// Invariant: Each target that is a form (`Target::form`) writes what that form's own reader reads back as the same key: the words, Seed XOR parts, SLIP-39 shares, codex32 strings, hex seed and xprv each give the source's own fingerprint.
    /// Regression: A target names the wrong form, or writes a form its reader refuses or reads as another key, so the copy written down does not restore the wallet.
    /// Owner: app
    #[test]
    fn a_target_that_is_a_form_is_read_back_by_that_forms_reader() {
        let c = test_compute();
        let shape = Shape {
            parts: 2,
            k: 0,
            n: 1,
            slip_t: 1,
            slip: &[(2, 3)],
            taken: &[],
        };
        let v = view(&[TWELVE]);
        let ctx = v.ctx();
        let words = ctx.view.session.keys();
        let aezeed = held_keys();
        let sources = [(words, 0), (&aezeed, Keys::AEZEED_SOURCE)];
        let mut read = Vec::new();
        for (keys, at) in sources {
            let info = keys.source_info(at).expect("a source");
            for t in Target::in_order().filter(|t| t.applies(info)) {
                let Some(form) = t.form() else { continue };
                let random = vec![0x5a; crate::make::need(keys, at, t, &shape)];
                let Ok(made) = convert(keys, c, at, t, &shape, &random) else {
                    panic!("target {} is made", t.place());
                };
                let parts: Vec<String> = match &made {
                    crate::value::Value::Text(t) => vec![t.as_str().to_string()],
                    crate::value::Value::Set(set) => {
                        set.iter().map(|p| p.as_str().to_string()).collect()
                    }
                    crate::value::Value::Code(..) => Vec::new(),
                };
                let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
                assert_eq!(
                    read_back(c, form, &parts, keys.network()),
                    Some(info.fingerprint),
                    "target {}",
                    t.place()
                );
                read.push(t);
            }
        }
        use Target::{SeedXor, SlipOne, SlipSet};
        let mut forms: Vec<_> = read.iter().filter_map(|t| t.form()).collect();
        forms.sort_by_key(|f| f.code());
        forms.dedup();
        assert_eq!(forms.len(), 6, "every form a target writes is read back");
        assert!(read.contains(&SlipOne) && read.contains(&SlipSet) && read.contains(&SeedXor));
    }

    /// A view whose session holds the aezeed, beside one loaded key.
    fn holding_view() -> TestView {
        let mut v = TestView::device_on(Network::Testnet).with_selftest_passed();
        v = v.with_key(seed(TWELVE));
        v.with_aezeed(LND)
    }

    /// The flow after the session's answer of the aezeed it holds.
    fn on_aezeed(v: &TestView) -> Convert {
        let fp = v
            .ctx()
            .view
            .session
            .keys()
            .source_info(Keys::AEZEED_SOURCE)
            .map(|k| k.fingerprint)
            .expect("the aezeed is held");
        holding(v, fp)
    }

    /// Invariant: A cancelled Convert, a Convert reset by a change of the keys, and a cancel while the read is still out each still tell the session to forget the aezeed at the flow's ending.
    /// Regression: A reset drops what the flow owes the session, so the aezeed read stays in the key store (or lands there late) after the flow is ended.
    /// Owner: app
    #[test]
    fn a_cancel_or_a_reset_still_owes_the_forget_at_the_ending() {
        let v = holding_view();
        let left = |c: &mut Convert| seen(faraday_app_test::discarded(c));

        // Cancelled after the read: the aezeed is held and the flow was reset.
        let mut c = on_aezeed(&v);
        let _ = StepFlow::cancelled(&mut c);
        assert!(forgets(&mut left(&mut c)));
        // Once sent, it is not sent again.
        assert!(left(&mut c).changes.is_empty());

        // Cancelled while the read is out.
        let mut c = Convert::new(None);
        let _ask = typed(&mut c, &v);
        let _ = StepFlow::cancelled(&mut c);
        assert!(forgets(&mut left(&mut c)));

        // The keys change under a flow with a read out and a target made.
        let mut c = made(&v, 0, Target::SeedHex);
        let _ask = typed(&mut c, &v);
        let gone = Notice::Shared(&faraday_kernel::shared::Changed::Session(
            faraday_kernel::session::Changed::KeyGone(faraday_kernel::KeyId::minted(0)),
        ));
        let _ = StepFlow::notice(&mut c, &gone, &v.ctx());
        assert!(c.target.is_none());
        assert!(forgets(&mut left(&mut c)));
    }

    /// Invariant: A Convert that holds an aezeed or a SLIP-39 set owes the session the forget at its cancel itself, where no page behind it sends `Notice::Left`; one that holds none owes nothing.
    /// Regression: The forget was sent only at `Notice::Left`, which a cancel with no page behind Convert never raises, so the secret stayed held in the session.
    /// Owner: app
    #[test]
    fn a_cancel_pays_the_forget_without_a_page_left() {
        let v = holding_view();
        let mut c = on_aezeed(&v);
        assert!(forgets(&mut seen(StepFlow::owes(&mut c).into_effects())));
        let _ = StepFlow::cancelled(&mut c);
        assert!(
            seen(StepFlow::owes(&mut c).into_effects())
                .changes
                .is_empty()
        );
        let mut none = Convert::new(None);
        assert!(
            seen(StepFlow::owes(&mut none).into_effects())
                .changes
                .is_empty()
        );
    }

    /// Invariant: A press on a row of the held aezeed makes the conversion from it: its 16 bytes of entropy are the seed hex, and a SLIP-39 set on it asks for the randomness of a 16-byte seed.
    /// Regression: The flow looks the source up as a loaded key's place, so the aezeed makes nothing and a set on it is sized for 32 bytes.
    /// Owner: app
    #[test]
    fn a_row_pressed_on_the_held_aezeed_converts_it() {
        let v = holding_view();
        let mut c = on_aezeed(&v);
        let _ = press(&mut c, &v, Press::To(row(Target::SeedHex)));
        assert_eq!((c.holds_value(), c.at), (true, Step::Result));
        let shown = c
            .held
            .as_ref()
            .and_then(|h| h.display(&[], 0, &crate::value::WORDS));
        assert_eq!(shown.as_ref().map(|t| t.as_str()), Some(ENTROPY));

        let ctx = v.ctx();
        let shape = Shape {
            parts: 2,
            k: 0,
            n: 1,
            slip_t: 1,
            slip: &[(2, 3)],
            taken: &[],
        };
        let need = crate::make::need(
            ctx.view.session.keys(),
            Keys::AEZEED_SOURCE,
            Target::SlipSet,
            &shape,
        );
        assert_eq!(
            need,
            faraday_keys::slip39_random_len(16, 1, &crate::target::groups(&[(2, 3)]))
        );
    }
}

mod slip39_set {
    use super::*;
    use crate::set::SetAct;
    use faraday_bip::slip39::Share;
    use faraday_kernel::session::{Change, ShareRefusal};
    use faraday_kernel::{AnyChange, ChangeFor};
    use faraday_text::Text;
    use faraday_text::secret::SecretText;

    // SLIP-39's published vector 4, a 2-of-3 set, two of its shares (`tools/vectors/slip39`): the
    // set is not a Faraday sample, and the view is on the test network.
    const A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder \
        mustang wrist rescue view short owner flip making coding armed";
    const B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater \
        depict flip twice unkind craft early superior advocate guest smoking";

    // Vector 43, an extendable 2-of-3 set: Rotate gives an extendable set a new identifier.
    const X: &str = "enemy favorite academic acid cowboy phrase havoc level response walnut budget \
        painting inside trash adjust froth kitchen learn tidy punish";
    const Y: &str = "enemy favorite academic always academic sniff script carpet romp kind promise \
        scatter center unfair training emphasis evening belong fake enforce";

    type Ask = ChangeFor<FlowMsg<Step, Own>>;

    fn base() -> TestView {
        TestView::device_on(Network::Testnet).with_selftest_passed()
    }

    /// A share typed to the flow: the one change it asks of the session.
    fn typed(c: &mut Convert, v: &TestView, share: &str) -> Ask {
        let mut fx = seen(StepFlow::own(
            c,
            Own::HoldShare(SecretText::of(share)),
            &v.ctx(),
        ));
        assert_eq!(fx.changes.len(), 1);
        fx.changes.remove(0)
    }

    fn answered(c: &mut Convert, v: &TestView, ask: Ask, answer: Result<(), ShareRefusal>) -> Seen {
        let msg = done(ask, Answer::Session(Done::HoldShare(answer)));
        seen(StepFlow::own(c, own_of(msg), &v.ctx()))
    }

    /// The flow after the session's answer that the shares of the view are held.
    fn on_set(v: &TestView) -> Convert {
        let mut c = Convert::new(None);
        let ask = typed(&mut c, v, A);
        let _ = answered(&mut c, v, ask, Ok(()));
        c
    }

    fn forgets(fx: &mut Seen) -> bool {
        match fx.changes.pop() {
            Some(ask) => {
                let (any, _) = faraday_app_test::changed(ask);
                fx.changes.is_empty() && matches!(any, AnyChange::Session(Change::ForgetSet(_)))
            }
            None => false,
        }
    }

    fn shown(c: &Convert, at: usize) -> Option<Text> {
        c.held
            .as_ref()
            .and_then(|h| h.display(&[], at, &crate::value::WORDS))
    }

    /// Invariant: A typed share goes to the session moved in, by ticket; the live answer makes the set the source and From done once an action is offered, an older ticket's answer does nothing and a refusal is a note that holds nothing.
    /// Regression: The flow opens on a set the session did not hold, takes an answer of a share asked before the last, or loses the refusal's words.
    /// Owner: app
    #[test]
    fn a_share_is_asked_by_ticket_and_the_live_answer_makes_the_set_the_source() {
        let short = base().with_slip39_set(&[A]);
        let whole = base().with_slip39_set(&[A, B]);
        let mut c = Convert::new(None);
        let first = typed(&mut c, &short, A);
        let (any, _) = faraday_app_test::changed(first);
        let AnyChange::Session(Change::HoldShare(hold)) = any else {
            panic!("the flow asks the session to hold the share");
        };
        assert_eq!(hold.share.as_str(), A);

        let old = typed(&mut c, &short, A);
        let newer = typed(&mut c, &short, A);
        let stale = answered(&mut c, &short, old, Ok(()));
        assert!(stale.notes.is_empty() && c.set.is_none());
        let line = Text::of("not a share");
        let refused = answered(&mut c, &short, newer, Err(ShareRefusal::Refused(line)));
        assert_eq!(refused.notes.len(), 1);
        assert!(c.set.is_none() && c.at == Step::From);

        // One share of two: the set is the source, no action is offered yet.
        let live = typed(&mut c, &short, A);
        let _ = answered(&mut c, &short, live, Ok(()));
        assert!(c.set.is_some() && c.key.is_none() && !c.done[Step::From.index()]);
        // The quorum typed: From is done.
        let live = typed(&mut c, &whole, B);
        let _ = answered(&mut c, &whole, live, Ok(()));
        assert!(c.done[Step::From.index()] && c.at == Step::From);
        assert!(StepFlow::forward(&mut c, &whole.ctx()).is_ok());
        assert_eq!(c.at, Step::To);
    }

    /// Invariant: The three actions on a set are offered as `main` offered them: Add and Replace once a group has its quorum, Rotate once the set recovers; a short set offers none and the press is refused.
    /// Regression: An action is offered on a set that cannot make it, or the conversion rows of a key are offered on a set.
    /// Owner: app
    #[test]
    fn the_actions_are_offered_once_the_set_has_enough_shares() {
        let short = base().with_slip39_set(&[A]);
        let c = on_set(&short);
        for act in [SetAct::Add, SetAct::Replace, SetAct::Rotate] {
            assert_eq!(
                refused(&c, &short, Press::SetAct(act)),
                Some(Refusal::NotOffered)
            );
        }
        assert_eq!(
            refused(&c, &short, Press::To(row(Target::SeedHex))),
            Some(Refusal::NotOffered)
        );
        let whole = base().with_slip39_set(&[A, B]);
        for act in [SetAct::Add, SetAct::Replace, SetAct::Rotate] {
            assert_eq!(refused(&c, &whole, Press::SetAct(act)), None);
        }
    }

    /// Invariant: Add and Replace make the share of the group and member chosen, a member not already typed, which parses as a share of the same set at that place; the same number gives the same share again.
    /// Regression: A share is made at another place than the one chosen, of another set, or one already typed is made again.
    /// Owner: app
    #[test]
    fn add_and_replace_make_the_share_at_the_member_chosen() {
        let v = base().with_slip39_set(&[A, B]);
        let id = v
            .ctx()
            .view
            .session
            .keys()
            .slip39_set_facts()
            .expect("held")
            .identifier;
        let mut made_at = Vec::new();
        for act in [SetAct::Add, SetAct::Replace] {
            let mut c = on_set(&v);
            let _ = press(&mut c, &v, Press::SetAct(act));
            assert_eq!(c.at, Step::Settings);
            let at = c.set.as_ref().map(|s| (s.group, s.member)).expect("acting");
            assert!(
                !v.ctx()
                    .view
                    .session
                    .keys()
                    .slip39_set_facts()
                    .expect("held")
                    .groups[0]
                    .members
                    .contains(&at.1)
            );
            let _ = forward(&mut c, &v);
            assert_eq!((c.holds_value(), c.at), (true, Step::Result));
            let line = shown(&c, 0).expect("the share");
            let share = Share::parse(line.as_str()).expect("a share");
            assert_eq!(
                (
                    share.identifier(),
                    share.group_index(),
                    share.member_index()
                ),
                (id, at.0, at.1)
            );
            made_at.push(line.as_str().to_string());
        }
        // The same number gives the same share again.
        assert_eq!(made_at[0], made_at[1]);
    }

    /// Invariant: Rotate makes nothing until every share typed and every other share is pressed destroyed; then it asks for fresh randomness and gives a new set with another identifier, of the shape chosen.
    /// Regression: A new set is made while the old shares are still in use, or its identifier is the old one's, so a plan reads both as one set.
    /// Owner: app
    #[test]
    fn rotate_waits_for_every_share_destroyed_and_gives_a_new_set() {
        let v = base().with_slip39_set(&[X, Y]);
        let facts = v
            .ctx()
            .view
            .session
            .keys()
            .slip39_set_facts()
            .cloned()
            .expect("held");
        let mut c = Convert::new(None);
        let ask = typed(&mut c, &v, X);
        let _ = answered(&mut c, &v, ask, Ok(()));
        let _ = press(&mut c, &v, Press::SetAct(SetAct::Rotate));
        assert_eq!(c.at, Step::Settings);
        assert_eq!(forward_refused(&c, &v), Some(Refusal::NotOffered));
        for g in &facts.groups {
            for &m in &g.members {
                let _ = press(&mut c, &v, Press::Destroy(g.index, m));
            }
        }
        assert_eq!(forward_refused(&c, &v), Some(Refusal::NotOffered));
        let _ = press(&mut c, &v, Press::DestroyOthers);
        assert_eq!(forward_refused(&c, &v), None);

        let mut ask = forward(&mut c, &v);
        assert_eq!(ask.changes.len(), 1);
        let ask = ask.changes.remove(0);
        let (any, _) = faraday_app_test::changed(ask);
        let AnyChange::Session(Change::Draw(draw)) = any else {
            panic!("Rotate asks for randomness");
        };
        assert_eq!(
            draw.n,
            faraday_keys::slip39_random_len(16, 1, &crate::target::groups(&[(2, 3)]))
        );
        // Answer by the ticket the flow gave, as the runtime does.
        let mut again = forward(&mut c, &v);
        let ask = again.changes.remove(0);
        let reply = done(
            ask,
            Answer::Session(Done::Draw(Ok(Bytes::new(vec![7; draw.n])))),
        );
        let _ = StepFlow::own(&mut c, own_of(reply), &v.ctx());
        assert_eq!((c.holds_value(), c.at), (true, Step::Result));
        let new: Vec<Share> = (0..3)
            .map(|i| {
                Share::parse(
                    shown(&c, i)
                        .expect("a share")
                        .as_str()
                        .split(": ")
                        .last()
                        .unwrap_or(""),
                )
                .expect("a share")
            })
            .collect();
        assert!(new.iter().all(|s| s.identifier() != facts.identifier));
        assert_eq!(c.part_of(), Some((0, 3)));
    }

    /// Invariant: The flow tells the session to drop the set when another key is chosen, Start again, Another or Done is pressed, a cancelled or reset flow ends and a cancel while a share is out; a flow that holds none asks nothing.
    /// Regression: The typed shares outlive the flow in the session's key store, or every press asks the session something it need not.
    /// Owner: app
    #[test]
    fn the_flow_forgets_the_set_where_main_did_and_a_cancel_owes_it() {
        let v = base().with_key(seed(TWELVE)).with_slip39_set(&[A, B]);
        let left = |c: &mut Convert| seen(faraday_app_test::discarded(c));

        let mut c = on_set(&v);
        assert!(forgets(&mut press(&mut c, &v, Press::SetAgain)));
        assert!(c.set.is_none());
        let mut c = on_set(&v);
        assert!(forgets(&mut press(&mut c, &v, Press::Key(fp(&v, 0)))));
        assert_eq!((c.set.is_none(), c.key.is_some()), (true, true));
        let mut c = on_set(&v);
        c.at = Step::Result;
        assert!(forgets(&mut forward(&mut c, &v)));
        let mut c = Convert::new(None);
        assert!(press(&mut c, &v, Press::Another).changes.is_empty());

        // Cancelled after the share was held, and while one was still out.
        let mut c = on_set(&v);
        let _ = StepFlow::cancelled(&mut c);
        assert!(forgets(&mut left(&mut c)));
        assert!(left(&mut c).changes.is_empty());
        let mut c = Convert::new(None);
        let _ask = typed(&mut c, &v, A);
        let _ = StepFlow::cancelled(&mut c);
        assert!(forgets(&mut left(&mut c)));

        // The keys change under the flow with an action made.
        let mut c = on_set(&v);
        let _ = press(&mut c, &v, Press::SetAct(SetAct::Add));
        let _ = forward(&mut c, &v);
        let none = base();
        let gone = Notice::Shared(&faraday_kernel::shared::Changed::Session(
            faraday_kernel::session::Changed::KeyGone(faraday_kernel::KeyId::minted(0)),
        ));
        let _ = StepFlow::notice(&mut c, &gone, &none.ctx());
        assert!(c.set.is_none() && !c.holds_value());
        assert!(forgets(&mut left(&mut c)));
    }

    /// Invariant: Practice refuses a typed share of a set, as it refuses any key typed in; a view off Practice takes it and asks the session to hold it.
    /// Regression: Convert's source took a set's shares in Practice, where no key a person could take away is made.
    /// Owner: app
    #[test]
    fn practice_refuses_a_typed_share() {
        let own = Own::HoldShare(SecretText::of(A));
        let practice = TestView::demo();
        let c = Convert::new(None);
        assert_eq!(
            StepFlow::refuses(&c, &own, &practice.ctx().view),
            Some(Refusal::Practice)
        );
        assert!(c.set.is_none());
        let v = base();
        assert!(StepFlow::refuses(&c, &own, &v.ctx().view).is_none());
        let mut c = Convert::new(None);
        let _ = typed(&mut c, &v, A);
    }
}

mod vault_key {
    use super::*;
    use faraday_app_test::test_compute;

    mod in_the_pick;
    use faraday_kernel::session::{Change, LoadVaultKey, VaultKeyRefusal};
    use faraday_kernel::{AnyChange, Carried, ChangeFor};
    use faraday_keys::vault::{OpenVaults, VaultId};

    type Ask = ChangeFor<FlowMsg<Step, Own>>;

    /// The open vaults a test gives the view, and what the vault owner read of their keys.
    struct Shelf(OpenVaults, Vec<faraday_kernel::vaults::VaultKeys>);

    impl faraday_kernel::vaults::Read for Shelf {
        fn open(&self) -> &OpenVaults {
            &self.0
        }
        fn vault_keys(&self) -> &[faraday_kernel::vaults::VaultKeys] {
            &self.1
        }
        fn current(&self) -> Option<VaultId> {
            None
        }
        fn edits(&self) -> faraday_kernel::Edits {
            faraday_kernel::Edits::NONE
        }
    }

    /// A vault open with the key of `ABOUT` kept, labelled "Cold".
    fn kept() -> (OpenVaults, VaultId) {
        kept_labelled(b"Cold")
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "A35: the vaults' owner opens a vault; the test opens one to read its key records"
    )]
    /// A vault open with the key of `ABOUT` kept, with the label given.
    fn kept_labelled(label: &[u8]) -> (OpenVaults, VaultId) {
        use faraday_crypto::Zeroizing;
        use faraday_keys::job::StretchJob;
        use faraday_keys::vault::SEAL_RANDOM_LEN;
        use faraday_text::secret::SecretText;
        use faraday_vault::records::{field, kind, words_payload};
        use faraday_vault::{Cost, Record};
        let c = test_compute();
        let made = StretchJob::make(
            [7; 16],
            faraday_text::Text::of("t"),
            Cost {
                memory_kib: 64 * 1024,
                passes: 3,
                lanes: faraday_vault::file::LANES,
            },
            SecretText::of("abc"),
            Zeroizing::new([9; SEAL_RANDOM_LEN]),
            None,
        )
        .run(c)
        .into_made()
        .unwrap_or_default();
        let mut store = OpenVaults::default();
        let Ok((id, _)) = store.adopt(StretchJob::open(made, SecretText::of("abc")).run(c)) else {
            panic!("the vault file opens")
        };
        let Ok(m) = faraday_keys::words::parse(c, faraday_bip::bip39::Language::English, ABOUT)
        else {
            panic!("the words parse")
        };
        store.insert(
            id,
            Record::new(kind::KEY)
                .with(field::KEY, &words_payload(&m))
                .with(field::KEY_LABEL, label),
        );
        (store, id)
    }

    /// The shelf the vault owner would read for `store`: its one key, named "Vault A".
    fn shelf(store: OpenVaults, id: VaultId) -> Shelf {
        let read = faraday_kernel::vaults::VaultKeys {
            vault: id,
            version: store.version(id),
            name: faraday_text::Text::of("Vault A"),
            keys: vec![faraday_kernel::vaults::VaultKey {
                record: store
                    .records(id)
                    .of(faraday_vault::records::kind::KEY)
                    .map(|(i, _)| i)
                    .next()
                    .unwrap_or_default(),
                fingerprint: about(),
                no_passphrase: false,
            }],
            wallet_keys: Vec::new(),
        };
        Shelf(store, vec![read])
    }

    fn about() -> Fingerprint {
        let mut keys = faraday_keys::Keys::on(Network::Mainnet, true);
        keys.add_words(test_compute(), ABOUT, "", None)
            .expect("the words make a key")
    }

    fn with_vault() -> TestView {
        let (store, id) = kept();
        TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(shelf(store, id)))
    }

    fn opened_flow(v: &TestView) -> Convert {
        StepFlow::start(&mut Carried::empty(), &v.ctx()).0
    }

    fn ask(c: &mut Convert, v: &TestView) -> Ask {
        let mut fx = press(c, v, Press::VaultKey(about()));
        assert_eq!(fx.changes.len(), 1);
        fx.changes.remove(0)
    }

    fn answered(
        c: &mut Convert,
        v: &TestView,
        ask: Ask,
        answer: Result<Fingerprint, VaultKeyRefusal>,
    ) -> Seen {
        let msg = done(ask, Answer::Session(Done::LoadVaultKey(answer)));
        seen(StepFlow::own(c, own_of(msg), &v.ctx()))
    }

    /// Invariant: The key of an open vault is listed under From by its fingerprint and label and the name the vault owner gives the vault; pressing it asks the session to load that record, and the answer of the live ticket makes the loaded key the source and opens To with a note naming the fingerprint and that vault, while an older ticket's answer does nothing.
    /// Regression: The row is lost, the press loads a record other than the one shown, or an answer asked before the last chooses a key.
    /// Owner: app
    #[test]
    fn a_vault_key_is_asked_by_ticket_and_the_live_answer_opens_it_as_the_source() {
        let v = with_vault();
        let mut c = opened_flow(&v);
        let fp = about();
        assert_eq!(c.vault_keys.len(), 1);
        assert_eq!(c.vault_keys[0].fingerprint, fp);
        assert_eq!(c.vault_keys[0].line.as_str(), format!("{fp} \u{b7} Cold"));
        assert_eq!(c.vault_keys[0].vault_name.as_str(), "Vault A");

        let first = ask(&mut c, &v);
        let (any, _) = faraday_app_test::changed(first);
        let AnyChange::Session(Change::LoadVaultKey(LoadVaultKey {
            vault,
            record,
            fingerprint,
            wallet: None,
        })) = any
        else {
            panic!("the flow asks the session to load the key");
        };
        let (store, id) = kept();
        assert_eq!(vault, id);
        assert_eq!(
            Some(record),
            store
                .records(id)
                .of(faraday_vault::records::kind::KEY)
                .map(|(i, _)| i)
                .next()
        );
        assert_eq!(fingerprint, fp);

        let old = ask(&mut c, &v);
        let live = ask(&mut c, &v);
        let loaded = with_vault().with_key(seed(ABOUT));
        assert!(answered(&mut c, &loaded, old, Ok(fp)).notes.is_empty() && c.key.is_none());
        let fx = answered(&mut c, &loaded, live, Ok(fp));
        assert_eq!(fx.notes.len(), 1);
        let said = loaded.showing(|_, show| fx.notes[0].words(show));
        assert!(
            matches!(&said, faraday_kernel::words::Line::Filled(t) if t.as_str() == format!("{fp} loaded from Vault A")),
            "the note names the key and the vault"
        );
        assert_eq!((c.key, c.aezeed, c.at), (Some(fp), false, Step::To));
        assert!(c.done[Step::From.index()]);
    }

    /// Invariant: A vault key the session refuses is a note and chooses nothing; a stick attached refuses the press itself, and a key that is not a row is not offered.
    /// Regression: A refused load leaves the flow on a key it does not hold, or the press loads past a stick.
    /// Owner: app
    #[test]
    fn a_refused_vault_key_chooses_nothing() {
        let v = with_vault();
        let mut c = opened_flow(&v);
        let live = ask(&mut c, &v);
        let fx = answered(&mut c, &v, live, Err(VaultKeyRefusal::SelfTest));
        assert_eq!(fx.notes.len(), 1);
        assert!(c.key.is_none() && c.at == Step::From);
        let live = ask(&mut c, &v);
        let fx = answered(&mut c, &v, live, Err(VaultKeyRefusal::Stopped));
        assert!(fx.notes.is_empty() && c.key.is_none());

        let own = Own::from(Press::VaultKey(about()));
        assert!(StepFlow::refuses(&c, &own, &v.ctx().view).is_none());
        let other = Own::from(Press::VaultKey(Fingerprint([9, 9, 9, 9])));
        assert_eq!(
            StepFlow::refuses(&c, &other, &v.ctx().view),
            Some(Refusal::NotOffered)
        );
        let stuck = with_vault().with_stick_attached();
        assert_eq!(
            StepFlow::refuses(&c, &own, &stuck.ctx().view),
            Some(Refusal::Stick)
        );
    }

    /// Invariant: A key the session holds when Convert opens is still a vault row, kept in the rows for when it leaves the session; a key with no label is named "Seed".
    /// Regression: A key held at open was left out of the rows when they were read, and a key with no label showed an empty name.
    /// Owner: app
    #[test]
    fn a_held_vault_key_keeps_its_row_and_a_key_with_no_label_reads_seed() {
        let (store, id) = kept();
        let held = TestView::device()
            .with_selftest_passed()
            .with_key(seed(ABOUT))
            .with_vaults(Box::new(shelf(store, id)));
        let c = opened_flow(&held);
        let fp = about();
        assert_eq!(c.vault_keys.len(), 1);
        let (store, id) = kept_labelled(b"");
        let bare = TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(shelf(store, id)));
        let c = opened_flow(&bare);
        assert_eq!(
            c.vault_keys[0].line.as_str(),
            format!("{fp} \u{b7} {}", faraday_strings::EN.vaults_seed)
        );
    }

    /// Invariant: A vault whose key read lags an edit has no rows while Convert is open, and its rows are listed again when the vault owner tells that the read landed.
    /// Regression: The rows of an edited vault were lost until another vault change, as the read's answer told no one.
    /// Owner: app
    #[test]
    fn the_rows_of_an_edited_vault_return_when_its_read_lands() {
        let (store, id) = kept();
        let mut lagging = shelf(store, id);
        lagging.1[0].version += 1;
        let behind = TestView::device()
            .with_selftest_passed()
            .with_vaults(Box::new(lagging));
        let mut c = opened_flow(&behind);
        assert!(c.vault_keys.is_empty());
        let landed = with_vault();
        let told = Notice::Shared(&faraday_kernel::shared::Changed::Vaults(
            faraday_kernel::vaults::Changed::Keys(id),
        ));
        let _ = StepFlow::notice(&mut c, &told, &landed.ctx());
        assert_eq!(c.vault_keys.len(), 1);
    }
}

mod set_facts {
    use super::*;
    use faraday_app_test::test_compute;
    use faraday_bip::slip39::Share;
    use faraday_kernel::session::SetMade;

    const A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder \
        mustang wrist rescue view short owner flip making coding armed";
    const B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater \
        depict flip twice unkind craft early superior advocate guest smoking";

    /// Invariant: The facts recorded of a saved Seed XOR set are each part's master fingerprint, and those of a SLIP-39 set its identifier, thresholds and the members made; another target or a part that does not parse gives none.
    /// Regression: A set is recorded with the wrong fingerprints or members, or a set with a bad part is recorded.
    /// Owner: app
    #[test]
    fn a_saved_sets_facts_are_its_public_header_and_fingerprints() {
        let c = test_compute();
        // The empty-passphrase master fingerprint of the all-"abandon ... about" words (BIP 39's
        // best known sample).
        match crate::facts_of(c, Target::SeedXor, &[ABOUT, ABOUT]) {
            Some(SetMade::Xor(f)) => {
                assert_eq!(f.parts, vec![[0x73, 0xc5, 0xda, 0x0a]; 2]);
            }
            _ => panic!("no Seed XOR facts"),
        }
        assert!(crate::facts_of(c, Target::SeedXor, &[ABOUT, "not words"]).is_none());
        assert!(crate::facts_of(c, Target::Words, &[ABOUT]).is_none());
        let (a, b) = (Share::parse(A).expect("a"), Share::parse(B).expect("b"));
        match crate::facts_of(c, Target::SlipSet, &[A, B]) {
            Some(SetMade::Slip39(f)) => {
                assert_eq!(f.identifier, a.identifier());
                assert_eq!(f.threshold, a.group_threshold());
                assert_eq!(f.groups.len(), usize::from(a.group_count()));
                let made = (1u16 << a.member_index()) | (1u16 << b.member_index());
                assert_eq!(f.groups[0].made, made);
                assert_eq!(f.groups[0].count, 2);
            }
            _ => panic!("no SLIP-39 facts"),
        }
        assert!(crate::facts_of(c, Target::SlipSet, &[A, "zzz"]).is_none());
    }
}

mod taken_ids {
    use super::*;
    use crate::make::{Shape, convert};
    use faraday_app_test::test_compute;
    use faraday_keys::Keys;

    /// The identifier of the set a split made: the four characters after `ms1` and the threshold.
    fn identifier(made: crate::value::Value) -> String {
        let shown = made.display(&[], 0, &crate::value::WORDS).expect("a set");
        let at = shown.as_str().find("ms1").expect("a codex32 string");
        shown.as_str()[at + 4..at + 8].to_string()
    }

    /// Invariant: A codex32 set Convert splits never takes an identifier another set on the device carries: with one taken the set made has another.
    /// Regression: The split is passed no identifiers (the empty list) and so draws one a held set already has.
    /// Owner: app
    #[test]
    fn a_split_never_draws_a_taken_identifier() {
        let c = test_compute();
        let keys = super::aezeed::held_keys();
        let random = vec![5u8; faraday_keys::codex32_random_len(2)];
        let split = |taken: &[[u8; 4]]| {
            let shape = Shape {
                parts: 2,
                k: 2,
                n: 3,
                slip_t: 1,
                slip: &[(2, 3)],
                taken,
            };
            convert(
                &keys,
                c,
                Keys::AEZEED_SOURCE,
                Target::Codex32,
                &shape,
                &random,
            )
            .ok()
            .map(identifier)
        };
        let first = split(&[]).expect("a set");
        let bytes: [u8; 4] = first.as_bytes().try_into().expect("four characters");
        let again = split(&[bytes]).expect("a set");
        assert_ne!(first.to_ascii_lowercase(), again.to_ascii_lowercase());
    }

    /// Invariant: The identifiers taken are those the device's sets carry: a key loaded from a codex32 set gives its set's, once, and a key of words none.
    /// Regression: `taken::ids` misses the set of a key loaded from codex32, so a split draws an identifier already held.
    /// Owner: app
    #[test]
    fn the_taken_identifiers_are_the_held_sets_lower_case_and_once() {
        let words = view(&[TWELVE]);
        assert!(crate::taken::ids(&words.ctx().view).is_empty());
        let v = TestView::device()
            .with_selftest_passed()
            .with_key(seed(TWELVE))
            .with_codex32_key(&[NAME_A, NAME_C]);
        assert_eq!(crate::taken::ids(&v.ctx().view), vec![*b"name"]);
    }
}

/// Invariant: Save's SeedQR picture is the code labelled as main labelled it: "Seed" and the key's fingerprint over the word count and what the seed gives.
/// Regression: Save offered the bare code, so a printed SeedQR says nothing of whose seed it is or that it spends.
/// Owner: app
#[test]
fn the_saved_seedqr_names_its_seed_and_what_it_gives() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::SeedQr);
    let out = saved(&mut c, &v).expect("an offer");
    let ctx = v.ctx();
    let (grid, _) = ctx
        .view
        .session
        .keys()
        .seedqr_written(ctx.compute, 0, false, faraday_keys::Reveal::PaperForm)
        .expect("code");
    let f = fp(&v, 0).0;
    let title = format!("Seed {:02x}{:02x}{:02x}{:02x}", f[0], f[1], f[2], f[3]);
    let picture = faraday_organisms::labelled_png(
        ctx.compute,
        &grid,
        &title,
        &["12 words \u{b7} secret: spends"],
    );
    assert!(out.bytes.expose()[..] == picture.expose()[..]);
}

mod entry_cards {
    use super::*;
    use crate::Entry;
    use faraday_kernel::session::{AezeedRefusal, Change, ShareRefusal};
    use faraday_kernel::{AnyChange, ChangeFor, FactsChanged};
    use faraday_port::event::{KeyBy, Typed};
    use faraday_text::secret::SecretText;

    // LND's aezeed of the aezeed module: a published node.
    const LND: &str = "above judge emerge veteran reform crunch system all snap please \
        shoulder vault hurt city quarter cover enlist swear success suggest drink wagon enrich body";
    // SLIP-39's published vector 4, one share of its 2-of-3 set.
    const SHARE: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder \
        mustang wrist rescue view short owner flip making coding armed";

    type Ask = ChangeFor<FlowMsg<Step, Own>>;

    fn hw(key: Key) -> Typed {
        Typed {
            key,
            by: KeyBy::Hardware,
        }
    }

    /// `text` typed key by key through the route `to` names, as the runtime sends a field's keys.
    fn type_in(c: &mut Convert, v: &TestView, to: fn(Typed) -> Press, text: &str) -> Seen {
        let mut last = None;
        for ch in text.chars() {
            last = Some(press(c, v, to(hw(Key::Char(ch)))));
        }
        last.expect("something typed")
    }

    /// The one change a press asked of the session.
    fn asked(mut fx: Seen) -> Ask {
        assert_eq!(fx.changes.len(), 1, "one change asked");
        fx.changes.remove(0)
    }

    fn aezeed_answered(
        c: &mut Convert,
        v: &TestView,
        ask: Ask,
        answer: Result<Fingerprint, AezeedRefusal>,
    ) {
        let msg = done(ask, Answer::Session(Done::ReadAezeed(answer)));
        let _ = StepFlow::own(c, own_of(msg), &v.ctx());
    }

    /// Invariant: The aezeed way opens its card; the words and passphrase typed in its boxes are read on Read it or Enter; a refused read keeps them to be put right, and the read that holds the aezeed forgets them, closes the card and opens To.
    /// Regression: The aezeed could not be typed from Convert's From, or a refusal wiped the 24 words typed, or the words stayed in the flow after the session held the aezeed.
    /// Owner: app
    #[test]
    fn the_aezeed_card_reads_what_is_typed_and_forgets_it_once_held() {
        let v = view(&[TWELVE]);
        let mut c = Convert::new(None);
        let _ = press(&mut c, &v, Press::Ways(faraday_ways_in::Press::OtherForms));
        let _ = press(&mut c, &v, Press::Ways(faraday_ways_in::Press::Aezeed));
        assert!(c.entry == Some(Entry::Aezeed));
        assert!(
            drawn(&c, &v).contains(&(Press::Read, false)),
            "nothing typed"
        );
        let _ = type_in(&mut c, &v, Press::FieldKey, LND);
        let _ = press(
            &mut c,
            &v,
            Press::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::First,
            )),
        );
        let _ = type_in(&mut c, &v, Press::PassKey, "pw");
        // Enter in the passphrase reads.
        let ask = asked(press(&mut c, &v, Press::PassKey(hw(Key::Enter))));
        let (any, _) = faraday_app_test::changed(ask);
        let AnyChange::Session(Change::ReadAezeed(read)) = any else {
            panic!("the flow asks the session to read the aezeed");
        };
        assert_eq!((read.words.as_str(), read.passphrase.as_str()), (LND, "pw"));
        // Read it, drawn, asks again; this answer refuses the words.
        assert!(drawn(&c, &v).contains(&(Press::Read, true)));
        let ask = asked(press(&mut c, &v, Press::Read));
        aezeed_answered(&mut c, &v, ask, Err(AezeedRefusal::NotInList(3)));
        assert_eq!(
            c.ways.field().secret().as_str(),
            LND,
            "a refusal keeps the words"
        );
        assert!(c.entry == Some(Entry::Aezeed) && c.at == Step::From);
        // The answer that holds it forgets what was typed.
        let ask = asked(press(&mut c, &v, Press::Read));
        let fp = Fingerprint([1, 2, 3, 4]);
        aezeed_answered(&mut c, &v, ask, Ok(fp));
        assert!(c.entry.is_none() && c.ways.field().is_empty() && c.pass.is_empty());
        assert_eq!((c.key, c.aezeed, c.at), (Some(fp), true, Step::To));
    }

    /// Invariant: The SLIP-39 set's way opens its card; Tab completes the word typed to the one SLIP-39 word it can be, Enter gives the share to the session, and a held share empties the box for the next with the card still open. Practice refuses the way.
    /// Regression: A set could not be typed from Convert's From, Tab did nothing, or the share stayed in the box after the session held it.
    /// Owner: app
    #[test]
    fn the_set_card_completes_a_word_and_gives_the_share() {
        let v = TestView::device_on(Network::Testnet)
            .with_selftest_passed()
            .with_slip39_set(&[SHARE]);
        let way = Press::Ways(faraday_ways_in::Press::Form(
            faraday_forms::Form::Slip39.code(),
        ));
        assert_eq!(
            refused(&Convert::new(None), &TestView::demo(), way.clone()),
            Some(Refusal::Practice)
        );
        let mut c = Convert::new(None);
        let _ = press(&mut c, &v, way);
        assert!(c.entry == Some(Entry::Set));
        let _ = type_in(&mut c, &v, Press::FieldKey, &SHARE[..SHARE.len() - 1]);
        let _ = press(&mut c, &v, Press::FieldKey(hw(Key::Tab)));
        assert_eq!(c.ways.field().secret().as_str(), format!("{SHARE} "));
        let ask = asked(press(&mut c, &v, Press::FieldKey(hw(Key::Enter))));
        let (any, _) = faraday_app_test::changed(ask);
        let AnyChange::Session(Change::HoldShare(hold)) = any else {
            panic!("the flow asks the session to hold the share");
        };
        assert_eq!(hold.share.as_str(), SHARE);
        // Use this share, drawn, gives it again; this answer holds it.
        assert!(drawn(&c, &v).contains(&(Press::UseShare, true)));
        let ask = asked(press(&mut c, &v, Press::UseShare));
        let msg = done(
            ask,
            Answer::Session(Done::HoldShare(Ok::<(), ShareRefusal>(()))),
        );
        let _ = StepFlow::own(&mut c, own_of(msg), &v.ctx());
        assert!(c.set.is_some() && c.ways.field().is_empty());
        assert!(
            c.entry == Some(Entry::Set),
            "the card stays for the next share"
        );
    }

    /// Invariant: With a stick in, the aezeed way is refused and a key typed in an entry card goes nowhere (its words field is a secret field); a stick arriving closes the card open and forgets what it holds, and a lock empties its boxes.
    /// Regression: A stick arriving left typed aezeed words in the flow, or a key was typed into a card with a stick in (main ba111ecdb).
    /// Owner: app
    #[test]
    fn a_stick_closes_the_entry_cards_and_forgets_what_they_hold() {
        let v = view(&[TWELVE]);
        let stick = view(&[TWELVE]).with_stick_attached();
        let mut c = Convert::new(None);
        let _ = press(&mut c, &v, Press::Ways(faraday_ways_in::Press::Aezeed));
        let _ = type_in(&mut c, &v, Press::FieldKey, "above");
        let _ = type_in(&mut c, &stick, Press::FieldKey, "j");
        let _ = press(&mut c, &stick, Press::FieldKey(hw(Key::Backspace)));
        assert_eq!(
            c.ways.field().secret().as_str(),
            "above",
            "nothing typed goes in"
        );
        assert_eq!(
            refused(&c, &stick, Press::Ways(faraday_ways_in::Press::Aezeed)),
            Some(Refusal::Stick)
        );
        let _ = StepFlow::notice(&mut c, &Notice::Facts(FactsChanged::Sticks), &stick.ctx());
        assert!(c.entry.is_none() && c.ways.field().is_empty());
        // A lock empties both boxes.
        let _ = press(&mut c, &v, Press::Ways(faraday_ways_in::Press::Aezeed));
        let _ = type_in(&mut c, &v, Press::FieldKey, "above");
        let _ = type_in(&mut c, &v, Press::PassKey, "pw");
        AtLock::at_lock(&mut c);
        assert!(c.ways.field().is_empty() && c.pass.is_empty());
    }

    /// Invariant: Leaving From for To closes the entry card open and forgets what was typed in it, by the held aezeed's row, by Continue and by Your choices' To row, from the aezeed's card and from the set's: From shown again holds both boxes empty.
    /// Regression: The held row, Continue or Your choices' To row moved to To with typed aezeed words or a typed share still in the flow, after the From card that needed them was done.
    /// Owner: app
    #[test]
    fn leaving_from_forgets_what_the_entry_cards_hold() {
        // The session holds the aezeed (LND's sample is held on the test network), so its row is
        // drawn once From is answered.
        let v = TestView::device_on(Network::Testnet)
            .with_selftest_passed()
            .with_key(seed(TWELVE))
            .with_aezeed(LND);
        let fp = v
            .ctx()
            .view
            .session
            .keys()
            .source_info(faraday_keys::Keys::AEZEED_SOURCE)
            .map(|k| k.fingerprint)
            .expect("the aezeed is held");
        type Card = (Press, fn(Typed) -> Press, &'static str);
        let cards: [Card; 2] = [
            (
                Press::Ways(faraday_ways_in::Press::Aezeed),
                Press::FieldKey,
                "above judge",
            ),
            (
                Press::Ways(faraday_ways_in::Press::Form(
                    faraday_forms::Form::Slip39.code(),
                )),
                Press::FieldKey,
                "shadow pistol",
            ),
        ];
        // The three ways off From: the held row, Continue, and the To row of Your choices.
        for way_out in 0..3 {
            for (way, to, text) in &cards {
                // A flow that holds the aezeed, back on From.
                let mut c = Convert::new(None);
                let _ = press(&mut c, &v, Press::Ways(faraday_ways_in::Press::Aezeed));
                let _ = type_in(&mut c, &v, Press::FieldKey, LND);
                let ask = asked(press(&mut c, &v, Press::Read));
                aezeed_answered(&mut c, &v, ask, Ok(fp));
                assert!(matches!(StepFlow::back(&mut c), Back::Stepped));
                assert_eq!(c.at, Step::From);
                let _ = press(&mut c, &v, way.clone());
                let _ = type_in(&mut c, &v, *to, text);
                assert!(!c.ways.field().is_empty(), "typed");
                match way_out {
                    0 => {
                        assert!(drawn(&c, &v).contains(&(Press::Held, true)));
                        let _ = press(&mut c, &v, Press::Held);
                    }
                    1 => {
                        let _ = forward(&mut c, &v);
                    }
                    _ => assert!(StepFlow::open(&mut c, Step::To), "Your choices' To row"),
                }
                assert_eq!(c.at, Step::To);
                assert!(matches!(StepFlow::back(&mut c), Back::Stepped));
                assert!(c.entry.is_none() && c.ways.field().is_empty());
            }
        }
    }

    /// Invariant: Check my copy on a SeedQR or CompactSeedQR asks the camera, and the code scanned back is said to match only when it holds the key's own words; a scan answered off Result says nothing.
    /// Regression: Check my copy was refused on a code, so a printed SeedQR could not be checked; or any code scanned was said to match.
    /// Owner: app
    #[test]
    fn check_my_copy_scans_a_code_back_and_says_whether_it_is_the_one_made() {
        let v = view(&[ABOUT, TWELVE]);
        let mut idle = Convert::new(None);
        let _ = StepFlow::own(&mut idle, Own::Scanned(SecretText::of(SEEDQR)), &v.ctx());
        assert!(idle.found.is_none());

        let mut c = made(&v, 0, Target::SeedQr);
        assert_eq!(refused(&c, &v, Press::Check), None);
        let fx = press(&mut c, &v, Press::Check);
        assert!(matches!(
            fx.outs.as_slice(),
            [Out::Scan(faraday_kernel::ScanFor::CheckSeedQr {
                compact: false
            })]
        ));
        let _ = StepFlow::own(&mut c, Own::Scanned(SecretText::of(SEEDQR)), &v.ctx());
        assert_eq!(c.found, Some(true));
        let other = SEEDQR.replace("0003", "0004");
        let _ = StepFlow::own(&mut c, Own::Scanned(SecretText::of(&other)), &v.ctx());
        assert_eq!(c.found, Some(false));

        let mut c = made(&v, 0, Target::CompactSeedQr);
        let _ = press(&mut c, &v, Press::Check);
        // ABOUT's entropy is sixteen zero bytes: its CompactSeedQR's payload.
        let _ = StepFlow::own(&mut c, Own::ScannedCode(Bytes::new(vec![0; 16])), &v.ctx());
        assert_eq!(c.found, Some(true));
        let _ = StepFlow::own(&mut c, Own::ScannedCode(Bytes::new(vec![1; 16])), &v.ctx());
        assert_eq!(c.found, Some(false));
    }
}

/// Invariant: Showing the converted value works nothing out: the press that asks the device check, its answer and a note of the time count no costly work, the value having been made when the card was reached.
/// Regression: The value was converted again for the answer or for each message while it showed, a costly call on the path of a press that shows a secret.
/// Owner: app
#[test]
fn showing_the_value_works_nothing_out() {
    let v = view(&[TWELVE]);
    let mut c = made(&v, 0, Target::Words);
    faraday_app_test::forget_counts();
    opened(&mut c, &v);
    assert!(c.shown().is_some(), "the value shows");
    let _ = StepFlow::notice(
        &mut c,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time),
        &v.ctx(),
    );
    assert!(c.shown().is_some(), "the value still shows");
    assert_eq!(faraday_app_test::counted(), [], "nothing worked out");
}
