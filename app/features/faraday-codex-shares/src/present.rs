use faraday_bip::codex32::{CORRECTION_BOUND, Refusal as Decoded};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::Content;
use faraday_organisms::{Offered, Shown};
use faraday_present::Present;
use faraday_present::aids::Aids;
use faraday_text::Text;

use crate::correct::{Correction, Mark};
use crate::screen;
use crate::{CodexShares, Model, Note, Place, Press, Refusal, State};

impl Worded for Note {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Note::FourCharacters => Line::Fixed(s.codex32_four_characters),
            Note::Refused(e) => Line::Filled(Text::fill(
                s.codex32_refused,
                &[&faraday_strings::bip::codex32_error(e)],
            )),
            Note::Keys(r) => Line::Filled(faraday_present::refused::refusal_words(s, r)),
            Note::IndexTaken => Line::Fixed(s.c32r_index_taken),
            Note::NoSample => Line::Fixed(s.c32r_demo_no_sample),
            Note::TypeItBack => Line::Fixed(s.codex32_type_it_back),
            Note::DiceChanged => Line::Fixed(s.codex32_dice_changed),
        }
    }
}

impl Worded for Place {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Place::AddAKey => Line::Fixed(s.codex32_used_in_add_a_key),
            Place::Key(fp) => Line::Filled(Text::fill(
                s.codex32_used_by_key_set,
                &[&Text::formatted(format_args!("{fp}"))],
            )),
            Place::Plan => Line::Fixed(s.codex32_used_in_plan),
            Place::Vault(name) => Line::Filled(Text::fill(s.codex32_used_in_vault, &[name])),
        }
    }
}

impl Worded for Mark {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Mark::Corrected => s.codex32_correct_entry_corrected,
            Mark::Repaired => s.codex32_correct_repairs_unchecked,
        })
    }
}

/// The correction's refusal, in words, for a string of `len` characters: the longest run of
/// unreadable boxes it can fill is 13 in a short string and 15 in a long one.
pub fn correction_words(r: &Decoded, len: usize, show: &Show<'_>) -> Line {
    let s = show.strings();
    match r {
        Decoded::Malformed(e) => Line::Filled(Text::fill(
            s.codex32_correct_malformed,
            &[&faraday_strings::bip::codex32_error(e)],
        )),
        Decoded::HeaderFixed => Line::Fixed(s.codex32_correct_header_fixed),
        Decoded::TooManyUnreadable => Line::Filled(Text::fill(
            s.codex32_correct_too_many_unreadable,
            &[
                &Text::num(CORRECTION_BOUND as u64),
                &Text::num(Correction::run_bound(len) as u64),
            ],
        )),
        Decoded::NotFound => Line::Fixed(s.codex32_correct_not_found),
        Decoded::NotAString(e) => Line::Filled(Text::fill(
            s.codex32_correct_not_a_string,
            &[&faraday_strings::bip::codex32_error(e)],
        )),
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NotReady => Line::Fixed(s.keygen_not_made_yet),
            Refusal::SelfTest => Line::Fixed(s.keygen_not_yet),
            Refusal::Stick => Line::Filled(faraday_text::Text::fill(
                s.stick_keys_keys_load,
                &[s.medium_stick_inline],
            )),
        }
    }
}

impl Refused for Refusal {}

/// The ask before the entries go (`main`'s `cancel_key_sheet`): the words Make a new wallet asks
/// about the same key in.
fn discard_question(state: &State, show: &Show<'_>) -> faraday_present::Question<Press> {
    let s = show.strings();
    faraday_present::Question {
        head: Line::Fixed(s.flow_cancel_key_title),
        lines: vec![Text::of(if state.cancels_to_wallet() {
            s.flow_cancel_key_line
        } else {
            s.keygen_cancel_line
        })],
        answers: vec![
            (s.flow_keep_going, Press::Keep),
            (s.flow_cancel_key_discard, Press::Discard),
        ],
        close: Press::Keep,
    }
}

impl Present for CodexShares {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, _view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let make = state.make();
        let shown = |line: Line| match line {
            Line::Fixed(text) => Shown::plain(text),
            Line::Filled(text) => Shown::made(text),
        };
        // An identifier another set on this device carries: the line under the field names which
        // (§6.4.5).
        let taken = make
            .id_refused()
            .filter(|_| make.open() == Some(crate::Card::Identifier))
            .map(|t| shown(t.place.words(show)));
        let note = make.note().map(|n| shown(n.words(show)));
        Model {
            make,
            blocks: Content(screen::blocks(make, note, taken)),
            tools: screen::tools(make),
            cell: crate::cell_view::dialog(make),
            asking: state
                .asking()
                .then(|| Box::new(discard_question(state, show).dialog(|p| p))),
            round: state.round(),
        }
    }

    /// Practice's **Use a sample** ("Sample" where the strip is narrow), while the entry card is
    /// open and a character is left to enter: it asks for the sample set (`docs/MODES.md` §6.3).
    /// Handed to the strip, never drawn in the page.
    fn aids<'s>(model: &Model<'s>, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        let s = show.strings();
        let mut aids = Aids::new(view);
        if model.make.sample_offered_open() {
            aids.offer(
                Shown::plain(s.use_a_sample),
                Shown::plain(s.samples_aid_short),
                Offered::Yes(Press::Sample),
            );
        }
        // The cards after the entry say what Practice puts in place of the strings entered
        // (`docs/CODEX32.md` §12).
        if model.make.sample()
            && matches!(
                model.make.open(),
                Some(crate::Card::Sheets | crate::Card::Strings | crate::Card::Made)
            )
        {
            aids.line(Shown::made(Text::fill(
                s.c32r_demo_sample,
                &[&model.make.identifier()],
            )));
        }
        aids
    }
}
