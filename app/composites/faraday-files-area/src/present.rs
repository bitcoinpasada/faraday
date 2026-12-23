use faraday_kernel::medium::Words;
use faraday_kernel::session::{FileKind, FileView};
use faraday_kernel::{FileId, Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel, MoreRow};
use faraday_organisms::{ButtonModel, Icon, Offered, Role, RowModel, Shown, Style};
use faraday_port::storage::BootMedium;
use faraday_port::values::Anchor;
use faraday_present::aids::{Aids, Hands};
use faraday_present::file_says;
use faraday_present::{Present, offer};
use faraday_strings::EN;
use faraday_templates::menu_page::{
    Body as Section_, Child, Face, FilesPane, Mark, MenuPageModel, Section,
};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};
use faraday_text::{Text, text};

use crate::sheets;
use crate::{
    Body, Files, FilesPress, Model, Msg, OWN_SCROLL, Over, Page, Press, Refusal, SCROLL, State,
    TILE_SCROLL,
};

/// The panes the Files page declares: the session pane in Files' mode (In Faraday) at the left,
/// the stick's column in the menu pane at the right, at the places every page has them; on one
/// column their tabs (`docs/HUB-LAYOUT.md` §1).
fn panes() -> Panes {
    Panes {
        left: Left::Session(Mode::Files),
        tile: Tile::Card,
        narrow: Narrow::OneColumn,
        tile_scroll: TILE_SCROLL,
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::KeyPending => Line::Fixed(EN.files_area_key_pending),
            Refusal::Practice => Line::Fixed(EN.gpg_practice_restores_nothing),
            Refusal::Gone => Line::Fixed(EN.wallet_no_such_file),
            Refusal::NotRemoved(why) | Refusal::NotKept(why) => Line::Filled(why.clone()),
            Refusal::InFiles(name) => Line::Filled(Text::fill(EN.scanned_is_in_files, &[name])),
            Refusal::KeptAs(asked, kept) => Line::Filled(Text::fill(
                EN.storage_event_kept_as,
                &[asked.as_str(), kept.as_str()],
            )),
            Refusal::Imported {
                wallets,
                keys,
                files,
                failed,
                why,
                renamed,
            } => Line::Filled(imported_toast(
                *wallets, *keys, *files, *failed, why, renamed,
            )),
            Refusal::StickVisit(r) => r.words(show),
            Refusal::ImportListing => Line::Fixed(EN.stick_visit_import_listing),
            Refusal::BeingImported => Line::Fixed(EN.boot_import_being_imported),
            Refusal::BootImport(r) => r.words(show),
            Refusal::Zeroing(r) => r.words(show),
            Refusal::Keys(r) => r.words(show),
            Refusal::TogetherLoaded(label, key) => {
                let mut named = label.clone();
                if let Some(fp) = key {
                    named.push_str(" · ");
                    named.push_str(&faraday_keys::fp_text(*fp));
                }
                Line::Filled(Text::fill(EN.inbox_together_loaded, &[named.as_str()]))
            }
            Refusal::TogetherNotLoaded(None) => Line::Fixed(EN.inbox_together_not_loaded),
            Refusal::TogetherNotLoaded(Some(why)) => Line::Filled(Text::fill(
                EN.inbox_together_not_loaded_why,
                &[why.as_str()],
            )),
            Refusal::NotLoaded(name, why) => Line::Filled(Text::fill(
                EN.vaults_refused,
                &[name.as_str(), why.as_str()],
            )),
            Refusal::KeyWithWallet(fp) => {
                Line::Filled(Text::fill(EN.inbox_loaded_with_wallet, &[fp.as_str()]))
            }
            Refusal::IsAWallet(name) => {
                Line::Filled(Text::fill(EN.inbox_is_a_wallet, &[name.as_str()]))
            }
            Refusal::PassphrasesDiffer => Line::Fixed(EN.pass_pair_differ),
            Refusal::NothingToMake => Line::Fixed(EN.flow_refused_not_offered),
            Refusal::KeyAdded(fp) => {
                Line::Filled(Text::fill(EN.load_key_key_added, &[fp.as_str()]))
            }
            Refusal::WalletAdded(name, unchecked) => Line::Filled(
                faraday_present::confirm::added_words(&EN, name.as_str(), *unchecked),
            ),
        }
    }
}

impl Refused for Refusal {}

/// What the boot import brought in, said once (`main`'s `import_toast`).
fn imported_toast(
    wallets: usize,
    keys: usize,
    files: usize,
    failed: usize,
    why: &Option<faraday_boot_import::Short>,
    renamed: &[Text],
) -> Text {
    let count = |n: usize, one: &str, many: &str| {
        Text::of(&format!("{n} {}", if n == 1 { one } else { many }))
    };
    let wallets = count(
        wallets,
        EN.boot_import_wallet_inline,
        EN.boot_import_wallets_inline,
    );
    let keys = count(keys, EN.boot_import_key, EN.boot_import_keys);
    let files = count(files, EN.boot_import_file, EN.boot_import_files_inline);
    let mut said = Text::fill(
        EN.boot_import_imported,
        &[wallets.as_str(), keys.as_str(), files.as_str()],
    );
    if failed > 0 {
        let n = Text::fill(EN.boot_import_n_not_read, &[&failed.to_string()]);
        said = Text::of(&format!("{} · {}", said.as_str(), n.as_str()));
        if let Some(why) = why {
            let why = faraday_boot_import::short_words(why, &EN);
            said = Text::of(&format!("{} · {}", said.as_str(), why.as_str()));
        }
    }
    if !renamed.is_empty() {
        let names: Vec<&str> = renamed.iter().map(|n| n.as_str()).collect();
        said = Text::fill(EN.boot_import_kept_as, &[said.as_str(), &names.join(", ")]);
    }
    said
}

/// The offered press: the one gate decides (04 V11).
pub(crate) fn gate(state: &State, view: &View<'_>, press: FilesPress) -> Offered<Press> {
    let press = Press::Files(press);
    offer::<Press, Files>(state, &Msg::Press(press.clone()), press, view)
}

/// What a file of this kind is called (`main`'s `kind_name`).
pub(crate) fn kind_name(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Psbt => EN.stick_kind_psbt,
        FileKind::Wallet => EN.kind_name_wallet_descriptor,
        FileKind::SecretWallet => EN.kind_name_secret_wallet,
        FileKind::Transaction => EN.kind_name_finished,
        FileKind::Sheet => EN.kind_name_print_sheet,
        FileKind::Message => EN.kind_name_signed_message,
        FileKind::Key => EN.kind_name_account_xpub,
        FileKind::KeyWithSecret => EN.kind_name_secret_key,
        FileKind::Words => EN.kind_name_seed_words,
        FileKind::Share => EN.kind_name_split_share,
        FileKind::Vault => EN.kind_name_vault_locked,
        FileKind::Entries => EN.kind_name_vault_entries,
        FileKind::Kdbx => EN.kind_name_keepass_database,
        FileKind::KdbxOther => EN.kind_name_keepass_file,
        FileKind::Pdf => EN.kind_name_pdf_to_print,
        FileKind::EfiImage => EN.kind_name_efi_image,
        FileKind::SeedPart => EN.kind_name_seed_part,
        FileKind::KeyLine => EN.kind_name_key_line,
        FileKind::Text => EN.kind_name_text,
        FileKind::Gpg => EN.kind_name_gpg,
        FileKind::CoreWallet => EN.kind_name_sqlite,
        FileKind::KruxCode => EN.kind_name_krux_code,
        FileKind::Other => EN.kind_name_file,
    }
}

/// The one button of an Inbox file's row (`crate::offers::button`), its press as `sends` gives it
/// from what the gate answers; none for any other file.
fn button<'s, P>(
    state: &State,
    view: &View<'_>,
    file: FileId,
    sends: impl Fn(Offered<Press>) -> Offered<P>,
) -> Option<ButtonModel<'s, P>> {
    let file = view.session.inbox().iter().find(|f| f.id == file)?;
    let offer = crate::offers::button(view, file, state.menus.spend.as_ref())?;
    let style = match offer {
        crate::Offer::Sign(_) | crate::Offer::AddSignatures(_) => Style::Tonal,
        _ => Style::Filled,
    };
    let label = Shown::made(crate::offers::label(offer, 0));
    let offered = gate(state, view, FilesPress::Offer(offer));
    Some(ButtonModel::new(label, style, sends(offered)))
}

/// A file's row: its name, `line` (what it is), `tag` (where it stands, or who may read it) and
/// its one button; a press on the rest of it opens its menu, as its ⋮ does.
fn file_row<'s>(
    state: &State,
    view: &View<'s>,
    file: &FileView,
    (line, tag): (Text, (&'static str, Role)),
) -> MoreRow<'s, Press> {
    let menu = FilesPress::Menu(file.id);
    let mut row = RowModel::pick(
        Shown::made(file.name.clone()),
        Shown::made(line),
        gate(state, view, menu.clone()),
    );
    row.trailing = Some((Shown::plain(tag.0), tag.1.paint()));
    MoreRow {
        row,
        button: button(state, view, file.id, |offered| offered),
        more: Some((Press::Files(menu), Shown::plain(EN.tip_more))),
    }
}

/// What `present` works out for the page the frame's navigation shows.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    match page {
        Page::Files => {
            // In Faraday, the page's own pane (F328): the Found panel, then the files Faraday
            // holds.
            let mut faraday = Vec::new();
            let found = crate::panel::rows(view);
            // On the small panel with a stick in, the files come first and the summary follows
            // them (`main`'s fix that the summary sat ahead of the file rows); elsewhere the
            // summary leads.
            let stick_in = view.facts.stick_in();
            let summary_last = stick_in && faraday_present::compact_window(view);
            let mut summary = None;
            if !found.is_empty() {
                let section = Section {
                    label: Some(Shown::plain(EN.inbox_panel_found)),
                    body: Section_::Tiles(
                        found
                            .into_iter()
                            .map(|row| Face {
                                mark: Mark::Beside(Icon::File.into()),
                                name: Shown::made(row.name),
                                line: Shown::made(row.line),
                                warn: false,
                                tags: Vec::new(),
                                offered: match row.offer {
                                    Some(offer) => gate(state, view, FilesPress::Found(offer)),
                                    None => Offered::No,
                                },
                            })
                            .collect(),
                    ),
                };
                if summary_last {
                    summary = Some(section);
                } else {
                    faraday.push(section);
                }
            }
            // What Faraday holds besides files, in `main`'s order after the Inbox summary: a row
            // for each open vault, then the settings where a choice differs from the boot stick's,
            // with no stick in: with one in, the visit's In Faraday card draws the row, with its tick.
            vault_rows(state, view, &mut faraday);
            if !stick_in {
                settings_row(view, &mut faraday);
            }
            // The stick visit's two cards (F328): In Faraday with a stick in or attached, so
            // each file has its tick for the stick beside its ⋮, and On the stick always: its
            // files, or that it cannot be read, or that none is in.
            let mut visit = <faraday_stick_visit::StickVisit as Present>::present(
                &state.stick_visit,
                view,
                show,
            );
            visit.fill_buttons(|id| {
                let first = faraday_stick_visit::Press::FileFirst(id);
                button(state, view, id, |offered| offered.sends(first.clone()))
            });
            let (in_faraday, on_the_stick) = visit.into_cards();
            let card = |content| Section {
                label: None,
                body: Section_::Child(Child::new(content, Press::StickVisit)),
            };
            if stick_in {
                faraday.push(card(in_faraday));
                faraday.extend(summary);
            } else {
                in_faraday_lists(state, view, &mut faraday);
            }
            // While the boot import's list is up it stands in On the stick's place (F328 point
            // 1), its presses the import's; its passphrase and picture steps are sheets (`over`).
            let import = import_list(state, view, show);
            let this_session = import.is_some();
            let stick = match import {
                Some(list) => Section {
                    label: None,
                    body: Section_::Child(Child::new(list.into_content(), Press::BootImport)),
                },
                None => card(on_the_stick),
            };
            files_page(state, view, show, faraday, vec![stick], this_session)
        }
    }
}

/// A row for each open vault (`main`'s `vault_row`): its name, whether it holds changes a seal
/// would write, and a press that opens its contents in Vaults, the vault owner's View contents on
/// the file it was opened from. A vault whose file has left the lists has no press: the vault
/// owner finds a vault by its file.
fn vault_rows<'s>(state: &State, view: &View<'s>, faraday: &mut Vec<Section<'s, Press>>) {
    let session = view.session;
    let rows: Vec<Face<'s, Press>> = view
        .vaults
        .open_names()
        .iter()
        .zip(view.vaults.open_sources())
        .enumerate()
        .map(|(i, (name, source))| {
            let listed = session
                .inbox()
                .iter()
                .chain(session.outbox())
                .any(|f| f.id == *source);
            let changed = view.vaults.standings().get(i).is_some_and(|s| s.changed);
            Face {
                mark: Mark::Beside(Icon::Vault.into()),
                name: Shown::made(name.clone()),
                line: Shown::plain(EN.vault_open_button),
                warn: false,
                tags: if changed {
                    vec![Shown::plain(EN.vault_not_sealed)]
                } else {
                    Vec::new()
                },
                offered: if listed {
                    gate(state, view, FilesPress::Vault(*source))
                } else {
                    Offered::No
                },
            }
        })
        .collect();
    if !rows.is_empty() {
        faraday.push(Section {
            label: None,
            body: Section_::Tiles(rows),
        });
    }
}

/// The settings, which are not an Outbox file: a row only once a choice differs from what the
/// boot stick holds (`main`'s fix that the row showed at the default settings). It is drawn here
/// only with no stick in; the stick visit's In Faraday card draws it, with its tick, while one is
/// in, and the write to a stick is the visit's, so the row has no press here.
fn settings_row<'s>(view: &View<'s>, faraday: &mut Vec<Section<'s, Press>>) {
    if !view.settings.differs_from_stick {
        return;
    }
    faraday.push(Section {
        label: None,
        body: Section_::Tiles(vec![Face {
            mark: Mark::Beside(Icon::Settings.into()),
            name: Shown::plain(faraday_stick_visit::SETTINGS_FILE),
            line: Shown::plain(EN.visit_settings),
            warn: false,
            tags: vec![Shown::plain(EN.visit_public)],
            offered: Offered::No,
        }]),
    });
}

/// The boot import's list, while it stands in On the stick's place: up, and at its list step.
fn import_list<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<faraday_boot_import::Model<'s>> {
    state
        .boot_import
        .tile_up()
        .then(|| {
            <faraday_boot_import::BootImport as Present>::present(&state.boot_import, view, show)
        })
        .filter(|m| m.step() == faraday_boot_import::Step::List)
}

/// In Faraday without a stick: the Outbox "For the stick" and the Inbox "From the stick" (a card's
/// say "card or stick"), each
/// file with its menu, or the line that Faraday holds none.
fn in_faraday_lists<'s>(state: &State, view: &View<'s>, faraday: &mut Vec<Section<'s, Press>>) {
    let medium = Words::of(&EN, view.facts.medium);
    let outbox = view.session.outbox().iter().map(|f| {
        let says = file_says::outbox(view, &EN, f, kind_name(f.kind));
        file_row(state, view, f, (says.line, says.tag))
    });
    let inbox = view.session.inbox().iter().map(|f| {
        let (line, tag) = file_says::inbox(view, &EN, f, kind_name(f.kind));
        file_row(state, view, f, (Text::of(line), tag))
    });
    let lists: [(_, Vec<_>); 2] = [
        (medium.for_the_cap(), outbox.collect()),
        (medium.from_the_cap(), inbox.collect()),
    ];
    let before = faraday.len();
    for (label, rows) in lists {
        if rows.is_empty() {
            continue;
        }
        let head = text!("{} · {}", label, rows.len());
        faraday.push(Section {
            label: Some(Shown::made(head)),
            body: Section_::Block(Content(vec![Block::MoreRows(rows)])),
        });
    }
    if faraday.len() == before {
        faraday.push(Section {
            label: None,
            body: Section_::Block(Content(vec![Block::Empty(EmptyModel {
                line: Shown::plain(EN.files_area_nothing),
                ways: Vec::new(),
            })])),
        });
    }
}

/// What the page says across both panes when the medium Faraday started from is not known
/// (`docs/STICK-IDENTITY.md` §5.2): two sticks of this build are in, or the one it started from
/// was not found. Said whether or not a stick is listed, and on both tabs of one column.
fn boot_line(view: &View<'_>) -> Option<Shown<'static>> {
    match view.facts.sticks.boot_medium {
        Some(BootMedium::Two) => Some(Shown::plain(EN.files_boot_two)),
        Some(BootMedium::NotFound) => Some(Shown::plain(EN.files_boot_not_found)),
        Some(BootMedium::Known) | None => None,
    }
}

/// The Files page: In Faraday in the session pane's Files mode and On the stick as the menu
/// pane's sections, placed by the pane container side by side, or by the menu page template under
/// their tabs on one column, the one the area keeps shown.
fn files_page<'s>(
    state: &State,
    view: &View<'s>,
    show: &Show<'s>,
    faraday: Vec<Section<'s, Press>>,
    stick: Vec<Section<'s, Press>>,
    this_session: bool,
) -> Body<'s> {
    let files = FilesPane {
        sections: faraday,
        // In Faraday reads "This session" while the boot import's list stands in On the stick's
        // place (F328 point 1); over the stick's own card, at the import's sheets, it is In
        // Faraday again.
        tab: (
            Shown::plain(if this_session {
                EN.home_box_heading
            } else {
                EN.visit_in_faraday
            }),
            Press::Files(FilesPress::Tab(false)),
        ),
        tile_tab: (
            Shown::made(faraday_stick_visit::on_the_stick(
                &state.stick_visit,
                view,
                show,
            )),
            Press::Files(FilesPress::Tab(true)),
        ),
        tile_shown: state.stick_tab,
        scroll: OWN_SCROLL,
    };
    Body::Files(Box::new(Model {
        page: MenuPageModel::new(SCROLL, usize::MAX, stick, panes())
            .with_files(files)
            .with_line(boot_line(view)),
    }))
}

/// The page's anchor.
#[must_use]
pub fn anchor(page: Page) -> Anchor {
    match page {
        Page::Files => crate::ANCHORS[0],
    }
}

/// The sheets over the page, each with its anchor, the lowest first: the file menu, the Rename
/// popup or the Details sheet, whichever is up; the stick visit's sheet; the boot import's
/// passphrase or picture step; Delete files or Zeroing.
pub fn over<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    let mut sheets: Vec<(Anchor, Over<'s>)> = sheets::sheet(state, view)
        .map(|dialog| (crate::ANCHORS[1], Over::File(dialog)))
        .into_iter()
        .collect();
    // A wallet made of a seed or an account key, from its row of the Found panel.
    if let Some(p) = &state.menus.potential {
        let dialog = crate::potential_sheet::sheet(state, p, view);
        let pass = p
            .takes
            .map(|_| p.pass.read(faraday_pass_field::Which::First, true, view));
        sheets.push((crate::ANCHORS[4], Over::Potential(Box::new(dialog), pass)));
    }
    // The stick visit's sheet, at its own anchor (Taken, NameTaken, WriteOut, Pull, a file's
    // menu).
    if let Some((anchor, dialog)) = faraday_stick_visit::sheet(&state.stick_visit, view, show) {
        sheets.push((anchor, Over::Visit(dialog)));
    }
    // The boot import's passphrase or picture step: its sheet, over the page shown (F328 point
    // 5).
    if state.boot_import.open() {
        let model =
            <faraday_boot_import::BootImport as Present>::present(&state.boot_import, view, show);
        if model.is_sheet() {
            let anchor = match model.step() {
                faraday_boot_import::Step::TextSeed => faraday_boot_import::ANCHORS[1],
                faraday_boot_import::Step::List | faraday_boot_import::Step::Vault => {
                    faraday_boot_import::ANCHORS[0]
                }
            };
            sheets.push((anchor, Over::Import(model)));
        }
    }
    // A wallet the Inbox's loader held back: the wallet confirmation sheet (DESIGN §4), its hold
    // and Cancel the loader's, over the rest until it is answered.
    if let Some(sheet) = state.loader.sheet() {
        let dialog = faraday_present::confirm::dialog_ticked(
            sheet,
            &EN,
            gate(state, view, FilesPress::WalletHold),
            Press::Files(FilesPress::WalletCancel),
            Some((state.loader.sheet_ticks(), |i: usize| {
                gate(
                    state,
                    view,
                    FilesPress::WalletTick(u8::try_from(i).unwrap_or(u8::MAX)),
                )
            })),
        );
        sheets.push((crate::ANCHORS[2], Over::File(dialog)));
    }
    // A Coldcard export of two accounts the loader holds: the account sheet, its choices and
    // Cancel the loader's, once no wallet waits for its confirmation sheet.
    if let Some(ask) = state.loader.account_sheet() {
        let single = FilesPress::Account(faraday_present::account::Account::SingleSig);
        let enabled = matches!(gate(state, view, single), Offered::Yes(_));
        let dialog = faraday_present::account::dialog(
            ask,
            &EN,
            (|a| Press::Files(FilesPress::Account(a)), enabled),
            Press::Files(FilesPress::AccountCancel),
        );
        sheets.push((crate::ANCHORS[3], Over::File(dialog)));
    }
    // Delete files and Zeroing: the sheet of the child, over the page.
    if state.zeroing.busy() {
        sheets.push((
            faraday_zeroing::ANCHORS[0],
            Over::Zeroing(<faraday_zeroing::Zeroing as Present>::present(
                &state.zeroing,
                view,
                show,
            )),
        ));
    }
    sheets
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            // The Files page is the area's own menu page, no feature's.
            Body::Files(m) => Aids::of_no_page(&m.page),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            // A file's and a stick visit's dialogs are no feature's page.
            Over::File(dialog) => Aids::of_no_page(dialog),
            Over::Potential(dialog, pass) => {
                let mut aids = Aids::of_no_page(dialog.as_ref());
                if let Some(pass) = pass {
                    let press = Press::Files(FilesPress::UseFaraday);
                    aids.pass_chip(pass, Offered::Yes(press), show);
                }
                aids
            }
            Over::Visit(dialog) => Aids::of_no_page(dialog),
            Over::Import(model) => {
                <faraday_boot_import::BootImport as faraday_present::Present>::aids(
                    model, view, show,
                )
                .lifted(Press::BootImport)
            }
            Over::Zeroing(model) => {
                <faraday_zeroing::Zeroing as faraday_present::Present>::aids(model, view, show)
                    .lifted(Press::Zeroing)
            }
        }
    }
}
