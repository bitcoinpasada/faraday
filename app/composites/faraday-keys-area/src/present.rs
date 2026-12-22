use faraday_add_key::AddKey;
use faraday_bip85::Bip85;
use faraday_codex_shares::CodexShares;
use faraday_convert::Convert;
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_keygen::KeyGen;
use faraday_krux::Krux;
use faraday_port::values::Anchor;
use faraday_present::Present;
use faraday_present::aids::{Aids, Hands};
use faraday_randomness::Randomness;
use faraday_secure_boot::SecureBoot;
use faraday_vanity::Vanity;

use crate::state::built;
use crate::{Body, Over, Page, Press, Refusal, State};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::KeyGen(r) => r.words(show),
            Refusal::Randomness(r) => r.words(show),
            Refusal::CodexShares(r) => r.words(show),
            Refusal::AddKey(r) => r.words(show),
            Refusal::Krux(r) => r.words(show),
            Refusal::NoKruxCode => Line::Fixed(show.strings().kef_read_not_code),
            Refusal::Bip85(r) => r.words(show),
            Refusal::Convert(r) => r.words(show),
            Refusal::Vanity(r) => r.words(show),
            Refusal::SecureBoot(r) => r.words(show),
        }
    }
}

impl Refused for Refusal {}

/// What `present` works out for the page the frame's navigation shows: the child that owns it.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s> {
    match page {
        Page::KeyGen => Body::KeyGen(KeyGen::present(&state.keygen, view, show)),
        Page::Randomness => Body::Randomness(Randomness::present(&state.randomness, view, show)),
        Page::Entry => Body::Entry(AddKey::present(&state.add_key, view, show)),
        Page::KefTool => {
            let mut model = Krux::present(&state.krux, view, show);
            // The card is the dice entry's while it is open (`main`'s `dice_view`).
            model.fill_card(|_| false, krux_dice(state, view));
            Body::KefTool(model)
        }
        Page::Bip85 => Body::Bip85(Bip85::present(&state.bip85, view, show)),
        Page::Convert => Body::Convert(Convert::present(&state.convert, view, show)),
        Page::Vanity => Body::Vanity(Vanity::present(&state.vanity, view, show)),
    }
}

/// Generate with dice's blocks while the entry stands on the Krux tool's card. A stick put in shuts
/// it, and none opens with one in (the tool's own `notice` and `refuses`), so no roll is drawn then.
fn krux_dice<'s>(
    state: &'s State,
    view: &View<'_>,
) -> Vec<faraday_organisms::content::Block<'s, faraday_present::PressOf<Krux>>> {
    let krux = state.krux.inner();
    if !krux.rolling() {
        return Vec::new();
    }
    let (entry, part) = state.krux_dice.entry();
    faraday_randomness::dice_entry_blocks(
        entry,
        part,
        &faraday_randomness::Ask {
            wrap: |pad| faraday_present::FlowPress::Own(faraday_krux::Press::Pad(pad)),
            on_rolls: faraday_present::FlowPress::Own(faraday_krux::Press::Dice),
            keys: faraday_randomness::rolls_keys(|t| {
                faraday_present::FlowPress::Own(faraday_krux::Press::Pad(
                    faraday_randomness::Pad::Key(t),
                ))
            }),
            roller: state.krux_dice.roller_offered(view),
            cost_bits: krux.cost_bits(),
        },
    )
}

/// The page's anchor: its child's.
#[must_use]
pub fn anchor(page: Page) -> Anchor {
    match page {
        Page::KeyGen => faraday_keygen::ANCHORS[0],
        Page::Randomness => faraday_randomness::ANCHORS[0],
        Page::Entry => faraday_add_key::ANCHORS[0],
        Page::KefTool => faraday_krux::ANCHORS[0],
        Page::Bip85 => faraday_bip85::ANCHORS[0],
        Page::Convert => faraday_convert::ANCHORS[0],
        Page::Vanity => faraday_vanity::ANCHORS[0],
    }
}

/// The sheets over the page, each with its anchor, the lowest first. The codex32 worksheet is up
/// from its begin until it is done, left or locked; a Krux code's while it is read; the Secure Boot
/// keys sheet while its record is open.
pub fn over<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    let mut sheets = Vec::new();
    if built::CODEX_SHARES && state.codex_shares.open() {
        sheets.push((
            faraday_codex_shares::ANCHORS[0],
            Over::CodexShares(CodexShares::present(&state.codex_shares, view, show)),
        ));
    }
    if let Some(dialog) = faraday_krux::sheet(&state.krux_sheet, view, show) {
        sheets.push((faraday_krux::ANCHORS[1], Over::Krux(Box::new(dialog))));
    }
    if state.secure_boot.up() {
        sheets.push((
            faraday_secure_boot::ANCHORS[0],
            Over::SecureBoot(SecureBoot::present(&state.secure_boot, view, show)),
        ));
    }
    sheets
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::KeyGen(m) => {
                <KeyGen as faraday_present::Present>::aids(m, view, show).lifted(Press::KeyGen)
            }
            Body::Randomness(m) => <Randomness as faraday_present::Present>::aids(m, view, show)
                .lifted(Press::Randomness),
            Body::Entry(m) => {
                <AddKey as faraday_present::Present>::aids(m, view, show).lifted(Press::AddKey)
            }
            Body::KefTool(m) => {
                <Krux as faraday_present::Present>::aids(m, view, show).lifted(Press::Krux)
            }
            Body::Bip85(m) => {
                <Bip85 as faraday_present::Present>::aids(m, view, show).lifted(Press::Bip85)
            }
            Body::Convert(m) => {
                <Convert as faraday_present::Present>::aids(m, view, show).lifted(Press::Convert)
            }
            Body::Vanity(m) => {
                <Vanity as faraday_present::Present>::aids(m, view, show).lifted(Press::Vanity)
            }
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::CodexShares(m) => <CodexShares as faraday_present::Present>::aids(m, view, show)
                .lifted(Press::CodexShares),
            Over::Krux(m) => Aids::of_no_page(&**m),
            Over::SecureBoot(m) => {
                <faraday_secure_boot::SecureBoot as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::SecureBoot)
            }
        }
    }
}
