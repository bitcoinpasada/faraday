use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Offered, Shown, Style};
use faraday_organisms::{Close, RowModel};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_present::{Present, offer};
use faraday_strings::{EN, Strings};

use crate::{Model, Msg, OFFERED, Press, PublicFile, PublicFiles, Refusal, State};

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "public_files.Scroll",
    n: 0,
};

/// What a toast of this feature says.
#[derive(faraday_kernel::Public)]
pub enum Toast {
    /// The file is in the Outbox: its name, and whether the device boots from a card (else a
    /// stick).
    Waits(Text, bool),
    /// The making refused, in the words it gave.
    Said(Text),
    /// The wallet has no file of the kind pressed.
    NoneMade,
}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::Waits(name, card) => {
                let on = if *card {
                    s.medium_for_the_card_or_stick_inline
                } else {
                    s.medium_for_the_stick_inline
                };
                Line::Filled(Text::fill(s.toast_out_waits, &[name, on]))
            }
            Toast::Said(said) => Line::Filled(said.clone()),
            Toast::NoneMade => Line::Fixed(s.public_files_none_made),
        }
    }
}

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

/// A kind's row: what the file is, and who reads it.
fn words(what: PublicFile, s: &'static Strings) -> (&'static str, &'static str) {
    match what {
        PublicFile::Descriptor => (s.public_files_descriptor, s.public_files_any_wallet),
        PublicFile::Bsms => (s.public_files_bsms_descriptor, s.public_files_bip_129),
        PublicFile::CoreImport => (s.public_files_bitcoin, s.public_files_bitcoin_core),
        PublicFile::CoreBefore29 => (s.public_files_core_before_29, s.public_files_bitcoin_core),
        PublicFile::Electrum => (s.public_files_electrum, s.public_files_electrum_watch_only),
        PublicFile::Caravan => (s.public_files_caravan, s.public_files_caravan_unchained),
        PublicFile::SpecterDiy => (s.public_files_specter_diy, s.public_files_specter_diy_reads),
        PublicFile::Wasabi => (s.public_files_wasabi, s.public_files_wasabi_wallet),
        // Not offered: the sheet's rows are `OFFERED`.
        PublicFile::MultisigConfig
        | PublicFile::BackupSheet
        | PublicFile::SplitShares
        | PublicFile::WalletJson
        | PublicFile::DescriptorQr
        | PublicFile::SpecterDiyQr
        | PublicFile::SpDescriptor => ("", ""),
    }
}

impl Present for PublicFiles {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let wallet = state.open().and_then(|id| view.session.wallet(id));
        if wallet.is_none() {
            return Model { sheet: None };
        }
        let s = show.strings();
        let rows = OFFERED
            .iter()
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
