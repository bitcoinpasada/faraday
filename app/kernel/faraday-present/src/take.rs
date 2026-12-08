//! The take-away's files and its Write button, as a flow that puts files in the Outbox fills
//! them (`docs/WORKSPACE.md` §15): the row of each file by what the Outbox holds and what the
//! sticks say, and the button's three states. Worked out once here, so that no flow words or
//! stands a file's row its own way. A flow that is held back from writing (a signed message
//! waiting for its backup) states its own and does not use this.

use faraday_kernel::{Show, View};
use faraday_organisms::Shown;
use faraday_port::values::Medium;
use faraday_templates::flow::{TakeFile, TakeState, TakeWrite, WriteState};
use faraday_text::Text;

/// A file a flow put in the Outbox for the take-away: the name it was placed under and what it
/// is, in the words of its row.
pub struct Item {
    /// The name the Outbox gave it.
    pub name: Text,
    /// Its kind, in one line.
    pub line: &'static str,
}

/// The rows of the files that still wait in the Outbox, or were written (`wrote`: Write was
/// pressed), and the Write button over them, none where no row stands. A file the Outbox no
/// longer holds, or holds as a secret, has no row and is never sent; one gone after a Write
/// reads written. `press` is what Write sends.
pub fn files<'s, A>(
    items: Vec<Item>,
    wrote: bool,
    press: A,
    view: &View<'_>,
    show: &Show<'_>,
) -> (Vec<TakeFile<'s>>, Option<TakeWrite<'s, A>>) {
    let s = show.strings();
    let card = view.facts.medium == Medium::SdCard;
    let (noun, a) = if card {
        (
            s.medium_card_or_stick_inline,
            s.medium_a_card_or_stick_inline,
        )
    } else {
        (s.medium_stick_inline, s.medium_a_stick_inline)
    };
    let stick = !view.facts.sticks.listed.is_empty();
    let outbox = view.session.outbox();
    let mut files = Vec::new();
    let mut waiting = false;
    for item in items {
        let held = outbox.iter().find(|f| f.name == item.name);
        let state = match held {
            Some(f) if f.secret => continue,
            Some(_) => {
                waiting = true;
                TakeState::Waiting(if stick {
                    Shown::plain("")
                } else {
                    Shown::made(Text::fill(s.files_waiting_medium, &[a]))
                })
            }
            None if wrote => TakeState::Written(Shown::plain(s.pull_line_written_checked)),
            None => continue,
        };
        files.push(TakeFile {
            name: Shown::made(item.name),
            line: Shown::plain(item.line),
            state,
        });
    }
    if files.is_empty() {
        return (files, None);
    }
    let state = match (waiting, stick, wrote) {
        (true, true, false) => WriteState::Ready,
        (true, true, true) => WriteState::Writing,
        (true, false, _) => WriteState::Off,
        (false, _, true) => WriteState::Written,
        (false, _, false) => WriteState::Off,
    };
    let label = match state {
        WriteState::Written => Shown::plain(s.pull_line_written_checked),
        WriteState::Writing => Shown::plain(s.take_away_writing),
        WriteState::Ready | WriteState::Off => Shown::made(Text::fill(s.take_away_write, &[noun])),
    };
    let write = TakeWrite {
        label,
        state,
        press,
    };
    (files, Some(write))
}

/// The names among `names` of the files that wait in the Outbox and that Write sends: held, and
/// not a secret.
#[must_use]
pub fn waiting<'a>(names: impl IntoIterator<Item = &'a Text>, view: &View<'_>) -> Vec<Text> {
    let outbox = view.session.outbox();
    names
        .into_iter()
        .filter(|n| outbox.iter().any(|f| f.name == **n && !f.secret))
        .cloned()
        .collect()
}
