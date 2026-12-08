//! The take-away's fill (04 §12.6): a flow hands its files and where each one's write stands,
//! and this builds the template's `Take` from them and the facts: the medium's noun, whether a
//! stick is in, each row's tag, and the one Write with its label in each of its four states
//! (`Ready`, `Off`, `Writing`, `Written`). No flow words or places them itself.

use faraday_kernel::{Show, View};
use faraday_organisms::Shown;
use faraday_port::values::Medium;
use faraday_templates::flow::{Take, TakeFile, TakeState, TakeWrite, WriteState};
use faraday_text::Text;

/// Where one file's write stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileWrite {
    /// It waits in the Outbox; Write has not been pressed for it.
    Waiting,
    /// Write was pressed for it and it still waits in the Outbox: the visit is writing it.
    Writing,
    /// Write was pressed for it and it has left the Outbox: written and read back.
    Written,
}

/// One file a flow hands the take-away.
pub struct OutFile<'s> {
    /// The file's name.
    pub name: Text,
    /// Its kind, in one line.
    pub line: Shown<'s>,
    /// Where its write stands.
    pub write: FileWrite,
}

/// The take-away of `files`, none when there are none. Each row says what it waits for (a stick,
/// when none is in) or that it was written; Write writes a waiting file while a stick is in and
/// `offered` (the flow's gate lets the press through), stands Writing while a file it was
/// pressed for is written, and Written once every file is.
#[must_use]
pub fn files<'s, A>(
    view: &View<'_>,
    show: &Show<'_>,
    files: Vec<OutFile<'s>>,
    offered: bool,
    press: A,
) -> Option<Take<'s, A>> {
    if files.is_empty() {
        return None;
    }
    let s = show.strings();
    let (noun, a) = match view.facts.medium {
        Medium::SdCard => (
            s.medium_card_or_stick_inline,
            s.medium_a_card_or_stick_inline,
        ),
        _ => (s.medium_stick_inline, s.medium_a_stick_inline),
    };
    let stick = !view.facts.sticks.listed.is_empty();
    let has = |w: FileWrite| files.iter().any(|f| f.write == w);
    let state = if has(FileWrite::Writing) && stick {
        WriteState::Writing
    } else if has(FileWrite::Waiting) || has(FileWrite::Writing) {
        if stick && offered {
            WriteState::Ready
        } else {
            WriteState::Off
        }
    } else {
        WriteState::Written
    };
    let label = match state {
        WriteState::Writing => Shown::plain(s.take_away_writing),
        WriteState::Written => Shown::plain(s.pull_line_written_checked),
        WriteState::Ready | WriteState::Off => Shown::made(Text::fill(s.take_away_write, &[noun])),
    };
    let rows = files
        .into_iter()
        .map(|f| {
            let state = match f.write {
                FileWrite::Written => TakeState::Written(Shown::plain(s.pull_line_written_checked)),
                FileWrite::Waiting | FileWrite::Writing if stick => {
                    TakeState::Waiting(Shown::plain(""))
                }
                FileWrite::Waiting | FileWrite::Writing => {
                    TakeState::Waiting(Shown::made(Text::fill(s.files_waiting_medium, &[a])))
                }
            };
            TakeFile {
                name: Shown::made(f.name),
                line: f.line,
                state,
            }
        })
        .collect();
    Some(Take {
        head: Shown::plain(s.take_away_head),
        files: rows,
        codes: Vec::new(),
        write: Some(TakeWrite {
            label,
            state,
            press,
        }),
        next: Vec::new(),
    })
}

/// The files a flow put in the Outbox under the names it gave back (`name`, and its kind in one
/// line), as the take-away holds them: waiting while the Outbox holds the file, writing once
/// Write was pressed (`wrote`) and it still does, written once it has left. A file the Outbox
/// holds as a secret, or does not hold and was never written, has no row and is never sent.
#[must_use]
pub fn placed<'s>(
    view: &View<'_>,
    items: Vec<(Text, &'static str)>,
    wrote: bool,
) -> Vec<OutFile<'s>> {
    let outbox = view.session.outbox();
    items
        .into_iter()
        .filter_map(|(name, line)| {
            let held = outbox.iter().find(|f| f.name == name);
            let write = match held {
                Some(f) if f.secret => return None,
                Some(_) if wrote => FileWrite::Writing,
                Some(_) => FileWrite::Waiting,
                None if wrote => FileWrite::Written,
                None => return None,
            };
            Some(OutFile {
                name,
                line: Shown::plain(line),
                write,
            })
        })
        .collect()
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
