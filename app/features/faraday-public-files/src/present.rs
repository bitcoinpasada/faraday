use faraday_kernel::{Line, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Offered, Shown, Style};
use faraday_organisms::{Close, RowModel};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_present::{Present, offer};
use faraday_strings::{EN, Strings};

use crate::{Model, Msg, OFFERED, Press, PublicFile, PublicFiles, State};

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "public_files.Scroll",
    n: 0,
};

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
        }
    }
}

/// A kind's row: what the file is, and who reads it.
fn words(what: PublicFile, s: &'static Strings) -> (&'static str, &'static str) {
    match what {
        PublicFile::Descriptor => (s.public_files_descriptor, s.public_files_any_wallet),
        PublicFile::DescriptorQr => (s.public_files_descriptor_qr, s.public_files_any_wallet),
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
        PublicFile::SpecterDiyQr => (
            s.public_files_specter_diy_qr,
            s.public_files_specter_diy_reads,
        ),
        PublicFile::Wasabi => (s.public_files_wasabi, s.public_files_wasabi_wallet),
        // Not offered: the sheet's rows are `OFFERED`.
        PublicFile::SpDescriptor => ("", ""),
    }
}

impl Present for PublicFiles {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let Some(wallet) = state.open().and_then(|id| view.session.wallet(id)) else {
            return Model { sheet: None };
        };
        let s = show.strings();
        let held = crate::address_waits(wallet, view);
        let rows = OFFERED
            .iter()
            .filter(|&&what| crate::kind::offers(&wallet.policy, held, what))
            .map(|&what| {
                let (headline, supporting) = words(what, s);
                let press = Press::Make(what);
                RowModel {
                    headline: Shown::plain(headline),
                    supporting: Shown::plain(supporting),
                    trailing: None,
                    offered: offer::<Press, PublicFiles>(
                        state,
                        &Msg::Press(press.clone()),
                        press,
                        view,
                    ),
                    chosen: false,
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        let close = ButtonModel {
            label: Shown::plain(EN.nav_close),
            style: Style::Text,
            offered: Offered::Yes(Press::Close),
            chosen: false,
            icon: None,
        };
        Model {
            sheet: Some(DialogModel {
                sheet: SheetModel {
                    head: None,
                    body: Content(vec![
                        Block::Headline(Shown::plain(s.glance_sheet_public_files)),
                        Block::Rows(rows),
                    ]),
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
