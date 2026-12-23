use faraday_kernel::session::{self, Jobs, Landed, Landing, SpendUnder, WalletView};
use faraday_kernel::vaults::KeptOf;
use faraday_kernel::{KeyId, Show, Tool, View, WalletId};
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
        present_with(state, view, show, None, None, &Jobs::default())
    }
}

/// The session pane as [`Present::present`] builds it, with the spend under way that the frame
/// holds (the signing area's): the session does not hold it, and a wallet's row gives its
/// "Signatures {n} of {m}" while it is under way. `landed` is what a scan brought in, which the
/// frame holds too: the row it names, in every list the pane draws, is marked Just scanned
/// (`docs/SESSION-PANE.md` §1). `jobs` is what the other owners hold that waits for the person
/// (an import put off, the last write, the locked vault files, a vault changed since it was
/// written, a stick waiting) and the flows in progress: the Waiting band's rows and the In
/// progress group.
pub fn present_with<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
    spend: Option<&SpendUnder>,
    landed: Option<Landing>,
    jobs: &Jobs,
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
    let waiting = waiting_rows(state, view, show, jobs);
    let files = file_rows(state, jobs);
    let marked = |rows: Vec<SessionRow<'s, Press>>| {
        let mut rows = rows;
        for r in &mut rows {
            mark(r, s, landed, landed_by(state, r));
        }
        rows
    };
    let (keys, wallet_rows, waiting) = (marked(keys), marked(wallet_rows), marked(waiting));
    let files = marked(files);
    let files_group = Group {
        kind: Kind::Files,
        band: false,
        label: Shown::plain(s.session_group_files),
        rows: files,
    };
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
    let mut pane = pane
        .holding(groups)
        .with_files(files_group)
        .with_progress_label(Shown::plain(s.session_group_progress));
    // The small panel's and the phone's box of what is loaded, from the same state.
    if compact_window(view) {
        let (rows, keys, all) = compact_rows(state, show, view.facts.medium, spend, jobs);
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
    jobs: &Jobs,
) -> CompactRows<'s> {
    use faraday_kernel::session::{Read, WaitingItem};
    let s = show.strings();
    let plain = |icon: Icon, head: Shown<'s>, sub: Shown<'s>, press: Press| SessionRow {
        wrap: false,
        ..row(icon, head, sub, press)
    };
    // The flows in progress lead, one line and one press each (`main`'s `compact_rows`).
    let mut rows: Vec<SessionRow<'s, Press>> = progress_rows(state, show, jobs, false)
        .into_iter()
        .map(|r| SessionRow {
            button: None,
            wrap: false,
            ..r
        })
        .collect();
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
        flow: false,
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

/// A key's line: its name where it differs from its fingerprint, a passphrase mark, what a
/// corrected codex32 string left it and the wallet that uses it ("No wallet uses it" otherwise).
fn key_line(state: &State, k: &faraday_keys::KeyInfo, show: &Show<'_>) -> Text {
    let mark = state.store.mark_of(k.fingerprint);
    faraday_present::pick::key_line(k, mark, state.wallets.views(), show.strings())
}

/// The details of the key `open` names, when its row stands open (`docs/SESSION-PANE.md` §2):
/// what can be done with it, each a tool that opens with the key picked, then its fingerprint and
/// its line. None for any other press, and once the session no longer holds the key.
#[must_use]
pub fn details<'s>(
    state: &'s State,
    open: &Press,
    view: &View<'_>,
    show: &Show<'s>,
    jobs: &Jobs,
) -> Option<RowDetailsModel<'s, Press>> {
    match *open {
        Press::Key(key) => key_details(state, key, view, show),
        Press::File(file) => file_details(state, file, show, jobs),
        _ => None,
    }
}

/// A held file's details (`main`'s `file_offers`): what its menu in Files offers, each offer by its
/// place in the menu, then its name and what kind of file it is. None once the file is gone.
fn file_details<'s>(
    state: &'s State,
    file: faraday_kernel::FileId,
    show: &Show<'s>,
    jobs: &Jobs,
) -> Option<RowDetailsModel<'s, Press>> {
    use faraday_kernel::session::Read;
    let s = show.strings();
    let held = state.inbox().iter().find(|f| f.id == file)?;
    let menu = jobs.menus.iter().find(|m| m.id == file)?;
    let offers = menu
        .offers
        .iter()
        .zip(0u8..)
        .map(|(words, n)| OfferModel {
            label: Shown::made(words.clone()),
            icon: None,
            press: Press::FileOffer(file, n),
            opens: true,
            danger: false,
        })
        .collect();
    Some(RowDetailsModel::new(
        Shown::plain(s.wallets_what_you_can_do),
        offers,
        Shown::plain(s.row_details_facts),
        Some(FactsModel {
            head: Shown::made(held.name.clone()),
            line: Shown::made(menu.kind.clone()),
            mono: false,
        }),
    ))
}

/// A key's details: see [`details`].
fn key_details<'s>(
    state: &'s State,
    open: KeyId,
    view: &View<'_>,
    show: &Show<'s>,
) -> Option<RowDetailsModel<'s, Press>> {
    let (_, k) = state.store.infos().find(|(id, _)| *id == open)?;
    let s = show.strings();
    let fp = k.fingerprint.0;
    let offer = |label: &'static str, press: Press| OfferModel {
        label: Shown::plain(label),
        icon: None,
        press,
        opens: true,
        danger: false,
    };
    let tool = |label: &'static str, tool: Tool| offer(label, Press::Use(tool, fp));
    // In the order of `main`'s `key_offers`: the tools of Tools' sections, then the wallets.
    let mut offers = vec![
        tool(s.explore_explore, Tool::Explore),
        tool(s.catalog_child_seeds, Tool::Bip85),
        tool(s.catalog_convert_a_seed, Tool::Convert),
    ];
    if k.kef_offered() {
        offers.push(tool(s.catalog_krux_code, Tool::KruxCode));
    }
    offers.push(tool(s.catalog_vanity_address, Tool::Vanity));
    // A key waiting for its backup has its silent payments address held.
    if !state.store.is_held(open) {
        offers.push(tool(s.catalog_silent_payments, Tool::Silent));
    }
    // The node key is made from BIP-39 words.
    if k.has_words() {
        offers.push(tool(s.catalog_lightning_node, Tool::LightningNode));
    }
    // A single-key wallet of the key lets it sign a message, unless the key waits for its backup.
    let signs = !state.store.is_held(open)
        && state.wallets.views().iter().any(|w| {
            w.policy.single_key()
                && w.policy
                    .keys()
                    .first()
                    .and_then(|k| k.fingerprint())
                    .map(|f| f.0)
                    == Some(fp)
        });
    if signs {
        offers.push(tool(s.catalog_sign_a_message, Tool::SignMessage));
    }
    offers.extend([
        offer(s.app_wallet_from_key, Press::MakeWallet(fp)),
        offer(s.loose_card_start_multisig, Press::MultisigWith(fp)),
        offer(s.loose_card_restore, Press::RestoreWith(fp)),
    ]);
    // Add to vault: one vault open that can be written, the key one it keeps and not in it yet.
    if view.vaults.saves(open) {
        offers.push(offer(s.add_to_vault_button, Press::SaveKey(open)));
    }
    // A key with words has a copy to scan.
    if k.has_words() {
        offers.push(offer(s.glance_sheet_scan_my, Press::ScanCopy(fp)));
    }
    // The account key of the wallet that writes one of the key: as a code, and as a file.
    if faraday_kernel::session::account_key(state.wallets.views(), fp).is_some() {
        offers.push(offer(s.glance_sheet_show_xpub, Press::ShowXpub(fp)));
        offers.push(offer(s.glance_sheet_xpub_file, Press::XpubFile(fp)));
    }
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
                r.button = Some((Shown::plain(s.catalog_add_a_key), offer_add_key(view, w.id)));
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
fn offer_add_key(view: &View<'_>, wallet: WalletId) -> Offered<Press> {
    let press = Press::AddKey(wallet);
    match press.refuses(view) {
        None => Offered::Yes(press),
        Some(why) => Offered::Refused(press, refused(&why)),
    }
}

/// Waiting: the jobs of `main`'s `home_jobs` in its order (`docs/SESSION-PANE.md` §1): a spend
/// under way, a key's backup not finished, each PSBT waiting (fewest signatures first), an import
/// put off, the last write, each locked vault file with Unlock, a vault changed since it was
/// written, a stick waiting; then the files to write and the count of the others. The PSBTs, the
/// import and the locked vault files are a page's band too; the rest are Home's alone
/// (`SessionRow::home`).
fn waiting_rows<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
    jobs: &Jobs,
) -> Vec<SessionRow<'s, Press>> {
    use faraday_kernel::session::{Read, WaitingItem};
    let s = show.strings();
    let medium = view.facts.medium;
    let mut rows: Vec<SessionRow<'s, Press>> = Vec::new();
    let home = |r: SessionRow<'s, Press>| SessionRow { home: true, ..r };
    if let Some((under, source)) = &jobs.spend {
        rows.push(home(spend_row(state, show, under, source)));
    }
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
        rows.push(home(row(
            Icon::Lock,
            Shown::made(Text::fill(s.backup_flow_home_lead, &[name.as_str()])),
            Shown::plain(s.home_card_backup_not_finished),
            Press::FinishBackup(id),
        )));
    }
    rows.extend(psbt_rows(state, show));
    if let Some(label) = &jobs.import {
        // No button: the row is the job's one press, which brings the import's list back.
        rows.push(row(
            Icon::Download,
            Shown::made(Text::fill(s.home_job_import_source, &[label.as_str()])),
            Shown::plain(""),
            Press::Import,
        ));
    }
    if let Some(w) = &jobs.written {
        let mut r = row(
            Icon::Done,
            Shown::made(Text::fill(s.home_job_written_target, &[w.label.as_str()])),
            Shown::made(w.names_line()),
            Press::Files,
        );
        r.button = Some((Shown::plain(s.home_btn_open), Offered::Yes(Press::Files)));
        rows.push(home(r));
    }
    rows.extend(locked_rows(view, show, jobs));
    if let Some(name) = &jobs.changed {
        let mut r = row(
            Icon::Export,
            Shown::made(name.clone()),
            Shown::plain(s.vaults_changed_since),
            Press::Files,
        );
        r.button = Some((Shown::plain(s.home_btn_write), Offered::Yes(Press::Files)));
        rows.push(home(r));
    }
    if let Some(label) = &jobs.stick {
        let mut r = row(
            Icon::File,
            Shown::made(Text::fill(s.home_job_files_on, &[label.as_str()])),
            Shown::plain(s.home_ways_a_stick_attached),
            Press::Files,
        );
        r.icon = match medium {
            faraday_port::values::Medium::SdCard => Icon::SdCard.into(),
            _ => faraday_organisms::Glyph::Stick,
        };
        r.button = Some((Shown::plain(s.home_btn_open), Offered::Yes(Press::Files)));
        rows.push(home(r));
    }
    // The flows in progress follow the jobs, each not already one of them, then the files to
    // write (`main`'s `waiting_rows`); Tools' and Check's modes lift them into a group of their
    // own (`SessionPaneModel::in_mode`).
    rows.extend(progress_rows(state, show, jobs, true));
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

/// A spend under way, as a job: the wallet's name and its signatures where the wallet is loaded,
/// else what it was read from and "{n} of {m} signatures"; Carry on goes back to Spend.
fn spend_row<'s>(
    state: &'s State,
    show: &Show<'s>,
    under: &SpendUnder,
    source: &Text,
) -> SessionRow<'s, Press> {
    let s = show.strings();
    let counts = [
        faraday_text::text!("{}", under.signed),
        faraday_text::text!("{}", under.of),
    ];
    let wallet = under
        .wallet
        .and_then(|id| state.wallets.views().iter().find(|w| w.id == id));
    let (head, sub) = match wallet {
        Some(w) => (
            Text::fill(
                s.home_job_signatures,
                &[&named(w, show), &counts[0], &counts[1]],
            ),
            Shown::plain(""),
        ),
        None => (
            source.clone(),
            Shown::made(Text::fill(
                s.home_job_of_signatures,
                &[&counts[0], &counts[1]],
            )),
        ),
    };
    let mut r = row(Icon::Sign, Shown::made(head), sub, Press::CarryOn);
    r.button = Some((
        Shown::plain(s.home_btn_carry_on),
        Offered::Yes(Press::CarryOn),
    ));
    r
}

/// One row for each vault file no open vault came from, with Unlock: dimmed with a stick in the
/// way, the row then saying to pull it (`main`'s `locked_job`).
fn locked_rows<'s>(view: &View<'s>, show: &Show<'s>, jobs: &Jobs) -> Vec<SessionRow<'s, Press>> {
    let s = show.strings();
    jobs.locked
        .iter()
        .map(|(id, name)| {
            let press = Press::UnlockFile(*id);
            let why = press.refuses(view);
            let pull = matches!(why, Some(faraday_present::SessionRefusal::Stick(_)));
            let offered = match why {
                None => Offered::Yes(press.clone()),
                Some(why) => Offered::Refused(press.clone(), refused(&why)),
            };
            let sub = if pull {
                Text::fill(
                    s.home_job_pull_to_unlock,
                    &[show.medium(view.facts.medium).noun()],
                )
            } else {
                Text::fill(s.home_job_in_files, &[name.as_str()])
            };
            let mut r = row(
                Icon::Lock,
                Shown::made(name.clone()),
                Shown::made(sub),
                press,
            );
            r.button = Some((Shown::plain(s.home_btn_unlock), offered));
            // A press beyond Unlock opens the vault file's details (`main`'s `vault_offers`).
            r.open = Some(Press::File(*id));
            r
        })
        .collect()
}

/// The flows in progress each with Resume. In the pane's band the ones no job above is the flow of
/// are left out (`only_new`: a spend under way or a PSBT waiting is Spend's; a key's backup not
/// finished is Make a new wallet's or a wallet's own); the compact box lists every one, and
/// Home's lead gives way to the job's flow shown there (`main`'s `compact_rows`).
fn progress_rows<'s>(
    state: &'s State,
    show: &Show<'s>,
    jobs: &Jobs,
    only_new: bool,
) -> Vec<SessionRow<'s, Press>> {
    use faraday_kernel::session::{FileKind, Going, Read, Tab, WaitingItem};
    let s = show.strings();
    let spend_job = jobs.spend.is_some() || state.inbox().iter().any(|f| f.kind == FileKind::Psbt);
    let backup_job = state
        .waiting()
        .iter()
        .any(|item| matches!(item, WaitingItem::Held(_)));
    jobs.progress
        .iter()
        .filter(|f| !(only_new && f.going == Going::Spend && spend_job))
        .filter(|f| !(only_new && matches!(f.going, Going::Create | Going::Backup) && backup_job))
        .map(|f| {
            let name = match f.going {
                Going::Create => s.sidebar_flow_create,
                Going::Restore => s.sidebar_flow_restore,
                Going::Backup | Going::Keys => s.sidebar_flow_backup,
                Going::Spend => s.sidebar_flow_spend,
                Going::Message => s.sidebar_flow_message,
            };
            let icon = match f.tab {
                Tab::Vaults => Icon::Lock,
                Tab::Tools => Icon::Tools,
                Tab::Wallets => Icon::Wallet,
            };
            let mut r = row(
                icon,
                match &f.name {
                    Some(own) => Shown::made(own.clone()),
                    None => Shown::plain(name),
                },
                Shown::plain(s.home_in_progress),
                Press::Resume(f.going),
            );
            r.button = Some((
                Shown::plain(s.home_btn_resume),
                Offered::Yes(Press::Resume(f.going)),
            ));
            r.flow = true;
            r
        })
        .collect()
}

/// The files held that a tool takes (Tools' and Check's Files group, `main`'s `file_rows`): a
/// transaction first, then a wallet or setup file, then the rest; a PSBT is a Waiting row and a
/// vault file is a vault's, so neither is listed. A kind with one obvious next step carries it as
/// the row's button, and a press beyond it opens the file's details.
fn file_rows<'s>(state: &'s State, jobs: &Jobs) -> Vec<SessionRow<'s, Press>> {
    use faraday_kernel::session::{FileKind, Read};
    let mut held: Vec<_> = state
        .inbox()
        .iter()
        .filter(|f| !matches!(f.kind, FileKind::Psbt | FileKind::Vault))
        .map(|f| {
            let rank = match f.kind {
                FileKind::Transaction => 0,
                FileKind::Wallet | FileKind::SecretWallet => 1,
                _ => 2,
            };
            (rank, f)
        })
        .collect();
    held.sort_by_key(|(rank, _)| *rank);
    held.into_iter()
        .map(|(_, f)| {
            let mut r = row(
                Icon::File,
                Shown::made(f.name.clone()),
                Shown::plain(""),
                Press::File(f.id),
            );
            if let Some((_, words)) = jobs.buttons.iter().find(|(id, _)| *id == f.id) {
                r.button = Some((
                    Shown::made(words.clone()),
                    Offered::Yes(Press::FileDo(f.id)),
                ));
                r.open = Some(Press::File(f.id));
            }
            r
        })
        .collect()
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
            // A press beyond Sign opens the PSBT's details.
            r.open = Some(Press::File(f.id));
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
