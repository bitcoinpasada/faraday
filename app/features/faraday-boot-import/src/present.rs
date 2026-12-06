use faraday_kernel::feature::UnlockWhy;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, RowModel, Shown, Style};
use faraday_pass_field::Which;
use faraday_port::Text;
use faraday_port::values::Medium;
use faraday_present::{Present, offer, pass_model};
use faraday_strings::Strings;
use faraday_vault::file::Error as FileError;
use faraday_vault::kdbx::Error as Kdbx;
use faraday_vault::kdbx::Unsupported;

use crate::kind::{Kind, size_text, stick_kind};
use crate::state::{Import, Said, Staged, StagedFile, Why};
use crate::{BootImport, Model, Msg, Press, Refusal, State, Step};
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

/// What a noun mid-sentence is where the sentence is about the medium that holds the files:
/// "stick", "card or stick".
fn noun_in(s: &Strings, card: bool) -> &'static str {
    if card {
        s.medium_card_or_stick_inline
    } else {
        s.medium_stick_inline
    }
}

/// An amount of memory, MiB.
fn mib_text(mib: u32, s: &Strings) -> Text {
    if mib >= 1024 {
        let n = if mib.is_multiple_of(1024) {
            (mib / 1024).to_string()
        } else {
            // One decimal, rounded.
            let tenths = (u64::from(mib) * 10 + 512) / 1024;
            format!("{}.{}", tenths / 10, tenths % 10)
        };
        Text::fill(s.vaults_gib, &[n.as_str()])
    } else {
        Text::fill(s.vaults_mib, &[mib.to_string().as_str()])
    }
}

/// The reason `e` gives, in a few words, for the screen.
fn error_text(e: &FileError, s: &Strings) -> Text {
    match e {
        FileError::Kdbx(k) => kdbx_text(k, s),
        FileError::Xml(_) => Text::of(s.vault_error_contents),
        FileError::Unwritable(_) => Text::of(s.vault_error_unwritable),
        FileError::ReadOnly => Text::of(s.vault_error_read_only),
        FileError::Full { .. } => Text::of(s.vault_error_full),
        FileError::Memory(mib) => Text::fill(s.vault_error_memory, &[&Text::num(u64::from(*mib))]),
    }
}

/// [`error_text`] for an open that stopped, saying the numbers a person can act on: the memory a
/// vault needs against what is free, where the computer says (`stopped_text`).
fn stopped_text(e: &FileError, free: Option<u32>, s: &Strings) -> Text {
    match (e, free) {
        (FileError::Memory(need), Some(free)) => Text::fill(
            s.vaults_needs_this_computer,
            &[&mib_text(*need, s), &mib_text(free, s)],
        ),
        _ => error_text(e, s),
    }
}

fn kdbx_text(k: &Kdbx, s: &Strings) -> Text {
    match k {
        Kdbx::NotKdbx => Text::of(s.vault_error_not_kdbx),
        Kdbx::Older { .. } => Text::of(s.vault_error_older),
        Kdbx::Newer { major, minor } => Text::fill(
            s.vault_error_newer,
            &[&Text::formatted(format_args!("{major}.{minor}"))],
        ),
        Kdbx::UnknownField(n) => {
            Text::fill(s.vault_error_unknown_field, &[&Text::num(u64::from(*n))])
        }
        Kdbx::Unsupported(u) => Text::of(unsupported_text(*u, s)),
        Kdbx::Cost => Text::of(s.vault_error_cost),
        Kdbx::Memory(mib) => Text::fill(s.vault_error_memory, &[&Text::num(u64::from(*mib))]),
        Kdbx::Passphrase => Text::of(s.vault_error_wrong),
        Kdbx::EmptyPassphrase => Text::of(s.vault_error_empty_passphrase),
        Kdbx::Damaged => Text::of(s.vault_error_damaged),
        Kdbx::TooLarge => Text::of(s.vault_error_too_large),
        Kdbx::Full(_) => Text::of(s.vault_error_full),
        Kdbx::ReadBack => Text::of(s.vault_error_read_back),
    }
}

fn unsupported_text(u: Unsupported, s: &Strings) -> &'static str {
    match u {
        Unsupported::Twofish => s.vault_error_twofish,
        Unsupported::OtherCipher => s.vault_error_other_cipher,
        Unsupported::AesKdf => s.vault_error_aes_kdf,
        Unsupported::OtherKdf => s.vault_error_other_kdf,
        Unsupported::Compression => s.vault_error_compression,
        Unsupported::Salsa20 => s.vault_error_salsa20,
        Unsupported::OtherInnerStream => s.vault_error_other_inner,
    }
}

/// What a vault the Files area brought says when its unlock stopped, with the noun of the medium
/// the machine started from (`main`'s `unlock_error`).
fn unlock_words(why: &UnlockWhy, card: bool, s: &Strings) -> Text {
    match why {
        UnlockWhy::RemoveFirst => Text::fill(s.vaults_remove_to_unlock, &[noun(s, card)]),
        UnlockWhy::TypeThePassphrase => Text::of(s.vaults_type_the_passphrase),
        UnlockWhy::VaultGone => Text::of(s.vault_gone),
        UnlockWhy::KeyGone(name) => faraday_keys::parts::key_file_gone_line(name.as_str(), s),
        UnlockWhy::KeyFile(fault, name) => {
            faraday_keys::parts::key_file_line(*fault, name.as_str(), s)
        }
        UnlockWhy::Memory { need, free } => Text::fill(
            s.vaults_needs_this_computer,
            &[&mib_text(*need, s), &mib_text(*free, s)],
        ),
        UnlockWhy::MemoryUnknown { memory } => Text::fill(
            s.vaults_memory_unknown_unlock,
            &[&mib_text(LIGHT_MIB, s), &mib_text(*memory, s)],
        ),
        UnlockWhy::AlreadyOpen { label, file } => {
            Text::fill(s.vault_already_open, &[label.as_str(), file.as_str()])
        }
        UnlockWhy::Stopped(e, free) => stopped_text(e, *free, s),
    }
}

/// What a vault of up to this size opens in without a check of the memory free (`need::LIGHT_MIB`).
const LIGHT_MIB: u32 = 64;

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
        Short::Needs { need, free } => Text::fill(
            s.vaults_needs_this_computer,
            &[mib_text(*need, s).as_str(), mib_text(*free, s).as_str()],
        ),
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
/// leaving out what there is none of; after, "3 of 7 files read".
fn count_line(import: &Import, s: &Strings) -> Text {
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
        return Text::fill(
            s.boot_import_files_read,
            &[&(asked - reading).to_string(), &asked.to_string()],
        );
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
    if parts.is_empty() {
        Text::of(s.boot_import_no_files)
    } else {
        Text::fill(s.boot_import_by_names, &[&parts.join(" · ")])
    }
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
            blocks.push(Block::Buttons(vec![
                button(state, view, s.text_seed_leave, Style::Tonal, Press::Leave),
                button(state, view, s.text_seed_load, Style::Tonal, Press::Load),
            ]));
            return Model {
                step: Step::TextSeed,
                content: Content(blocks),
            };
        }
        let Some(import) = state.import.as_ref() else {
            return Model {
                step: Step::List,
                content: Content(blocks),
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
                    state.pass.read(Which::First, true, view.mode.practice),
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
            blocks.push(Block::Buttons(vec![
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
            ]));
            return Model {
                step: Step::Vault,
                content: Content(blocks),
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
        blocks.push(Block::Heading(Shown::made(count_line(import, s))));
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
        blocks.push(Block::Rows(rows));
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
        }
    }
}
