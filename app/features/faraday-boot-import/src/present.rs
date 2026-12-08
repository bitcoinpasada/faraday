use faraday_kernel::feature::UnlockWhy;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, Close, Offered, RowModel, Shown, Style,
};
use faraday_pass_field::Which;
use faraday_port::Text;
use faraday_port::values::Medium;
use faraday_present::{Present, offer, pass_model};
use faraday_strings::Strings;

use crate::kind::{Kind, size_text, stick_kind};
use crate::state::{Import, Said, Staged, StagedFile, Why};
use crate::{ANCHORS, BootImport, Model, Msg, Press, Refusal, State, Step};
use crate::{Declined, Short};

/// What the medium the machine started from is called where a sentence says it.
fn noun(s: &Strings, card: bool) -> &'static str {
    if card {
        s.medium_started_from_sd_card
    } else {
        s.medium_stick_inline
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::StickOut(card) => {
                Line::Filled(Text::fill(s.boot_import_put_back, &[noun(s, *card)]))
            }
            Refusal::NotClean => Line::Fixed(s.boot_import_not_clean),
            Refusal::Asked => Line::Fixed(s.boot_import_being_imported),
            Refusal::Listing => Line::Fixed(s.boot_import_listing_changed),
            Refusal::NothingTicked => Line::Fixed(s.boot_import_nothing_ticked),
            Refusal::NotKind(size) => Line::Filled(Text::fill(
                s.boot_import_not_a_kind,
                &[size_text(*size, s).as_str()],
            )),
            Refusal::NoVault => Line::Fixed(s.boot_import_no_vault),
            Refusal::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            Refusal::PullStick(card) => {
                Line::Filled(Text::fill(s.boot_import_pull_medium, &[noun(s, *card)]))
            }
            Refusal::Eye => Line::Fixed(s.vault_show_passphrases),
        }
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, BootImport>(state, &Msg::Press(press.clone()), press, view)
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

/// A step drawn as a dialog over the page: its blocks, its buttons at the foot, and the way out
/// Back and Escape take. A press beside it does nothing: a typed passphrase is not dropped by a
/// stray tap.
fn dialog<'s>(
    body: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
    out: Press,
    scroll: faraday_port::values::Anchor,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(foot),
            beside: None,
            close: Close::Press(out),
            scroll,
        },
        want: 0.0,
    }
}

/// What a noun mid-sentence is where the sentence is about the medium that holds the files:
/// "stick", "card or stick".
fn noun_in(s: &Strings, card: bool) -> &'static str {
    if card {
        s.medium_card_or_stick_inline
    } else {
        s.medium_stick_inline
    }
}

/// What a vault the Files area brought says when its unlock stopped, with the noun of the medium
/// the machine started from (`main`'s `unlock_error`): the vault pages' one wording.
fn unlock_words(why: &UnlockWhy, card: bool, s: &Strings) -> Text {
    faraday_present::unlock_why(why, noun(s, card), s)
}

/// What a kind of file is called.
fn kind_name(kind: Kind, s: &Strings) -> &'static str {
    match kind {
        Kind::Psbt => s.stick_kind_psbt,
        Kind::Text => s.stick_kind_text,
        Kind::Transaction => s.stick_kind_transaction,
        Kind::Sheet => s.stick_kind_print_sheet,
        Kind::Vault => s.stick_kind_vault,
        Kind::Efi => s.stick_kind_efi_image,
        Kind::Qr => s.stick_kind_qr_codes,
        Kind::File => s.stick_kind_file,
    }
}

/// What a file read is called, by what it holds.
fn contents_name(kind: FileKind, s: &Strings) -> &'static str {
    match kind {
        FileKind::Psbt => s.stick_kind_psbt,
        FileKind::Wallet => s.kind_name_wallet_descriptor,
        FileKind::SecretWallet => s.kind_name_secret_wallet,
        FileKind::Transaction => s.kind_name_finished,
        FileKind::Sheet => s.kind_name_print_sheet,
        FileKind::Message => s.kind_name_signed_message,
        FileKind::Key => s.kind_name_account_xpub,
        FileKind::KeyWithSecret => s.kind_name_secret_key,
        FileKind::Words => s.kind_name_seed_words,
        FileKind::Share => s.kind_name_split_share,
        FileKind::Vault => s.kind_name_vault_locked,
        FileKind::Entries => s.kind_name_vault_entries,
        FileKind::Kdbx => s.kind_name_keepass_database,
        FileKind::KdbxOther => s.kind_name_keepass_file,
        FileKind::Pdf => s.kind_name_pdf_to_print,
        FileKind::EfiImage => s.kind_name_efi_image,
        FileKind::SeedPart => s.kind_name_seed_part,
        FileKind::KeyLine => s.kind_name_key_line,
        FileKind::Text => s.kind_name_text,
        FileKind::Gpg => s.kind_name_gpg,
        FileKind::CoreWallet => s.kind_name_sqlite,
        FileKind::KruxCode => s.kind_name_krux_code,
        FileKind::Other => s.kind_name_file,
    }
}

/// What a file is, by its name alone.
fn by_name(file: &StagedFile, s: &Strings) -> &'static str {
    if file.vault {
        s.stick_kind_vault
    } else {
        stick_kind(&file.name).map_or("", |k| kind_name(k, s))
    }
}

/// What a file's row says of it.
/// What a vault file not read for memory needs, in `main`'s words: the list's line after "Not
/// read: " and the toast's last part.
pub fn short_words(short: &Short, s: &Strings) -> Text {
    match short {
        Short::Needs { need, free } => faraday_present::memory_short(s, *need, Some(*free)),
        Short::Unknown => Text::of(s.boot_import_memory_unknown),
    }
}

fn line(file: &StagedFile, s: &Strings, card: bool) -> Text {
    let size = size_text(file.size, s);
    match &file.state {
        Staged::Listed => Text::fill(s.boot_import_by_name, &[by_name(file, s), size.as_str()]),
        Staged::NotRead => Text::fill(s.boot_import_not_a_kind, &[size.as_str()]),
        Staged::Reading => Text::fill(s.boot_import_being_read, &[size.as_str()]),
        Staged::Failed(why) => {
            let why = match why {
                Why::Gone => Text::fill(s.boot_import_the_was, &[noun(s, card)]),
                Why::Failed(_) => Text::of(s.boot_import_read_failed),
                Why::Memory { need, free } => short_words(
                    &Short::Needs {
                        need: *need,
                        free: *free,
                    },
                    s,
                ),
                Why::MemoryUnknown => short_words(&Short::Unknown, s),
            };
            Text::fill(s.boot_import_not_read, &[why.as_str()])
        }
        Staged::Vault => Text::fill(s.boot_import_vault_n, &[size.as_str()]),
        Staged::Read(kind) => Text::of(&format!("{} · {}", contents_name(*kind, s), size.as_str())),
        Staged::Codes(said) => match said {
            Said::NoCode => Text::of(s.boot_import_no_qr_code),
            Said::NotRead => Text::of(s.boot_import_codes_not_a_seed),
            Said::Asked { .. } => Text::of(s.boot_import_its_codes),
            Said::Seeds { codes, words } => {
                let kinds = vec![s.kind_name_seed_words; *words].join(", ");
                let n = u64::try_from(*codes).unwrap_or(u64::MAX);
                Text::fill(
                    s.boot_import_qr,
                    &[
                        &n.to_string(),
                        if *codes == 1 {
                            s.boot_import_code
                        } else {
                            s.boot_import_codes
                        },
                        &kinds,
                    ],
                )
            }
        },
    }
}

/// The list's one line: before Import, "1 vault · 2 PSBTs · 4 other files, by their names",
/// leaving out what there is none of; after, "3 of 7 files read". None where nothing is
/// listed: the list's empty state says so.
fn count_line(import: &Import, s: &Strings) -> Option<Text> {
    if import.asked {
        let asked = import
            .files
            .iter()
            .filter(|f| !matches!(f.state, Staged::Listed | Staged::NotRead))
            .count();
        let reading = import
            .files
            .iter()
            .filter(|f| f.state == Staged::Reading)
            .count();
        return Some(Text::fill(
            s.boot_import_files_read,
            &[&(asked - reading).to_string(), &asked.to_string()],
        ));
    }
    let (mut vaults, mut psbts, mut other) = (0usize, 0usize, 0usize);
    for f in import.files.iter().filter(|f| f.state == Staged::Listed) {
        if f.vault {
            vaults += 1;
        } else if stick_kind(&f.name) == Some(Kind::Psbt) {
            psbts += 1;
        } else {
            other += 1;
        }
    }
    let part = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut parts = Vec::new();
    if vaults > 0 {
        parts.push(part(
            vaults,
            s.boot_import_vault_inline,
            s.boot_import_vaults,
        ));
    }
    if psbts > 0 {
        parts.push(part(psbts, s.boot_import_psbt, s.boot_import_psbts));
    }
    if other > 0 {
        parts.push(part(
            other,
            s.boot_import_other_file,
            s.boot_import_other_files,
        ));
    }
    (!parts.is_empty()).then(|| Text::fill(s.boot_import_by_names, &[&parts.join(" · ")]))
}

impl Present for BootImport {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let card = matches!(view.facts.medium, Medium::SdCard);
        let mut blocks: Vec<Block<'s, Press>> = Vec::new();
        if let Some(ask) = state.asks.first() {
            blocks.push(Block::Headline(Shown::made(Text::fill(
                s.text_seed_title,
                &[ask.name.as_str()],
            ))));
            let foot = vec![
                button(state, view, s.text_seed_leave, Style::Tonal, Press::Leave),
                button(state, view, s.text_seed_load, Style::Tonal, Press::Load),
            ];
            return Model {
                step: Step::TextSeed,
                content: Content(Vec::new()),
                sheet: Some(dialog(blocks, foot, Press::Leave, ANCHORS[1])),
            };
        }
        let Some(import) = state.import.as_ref() else {
            return Model {
                step: Step::List,
                content: Content(blocks),
                sheet: None,
            };
        };
        if let Some(vault) = state.offered() {
            let size = import
                .files
                .iter()
                .find(|f| f.name == *vault)
                .map_or_else(Text::default, |f| size_text(f.size, s));
            blocks.push(Block::Fact {
                label: Shown::plain(vault),
                value: Shown::made(Text::fill(s.boot_import_locked, &[size.as_str()])),
                mono: false,
            });
            if view.facts.may_load_keys() {
                blocks.push(Block::Pass(pass_model(
                    state.pass.read(Which::First, true, view),
                    Press::Pass,
                )));
            } else {
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    s.boot_import_pull_medium,
                    &[noun(s, card)],
                ))));
            }
            if import.trying {
                blocks.push(Block::Heading(Shown::plain(s.working_vault_open)));
            }
            let line = import.error.as_ref().and_then(|why| match why {
                Declined::Wrong => Some(Text::of(s.vault_error_wrong)),
                Declined::Refused(why) => Some(unlock_words(why, card, s)),
                // A try that ended with nothing to say shows no line (`not_unlocked` keeps none).
                Declined::Ended => None,
            });
            if let Some(line) = line {
                blocks.push(Block::Lost(CautionModel {
                    text: Shown::made(line),
                    size: CautionSize::Body,
                }));
            }
            let foot = vec![
                button(
                    state,
                    view,
                    s.boot_import_cancel,
                    Style::Outlined,
                    Press::Cancel,
                ),
                button(
                    state,
                    view,
                    s.boot_import_unlock,
                    Style::Filled,
                    Press::Submit,
                ),
            ];
            return Model {
                step: Step::Vault,
                content: Content(Vec::new()),
                sheet: Some(dialog(blocks, foot, Press::Cancel, ANCHORS[0])),
            };
        }
        let stick_in = view
            .facts
            .sticks
            .listed
            .iter()
            .any(|st| st.id == import.stick);
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.boot_import_read_source,
            &[import.label.as_str()],
        ))));
        if let Some(line) = count_line(import, s) {
            blocks.push(Block::Heading(Shown::made(line)));
        }
        let rows: Vec<RowModel<'s, Press>> = import
            .files
            .iter()
            // Once Import is pressed, the files it did not ask for are not listed.
            .filter(|f| !(import.asked && matches!(f.state, Staged::Listed | Staged::NotRead)))
            .map(|f| RowModel {
                headline: Shown::plain(&f.name),
                supporting: Shown::made(line(f, s, card)),
                trailing: None,
                offered: if import.enabled(f) {
                    gate(state, view, Press::Tick(f.id))
                } else {
                    Offered::No
                },
                chosen: import.asked || (import.enabled(f) && import.ticked(f)),
                whole: false,
                chevron: false,
            })
            .collect();
        // Unselect all while any is ticked, Select all once none is; none when no file can be ticked.
        if import.files.iter().any(|f| import.enabled(f)) {
            let any = import
                .files
                .iter()
                .any(|f| import.enabled(f) && import.ticked(f));
            let label = if any {
                s.visit_unselect_all
            } else {
                s.visit_select_all
            };
            blocks.push(Block::Buttons(vec![button(
                state,
                view,
                label,
                Style::Text,
                Press::All,
            )]));
        }
        blocks.push(Block::List {
            rows,
            empty: EmptyModel {
                line: Shown::plain(s.boot_import_no_files),
                ways: Vec::new(),
            },
        });
        if !import.asked {
            if stick_in {
                for line in [
                    s.boot_import_remove_when_in,
                    s.boot_import_key_loads_at_pull,
                ] {
                    blocks.push(Block::Heading(Shown::made(Text::fill(
                        line,
                        &[noun_in(s, card)],
                    ))));
                }
                if !view.facts.clean {
                    blocks.push(Block::Heading(Shown::plain(s.boot_import_not_clean)));
                }
            } else {
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    s.boot_import_put_back,
                    &[noun(s, card)],
                ))));
            }
            let go = if import.may_load_keys() {
                s.boot_import_import_keys
            } else {
                s.boot_import_import
            };
            blocks.push(Block::Buttons(vec![
                button(state, view, s.boot_import_later, Style::Text, Press::Later),
                button(state, view, go, Style::Filled, Press::Go),
            ]));
        }
        Model {
            step: Step::List,
            content: Content(blocks),
            sheet: None,
        }
    }
}
