//! A file's Details facts and its Rename popup's body, one for a file Faraday holds and a file on
//! a stick (`main`'s `details_sheet` and `rename_sheet`): the area or feature that holds the file
//! gives what it knows and its own presses, and these say how the sheet reads.

use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, HeadTone, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, Close, FieldModel, Icon, KeyFn, Offered, Pressed, Shown, Style,
};
use faraday_port::values::Anchor;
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
/// extension, with the line that says why the name is not used, where one does. The field is the
/// text-field part's, so its caret, selection and Delete work as in every plain field: a key
/// typed goes by `keys`, the page's own route, and a press on it places the caret through `to`.
#[must_use]
pub fn rename<'s, P: Pressed>(
    name: &str,
    stem: &faraday_text_field::Read<'s>,
    line: Option<Text>,
    field: Offered<P>,
    to: fn(faraday_text_field::Press) -> P,
    keys: KeyFn<P>,
) -> Vec<Block<'s, P>> {
    let mut model = crate::text_field_model(stem, None, true, field, to, keys);
    model.error = line.map(Shown::made);
    vec![
        Block::Headline(Shown::made(Text::fill(EN.rename_title, &[name]))),
        Block::Field(model),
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

/// The sheet for a picture on a stick whose code is 16 or 32 bytes of text that also read as a
/// CompactSeedQR (`main`'s `text_ask`, `docs/SCANNING.md` §1), one for the boot import and the
/// stick visit: it names the picture and asks **Leave as a file** or **Load as a key**. Back and
/// Escape leave it a file (`out`); a press beside the sheet answers nothing.
#[must_use]
pub fn text_seed<'s, P>(
    name: &str,
    leave: Offered<P>,
    load: Offered<P>,
    out: P,
    scroll: Anchor,
) -> DialogModel<'s, P> {
    DialogModel {
        sheet: SheetModel {
            head: Some(Head {
                icon: Icon::File.into(),
                tone: HeadTone::Plain.paint(),
                title: Shown::made(Text::fill(EN.text_seed_title, &[name])),
            }),
            body: Content(Vec::new()),
            foot: ButtonsModel::row(vec![
                ButtonModel::new(Shown::plain(EN.text_seed_leave), Style::Tonal, leave),
                ButtonModel::new(Shown::plain(EN.text_seed_load), Style::Tonal, load),
            ]),
            beside: None,
            close: Close::Press(out),
            scroll,
        },
        want: 0.0,
    }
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
