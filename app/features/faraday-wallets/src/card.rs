//! The wallet's card and its structure chart as `present` hands them to the organisms
//! (`main`'s compact wallet card and `glance` chart): the words and what each press does; the
//! drawing is the kit's.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::medium::Words;
use faraday_kernel::session::WalletView;
use faraday_kernel::{Show, View, WalletId};
use faraday_organisms::chart::{
    CardLine, CardName, ChartModel, Direction, LineLook, LineModel, NodeModel, Signatures, Signing,
    Source, Tone, WalletCardModel,
};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::row_details::OfferModel;
use faraday_organisms::{
    AddressModel, ButtonModel, CautionModel, CautionSize, Icon, Offered, Role, Shown, Style,
};
use faraday_plan::age::{Interval, NodeAge};
use faraday_plan::{AloneKind, At};
use faraday_present::key_block::over_addresses;
use faraday_present::offer;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::backup_row::{Backup, Spot};
use crate::keycheck::{Count, Mark};
use crate::present::{Ready, ready_of, shape};
use crate::{Act, Msg, Press, State, Wallets, Ways};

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

/// The card's What you can do, in `main`'s order (`actions.rs`), each only where it applies and
/// its flow is built: Spend from this wallet where its keys here can spend, else Add a key, Back up, Check an
/// address, Sign a message on a single key whose key is loaded and does not wait for its backup,
/// Show wallet QR, New wallet from this one, Explore its keys where one is loaded, and Remove from
/// session last, in the error tone (F332 point 6) and the one row acting at once. A silent
/// payments wallet's card offers only Show wallet QR, while its key does not wait for its backup,
/// and Remove from session: its Silent payments line opens the rest (`main`'s `offers`).
fn offers<'s>(
    w: &WalletView,
    built: Ways,
    (ready, loaded): (Ready, &[Fingerprint]),
    (waits, part_way): (bool, bool),
    s: &'s Strings,
) -> Vec<OfferModel<'s, Press>> {
    let wallet = w.id;
    let row = |act: Act, label: &'static str, icon: Icon| OfferModel {
        label: Shown::plain(label),
        icon: Some(icon),
        press: Press::Act { wallet, act },
        opens: act != Act::Remove,
        danger: act == Act::Remove,
    };
    let remove = row(Act::Remove, s.wallets_remove_from_session, Icon::Remove);
    if w.policy.silent().is_some() {
        let mut list = Vec::new();
        // No code of a held address is made: no row for it.
        if !waits {
            list.push(row(Act::ShowWallet, s.wallets_show_wallet, Icon::Qr));
        }
        list.push(remove);
        return list;
    }
    let first_loaded = w
        .policy
        .keys()
        .first()
        .and_then(|k| k.fingerprint())
        .is_some_and(|f| loaded.contains(&f));
    let any_loaded = ready != Ready::Watch;
    let mut list = Vec::new();
    // A key of the wallet waiting for its backup signs nothing: the card leads with finishing it,
    // where Spend would be (`main`'s `spend_button`).
    let finish = waits && built.backup;
    if finish {
        list.push(row(
            Act::FinishBackup,
            s.spend_backup_finish_the_backup,
            Icon::Shield,
        ));
    }
    if built.spend && ready == Ready::Spend && !finish {
        list.push(row(
            Act::Spend,
            s.spend_backup_spend_from_wallet,
            Icon::Sign,
        ));
    }
    if built.add_key && ready != Ready::Spend {
        list.push(row(Act::AddKey, s.wallets_add_a_key, Icon::Keys));
    }
    if built.backup {
        // A backup left part way is offered as such.
        let label = if part_way {
            s.backup_flow_continue
        } else {
            s.wallets_back_up
        };
        list.push(row(Act::BackUp, label, Icon::Shield));
    }
    if built.check_address {
        list.push(row(
            Act::CheckAddress,
            s.wallets_check_an_address,
            Icon::Verify,
        ));
    }
    if built.sign_message && w.policy.single_key() && first_loaded && !waits {
        list.push(row(
            Act::SignMessage,
            s.wallets_sign_a_message,
            Icon::Envelope,
        ));
    }
    list.push(row(Act::ShowWallet, s.wallets_show_wallet, Icon::Qr));
    if built.create {
        list.push(row(Act::NewFrom, s.wallets_new_wallet_button, Icon::Add));
    }
    if built.explore && any_loaded {
        list.push(row(Act::Explore, s.wallets_explore_its_keys, Icon::Explore));
    }
    list.push(remove);
    list
}

/// A wallet's card.
fn card<'s>(
    state: &'s State,
    view: &View<'s>,
    (w, built, waits): (&WalletView, Ways, bool),
    loaded: &[Fingerprint],
    s: &'s Strings,
) -> WalletCardModel<'s, Press> {
    let name = match state.renaming() {
        Some((id, typed)) if id == w.id => CardName::Typing {
            typed: Shown::made(Text::of(typed)),
            press: Press::Rename(w.id),
            keys: faraday_organisms::KeyFn::new(
                faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
                Press::RenameKey,
            ),
        },
        _ => CardName::Shown {
            name: Shown::made(w.name.clone()),
            rename_label: Shown::plain(s.compact_rename),
            rename: gate(state, view, Press::Rename(w.id)),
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
        offers: Some((
            Shown::plain(s.wallets_what_you_can_do),
            offers(
                w,
                built,
                (ready, loaded),
                (waits, view.facts.backups.part_way(w)),
                s,
            ),
        )),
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

/// Whether a key of the wallet made here still waits for its backup: it signs nothing, and none
/// of its receive addresses is shown, nor any code of one (F31).
pub(crate) fn waits_for_backup(view: &View<'_>, w: &WalletView) -> bool {
    let held = faraday_present::confirm::held_keys(view);
    w.policy
        .keys()
        .iter()
        .any(|k| k.fingerprint().is_some_and(|f| held.contains(&f)))
        || w.policy
            .silent()
            .is_some_and(|r| held.contains(&r.fingerprint))
}

/// The card's last line, **First receive address** (`main`'s `first_receive_row`): address 0/0
/// whole, its press opening its code, under the caution where keys are not checked. While a key
/// waits for its backup, Back up before you receive stands in its place, with no address and no
/// press. A silent payments wallet's one address is on its own page.
fn first_receive<'s>(
    state: &State,
    view: &View<'_>,
    w: &WalletView,
    s: &'s Strings,
) -> Vec<Block<'s, Press>> {
    if w.policy.silent().is_some() {
        return Vec::new();
    }
    let caution = over_addresses(view, w, s);
    if waits_for_backup(view, w) {
        let mut blocks = vec![Block::Heading(Shown::plain(s.wallets_first_receive))];
        blocks.extend(caution);
        blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(s.glance_back_up_before),
            size: CautionSize::Body,
        }));
        return blocks;
    }
    let Some(address) = state.receive(w.id) else {
        return Vec::new();
    };
    let mut blocks: Vec<_> = caution.into_iter().collect();
    blocks.push(Block::Address(
        AddressModel {
            label: Shown::plain(s.wallets_first_receive),
            address: Shown::made(address.clone()),
            mark: None,
        },
        gate(state, view, Press::Receive(w.id)),
    ));
    blocks
}

/// A wallet's chart: the wallet, then its keys, then its backup as an open vault's plan keeps it
/// ([`backup_row`]). Each key of several is ticked as compared with its
/// own device by a press on its node, the box its sign, and a key not held here has its holder
/// named by a press on its own line, which with no vault open to keep the name reads Open a vault
/// to keep this, dimmed (`main`'s `keeping`). `held`: the keys waiting for their backup;
/// `loaded`: the keys held here; `keep`: a vault is open.
fn chart<'s>(
    state: &'s State,
    view: &View<'s>,
    w: &WalletView,
    (held, loaded, keep): (&[Fingerprint], &[Fingerprint], bool),
    s: &'s Strings,
) -> ChartModel<'s, Press> {
    let (backup, sources) = backup_row(state, view, w, loaded, s);
    let mut lines = vec![LineModel::body(
        Shown::made(Text::of(&format!("#{}", w.policy.checksum()))), // public text: a wallet policy's checksum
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
    // Short of keys, a key an open vault keeps loads from it (`main`'s chart).
    let short = ready_of(&w.policy, loaded).0 != Ready::Spend;
    let keys: Vec<NodeModel<'s, Press>> = w
        .policy
        .keys()
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let fp = key.fingerprint();
            let fp_text = fp.map_or_else(String::new, |f| f.to_string()); // public text: a key's fingerprint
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
            // What a corrected codex32 string left the key held here (`docs/CODEX32.md` §8.4).
            let corrected = fp
                .filter(|f| loaded.contains(f))
                .and_then(|f| view.session.key_mark(f));
            lines.extend(corrected.map(faraday_present::correction::mark_label));
            let way = fp.and_then(|f| {
                crate::vault_keys::way_in(view, w.id, f, (loaded.contains(&f), short))
            });
            if let Some(press) = way {
                let label = if matches!(press, Press::LoadFromVault { .. }) {
                    s.glance_load_from_vault
                } else {
                    s.vault_load_with_a_passphrase
                };
                let mut line = LineModel::label(Shown::plain(label), Role::Primary);
                line.press = Some(gate(state, view, press));
                lines.push(line);
            }
            if let Some(f) = fp.filter(|f| !loaded.contains(f)) {
                let mut name = if keep {
                    LineModel::label(Shown::plain(s.glance_sheet_name_holder), Role::Primary)
                } else {
                    LineModel::label(
                        Shown::plain(s.glance_sheet_open_vault_to_keep),
                        Role::Primary,
                    )
                };
                // The chart's sheet opens on the holder's name; with no vault open, nothing
                // keeps it, and the way to a vault is not built: the line is dimmed.
                name.press = Some(if keep {
                    gate(
                        state,
                        view,
                        Press::Chart {
                            wallet: w.id,
                            field: crate::Field::Holder(f.0),
                        },
                    )
                } else {
                    Offered::No
                });
                lines.push(name);
                if keep {
                    let mut check =
                        LineModel::label(Shown::plain(s.glance_sheet_mark_checked), Role::Primary);
                    check.press = Some(gate(
                        state,
                        view,
                        Press::KeyChecked {
                            wallet: w.id,
                            key: f.0,
                        },
                    ));
                    lines.push(check);
                }
            }
            if let Some(f) = fp {
                lines.extend(crate::node_sheet::key_lines(state, view, w, f, s));
            }
            // A key here whose seed the plan backs up opens its sheet. One held here is never
            // ticked, so its node has no other press.
            let press = fp
                .filter(|f| {
                    tick.is_none()
                        && state
                            .backup(w.id)
                            .is_some_and(|b| b.seed_here(f.0).is_some())
                })
                .map(|f| {
                    let field = crate::Field::Key(f.0);
                    gate(
                        state,
                        view,
                        Press::Chart {
                            wallet: w.id,
                            field,
                        },
                    )
                });
            NodeModel {
                title: Shown::made(Text::fill(
                    s.glance_key_fingerprint,
                    &[&faraday_text::text!("{}", i + 1), &fp_text],
                )),
                tag: None,
                lines,
                button: None,
                press,
                tick,
            }
        })
        .collect();
    let to: Vec<(usize, usize)> = (0..keys.len()).map(|k| (1, k)).collect();
    let mut all = vec![Source {
        from: (0, 0),
        to,
        look: LineLook::WALLET,
    }];
    all.extend(sources);
    ChartModel {
        direction: Direction::WalletFirst,
        rows: [vec![wallet], keys, backup],
        sources: all,
    }
}

/// The interval wallet `id`'s places are checked within: 12 months, or the margin of its
/// shortest relative wait where that is shorter (`docs/BACKUP-FLOW.md` §18.3).
pub(crate) fn interval(state: &State, id: WalletId) -> Interval {
    state
        .waits(id)
        .map_or_else(|| Interval::of(None), |w| w.interval())
}

/// The age of a place as its things' checks give it, on `today`; `None` for a node that is not a
/// place (a vault, the files, the software and a seed on its own device are never checked here)
/// or a place that keeps nothing to check. A part or share of a set is never marked checked
/// (F276), so it counts for no age.
pub(crate) fn age_of(spot: &Spot, today: &str, iv: Interval) -> Option<NodeAge> {
    if !matches!(spot.at, At::Place(_) | At::Stick(..)) {
        return None;
    }
    let dates: Vec<Option<String>> = spot // public text: the dates the plan keeps
        .things
        .iter()
        .filter(|t| !crate::chart::of_a_set(t.what))
        .map(|t| t.checked.clone())
        .collect();
    NodeAge::of(&dates, false, today, iv)
}

/// The name a node of the backup row goes by: the place's or the vault's name the plan keeps,
/// else its number.
pub(crate) fn spot_name(b: &Backup, at: At, medium_cap: &str, s: &Strings) -> Text {
    match at {
        At::Place(p) | At::Stick(p, _) => b.place_name(p).map_or_else(
            || Text::fill(s.glance_place, &[&faraday_text::text!("{}", p + 1)]),
            Text::of,
        ),
        At::Vault(v) => b.vault_name(v).map_or_else(
            || Text::fill(s.glance_vault, &[&faraday_text::text!("{}", v + 1)]),
            Text::of,
        ),
        At::Files => Text::fill(s.glance_of_files, &[medium_cap]),
        At::Software => Text::of(s.glance_watch_only_software),
        At::Away => Text::of(s.glance_on_its_own_device),
    }
}

/// The nodes of the backup row the chart draws: a seed on its own device is a cosigner's to keep,
/// with no node, once any key of the wallet is held here (`main`'s chart).
fn drawn<'b>(b: &'b Backup, w: &WalletView, loaded: &[Fingerprint]) -> Vec<&'b Spot> {
    let any_here = w
        .policy
        .keys()
        .iter()
        .any(|k| k.fingerprint().is_some_and(|f| loaded.contains(&f)));
    b.spots
        .iter()
        .filter(|spot| !(spot.at == At::Away && any_here))
        .collect()
}

/// How what a node gives alone reads (`main`'s chart): spending in the clear is a warning, a
/// vault's seal the accent, nothing at all is good.
fn alone_role(kind: AloneKind) -> Role {
    match kind {
        AloneKind::CanSpend => Role::Warning,
        AloneKind::Nothing => Role::Ok,
        AloneKind::Sealed | AloneKind::NeedsVault => Role::Primary,
        AloneKind::SeesBalance => Role::OnSurfaceVariant,
    }
}

/// The chart's backup row, from the plan an open vault keeps for the wallet
/// (`docs/BACKUP-FLOW.md` §18.3): a node for each place with its age under its name (with the
/// clock not checked, the date alone), a place due for a check marked To check, then what it
/// keeps, a thing marked lost or exposed struck through, then what it gives whoever finds it alone; a node for each vault, the files and the
/// software. A line runs from each key held here to each node that keeps its seed. No row where
/// no open vault keeps the wallet's plan.
fn backup_row<'s>(
    state: &'s State,
    view: &View<'s>,
    w: &WalletView,
    loaded: &[Fingerprint],
    s: &'s Strings,
) -> (Vec<NodeModel<'s, Press>>, Vec<Source>) {
    let Some(b) = state.backup(w.id) else {
        return (Vec::new(), Vec::new());
    };
    let medium_cap = Words::of(s, view.facts.medium).cap();
    let today = crate::chart::today(&view.clock);
    let iv = interval(state, w.id);
    let spots = drawn(b, w, loaded);
    let nodes = spots
        .iter()
        .map(|spot| {
            let mut lines = Vec::new();
            if let Some(age) = age_of(spot, &today, iv) {
                let (text, warn) = age.line();
                let mut line = LineModel::label(
                    Shown::made(Text::of(&text)),
                    if warn {
                        Role::Warning
                    } else {
                        Role::OnSurfaceVariant
                    },
                );
                if age.due {
                    line.mark = Some((Shown::plain(s.glance_to_check), Role::Warning.paint()));
                }
                lines.push(line);
            }
            if spot.things.is_empty() {
                lines.push(LineModel::body(
                    Shown::plain(s.glance_nothing),
                    Role::OnSurfaceVariant,
                ));
            }
            for t in &spot.things {
                let mut line =
                    LineModel::body(Shown::made(t.label(&b.shape, medium_cap)), Role::OnSurface);
                if let Some(m) = t.mark {
                    line.mark = Some((Shown::plain(m.label()), Role::Warning.paint()));
                    line.struck =
                        matches!(m, faraday_plan::Mark::Lost | faraday_plan::Mark::Exposed);
                }
                lines.push(line);
            }
            if let Some((text, kind)) = &spot.alone {
                lines.push(LineModel::label(
                    Shown::made(text.clone()),
                    alone_role(*kind),
                ));
            }
            NodeModel {
                title: Shown::made(spot_name(b, spot.at, medium_cap, s)),
                tag: Some((
                    Shown::plain(spot.tag.label()),
                    Role::OnSurfaceVariant.paint(),
                )),
                lines,
                button: None,
                press: (spot.at != At::Away).then(|| {
                    gate(
                        state,
                        view,
                        Press::Chart {
                            wallet: w.id,
                            field: crate::Field::Node(spot.at),
                        },
                    )
                }),
                tick: None,
            }
        })
        .collect();
    // Each key held here, in its own colour, to the nodes that keep its seed.
    let mut sources = Vec::new();
    let mut held = 0;
    for (k, key) in w.policy.keys().iter().enumerate() {
        let Some(fp) = key.fingerprint().filter(|f| loaded.contains(f)) else {
            continue;
        };
        let to: Vec<(usize, usize)> = spots
            .iter()
            .enumerate()
            .filter(|(_, spot)| {
                spot.things.iter().any(|t| {
                    t.what
                        .seed_index()
                        .and_then(|i| b.seeds.get(i))
                        .is_some_and(|f| *f == fp)
                })
            })
            .map(|(j, _)| (2, j))
            .collect();
        if !to.is_empty() {
            sources.push(Source {
                from: (1, k),
                to,
                look: LineLook::key(held, false, false),
            });
        }
        held += 1;
    }
    (nodes, sources)
}

/// The card's line on the wallet's backup checks, where an open vault keeps its plan
/// (`docs/BACKUP-FLOW.md` §18.3): Every place checked in the last 12 months (or the margin), or
/// To check and the places due; with the clock not checked, Set the time to see what is due,
/// which sets it.
fn checks_line<'s>(
    state: &'s State,
    view: &View<'s>,
    w: &WalletView,
    loaded: &[Fingerprint],
    s: &'s Strings,
) -> Option<CardLine<'s, Press>> {
    let b = state.backup(w.id)?;
    let today = crate::chart::today(&view.clock);
    if today.is_empty() {
        return Some(CardLine {
            text: Shown::plain(s.glance_set_time_to_see),
            tone: Role::OnSurface.paint(),
            press: Some(gate(state, view, Press::SetTime)),
        });
    }
    let iv = interval(state, w.id);
    let medium_cap = Words::of(s, view.facts.medium).cap();
    let mut due = Text::new();
    for spot in drawn(b, w, loaded) {
        if age_of(spot, &today, iv).is_some_and(|a| a.due) {
            if !due.is_empty() {
                due.push_str(", ");
            }
            due.push_str(&spot_name(b, spot.at, medium_cap, s));
        }
    }
    Some(if due.is_empty() {
        let within = iv.text();
        CardLine {
            text: Shown::made(Text::fill(s.glance_every_checked, &[within.as_str()])),
            tone: Role::Ok.paint(),
            press: None,
        }
    } else {
        CardLine {
            text: Shown::made(Text::fill(s.glance_to_check_places, &[due.as_str()])),
            tone: Role::Warning.paint(),
            press: None,
        }
    })
}

/// The wallet's Spend paths group under its card, for a wallet with a relative wait
/// (`docs/BACKUP-FLOW.md` §18.4): a fact per path, the margin to move each coin within, the date
/// its coins were last moved (in the warning tone once its age reaches the margin) and **I moved
/// every coin**, with Set the time in its place with the clock not checked; the last two only
/// where an open vault keeps the wallet's plan. Nothing for a wallet with no relative wait. The
/// paths were read as the wallet came; the plan and its date as the vaults or the session
/// changed.
fn spend_paths<'s>(
    state: &'s State,
    view: &View<'s>,
    w: &WalletView,
    s: &'s Strings,
) -> Vec<Block<'s, Press>> {
    let Some(waits) = state.waits(w.id).filter(|w| w.shortest.is_some()) else {
        return Vec::new();
    };
    let mut blocks = vec![Block::Heading(Shown::plain(s.wallet_paths_heading))];
    for (keys, when) in waits.rows() {
        blocks.push(Block::fact(
            Shown::made(Text::of(&keys)),
            Shown::made(Text::of(&when)),
        ));
    }
    if let Some(margin) = waits.margin_text() {
        blocks.push(Block::fact(
            Shown::plain(s.wallet_paths_move_within),
            Shown::made(Text::of(&margin)),
        ));
    }
    // I moved every coin and the date it notes are offered only where an open vault keeps the
    // wallet's plan, as `main` did: there is nothing to note them in otherwise.
    let Some(plan) = view.vaults.kept_plan(w.id) else {
        return blocks;
    };
    let today = crate::chart::today(&view.clock);
    if let Some((value, warned)) = plan
        .moved
        .as_ref()
        .and_then(|date| waits.moved(date, &today))
    {
        let (label, value) = (
            Shown::plain(s.wallet_coins_last_moved),
            Shown::made(Text::of(&value)),
        );
        blocks.push(if warned {
            Block::Warned { label, value }
        } else {
            Block::fact(label, value)
        });
    }
    let button = if today.is_empty() {
        ButtonModel::new(
            Shown::plain(s.glance_set_the_time),
            Style::Tonal,
            gate(state, view, Press::SetTime),
        )
    } else {
        ButtonModel::new(
            Shown::plain(s.wallet_coins_i_moved),
            Style::Tonal,
            gate(state, view, Press::Moved(w.id)),
        )
    };
    blocks.push(Block::Buttons(vec![button]));
    blocks
}

/// The card of wallet `w` and its chart, in one column.
pub(crate) fn content<'s>(
    state: &'s State,
    built: Ways,
    view: &View<'s>,
    show: &Show<'s>,
    w: &WalletView,
) -> Content<'s, Press> {
    let s = show.strings();
    let loaded: Vec<Fingerprint> = view.session.keys().all().map(|k| k.fingerprint).collect();
    // The keys still held for their backup: a Yours key among them signs once it is done.
    let held: Vec<Fingerprint> = faraday_present::confirm::held_keys(view);
    // A key of this wallet held for its backup: it signs nothing until the backup is written.
    let waits = waits_for_backup(view, w);
    // A vault open keeps a holder's name.
    let keep = view.vaults.open().ids().next().is_some();
    let mut wallet_card = card(state, view, (w, built, waits), &loaded, s);
    wallet_card
        .lines
        .extend(checks_line(state, view, w, &loaded, s));
    let mut blocks = vec![Block::Part(Organism::WalletCard(wallet_card))];
    blocks.extend(spend_paths(state, view, w, s));
    blocks.push(Block::Part(Organism::Chart(chart(
        state,
        view,
        w,
        (&held, &loaded, keep),
        s,
    ))));
    blocks.extend(first_receive(state, view, w, s));
    Content(blocks)
}
