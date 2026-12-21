use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Offered, Shown, Style};
use faraday_organisms::{Close, RowModel};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_present::{Present, button, offer};
use faraday_strings::{EN, Strings};

use crate::{CodeRow, MORE, Model, Msg, OFFERED, Press, PublicFile, PublicFiles, State};

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "public_files.Scroll",
    n: 0,
};

/// Why a press is refused.
#[derive(faraday_kernel::Public)]
pub enum Refusal {
    /// The press would make a secret a person could take away (A32).
    Practice,
    /// The wallet's key waits for its backup.
    NoAddress,
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::Practice => s.practice_refused,
            Refusal::NoAddress => s.silent_no_address,
        })
    }
}

impl Refused for Refusal {}

/// What a toast of this feature says.
#[derive(faraday_kernel::Public)]
pub enum Toast {
    /// The file is in the Outbox: its name, and the medium the device boots from.
    Waits(Text, faraday_port::values::Medium),
    /// The making refused, in the words it gave.
    Said(Text),
    /// The wallet has no file of the kind pressed.
    NoneMade,
    /// The Outbox made no PDF of the sheet named (its text held a secret, or made none).
    NoPdf(Text),
    /// The Outbox would not take a code's picture.
    NoPicture,
    /// The Outbox would not take the file named.
    NotPut(Text),
    /// No loaded key gives the silent payments wallet, so there is no scan key to write: the
    /// fingerprint of the key to load.
    NeedsKey(Fingerprint),
}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::Waits(name, medium) => Line::Filled(Text::fill(
                s.toast_out_waits,
                &[name, show.medium(*medium).for_the()],
            )),
            Toast::Said(said) => Line::Filled(said.clone()),
            Toast::NoneMade => Line::Fixed(s.public_files_none_made),
            Toast::NoPdf(name) => Line::Filled(Text::fill(s.public_made_no_pdf, &[name.as_str()])),
            Toast::NoPicture => Line::Fixed(s.krux_not_saved),
            Toast::NotPut(name) => {
                Line::Filled(Text::fill(s.public_files_not_put, &[name.as_str()]))
            }
            Toast::NeedsKey(fp) => Line::Filled(Text::fill(
                s.silent_descriptor_needs_key,
                &[faraday_keys::fp_text(*fp).as_str()],
            )),
        }
    }
}

/// A kind's row: what the file is, and who reads it.
fn words(what: PublicFile, s: &'static Strings) -> (&'static str, &'static str) {
    match what {
        PublicFile::Descriptor => (s.public_files_descriptor, s.public_files_any_wallet),
        PublicFile::WalletJson => (s.public_files_wallet, s.public_files_sparrow),
        PublicFile::MultisigConfig => (s.public_files_multisig, s.public_files_coldcard),
        PublicFile::BackupSheet => (s.public_files_backup, s.public_files_a_pdf),
        PublicFile::SplitShares => (s.public_files_split, s.public_files_split_each),
        PublicFile::Bsms => (s.public_files_bsms_descriptor, s.public_files_bip_129),
        PublicFile::CoreImport => (s.public_files_bitcoin, s.public_files_bitcoin_core),
        PublicFile::CoreBefore29 => (s.public_files_core_before_29, s.public_files_bitcoin_core),
        PublicFile::Electrum => (s.public_files_electrum, s.public_files_electrum_watch_only),
        PublicFile::Caravan => (s.public_files_caravan, s.public_files_caravan_unchained),
        PublicFile::SpecterDiy => (s.public_files_specter_diy, s.public_files_specter_diy_reads),
        PublicFile::Wasabi => (s.public_files_wasabi, s.public_files_wasabi_wallet),
        PublicFile::SpDescriptor => (s.public_files_sp_descriptor, s.public_files_sp_reads),
        // No rows: each is the PNG of its text's row.
        PublicFile::DescriptorQr | PublicFile::SpecterDiyQr => ("", ""),
    }
}

/// A row of the sheet: its file's press, and under it Show as QR and PNG where it has a code.
fn row<'s>(
    state: &'s State,
    view: &View<'s>,
    s: &'s Strings,
    (headline, supporting): (Shown<'s>, Shown<'s>),
    press: Press,
    code: Option<CodeRow>,
) -> Vec<Block<'s, Press>> {
    let gate =
        |press: Press| offer::<Press, PublicFiles>(state, &Msg::Press(press.clone()), press, view);
    let mut out = vec![Block::Rows(vec![RowModel::pick(
        headline,
        supporting,
        gate(press),
    )])];
    if let Some(of) = code {
        let button = |label, press: Press| {
            button::<Press, PublicFiles>(
                Shown::plain(label),
                Style::Text,
                (state, &Msg::Press(press.clone()), press),
                view,
            )
        };
        out.push(Block::Wrapped(vec![
            button(s.show_as_qr, Press::Show(of)),
            button(s.lightning_png, Press::Png(of)),
        ]));
    }
    out
}

impl Present for PublicFiles {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let Some(wallet) = state
            .open()
            .filter(|_| !state.quiet())
            .and_then(|id| view.session.wallet(id))
        else {
            return Model { sheet: None };
        };
        let s = show.strings();
        let held = crate::address_waits(wallet, view);
        let files = |kinds: &'static [PublicFile]| {
            kinds
                .iter()
                .filter(|&&what| crate::kind::offers(&wallet.policy, held, what))
                .flat_map(|&what| {
                    let (headline, supporting) = words(what, s);
                    let of = CodeRow::File(what);
                    row(
                        state,
                        view,
                        s,
                        (Shown::plain(headline), Shown::plain(supporting)),
                        Press::Make(what),
                        of.has_code(held).then_some(of),
                    )
                })
        };
        let keys = state
            .keys()
            .iter()
            .filter(|(fp, _)| crate::is_here(wallet, view.session.keys(), *fp))
            .flat_map(|(fp, signed)| {
                let name = faraday_keys::fp_text(Fingerprint(*fp));
                let key = (
                    CodeRow::Key(*fp),
                    s.public_files_key,
                    s.public_files_cosigners,
                );
                let record = (
                    CodeRow::Record(*fp),
                    s.public_files_key_bsms,
                    s.public_files_signed,
                );
                core::iter::once(key)
                    .chain(signed.then_some(record))
                    .flat_map(|(of, headline, supporting)| {
                        let headline = Shown::made(Text::fill(headline, &[name.as_str()]));
                        let said = (headline, Shown::plain(supporting));
                        row(state, view, s, said, Press::Key(of), Some(of))
                    })
                    .collect::<Vec<_>>()
            });
        let mut body = vec![Block::Headline(Shown::plain(s.glance_sheet_public_files))];
        body.extend(files(&OFFERED));
        body.extend(keys);
        let more = files(&MORE).collect::<Vec<_>>();
        if state.more() {
            body.extend(more);
        } else if !more.is_empty() {
            body.push(Block::Wrapped(vec![ButtonModel::new(
                Shown::plain(s.public_rows_for_more_options),
                Style::Text,
                Offered::Yes(Press::More),
            )]));
        }
        let close = ButtonModel::new(
            Shown::plain(EN.nav_close),
            Style::Text,
            Offered::Yes(Press::Close),
        );
        Model {
            sheet: Some(DialogModel {
                sheet: SheetModel {
                    head: None,
                    body: Content(body),
                    foot: ButtonsModel::row(vec![close]),
                    beside: None,
                    close: Close::Press(Press::Close),
                    scroll: SCROLL,
                },
                want: 0.0,
            }),
        }
    }
}
