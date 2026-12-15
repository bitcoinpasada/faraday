//! New key made as SLIP-39 shares (main's `keygen_slip39`), walked as a person walks it: from
//! Tools to the key in the session, the shares read off the drawn card and the quiz answered by
//! the words drawn.

use faraday_crypto::work::Compute;
use faraday_kernel::Tool;
use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::dice_working::drawn;
use super::{KeysPress, Run, has, open_keys_page, understood};
use crate::{AppPress, Press};

/// A wide display, where every card is drawn whole or nearly so.
const WIDE: (u16, u16, u16) = (1280, 800, 160);
/// The Pi's panel.
const PANEL: (u16, u16, u16) = (480, 640, 286);

/// A press on New key's page.
fn new_key(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::KeyGen(p),
    )))
}

fn making(p: M) -> Press {
    new_key(FlowPress::Own(P::Making(p)))
}

fn onward() -> Press {
    new_key(FlowPress::continue_hit())
}

/// `p` pressed where it is drawn, the page turned to it.
#[track_caller]
fn press(run: &mut Run, p: &Press) {
    assert!(
        has(run, p) || drawn(run, |q| q == p),
        "the press is drawn: {:?}",
        run.texts()
    );
    run.touch(p);
    run.rest();
}

/// Every line the page draws, turned from its top to its foot, until turning on brings nothing new.
fn page(run: &mut Run) -> Vec<String> {
    run.wheel_until(&|_| false, -40);
    let mut last = run.texts();
    let mut seen = last.clone();
    let mut still = 0;
    for _ in 0..200 {
        run.input(Input::Wheel {
            at: run.over_the_page(900, 320),
            dx: 0,
            dy: 6,
        });
        run.rest();
        let now = run.texts();
        // A small turn may bring no new line in: the foot is where several in a row bring none.
        still = if now == last { still + 1 } else { 0 };
        if still == 6 {
            break;
        }
        seen.extend(now.iter().cloned());
        last = now;
    }
    seen
}

fn says(run: &mut Run, what: &str) -> bool {
    page(run).iter().any(|t| t.contains(what))
}

fn slip39_word(t: &str) -> bool {
    (0..1024u16).any(|i| faraday_bip::slip39::word(i) == t)
}

/// The share on the card, its words in order, read off the screen after Show words: each word
/// stands after its number.
fn share_drawn(run: &mut Run) -> Vec<String> {
    press(run, &making(M::Show));
    if run.sheets() > 0 {
        understood(run);
        run.rest();
    }
    let lines = page(run);
    (1..=20)
        .map(|n| {
            let n = n.to_string();
            lines
                .windows(2)
                .find(|w| w[0] == n && slip39_word(&w[1]))
                .map(|w| w[1].clone())
                .unwrap_or_else(|| panic!("word {n} of the share: {lines:?}"))
        })
        .collect()
}

/// The flips a person made: mixed, with no pattern the check would caution.
fn flips() -> String {
    (0..128u32)
        .map(|i| {
            if i.wrapping_mul(2_654_435_761) >> 31 == 1 {
                'H'
            } else {
                'T'
            }
        })
        .collect()
}

/// New key on its Coins entries for 2 of 3 shares of 20 words, from Tools.
fn on_the_entries(run: &mut Run, tool: Tool) {
    open_keys_page(run, tool);
    run.rest();
    if tool == Tool::NewKey {
        press(run, &new_key(FlowPress::Own(P::Others)));
        let shares = faraday_keygen::Start::Make(faraday_forms::Form::Slip39).index();
        press(run, &new_key(FlowPress::Own(P::Start(shares))));
    }
    assert!(says(run, "Any 2 of the 3 shares"), "the split at first");
    press(run, &onward());
    press(run, &making(M::Way(Way::Coins.index())));
}

/// The entries typed and the shares dealt, past Check, with each share read off the card and the
/// last one's Continue pressed: on the quiz.
fn dealt(run: &mut Run, tool: Tool) -> Vec<Vec<String>> {
    on_the_entries(run, tool);
    run.typed(&flips());
    run.rest();
    press(run, &onward());
    assert!(says(run, EN.create_longest_run), "the Check card's counts");
    press(run, &onward());
    (0..3)
        .map(|_| {
            let share = share_drawn(run);
            press(run, &onward());
            share
        })
        .collect()
}

/// The place of the word the quiz asks, from 0, and the slot of `share`'s word among its choices.
fn asked(run: &mut Run, share: &[String]) -> (usize, usize) {
    // The question and its choices stand at the card's head.
    run.wheel_until(&|_| false, -40);
    let lines = run.texts();
    let before = EN.keygen_which_is_word.split("{}").next().unwrap_or("");
    let at = lines
        .iter()
        .position(|t| t.starts_with(before) && t.ends_with('?'))
        .unwrap_or_else(|| panic!("the quiz asks: {lines:?}"));
    let place: usize = lines[at]
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .expect("a place");
    let choices: Vec<&String> = lines[at..]
        .iter()
        .filter(|t| slip39_word(t))
        .take(4)
        .collect();
    let slot = choices
        .iter()
        .position(|w| **w == share[place - 1])
        .unwrap_or_else(|| panic!("word {place} among {choices:?}"));
    (place - 1, slot)
}

/// Answers the word asked with the choice in `slot`.
fn answer(run: &mut Run, slot: usize) {
    press(run, &making(M::Pick(slot as u8)));
    press(run, &onward());
}

/// The fingerprint the page draws: a line of eight hex digits.
fn fingerprint(run: &mut Run) -> Option<String> {
    page(run)
        .into_iter()
        .find(|t| t.len() == 8 && t.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The fingerprint of the key `shares` restore, by the recovery checked against the standard's
/// published vectors: none of the code that deals a set.
#[expect(
    clippy::disallowed_methods,
    reason = "the test's own recovery, outside the app's count of costly work"
)]
fn recovered(shares: &[&Vec<String>]) -> String {
    let c = Compute::unchecked();
    let shares: Vec<faraday_bip::slip39::Share> = shares
        .iter()
        .map(|s| faraday_bip::slip39::Share::parse(&s.join(" ")).expect("a whole share"))
        .collect();
    let seed = faraday_keys::operations::slip39_seed(&c, &shares, b"").expect("a quorum");
    let fp = faraday_keys::identity::fingerprint_of_seed(&c, &seed).expect("a key");
    faraday_organisms::fp_text(fp.0).as_str().to_owned()
}

fn not_backed_up(run: &mut Run) -> bool {
    let home = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    )));
    if has(run, &home) {
        run.touch(&home);
        run.rest();
    }
    let of = EN.home_ways_not_backed.trim_start_matches("{} ");
    page(run)
        .iter()
        .any(|t| t.contains(of) || t.contains(EN.home_card_not_backed_up))
}

/// Invariant: New key deals 2 of 3 SLIP-39 shares of 20 words from the person's own flips, and the Tools tile opens on the same card; each share is read off its card, the quiz takes the words written down share by share, and the key then in the session is the one any two of the shares read restore, with nothing left to back up.
/// Regression: The shares drawn were of another key than the one added, or the quiz asked words of no share, so a person kept a backup that restores nothing.
/// Owner: app
#[test]
fn shares_made_and_quizzed_restore_the_key_in_the_session() {
    for tool in [Tool::NewKey, Tool::NewShares] {
        let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
        run.fixtures.randomness([0x5a; 32]);
        run.watch_text();
        let shares = dealt(&mut run, tool);
        for share in &shares {
            for _ in 0..share.len() {
                let (_, slot) = asked(&mut run, share);
                answer(&mut run, slot);
            }
        }
        assert!(
            says(&mut run, "All 3 shares right"),
            "{tool:?}: {:?}",
            run.texts()
        );
        press(&mut run, &onward());
        let key = fingerprint(&mut run).expect("the key made, on its card");
        for pair in [[0, 1], [0, 2], [1, 2]] {
            assert_eq!(
                recovered(&pair.map(|i| &shares[i])),
                key,
                "{tool:?}: shares {pair:?}"
            );
        }
        assert!(!not_backed_up(&mut run), "{tool:?}: its backup was checked");
    }
}

/// Invariant: With the quiz skipped the key is added and waits for its backup, and two of its shares typed into Add a key release it.
/// Regression: The shares typed back were refused as a key already loaded, so the key could never be let go (main's `form_key`).
/// Owner: app
#[test]
fn a_skipped_quiz_leaves_the_key_waiting_until_its_shares_are_typed_back() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.fixtures.randomness([0x5a; 32]);
    run.watch_text();
    let shares = dealt(&mut run, Tool::NewShares);
    press(&mut run, &making(M::Skip));
    assert!(says(&mut run, EN.keygen_skip_and_add), "what Skip does");
    press(&mut run, &making(M::Skip));
    press(&mut run, &onward());
    assert!(fingerprint(&mut run).is_some(), "the key is added");
    assert!(not_backed_up(&mut run), "it waits: {:?}", run.texts());

    open_keys_page(&mut run, Tool::AddKey);
    run.rest();
    let add = |p: faraday_add_key::Press| {
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::AddKey(p),
        )))
    };
    let on_ways = |is: &dyn Fn(&faraday_ways_in::Press) -> bool, p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                KeysPress::AddKey(faraday_add_key::Press::Ways(w))
            ))) if is(w)
        )
    };
    let slip39 = faraday_forms::Form::Slip39.code();
    let form = |p: &Press| {
        on_ways(
            &|w| matches!(w, faraday_ways_in::Press::Form(c) if *c == slip39),
            p,
        )
    };
    let others = |p: &Press| on_ways(&|w| matches!(w, faraday_ways_in::Press::OtherForms), p);
    if !drawn(&mut run, form) {
        assert!(drawn(&mut run, others), "Other forms");
        run.touch_where(others);
        run.rest();
    }
    assert!(drawn(&mut run, form), "the SLIP-39 form");
    run.touch_where(form);
    run.rest();
    for share in [&shares[2], &shares[0]] {
        run.typed(&share.join(" "));
        run.rest();
        press(&mut run, &add(faraday_add_key::Press::Part));
    }
    press(&mut run, &add(faraday_add_key::Press::Recover));
    assert!(
        !not_backed_up(&mut run),
        "its shares typed back release it: {:?}",
        run.texts()
    );
}

/// A second passes with the system giving `answers` more answers and then none.
fn a_second_with(run: &mut Run, answers: usize) {
    run.fixtures.randomness_times([0x5a; 32], answers);
    run.fixtures.advance(1_000);
    run.rest();
}

/// Invariant: While the system's randomness is late the shares wait to be dealt; a right answer on a share's last word is kept while the next share's order waits for its bytes, and that quiz opens by itself when they come.
/// Regression: The tap that passed a share was dropped when the random bytes came late and had to be made again, or a quiz began in a fixed order; main 311d293ea
/// Owner: app
#[test]
fn a_share_passed_stays_passed_while_the_next_quiz_waits_for_randomness() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.watch_text();
    on_the_entries(&mut run, Tool::NewShares);
    run.typed(&flips());
    run.rest();
    press(&mut run, &onward());
    assert!(says(&mut run, EN.waiting_for_randomness), "the split waits");
    // One answer a second: none is left over when the shares are dealt.
    for _ in 0..12 {
        if run.texts().join(" ").contains(EN.create_longest_run) {
            break;
        }
        a_second_with(&mut run, 1);
    }
    assert!(says(&mut run, EN.create_longest_run), "dealt, on Check");
    press(&mut run, &onward());
    let shares: Vec<Vec<String>> = (0..3)
        .map(|_| {
            let share = share_drawn(&mut run);
            press(&mut run, &onward());
            share
        })
        .collect();
    assert!(
        says(&mut run, EN.waiting_for_randomness),
        "no quiz begins yet: {:?}",
        run.texts()
    );
    a_second_with(&mut run, 1);
    for _ in 0..20 {
        let (_, slot) = asked(&mut run, &shares[0]);
        answer(&mut run, slot);
    }
    let lines = page(&mut run);
    assert!(
        lines
            .iter()
            .any(|t| t.contains("Share 1 of 3 \u{00b7} 20 of 20 right")),
        "the last word counts: {lines:?}"
    );
    assert!(lines.iter().any(|t| t == EN.waiting_for_randomness));
    a_second_with(&mut run, 1);
    assert!(
        says(&mut run, "Share 2 of 3 \u{00b7} 0 of 20 right"),
        "the next share is asked: {:?}",
        run.texts()
    );
    let (_, slot) = asked(&mut run, &shares[1]);
    answer(&mut run, slot);
    assert!(says(&mut run, "Share 2 of 3 \u{00b7} 1 of 20 right"));
}

/// Invariant: Where the system gives no randomness for the split no share is dealt and the flips stay in, on the Pi's panel; the same Continue deals them once it does.
/// Regression: The entries were lost, or shares were dealt with fixed bytes in place of random ones.
/// Owner: app
#[test]
fn a_split_without_randomness_keeps_the_entries() {
    let mut run = Run::start_at(PANEL.0, PANEL.1, PANEL.2);
    run.watch_text();
    on_the_entries(&mut run, Tool::NewShares);
    for c in flips().chars() {
        let flip = making(M::Flip(c == 'H'));
        if !has(&run, &flip) {
            run.scroll_to(&flip);
        }
        run.touch(&flip);
    }
    run.rest();
    press(&mut run, &onward());
    run.fixtures.advance(61_000);
    run.rest();
    let lines = page(&mut run);
    assert!(
        lines.iter().any(|t| t.contains("128 of 128")),
        "the flips stay: {lines:?}"
    );
    assert!(!lines.iter().any(|t| t == EN.waiting_for_randomness));
    run.fixtures.randomness([0x5a; 32]);
    run.fixtures.advance(1_000);
    run.rest();
    press(&mut run, &onward());
    assert!(
        says(&mut run, EN.create_longest_run),
        "dealt, on Check: {:?}",
        run.texts()
    );
}

/// Invariant: A wrong answer in the quiz offers Show the words, which opens the share the quiz asks with its words hidden until shown.
/// Regression: The person who wrote a word down wrong had no way back to the words, or was shown another share than the one asked.
/// Owner: app
#[test]
fn a_wrong_answer_leads_back_to_the_share_asked() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.fixtures.randomness([0x5a; 32]);
    run.watch_text();
    let shares = dealt(&mut run, Tool::NewShares);
    let (_, slot) = asked(&mut run, &shares[0]);
    answer(&mut run, (slot + 1) % 4);
    assert!(says(&mut run, EN.keygen_not_that_one));
    press(&mut run, &new_key(FlowPress::Own(P::Review)));
    let lines = page(&mut run);
    assert!(
        lines.iter().any(|t| t.contains("1 of 3 \u{00b7} 2 needed")),
        "share 1, which the quiz asks: {lines:?}"
    );
    assert!(
        !lines.iter().any(|t| shares[0].contains(t)),
        "its words wait for Show words"
    );
    assert_eq!(share_drawn(&mut run), shares[0]);
}

/// Invariant: The randomness check stands on New key's Entries card for words once the last roll is in: a run of one face is cautioned, Roll again empties the entries, and entries with nothing odd are called fair.
/// Regression: A person who rolled a loaded die was told nothing before the words were made.
/// Owner: app
#[test]
fn the_entries_card_checks_the_randomness() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.watch_text();
    open_keys_page(&mut run, Tool::NewKey);
    for p in [
        FlowPress::Own(P::Start(0)),
        FlowPress::Own(P::Making(M::Words(12))),
        FlowPress::Own(P::Making(M::Way(Way::Coins.index()))),
    ] {
        press(&mut run, &new_key(p));
    }
    run.typed(&"T".repeat(128));
    run.rest();
    assert!(says(&mut run, EN.keygen_caution_long_run));
    press(&mut run, &making(M::Again));
    assert!(says(&mut run, "0 of 128"), "started over");
    run.typed(&flips());
    run.rest();
    let lines = page(&mut run);
    assert!(
        lines.iter().any(|t| t == EN.keygen_fair_no_cautions),
        "{lines:?}"
    );
    assert!(!has(&run, &making(M::Again)), "nothing to roll again for");
}
