//! **Save without encryption?** (`main`'s `plain_sheet`, F129): the one sheet that asks for the hold
//! before a secret is saved as a plain file, the device's Secret out sheet's and Transfer's Receive's.
//! The composite that holds the question gives its presses; this says how the sheet reads.

use faraday_kernel::medium::Words;
use faraday_kernel::{Plain, Then, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, Close, HoldModel, HoldTone, Offered, Shown, Style,
};
use faraday_port::values::Anchor;
use faraday_strings::EN;
use faraday_text::Text;

/// What the sheet's controls send, and where its hold and its scroll stand.
pub struct PlainPresses<P> {
    /// The hold's press.
    pub hold: P,
    /// Cancel, a press beside the sheet and the way back.
    pub cancel: P,
    /// Put it in a vault, in Cancel's place, where the secret can go into the open vault.
    pub vault: Option<P>,
    /// The hold's own name.
    pub id: Anchor,
    /// Where the sheet's scroll stands.
    pub scroll: Anchor,
}

/// Where the file goes and how safe that is, the hold that saves it, and Put it in a vault where
/// its owner offers one, else Cancel. A file Transfer received goes into a folder of this
/// computer; any other goes on the medium.
#[must_use]
pub fn plain_sheet<'s, P: Clone>(
    plain: &Plain,
    view: &View<'_>,
    presses: PlainPresses<P>,
) -> DialogModel<'s, P> {
    let noun = Words::of(&EN, view.facts.medium).noun();
    let (first, second) = if plain.then == Then::Transfer {
        (
            Text::fill(
                EN.plain_goes_into,
                &[plain.name.as_str(), plain.on.as_str()],
            ),
            Text::fill(EN.plain_as_safe, &[EN.plain_computer]),
        )
    } else {
        (
            Text::fill(
                EN.plain_goes_on,
                &[plain.name.as_str(), plain.on.as_str(), noun],
            ),
            Text::fill(EN.plain_stick_exposed, &[noun, noun]),
        )
    };
    let blocks = vec![
        Block::Headline(Shown::plain(EN.plain_title)),
        Block::Heading(Shown::made(first)),
        Block::Heading(Shown::made(second)),
        Block::Hold(HoldModel {
            label: Shown::plain(EN.plain_hold),
            tone: HoldTone::Error,
            id: presses.id,
            offered: Offered::Yes(presses.hold),
        }),
    ];
    let (label, style, press) = match presses.vault {
        Some(vault) => (EN.plain_into_vault, Style::Tonal, vault),
        None => (EN.secret_out_cancel, Style::Text, presses.cancel.clone()),
    };
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(blocks),
            foot: ButtonsModel::row(vec![ButtonModel::new(
                Shown::plain(label),
                style,
                Offered::Yes(press),
            )]),
            beside: Some(presses.cancel.clone()),
            close: Close::Press(presses.cancel),
            scroll: presses.scroll,
        },
        want: 0.0,
    }
}
