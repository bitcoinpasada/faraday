//! Blank templates (`docs/STARTER.md` §3.8): the choices as segmented rows, the places with Fewer
//! and More, then Print and Save the PDF. A screen declares: every part is the menu page's
//! blocks.

use faraday_forms::{Form, Medium, Writing};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Offered, SegmentedRowModel, Segments, Shown, Style,
};
use faraday_port::Text;
use faraday_present::{Present, offer};
use faraday_strings::EN;
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::{
    CodexCopy, CopyOnto, LENGTHS, Model, Msg, Press, PrintTemplates, Refusal, SCROLL, SIZES, State,
    Template,
};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed(match self {
            Refusal::Busy => EN.starter_tpl_busy,
            Refusal::Bounds => EN.starter_tpl_bounds,
        })
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, PrintTemplates>(state, &Msg::Press(press.clone()), press, view)
}

fn segmented<'s>(
    label: &'static str,
    items: Vec<(Shown<'s>, Press)>,
    chosen: Option<usize>,
) -> Block<'s, Press> {
    Block::Segmented(SegmentedRowModel {
        label: Some(Shown::plain(label)),
        segments: Segments { items, chosen },
        label_beside: true,
        dim: false,
    })
}

/// The blank template of a form, where it has one.
fn template_of(form: Form) -> Option<Template> {
    match form {
        Form::Words => Some(Template::Words),
        Form::Codex32 => Some(Template::Codex32),
        Form::Krux => Some(Template::Krux),
        _ => None,
    }
}

/// The templates, in the forms registry's order (`Form::ALL`).
fn templates() -> Vec<Template> {
    Form::ALL.into_iter().filter_map(template_of).collect()
}

/// A template's name on its segment.
fn template_name(template: Template) -> &'static str {
    match template {
        Template::Words => EN.starter_tpl_form_words,
        Template::Codex32 => EN.starter_tpl_form_codex32,
        Template::Krux => EN.starter_tpl_form_krux,
    }
}

/// What the sheet copies for one of the registry's writings on paper; none for a writing a blank
/// sheet has no place for.
fn copy_of(writing: Writing) -> Option<CopyOnto> {
    match writing {
        Writing::Words => Some(CopyOnto::Words),
        Writing::SeedQr => Some(CopyOnto::SeedQr),
        Writing::Codex32String
        | Writing::Codex32Qr
        | Writing::PartWords
        | Writing::ShareWords
        | Writing::KruxCode => None,
    }
}

/// The sheet's choices: each writing of a BIP-39 key on paper, as the forms registry lists them
/// (`Form::outputs`), then both on one sheet.
fn copies() -> Vec<CopyOnto> {
    Form::Words
        .outputs()
        .iter()
        .filter(|o| o.medium == Medium::Paper)
        .filter_map(|o| copy_of(o.writing))
        .chain(std::iter::once(CopyOnto::Both))
        .collect()
}

/// A choice's name on its segment.
fn copy_name(copy: CopyOnto) -> &'static str {
    match copy {
        CopyOnto::Words => EN.starter_tpl_words,
        CopyOnto::SeedQr => EN.starter_tpl_seedqr,
        CopyOnto::Both => EN.starter_tpl_both,
    }
}

/// The words form's rows: the word count and what is copied.
fn words_rows(state: &State) -> Vec<Block<'_, Press>> {
    let choices = copies();
    vec![
        segmented(
            EN.starter_tpl_words,
            vec![
                (Shown::plain("12"), Press::WordCount(12)),
                (Shown::plain("24"), Press::WordCount(24)),
            ],
            Some(usize::from(state.words == 24)),
        ),
        segmented(
            EN.starter_tpl_copy,
            choices
                .iter()
                .map(|&c| (Shown::plain(copy_name(c)), Press::Copy(c)))
                .collect(),
            choices.iter().position(|&c| c == state.copy),
        ),
    ]
}

/// A choice held to one value: a fact in place of a row of one.
fn only(label: &'static str, value: &'static str) -> Block<'static, Press> {
    Block::Fact {
        label: Shown::plain(label),
        value: Shown::plain(value),
        mono: false,
    }
}

/// A codex32 string's length, as the Length row names it.
fn chars_name(n: u8) -> Shown<'static> {
    Shown::made(Text::fill(EN.starter_tpl_chars, &[&n.to_string()]))
}

/// The codex32 form's rows: Length, Copy and Worksheets. The Codex32QR grids are for 48
/// characters only and the worksheets are not published at 127, so those are a fact of the one
/// choice left.
fn codex32_rows(state: &State) -> Vec<Block<'_, Press>> {
    let copies = [
        (CodexCopy::String, EN.starter_tpl_string),
        (CodexCopy::Codex32Qr, EN.starter_tpl_codex32qr),
        (CodexCopy::Both, EN.starter_tpl_both),
        (CodexCopy::Grids, EN.starter_tpl_grids),
    ];
    let copy = if state.chars == 48 {
        segmented(
            EN.starter_tpl_copy,
            copies
                .iter()
                .map(|&(c, name)| (Shown::plain(name), Press::CodexCopy(c)))
                .collect(),
            copies.iter().position(|&(c, _)| c == state.codex_copy),
        )
    } else {
        only(EN.starter_tpl_copy, EN.starter_tpl_string)
    };
    let worksheets = if state.chars == 127 {
        only(EN.starter_tpl_worksheets, EN.starter_tpl_ws_none)
    } else {
        segmented(
            EN.starter_tpl_worksheets,
            vec![
                (
                    Shown::plain(EN.starter_tpl_ws_none),
                    Press::Worksheets(false),
                ),
                (Shown::plain(EN.starter_tpl_ws_all), Press::Worksheets(true)),
            ],
            Some(usize::from(state.worksheets)),
        )
    };
    vec![
        segmented(
            EN.starter_tpl_length,
            LENGTHS
                .iter()
                .map(|&n| (chars_name(n), Press::Length(n)))
                .collect(),
            LENGTHS.iter().position(|&n| n == state.chars),
        ),
        copy,
        worksheets,
    ]
}

/// A Krux code's size as a side name: "33 × 33".
fn square(n: u8) -> Text {
    Text::fill(EN.starter_tpl_square, &[&n.to_string(), &n.to_string()])
}

/// What the Krux codes of a size hold.
fn size_line(n: u8) -> &'static str {
    match n {
        25 => EN.starter_tpl_size_25,
        29 => EN.starter_tpl_size_29,
        33 => EN.starter_tpl_size_33,
        _ => EN.starter_tpl_size_37,
    }
}

/// The Krux code's rows: Size, and under it what the size holds.
fn krux_rows(state: &State) -> Vec<Block<'_, Press>> {
    vec![
        segmented(
            EN.starter_tpl_size,
            SIZES
                .iter()
                .map(|&n| (Shown::made(square(n)), Press::Size(n)))
                .collect(),
            SIZES.iter().position(|&n| n == state.size),
        ),
        Block::Fact {
            label: Shown::made(square(state.size)),
            value: Shown::plain(size_line(state.size)),
            mono: false,
        },
    ]
}

impl Present for PrintTemplates {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let button = |label: &'static str, style: Style, press: Press| ButtonModel {
            label: Shown::plain(label),
            style,
            offered: gate(state, view, press),
            chosen: false,
            icon: None,
        };
        let forms = templates();
        let form = segmented(
            EN.starter_tpl_form,
            forms
                .iter()
                .map(|&t| (Shown::plain(template_name(t)), Press::Template(t)))
                .collect(),
            forms.iter().position(|&t| t == state.form),
        );
        let places = Block::Fact {
            label: Shown::plain(EN.starter_tpl_places),
            value: Shown::made(Text::of(&state.places.to_string())),
            mono: false,
        };
        let mut blocks = vec![Block::Heading(Shown::plain(EN.starter_row_templates)), form];
        match state.form {
            Template::Words => blocks.extend(words_rows(state)),
            Template::Codex32 => blocks.extend(codex32_rows(state)),
            Template::Krux => blocks.extend(krux_rows(state)),
        }
        blocks.extend([
            places,
            Block::Buttons(vec![
                button(EN.starter_tpl_fewer, Style::Outlined, Press::Fewer),
                button(EN.starter_tpl_more, Style::Outlined, Press::More),
            ]),
            Block::Buttons(vec![
                button(EN.starter_tpl_print, Style::Filled, Press::Print),
                button(EN.starter_tpl_save, Style::Tonal, Press::Save),
            ]),
        ]);
        if let Some(path) = &state.saved {
            blocks.push(Block::Good(CautionModel {
                text: Shown::made(Text::fill(EN.starter_tpl_saved, &[path.as_str()])),
                size: CautionSize::Body,
            }));
            blocks.push(Block::Buttons(vec![button(
                EN.starter_tpl_open,
                Style::Tonal,
                Press::Open,
            )]));
        }
        if state.open_failed {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::plain(EN.starter_tpl_not_opened),
                size: CautionSize::Body,
            }));
        }
        if state.failed {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::plain(EN.starter_tpl_not_saved),
                size: CautionSize::Body,
            }));
        }
        let page = MenuPageModel::new(
            SCROLL,
            1,
            vec![Section {
                label: None,
                body: Body::Block(Content(blocks)),
            }],
            Panes {
                left: Left::Session(Mode::Page),
                tile: Tile::Fill,
                narrow: Narrow::OneColumn,
                tile_scroll: SCROLL,
            },
        );
        Model { page }
    }
}
