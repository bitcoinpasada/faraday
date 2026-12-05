use faraday_kernel::session::{FileKind, WalletView};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_present::Present;
use faraday_strings::Strings;
use faraday_text::{Text, text};

use crate::list::Outcome;
use crate::look::{Found, Look, Script};
use crate::model::{Card, Fact, List, ListRow, Words};
use crate::read::Unread;
use crate::ways::{self, Way};
use crate::{Addresses, Model, Refusal, Said, Secret, State, Why};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::FileGone => Line::Fixed(show.strings().decode_file_gone),
        }
    }
}

/// An address in groups of four, so a long one wraps.
fn grouped(s: &str) -> Text {
    let mut out = Text::with_room(s.len() + s.len() / 4);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// What the page says under the field of a text it did not check.
pub(crate) fn why_words(s: &Strings, why: Why) -> Text {
    match why {
        Why::PastedNothing => Text::of(s.pasted_nothing),
        Why::Secret(Secret::Words) => Text::of(s.pasted_words),
        Why::Secret(Secret::PrivateKey) => Text::of(s.pasted_private_key),
        Why::Secret(Secret::SeedQr) => Text::of(s.pasted_seedqr),
        Why::Secret(Secret::Share) => Text::of(s.pasted_share),
        Why::Unread(u) => unread_words(s, u),
        Why::NotBitcoin => Text::of(s.address_check_not_bitcoin),
        Why::NotMade => Text::of(s.create_not_made_yet),
        Why::NotText => Text::of(s.address_check_not_text),
        Why::Descriptor => Text::of(s.address_check_descriptor),
        Why::NoneInFile => Text::of(s.address_check_none_in_file),
        Why::NotSearchable => Text::of(s.explore_not_an_address),
    }
}

fn unread_words(s: &Strings, u: Unread) -> Text {
    match u {
        Unread::UriRequired => Text::of(s.address_note_uri_required),
        Unread::UriMalformed => Text::of(s.address_note_uri_malformed),
        Unread::ChecksumFails => Text::of(s.address_note_that_address_fails),
        Unread::WrongNetwork { of, here } => Text::fill(
            s.address_note_wrong_network,
            &[
                Text::ascii_lowercase(of.name()).as_str(),
                Text::ascii_lowercase(here.name()).as_str(),
            ],
        ),
    }
}

/// "Native SegWit": a script's name as the account line says it.
fn script_name(s: &Strings, t: Script) -> Text {
    let name = match t {
        Script::Legacy => s.wallet_legacy,
        Script::Nested => s.wallet_nested_segwit,
        Script::Native => s.wallet_native_segwit,
        Script::Taproot => s.wallet_taproot,
    };
    let mut chars = name.chars();
    let mut out = Text::new();
    if let Some(first) = chars.next() {
        out.extend(first.to_uppercase());
    }
    out.push_str(chars.as_str());
    out
}

/// A key's line with a no-break space after the dot, so that where it does not fit it wraps after
/// the fingerprint.
fn keep_path(line: &Text) -> Text {
    Text::replaced(line, " · ", " ·\u{a0}")
}

fn fact(label: &'static str, value: Text, mono: bool) -> Fact {
    Fact {
        label,
        lines: vec![value],
        mono,
        address: false,
    }
}

/// The address checked, raw: the address block groups it.
fn address_fact(s: &Strings, look: &Look) -> Fact {
    Fact {
        label: s.address_check_address,
        lines: vec![look.address.clone()],
        mono: true,
        address: true,
    }
}

/// What a miss says it searched: how far, and in what.
fn searched(s: &Strings, look: &Look) -> Text {
    let looked = Text::num(u64::from(look.looked()));
    let (w, a) = look.counts();
    let wallets = if w == 1 {
        Text::of(s.address_check_wallet_one)
    } else {
        Text::fill(s.address_check_wallets, &[Text::num(w as u64).as_str()])
    };
    let accounts = if a == 1 {
        Text::of(s.address_check_account_one)
    } else {
        Text::fill(s.address_check_accounts, &[Text::num(a as u64).as_str()])
    };
    let of = match (w, a) {
        (1, 0) => look.first_name().cloned().unwrap_or_default(),
        (_, 0) => wallets,
        (0, _) => accounts,
        _ => Text::fill(
            s.address_check_wallets_accounts,
            &[wallets.as_str(), accounts.as_str()],
        ),
    };
    Text::fill(
        s.address_check_searched_value,
        &[looked.as_str(), of.as_str()],
    )
}

fn found_card(s: &Strings, look: &Look, f: &Found, wallets: &[WalletView]) -> Card {
    let place = Text::fill(
        if f.change {
            s.address_check_change
        } else {
            s.address_check_receive
        },
        &[Text::num(u64::from(f.index)).as_str()],
    );
    let mut facts = vec![
        address_fact(s, look),
        fact(s.address_check_place, place, false),
    ];
    let head = if f.account {
        facts.push(fact(
            s.address_check_account,
            Text::fill(
                s.address_check_account_value,
                &[script_name(s, f.script).as_str(), "0"],
            ),
            false,
        ));
        let lines = f
            .keys
            .iter()
            .map(|(fp, path)| key_line(s, fp, path))
            .collect();
        facts.push(Fact {
            label: s.address_check_path,
            lines,
            mono: true,
            address: false,
        });
        Text::fill(s.address_check_found_key, &[f.name.as_str()])
    } else {
        let shape = match f.multi {
            Some((m, n)) => Text::fill(
                s.sidebar_count,
                &[Text::num(m as u64).as_str(), Text::num(n as u64).as_str()],
            ),
            None => Text::of(s.sidebar_single_key),
        };
        facts.push(fact(s.address_check_wallet, shape, false));
        let lines: Vec<Text> = f
            .keys
            .iter()
            .map(|(fp, path)| key_line(s, fp, path))
            .collect();
        facts.push(Fact {
            label: if lines.len() == 1 {
                s.address_check_path
            } else {
                s.address_check_keys
            },
            lines,
            mono: true,
            address: false,
        });
        Text::fill(s.address_check_found, &[f.name.as_str()])
    };
    Card {
        found: true,
        head,
        facts,
        looks: Vec::new(),
        stoppable: false,
        ways: ways::to(look, wallets)
            .map(|to| {
                let way = to.way();
                let words = match way {
                    Way::Open => s.explore_open_wallet,
                    Way::Make => s.explore_make_wallet,
                };
                (way, words)
            })
            .into_iter()
            .collect(),
    }
}

fn key_line(s: &Strings, fp: &faraday_bip::keys::Fingerprint, path: &Text) -> Text {
    keep_path(&Text::fill(
        s.address_check_key_path,
        &[text!("{fp}").as_str(), path.as_str()],
    ))
}

/// The card of a look: found where, or the miss with the longer looks offered.
fn card(s: &Strings, look: &Look, wallets: &[WalletView]) -> Card {
    if let Some(f) = look.found() {
        return found_card(s, look, f, wallets);
    }
    let progress = look.progress();
    let value = match progress {
        Some((done, depth)) => Text::fill(
            s.read_look_progress,
            &[
                Text::num(u64::from(done)).as_str(),
                Text::num(u64::from(depth)).as_str(),
            ],
        ),
        None => searched(s, look),
    };
    let looks = if progress.is_some() || look.ended() {
        Vec::new()
    } else {
        look.offered()
            .map(|(i, d)| {
                (
                    i,
                    Text::fill(s.read_look_further, &[Text::num(u64::from(d)).as_str()]),
                )
            })
            .collect()
    };
    Card {
        found: false,
        head: Text::of(s.address_check_missed),
        facts: vec![
            address_fact(s, look),
            fact(s.address_check_searched, value, false),
        ],
        looks,
        stoppable: progress.is_some(),
        ways: Vec::new(),
    }
}

/// A row's line: where it was found, that it was not, or why it is refused.
fn row_line(s: &Strings, outcome: &Outcome) -> (Text, bool) {
    match outcome {
        Outcome::Unread(u) => (unread_words(s, *u), false),
        Outcome::Checked(look) => (
            match look.found() {
                Some(f) if f.account => Text::fill(s.address_check_found_key, &[f.name.as_str()]),
                Some(f) => Text::fill(s.address_check_found, &[f.name.as_str()]),
                None => Text::of(s.address_check_missed),
            },
            true,
        ),
    }
}

impl Present for Addresses {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let (typed, edit) = crate::drawn::drawn(state);
        let shown = state.list().and_then(|l| l.shown);
        let open_look = match shown {
            Some(i) => state
                .list()
                .and_then(|l| l.rows.get(i))
                .and_then(|r| match &r.outcome {
                    Outcome::Checked(look) => Some(&**look),
                    Outcome::Unread(_) => None,
                }),
            None => state.look(),
        };
        let nothing = state.field().is_empty() && state.list().is_none() && state.look().is_none();
        let files = view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind == FileKind::Text)
            .map(|f| (f.id, f.name.duplicate()))
            .collect();
        let list = match (state.list(), shown) {
            (Some(l), None) => Some(List {
                count: Text::fill(
                    s.address_check_read_count,
                    &[
                        Text::num(l.rows.len() as u64).as_str(),
                        Text::num(l.total as u64).as_str(),
                    ],
                ),
                rows: l
                    .rows
                    .iter()
                    .map(|r| {
                        let (line, opens) = row_line(s, &r.outcome);
                        ListRow {
                            address: grouped(r.address.as_str()),
                            line,
                            opens,
                        }
                    })
                    .collect(),
            }),
            _ => None,
        };
        Model {
            words: Words {
                title: s.address_check_title,
                field: s.address_check_field,
                no_address: s.address_check_no_address,
                choose_file: s.address_check_choose_file,
                from_file: s.address_check_file,
                scan: s.address_check_scan,
                paste: s.scan_paste,
                load_first: s.address_check_load_first,
                another: s.decode_another,
                back: s.decode_back_back,
                stop: s.read_look_stop,
            },
            typed,
            edit,
            error: state.refusal().map(|w| why_words(s, w)).or_else(|| {
                state
                    .make_why()
                    .map(|w| crate::explore::present::make_words(s, w))
            }),
            files,
            empty: nothing,
            can_paste: view.facts.abilities.clipboard,
            load_first: state.load_first(),
            list,
            card: open_look.map(|l| card(s, l, view.session.wallets())),
            row_open: shown.is_some(),
        }
    }
}
