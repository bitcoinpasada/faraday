use faraday_kernel::session::{self, Landed, Landing, SpendUnder, WalletView};
use faraday_kernel::vaults::KeptOf;
use faraday_kernel::{KeyId, Show, Tool, View};
use faraday_organisms::row_details::{FactsModel, OfferModel, RowDetailsModel};
use faraday_organisms::session_pane::{Group, Kind, SessionPaneModel, SessionRow};
use faraday_organisms::{Icon, Offered, Shown};
use faraday_present::{Present, compact_window, refused};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::{Model, Press, Session, State};

impl Present for Session {
    type Model<'s> = Model<'s>;

    /// The session pane (`docs/SESSION-PANE.md`): Keys, Wallets, and the Waiting band at the foot;
    /// a group with no rows is left out, and nothing loaded shows its one line. Only what the
    /// session holds is here: the flows in progress, the jobs and the vaults' marks are the
    /// frame's to add.
    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        present_with(state, view, show, None, None)
    }
}

/// The session pane as [`Present::present`] builds it, with the spend under way that the frame
/// holds (the signing area's): the session does not hold it, and a wallet's row gives its
/// "Signatures {n} of {m}" while it is under way. `landed` is what a scan brought in, which the
/// frame holds too: the row it names, in every list the pane draws, is marked Just scanned
/// (`docs/SESSION-PANE.md` §1).
pub fn present_with<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
    spend: Option<&SpendUnder>,
    landed: Option<Landing>,
) -> Model<'s> {
    let s = show.strings();
    let pane = SessionPaneModel::empty(
        Shown::plain(s.home_box_heading),
        Shown::plain(s.session_nothing_loaded),
        false,
    );
    let mut groups = Vec::new();
    let keys = key_rows(state, show);
    let wallet_rows = wallet_rows(state, view, show, spend);
    let waiting = waiting_rows(state, show, view.facts.medium);
    let marked = |rows: Vec<SessionRow<'s, Press>>| {
        let mut rows = rows;
        for r in &mut rows {
            mark(r, s, landed, landed_by(state, r));
        }
        rows
    };
    let (keys, wallet_rows, waiting) = (marked(keys), marked(wallet_rows), marked(waiting));
    for (kind, label, rows) in [
        (Kind::Keys, s.session_group_keys, keys),
        (Kind::Wallets, s.session_group_wallets, wallet_rows),
        (Kind::Waiting, s.session_group_waiting, waiting),
    ] {
        if !rows.is_empty() {
            groups.push(Group {
                kind,
                band: kind == Kind::Waiting,
                label: Shown::plain(label),
                rows,
            });
        }
    }
    let mut pane = pane.holding(groups);
    // The small panel's and the phone's box of what is loaded, from the same state.
    if compact_window(view) {
        let (rows, keys, all) = compact_rows(state, show, view.facts.medium, spend);
        let mark_each = |rows: Vec<SessionRow<'s, Press>>| {
            let mut rows = rows;
            for r in &mut rows {
                mark(r, s, landed, landed_by(state, r));
            }
            rows
        };
        let (rows, keys) = (mark_each(rows), mark_each(keys));
        pane = pane.compact(rows, keys, all);
    }
    Model { pane }
}

/// The row a landing can name, from the row's press (a key's, a wallet's) or, for a PSBT waiting,
/// its Sign button's.
fn landed_by(state: &State, r: &SessionRow<'_, Press>) -> Option<Landed> {
    let of_key = |id: &faraday_kernel::KeyId| {
        state
            .store
            .infos()
            .find(|(k, _)| k == id)
            .map(|(_, k)| Landed::Key(k.fingerprint))
    };
    match (&r.press, &r.button) {
        (Press::Key(id), _) => of_key(id),
        (Press::MakeWallet(fp), _) => Some(Landed::Key(faraday_bip::keys::Fingerprint(*fp))),
        (Press::Wallet(id), _) => Some(Landed::Wallet(*id)),
        (_, Some((_, Offered::Yes(Press::Sign(id))))) => Some(Landed::File(*id)),
        _ => None,
    }
}

/// The row of what a scan brought in: marked Just scanned, its trailing text, where `named` is
/// the row the landing names (`docs/SESSION-PANE.md` §1). Only one row of the landing is.
fn mark<'s>(
    r: &mut SessionRow<'s, Press>,
    s: &'static faraday_strings::Strings,
    landed: Option<Landing>,
    named: Option<Landed>,
) {
    let Some(landing) = landed.filter(|l| named == Some(l.what)) else {
        return;
    };
    r.scanned = Some(landing.serial);
    r.trailing = Shown::plain(s.session_mark_just_scanned);
    r.accent = false;
}

/// The compact box's rows, keys and All keys row.
type CompactRows<'s> = (
    Vec<SessionRow<'s, Press>>,
    Vec<SessionRow<'s, Press>>,
    Option<SessionRow<'s, Press>>,
);

/// The compact box's rows (`docs/SESSION-PANE.md` §3), one line each and one press each, in
/// `main`'s order: the files line while the Outbox holds files, each wallet that needs something
/// (its need as its line), Backups while a key waits for its backup, then the keys no wallet
/// uses, each with Make a wallet, and All keys with the count at its end while any key is held.
/// The lead is not here: it is Home's.
fn compact_rows<'s>(
    state: &'s State,
    show: &Show<'s>,
    medium: faraday_port::values::Medium,
    spend: Option<&SpendUnder>,
) -> CompactRows<'s> {
    use faraday_kernel::session::{Read, WaitingItem};
    let s = show.strings();
    let plain = |icon: Icon, head: Shown<'s>, sub: Shown<'s>, press: Press| SessionRow {
        wrap: false,
        ..row(icon, head, sub, press)
    };
    let mut rows = Vec::new();
    let to_write = state.outbox().len();
    if to_write > 0 {
        let noun = if to_write == 1 {
            s.compact_file_count_one
        } else {
            s.compact_file_count_many
        };
        rows.push(plain(
            Icon::File,
            Shown::made(Text::fill(
                s.session_files_count,
                &[
                    &faraday_text::text!("{}", to_write),
                    noun,
                    show.medium(medium).to_write_to(),
                ],
            )),
            Shown::plain(""),
            Press::Files,
        ));
    }
    let held = faraday_kernel::session::held_fingerprints(state);
    let waiting = state.waiting();
    rows.extend(state.wallets.views().iter().filter_map(|w| {
        need_line(w, waiting, &held, spend, s).map(|line| {
            plain(
                Icon::Warning,
                Shown::made(named(w, show)),
                line,
                Press::Wallet(w.id),
            )
        })
    }));
    let unbacked = waiting
        .iter()
        .filter(|item| matches!(item, WaitingItem::Held(_)))
        .count();
    if unbacked > 0 {
        rows.push(plain(
            Icon::Shield,
            Shown::plain(s.home_ways_backups),
            Shown::made(Text::fill(
                s.home_ways_not_backed,
                &[&faraday_text::text!("{}", unbacked)],
            )),
            Press::Backups,
        ));
    }
    let keys = state
        .store
        .infos()
        .filter(|(_, k)| !used(state, k))
        .map(|(_, k)| SessionRow {
            trailing: Shown::plain(s.home_btn_make_a_wallet),
            accent: true,
            ..plain(
                Icon::Keys,
                Shown::made(faraday_organisms::fp_text(k.fingerprint.0)),
                Shown::made(key_line(state, k, show)),
                Press::MakeWallet(k.fingerprint.0),
            )
        })
        .collect();
    let held_keys = state.store.infos().count();
    let all = (held_keys > 0).then(|| SessionRow {
        trailing: Shown::made(Text::of(&Text::num(held_keys as u64))),
        ..plain(
            Icon::Keys,
            Shown::plain(s.home_all_keys),
            Shown::plain(""),
            Press::AllKeys,
        )
    });
    (rows, keys, all)
}

/// What a wallet needs that the session holds, as the line its row gives it: the rule is the
/// kernel's, which the Wallets destination's badge counts by too.
fn wallet_need(
    w: &WalletView,
    waiting: &[faraday_kernel::session::WaitingItem],
    held: &[faraday_bip::keys::Fingerprint],
    s: &'static faraday_strings::Strings,
) -> Option<&'static str> {
    use faraday_kernel::session::Need;
    faraday_kernel::session::wallet_need(w, waiting, held).map(|need| match need {
        Need::Psbt => s.home_card_a_psbt_to_sign,
        Need::NotBackedUp => s.home_card_not_backed_up,
    })
}

/// What a wallet needs, as the line its row gives it: "Signatures {n} of {m}" while a spend of it
/// is under way, else its [`wallet_need`]'s.
fn need_line(
    w: &WalletView,
    waiting: &[faraday_kernel::session::WaitingItem],
    held: &[faraday_bip::keys::Fingerprint],
    spend: Option<&SpendUnder>,
    s: &'static faraday_strings::Strings,
) -> Option<Shown<'static>> {
    if let Some(u) = spend.filter(|u| u.wallet == Some(w.id)) {
        return Some(Shown::made(Text::fill(
            s.home_card_signatures,
            &[
                &faraday_text::text!("{}", u.signed),
                &faraday_text::text!("{}", u.of),
            ],
        )));
    }
    wallet_need(w, waiting, held, s).map(Shown::plain)
}

/// Whether a wallet uses the key.
fn used(state: &State, k: &faraday_keys::KeyInfo) -> bool {
    state.wallets.views().iter().any(|w| {
        w.policy
            .keys()
            .iter()
            .any(|key| key.fingerprint() == Some(k.fingerprint))
    })
}

/// A row of the card: its second line wraps.
fn row<'s>(icon: Icon, head: Shown<'s>, sub: Shown<'s>, press: Press) -> SessionRow<'s, Press> {
    SessionRow {
        icon: icon.into(),
        head,
        sub,
        trailing: Shown::plain(""),
        accent: false,
        press,
        button: None,
        wrap: true,
        selected: false,
        scanned: None,
        open: None,
        home: false,
    }
}

/// Keys: every key held, its fingerprint, then its line ([`key_line`]). A press opens the key's
/// details.
fn key_rows<'s>(state: &'s State, show: &Show<'s>) -> Vec<SessionRow<'s, Press>> {
    state
        .store
        .infos()
        .map(|(id, k)| {
            row(
                Icon::Keys,
                Shown::made(faraday_organisms::fp_text(k.fingerprint.0)),
                Shown::made(key_line(state, k, show)),
                Press::Key(id),
            )
        })
        .collect()
}

/// A key's line: its name where it differs from its fingerprint, a passphrase mark and the
/// wallet that uses it ("No wallet uses it" otherwise).
fn key_line(state: &State, k: &faraday_keys::KeyInfo, show: &Show<'_>) -> Text {
    faraday_present::pick::key_line(k, state.wallets.views(), show.strings())
}

/// The tools a key's details offer, each opening with the key picked, in the order of
/// `docs/WORKSPACE.md` §7 point 1 on `main`: the ones whose flow takes a key picked from outside.
const KEY_OFFERS: [Tool; 3] = [Tool::Bip85, Tool::Convert, Tool::Vanity];

/// The details of the key `open` names, when its row stands open (`docs/SESSION-PANE.md` §2):
/// what can be done with it, each a tool that opens with the key picked, then its fingerprint and
/// its line. None for any other press, and once the session no longer holds the key.
#[must_use]
pub fn details<'s>(
    state: &'s State,
    open: &Press,
    view: &View<'_>,
    show: &Show<'s>,
) -> Option<RowDetailsModel<'s, Press>> {
    let Press::Key(open) = *open else {
        return None;
    };
    let (_, k) = state.store.infos().find(|(id, _)| *id == open)?;
    let s = show.strings();
    let fp = k.fingerprint.0;
    let mut offers: Vec<OfferModel<'s, Press>> = KEY_OFFERS
        .iter()
        .map(|&tool| OfferModel {
            label: Shown::plain(match tool {
                Tool::Bip85 => s.catalog_child_seeds,
                Tool::Convert => s.catalog_convert_a_seed,
                _ => s.catalog_vanity_address,
            }),
            icon: None,
            press: Press::Use(tool, fp),
            opens: true,
            danger: false,
        })
        .collect();
    offers.extend(backup_offer(state, open, k, view, s));
    // An Electrum key offers the wallet Electrum makes from its words (`docs/INTEROP.md` §5); a
    // key read back as its seed alone is no longer one (`docs/KEY-FORMS.md` §8.4).
    if k.electrum.is_some() {
        offers.push(OfferModel {
            label: Shown::plain(s.forms_electrum_load_wallet),
            icon: None,
            press: Press::ElectrumWallet(fp),
            opens: true,
            danger: false,
        });
    }
    Some(RowDetailsModel::new(
        Shown::plain(s.wallets_what_you_can_do),
        offers,
        Shown::plain(s.row_details_facts),
        Some(FactsModel {
            head: Shown::made(faraday_organisms::fp_text(fp)),
            line: Shown::made(key_line(state, k, show)),
            mono: true,
        }),
    ))
}

/// **Back up this key**, for a key whose seed the backup of a loaded wallet keeps, in a vault or
/// not (`docs/WALLETS.md` §13): **Continue the backup** while one of those wallets' backups is left
/// part way, unless an open vault keeps the key and nothing holds it.
fn backup_offer<'s>(
    state: &State,
    id: KeyId,
    key: &faraday_keys::KeyInfo,
    view: &View<'_>,
    s: &'s Strings,
) -> Option<OfferModel<'s, Press>> {
    let mut backed = state
        .wallets
        .views()
        .iter()
        .filter(|w| session::backs_up(w, key))
        .peekable();
    backed.peek()?;
    let kept = view
        .vaults
        .kept_in()
        .iter()
        .any(|k| k.of == KeptOf::Key(key.id));
    let stored = kept && !state.store.is_held(id);
    let part_way = !stored && backed.any(|w| view.facts.backups.part_way(w));
    Some(OfferModel {
        label: Shown::plain(if part_way {
            s.backup_flow_continue
        } else {
            s.key_back_up_this_key
        }),
        icon: None,
        press: Press::BackUpKey(id),
        opens: true,
        danger: false,
    })
}

/// A wallet's name: the one it was given, else the default.
fn named<'s>(w: &'s WalletView, show: &Show<'s>) -> Text {
    faraday_present::pick::wallet_name(w, show.strings())
}

/// Wallets: every wallet held, in the order they came. A wallet that needs something the
/// session holds has the warning icon and its need as its line: a PSBT waiting for it, else one
/// of its keys held until its backup is written (`main`'s `wallet_card`); any other has its
/// shape. Its source is never shown there. A wallet with too few of its keys here to sign
/// carries Add a key ([`add_key`]). Backups stands last while a key is held for its backup. A
/// spend under way is the frame's to hand in (`spend`): its wallet's line is its signatures.
fn wallet_rows<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
    spend: Option<&SpendUnder>,
) -> Vec<SessionRow<'s, Press>> {
    use faraday_kernel::session::Read;
    let s = show.strings();
    let waiting = state.waiting();
    let held = faraday_kernel::session::held_fingerprints(state);
    let here: Vec<_> = state.store.infos().map(|(_, k)| k.fingerprint).collect();
    let backups = (!held.is_empty()).then(|| {
        row(
            Icon::Warning,
            Shown::plain(s.backups_backups),
            Shown::plain(s.home_card_not_backed_up),
            Press::Backups,
        )
    });
    state
        .wallets
        .views()
        .iter()
        .map(|w| {
            let (icon, line) = match need_line(w, waiting, &held, spend, s) {
                Some(need) => (Icon::Warning, need),
                None => (
                    Icon::Wallet,
                    Shown::made(faraday_kernel::session::shape(&w.policy, s)),
                ),
            };
            let mut r = row(icon, Shown::made(named(w, show)), line, Press::Wallet(w.id));
            if short_of_keys(w, &here) {
                r.button = Some((Shown::plain(s.catalog_add_a_key), offer_add_key(view)));
                // On the phone and the Pi the button is the row's only press.
                if !compact_window(view) {
                    r.open = Some(Press::Wallet(w.id));
                }
            }
            r
        })
        .chain(backups)
        .collect()
}

/// Whether too few of the wallet's keys are here to sign: fewer of its key slots held than its
/// quorum asks (seeds, each once, where the script states none). A silent payments wallet's keys come from one seed and are never added so.
fn short_of_keys(w: &WalletView, here: &[faraday_bip::keys::Fingerprint]) -> bool {
    if w.policy.silent().is_some() {
        return false;
    }
    let (need, _) = faraday_kernel::session::quorum(&w.policy);
    let have = if w.policy.quorum().is_some() {
        w.policy
            .keys()
            .iter()
            .filter(|k| k.fingerprint().is_some_and(|f| here.contains(&f)))
            .count()
    } else {
        // A script that states no quorum needs seeds: a seed used in two keys counts once.
        faraday_kernel::session::seeds_of(&w.policy)
            .iter()
            .filter(|f| here.contains(f))
            .count()
    };
    have < need
}

/// Add a key's offer, from the one gate: dimmed while keys cannot be loaded.
fn offer_add_key(view: &View<'_>) -> Offered<Press> {
    match Press::AddKey.refuses(view) {
        None => Offered::Yes(Press::AddKey),
        Some(why) => Offered::Refused(Press::AddKey, refused(&why)),
    }
}

/// Waiting: a key's backup not finished, as one of the pane's jobs (`main`'s `pane_jobs`), then
/// the Files row. Both are Home's jobs: a page's own mode leaves them out (`docs/SESSION-PANE.md`).
fn waiting_rows<'s>(
    state: &'s State,
    show: &Show<'s>,
    medium: faraday_port::values::Medium,
) -> Vec<SessionRow<'s, Press>> {
    use faraday_kernel::session::{Read, WaitingItem};
    let s = show.strings();
    let mut rows: Vec<SessionRow<'s, Press>> = Vec::new();
    // One job: the backup of the first key held, as `backup_pending` named one flow.
    let held = state.waiting().iter().find_map(|item| match item {
        WaitingItem::Held(id) => state
            .store
            .infos()
            .find(|(key, _)| key == id)
            .map(|(_, k)| (*id, k)),
        WaitingItem::Psbt(_) => None,
    });
    if let Some((id, k)) = held {
        let name = k.display_name();
        rows.push(SessionRow {
            home: true,
            ..row(
                Icon::Lock,
                Shown::made(Text::fill(s.backup_flow_home_lead, &[name.as_str()])),
                Shown::plain(s.home_card_backup_not_finished),
                Press::Key(id),
            )
        });
    }
    rows.extend(psbt_rows(state, show));
    rows.extend(outbox_rows(state, show, medium));
    if let Some(line) = files_count(state, show, medium) {
        rows.push(SessionRow {
            home: true,
            ..row(
                Icon::File,
                Shown::made(line),
                Shown::plain(""),
                Press::Files,
            )
        });
    }
    rows
}

/// One row for each PSBT the Inbox holds, the fewest signatures first (files in the order they
/// came among equals), each with Sign, which opens the PSBT in Spend. The button is the row's own
/// press; Sign is never refused by the gate, so it is always offered.
fn psbt_rows<'s>(state: &'s State, show: &Show<'s>) -> Vec<SessionRow<'s, Press>> {
    use faraday_kernel::session::{FileKind, Read};
    let s = show.strings();
    let mut psbts: Vec<_> = state
        .inbox()
        .iter()
        .filter(|f| f.kind == FileKind::Psbt)
        .collect();
    psbts.sort_by_key(|f| state.files.signatures_of(f.id).unwrap_or(0));
    psbts
        .into_iter()
        .map(|f| {
            let mut r = row(
                Icon::File,
                Shown::made(f.name.clone()),
                Shown::plain(s.home_card_a_psbt_to_sign),
                Press::Files,
            );
            r.button = Some((
                Shown::plain(s.inbox_actions_sign),
                Offered::Yes(Press::Sign(f.id)),
            ));
            r
        })
        .collect()
}

/// One row for each file waiting for the stick, in the order they were put there: Home's jobs
/// (a page's own mode leaves them out).
fn outbox_rows<'s>(
    state: &'s State,
    show: &Show<'s>,
    medium: faraday_port::values::Medium,
) -> Vec<SessionRow<'s, Press>> {
    use faraday_kernel::session::Read;
    state
        .outbox()
        .iter()
        .map(|f| SessionRow {
            home: true,
            ..row(
                Icon::File,
                Shown::made(f.name.clone()),
                Shown::plain(show.medium(medium).to_write_to()),
                Press::Files,
            )
        })
        .collect()
}

/// The Files row's line: the Inbox's files that have no row of their own, "from the stick";
/// `None` when there are none.
fn files_count<'s>(
    state: &'s State,
    show: &Show<'s>,
    medium: faraday_port::values::Medium,
) -> Option<Text> {
    use faraday_kernel::session::Read;
    let s = show.strings();
    let n = state
        .inbox()
        .iter()
        .filter(|f| f.kind != faraday_kernel::session::FileKind::Psbt)
        .count();
    if n == 0 {
        return None;
    }
    let where_ = show.medium(medium).from_the();
    let noun = if n == 1 {
        s.compact_file_count_one
    } else {
        s.compact_file_count_many
    };
    Some(Text::fill(
        s.session_files_count,
        &[&faraday_text::text!("{}", n), noun, where_],
    ))
}
