//! New key made as SLIP-39 shares (main's `keygen_slip39`), walked as a person walks it: from
//! Tools to the key in the session, the shares read off the drawn card and the quiz answered by
//! the words drawn.

use faraday_crypto::work::Compute;
use faraday_kernel::Tool;
use faraday_key_making::{Press as M, Way};
use faraday_keygen::{Press as P, Step};
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::dice_working::drawn;
use super::{KeysPress, Run, Scripted, has, open_keys_page, understood};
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

/// Turns the page from its top to its foot until a frame's lines are what `enough` asks for, and
/// says whether one was. A turn is well under the window's height, so each line is in some frame.
fn turned(run: &mut Run, enough: &mut dyn FnMut(&[String]) -> bool) -> bool {
    run.wheel_until(&|_| false, -40);
    let mut last = run.texts();
    if enough(&last) {
        return true;
    }
    let mut still = 0;
    let x = if run.size.0 < 900 { 240 } else { 900 };
    for _ in 0..100 {
        run.input(Input::Wheel {
            at: run.over_the_page(x, 320),
            dx: 0,
            dy: 40,
        });
        run.rest();
        let now = run.texts();
        // The foot is where two turns in a row bring nothing new.
        still = if now == last { still + 1 } else { 0 };
        if still == 2 {
            break;
        }
        if enough(&now) {
            return true;
        }
        last = now;
    }
    false
}

/// Every line the page draws, turned from its top to its foot.
fn page(run: &mut Run) -> Vec<String> {
    let mut seen = Vec::new();
    turned(run, &mut |lines| {
        seen.extend_from_slice(lines);
        false
    });
    seen
}

/// Whether a line of the page `is`: in the frame as it stands, else turned to.
fn line_on_page(run: &mut Run, is: impl Fn(&str) -> bool) -> bool {
    let mut any = |lines: &[String]| lines.iter().any(|t| is(t));
    any(&run.texts()) || turned(run, &mut any)
}

fn says(run: &mut Run, what: &str) -> bool {
    line_on_page(run, |t| t.contains(what))
}

fn slip39_word(t: &str) -> bool {
    (0..1024u16).any(|i| faraday_bip::slip39::word(i) == t)
}

/// The share on the card, its words in order, read off the screen after Show words: each word
/// stands after its number.
fn share_drawn(run: &mut Run) -> Vec<String> {
    share_of(run, 20)
}

/// [`share_drawn`] for a share of `words` words.
fn share_of(run: &mut Run, words: usize) -> Vec<String> {
    press(run, &making(M::Show));
    if run.sheets() > 0 {
        understood(run);
        run.rest();
    }
    let mut read: Vec<Option<String>> = vec![None; words];
    turned(run, &mut |lines| {
        for (n, word) in (1..).zip(&mut read) {
            if word.is_none() {
                let n = format!("{n}");
                *word = lines
                    .windows(2)
                    .find(|w| w[0] == n && slip39_word(&w[1]))
                    .map(|w| w[1].clone());
            }
        }
        read.iter().all(Option::is_some)
    });
    (1..)
        .zip(read)
        .map(|(n, word)| word.unwrap_or_else(|| panic!("word {n} of the share: {:?}", run.texts())))
        .collect()
}

/// The flips a person made: mixed, with no pattern the check would caution.
fn flips() -> String {
    flips_of(128)
}

/// `n` such flips.
fn flips_of(n: u32) -> String {
    (0..n)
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
    let before = EN.keygen_which_is_word.split("{}").next().unwrap_or("");
    let question = |lines: &[String]| {
        lines
            .iter()
            .position(|t| t.starts_with(before) && t.ends_with('?'))
    };
    let mut lines = run.texts();
    let whole = question(&lines)
        .is_some_and(|at| lines[at..].iter().filter(|t| slip39_word(t)).count() >= 4);
    if !whole {
        // The question and its choices stand at the card's head.
        run.wheel_until(&|_| false, -40);
        lines = run.texts();
    }
    let at = question(&lines)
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
pub(super) fn fingerprint(run: &mut Run) -> Option<String> {
    let mut found = None;
    turned(run, &mut |lines| {
        found = lines
            .iter()
            .find(|t| t.len() == 8 && t.chars().all(|c| c.is_ascii_hexdigit()))
            .cloned();
        found.is_some()
    });
    found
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

pub(super) fn not_backed_up(run: &mut Run) -> bool {
    let home = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    )));
    if has(run, &home) {
        run.touch(&home);
        run.rest();
    }
    let of = EN.home_ways_not_backed.trim_start_matches("{} ");
    line_on_page(run, |t| {
        t.contains(of) || t.contains(EN.home_card_not_backed_up)
    })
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

/// A press on Add a key.
fn add(p: faraday_add_key::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::AddKey(p),
    )))
}

/// Add a key from Tools, on `form`.
fn add_a_key_on(run: &mut Run, form: faraday_forms::Form) {
    open_keys_page(run, Tool::AddKey);
    run.rest();
    let on_ways = |is: &dyn Fn(&faraday_ways_in::Press) -> bool, p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                KeysPress::AddKey(faraday_add_key::Press::Ways(w))
            ))) if is(w)
        )
    };
    let code = form.code();
    let form = |p: &Press| {
        on_ways(
            &|w| matches!(w, faraday_ways_in::Press::Form(c) if *c == code),
            p,
        )
    };
    let others = |p: &Press| on_ways(&|w| matches!(w, faraday_ways_in::Press::OtherForms), p);
    if !drawn(run, form) {
        assert!(drawn(run, others), "Other forms");
        run.touch_where(others);
        run.rest();
    }
    assert!(drawn(run, form), "the form typed");
    run.touch_where(form);
    run.rest();
}

/// Shares typed into Add a key's SLIP-39 form, and Add key pressed.
fn typed_back(run: &mut Run, shares: &[&Vec<String>]) {
    add_a_key_on(run, faraday_forms::Form::Slip39);
    for share in shares {
        run.typed(&share.join(" "));
        run.rest();
        press(run, &add(faraday_add_key::Press::Part));
    }
    press(run, &add(faraday_add_key::Press::Recover));
}

/// The shares made, read and not quizzed: Skip pressed twice, and the key added, which waits for
/// its backup.
fn skipped(run: &mut Run) {
    press(run, &making(M::Skip));
    press(run, &making(M::Skip));
    press(run, &onward());
    assert!(fingerprint(run).is_some(), "the key is added");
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

    typed_back(&mut run, &[&shares[2], &shares[0]]);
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
/// Regression: The entries were lost, or no press was left that deals the shares.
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

/// The one stick of the test's kit, put in or taken out.
fn plug(run: &mut Run, put_in: bool) {
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    run.fixtures.input(&[Scripted::Stick(stick, put_in)]);
    run.settle();
    run.rest();
}

/// Invariant: A stick put in while a share is on screen, or while the quiz asks a word of one, takes every word of it off the screen; with the stick out the share waits behind Show words and the quiz goes on.
/// Regression: The share, or the quiz's choices with the right word among them, stood on screen with a stick in.
/// Owner: app
#[test]
fn a_stick_put_in_takes_a_share_and_the_quiz_off_the_screen() {
    let kit = super::Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, WIDE.0, WIDE.1, WIDE.2);
    plug(&mut run, false);
    run.fixtures.randomness([0x5a; 32]);
    run.watch_text();
    on_the_entries(&mut run, Tool::NewShares);
    run.typed(&flips());
    run.rest();
    press(&mut run, &onward());
    press(&mut run, &onward());
    let share = share_drawn(&mut run);
    let shown = |run: &Run| run.texts().iter().any(|t| share.contains(t));
    run.wheel_until(&|_| false, -40);
    assert!(shown(&run), "the share is on screen");
    plug(&mut run, true);
    assert!(!shown(&run), "a stick is in: {:?}", run.texts());
    plug(&mut run, false);
    assert!(!shown(&run), "hidden until shown again: {:?}", run.texts());
    for _ in 0..3 {
        press(&mut run, &onward());
    }
    let (_, slot) = asked(&mut run, &share);
    plug(&mut run, true);
    assert!(
        !run.texts().iter().any(|t| slip39_word(t)),
        "no choice is drawn: {:?}",
        run.texts()
    );
    plug(&mut run, false);
    let (_, again) = asked(&mut run, &share);
    assert_eq!(again, slot, "the same word is asked");
    answer(&mut run, slot);
    assert!(says(&mut run, "1 of 20 right"));
}

/// Invariant: A mix of dice and coins whose split had no randomness, because none came or a stick was put in while it was awaited, keeps Continue on Entries, and that press deals the shares with nothing entered again, on the Pi's panel.
/// Regression: The mix's last source was taken before the split failed, so Entries drew no Continue and the person could only enter 128 flips again.
/// Owner: app
#[test]
fn a_mix_whose_split_had_no_randomness_goes_on_with_the_same_press() {
    for by_stick in [false, true] {
        let kit = super::Kit::with_an_empty_stick();
        let mut run = Run::start_kit(&kit.0, PANEL.0, PANEL.1, PANEL.2);
        plug(&mut run, false);
        run.watch_text();
        open_keys_page(&mut run, Tool::NewShares);
        run.rest();
        press(&mut run, &onward());
        press(&mut run, &making(M::Way(Way::Mix.index())));
        press(&mut run, &making(M::Member(0)));
        press(&mut run, &making(M::Member(1)));
        press(&mut run, &onward());
        run.typed(&"35142".repeat(10));
        run.rest();
        press(&mut run, &onward());
        run.typed(&flips());
        run.rest();
        press(&mut run, &onward());
        assert!(!drawn(&mut run, |p| *p == onward()), "the split waits");
        if by_stick {
            plug(&mut run, true);
            plug(&mut run, false);
        } else {
            run.fixtures.advance(61_000);
            run.rest();
        }
        run.fixtures.randomness([0x5a; 32]);
        run.fixtures.advance(1_000);
        run.rest();
        press(&mut run, &onward());
        assert!(
            !says(&mut run, "0 of 128") && drawn(&mut run, |p| *p == onward()),
            "dealt, on Check: {:?}",
            run.texts()
        );
        press(&mut run, &onward());
        assert_eq!(share_drawn(&mut run).len(), 20, "the first share");
    }
}

/// A wallet's backup with its keys made and no stick written, as the backup flow keeps it across a
/// lock: `fp` is the key it keeps until the last one is.
fn a_wallets_backup_open(fp: &str) -> (faraday_text::Text, faraday_port::bytes::Bytes) {
    let body = format!(
        "version\t3\nflow\tw\t5\t1\t0\tqwer1234\tSavings\t1\nplan\t0\t\t0\t0\tp\n\
         wallet\tqwer1234\tSavings\t{fp}\nwid\t{id}\nwbase\t{fp}\nwshape\t1\t1\t0\t1\t0\t0\n\
         wseed\t{fp}\t1\t0\t0\nplace\t0\t0\nvault\t0\t0\tvault.fvault\t{salt}\t0\t\t\t1\t\n\
         slot\t0\tp0\nseal\t0\tvault.fvault\t12\t{salt}\n",
        id = "ab".repeat(32),
        salt = "09".repeat(32),
    );
    (
        faraday_text::Text::of("backup_flow.kept"),
        faraday_port::bytes::Bytes::new(body.into_bytes()),
    )
}

/// Invariant: After a lock the key made here is held again when its shares are typed, and typed once more they release it, except where a wallet's backup keeps the key until its sticks are written: then it waits on.
/// Regression: The shares typed back ended the wallet backup's hold too, so the key signed before its backup was written.
/// Owner: app
#[test]
fn shares_typed_back_never_release_a_key_a_wallets_backup_keeps() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.fixtures.randomness([0x5a; 32]);
    run.watch_text();
    let shares = dealt(&mut run, Tool::NewShares);
    skipped(&mut run);
    let fp = fingerprint(&mut run).expect("the key").to_lowercase();
    super::backup_flow_way_in::lock_now(&mut run);
    for open in [false, true] {
        let mut carry = super::backup_flow_way_in::kept_by(&run);
        if open {
            let backup = a_wallets_backup_open(&fp);
            carry.kept.retain(|(name, _)| *name != backup.0);
            carry.kept.push(backup);
        }
        let mut next = super::backup_flow_way_in::started_given(carry, Some([0x5a; 32]));
        typed_back(&mut next, &[&shares[0], &shares[1]]);
        assert!(not_backed_up(&mut next), "held again: {:?}", next.texts());
        typed_back(&mut next, &[&shares[1], &shares[2]]);
        assert_eq!(
            not_backed_up(&mut next),
            open,
            "a backup open: {open}; {:?}",
            next.texts()
        );
    }
}

/// Invariant: A key made here goes on waiting when the shares of another key are typed into Add a key, which adds that key, and when its own secret is typed as hex, which is refused as a key already loaded.
/// Regression: Any key of the session typed again ended the wait, so a key no one had read a backup of could sign.
/// Owner: app
#[test]
fn only_its_own_shares_release_a_key_that_waits() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.fixtures.randomness([0x5a; 32]);
    run.watch_text();
    let shares = dealt(&mut run, Tool::NewShares);
    skipped(&mut run);
    let made = fingerprint(&mut run).expect("the key");

    let (others, secret) = shares_elsewhere(&shares);
    typed_back(&mut run, &[&others[0], &others[1]]);
    assert!(
        not_backed_up(&mut run),
        "another key's shares: {:?}",
        run.texts()
    );
    let both = [made, recovered(&[&others[0], &others[1]])];
    for fp in both {
        assert!(says(&mut run, &fp), "{fp} is loaded: {:?}", run.texts());
    }

    add_a_key_on(&mut run, faraday_forms::Form::HexSeed);
    run.typed(&secret);
    run.rest();
    press(&mut run, &add(faraday_add_key::Press::Recover));
    assert!(
        says(&mut run, "already"),
        "the same secret as hex is refused: {:?}",
        run.texts()
    );
    assert!(not_backed_up(&mut run), "and releases nothing");
}

/// Two shares of a key made elsewhere, and the secret of `mine` as hex digits.
#[expect(
    clippy::disallowed_methods,
    reason = "the test's own sets, outside the app's count of costly work"
)]
fn shares_elsewhere(mine: &[Vec<String>]) -> (Vec<Vec<String>>, String) {
    let c = Compute::unchecked();
    let mine: Vec<faraday_bip::slip39::Share> = mine[..2]
        .iter()
        .map(|s| faraday_bip::slip39::Share::parse(&s.join(" ")).expect("a whole share"))
        .collect();
    let secret = faraday_keys::operations::slip39_seed(&c, &mine, b"").expect("a quorum");
    let mut out: Vec<faraday_bip::slip39::Share> = Vec::new();
    out.resize_with(2, Default::default);
    let mut n = 0u8;
    faraday_keys::words::slip39_split(
        &c,
        &[0x33; 16],
        77,
        2,
        2,
        &mut |b: &mut [u8]| {
            for b in b {
                n = n.wrapping_add(59);
                *b = n;
            }
        },
        &mut out,
    )
    .expect("a split");
    let words = out
        .iter()
        .map(|s| {
            s.indices()
                .iter()
                .map(|&i| faraday_bip::slip39::word(i).to_owned())
                .collect()
        })
        .collect();
    let hex = secret.iter().map(|b| format!("{b:02x}")).collect();
    (words, hex)
}

/// Invariant: Once the key of the shares is added, the result card's Your choices still reads the split, the entries, the cautions, the shares and the quiz, and no card before it opens again: no share can be read off New key any more, Back included.
/// Regression: The secret and every share stayed in New key after the key was added, or went and left rows that read nought of them.
/// Owner: app
#[test]
fn the_result_card_keeps_the_choices_and_none_of_the_shares() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.fixtures.randomness([0x5a; 32]);
    run.watch_text();
    let shares = dealt(&mut run, Tool::NewShares);
    skipped(&mut run);
    let lines = run.texts();
    for row in [
        "2 of 3",
        "128 of 128",
        EN.keygen_no_cautions,
        "3 shares",
        EN.keygen_quiz_skipped,
    ] {
        assert!(lines.iter().any(|t| t.contains(row)), "{row}: {lines:?}");
    }
    for step in [Step::Check, Step::Words, Step::Quiz] {
        run.touch(&new_key(FlowPress::Open(step)));
        run.rest();
        assert!(
            has(&run, &new_key(FlowPress::Own(P::Another))),
            "{step:?} opens no more: {:?}",
            run.texts()
        );
    }
    run.input(Input::Back);
    run.rest();
    open_keys_page(&mut run, Tool::NewKey);
    let lines = page(&mut run);
    assert!(
        !lines.iter().any(|t| shares.concat().contains(t)),
        "no word of a share: {lines:?}"
    );
}

/// Invariant: Shares of 33 words split 3 of 5 are dealt from 256 flips, any three of them restore the key then in the session, and going back to the entries after the shares were read takes the person through Check and the new shares again before a quiz.
/// Regression: The shares read before the entries changed counted for the new ones, so the quiz opened empty with no way on.
/// Owner: app
#[test]
fn new_entries_after_the_shares_were_read_deal_and_show_new_shares() {
    let mut run = Run::start_at(WIDE.0, WIDE.1, WIDE.2);
    run.fixtures.randomness([0x5a; 32]);
    run.watch_text();
    open_keys_page(&mut run, Tool::NewShares);
    run.rest();
    for p in [M::Words(33), M::Dealt(1), M::Dealt(1), M::Needed(1)] {
        press(&mut run, &making(p));
    }
    assert!(says(&mut run, "Any 3 of the 5 shares"));
    press(&mut run, &onward());
    press(&mut run, &making(M::Way(Way::Coins.index())));
    run.typed(&flips_of(256));
    run.rest();
    press(&mut run, &onward());
    press(&mut run, &onward());
    let first = fingerprint(&mut run).expect("the shares' key");
    for _ in 0..5 {
        press(&mut run, &onward());
    }
    assert!(says(&mut run, "Share 1 of 5"), "the quiz begins");
    press(&mut run, &new_key(FlowPress::Open(Step::Enter)));
    press(&mut run, &making(M::Undo));
    let other = if flips_of(256).ends_with('T') {
        "H"
    } else {
        "T"
    };
    run.typed(other);
    run.rest();
    press(&mut run, &onward());
    for step in [Step::Words, Step::Quiz] {
        run.touch(&new_key(FlowPress::Open(step)));
        run.rest();
        assert!(
            says(&mut run, EN.create_longest_run),
            "{step:?} waits for the new shares to be read: {:?}",
            run.texts()
        );
    }
    press(&mut run, &onward());
    let shares: Vec<Vec<String>> = (0..5)
        .map(|n| {
            let share = if n < 4 {
                share_of(&mut run, 33)
            } else {
                Vec::new()
            };
            press(&mut run, &onward());
            share
        })
        .collect();
    skipped(&mut run);
    let fp = fingerprint(&mut run).expect("the key");
    assert_ne!(fp, first, "the shares of other entries");
    for three in [[0, 1, 2], [3, 2, 0]] {
        assert_eq!(recovered(&three.map(|i| &shares[i])), fp);
    }
}
