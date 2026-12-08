//! The bodies of the Enter, Sheets, Strings and Made cards (`main`'s `codex32/screen.rs`): the
//! share's checksum worksheet, the dice pad or the codex32 keys, the review's tabs, the strings
//! and the result's rows. A card draws what the model holds and works nothing out (A30).

use faraday_bip::codex32::symbol_char;
use faraday_keys::Reveal;
use faraday_keys::WorkSet;
use faraday_organisms::QrModel;
use faraday_organisms::content::{Block, Organism};
use faraday_organisms::string_boxes::StringBoxesModel;
use faraday_organisms::worksheet::{Paper, Spot, WorksheetModel};
use faraday_organisms::{
    BODY_M, ButtonModel, CautionModel, CautionSize, Face, FlowText, Look, Offered, PadModel, Shown,
    Style,
};
use faraday_port::event::Key;
use faraday_port::values::Anchor;
use faraday_strings::EN;
use faraday_text::Text;

use crate::Press;
use crate::make::Make;
use crate::types::{Cell, Tab, Way, char_of};

/// The checksum worksheet's view, which keeps its scroll.
pub(crate) const SHEET: Anchor = Anchor {
    scope: "codex_shares.Worksheet",
    n: 0,
};

/// A press on a cell of sheet `sheet`.
fn cell_press(sheet: u8, spot: Spot) -> Press {
    Press::Cell(match spot {
        Spot::Given(b) => Cell::Given { sheet, b },
        Spot::Hrp(i) => Cell::Hrp { sheet, i },
        Spot::Sum(j, i) => Cell::Sum { sheet, j, i },
        Spot::Lookup(j, i) => Cell::Lookup { sheet, j, i },
    })
}

/// "Share D", or "The secret" for the secret.
pub(crate) fn share_name(work: &WorkSet, s: usize) -> Text {
    let i = work.inputs().get(s).copied().unwrap_or(b'a');
    if work.scheme().threshold() == 0 || i == b's' {
        return Text::of(EN.codex32_the_secret);
    }
    Text::fill(
        EN.codex32_share_x,
        &[&Text::from_char_uppercase(char::from(i))],
    )
}

/// The checksum worksheet of share `share`, headed, its front box outlined where `front` is
/// given. Nothing where the work has none.
pub(crate) fn worksheet<'s>(
    m: &'s Make,
    share: usize,
    front: Option<usize>,
    head: Text,
    out: &mut Vec<Block<'s, Press>>,
) {
    let Some(work) = m.work() else {
        return;
    };
    let Some(sh) = work.worksheet(share, Reveal::PaperForm) else {
        return;
    };
    let paper = Paper {
        chars: sh.chars(),
        len: sh.checksum_len(),
        steps: sh.steps(),
        last_data: sh.last_data_box(),
        hrp: sh.hrp_row(),
        target: sh.target(),
        sum_box: Box::new(move |j| sh.sum_box(j)),
        width: Box::new(move |j| sh.step_width(j)),
        symbol: Box::new(move |b| sh.symbol(b)),
        sum: Box::new(move |j, i| sh.sum_cell(j, i)),
        lookup: Box::new(move |j, i| sh.lookup_cell(j, i)),
    };
    out.push(Block::Heading(Shown::made(head)));
    out.push(Block::Part(Organism::Worksheet(WorksheetModel {
        paper,
        region: SHEET,
        char_of,
        fit: None,
        cap: None,
        whole: true,
        follow: front.is_some(),
        front,
        hide: m.masked(),
        only_final: false,
        sheet: u8::try_from(share).unwrap_or(0),
        press: Some(cell_press),
    })));
}

/// The share's string in numbered boxes, the front one outlined. Nothing where the work has none.
pub(crate) fn string_boxes<'s>(
    m: &'s Make,
    share: usize,
    front: Option<usize>,
    out: &mut Vec<Block<'s, Press>>,
) {
    let Some(sh) = m.work().and_then(|w| w.worksheet(share, Reveal::PaperForm)) else {
        return;
    };
    out.push(Block::Part(Organism::StringBoxes(StringBoxesModel {
        chars: sh.chars(),
        last_data: sh.last_data_box(),
        symbol: Box::new(move |b| sh.symbol(b)),
        char_of,
        front,
        hide: m.masked(),
        sheet: u8::try_from(share).unwrap_or(0),
        press: Some(cell_press),
    })));
}

fn key(label: Shown<'static>, look: Look, press: Press) -> Face<Press> {
    Face { label, look, press }
}

/// The pad: a key per face of the dice (six to a row at most), or the codex32 characters for
/// characters typed, and Undo. Nothing once every share is entered. A press that carries a face
/// or a character is secret and reaches the feature as `Msg::Typed`.
pub(crate) fn pad<'s>(m: &Make, out: &mut Vec<Block<'s, Press>>) {
    if m.front().is_none() {
        return;
    }
    if m.way() == Way::Typed {
        pad_typed(out);
        return;
    }
    let keys: Vec<(String, Press)> = (1..=m.dice_choice().faces) // public text: the die faces' labels
        .map(|f| (f.to_string(), Press::Face(f))) // public text: a die face's number as its key's label
        .collect();
    let per = 6;
    for row in keys.chunks(per) {
        out.push(Block::Pad(PadModel::Dice {
            faces: row
                .iter()
                .map(|(label, press)| {
                    key(Shown::made(Text::of(label)), Look::Secondary, press.clone())
                })
                .collect(),
            touch: None,
        }));
    }
    out.push(Block::Buttons(vec![ButtonModel {
        label: Shown::plain(EN.keygen_undo),
        style: Style::Outlined,
        offered: Offered::Yes(Press::Key(Key::Backspace)),
        chosen: false,
        icon: None,
    }]));
}

/// A note as a line in the error tone.
fn note<'s>(note: Option<Shown<'s>>, out: &mut Vec<Block<'s, Press>>) {
    if let Some(text) = note {
        out.push(Block::Lost(CautionModel {
            text,
            size: CautionSize::Body,
        }));
    }
}

fn para<'s>(text: Shown<'s>) -> Block<'s, Press> {
    Block::Para(FlowText {
        runs: vec![(text, false)],
        role: BODY_M,
    })
}

fn continue_button<'s>(m: &Make) -> Block<'s, Press> {
    Block::Buttons(vec![ButtonModel {
        label: Shown::plain(EN.keygen_continue),
        style: Style::Filled,
        offered: if m.next_ready() {
            Offered::Yes(Press::Next)
        } else {
            Offered::No
        },
        chosen: false,
        icon: None,
    }])
}

/// The Enter card: the share's checksum worksheet over the pad; Continue once the sheets are
/// complete.
pub(crate) fn enter<'s>(m: &'s Make, n: Option<Shown<'s>>, out: &mut Vec<Block<'s, Press>>) {
    let Some(work) = m.work() else {
        return;
    };
    if m.way() == Way::Typed {
        out.push(para(Shown::plain(EN.codex32_not_chosen)));
    }
    let (share, front) = m
        .front()
        .map_or((work.inputs().len().saturating_sub(1), None), |(s, n)| {
            (s, Some(n))
        });
    let head = Text::fill(EN.codex32_checksum_of, &[&*share_name(work, share)]);
    if m.way() == Way::Dice && front.is_some() {
        crate::dice_view::rows(m, out);
        crate::dice_view::sheet(m, None, out);
    }
    string_boxes(m, share, front, out);
    worksheet(m, share, front, head, out);
    pad(m, out);
    note(n, out);
    if m.strings().is_some() {
        out.push(continue_button(m));
    }
}

/// The review: a tab per sheet, the open tab's worksheet, then Continue.
pub(crate) fn sheets<'s>(m: &'s Make, n: Option<Shown<'s>>, out: &mut Vec<Block<'s, Press>>) {
    let Some(work) = m.work() else {
        return;
    };
    let (on, _) = m.tab();
    let list = m.tabs();
    let tabs = list
        .iter()
        .enumerate()
        .map(|(i, (name, tab))| {
            let label = match tab {
                Tab::Dice(_) => Text::fill(
                    EN.codex32_checksum_of,
                    &[&*Text::from_char_uppercase(char::from(*name))],
                ),
                _ => Text::from_char_uppercase(char::from(*name)),
            };
            ButtonModel {
                label: Shown::made(label),
                style: Style::Outlined,
                offered: Offered::Yes(Press::Tab(u8::try_from(i).unwrap_or(0))),
                chosen: i == usize::from(on),
                icon: None,
            }
        })
        .collect();
    out.push(Block::Buttons(tabs));
    if let Some((_, Tab::Checksum(s))) = list.get(usize::from(on)) {
        let typed = m.made_of(*s, 0).is_some_and(crate::Made::typed);
        let how = if m.sample() {
            EN.c32r_the_sample
        } else if typed || m.given_kind().is_some() {
            EN.codex32_as_typed
        } else {
            EN.codex32_from_your_rolls
        };
        let head = Text::fill(
            EN.codex32_checksum_of_marked,
            &[&*share_name(work, *s), how],
        );
        worksheet(m, *s, None, head, out);
    }
    note(n, out);
    out.push(continue_button(m));
}

/// The Strings card: the string shown, or its Codex32QR, what is typed back of it, Skip and
/// Continue.
pub(crate) fn strings<'s>(m: &'s Make, n: Option<Shown<'s>>, out: &mut Vec<Block<'s, Press>>) {
    let Some(s) = m.strings().and_then(|s| s.get(m.at())) else {
        return;
    };
    let hide = m.masked();
    if s.len() == 48 && !hide {
        out.push(Block::Buttons(vec![
            ButtonModel {
                label: Shown::plain(EN.codex32_string),
                style: Style::Outlined,
                offered: Offered::Yes(Press::Qr),
                chosen: m.qr().is_none(),
                icon: None,
            },
            ButtonModel {
                label: Shown::plain(EN.codex32_codex32qr),
                style: Style::Outlined,
                offered: Offered::Yes(Press::Qr),
                chosen: m.qr().is_some(),
                icon: None,
            },
        ]));
    }
    match m.qr().filter(|_| !hide) {
        Some(code) => out.push(Block::Code(QrModel {
            code,
            caption: Shown::plain(""),
        })),
        None if hide => out.push(Block::Fact {
            label: Shown::plain(EN.codex32_string),
            value: Shown::made(Text::of(&"\u{2022}".repeat(s.len()))), // public text: bullets as many as the string has characters
            mono: true,
        }),
        None => out.push(Block::Fact {
            label: Shown::plain(EN.codex32_string),
            value: Shown::secret(s),
            mono: true,
        }),
    }
    let (typed, _) = m.typed_back();
    if !typed.is_empty() {
        out.push(Block::Fact {
            label: Shown::plain(EN.codex32_type_it_back),
            value: Shown::secret(typed),
            mono: true,
        });
    }
    let (checked, ask) = m.checked();
    if checked.get(m.at()).copied().unwrap_or(false) {
        out.push(para(Shown::plain(EN.codex32_typed_back_same)));
    } else {
        pad_typed(out);
    }
    if ask {
        out.push(Block::Caution(CautionModel {
            text: Shown::plain(EN.codex32_skip_caution),
            size: CautionSize::Body,
        }));
    }
    note(n, out);
    out.push(Block::Buttons(vec![
        ButtonModel {
            label: Shown::plain(EN.codex32_skip),
            style: Style::Text,
            offered: Offered::Yes(Press::Skip),
            chosen: false,
            icon: None,
        },
        ButtonModel {
            label: Shown::plain(EN.keygen_continue),
            style: Style::Filled,
            offered: Offered::Yes(Press::Next),
            chosen: false,
            icon: None,
        },
    ]));
}

/// The codex32 characters, to type a string back.
fn pad_typed<'s>(out: &mut Vec<Block<'s, Press>>) {
    let keys: Vec<Face<Press>> = (0u8..32)
        .map(|v| {
            let c = symbol_char(v);
            key(
                Shown::made(Text::from_char(char::from(c))),
                Look::Secondary,
                Press::Key(Key::Char(char::from(c))),
            )
        })
        .collect();
    let mut keys = keys.into_iter();
    loop {
        let row: Vec<Face<Press>> = keys.by_ref().take(8).collect();
        if row.is_empty() {
            break;
        }
        out.push(Block::Pad(PadModel::Dice {
            faces: row,
            touch: None,
        }));
    }
    out.push(Block::Buttons(vec![ButtonModel {
        label: Shown::plain(EN.keygen_undo),
        style: Style::Outlined,
        offered: Offered::Yes(Press::Key(Key::Backspace)),
        chosen: false,
        icon: None,
    }]));
}

/// The Made card: the result's rows, Check on another device, and Lock in or Done.
pub(crate) fn made<'s>(m: &'s Make, n: Option<Shown<'s>>, out: &mut Vec<Block<'s, Press>>) {
    let (rolled, typed) = m.sources();
    let entropy = match (rolled, typed) {
        (true, true) => EN.codex32_your_dice_and_characters,
        (false, true) => EN.codex32_your_characters,
        _ => EN.codex32_your_dice,
    };
    let entropy = if m.sample() {
        Text::fill(
            EN.c32r_entropy_sample,
            &[&*Text::uppercase(&m.identifier())],
        )
    } else if m.given_kind().is_some() {
        Text::of(EN.c32r_your_shares)
    } else {
        Text::of(entropy)
    };
    let fp = m
        .fingerprint()
        .map(|f| Text::formatted(format_args!("{}", faraday_bip::keys::Fingerprint(f))))
        .unwrap_or_default();
    let split = crate::screen::split_text(m);
    let rows = [
        (EN.codex32_split, split),
        (
            EN.codex32_length,
            Text::formatted(format_args!("{}", m.length().chars())),
        ),
        (EN.codex32_identifier, m.identifier()),
        (EN.codex32_fingerprint, fp),
        (EN.codex32_entropy, entropy),
    ];
    for (label, value) in rows {
        out.push(Block::Fact {
            label: Shown::plain(label),
            value: Shown::made(value),
            mono: true,
        });
    }
    // What the person checks on another device, as the correction's mark and the key text read:
    // the mark beside the key's fingerprint, the fingerprint and the sets to try below it.
    if let Some(mark) = m.mark() {
        out.push(crate::correct_screen::mark_line(Shown::plain(match mark {
            crate::correct::Mark::Corrected => EN.codex32_correct_entry_corrected,
            crate::correct::Mark::Repaired => EN.codex32_correct_repairs_unchecked,
        })));
    }
    out.push(Block::Buttons(vec![ButtonModel {
        label: Shown::plain(EN.codex32_check_on_another),
        style: Style::Tonal,
        offered: Offered::Yes(Press::Check),
        chosen: m.check_open(),
        icon: None,
    }]));
    if m.check_open() {
        check_record(m, out);
    }
    note(n, out);
    let (label, press) = if m.locked() {
        (EN.keygen_done, Press::Next)
    } else {
        (EN.keygen_lock_button, Press::Lock)
    };
    out.push(Block::Buttons(vec![ButtonModel {
        label: Shown::plain(label),
        style: Style::Filled,
        offered: Offered::Yes(press),
        chosen: false,
        icon: None,
    }]));
}

/// Check on another device (§6.8): what any implementation must show for these strings, and the
/// sets to try.
fn check_record<'s>(m: &'s Make, out: &mut Vec<Block<'s, Press>>) {
    let fact = |label: &'static str, value: Text| Block::Fact {
        label: Shown::plain(label),
        value: Shown::made(value),
        mono: true,
    };
    let fp = m
        .fingerprint()
        .map(|f| Text::formatted(format_args!("{}", faraday_bip::keys::Fingerprint(f))))
        .unwrap_or_default();
    out.push(fact(EN.codex32_fingerprint, fp));
    out.push(fact(EN.codex32_identifier, m.identifier()));
    let (k, _) = m.k_n();
    if k == 0 {
        let first = m
            .strings()
            .and_then(|s| s.first())
            .map(|s| {
                if m.masked() {
                    Text::of(&"\u{2022}".repeat(s.len().min(12))) // public text: bullets, at most twelve
                } else {
                    short(s.as_str())
                }
            })
            .unwrap_or_default();
        out.push(fact(EN.codex32_the_secret, first));
    } else {
        out.push(fact(EN.codex32_split, crate::screen::split_text(m)));
        let sets: Vec<Text> = m
            .sets_to_try()
            .iter()
            .map(|set| {
                let letters: Text = set
                    .iter()
                    .map(|&i| char::from(i.to_ascii_uppercase()))
                    .collect();
                Text::of(&letters)
            })
            .collect();
        out.push(fact(
            EN.codex32_sets_to_try,
            Text::joined(&sets, " \u{b7} "),
        ));
    }
}

/// A long string's first two groups of four, an ellipsis and its last four characters.
fn short(s: &str) -> Text {
    let count = s.chars().count();
    if count <= 16 {
        return Text::of(s);
    }
    let head: Text = s.chars().take(8).collect();
    let tail: Text = s.chars().skip(count - 4).collect();
    Text::fill("{} \u{2026} {}", &[&head, &tail])
}
