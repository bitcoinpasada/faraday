use faraday_kernel::session::FileKind;
use faraday_kernel::{Line as Said_, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, FieldEdit, FieldModel, Offered, RowModel, Shown, Style,
};
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::{Strings, fill};
use faraday_text::Text;

use crate::state::{Card, Head, MAX_AMOUNTS, Note, Read, Script, Source, Tool, Word};
use crate::units::{self, UNITS};
use crate::{Calculators, Press, Refusal, Said};

/// A press on a card: the calculators' own, under the flow's.
type Of = FlowPress<Card, Press>;

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Said_ {
        match *self {}
    }
}

impl Refused for Refusal {}

/// The names of what a scanned secret can be, in the order `update::secret_index` counts them.
fn secret_name(s: &Strings, i: u8) -> &'static str {
    match i {
        0 => s.read_seed_words,
        1 => s.read_seedqr,
        2 => s.read_compact_seedqr,
        3 => s.read_codex32_secret,
        4 => s.read_codex32_share,
        5 => s.read_slip39_share,
        6 => s.read_bad_checksum,
        7 => s.read_aezeed,
        8 => s.read_private_key,
        9 => s.read_xprv,
        10 => s.read_ur_seed,
        11 => s.read_nostr_secret,
        12 => s.read_spend_key,
        13 => s.read_paperkey,
        14 => s.read_totp,
        15 => s.read_entries,
        16 => s.read_wallet,
        _ => s.read_split_sheets,
    }
}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Said_ {
        let s = show.strings();
        match self {
            Said::TooLong => Said_::Fixed(s.tools_too_long),
            Said::NotUsedHere(i) => {
                Said_::Filled(Text::fill(s.read_not_here, &[secret_name(s, *i)]))
            }
            Said::NoSuchFile => Said_::Fixed(s.calculators_file_gone),
            Said::NotAdded => Said_::Fixed(s.calculators_not_added),
            Said::ConfirmInWallets => Said_::Fixed(s.calculators_confirm_in_wallets),
        }
    }
}

fn tool_name(s: &Strings, t: Tool) -> &'static str {
    match t {
        Tool::Hashes => s.tools_hashes,
        Tool::Encodings => s.tools_encodings,
        Tool::Descriptor => s.tools_descriptor_checksum,
        Tool::ConvertKey => s.tools_convert_key,
        Tool::Units => s.tools_units,
        Tool::Miniscript => s.tools_miniscript,
    }
}

fn field_label(s: &Strings, t: Tool) -> &'static str {
    match t {
        Tool::Hashes => s.tools_text_or_hex,
        Tool::Encodings => s.tools_base58_bech32,
        Tool::Descriptor => s.tools_a_descriptor,
        Tool::ConvertKey => s.tools_an_xpub_ypub,
        Tool::Units => s.tools_an_amount,
        Tool::Miniscript => s.tools_a_policy_e_g,
    }
}

fn head_name(s: &Strings, h: Head) -> &'static str {
    match h {
        Head::Bytes => s.tools_bytes,
        Head::Sha256 => "SHA-256",
        Head::Sha256d => "SHA-256d",
        Head::Hash160 => "HASH160",
        Head::Encoding => s.tools_encoding,
        Head::Prefix => s.tools_prefix,
        Head::Version => s.tools_version,
        Head::Checksum => s.tools_checksum,
        Head::Given => s.tools_given,
        Head::WithChecksum => s.tools_with_checksum_label,
        Head::Wallet => s.tools_wallet,
        Head::Keys => s.tools_keys,
        Head::Bip32 => "BIP-32",
        Head::Legacy => s.tools_legacy,
        Head::NestedSegwit => s.tools_nested_segwit,
        Head::NativeSegwit => s.tools_native_segwit,
        Head::Taproot => s.tools_taproot,
        Head::Depth => s.tools_depth,
        Head::Fingerprint => s.tools_fingerprint,
        Head::Child => s.tools_child,
        Head::Descriptor => s.tools_descriptor,
        Head::SpendPaths => s.tools_spend_paths,
    }
}

fn word_name(s: &Strings, w: Word) -> &'static str {
    match w {
        Word::Base58Check => s.tools_encoding_base58check,
        Word::Base58 => s.tools_encoding_base58,
        Word::Bech32 => s.tools_encoding_bech32,
        Word::Bech32m => s.tools_encoding_bech32m,
        Word::Hex => s.tools_encoding_hex,
        Word::Holds => s.tools_holds,
        Word::DoesNotHold => s.tools_does_not_hold,
        Word::OneThisDevice => s.tools_one_this_device,
        Word::NotLoadable => s.tools_not_loadable,
        Word::KeysNeedOrigins => s.tools_keys_need_origins,
    }
}

/// The line that says key `later` is the same key as key `first` (counted from 0), or that one
/// key is used twice.
fn repeated_key_line(s: &Strings, first: usize, later: usize) -> String {
    if first == later {
        fill(s.tools_key_used_twice, &[&(later + 1).to_string()])
    } else {
        fill(
            s.tools_key_same_as,
            &[&(later + 1).to_string(), &(first + 1).to_string()],
        )
    }
}

fn note_words(s: &Strings, n: Note, detail: &str) -> Text {
    match n {
        Note::NotHex => Text::of(s.tools_not_hex),
        Note::NotEncoded => Text::of(s.tools_not_base58_bech32),
        Note::NotDescriptor => Text::of(s.tools_not_a_descriptor),
        Note::ExtendedPrivate => Text::of(s.tools_that_is_an_extended),
        Note::NotKey => Text::of(s.tools_not_an_extended),
        Note::NotPolicy => Text::fill(s.tools_miniscript_not_policy, &[detail]),
        Note::NoScript => Text::fill(s.tools_miniscript_no_script, &[detail]),
        Note::LoneKeyTaproot => Text::of(s.tools_miniscript_lone_key),
    }
}

/// One button of a card: its words, what it sends and whether it is the one chosen.
fn button<'s>(label: Shown<'s>, style: Style, press: Press, chosen: bool) -> ButtonModel<'s, Of> {
    ButtonModel {
        label,
        style,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen,
        icon: None,
    }
}

/// Buttons two to a row, so a small panel spends two rows on three and not a row on each.
fn pairs<'s>(b: &mut Vec<Block<'s, Of>>, mut all: Vec<ButtonModel<'s, Of>>) {
    while !all.is_empty() {
        let rest = all.split_off(all.len().min(2));
        b.push(Block::Buttons(core::mem::replace(&mut all, rest)));
    }
}

fn row<'s>(label: Text, press: Press) -> RowModel<'s, Of> {
    RowModel {
        headline: Shown::made(label),
        supporting: Shown::plain(""),
        trailing: None,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen: false,
        whole: false,
        chevron: true,
    }
}

impl Calculators {
    /// How the field is read (Hashes), the unit it is typed in (Units) or what a policy is
    /// wrapped in (Miniscript): one button each.
    fn modes<'s>(&self, s: &'static Strings) -> Vec<ButtonModel<'s, Of>> {
        let plain = |l: &'static str| Shown::plain(l);
        match self.tool() {
            Tool::Hashes => [
                (Read::Auto, s.tools_read_as_automatic),
                (Read::Text, s.tools_text),
                (Read::Hex, s.tools_hex),
            ]
            .into_iter()
            .map(|(r, l)| {
                button(
                    plain(l),
                    Style::Outlined,
                    Press::Read(r),
                    self.read_as() == r,
                )
            })
            .collect(),
            Tool::Units => {
                let unit = self.entry().map_or(0, |e| e.unit);
                UNITS
                    .iter()
                    .enumerate()
                    .map(|(i, (name, _))| {
                        let i = i as u8;
                        button(
                            Shown::made(Text::fill(s.tools_unit_option, &[name])),
                            Style::Outlined,
                            Press::Unit(i),
                            unit == i,
                        )
                    })
                    .collect()
            }
            Tool::Miniscript => [(Script::Segwit, "wsh"), (Script::Taproot, s.tools_taproot)]
                .into_iter()
                .map(|(sc, l)| {
                    button(
                        plain(l),
                        Style::Outlined,
                        Press::Script(sc),
                        self.script() == sc,
                    )
                })
                .collect(),
            Tool::Encodings | Tool::Descriptor | Tool::ConvertKey => Vec::new(),
        }
    }

    /// Units: one tab per amount, and Clear for the one shown where there are several.
    fn amounts<'s>(&self, s: &'static Strings) -> Vec<ButtonModel<'s, Of>> {
        let mut all: Vec<ButtonModel<'s, Of>> = self
            .entries()
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let (name, _) = UNITS.get(usize::from(e.unit)).copied().unwrap_or(UNITS[0]);
                let label = if e.text().is_empty() {
                    Text::fill(s.tools_amount_tab_empty, &[name])
                } else {
                    Text::fill(s.tools_amount_tab, &[e.text(), name])
                };
                button(
                    Shown::made(label),
                    Style::Outlined,
                    Press::Amount(i as u8),
                    i == self.shown(),
                )
            })
            .collect();
        if self.entries().len() > 1 {
            all.push(button(
                Shown::plain(s.tools_clear),
                Style::Text,
                Press::RemoveAmount(self.shown() as u8),
                false,
            ));
        }
        all
    }

    /// The field, Clear and Scan, and the held files and the keys of a key file that can go in.
    fn input<'s>(&'s self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Of>> {
        let tool = self.tool();
        let mut b = Vec::new();
        if tool == Tool::Units {
            pairs(&mut b, self.amounts(s));
        } else {
            pairs(&mut b, self.modes(s));
        }
        let (text, edit) = match self.entry() {
            Some(e) => {
                let r = e.field.read(0);
                let ed = r.window_edit();
                (
                    r.window(),
                    FieldEdit {
                        first: r.first(),
                        caret: ed.caret,
                        anchor: ed.anchor,
                    },
                )
            }
            None => ("", FieldEdit::default()),
        };
        b.push(Block::Field(FieldModel {
            keys: faraday_organisms::KeyFn::root(faraday_organisms::Typing::Private).placed(|p| {
                FlowPress::Own(Press::Field(faraday_text_field::Press::placed(
                    p.to, p.double, p.drag,
                )))
            }),
            edit: Some(edit),
            label: Some(Shown::plain(field_label(s, tool))),
            text: Shown::secret(text),
            focused: true,
            error: None,
            offered: Offered::Yes(FlowPress::Own(Press::Field(
                faraday_text_field::Press::Field,
            ))),
        }));
        let mut ways = vec![button(
            Shown::plain(s.tools_clear),
            Style::Outlined,
            Press::Clear,
            false,
        )];
        if tool.takes_codes() {
            ways.push(button(
                Shown::plain(s.tools_scan),
                Style::Outlined,
                Press::Scan,
                false,
            ));
        }
        b.push(Block::Buttons(ways));
        // Units' unit row goes under its amount, so the amount and its field are drawn before
        // the unit buttons push them off a small panel.
        if tool == Tool::Units {
            pairs(&mut b, self.modes(s));
        }
        if tool.takes_codes() {
            let files: Vec<RowModel<'s, Of>> = view
                .session
                .inbox()
                .iter()
                .filter(|f| {
                    !f.secret && matches!(f.kind, FileKind::Wallet | FileKind::Key | FileKind::Text)
                })
                .map(|f| row(Text::fill(s.tools_from_file, &[&f.name]), Press::File(f.id)))
                .collect();
            if !files.is_empty() {
                b.push(Block::Rows(files));
            }
        }
        if !self.file_keys().is_empty() {
            b.push(Block::Rows(
                self.file_keys()
                    .iter()
                    .enumerate()
                    .map(|(i, k)| row(k.duplicate(), Press::FileKey(i as u8)))
                    .collect(),
            ));
        }
        b
    }

    /// What the calculator worked out: a refusal's line, or a fact for each row; Units' every
    /// unit; Take to Wallets where a descriptor loads.
    fn worked_out<'s>(&'s self, s: &'static Strings) -> Vec<Block<'s, Of>> {
        let mut b = Vec::new();
        let fact = |label: Text, value: Text, mono: bool| Block::Fact {
            label: Shown::made(label),
            value: Shown::made(value),
            mono,
        };
        if self.tool() == Tool::Units {
            let unit = self.entry().map_or(0, |e| e.unit);
            let sats = units::sats(self.text(), unit);
            for ((name, _), v) in UNITS.iter().zip(units::spelled(sats)) {
                b.push(fact(Text::of(name), Text::of(&v), true));
            }
            return b;
        }
        let Some(o) = self.outcome() else {
            return b;
        };
        if let Some(n) = o.note {
            b.push(Block::Caution(CautionModel {
                text: Shown::made(note_words(s, n, o.detail.as_str())),
                size: CautionSize::Label,
            }));
        }
        for r in &o.rows {
            let value = match (r.data.as_str(), r.word) {
                ("", Some(w)) => Text::of(word_name(s, w)),
                (d, Some(w)) => Text::of(&format!("{d} · {}", word_name(s, w))),
                (d, None) => Text::of(d),
            };
            b.push(fact(Text::of(head_name(s, r.head)), value, true));
        }
        if !o.repeats.is_empty() {
            let all: Vec<String> = o
                .repeats
                .iter()
                .map(|&(a, z)| repeated_key_line(s, a, z))
                .collect();
            b.push(fact(
                Text::of(s.tools_keys),
                Text::of(&all.join("\n")),
                true,
            ));
        }
        if o.take && self.tool() == Tool::Descriptor {
            b.push(Block::Buttons(vec![button(
                Shown::plain(s.tools_take_to_wallets),
                Style::Filled,
                Press::Take(
                    Text::of(s.tools_wallet),
                    Text::of(s.tools_typed_in_a_calculator),
                ),
                false,
            )]));
        }
        b
    }
}

impl ShowFlow for Calculators {
    type Press = Press;

    /// The Input goes on with Continue; the Result ends with Done.
    fn onward_label(&self, at: Card, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Card::Input => s.flow_continue,
            Card::Result => s.flow_done,
        }
    }

    /// The Input card is named for its calculator; Units' one card is the calculator.
    fn title(&self, step: Card, show: &Show<'_>) -> Said_ {
        let s = show.strings();
        Said_::Fixed(match step {
            Card::Input => tool_name(s, self.tool()),
            Card::Result => s.tools_card_result,
        })
    }

    fn choice(&self, a: &Source, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Source::Typed => Said_::Fixed(s.calculators_typed),
            Source::Scanned => Said_::Fixed(s.calculators_scanned),
            Source::File(name) => Said_::Filled(name.duplicate()),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, Of> {
        let s = show.strings();
        Content(match (self.tool(), self.at()) {
            // Units is one card: what it converts stands under the field.
            (Tool::Units, _) => {
                let mut b = self.input(view, s);
                b.extend(self.worked_out(s));
                b
            }
            (_, Card::Input) => self.input(view, s),
            (_, Card::Result) => self.worked_out(s),
        })
    }

    /// Units' Add an amount stands at the pane's foot.
    fn under<'s>(&'s self, _view: &View<'s>, show: &Show<'s>) -> Option<Content<'s, Of>> {
        let s = show.strings();
        (self.tool() == Tool::Units && self.entries().len() < MAX_AMOUNTS).then(|| {
            Content(vec![Block::Buttons(vec![button(
                Shown::plain(s.tools_add_amount),
                Style::Outlined,
                Press::AddAmount,
                false,
            )])])
        })
    }
}
