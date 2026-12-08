//! A file's Details facts and its Rename popup's body, one for a file Faraday holds and a file on
//! a stick (`main`'s `details_sheet` and `rename_sheet`): the area or feature that holds the file
//! gives what it knows and its own presses, and these say how the sheet reads.

use faraday_organisms::content::Block;
use faraday_organisms::{FieldModel, KeyFn, Offered, Shown};
use faraday_strings::EN;
use faraday_text::Text;

/// Where a file's SHA-256 stands on its Details sheet.
pub enum Sha {
    /// The read is under way.
    Reading,
    /// The SHA-256 of the whole file.
    Read([u8; 32]),
    /// Why the file was not read, in the words a screen shows.
    NotRead(Text),
}

/// The Details sheet's blocks: its headline, the file's name and kind, its size where it is known,
/// and its SHA-256, "Reading…" or why not.
#[must_use]
pub fn details<'s, P>(
    name: &str,
    kind: &'static str,
    size: Option<u64>,
    sha: Sha,
) -> Vec<Block<'s, P>> {
    let mut blocks = vec![
        Block::Headline(Shown::plain(EN.file_menu_details)),
        Block::Fact {
            label: Shown::plain(EN.details_name),
            value: Shown::made(Text::of(name)),
            mono: false,
        },
        Block::Fact {
            label: Shown::plain(EN.details_kind),
            value: Shown::plain(kind),
            mono: false,
        },
    ];
    if let Some(size) = size {
        blocks.push(Block::Fact {
            label: Shown::plain(EN.details_size),
            value: Shown::made(Text::fill(EN.details_bytes, &[&size.to_string()])),
            mono: false,
        });
    }
    let sha = match sha {
        Sha::Read(sha) => sha_text(&sha),
        Sha::NotRead(why) => Text::fill(EN.details_not_read, &[why.as_str()]),
        Sha::Reading => Text::of(EN.details_reading),
    };
    blocks.push(Block::Fact {
        label: Shown::plain(EN.details_sha),
        value: Shown::made(sha),
        mono: true,
    });
    blocks
}

/// The Rename popup's blocks: "Rename {name}" and the focused field holding the name before its
/// extension, with the line that says why the name is not used, where one does. A key typed goes
/// to the root, which gives it to the page that holds the popup.
#[must_use]
pub fn rename<'s, P: 'static>(
    name: &str,
    stem: &str,
    line: Option<Text>,
    field: Offered<P>,
) -> Vec<Block<'s, P>> {
    vec![
        Block::Headline(Shown::made(Text::fill(EN.rename_title, &[name]))),
        Block::Field(FieldModel {
            keys: KeyFn::root(),
            edit: None,
            label: None,
            text: Shown::made(Text::of(stem)),
            focused: true,
            error: line.map(Shown::made),
            offered: field,
        }),
    ]
}

/// The stick's own Rename popup's blocks: its title, the field holding the label as typed, and the
/// line under it: why the label is refused (on the field), or how it is written (a heading). A key
/// typed goes by `keys`, the route to the page's own press.
#[must_use]
pub fn stick_name<'s, P: 'static>(
    title: Text,
    typed: &str,
    refused: Option<Text>,
    note: Option<Text>,
    field: Offered<P>,
    keys: KeyFn<P>,
) -> Vec<Block<'s, P>> {
    let mut blocks = vec![
        Block::Headline(Shown::made(title)),
        Block::Field(FieldModel {
            keys,
            edit: None,
            label: None,
            text: Shown::made(Text::of(typed)),
            focused: true,
            error: refused.map(Shown::made),
            offered: field,
        }),
    ];
    if let Some(note) = note {
        blocks.push(Block::Heading(Shown::made(note)));
    }
    blocks
}

/// A SHA-256 as it is shown: its hex in groups of eight, as `main`'s Details showed it.
fn sha_text(sha: &[u8; 32]) -> Text {
    use core::fmt::Write as _;
    let mut out = String::with_capacity(72);
    for (i, b) in sha.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        let _ = write!(out, "{b:02x}");
    }
    Text::of(&out)
}
