use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_keys::session::{Part, Reveal};
use faraday_keys::vault::{OpenVaults, RecordView, VaultId};
use faraday_organisms::content::{Block, ButtonRow, Content, EmptyModel};
use faraday_organisms::nav::BackLink;
use faraday_organisms::{
    ActionRowModel, ButtonModel, CautionModel, CautionSize, HoldModel, HoldTone, Icon, Offered,
    QrModel, RevealForm, RowModel, Shown, Style,
};
use faraday_present::{Present, offer, pass_model_keyed, way_back as way_back_to};
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::form_page;
use crate::kinds;
use crate::msg::Secret;
use crate::{Model, Msg, Press, Refusal, State, VaultContents};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoSelfTest => Line::Fixed(s.vault_load_after_selftest),
            Refusal::Practice => Line::Fixed(s.gpg_practice_restores_nothing),
            Refusal::Rekey(crate::rekey::Refused::Empty) => Line::Fixed(s.vaults_every_passphrase),
            Refusal::Rekey(crate::rekey::Refused::Differ) => Line::Fixed(s.vaults_each_passphrase),
        }
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, VaultContents>(state, &Msg::Press(press.clone()), press, view)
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
        offered: gate(state, view, press),
        chosen: false,
        icon: None,
    }
}

fn row<'s>(
    state: &State,
    view: &View<'_>,
    headline: Shown<'s>,
    supporting: Text,
    press: Press,
    chosen: bool,
) -> RowModel<'s, Press> {
    RowModel {
        headline,
        supporting: Shown::made(supporting),
        trailing: None,
        offered: gate(state, view, press),
        chosen,
        whole: false,
        chevron: false,
    }
}

/// The page's way back in the top app bar (DESIGN §4.1): an item's lands on its vault, named
/// after it, and the vault's on the list of vaults. A form has none: its Cancel leaves it.
pub fn way_back<'s>(
    state: &State,
    view: &View<'s>,
    show: &Show<'_>,
) -> Option<BackLink<'s, Press>> {
    let to_vaults = || {
        way_back_to(
            Shown::plain(show.strings().compact_vaults),
            Press::Back,
            show,
        )
    };
    let Some(id) = state.shown() else {
        return Some(to_vaults());
    };
    if state.forms.form.as_ref().is_some_and(|f| f.vault == id) {
        return None;
    }
    Some(match state.place.item {
        Some(_) => way_back_to(
            Shown::made(vault_name(state, view, id)),
            Press::ItemBack,
            show,
        ),
        None => to_vaults(),
    })
}

/// The name of the vault shown, for a way back that lands on it: the codes screen's and a GPG
/// key's.
pub fn shown_vault_name(state: &State, view: &View<'_>) -> Option<Text> {
    state.shown().map(|id| vault_name(state, view, id))
}

impl Present for VaultContents {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut blocks = Vec::new();
        let Some(id) = state.shown() else {
            blocks.push(Block::Empty(EmptyModel {
                line: Shown::plain(s.vault_no_vault_is_open),
                ways: Vec::new(),
            }));
            return Model(Content(blocks), None, crate::SCROLL);
        };
        let p = &state.place;
        if p.each.len() > 1 {
            let tabs = p
                .each
                .iter()
                .enumerate()
                .map(|(i, (_, name))| {
                    row(
                        state,
                        view,
                        Shown::made(name.clone()),
                        Text::of(""),
                        Press::Tab(i),
                        i == p.at,
                    )
                })
                .collect();
            blocks.push(Block::Rows(tabs));
        }
        blocks.push(Block::Heading(Shown::made(vault_name(state, view, id))));
        if let Some(form) = state.forms.form.as_ref().filter(|f| f.vault == id) {
            form_page::page(state, view, form, s, &mut blocks);
            return Model(Content(blocks), None, crate::SCROLL);
        }
        head(state, view, id, s, &mut blocks);
        match p.item {
            Some(i) => item(state, view, id, i, s, &mut blocks),
            None => list(state, view, id, s, &mut blocks),
        }
        // The list's search is open while typing goes to it or it holds words.
        let open = p.item.is_none()
            && kinds::searchable(p.category)
            && (p.typing || !p.query_text().is_empty());
        let scroll = if p.item.is_some() {
            crate::ITEM_SCROLL
        } else {
            crate::SCROLL
        };
        Model(Content(blocks), open.then_some(Press::SearchAway), scroll)
    }
}

/// The name the vault shows: its label where it has one, else the file it was opened from.
pub(crate) fn vault_name(state: &State, view: &View<'_>, id: VaultId) -> Text {
    view.vaults
        .open()
        .records(id)
        .of(kind::SLOT_LABEL)
        .find_map(|(_, r)| r.public_text(field::LABEL))
        .filter(|l| !l.is_empty())
        .map(Text::of)
        .or_else(|| {
            state
                .place
                .each
                .iter()
                .find(|e| e.0 == id)
                .map(|e| e.1.clone())
        })
        .unwrap_or_default()
}

/// How often the vault was sealed and when last; Rename, where the vault may be changed, and Lock;
/// and why the vault is read-only, and how many of its
/// items this device could not read.
fn head<'s>(
    state: &State,
    view: &View<'s>,
    id: VaultId,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let store = view.vaults.open();
    // On the vault's own page alone: a record's page is the record's.
    if let Some((_, seals)) = store.seal_state(id)
        && state.place.item.is_none()
    {
        let zone = view.settings.zone_min.unwrap_or(0);
        blocks.push(Block::Heading(Shown::made(crate::seals::line(
            seals, zone, s,
        ))));
    }
    if let Some((_, mine, seen, plan)) = state.place.older.iter().find(|o| o.0 == id) {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::made(faraday_present::vault_words::older_copy(
                *mine,
                *seen,
                plan.as_ref(),
                s,
            )),
            size: CautionSize::Body,
        }));
    }
    let lock = button(state, view, s.vault_lock, Style::Filled, Press::Lock);
    if store.read_only(id).is_some() && state.place.item.is_none() {
        blocks.push(Block::Buttons(vec![lock]));
    } else if state.place.item.is_none() {
        let mut actions = vec![button(
            state,
            view,
            s.vault_rename,
            Style::Text,
            Press::Rename,
        )];
        // Change passphrase, Memory and the ⋮ (Key file), where the vault may be changed and is
        // not being sealed: the seal's passphrase, memory step and key file (`docs/VAULT.md` §8).
        if !store.is_locked(id) {
            actions.push(button(
                state,
                view,
                s.vault_change_passphrase,
                Style::Text,
                Press::ChangePassphrase,
            ));
            actions.push(button(
                state,
                view,
                s.vault_memory,
                Style::Text,
                Press::MemoryAsk,
            ));
            actions.push(button(state, view, s.tip_more, Style::Text, Press::More));
        }
        actions.push(lock);
        // Each as wide as its label, wrapping, as a share of the row is narrower than "Change
        // passphrase" on the small panel (`main`'s `wrap_buttons`).
        blocks.push(Block::Wrapped(actions));
    }
    // A memory step taken says when it takes effect.
    if matches!(state.rekey.said, Some(crate::rekey::Rekeyed::Stepped(true)))
        && state.rekey.up.is_none()
    {
        blocks.push(Block::Heading(Shown::plain(s.vault_memory_next_seal)));
    }
    if let Some(why) = store.read_only(id) {
        let line = match why {
            faraday_vault::kdbx::items::ReadOnly::Newer(_) => s.vault_read_only_newer,
            faraday_vault::kdbx::items::ReadOnly::Ambiguous(_) => s.vault_read_only_settings,
        };
        blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(line),
            size: CautionSize::Body,
        }));
    }
    crate::unread::rows(store, id, s, blocks);
}

/// The kinds the vault holds, the search box and the records of the kind chosen.
fn list<'s>(
    state: &'s State,
    view: &View<'s>,
    id: VaultId,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let store = view.vaults.open();
    let p = &state.place;
    // A kind is listed only when it holds something or is the one chosen (`screen.rs:2086-2112`).
    let kinds_shown = (0..kinds::KINDS.len())
        .filter_map(|k| {
            let n = kinds::count(store, id, k);
            (n > 0 || k == p.category).then(|| {
                row(
                    state,
                    view,
                    Shown::plain(kinds::name(s, k)),
                    Text::formatted(format_args!("{n}")),
                    Press::Kind(k),
                    k == p.category,
                )
            })
        })
        .collect();
    blocks.push(Block::Rows(kinds_shown));
    add_rows(state, view, id, s, blocks);
    // The codes of every entry in the open vaults, beside Add an entry (`main`'s list).
    if p.category == 2 {
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.vault_totp_codes,
            Style::Tonal,
            Press::OpenCodes,
        )]));
    }
    if kinds::searchable(p.category) {
        blocks.push(Block::Field(faraday_present::text_field_model(
            &p.query.read(0),
            Some(Shown::plain(match p.category {
                1 => s.vault_search_wallets,
                2 => s.vault_search_entries,
                _ => s.vault_search_gpg_keys,
            })),
            p.typing,
            gate(state, view, Press::Search),
            Press::SearchAt,
            faraday_organisms::KeyFn::new(
                faraday_organisms::Typing::Public(faraday_organisms::PublicField::Search),
                Press::SearchKey,
            ),
        )));
        if !p.query_text().is_empty() {
            blocks.push(Block::Buttons(vec![button(
                state,
                view,
                s.vault_search_clear,
                Style::Text,
                Press::SearchClear,
            )]));
        }
    }
    let found = kinds::items(store, id, p.category, p.query_text());
    let version = store.version(id);
    let rows = found
        .into_iter()
        .filter_map(|i| {
            let r = store.records(id).get(i)?;
            let (title, line) = heading(state, (view, store), (id, version), r, i, s);
            let row = row(state, view, title, line, Press::Item(i), false);
            // A key's or a wallet's row ends with Loaded where the session holds it, else its own
            // Load (`main`'s `load_end`).
            let held = matches!(r.kind(), kind::KEY | kind::WALLET)
                .then(|| state.place.found.held(view, (id, version, i)))
                .flatten();
            Some(match held {
                Some(true) => ButtonRow {
                    row: row.trailing(
                        Shown::plain(s.vault_loaded),
                        faraday_organisms::Role::OnSurfaceVariant.paint(),
                    ),
                    button: None,
                },
                Some(false) => ButtonRow {
                    row,
                    button: Some(button(
                        state,
                        view,
                        s.vault_load,
                        Style::Tonal,
                        Press::LoadRow(id, i, version),
                    )),
                },
                None => ButtonRow { row, button: None },
            })
        })
        .collect();
    blocks.push(Block::ButtonList {
        rows,
        empty: EmptyModel {
            line: Shown::plain(if p.query_text().is_empty() {
                s.vault_empty_line
            } else {
                s.vault_search_none
            }),
            ways: Vec::new(),
        },
    });
}

/// What adds to the vault, where it may be changed: a button for each kind that holds nothing
/// yet in an empty vault, else Add for the kind shown and one for each other kind (`main`'s
/// `add_rows`). A key or a wallet put up the panel of what the session can save; a GPG key and
/// Secure Boot keys are made by their flows.
fn add_rows<'s>(
    state: &State,
    view: &View<'s>,
    id: VaultId,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let store = view.vaults.open();
    if store.read_only(id).is_some() || state.place.item.is_some() {
        return;
    }
    let label = |k: usize| match k {
        0 => s.vault_save_a_bitcoin,
        1 => s.vault_save_a_wallet,
        2 => s.vault_add_an_entry,
        3 => s.vault_add_a_note,
        4 => s.vault_make_a_gpg_key,
        _ => s.vault_make_secure_boot,
    };
    let empty = (0..kinds::KINDS.len()).all(|k| kinds::count(store, id, k) == 0);
    if empty {
        let mut each: Vec<_> = (0..kinds::KINDS.len())
            .map(|k| button(state, view, label(k), Style::Tonal, Press::AddKind(k)))
            .collect();
        // A GPG key comes back from its paperkey into an empty vault too.
        each.push(button(
            state,
            view,
            s.gpg_restore_action,
            Style::Tonal,
            Press::RestoreGpg,
        ));
        blocks.push(Block::Buttons(each));
        save_panel(state, view, s, blocks);
        return;
    }
    let k = state.place.category;
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        label(k),
        Style::Tonal,
        Press::Add,
    )]));
    // A GPG key comes back from its paperkey (`docs/GPG-PAPERKEY.md` §4.1).
    if k == 4 {
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.gpg_restore_action,
            Style::Tonal,
            Press::RestoreGpg,
        )]));
    }
    save_panel(state, view, s, blocks);
    let short = |k: usize| match k {
        0 => s.vault_bitcoin_key,
        1 => s.vault_wallet,
        2 => s.vault_entry,
        3 => s.vault_note,
        4 => s.vault_gpg_key,
        _ => s.vault_secure_boot,
    };
    let others = (0..kinds::KINDS.len())
        .filter(|other| *other != k)
        .map(|other| ButtonModel {
            icon: Some(Icon::Add),
            ..button(
                state,
                view,
                short(other),
                Style::Outlined,
                Press::AddKind(other),
            )
        })
        .collect();
    blocks.push(Block::Wrapped(others));
}

/// The panel Save a key or Save a wallet puts up (`main`'s `save_panel`): the session's keys or
/// wallets the vault does not hold, each with Save, and a key with a BIP-39 passphrase with Save
/// with its passphrase too, each only while the vault lacks that form; with none left it says so.
fn save_panel<'s>(
    state: &State,
    view: &View<'s>,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    if !state.place.saving {
        return;
    }
    let before = blocks.len();
    let keys = state.place.category == 0;
    let (title, none) = if keys {
        (s.vault_save_a_key, s.vault_every_key_saved)
    } else {
        (s.vault_save_a_wallet, s.vault_every_wallet)
    };
    let save = |label, press| button(state, view, label, Style::Tonal, press);
    if keys {
        for k in &state.saving.keys {
            let Some(key) = view.session.key(k.key).filter(|v| v.fingerprint == k.fp) else {
                continue;
            };
            let held = view.session.keys();
            let passphrase = held
                .position(k.fp)
                .and_then(|i| held.info(i))
                .is_some_and(|i| i.has_passphrase);
            let label = if passphrase {
                Text::fill(s.vault_bip_39_passphrase_n, &[key.name])
            } else {
                key.name.clone()
            };
            let mut buttons = Vec::new();
            if k.plain {
                buttons.push(save(s.vault_save, Press::SaveKey(k.key, k.fp, false)));
            }
            if k.with_pass {
                buttons.push(save(
                    s.vault_save_passphrase_button,
                    Press::SaveKey(k.key, k.fp, true),
                ));
            }
            blocks.push(Block::Rows(vec![RowModel::info(
                Shown::made(faraday_organisms::fp_text(k.fp.0)),
                Shown::made(label),
            )]));
            blocks.push(Block::Wrapped(buttons));
        }
    } else {
        for w in view.session.wallets() {
            if state.saving.wallets.contains(&w.id) {
                blocks.push(Block::Action(ActionRowModel {
                    headline: Shown::made(faraday_present::pick::wallet_name(w, s)),
                    supporting: Shown::made(faraday_kernel::session::kind_line(&w.policy, s)),
                    action: save(s.vault_save, Press::SaveWallet(w.id)),
                }));
            }
        }
    }
    if blocks.len() == before {
        blocks.push(Block::Empty(EmptyModel {
            line: Shown::plain(none),
            ways: Vec::new(),
        }));
    }
    blocks.insert(before, Block::Heading(Shown::plain(title)));
}

/// An item's title and its line. A note's title is its first line, up to 40 characters, with
/// "Note · {n} characters" under it: a secret put on screen, lent from the open vault for the
/// frame and never copied or kept, as `main` drew it (`screen.rs:1545-1561`, `item_heading_of`).
/// Every other kind's is from public fields.
fn heading<'s>(
    state: &State,
    (view, store): (&View<'s>, &'s OpenVaults),
    at: (VaultId, u64),
    r: RecordView<'_>,
    i: usize,
    s: &'static Strings,
) -> (Shown<'s>, Text) {
    if r.kind() == kind::NOTE {
        let note = store.lend(at.0, i, field::NOTE, Reveal::VaultLent(Part::Note));
        let first = if state.secrets.notes.is_open(()) {
            note.lines().next().unwrap_or("")
        } else {
            ""
        };
        let end = first
            .char_indices()
            .nth(40)
            .map_or(first.len(), |(at, _)| at);
        let line = Text::fill(
            s.vault_note_characters,
            &[&Text::num(note.chars().count() as u64)],
        );
        return match &first[..end] {
            "" => (Shown::plain(s.vault_note), line),
            t => (Shown::secret(t), line),
        };
    }
    let (title, line) = public_heading(state, at, r, i, (view.settings.zone_min.unwrap_or(0), s));
    (Shown::made(title), line)
}

/// A title and a line from public fields only.
fn public_heading(
    state: &State,
    (id, version): (VaultId, u64),
    r: RecordView<'_>,
    i: usize,
    (zone, s): (i16, &'static Strings),
) -> (Text, Text) {
    match r.kind() {
        kind::KEY => {
            let known = state.place.found.of(id, version, i);
            let title = known.map_or_else(|| Text::of(s.vault_key), |k| k.1.clone());
            let mut line = known
                .and_then(|k| k.2)
                .map(|n| Text::fill(s.vault_words_n, &[&Text::num(n as u64)]))
                .unwrap_or_else(|| Text::of(s.vault_master_seed));
            let label = r.public_text(field::KEY_LABEL).unwrap_or("");
            if !label.is_empty() {
                line.push_str(" · ");
                line.push_str(label);
            }
            if !r.loads_at_unlock() {
                line.push_str(" · ");
                line.push_str(s.vault_not_loaded_at_unlock_inline);
            }
            (title, line)
        }
        kind::WALLET_SHARE => {
            let n = |f: u8| {
                r.public(f)
                    .and_then(|b| b.first())
                    .map_or_else(Text::new, |b| Text::formatted(format_args!("{b}")))
            };
            let name = kinds::public_title(r)
                .filter(|n| !n.is_empty())
                .unwrap_or(s.vault_wallet);
            (
                Text::fill(
                    s.backup_flow_vault_share,
                    &[
                        &Text::of(name),
                        &n(field::SHARE_NUMBER),
                        &n(field::SHARE_OF),
                    ],
                ),
                Text::new(),
            )
        }
        kind::PASSPHRASE => (
            Text::fill(
                s.plan_passphrase_label,
                &[&key_fp(r, field::PASSPHRASE_KEY)],
            ),
            Text::new(),
        ),
        kind::SHEET => {
            let (_, name, _) = faraday_keys::vault::sheet_parts(r);
            let title = if name.is_empty() {
                Text::of(s.vault_recovery_sheet)
            } else {
                name.clone()
            };
            (title, Text::fill(s.vault_recovery_sheet_n, &[&name]))
        }
        kind::WALLET => {
            let name = kinds::public_title(r)
                .filter(|n| !n.is_empty())
                .unwrap_or(s.vault_wallet);
            let mut line = Text::of(s.vault_wallet);
            if r.kind() == kind::WALLET && !r.loads_at_unlock() {
                line.push_str(" · ");
                line.push_str(s.vault_not_loaded_at_unlock_inline);
            }
            (Text::of(name), line)
        }
        kind::ENTRY => {
            let mut parts = Vec::new();
            if r.has(field::PASSWORD) {
                parts.push(s.vault_password);
            }
            if r.has(field::TOTP) {
                parts.push(s.vault_totp);
            }
            if parts.is_empty() {
                parts.push(s.vault_entry);
            }
            (
                Text::of(
                    kinds::public_title(r)
                        .filter(|t| !t.is_empty())
                        .unwrap_or(s.vault_entry),
                ),
                Text::joined(&parts, " · "),
            )
        }
        kind::GPG => (
            Text::of(kinds::public_title(r).unwrap_or(s.vault_gpg_key)),
            gpg_line(state, (id, version), i, zone, s),
        ),
        kind::SECURE_BOOT => (Text::of(s.vault_secure_boot), Text::of("")),
        _ => (Text::of(s.vault_record), Text::of("")),
    }
}

/// What a GPG key's row says under its user ID: its kind, and the day it ends in the person's zone
/// or that it does not (`main`'s `item_heading_of`); "GPG key" for a record with no signing subkey.
fn gpg_line(
    state: &State,
    at: (VaultId, u64),
    i: usize,
    zone_min: i16,
    s: &'static Strings,
) -> Text {
    let found = &state.place.found;
    let known = found.gpg.iter().find(|g| g.0 == i);
    match known.filter(|_| found.vault == Some(at)) {
        Some((_, Some(end))) => {
            let local = end.saturating_add_signed(i64::from(zone_min) * 60);
            Text::fill(
                s.vault_ed25519_expires,
                &[faraday_pgp::utc_date(local).as_str()],
            )
        }
        Some((_, None)) => Text::of(s.vault_ed25519_does),
        None => Text::of(s.vault_gpg_key),
    }
}

/// The key fingerprint a record names in public field `number`, as hex.
fn key_fp(r: RecordView<'_>, number: u8) -> Text {
    match r.public(number).and_then(|b| <[u8; 4]>::try_from(b).ok()) {
        Some(fp) => Text::formatted(format_args!("{}", faraday_bip::keys::Fingerprint(fp))),
        None => Text::new(),
    }
}

/// The secrets a record of this kind keeps behind an eye, and the label of each.
fn eyes(r: RecordView<'_>, s: &'static Strings) -> Vec<(Secret, &'static str)> {
    let mut out = Vec::new();
    let mut add = |has: bool, which: Secret, label: &'static str| {
        if has {
            out.push((which, label));
        }
    };
    match r.kind() {
        kind::KEY => {
            add(r.has(field::KEY), Secret::Words, s.vault_words);
            add(
                r.has(field::KEY_PASSPHRASE),
                Secret::Passphrase,
                s.vault_passphrase,
            );
        }
        kind::PASSPHRASE => add(
            r.has(field::PASSPHRASE),
            Secret::Passphrase,
            s.vault_passphrase,
        ),
        kind::NOTE => add(r.has(field::NOTE), Secret::Note, s.vault_note),
        kind::ENTRY => {
            add(r.has(field::PASSWORD), Secret::Password, s.vault_password);
            add(r.has(field::NOTES), Secret::EntryNotes, s.vault_notes);
            add(r.has(field::TOTP), Secret::Totp, s.vault_totp_secret);
        }
        _ => {}
    }
    out
}

/// The text of a secret that is on show: a key's words, worked out once and held; any other
/// field lent from the open vault for this frame. `None` when it is not on show or the field is
/// gone.
fn on_show<'s>(
    state: &'s State,
    store: &'s OpenVaults,
    id: VaultId,
    i: usize,
    r: RecordView<'_>,
    which: Secret,
) -> Option<&'s str> {
    if !state.secrets.is_shown(id, i, which) {
        return None;
    }
    if which == Secret::Words {
        return state.secrets.made(id, i, which).map(|t| t.as_str());
    }
    let (number, part) = which.of(r.kind())?;
    Some(store.lend(id, i, number, Reveal::VaultLent(part))).filter(|t| !t.is_empty())
}

/// A record's page: its public facts, and its secrets behind an eye. A secret is drawn only here,
/// for the selected record, and never while a form, a prompt, saving or signing is up.
fn item<'s>(
    state: &'s State,
    view: &View<'s>,
    id: VaultId,
    i: usize,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    let store = view.vaults.open();
    let Some(r) = store.records(id).get(i) else {
        return;
    };
    // A note's first line heads its page as it heads its row, but not while something is put
    // over the page.
    let (title, line) = if r.kind() == kind::NOTE
        && !(state.secrets_allowed(i) && state.secrets.notes.is_open(()))
    {
        (Shown::plain(s.vault_note), Text::new())
    } else {
        heading(state, (view, store), (id, store.version(id)), r, i, s)
    };
    blocks.push(Block::Heading(title));
    if !line.is_empty() {
        blocks.push(Block::Heading(Shown::made(line)));
    }
    let mut fact = |label: &'static str, value: Option<&str>, mono: bool| {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            blocks.push(Block::Fact {
                label: Shown::plain(label),
                value: Shown::made(Text::of(v)),
                mono,
            });
        }
    };
    match r.kind() {
        kind::ENTRY => {
            fact(s.vault_username, r.public_text(field::USERNAME), false);
            fact(s.vault_url, r.public_text(field::URL), false);
        }
        kind::WALLET => fact(s.vault_wallet, r.public_text(field::WALLET), true),
        kind::SHEET => {
            // A layout payload, read as `main` read it: the descriptor, the name, the note.
            let (d, _, note) = faraday_keys::vault::sheet_parts(r);
            fact(s.vault_descriptor, Some(d.as_str()), true);
            fact(s.vault_note, Some(note.as_str()), false);
        }
        _ => {}
    }
    let allowed = state.secrets_allowed(i);
    for (which, label) in eyes(r, s) {
        if which == Secret::Totp {
            code_row(state, view, s, blocks);
        }
        let text = allowed
            .then(|| on_show(state, store, id, i, r, which))
            .flatten();
        // The secret stands masked behind its eye, through the reveal part (DESIGN's Masked
        // secret): lent only while its eye is open on the answer to its own ask. Where no secret
        // may be shown (a form, a prompt, saving or signing over the item), the eye takes no press.
        let offered = if allowed {
            button(state, view, s.tip_show, Style::Text, Press::Eye(which)).offered
        } else {
            Offered::No
        };
        blocks.push(faraday_present::reveal::block(
            &state.secrets.eyes,
            (id, i, which),
            vec![(Shown::plain(label), text)],
            true,
            RevealForm::Masked {
                offered,
                show: Shown::plain(s.tip_show),
                hide: Shown::plain(s.tip_hide),
            },
        ));
        if allowed && which == Secret::Totp && state.codes.reads() {
            show_as_qr(state, view, s, blocks);
        }
        if which == Secret::Words && allowed && crate::seedqr::offered(state, store.version(id), i)
        {
            blocks.push(seedqr_block(state, view, (id, i), s));
        }
    }
    // An entry with a TOTP secret leads to the codes of every entry (`main`'s entry action).
    if r.kind() == kind::ENTRY && r.has(field::TOTP) {
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.vault_totp_codes,
            Style::Text,
            Press::OpenCodes,
        )]));
    }
    // The KeePass export's prompt takes the place of the entry's actions.
    if r.kind() == kind::ENTRY && export_prompt(state, view, (id, i), s, blocks) {
        return;
    }
    match r.kind() {
        kind::KEY => key_actions(state, view, (id, i), r, s, blocks),
        kind::WALLET => blocks.push(Block::Buttons(vec![
            button(
                state,
                view,
                s.vault_open_in_wallets,
                Style::Text,
                Press::OpenWallet,
            ),
            button(
                state,
                view,
                s.vault_save_to_a_stick,
                Style::Text,
                Press::SaveToStick,
            ),
        ])),
        _ => {}
    }
    edit_actions(
        state,
        view,
        (id, i),
        r,
        s,
        store.read_only(id).is_none(),
        blocks,
    );
}

/// Show SeedQR under a key's words: the kit's reveal, open on the code made at the device check's
/// answer, shut on its one masked row and its button.
fn seedqr_block<'s>(
    state: &'s State,
    view: &View<'s>,
    (id, i): (VaultId, usize),
    s: &'static Strings,
) -> Block<'s, Press> {
    let label = Shown::plain(s.convert_seedqr);
    let code = state.secrets.seedqr(id, i).map(|code| QrModel {
        code,
        caption: label.clone(),
    });
    faraday_present::reveal::code_block(
        &state.secrets.seedqr,
        (id, i),
        label,
        code,
        RevealForm::Button {
            offered: gate(state, view, Press::SeedQr),
            show: Shown::plain(s.vault_show_seedqr),
            hide: Shown::plain(s.vault_hide_seedqr),
        },
    )
}

/// The row before an entry's TOTP secret: the code, live, or Set the time while no clock is
/// checked; HOTP's or Unreadable's badge where it gives none. What is held is read, never worked
/// out; nothing held (a sheet is over the page) draws nothing.
fn code_row<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    use crate::code_row::What;
    let Some(held) = state.codes.held.as_ref() else {
        return;
    };
    let badge = |text: &'static str| Block::Fact {
        label: Shown::plain(s.vault_code),
        value: Shown::plain(text),
        mono: false,
    };
    match &held.what {
        What::Code { grouped, left, .. } => {
            blocks.push(Block::Fact {
                label: Shown::plain(s.vault_code),
                value: Shown::secret(grouped.as_str()),
                mono: true,
            });
            blocks.push(Block::Heading(Shown::made(Text::fill(
                s.codes_seconds,
                &[Text::formatted(format_args!("{left}")).as_str()],
            ))));
        }
        What::NoClock => {
            blocks.push(Block::Heading(Shown::plain(s.vault_code)));
            blocks.push(Block::Buttons(vec![button(
                state,
                view,
                s.vault_set_the_time,
                Style::Tonal,
                Press::SetTime,
            )]));
        }
        What::Hotp => blocks.push(badge(s.codes_hotp)),
        What::Unreadable => blocks.push(badge(s.vault_unreadable)),
    }
}

/// Show as QR under the entry's TOTP secret: the code is the secret itself, so the press waits for
/// the device check as the eye does and then opens the code sheet, marked Secret (`docs/QR.md`
/// §7); no code is drawn in the page.
fn show_as_qr<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    blocks.push(Block::Buttons(vec![button(
        state,
        view,
        s.show_as_qr,
        Style::Text,
        Press::Eye(Secret::TotpQr),
    )]));
}

/// What changes the record shown, where the vault may be changed: Edit for an entry or a note,
/// Load at unlock for a key (not one that loads with a wallet of this vault, F62) or a wallet,
/// Remove for a seed's codex32 set and BIP-85 origin, and Delete, which acts when held; only where
/// the vault may be changed (`writable`). Copy to is offered anywhere, Move to only there.
fn edit_actions<'s>(
    state: &State,
    view: &View<'s>,
    (id, i): (VaultId, usize),
    r: RecordView<'_>,
    s: &'static Strings,
    writable: bool,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    if state.forms.form.is_some() {
        return;
    }
    let mut actions = Vec::new();
    match r.kind() {
        kind::ENTRY | kind::NOTE if writable => {
            actions.push(button(state, view, s.vault_edit, Style::Tonal, Press::Edit));
        }
        _ => {}
    }
    // An entry goes out to a KeePass file from any vault, a read-only one too.
    if r.kind() == kind::ENTRY {
        actions.push(button(
            state,
            view,
            s.vault_export_for_keepass,
            Style::Text,
            Press::ExportKdbx,
        ));
    }
    let version = view.vaults.open().version(id);
    let alone = r.kind() == kind::WALLET
        || (r.kind() == kind::KEY
            && state.place.found.vault == Some((id, version))
            && !state.place.found.with_wallet.contains(&i));
    if alone && writable {
        actions.push(button(
            state,
            view,
            if r.loads_at_unlock() {
                s.vault_dont_load_at_unlock
            } else {
                s.vault_load_at_unlock
            },
            Style::Text,
            Press::ToggleLoad,
        ));
    }
    if r.kind() == kind::KEY && writable {
        if r.has(field::KEY_CODEX32) {
            actions.push(button(
                state,
                view,
                s.vault_trim_codex32,
                Style::Text,
                Press::TrimAsk(field::KEY_CODEX32),
            ));
        }
        if r.has(field::KEY_CHILD) {
            actions.push(button(
                state,
                view,
                s.vault_trim_child,
                Style::Text,
                Press::TrimAsk(field::KEY_CHILD),
            ));
        }
    }
    actions.push(button(
        state,
        view,
        s.vault_copy_to,
        Style::Text,
        Press::CopyTo,
    ));
    if writable {
        actions.push(button(
            state,
            view,
            s.vault_move_to,
            Style::Text,
            Press::MoveTo,
        ));
    }
    blocks.push(Block::Buttons(actions));
    if !writable {
        return;
    }
    blocks.push(Block::Hold(HoldModel {
        label: Shown::plain(s.vault_hold_to_delete),
        tone: HoldTone::Error,
        id: crate::sheets::DELETE_HOLD,
        offered: gate(state, view, Press::HoldDelete),
    }));
}

/// A key record's page says whether the session holds it, and leads on: Load, Load with a
/// passphrase, and once it is loaded, its page in Explore, the backup of the wallet it belongs to
/// and Convert (`main`'s `key_rows`).
fn key_actions<'s>(
    state: &'s State,
    view: &View<'s>,
    (id, i): (VaultId, usize),
    r: RecordView<'_>,
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) {
    // The same master key with the same passphrase, all 32 bytes of it: a key that only shares the
    // fingerprint is another key (`main`'s `record_is_key`).
    let found = state.place.found.of(id, view.vaults.open().version(id), i);
    let fp = found.and_then(|k| crate::load::parse_fp(k.1.as_str()));
    let loaded = found.is_some_and(|f| view.session.keys().all().any(|k| k.id.0 == f.3));
    blocks.push(Block::Fact {
        label: Shown::plain(s.vault_in_this_session),
        value: Shown::plain(if loaded {
            s.vault_loaded
        } else {
            s.vault_not_loaded
        }),
        mono: false,
    });
    // A passphrase being typed for this key takes the place of its actions.
    if let Some(prompt) = state
        .loads
        .prompt
        .as_ref()
        .filter(|p| p.record == i && p.vault == id)
    {
        blocks.push(Block::Heading(Shown::plain(s.pass_seeds_passphrase)));
        blocks.push(Block::Pass(pass_model_keyed(
            prompt
                .pass
                .read(faraday_pass_field::Which::First, true, view),
            Press::Pass,
            faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::PassKey),
        )));
        blocks.push(Block::Buttons(vec![
            ButtonModel {
                label: Shown::plain(s.pass_seeds_load),
                style: Style::Filled,
                offered: if prompt.pass.is_empty() {
                    Offered::No
                } else {
                    gate(state, view, Press::PassLoad)
                },
                chosen: false,
                icon: None,
            },
            button(
                state,
                view,
                s.pass_seeds_cancel,
                Style::Outlined,
                Press::PassCancel,
            ),
        ]));
        return;
    }
    let mut actions = Vec::new();
    if !loaded {
        actions.push(button(
            state,
            view,
            s.vault_load_into_session,
            Style::Tonal,
            Press::Load,
        ));
        if found.is_some_and(|k| k.2.is_some()) && !r.has(field::KEY_PASSPHRASE) {
            actions.push(button(
                state,
                view,
                s.vault_load_with_a_passphrase,
                Style::Text,
                Press::LoadWithPassphrase,
            ));
        }
    } else if let Some(fp) = fp {
        actions.push(button(
            state,
            view,
            s.vault_open_the_key,
            Style::Tonal,
            Press::OpenKey,
        ));
        if view
            .session
            .wallets()
            .iter()
            .any(|w| w.policy.keys().iter().any(|k| k.fingerprint() == Some(fp)))
        {
            actions.push(button(
                state,
                view,
                s.vault_back_it_up,
                Style::Text,
                Press::BackUp,
            ));
        }
        actions.push(button(
            state,
            view,
            s.convert_way_in,
            Style::Text,
            Press::Convert,
        ));
    }
    // Save to a stick, for a key with words (`main`'s `reads`).
    if found.is_some_and(|k| k.2.is_some()) {
        actions.push(button(
            state,
            view,
            s.vault_save_to_a_stick,
            Style::Text,
            Press::SaveToStick,
        ));
    }
    if !actions.is_empty() {
        blocks.push(Block::Buttons(actions));
    }
}

/// The KeePass export's prompt for the entry `(id, i)`, if it is up: the passphrase typed twice
/// and Seal and export, or at the check the passphrase typed once more, Check and Skip; what
/// works, and what went wrong. Whether it drew anything.
fn export_prompt<'s>(
    state: &'s State,
    view: &View<'s>,
    (id, i): (VaultId, usize),
    s: &'static Strings,
    blocks: &mut Vec<Block<'s, Press>>,
) -> bool {
    use crate::export::{Step, Working};
    use faraday_pass_field::Which;
    let Some(p) = state
        .export
        .prompt
        .as_ref()
        .filter(|p| p.vault == id && p.record == i)
    else {
        return false;
    };
    let check = matches!(p.step, Step::Check(_));
    blocks.push(Block::Heading(Shown::plain(if check {
        s.vault_export_check
    } else {
        s.vault_export_for_keepass
    })));
    let fields: &[Which] = if check {
        &[Which::First]
    } else {
        &[Which::First, Which::Again]
    };
    for which in fields {
        blocks.push(Block::Heading(Shown::plain(match (which, check) {
            (Which::Again, _) => s.vault_passphrase_again,
            (Which::First, true) => s.vault_export_check_pass,
            (Which::First, false) => s.vault_passphrase,
        })));
        blocks.push(Block::Pass(pass_model_keyed(
            p.pass.read(*which, true, view),
            Press::Pass,
            faraday_organisms::KeyFn::new(faraday_organisms::Typing::Private, Press::PassKey),
        )));
    }
    if p.pass.differs_now() {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::plain(s.pass_pair_differ),
            size: CautionSize::Body,
        }));
    }
    match state.export.working() {
        Some(Working::Sealing) => blocks.push(Block::Heading(Shown::plain(s.vault_sealing))),
        Some(Working::Opening) => blocks.push(Block::Heading(Shown::plain(s.working_vault_open))),
        None => {
            // Go is on when the two passphrases agree; at the check, when one is typed.
            let ready = !p.pass.differ() && (!check || !p.pass.is_empty());
            blocks.push(Block::Buttons(vec![
                ButtonModel {
                    label: Shown::plain(if check {
                        s.check_made_open
                    } else {
                        s.vault_seal_and_export
                    }),
                    style: Style::Filled,
                    offered: if ready {
                        gate(state, view, Press::ExportGo)
                    } else {
                        Offered::No
                    },
                    chosen: false,
                    icon: None,
                },
                button(
                    state,
                    view,
                    if check {
                        s.check_made_skip
                    } else {
                        s.vault_cancel
                    },
                    Style::Outlined,
                    Press::ExportCancel,
                ),
            ]));
        }
    }
    if let Some(why) = p.error.as_ref() {
        blocks.push(Block::Caution(CautionModel {
            text: Shown::made(why.words(s)),
            size: CautionSize::Body,
        }));
    }
    true
}
