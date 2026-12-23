//! The one codex32 string a backup's round after its lock asks for, typed from its copy
//! (`docs/CODEX32.md` §9.5; `main`'s `c32_round_take`): the codex32 form takes that string of that
//! set and gives it to the session, which keeps it with its key once it is proved. Where too few
//! strings of the set are here to prove it, it stays in the form and others typed after it prove it.

use faraday_bip::codex32::Codex32;
use faraday_forms::Form;
use faraday_kernel::session::{StringTaken, TakeString, WantedString};
use faraday_kernel::{Ctx, Effects};
use faraday_present::string_is;
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::state::{Begin, Problem, State};
use crate::{Msg, Out};

/// Why a string typed is not the one asked for.
pub(crate) enum Unwanted {
    /// It is of another set: what it is.
    OtherSet(Text),
    /// It is another of the set: what it is.
    OtherShare(Text),
    /// The session's answer, never that it is kept.
    Session(StringTaken),
    /// It and those typed after it make another seed than the key's: which of them is the wrong one
    /// nothing tells.
    Together,
}

/// What `why` says, `wanted` being the string asked for.
pub(crate) fn words(why: &Unwanted, wanted: &WantedString, s: &Strings) -> Text {
    let (share, id) = (wanted.letter(), &wanted.identifier);
    let key = || Text::formatted(format_args!("{}", wanted.key));
    match why {
        Unwanted::OtherSet(is) => Text::fill(s.c32_round_other_set, &[is, id]),
        Unwanted::OtherShare(is) => Text::fill(s.c32_round_other_share, &[is, &share, id]),
        Unwanted::Session(StringTaken::OtherSeed) => {
            Text::fill(s.c32_round_other_seed, &[&share, id, &key()])
        }
        Unwanted::Together => Text::fill(s.c32_round_not_together, &[&share, id, &key()]),
        Unwanted::Session(StringTaken::NoKey) => Text::fill(s.c32_round_no_key, &[&key()]),
        Unwanted::Session(StringTaken::Unproved | StringTaken::Kept) => {
            Text::fill(s.c32_round_unproved, &[&share, id])
        }
    }
}

impl State {
    /// The string asked for, while the codex32 form is open to take it.
    pub(crate) fn wanted_string(&self) -> Option<&WantedString> {
        let wanted = self.begun.string.as_ref();
        wanted.filter(|_| self.form() == Form::Codex32)
    }

    /// The string asked for is in the form.
    pub(crate) fn wanted_is_in(&self) -> bool {
        let strings = self.parts.codex32();
        let is = |w: &WantedString| strings.iter().any(|s| s.share_index() == w.index);
        self.wanted_string().is_some_and(is)
    }
}

/// The string at share index `index` just went in: whether it may stay. One that is not asked for is
/// taken out again and named.
pub(crate) fn stays(state: &mut State, index: u8) -> bool {
    let Some(wanted) = state.wanted_string() else {
        return true;
    };
    let strings = state.parts.codex32();
    let Some(string) = strings.iter().find(|s| s.share_index() == index) else {
        return false;
    };
    let of_set = |s: &Codex32| {
        s.threshold() == wanted.threshold
            && s.identifier()
                .eq_ignore_ascii_case(wanted.identifier.as_bytes())
            && s.encode().as_str().len() == usize::from(wanted.length)
    };
    // Another share of the set goes in only after the one asked for, to prove it.
    let first = strings.iter().any(|s| s.share_index() == wanted.index);
    let why = if !of_set(string) {
        Unwanted::OtherSet(string_is(string))
    } else if string.is_secret() || !first {
        Unwanted::OtherShare(string_is(string))
    } else {
        return true;
    };
    state.parts.forget_codex32(index);
    state.problem = Some(Problem::Unwanted(why));
    false
}

/// The strings in are given to the session, the one asked for first.
pub(crate) fn give(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if let Some(refusal) = crate::update::blocked(state, &cx.view, false) {
        return Effects::none().note(refusal);
    }
    let Some(wanted) = state.wanted_string().cloned() else {
        return Effects::none();
    };
    if !state.wanted_is_in() {
        return Effects::none();
    }
    let strings = state.parts.codex32();
    let (asked, others): (Vec<&Codex32>, Vec<&Codex32>) = strings
        .iter()
        .partition(|s| s.share_index() == wanted.index);
    let strings = asked
        .into_iter()
        .chain(others)
        .map(|s| SecretText::of(s.encode().as_str()))
        .collect();
    state.problem = None;
    state.adding = true;
    Effects::none().change(TakeString { wanted, strings }, 0u8, |_, taken| {
        Msg::StringTaken(taken)
    })
}

/// The session's answer: kept, Add a key ends; not proved, the strings stay for another to prove
/// them; refused, they go.
pub(crate) fn taken(state: &mut State, taken: StringTaken) -> Effects<Msg, Out> {
    state.adding = false;
    let several = state.parts.codex32().len() > 1;
    match taken {
        StringTaken::Kept => {
            state.reset(Begin::add_a_key());
            return Effects::none().out(Out::StringKept);
        }
        StringTaken::OtherSeed | StringTaken::NoKey => {
            state.parts.clear();
            state.correction.forget_marks();
        }
        StringTaken::Unproved => {}
    }
    let why = if several && taken == StringTaken::OtherSeed {
        Unwanted::Together
    } else {
        Unwanted::Session(taken)
    };
    state.problem = Some(Problem::Unwanted(why));
    Effects::none()
}
