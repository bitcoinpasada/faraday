//! The part's messages and what each does to the making.

use core::fmt;

use faraday_kernel::session::{Draw, DrawDevice, NoRandomness};
use faraday_kernel::{Ctx, Effects, Message, Never};
use faraday_port::bytes::Bytes;

use crate::state::State;
use crate::way::Way;

/// What a press on the part sends; its owner's `Press` holds it. A press that carries an entry
/// (a face, a flip, a card, a digit) prints its name only, never the entry.
#[derive(Clone, PartialEq)]
pub enum Press {
    /// A word count, by its value.
    Words(u8),
    /// An option of the Randomness card, by its place in `WAYS`.
    Way(u8),
    /// A source of the mix taken in or left out, by its place in `MEMBERS`.
    Member(u8),
    /// A die's face.
    Roll(u8),
    /// A coin: heads is true.
    Flip(bool),
    /// A die's face read as a flip.
    DieFlip(u8),
    /// A card's rank picked.
    Rank(u8),
    /// A card's suit picked: with the rank, a draw.
    Suit(u8),
    /// A hex digit.
    Hex(char),
    /// Takes the last entry back.
    Undo,
    /// Forgets the entries of the source.
    Clear,
    /// Done with the entries: makes the words.
    Finish,
    /// Roll again: forgets every entry and starts the source over, after its cautions.
    Again,
    /// Asks this device's generator for its bytes.
    Draw,
    /// Shows or hides the words.
    Show,
    /// A choice of the quiz.
    Pick(u8),
    /// Answers the quiz with the choice checked.
    Answer,
    /// Asks the word again after a wrong answer.
    Retry,
    /// Skip the quiz: the first press asks, the second skips.
    Skip,
    /// Takes the ask to skip back.
    SkipNot,
    /// Typed (true) or Buttons chosen for dice and flips.
    Typing(bool),
    /// Opens the BIP-39 list at a word of the key, by its number, or closes it (none). The
    /// number is a word of the key: printed by name only.
    List(Option<u16>),
    /// Words so far opened as its own page (the Pi's panel), or closed.
    WordsPage(bool),
    /// Steps the shares needed of a key made as SLIP-39 shares.
    Needed(i8),
    /// Steps the shares dealt.
    Dealt(i8),
    /// Turns to the share before or after the one on screen.
    Share(i8),
    /// A press on the computer's die.
    Roller(faraday_dice::Act),
    /// A key typed into the number of rolls a click of the die makes.
    Count(faraday_port::event::Key),
    /// The strip's info button: the Guide opens where the dice's rules are. The step that offers
    /// it takes it; the making keeps nothing.
    Guide,
}

impl fmt::Debug for Press {
    /// The variant's name and nothing it carries: a roll is an entry of the key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Press::Words(_) => "Words",
            Press::Way(_) => "Way",
            Press::Member(_) => "Member",
            Press::Roll(_) => "Roll",
            Press::Flip(_) => "Flip",
            Press::DieFlip(_) => "DieFlip",
            Press::Rank(_) => "Rank",
            Press::Suit(_) => "Suit",
            Press::Hex(_) => "Hex",
            Press::Undo => "Undo",
            Press::Clear => "Clear",
            Press::Finish => "Finish",
            Press::Again => "Again",
            Press::Draw => "Draw",
            Press::Show => "Show",
            Press::Pick(_) => "Pick",
            Press::Answer => "Answer",
            Press::Retry => "Retry",
            Press::Skip => "Skip",
            Press::SkipNot => "SkipNot",
            Press::Typing(_) => "Typing",
            Press::List(_) => "List",
            Press::WordsPage(_) => "WordsPage",
            Press::Roller(_) => "Roller",
            Press::Count(_) => "Count",
            Press::Guide => "Guide",
            Press::Needed(_) => "Needed",
            Press::Dealt(_) => "Dealt",
            Press::Share(_) => "Share",
        };
        f.write_str(name)
    }
}

/// The messages of the key-making part.
#[derive(Message)]
pub enum Msg {
    /// A press on the part. The entries it carries are secrets: withheld from the log.
    #[withheld]
    Press(Press),
    /// The passphrase pair's own messages.
    Pass(faraday_pass_field::Msg),
    /// This device's generator answered the press that asked (`session::DrawDevice`): 32 bytes, or why
    /// there are none. Never taken unasked.
    #[withheld]
    Drawn(Result<Bytes, NoRandomness>),
    /// The session's randomness for the computer's die: the rolls a click waits for.
    #[withheld]
    Rolled(Result<Bytes, NoRandomness>),
    /// The session's randomness for the quiz's order, drawn when the words were done with.
    #[withheld]
    QuizSeed(Result<Bytes, NoRandomness>),
    /// The session's randomness for the split of a key made as SLIP-39 shares: its identifier and
    /// the shares' random parts.
    #[withheld]
    Split(Result<Bytes, NoRandomness>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// Handles one message and gives the effects. With a stick in (`Facts::stick_in`) nothing secret
/// is taken or shown: no entry, typed character or generator answer is taken, and nothing that
/// would show the working, the words or the quiz opens; only what closes them is (SECURITY-MODEL,
/// "A stick plugged in while a vault is open"). Every owner of a making goes through here, so none
/// has a gate of its own to forget.
pub fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    if cx.view.facts.stick_in() && !taken_with_a_stick(&msg) {
        // A generator's answer asked before the stick came is dropped, never turned into words:
        // the person asks again once the stick is out.
        if matches!(msg, Msg::Drawn(_)) {
            state.device_dropped();
        }
        if matches!(msg, Msg::Split(_)) {
            state.split_refused();
        }
        // The rolls that waited for it end where they are.
        if matches!(msg, Msg::Rolled(_)) {
            state.die.asked = false;
            state.die.roller.stop();
        }
        return Effects::none();
    }
    // A press elsewhere takes the keys back from the die's number.
    if matches!(&msg, Msg::Press(p) if !matches!(p, Press::Roller(_) | Press::Count(_))) {
        state.die_leave_count();
    }
    match msg {
        Msg::Press(Press::Roller(act)) => {
            // Not offered, not taken: the device, another mode, a wallet's Keys card.
            if !state.die_offered(&cx.view) {
                return Effects::none();
            }
            state.die_press(act, cx.view.clock.now_ms, reduced(cx));
            return die_draw(state);
        }
        Msg::Press(Press::Count(key)) => state.die_key(key),
        Msg::Rolled(answer) => {
            state.die.asked = false;
            // Rolls cleared or stopped meanwhile want it no more.
            if state.die.roller.wants_draw() {
                match answer {
                    Ok(bytes) if state.die.roller.supply(bytes.expose()) => {
                        state.die_tick(cx.view.clock.now_ms, reduced(cx));
                    }
                    Ok(_) | Err(_) => state.die.roller.stop(),
                }
            }
            return die_draw(state);
        }
        Msg::Press(Press::Draw) => {
            // The generator is asked for by this press and never otherwise (`main`'s
            // `keygen_device`); one ask is open at a time.
            if state.asks_device() {
                // One pooled answer as it is, or mixed with the person's own as "faraday device
                // own" (OWN-RANDOMNESS §2.3).
                return Effects::none().change(DrawDevice, false, |_, drew| Msg::Drawn(drew));
            }
        }
        Msg::Press(Press::Finish) => {
            if state.locked() {
                return Effects::none();
            }
            if state.finish_now() == crate::Finished::Deal {
                return deal(state);
            }
        }
        // The answer that passes a share's quiz asks for the next share's order.
        Msg::Press(Press::Answer) => {
            let _ = state.quiz_confirm();
            if state.next_share_waits() {
                return ask_order(state);
            }
        }
        Msg::Press(press) => press_on(state, press),
        Msg::Pass(m) => {
            // After Lock in the passphrase is wiped and its field takes nothing.
            if state.locked() || !state.asks_passphrase() {
                return Effects::none();
            }
            return faraday_pass_field::update(state.pass_mut(), m, cx)
                .lift(Msg::Pass, |never| match never {});
        }
        Msg::Drawn(Ok(bytes)) => {
            let mut taken = [0u8; 32];
            let got = bytes.expose();
            if got.len() == taken.len() {
                taken.copy_from_slice(got);
                state.device_answered(&taken);
            } else {
                state.device_refused();
            }
            faraday_crypto::Zeroize::zeroize(&mut taken);
        }
        Msg::Drawn(Err(_)) => state.device_refused(),
        Msg::Split(Ok(bytes)) => state.split_answered(cx.compute, bytes.expose()),
        Msg::Split(Err(_)) => state.split_refused(),
        // Bytes nobody waits for begin nothing: a quiz under way is never begun again by them.
        Msg::QuizSeed(_) if !state.order_answered() => {}
        Msg::QuizSeed(Ok(bytes)) => state.begin_quiz(bytes.expose()),
        // Without randomness no quiz begins, never one in a fixed order (`main` 311d293ea): the
        // owner stays on the words and the note says why.
        Msg::QuizSeed(Err(_)) => state.quiz_unseeded(),
    }
    Effects::none()
}

/// Whether the die lands with no tumble (Reduce motion).
fn reduced(cx: &Ctx<'_>) -> bool {
    cx.view.settings.appearance.motion == faraday_kernel::settings::Motion::Off
}

/// The die's 32 bytes, asked for once while its rolls wait for them.
fn die_draw(state: &mut State) -> Effects<Msg, Never> {
    if state.die.asked || !state.die.roller.wants_draw() {
        return Effects::none();
    }
    state.die.asked = true;
    Effects::none().change(
        Draw {
            what: "dice roller",
            n: 32,
        },
        0u8,
        |_, answer| Msg::Rolled(answer),
    )
}

/// Time went on: the die tumbles and lands. Costs nothing at rest.
pub fn tick(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    if !state.die.roller.active() {
        return Effects::none();
    }
    let moved = state.die_tick(cx.view.clock.now_ms, reduced(cx));
    let fx = die_draw(state);
    if moved { fx.shown() } else { fx }
}

/// What a making takes while a stick is in: only what closes a thing on show (the BIP-39 list,
/// Words so far's page, the ask to skip), the passphrase pair's messages (its field refuses every
/// key with a stick in by itself, KEYS §2), and the quiz's order, drawn once the key was added
/// with no stick in.
fn taken_with_a_stick(msg: &Msg) -> bool {
    match msg {
        Msg::Press(p) => matches!(
            p,
            Press::List(None) | Press::WordsPage(false) | Press::SkipNot | Press::Guide
        ),
        Msg::Pass(_) | Msg::QuizSeed(_) => true,
        Msg::Drawn(_) | Msg::Split(_) | Msg::Rolled(_) => false,
    }
}

/// A press, before and after Lock in: once the key is added only the words, the quiz and Skip
/// take presses (`main`'s `inputs_closed`).
fn press_on(state: &mut State, press: Press) {
    if state.locked()
        && !matches!(
            press,
            Press::Show
                | Press::List(_)
                | Press::WordsPage(_)
                | Press::Pick(_)
                | Press::Retry
                | Press::Skip
                | Press::SkipNot
        )
    {
        return;
    }
    match press {
        Press::Words(n) => state.set_words(usize::from(n)),
        Press::Way(i) => {
            if let Some(way) = Way::at(i) {
                state.choose(way);
            }
        }
        Press::Member(i) => state.toggle_member(usize::from(i)),
        Press::Roll(face) => state.roll(face),
        Press::Flip(heads) => state.flip(heads),
        Press::DieFlip(face) => state.die_flip(face),
        Press::Rank(r) => state.card(Some(r), None),
        Press::Suit(s) => state.card(None, Some(s)),
        Press::Hex(c) => state.hex_digit(c),
        Press::Undo => state.undo(),
        Press::Clear => state.clear_active(),
        Press::Again => state.clear_entries(),
        // Handled above, where the effect is.
        Press::Draw | Press::Finish | Press::Answer | Press::Roller(_) | Press::Count(_) => {}
        Press::Show => state.show(!state.shown()),
        Press::Pick(slot) => state.quiz_pick(usize::from(slot)),
        Press::Retry => state.quiz_retry(),
        Press::Skip => state.skip(),
        Press::SkipNot => state.skip_not(),
        Press::Typing(on) => state.set_typing(on),
        Press::List(i) => state.list(i),
        Press::Needed(by) => state.step_split(false, by),
        Press::Dealt(by) => state.step_split(true, by),
        Press::Share(by) => state.turn_share(by),
        Press::WordsPage(open) => state.set_words_page(open),
        // The step that offers the button sends the Guide out.
        Press::Guide => {}
    }
}

/// The change that draws the randomness the split of a key made as SLIP-39 shares takes, once the
/// entries are in ([`crate::Finished::Deal`]): nothing while an ask is open or the shares are
/// dealt.
pub fn deal(state: &mut State) -> Effects<Msg, Never> {
    match state.asks_split() {
        Some(n) => Effects::none().change(
            Draw {
                what: "slip39 split",
                n,
            },
            false,
            |_, drew| Msg::Split(drew),
        ),
        None => Effects::none(),
    }
}

/// The change that draws the randomness the quiz's order is shuffled by, for the owner to send
/// when the words are done with: nothing while an ask is open.
pub fn ask_order(state: &mut State) -> Effects<Msg, Never> {
    if !state.asks_order() {
        return Effects::none();
    }
    Effects::none().change(
        Draw {
            what: "quiz",
            n: 32,
        },
        false,
        |_, drew| Msg::QuizSeed(drew),
    )
}

/// The press a key typed on the entry pad stands for, on the way chosen: a die's face (as a flip
/// where the dice are read as flips, with h and t for a coin's sides), a coin's 1 or h and 0 or
/// t, a hex digit, a card's rank or suit, Backspace for Undo. Any other key stands for none. While
/// the die's number of rolls has the keys, every key is that number's.
#[must_use]
pub fn press_of_key(state: &State, key: faraday_port::event::Key) -> Option<Press> {
    use faraday_entropy::{RANKS, Source};
    use faraday_port::event::Key;
    if state.counting() {
        return Some(Press::Count(key));
    }
    let flips = state.way() == crate::way::Way::DiceFlips;
    Some(match (state.source(), key) {
        (_, Key::Backspace) => Press::Undo,
        // The dice read as flips take the pad's own press, a die's face as a flip.
        (Source::Dice, Key::Char(c)) if c.is_ascii_digit() && flips => {
            Press::DieFlip(c as u8 - b'0')
        }
        (Source::Dice, Key::Char(c)) if c.is_ascii_digit() => Press::Roll(c as u8 - b'0'),
        (Source::Dice, Key::Char('h' | 'H')) if flips => Press::Flip(true),
        (Source::Dice, Key::Char('t' | 'T')) if flips => Press::Flip(false),
        (Source::Coins, Key::Char('1' | 'h' | 'H')) => Press::Flip(true),
        (Source::Coins, Key::Char('0' | 't' | 'T')) => Press::Flip(false),
        (Source::Hex, Key::Char(c)) if c.is_ascii_hexdigit() => Press::Hex(c),
        (Source::Cards, Key::Char(c)) => {
            let c = c.to_ascii_uppercase();
            if let Some(rank) = RANKS.iter().position(|r| *r == c) {
                Press::Rank(u8::try_from(rank).ok()?)
            } else {
                let suit = ['S', 'H', 'D', 'C'].iter().position(|s| *s == c)?;
                Press::Suit(u8::try_from(suit).ok()?)
            }
        }
        _ => return None,
    })
}
