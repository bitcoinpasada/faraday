//! The Published words caution: a key whose words are published (a public sample, or a key a
//! vault says was written on an online computer), held on Mainnet and not kept, opens a dialog
//! over whatever page is open (`main`'s `published_sheet`). The session owner says which key
//! waits (`Read::published_pending`); this answers it with Remove or Keep.

use faraday_kernel::session::{KeepPublished, RemoveKey};
use faraday_kernel::{Effects, Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, HoldModel, HoldTone, Offered, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::Pressed;
use faraday_strings::EN;
use faraday_text::Text;

use crate::{Msg, Out, Press};

/// What a press on the caution sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum PublishedPress {
    /// The key is dropped.
    Remove,
    /// The key stays, for testing (a published key that is no sample and was not written online).
    Keep,
    /// The hold that keeps a key written online.
    Hold,
}

pub(crate) const SCROLL: Anchor = Anchor {
    scope: "device.Published",
    n: 0,
};
pub(crate) const HOLD: Anchor = Anchor {
    scope: "device.Published",
    n: 1,
};

fn offered(press: PublishedPress) -> Offered<Press> {
    Offered::Yes(Press::Published(press))
}

/// The caution, while a key waits on it.
pub(crate) fn sheet<'s>(
    view: &View<'s>,
    _show: &Show<'s>,
) -> Option<(Anchor, DialogModel<'s, Press>)> {
    let id = view.session.published_pending()?;
    let key = view.session.key(id)?;
    // A public sample is only removed; a key written on an online computer is kept by a hold;
    // any other published key by a press.
    let sample = key.sample;
    let online = !sample && key.made_online;
    let (head, line) = if sample {
        (EN.published_sample_head, EN.published_sample_line)
    } else if online {
        (EN.published_online_head, EN.published_online_line)
    } else {
        (EN.published_head, EN.published_line)
    };
    let mut blocks = vec![
        Block::Headline(Shown::plain(head)),
        Block::Heading(Shown::plain(line)),
        Block::Heading(Shown::made(Text::formatted(format_args!(
            "{}",
            key.fingerprint
        )))),
    ];
    if online {
        blocks.push(Block::Hold(HoldModel {
            label: Shown::plain(EN.published_online_hold),
            tone: HoldTone::Error,
            id: HOLD,
            offered: offered(PublishedPress::Hold),
        }));
    }
    let button = |label, style, press| ButtonModel {
        label: Shown::plain(label),
        style,
        offered: offered(press),
        chosen: false,
        icon: None,
    };
    let mut foot = Vec::new();
    if !sample && !online {
        foot.push(button(
            EN.published_keep,
            Style::Outlined,
            PublishedPress::Keep,
        ));
    }
    foot.push(button(
        EN.published_remove,
        Style::Filled,
        PublishedPress::Remove,
    ));
    Some((
        SCROLL,
        DialogModel {
            sheet: SheetModel {
                head: None,
                body: Content(blocks),
                foot: ButtonsModel::row(foot),
                // The caution is answered, not put away.
                beside: None,
                close: faraday_organisms::Close::Held,
                scroll: SCROLL,
            },
            want: 0.0,
        },
    ))
}

/// A press on the caution: the session is told, and the caution goes when it answers. A press
/// with no key waiting does nothing; Keep and Hold take the key the session says waits, and
/// never one a press names.
pub(crate) fn update(press: PublishedPress, view: &View<'_>) -> Effects<Msg, Out> {
    let Some(id) = view.session.published_pending() else {
        return Effects::none();
    };
    let Some(key) = view.session.key(id) else {
        return Effects::none();
    };
    match press {
        PublishedPress::Remove => {
            // The "Key ... added" note of the key just removed goes with it (`main` cleared it).
            Effects::none()
                .drop_notes(key.fingerprint)
                .change(RemoveKey(id), false, |_, _| Msg::PublishedDone)
        }
        // A sample is never kept: only Remove takes it.
        PublishedPress::Keep | PublishedPress::Hold if key.sample => Effects::none(),
        // A key written online is kept by the hold alone; any other by the press.
        PublishedPress::Keep if key.made_online => Effects::none(),
        PublishedPress::Hold if !key.made_online => Effects::none(),
        PublishedPress::Keep | PublishedPress::Hold => {
            Effects::none().change(KeepPublished(id), false, |_, ()| Msg::PublishedDone)
        }
    }
}
