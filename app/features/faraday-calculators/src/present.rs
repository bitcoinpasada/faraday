use faraday_kernel::session::FileKind;
use faraday_kernel::{Line as Said_, Refused, Show, View, Worded};
use faraday_organisms::FieldEdit;
use faraday_present::Present;
use faraday_strings::{Strings, fill};
use faraday_text::Text;

use crate::model::{Choice, Line, Typing, Words};
use crate::state::{Card, Head, Note, Read, Script, Tool, Word};
use crate::units::{self, UNITS};
use crate::{Calculators, Model, Press, Refusal, Said, State};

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

fn choice(label: &str, press: Press, chosen: bool) -> Choice {
    Choice {
        label: Text::of(label),
        press,
        chosen,
    }
}

impl Present for Calculators {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let tool = state.tool();
        let (text, edit) = match state.entry() {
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
        let unit = state.entry().map_or(0, |e| e.unit);
        let modes = match tool {
            Tool::Hashes => [
                (Read::Auto, s.tools_read_as_automatic),
                (Read::Text, s.tools_text),
                (Read::Hex, s.tools_hex),
            ]
            .into_iter()
            .map(|(r, l)| choice(l, Press::Read(r), state.read_as() == r))
            .collect(),
            Tool::Units => UNITS
                .iter()
                .enumerate()
                .map(|(i, (name, _))| {
                    let i = i as u8;
                    choice(
                        &fill(s.tools_unit_option, &[name]),
                        Press::Unit(i),
                        unit == i,
                    )
                })
                .collect(),
            Tool::Miniscript => [(Script::Segwit, "wsh"), (Script::Taproot, s.tools_taproot)]
                .into_iter()
                .map(|(sc, l)| choice(l, Press::Script(sc), state.script() == sc))
                .collect(),
            _ => Vec::new(),
        };
        let amounts: Vec<Choice> = if tool == Tool::Units {
            state
                .entries()
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    let (name, _) = UNITS.get(usize::from(e.unit)).copied().unwrap_or(UNITS[0]);
                    let label = if e.text().is_empty() {
                        fill(s.tools_amount_tab_empty, &[name])
                    } else {
                        fill(s.tools_amount_tab, &[e.text(), name])
                    };
                    choice(&label, Press::Amount(i as u8), i == state.shown())
                })
                .collect()
        } else {
            Vec::new()
        };
        let text_typed = !state.text().is_empty();
        let cards = if tool == Tool::Units || !text_typed && state.card() == Card::Input {
            Vec::new()
        } else {
            vec![
                choice(
                    s.tools_card_input,
                    Press::Card(Card::Input),
                    state.card() == Card::Input,
                ),
                choice(
                    s.tools_card_result,
                    Press::Card(Card::Result),
                    state.card() == Card::Result,
                ),
            ]
        };
        let mut lines = Vec::new();
        let mut note = None;
        let mut take = None;
        if tool == Tool::Units {
            let sats = units::sats(state.text(), unit);
            for ((name, _), v) in UNITS.iter().zip(units::spelled(sats)) {
                lines.push(Line {
                    label: Text::of(name),
                    value: Text::of(&v),
                    mono: true,
                    warn: false,
                });
            }
        } else if let Some(o) = state.outcome() {
            for r in &o.rows {
                let value = match (r.data.as_str(), r.word) {
                    ("", Some(w)) => Text::of(word_name(s, w)),
                    (d, Some(w)) => Text::of(&format!("{d} · {}", word_name(s, w))),
                    (d, None) => Text::of(d),
                };
                lines.push(Line {
                    label: Text::of(head_name(s, r.head)),
                    value,
                    mono: true,
                    warn: r.warn,
                });
            }
            if !o.repeats.is_empty() {
                let all: Vec<String> = o
                    .repeats
                    .iter()
                    .map(|&(a, b)| repeated_key_line(s, a, b))
                    .collect();
                lines.push(Line {
                    label: Text::of(s.tools_keys),
                    value: Text::of(&all.join("\n")),
                    mono: true,
                    warn: true,
                });
            }
            note = o.note.map(|n| note_words(s, n, o.detail.as_str()));
            if o.take && tool == Tool::Descriptor {
                take = Some(Press::Take(
                    Text::of(s.tools_wallet),
                    Text::of(s.tools_typed_in_a_calculator),
                ));
            }
        }
        Model {
            tool,
            card: state.card(),
            tools: Tool::ALL
                .iter()
                .map(|&t| choice(tool_name(s, t), Press::Tool(t), t == tool))
                .collect(),
            modes,
            amounts,
            can_add: tool == Tool::Units && state.entries().len() < crate::state::MAX_AMOUNTS,
            remove: (tool == Tool::Units && state.entries().len() > 1)
                .then_some(Press::RemoveAmount(state.shown() as u8)),
            field: Typing {
                text,
                edit,
                label: field_label(s, tool),
            },
            scan: tool.takes_codes(),
            files: if tool.takes_codes() {
                view.session
                    .inbox()
                    .iter()
                    .filter(|f| {
                        !f.secret
                            && matches!(f.kind, FileKind::Wallet | FileKind::Key | FileKind::Text)
                    })
                    .map(|f| (f.id, Text::fill(s.tools_from_file, &[&f.name])))
                    .collect()
            } else {
                Vec::new()
            },
            file_keys: state
                .file_keys()
                .iter()
                .enumerate()
                .map(|(i, k)| (i as u8, k.duplicate()))
                .collect(),
            cards,
            lines,
            note,
            take,
            words: Words {
                clear: s.tools_clear,
                scan: s.tools_scan,
                from_files: s.tools_from_files,
                add_amount: s.tools_add_amount,
                remove_amount: s.tools_clear,
                take: s.tools_take_to_wallets,
                calculators: s.tools_tools,
            },
        }
    }
}
