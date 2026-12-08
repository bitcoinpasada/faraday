//! The wallet's card and its structure chart as `present` hands them to the organisms
//! (`main`'s compact wallet card and `glance` chart): the words and what each press does; the
//! drawing is the kit's.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{WaitingItem, WalletView};
use faraday_kernel::{Show, View};
use faraday_organisms::chart::{
    CardLine, CardName, ChartModel, Direction, LineLook, LineModel, NodeModel, Signatures, Signing,
    Source, Tone, WalletCardModel,
};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::{Offered, Role, Shown};
use faraday_present::offer;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::keycheck::{Count, Mark};
use crate::present::{Ready, ready_of, shape};
use crate::{Msg, Press, State, Wallets};

/// The offered press: the one gate decides (04 V11).
fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Wallets>(state, &Msg::Press(press.clone()), press, view)
}

/// What a key row says of its key, and the tone it is said in.
fn mark_line<'s>(mark: &Mark, waits: bool, s: &'s Strings) -> (Shown<'s>, Role) {
    match mark {
        Mark::Yours { single } => {
            let line = match (waits, single) {
                (false, false) => s.mscheck_yours,
                (false, true) => s.mscheck_yours_single,
                (true, false) => s.mscheck_yours_waiting,
                (true, true) => s.mscheck_yours_waiting_single,
            };
            (Shown::plain(line), Role::Ok)
        }
        Mark::Checked => (Shown::plain(s.keycheck_checked), Role::Ok),
        Mark::Unchecked => (Shown::plain(s.keycheck_unchecked), Role::Warning),
        Mark::Wrong { fingerprint, path } => (
            Shown::made(Text::fill(
                s.mscheck_wrong_key,
                &[
                    &faraday_text::text!("{}", fingerprint),
                    &faraday_text::text!("{}", path),
                ],
            )),
            Role::Error,
        ),
    }
}

/// The line under the card's name that counts the keys not checked.
fn count_line<'s>(count: Count, s: &'s Strings) -> Option<CardLine<'s, Press>> {
    let (text, tone) = match count {
        Count::NoLine => return None,
        Count::All => (Shown::plain(s.keycheck_line_all), Role::Ok),
        Count::Unchecked(1) => (Shown::plain(s.keycheck_line_one), Role::Warning),
        Count::Unchecked(n) => (
            Shown::made(Text::fill(
                s.keycheck_line_many,
                &[&faraday_text::text!("{}", n)],
            )),
            Role::Warning,
        ),
    };
    Some(CardLine {
        text,
        tone: tone.paint(),
        press: None,
    })
}

/// A wallet's card.
fn card<'s>(
    state: &'s State,
    view: &View<'s>,
    w: &WalletView,
    loaded: &[Fingerprint],
    s: &'s Strings,
) -> WalletCardModel<'s, Press> {
    let name = match state.renaming() {
        Some((id, typed)) if id == w.id => CardName::Typing {
            typed: Shown::made(Text::of(typed)),
            press: Press::Rename(w.id),
        },
        _ => CardName::Shown {
            name: Shown::made(w.name.clone()),
            rename_label: Shown::plain(s.compact_rename),
            // No key reaches the feature yet, so a name cannot be typed.
            rename: Offered::No,
        },
    };
    let mut lines = vec![CardLine {
        text: Shown::made(shape(&w.policy, s)),
        tone: Role::OnSurfaceVariant.paint(),
        press: None,
    }];
    lines.extend(count_line(state.count(w.id), s));
    // A silent payments wallet's own page: its address, labels, scan key and descriptor.
    if w.policy.silent().is_some() {
        lines.push(CardLine {
            text: Shown::plain(s.silent_silent_payments),
            tone: Role::OnSurface.paint(),
            press: Some(gate(state, view, Press::Silent(w.id))),
        });
    }
    let (ready, here, need) = ready_of(&w.policy, loaded);
    let (here_n, need_n) = (here.min(need), need);
    let signing = if ready == Ready::Spend {
        Signing::Can {
            tag: Shown::plain(s.compact_can_spend),
            status: Tone::Ok,
        }
    } else {
        Signing::Short {
            label: Shown::plain(s.compact_scan_a_key),
            // The scan does not name its wallet, and the composite drops it.
            offered: Offered::No,
        }
    };
    WalletCardModel {
        name,
        lines,
        signatures: Some(Signatures {
            needed: need_n,
            here: here_n,
            line: Shown::made(Text::fill(
                s.compact_of_signatures,
                &[
                    &faraday_text::text!("{}", here_n),
                    &faraday_text::text!("{}", need_n),
                ],
            )),
            signing,
        }),
    }
}

/// A wallet's chart: the wallet, then its keys. Each key of several is ticked as compared with its
/// own device by a press on its node, the box its sign, and its holder named by a press on its own
/// line.
fn chart<'s>(
    state: &'s State,
    view: &View<'s>,
    w: &WalletView,
    held: &[Fingerprint],
    s: &'s Strings,
) -> ChartModel<'s, Press> {
    let mut lines = vec![LineModel::body(
        Shown::made(Text::of(&format!("#{}", w.policy.checksum()))), // public text: a wallet's name, fingerprint and checksum
        Role::OnSurfaceVariant,
    )];
    // While a key is not checked, the wallet's node says how many, in the caution tone.
    match state.count(w.id) {
        Count::Unchecked(1) => lines.push(LineModel::label(
            Shown::plain(s.keycheck_node_one),
            Role::Warning,
        )),
        Count::Unchecked(n) => lines.push(LineModel::label(
            Shown::made(Text::fill(
                s.keycheck_node_many,
                &[&faraday_text::text!("{}", n)],
            )),
            Role::Warning,
        )),
        Count::NoLine | Count::All => {}
    }
    let wallet = NodeModel {
        title: Shown::made(w.name.clone()),
        tag: None,
        lines,
        button: Some((
            Shown::plain(s.glance_sheet_public_files),
            faraday_organisms::Look::Tonal,
            gate(state, view, Press::PublicFiles(w.id)),
        )),
        press: None,
        tick: None,
    };
    let rows = state.rows(w.id);
    let keys: Vec<NodeModel<'s, Press>> = w
        .policy
        .keys()
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let fp = key.fingerprint();
            let fp_text = fp.map_or_else(String::new, |f| f.to_string()); // public text: a wallet's name, fingerprint and checksum
            let mut lines = Vec::new();
            let mut tick = None;
            if let Some(row) = rows.get(i) {
                let (text, tone) = mark_line(&row.mark, row.waits(held), s);
                lines.push(LineModel::label(text, tone));
                if matches!(row.mark, Mark::Checked | Mark::Unchecked) {
                    tick = Some((
                        row.mark == Mark::Checked,
                        gate(
                            state,
                            view,
                            Press::Tick {
                                wallet: w.id,
                                key: i as u8,
                            },
                        ),
                    ));
                }
            }
            if fp.is_some() {
                let mut name =
                    LineModel::label(Shown::plain(s.glance_sheet_name_holder), Role::Primary);
                // Naming a holder is not built: the chart's sheet is not drawn.
                name.press = Some(Offered::No);
                lines.push(name);
            }
            NodeModel {
                title: Shown::made(Text::fill(
                    s.glance_key_fingerprint,
                    &[&faraday_text::text!("{}", i + 1), &fp_text],
                )),
                tag: None,
                lines,
                button: None,
                press: None,
                tick,
            }
        })
        .collect();
    let to: Vec<(usize, usize)> = (0..keys.len()).map(|k| (1, k)).collect();
    ChartModel {
        direction: Direction::WalletFirst,
        rows: [vec![wallet], keys, Vec::new()],
        sources: vec![Source {
            from: (0, 0),
            to,
            look: LineLook::WALLET,
        }],
    }
}

/// The card of wallet `w` and its chart, in one column.
pub(crate) fn content<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
    w: &WalletView,
) -> Content<'s, Press> {
    let s = show.strings();
    let loaded: Vec<Fingerprint> = view.session.keys().all().map(|k| k.fingerprint).collect();
    // The keys still held for their backup: a Yours key among them signs once it is done.
    let held: Vec<Fingerprint> = view
        .session
        .waiting()
        .iter()
        .filter_map(|w| match w {
            WaitingItem::Held(id) => view.session.key(*id).filter(|k| k.held),
            _ => None,
        })
        .map(|k| k.fingerprint)
        .collect();
    Content(vec![
        Block::Part(Organism::WalletCard(card(state, view, w, &loaded, s))),
        Block::Part(Organism::Chart(chart(state, view, w, &held, s))),
    ])
}
