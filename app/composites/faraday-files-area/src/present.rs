use faraday_kernel::session::{FileKind, FileView};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::{Icon, Offered, Shown};
use faraday_port::values::Anchor;
use faraday_present::{Present, offer};
use faraday_strings::EN;
use faraday_templates::menu_page::{Body as Section_, Face, Mark, MenuPageModel, Section};
use faraday_text::Text;

use crate::sheets;
use crate::{Body, Files, FilesPress, Model, Msg, Over, Page, Press, Refusal, SCROLL, State};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::KeyPending => Line::Fixed(EN.files_area_key_pending),
            Refusal::Gone => Line::Fixed(EN.wallet_no_such_file),
            Refusal::NotRemoved(why) | Refusal::NotKept(why) => Line::Filled(why.clone()),
            Refusal::StickVisit(r) => r.words(show),
            Refusal::ImportListing => Line::Fixed(EN.stick_visit_import_listing),
            Refusal::BootImport(r) => r.words(show),
            Refusal::Zeroing(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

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

/// A file's row: its name, what it is, and a tag where it is held as a secret; a press opens its
/// menu.
fn face<'s>(state: &State, view: &View<'s>, file: &FileView) -> Face<'s, Press> {
    Face {
        mark: Mark::Beside(Icon::File.into()),
        name: Shown::made(Text::of(file.name.as_str())),
        line: Shown::plain(kind_name(file.kind)),
        warn: file.secret,
        tags: if file.secret {
            vec![Shown::plain(EN.visit_inbox_tag_secret)]
        } else {
            Vec::new()
        },
        offered: gate(state, view, FilesPress::Menu(file.id)),
    }
}

/// What `present` works out for the page the frame's navigation shows.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, _show: &Show<'s>) -> Body<'s> {
    match page {
        Page::Files => {
            let mut sections = Vec::new();
            let found = crate::panel::rows(view);
            if !found.is_empty() {
                sections.push(Section {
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
                                offered: gate(state, view, FilesPress::Found(row.offer)),
                            })
                            .collect(),
                    ),
                });
            }
            let lists = [
                (EN.medium_for_the_stick, view.session.outbox()),
                (EN.medium_from_the_stick, view.session.inbox()),
            ];
            for (label, files) in lists {
                if files.is_empty() {
                    continue;
                }
                sections.push(Section {
                    label: Some(Shown::plain(label)),
                    body: Section_::Tiles(files.iter().map(|f| face(state, view, f)).collect()),
                });
            }
            if sections.is_empty() {
                sections.push(Section {
                    label: None,
                    body: Section_::Tiles(vec![Face {
                        mark: Mark::None,
                        name: Shown::plain(EN.files_area_nothing),
                        line: Shown::plain(""),
                        warn: false,
                        tags: Vec::new(),
                        offered: Offered::No,
                    }]),
                });
            }
            // Delete files, of the stick the visit shows.
            if let Some(stick) = view.facts.sticks.listed.get(state.stick_visit.shown()) {
                sections.push(Section {
                    label: None,
                    body: Section_::Tiles(vec![Face {
                        mark: Mark::Beside(Icon::File.into()),
                        name: Shown::plain(EN.visit_delete_files),
                        line: Shown::made(stick.label.clone()),
                        warn: false,
                        tags: Vec::new(),
                        offered: gate(state, view, FilesPress::DeleteFiles(stick.id.clone())),
                    }]),
                });
            }
            Body::Files(Box::new(Model {
                page: MenuPageModel {
                    scroll: SCROLL,
                    row: None,
                    most_columns: usize::MAX,
                    fixed_columns: None,
                    bar_still: false,
                    panes: None,
                    sections,
                    above: None,
                    results: None,
                    details: None,
                    on_placed: None,
                    glide: None,
                    tile_scroll: None,
                    own: None,
                },
            }))
        }
    }
}

/// The page's anchor.
#[must_use]
pub fn anchor(page: Page) -> Anchor {
    match page {
        Page::Files => crate::ANCHORS[0],
    }
}

/// The sheets over the page, each with its anchor, the lowest first: the file menu, the Rename
/// popup or the Details sheet, whichever is up.
pub fn over<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    let mut sheets: Vec<(Anchor, Over<'s>)> = sheets::sheet(state, view)
        .map(|dialog| (crate::ANCHORS[1], Over::File(dialog)))
        .into_iter()
        .collect();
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
