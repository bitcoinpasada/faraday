//! What a press and a key do, and how a key is added (`main`'s `entry_act`, `entry_add`,
//! `form_add_part`, `form_recover` and the key handlers of its state).

use faraday_bip::bip39::Language;
use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::session::{AddKey, KeyInput, Mark, WaitingItem};
use faraday_kernel::{Ctx, Effects, KeyId};
use faraday_keys::Refusal as KeysRefusal;
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;
use faraday_text_field as field;
use faraday_ways_in::check::Press as Check;
use faraday_ways_in::correct::{Offered, Outcome};
use faraday_ways_in::{self as ways, LineKey, PartProblem, Took};
use faraday_word_grid as grid;

use crate::present::Said;
use crate::state::{Back, More, Problem, State, XprvRead};
use crate::update::blocked;
use crate::{Added, Msg, Out, Press};

/// One press.
pub(crate) fn press_in(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        Press::Ways(ways::Press::Field(press)) => {
            // The line has the keys now, not the passphrase.
            state.on_passphrase = false;
            let _ = pass::update(&mut state.pass, pass::Msg::Focus(pass::Which::First), cx);
            let _ = ways::update(
                &mut state.ways,
                ways::Msg::Press(ways::Press::Field(press)),
                cx,
            );
            Effects::none()
        }
        // The way drawn for the scan is Add a key's own Scan.
        Press::Ways(ways::Press::Scan) => press_in(state, Press::Scan, cx),
        Press::Ways(press) => {
            let before = state.form();
            let form_chosen = matches!(press, ways::Press::Form(_));
            let _ = ways::update(&mut state.ways, ways::Msg::Press(press), cx);
            state.problem = None;
            if form_chosen || state.form() != before {
                // A new form starts with nothing held: the passphrase and what was typed go.
                let begun = state.begun.clone();
                let form = state.form();
                state.reset(begun);
                state.choose_form(form);
            }
            Effects::none()
        }
        Press::Pass(press) => {
            let _ = pass::update(&mut state.pass, pass::Msg::Press(press), cx);
            state.on_passphrase = true;
            state.grid_pressed = false;
            Effects::none()
        }
        // The part owns it: only in Practice, and only into what is empty.
        Press::UseFaraday => {
            let _ = pass::update(&mut state.pass, pass::Msg::UseFaraday, cx);
            Effects::none()
        }
        // What was typed waits on its correction: nothing else goes in its place.
        Press::Sample | Press::Paste | Press::Part if state.correction.is_open() => Effects::none(),
        Press::Sample => crate::sample::put(state, cx),
        Press::Paste => crate::sample::paste(state, cx),
        Press::Check(press) if state.corrects() => {
            state.checking.press(press);
            if press == Check::Toggle {
                // The string checked is dropped on leaving, and so is one typed to add on going
                // to check.
                clear_line(state, cx);
                state.correction.close();
                state.already = false;
                state.problem = None;
            }
            Effects::none()
        }
        Press::Correct(press) if state.corrects() => {
            state.clear_problem();
            state.on_passphrase = false;
            let out = state.correction.press(press);
            state.ways.take_unreadable(state.correction.on());
            corrected(state, out, cx)
        }
        // Pressed again it is off; on, the strings go on at once where `k` are in already.
        Press::More(kind) if state.offers_more() => {
            state.making = (state.making != Some(kind)).then_some(kind);
            made_more(state, cx)
        }
        Press::Correct(_) | Press::Check(_) | Press::More(_) | Press::Retype => Effects::none(),
        Press::Add => add_words(state, cx),
        Press::Clear => {
            let _ = ways::update(&mut state.ways, ways::Msg::Grid(grid::Msg::Clear), cx);
            let _ = ways::update(&mut state.ways, ways::Msg::Field(field::Msg::Clear), cx);
            state.xprv = None;
            // A string held for its answer goes with what was typed, and so does what was proposed
            // for it: Clear ends both.
            state.clash = None;
            state.checking.forget();
            state.correction.close();
            state.problem = None;
            Effects::none()
        }
        Press::Part => {
            if add_part(state, cx) {
                recover(state, cx)
            } else {
                Effects::none()
            }
        }
        Press::Recover => recover(state, cx),
        Press::Field => {
            state.on_passphrase = false;
            state.grid_pressed = true;
            let _ = pass::update(&mut state.pass, pass::Msg::Focus(pass::Which::First), cx);
            Effects::none()
        }
        Press::Passphrase => {
            state.on_passphrase = !(state.on_passphrase && !state.pass.on_again());
            state.grid_pressed = !state.on_passphrase;
            let _ = pass::update(&mut state.pass, pass::Msg::Focus(pass::Which::First), cx);
            Effects::none()
        }
        Press::Words(typed) | Press::Line(typed) => {
            // The grid or the line has the keys now, not the passphrase.
            state.on_passphrase = false;
            key_in(state, typed.key, cx)
        }
        Press::PassKey(typed) => {
            state.on_passphrase = true;
            state.grid_pressed = false;
            key_by(state, typed.key, typed.by.into(), cx)
        }
        Press::Candidate(n) => {
            if matches!(state.form(), Form::Words | Form::Electrum) {
                // As a key typed there: the grid has the keys, and what was refused before is not
                // said of the words as they are now.
                state.clear_problem();
                state.on_passphrase = false;
                state.sample.typed = true;
                let _ = ways::update(&mut state.ways, ways::Msg::Grid(grid::Msg::Pick(n)), cx);
            }
            Effects::none()
        }
        Press::WordsAt(to) => {
            if matches!(state.form(), Form::Words | Form::Electrum) {
                state.on_passphrase = false;
                state.grid_pressed = true;
                let _ = ways::update(&mut state.ways, ways::Msg::Grid(grid::Msg::Place(to)), cx);
            }
            Effects::none()
        }
        Press::Stick => Effects::none().out(Out::Stick),
        Press::LoadFromVault(fp) => crate::vault::load(state, fp, cx),
        Press::Unlock(file) => crate::vault::unlock(state, file, cx),
        Press::OpenVaults => crate::vault::open_vaults(state, cx),
        Press::Scan => Effects::none().out(Out::Scan(faraday_kernel::ScanFor::AddKey)),
        Press::KruxScan if state.form() == Form::Krux => {
            Effects::none().out(Out::Krux(faraday_kernel::KruxFrom::Scan))
        }
        Press::KruxFile(id) if state.form() == Form::Krux => {
            Effects::none().out(Out::Krux(faraday_kernel::KruxFrom::File(id)))
        }
        Press::KruxScan | Press::KruxFile(_) => Effects::none(),
        Press::Keep => {
            state.clash = None;
            Effects::none()
        }
        Press::Replace => {
            let ready = match state.clash.take() {
                Some(clash) => {
                    let (index, mark) = (clash.index(), clash.mark());
                    let whole = state.parts.put_in_place(clash, cx);
                    kept(state, index, mark)
                        && (state.wanted_string().is_some() || whole && state.goes_on())
                }
                None => false,
            };
            if ready {
                recover(state, cx)
            } else {
                Effects::none()
            }
        }
    }
}

/// The text a scan read: on a form of one line it is the line, as if typed; on the other forms
/// nothing changes.
pub(crate) fn scanned_in(state: &mut State, text: &SecretText, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // Electrum's seed words, which fail BIP-39's checksum, open the Electrum form with them in,
    // as a Krux code opens its sheet (`docs/KEY-FORMS.md` §8.1); never the words form.
    if state.clash.is_none() && electrum_words(cx, text) {
        let begun = state.begun.clone();
        state.reset(begun);
        state.choose_form(Form::Electrum);
        let fill = grid::Msg::Fill(text.clone());
        let _ = ways::update(&mut state.ways, ways::Msg::Grid(fill), cx);
        return Effects::none();
    }
    if matches!(state.form(), Form::Xprv | Form::HexSeed) && state.clash.is_none() {
        state.clear_problem();
        fill_line(state, text.as_str().trim(), cx);
        read_xprv(state, cx);
    }
    // A codex32 string or a SLIP-39 share is one more part, as if typed and added; the part that
    // completes the key adds it.
    if matches!(state.form(), Form::Codex32 | Form::Slip39) && state.clash.is_none() {
        state.clear_problem();
        fill_line(state, text.as_str().trim(), cx);
        if add_part(state, cx) {
            return recover(state, cx);
        }
        // Text the form does not take is wiped: only a part that went in stays.
        if state.problem.is_some() {
            clear_line(state, cx);
        }
    }
    Effects::none()
}

/// A part read by Add a key's own Scan: its form opens where another stood, held empty as its press
/// opens it and what Add a key was begun for kept, and the part is added to that form's set
/// (`main`'s `EntryForm`, then `form_add_part`).
pub(crate) fn part_of(
    state: &mut State,
    form: Form,
    text: &SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if state.adding || state.clash.is_some() {
        return Effects::none();
    }
    if state.form() != form {
        let begun = state.begun.clone();
        state.reset(begun);
        state.choose_form(form);
    }
    part_in(state, text, cx)
}

/// A part read by a scanner for the form chosen: the line takes it, and it is added as Add this
/// share adds it (`main`'s `set_typed`, then `form_add_part`).
pub(crate) fn part_in(state: &mut State, text: &SecretText, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !matches!(state.form(), Form::Slip39 | Form::Codex32) || state.adding {
        return Effects::none();
    }
    fill_line(state, text.as_str().trim(), cx);
    press_in(state, Press::Part, cx)
}

/// Costs a share's checksum, or what [`entered`] costs. A file Files gave: a SLIP-39 share or a
/// codex32 string opens its form with it in (`main`'s `entry_open_on_part`), and any other text is
/// seed words, without their notes and places and with no passphrase (`main`'s `load_key_for`).
pub(crate) fn file_in(state: &mut State, bytes: &[u8], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let text = core::str::from_utf8(bytes).unwrap_or_default();
    match faraday_intake::part_of(text) {
        Some(faraday_intake::Part::Slip39(_)) => {
            part_of(state, Form::Slip39, &SecretText::of(text.trim()), cx)
        }
        Some(faraday_intake::Part::Codex32(_)) => {
            part_of(state, Form::Codex32, &SecretText::of(text.trim()), cx)
        }
        None => {
            let words = SecretText::of(&faraday_intake::file_words(text));
            entered(state, words, SecretText::new(), cx)
        }
    }
}

/// Costs a BIP-39 checksum. A whole seed read by Add a key's own Scan (`main`'s `part_scanned` and
/// `seed_code_scanned`): on the Seed XOR form it is one part of the seed, and on every other form
/// the seed sheet asks how it loads.
pub(crate) fn seed_code(state: &mut State, code: Bytes, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.adding || state.clash.is_some() {
        return Effects::none();
    }
    if state.form() != Form::Xor {
        return Effects::none().out(Out::Seed(code));
    }
    match faraday_intake::seedqr_words(code.expose()) {
        Some(words) => fill_line(state, words.as_str(), cx),
        None => match core::str::from_utf8(code.expose()) {
            Ok(text) => fill_line(state, text.trim(), cx),
            Err(_) => return Effects::none(),
        },
    }
    press_in(state, Press::Part, cx)
}

/// Costs a BIP-39 parse, and for a slot of Restore's what its check costs. The seed sheet's choice
/// for a seed Add a key's own Scan read, loaded as [`typed_in`] loads one, with what Add a key was
/// begun for kept (`main` leaves the form's way back as it was). A key the waiting slot does not
/// take is refused before anything is sent, its words and passphrase on the words form.
pub(crate) fn entered(
    state: &mut State,
    words: SecretText,
    passphrase: SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if state.adding {
        return Effects::none();
    }
    if let Some(refusal) = blocked(state, &cx.view, false) {
        return Effects::none().note(refusal);
    }
    let begun = state.begun.clone();
    state.reset(begun);
    let _ = pass::update(&mut state.pass, pass::Msg::Fill(passphrase.clone()), cx);
    if let Some(m) = faraday_keys::words::parse_in_any_list(cx.compute, words.as_str())
        && let Some(problem) = crate::check::words(state, cx, &m)
    {
        state.choose_form(Form::Words);
        // In the list they are of, whichever stood.
        let list = grid::LANGUAGES.iter().position(|l| *l == m.language());
        let at = list.and_then(|at| u8::try_from(at).ok()).unwrap_or(0);
        let put = grid::Msg::Put(at, m.indices().to_vec());
        let _ = ways::update(&mut state.ways, ways::Msg::Grid(put), cx);
        state.problem = Some(problem);
        return Effects::none();
    }
    send(state, KeyInput::Words(words), Some(passphrase), true)
}

/// The seed sheet's words and passphrase, loaded as Add key on the words form loads typed ones:
/// Add a key starts afresh for itself, and the self-test and a stick in the way refuse it as
/// they refuse a typed key. The words already loaded are taken as given.
pub(crate) fn typed_in(
    state: &mut State,
    words: SecretText,
    passphrase: SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if state.adding {
        return Effects::none();
    }
    state.reset(crate::state::Begin::add_a_key());
    if let Some(refusal) = blocked(state, &cx.view, false) {
        return Effects::none().note(refusal);
    }
    send(state, KeyInput::Words(words), Some(passphrase), true)
}

/// Costs an HMAC-SHA512, and a BIP-39 parse of English words. Whether scanned `text` is
/// Electrum's seed words and not BIP-39's: English words at one of Electrum's counts whose seed
/// version is standard's or segwit's, and that fail BIP-39's checksum (words that pass it are
/// BIP-39's, `docs/SCANNING.md` §4.2).
fn electrum_words(cx: &Ctx<'_>, text: &SecretText) -> bool {
    use faraday_bip::electrum;
    let lower = faraday_text::Text::lowercase(text.as_str().trim());
    let count = lower.split_whitespace().count();
    if !electrum::WORD_COUNTS
        .iter()
        .any(|&n| usize::from(n) == count)
    {
        return false;
    }
    electrum::sentence(&lower).is_some_and(|s| {
        electrum::seed_type(s.as_str()).is_ok()
            && faraday_keys::words::parse(cx.compute, Language::English, s.as_str()).is_err()
    })
}

/// Costs what reading an extended private key costs, on the xprv form. What the line says of
/// itself, read as it changes so it shows before the key loads (`docs/KEY-FORMS.md` §6.1).
pub(crate) fn read_xprv(state: &mut State, cx: &Ctx<'_>) {
    state.xprv = None;
    if state.form() == Form::Xprv && !state.line().is_empty() {
        let network = cx.view.session.keys().network();
        state.xprv =
            faraday_keys::xprv::facts(cx.compute, state.line().trim(), network).map(XprvRead);
    }
}

/// One key of the computer's keyboard.
pub(crate) fn key_in(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    key_by(state, key, pass::By::Hardware, cx)
}

/// One key, of the computer's keyboard or of the one drawn: the passphrase keeps which.
fn key_by(state: &mut State, key: Key, by: pass::By, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.clear_problem();
    // A codex32 string at an index already in waits on its answer, which Keep, Replace and Clear
    // give; Escape keeps the one held.
    if state.clash.is_some() {
        if key == Key::Escape {
            state.clash = None;
        }
        return Effects::none();
    }
    if state.on_passphrase {
        return pass_key(state, key, by, cx);
    }
    // What the correction shows stands in the line's place and takes every key.
    if state.correction.is_open() {
        let out = state.correction.key(key);
        return corrected(state, out, cx);
    }
    if key == Key::Paste {
        return crate::sample::paste(state, cx);
    }
    if matches!(key, Key::Char(_) | Key::Backspace) {
        // Typed in the field: Use a sample is gone for the visit (MODES §6.1).
        state.sample.typed = true;
    }
    match state.form() {
        Form::Words | Form::Electrum => words_key(state, key, cx),
        Form::Xprv | Form::HexSeed | Form::Slip39 | Form::Codex32 | Form::Xor => {
            line_key(state, key, cx)
        }
        Form::Krux => Effects::none(),
    }
}

/// A key while the passphrase field has the keyboard. Enter says what to do with the words or
/// parts typed. A character and Backspace are the field's, with the stick rule; where one is
/// refused the field says why.
fn pass_key(state: &mut State, key: Key, by: pass::By, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let _ = pass::update(&mut state.pass, pass::Msg::Key(key, by), cx);
    match state.pass.last() {
        pass::Last::Refused(why) => {
            state.problem = Some(Problem::Pass(why));
            state.refused = true;
        }
        // The first field's Enter moves to the second.
        pass::Last::Enter if state.pair() && !state.pass.on_again() => {
            let _ = pass::update(
                &mut state.pass,
                pass::Msg::Press(pass::Press::Box(pass::Which::Again)),
                cx,
            );
        }
        pass::Last::Enter => {
            return recover(state, cx);
        }
        pass::Last::Escape => {
            state.on_passphrase = false;
        }
        // Tab of a field that is not a pair leaves it.
        pass::Last::Ignored if key == Key::Tab => state.on_passphrase = false,
        pass::Last::Nothing | pass::Last::Typed | pass::Last::Moved | pass::Last::Ignored => {}
    }
    Effects::none()
}

/// A key on the words form: into the grid; Enter adds.
fn words_key(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let _ = ways::update(
        &mut state.ways,
        ways::Msg::Grid(grid::Msg::Key(key, false)),
        cx,
    );
    match state.ways.grid().last() {
        Some(grid::WordKey::Enter) => return add_words(state, cx),
        Some(grid::WordKey::NotInList(at)) => {
            state.problem = Some(Problem::NotInList {
                at: u16::try_from(at).unwrap_or(u16::MAX),
                language: state.ways.grid().language_at(),
            });
        }
        Some(grid::WordKey::Edited | grid::WordKey::Escape | grid::WordKey::Ignored) | None => {}
    }
    Effects::none()
}

/// The line the text field holds, replaced by `text` with the caret at its end. What was proposed
/// for the line that stood there goes with it.
pub(crate) fn fill_line(state: &mut State, text: &str, cx: &Ctx<'_>) {
    state.correction.close();
    state.checking.forget();
    let fill = field::Msg::Fill(SecretText::of(text));
    let _ = ways::update(&mut state.ways, ways::Msg::Field(fill), cx);
}

/// The form adds strings again where it checked one: the string checked goes with what was found.
pub(crate) fn adding_again(state: &mut State, cx: &Ctx<'_>) {
    if state.checking.on() {
        state.checking.leave();
        clear_line(state, cx);
    }
}

/// The line forgotten.
fn clear_line(state: &mut State, cx: &Ctx<'_>) {
    let _ = ways::update(&mut state.ways, ways::Msg::Field(field::Msg::Clear), cx);
}

/// A key typed into a form other than words, in the ways-in part's line
/// (`faraday_ways_in::line_key`); Enter adds the part, or the key.
fn line_key(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match ways::line_key(&mut state.ways, key, cx) {
        // Nothing is typed to check: Enter there never makes the key of the strings in.
        LineKey::Make if state.checking.on() => {}
        LineKey::Make => return recover(state, cx),
        LineKey::Part if add_part(state, cx) => return recover(state, cx),
        LineKey::Typed => {
            state.already = false;
            state.checking.forget();
            if state.form() == Form::Xprv {
                read_xprv(state, cx);
            }
        }
        LineKey::Part | LineKey::Nothing => {}
    }
    Effects::none()
}

/// The typed text as one more part: a share, a string or a Seed XOR part. Returns whether a codex32
/// string just completed the key (it is the key already).
///
/// Costs, with the tick Suggest corrections on, a decode of a codex32 string that does not parse:
/// what it finds is shown in the line's place and nothing goes in (`docs/CODEX32.md` §8.4).
fn add_part(state: &mut State, cx: &Ctx<'_>) -> bool {
    let form = state.form();
    let line = state.ways.field().secret().trim();
    if state.corrects() && faraday_intake::codex32::share(line).is_err() {
        let held = state.parts.codex32().first();
        if state.correction.offer(cx.compute, line, held) == Offered::Shown {
            state.problem = None;
            state.already = false;
            return false;
        }
    }
    if state.checking.on() {
        checked(state, None, cx);
        return false;
    }
    let took = state.parts.take(form, line, cx);
    settle(state, took, None, cx)
}

/// **Check it** (`docs/CODEX32.md` §8.3): what the line's string is, and its worksheet. The string
/// stays in the line; nothing goes among the strings in. Costs a checksum worksheet of one string
/// and a parse of each codex32 string the open vaults keep.
fn checked(state: &mut State, mark: Option<Mark>, cx: &Ctx<'_>) {
    state.already = false;
    let line = state.ways.field().secret();
    let sheet = faraday_keys::StringCheck::of(cx.compute, line.trim());
    let set = state.parts.codex32();
    let done = state.checking.check(line, set, mark, sheet, cx);
    state.problem = done.err().map(Problem::Part);
}

/// What a press or a key did to the correction: a string the person confirmed goes in as one typed,
/// with its mark.
fn corrected(state: &mut State, out: Outcome, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Outcome::Take(taken) = out else {
        return Effects::none();
    };
    if state.checking.on() {
        fill_line(state, taken.text(), cx);
        checked(state, Some(taken.mark()), cx);
        return Effects::none();
    }
    let took = state.parts.take(Form::Codex32, taken.text(), cx);
    if settle(state, took, Some(taken.mark()), cx) {
        recover(state, cx)
    } else {
        Effects::none()
    }
}

/// One more part went in or did not, `mark` where a codex32 string came by a correction. Returns
/// whether it just completed the key.
fn settle(
    state: &mut State,
    took: Result<Took, PartProblem>,
    mark: Option<Mark>,
    cx: &Ctx<'_>,
) -> bool {
    state.already = matches!(took, Ok(Took::Already));
    // The one string a backup's round asks for goes to the session as it comes in.
    if matches!(took, Ok(Took::In | Took::Whole)) && state.wanted_string().is_some() {
        clear_line(state, cx);
        state.problem = None;
        let last = state.parts.codex32().last().map(|s| s.share_index());
        return last.is_some_and(|index| kept(state, index, mark));
    }
    match took {
        Ok(took) => {
            clear_line(state, cx);
            state.problem = None;
            let whole = matches!(took, Took::Whole);
            if let (Took::In | Took::Whole, Some(mark)) = (&took, mark)
                && let Some(string) = state.parts.codex32().last()
            {
                state.correction.note(string, mark);
            }
            if let Took::Clash(clash) = took {
                state.clash = Some(clash.marked(mark));
            }
            whole && state.goes_on()
        }
        Err(why) => {
            state.problem = Some(Problem::Part(why));
            false
        }
    }
}

/// The string just in at share index `index` stays, and only then is `mark` noted of it, where it
/// came by a correction. One a backup's round does not ask for is out again, and leaves no mark.
fn kept(state: &mut State, index: u8, mark: Option<Mark>) -> bool {
    if !crate::wanted::stays(state, index) {
        return false;
    }
    let mut strings = state.parts.codex32().iter();
    if let Some(mark) = mark
        && let Some(string) = strings.find(|s| s.share_index() == index)
    {
        state.correction.note(string, mark);
    }
    true
}

/// The words of `idx`, as the list's own words, separated by spaces.
pub(crate) fn joined(lang: Language, idx: &[u16]) -> SecretText {
    let mut words = SecretText::new();
    for (k, i) in idx.iter().enumerate() {
        if k > 0 {
            words.push(' ');
        }
        words.push_str(lang.word(*i));
    }
    words
}

/// Sends the key to the session: one change, whose answer is `Msg::Added`.
pub(crate) fn send(
    state: &mut State,
    key: KeyInput,
    passphrase: Option<SecretText>,
    as_given: bool,
) -> Effects<Msg, Out> {
    state.problem = None;
    state.adding = true;
    state.as_given = as_given;
    Effects::none().change(AddKey { key, passphrase }, 0u8, |_, done| Msg::Added(done))
}

/// Add key on the words form: the words typed must be on the list and make a mnemonic, then the
/// session takes them with the passphrase.
fn add_words(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.form() == Form::Electrum {
        return crate::electrum::add(state, cx);
    }
    if state.adding {
        return Effects::none();
    }
    if let Some(refusal) = blocked(state, &cx.view, false) {
        return Effects::none().note(refusal);
    }
    let lang = state.ways.grid().language();
    let idx = match state.ways.grid_mut().take_indices() {
        Ok(idx) => idx,
        Err(fault) => {
            state.problem = Some(Problem::from(fault));
            return Effects::none();
        }
    };
    let mnemonic = match faraday_keys::words::from_indices(lang, idx.as_slice()) {
        Ok(m) => m,
        Err(e) => {
            state.problem = Some(Problem::Mnemonic(e));
            return Effects::none();
        }
    };
    // Restore's slot takes only a key it fills, refused before anything is sent: the words and
    // the passphrase stay with the refusal.
    if let Some(problem) = crate::check::words(state, cx, &mnemonic) {
        state.problem = Some(problem);
        return Effects::none();
    }
    let words = joined(lang, idx.as_slice());
    let pass = state.pass.job_copy();
    // The words path takes a seed already loaded as given.
    send(state, KeyInput::Words(words), Some(pass), true)
}

/// Puts the parts together, or takes the line typed, and adds the key they make.
fn recover(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.adding {
        return Effects::none();
    }
    let form = state.form();
    if matches!(form, Form::Words | Form::Electrum) {
        return add_words(state, cx);
    }
    if state.wanted_string().is_some() {
        return crate::wanted::give(state, cx);
    }
    if let Some(refusal) = blocked(state, &cx.view, true) {
        return Effects::none().note(refusal);
    }
    if let Some(kind) = state.makes() {
        return hand_over(state, kind, cx);
    }
    if let Some(problem) = crate::check::form(state, cx) {
        state.problem = Some(problem);
        return Effects::none();
    }
    match form {
        Form::Words | Form::Electrum | Form::Krux => Effects::none(),
        Form::Slip39 => {
            // SLIP-39's words are its own list's: the session parses each as a share.
            let shares: Vec<SecretText> = state
                .parts
                .slip39()
                .iter()
                .map(|s| {
                    let mut text = SecretText::new();
                    for k in 0..s.word_count() {
                        if k > 0 {
                            text.push(' ');
                        }
                        text.push_str(s.word(k));
                    }
                    text
                })
                .collect();
            let pass = state.pass.job_copy();
            send(state, KeyInput::Shares(shares), Some(pass), false)
        }
        Form::Codex32 => {
            let strings: Vec<SecretText> = state
                .parts
                .codex32()
                .iter()
                .map(|s| SecretText::of(s.encode().as_str()))
                .collect();
            let key = KeyInput::Shares(strings).marked(state.correction.key_mark());
            send(state, key, None, false)
        }
        Form::Xor => match state.parts.xor_words() {
            Ok(m) => {
                let words = joined(Language::English, m.indices());
                let pass = state.pass.job_copy();
                send(state, KeyInput::Words(words), Some(pass), false)
            }
            Err(why) => {
                state.problem = Some(Problem::Part(why));
                Effects::none()
            }
        },
        Form::Xprv => {
            let text = SecretText::of(state.line().trim());
            send(state, KeyInput::Xprv(text), None, false)
        }
        Form::HexSeed => match faraday_keys::xprv::parse_hex_seed(state.line().trim()) {
            Ok(seed) => {
                let bytes = Bytes::new(seed.to_vec());
                send(state, KeyInput::Seed(bytes), None, false)
            }
            Err(e) => {
                state.problem = Some(Problem::Hex(e));
                Effects::none()
            }
        },
    }
}

/// Make the rest or Add a share on, with the strings in all chosen before.
pub(crate) fn making(state: &mut State, kind: More, n: u8, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !state.corrects() {
        return Effects::none();
    }
    state.making = Some(kind);
    state.rest_n = n;
    made_more(state, cx)
}

/// The strings go to the worksheet where `k` are typed and it is asked for.
fn made_more(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.makes().is_some() {
        recover(state, cx)
    } else {
        Effects::none()
    }
}

/// Costs a parse of each string typed in, and in Practice the seed they carry and its fingerprint.
/// The first `k` strings go to Make codex32 shares, which makes more of their set (`main`'s
/// `keygen_codex32_given`); they stay here, and make the key if pressed after. In Practice a set
/// that is not public is refused, as any key of its is.
fn hand_over(state: &mut State, kind: More, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let k = state.parts.threshold(Form::Codex32).unwrap_or(0);
    let strings: Vec<_> = state
        .parts
        .codex32()
        .iter()
        .take(usize::from(k))
        .filter_map(|s| faraday_intake::codex32::share(s.encode().as_str()).ok())
        .collect();
    if cx.view.mode.practice
        && let Some(why) = crate::check::practice(&strings, cx)
    {
        state.problem = Some(Problem::Keys(why));
        return Effects::none();
    }
    state.making = None;
    Effects::none().out(Out::More {
        kind,
        rest_n: state.rest_n,
        strings,
        mark: state.correction.key_mark(),
    })
}

/// What the parent is told of a key added: the slot of Make a new wallet Add a key was begun for
/// goes with it.
fn told(back: Back, added: Added) -> Out {
    match back {
        Back::CreateSlot(slot) => Out::AddedFor(slot, added),
        _ => Out::Added(added),
    }
}

/// A key a stick's file brought in, for what Add a key was begun for. One for a slot of Make a new
/// wallet says so; for any other the parent has said how many the pull loaded.
pub(crate) fn brought(state: &State, brought: Added) -> Effects<Msg, Out> {
    let fingerprint = brought.fingerprint;
    let fx = Effects::none().out(told(state.begun.back, brought));
    if state.for_create() {
        fx.note(Said::Added(fingerprint))
    } else {
        fx
    }
}

/// The session's answer to the key sent.
pub(crate) fn added(
    state: &mut State,
    done: Result<KeyId, KeysRefusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    state.adding = false;
    let as_given = core::mem::take(&mut state.as_given);
    let begun = state.begun.clone();
    let back = begun.back;
    match done {
        Ok(id) => {
            let Some(fingerprint) = cx.view.session.key(id).map(|k| k.fingerprint) else {
                state.reset(begun);
                return Effects::none();
            };
            // A key of the spend's wallet says which it is and how many more the spend needs.
            let keys = cx.view.session.keys();
            let said = begun
                .wallet
                .filter(|_| begun.back == Back::Spend)
                .and_then(|w| cx.view.session.wallet(w))
                .and_then(|w| {
                    let held = |fp| keys.find(fp).is_some();
                    faraday_kernel::session::wallet_key(&w.policy, fingerprint, held)
                })
                .map_or(Said::Added(fingerprint), |(n, short)| {
                    Said::WalletKey(fingerprint, n, short)
                });
            state.reset(begun);
            Effects::none().note(said).out(told(
                back,
                Added {
                    fingerprint,
                    key: Some(id),
                },
            ))
        }
        // Words already loaded are taken as given by a Restore slot, Spend from a backup,
        // Wallets, Check a signer, Make a new wallet's slot and Child seeds, and by Add a key
        // itself: the screen goes on as for a key just loaded. A key of any other form that is
        // loaded already is refused with its text (`main`'s `form_key`).
        Err(KeysRefusal::Duplicate(fingerprint))
            if as_given
                && matches!(
                    begun.back,
                    Back::Nowhere
                        | Back::Restore
                        | Back::SpendBackup
                        | Back::Wallets
                        | Back::SignerCheck
                        | Back::Create
                        | Back::Spend
                        | Back::EmptySlot
                        | Back::ChildSeeds
                        | Back::CreateSlot(_)
                ) =>
        {
            state.reset(begun);
            Effects::none().out(told(
                back,
                Added {
                    fingerprint,
                    key: None,
                },
            ))
        }
        // A SLIP-39 key made here waits for its backup where the quiz was skipped: a quorum of its
        // shares typed back with the same fingerprint is that copy checked, and it is released
        // unless a wallet's backup keeps it (`Out::Checked`).
        Err(KeysRefusal::Duplicate(fingerprint))
            if state.form() == Form::Slip39
                && let Some(held) = waiting(cx, fingerprint) =>
        {
            state.reset(begun);
            Effects::none()
                .note(Said::Added(fingerprint))
                .out(Out::Checked(held))
                .out(told(
                    back,
                    Added {
                        fingerprint,
                        key: None,
                    },
                ))
        }
        Err(e) => {
            state.problem = Some(Problem::Keys(e));
            Effects::none()
        }
    }
}

/// The key of `fingerprint`, where the session holds it until its backup is done.
fn waiting(cx: &Ctx<'_>, fingerprint: Fingerprint) -> Option<KeyId> {
    let session = cx.view.session;
    session.waiting().iter().find_map(|item| match item {
        WaitingItem::Held(id) => session
            .key(*id)
            .is_some_and(|k| k.fingerprint == fingerprint)
            .then_some(*id),
        _ => None,
    })
}
