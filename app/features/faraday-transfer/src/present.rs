use faraday_kernel::medium::Words;
use faraday_kernel::{Line, Refused, Show, View, Worded, failure_words};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldEdit, FieldModel, KeyFn, Offered, Role, RowModel,
    Shown, Style,
};
use faraday_present::{Present, offer};
use faraday_qr::envelope::MAX_FILE;
use faraday_scan_part::said::receive as receive_line;
use faraday_secrets::MAX_TEXT;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::state::{Check, Kind, NotSent, Saved, base_name};
use crate::{Model, Msg, Press, Refusal, State, Transfer};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoOpen => Line::Fixed(s.transfer_no_open),
            Refusal::NotShown => Line::Fixed(s.transfer_text_not_shown),
        }
    }
}

impl Refused for Refusal {}

/// A size as Faraday writes one: decimal units, one decimal from KB up.
fn size_text(s: &Strings, bytes: u64) -> Text {
    let tenths = |unit: f64| Text::of(&format!("{:.1}", bytes as f64 / unit));
    if bytes >= 1_000_000_000 {
        Text::fill(s.kind_line_gb, &[tenths(1e9).as_str()])
    } else if bytes >= 1_000_000 {
        Text::fill(s.kind_line_mb, &[tenths(1e6).as_str()])
    } else if bytes >= 1000 {
        Text::fill(s.kind_line_kb, &[tenths(1e3).as_str()])
    } else {
        Text::fill(s.stick_visit_size_bytes, &[bytes.to_string().as_str()])
    }
}

/// A secret's name as the check's line says it: the scanner's name of it, in lower case.
fn kind_name(s: &Strings, k: Kind) -> Text {
    let name = match k {
        Kind::SeedWords => s.read_seed_words,
        Kind::SeedQr => s.read_seedqr,
        Kind::CompactSeedQr => s.read_compact_seedqr,
        Kind::Codex32Secret => s.read_codex32_secret,
        Kind::Codex32Share => s.read_codex32_share,
        Kind::Slip39Share => s.read_slip39_share,
        Kind::BadChecksum => s.read_bad_checksum,
        Kind::Aezeed => s.read_aezeed,
        Kind::Wif => s.read_private_key,
        Kind::Xprv => s.read_xprv,
        Kind::UrSeed => s.read_ur_seed,
        Kind::Nostr => s.read_nostr_secret,
        Kind::SpendKey => s.read_spend_key,
        Kind::Paperkey => s.read_paperkey,
        Kind::Totp => s.read_totp,
        Kind::Entries => s.read_entries,
        Kind::Wallet => s.read_wallet,
    };
    let mut c = name.chars();
    let first: String = c
        .next()
        .map(|f| f.to_lowercase().collect())
        .unwrap_or_default();
    Text::of(&format!("{first}{}", c.as_str()))
}

/// The line under the field: why the text is not shown, or none.
fn check_line(s: &Strings, check: Check) -> Option<Text> {
    match check {
        Check::Fine => None,
        Check::TooLong => Some(Text::fill(
            s.transfer_text_too_long,
            &[size_text(s, MAX_TEXT as u64).as_str()],
        )),
        Check::Secret(k) => Some(Text::fill(
            s.transfer_text_secret,
            &[kind_name(s, k).as_str()],
        )),
        Check::Inside(k) => Some(Text::fill(
            s.transfer_text_maybe_secret,
            &[kind_name(s, k).as_str()],
        )),
        Check::Partial => Some(Text::of(s.transfer_text_partial)),
        Check::SeedHex => Some(Text::of(s.transfer_text_seed_hex)),
    }
}

fn fact<'s>(label: &'static str, value: Shown<'s>) -> Block<'s, Press> {
    Block::Fact {
        label: Shown::plain(label),
        value,
        mono: false,
    }
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: offer::<Press, Transfer>(state, &Msg::from(press.clone()), press, view),
        chosen: false,
        icon: None,
    }
}

/// Why the last file picked was not sent.
fn not_sent(s: &'static Strings, view: &View<'_>, why: &NotSent) -> Text {
    match why {
        NotSent::Larger => Text::fill(
            s.transfer_larger_than,
            &[
                size_text(s, MAX_FILE as u64).as_str(),
                Words::of(s, view.facts.medium).a_noun(),
            ],
        ),
        NotSent::Empty(name) => Text::fill(s.transfer_is_empty, &[name.as_str()]),
        NotSent::Unread(name, why) => {
            let why = match failure_words(why, s) {
                Line::Fixed(t) => Text::of(t),
                Line::Filled(t) => t,
            };
            Text::fill(s.transfer_not_read, &[name.as_str(), why.as_str()])
        }
    }
}

/// Send: why the last file was not sent, or the file being read; then the files of the computer's
/// Downloads folder with their sizes, one over what Transfer sends marked so, each pressed shown
/// as codes.
fn send<'s>(state: &State, view: &View<'s>, s: &'static Strings, b: &mut Vec<Block<'s, Press>>) {
    b.push(Block::Heading(Shown::plain(s.transfer_send)));
    if let Some(dir) = view.facts.downloads.as_ref().map(|d| &d.dir) {
        b.push(Block::Fact {
            label: Shown::plain(s.transfer_folder),
            value: Shown::made(dir.clone()),
            mono: true,
        });
    }
    if let Some(path) = state.reading() {
        let name = base_name(path.as_str());
        b.push(fact(
            s.transfer_send,
            Shown::made(Text::fill(s.transfer_reading, &[name])),
        ));
    } else if let Some(why) = state.refused() {
        b.push(Block::Lost(CautionModel {
            text: Shown::made(not_sent(s, view, why)),
            size: CautionSize::Body,
        }));
    }
    let files = view.facts.downloads.as_ref().map(|d| d.files.as_slice());
    match files {
        Some(files) if !files.is_empty() => b.push(Block::Rows(
            files
                .iter()
                .enumerate()
                .map(|(i, (name, size))| RowModel {
                    headline: Shown::made(name.clone()),
                    supporting: Shown::made(size_text(s, *size)),
                    trailing: (*size > MAX_FILE as u64).then(|| {
                        (
                            Shown::made(Text::fill(
                                s.transfer_over,
                                &[size_text(s, MAX_FILE as u64).as_str()],
                            )),
                            Role::Warning.paint(),
                        )
                    }),
                    offered: offer::<Press, Transfer>(
                        state,
                        &Msg::from(Press::Send(i)),
                        Press::Send(i),
                        view,
                    ),
                    chosen: false,
                    whole: false,
                    chevron: false,
                })
                .collect(),
        )),
        _ => b.push(fact(s.transfer_send, Shown::plain(s.transfer_no_files))),
    }
}

/// Receive: the camera, the folder where the computer opens one, and what was saved this session,
/// newest first.
fn receive<'s>(state: &State, view: &View<'s>, s: &'static Strings, b: &mut Vec<Block<'s, Press>>) {
    b.push(Block::Heading(Shown::plain(s.transfer_receive)));
    let mut buttons = vec![button(
        state,
        view,
        s.transfer_scan_camera,
        Style::Filled,
        Press::Receive,
    )];
    if view.facts.abilities.opens {
        buttons.push(button(
            state,
            view,
            s.transfer_open_folder,
            Style::Outlined,
            Press::OpenFolder,
        ));
    }
    b.push(Block::Buttons(buttons));
    for saved in state.saved().iter().rev() {
        let line = CautionModel {
            text: Shown::made(receive_line(&saved.said(), s)),
            size: CautionSize::Body,
        };
        b.push(match saved {
            Saved {
                result: Ok(_),
                secret: false,
            } => Block::Good(line),
            _ => Block::Caution(line),
        });
    }
}

/// Send text: the field, its size and the check's line, Paste, Clear and Show as QR.
fn send_text<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    b: &mut Vec<Block<'s, Press>>,
) {
    b.push(Block::Heading(Shown::plain(s.transfer_send_text)));
    let read = state.text().read(0);
    let edit = read.window_edit();
    b.push(Block::Field(FieldModel {
        keys: KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Message),
            Press::Typing,
        )
        .placed(|p| Press::Field(faraday_text_field::Press::placed(p.to, p.double, p.drag))),
        edit: Some(FieldEdit {
            first: read.first(),
            caret: edit.caret,
            anchor: edit.anchor,
        }),
        label: Some(Shown::plain(s.transfer_text_label)),
        text: Shown::secret(read.window()),
        focused: true,
        error: check_line(s, state.check()).map(Shown::made),
        offered: Offered::Yes(Press::Field(faraday_text_field::Press::Field)),
    }));
    if !state.text().is_empty() {
        let typed = state.text().secret().as_str().trim();
        let chars = typed.chars().count().to_string();
        let size = size_text(s, typed.len() as u64);
        b.push(fact(
            s.transfer_text_label,
            Shown::made(Text::fill(
                s.transfer_text_count,
                &[chars.as_str(), size.as_str()],
            )),
        ));
    }
    let mut buttons = Vec::new();
    if view.facts.abilities.clipboard {
        buttons.push(button(
            state,
            view,
            s.transfer_text_paste,
            Style::Outlined,
            Press::Paste,
        ));
    }
    if !state.text().is_empty() {
        buttons.push(button(
            state,
            view,
            s.transfer_text_clear,
            Style::Outlined,
            Press::Clear,
        ));
    }
    let style = if state.sendable() {
        Style::Filled
    } else {
        Style::Outlined
    };
    buttons.push(button(state, view, s.show_as_qr, style, Press::Show));
    b.push(Block::Buttons(buttons));
}

impl Present for Transfer {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut b = Vec::new();
        receive(state, view, s, &mut b);
        send_text(state, view, s, &mut b);
        send(state, view, s, &mut b);
        Content(b)
    }
}
