use faraday_bip::codex32::Codex32;
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, SampleAsk, SelfTest, View};
use faraday_port::Order;
use faraday_port::values::Medium;
use faraday_samples::SAMPLES;

use crate::rows::{on, sheet_rows};
use crate::state::Menu;
use crate::{LOAD, Msg, Out, Press, State, Strip};

/// Why a message is refused before `update` sees it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Samples are loaded only in Practice, and never on Mainnet: a public sample's coins can be
    /// taken by anyone.
    NotPractice,
    /// The self-test has not passed: keys load once it has.
    SelfTest,
    /// A stick is in the way; true where the medium is a card.
    Stick(bool),
    /// No sample is ticked.
    NoneTicked,
    /// The samples are being loaded.
    Busy,
}

impl Feature for Strip {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(press) => press_in(state, press, cx),
            Msg::Focus(on) => {
                state.set_focused(on);
                Effects::none()
            }
            Msg::Dragged(on) => {
                state.set_dragged(on);
                Effects::none()
            }
            Msg::Read(read) => crate::load::read(state, read, cx),
            Msg::WalletAdded(id) => crate::load::answered(state, |t| {
                if let Some(id) = id {
                    t.wallets += 1;
                    t.first = t.first.or(Some(id));
                }
            }),
            Msg::KeyAdded(id) => {
                crate::load::answered(state, |t| t.keys += usize::from(id.is_some()))
            }
            // A sample asked for is answered only where the strip's own Samples are on.
            Msg::Ask(ask) if on(&cx.view) => asked(ask),
            Msg::Ask(_) => Effects::none(),
        }
    }

    /// Nothing the strip keeps is secret or tied to a page: the menus and the sheet stay open
    /// as the person left them, and the sheet's rows stand as read when it opened.
    fn notice(_state: &mut State, _notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        let Msg::Press(press) = msg else {
            return None;
        };
        match press {
            Press::Menu(Menu::Samples) | Press::Tick(_) | Press::All if !on(view) => {
                Some(Refusal::NotPractice)
            }
            Press::Load => {
                if !on(view) {
                    return Some(Refusal::NotPractice);
                }
                if !matches!(view.facts.selftest, SelfTest::Passed) {
                    return Some(Refusal::SelfTest);
                }
                if !view.facts.may_load_keys() {
                    return Some(Refusal::Stick(matches!(view.facts.medium, Medium::SdCard)));
                }
                if state.loading() || view.running.iter().any(|r| r.kind == LOAD) {
                    return Some(Refusal::Busy);
                }
                if !state.any_ticked() {
                    return Some(Refusal::NoneTicked);
                }
                None
            }
            _ => None,
        }
    }
}

fn press_in(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        Press::Menu(menu) if state.menu() == Some(menu) => {
            state.set_menu(None);
            Effects::none()
        }
        Press::Menu(menu) => {
            state.set_menu(Some(menu));
            if menu == Menu::Samples && !state.loading() {
                // The sheet lists the samples as the session stands now.
                let (wallets, keys) = sheet_rows(cx);
                state.set_rows(wallets, keys);
            }
            Effects::none()
        }
        Press::Size(size) => {
            state.set_menu(None);
            state.set_preview(size);
            Effects::none().order(Order::PreviewSize(size))
        }
        Press::Stick(id) => {
            state.set_menu(None);
            Effects::none().order(Order::ToggleStick(id))
        }
        Press::Scroll(to) => {
            state.set_scroll(to);
            Effects::none()
        }
        Press::Tick(pick) => {
            state.tick(pick);
            Effects::none()
        }
        Press::All => {
            state.tick_all();
            Effects::none()
        }
        Press::NotNow => {
            state.set_menu(None);
            Effects::none()
        }
        Press::Sheet => Effects::none(),
        Press::Load => crate::load::begin(state),
    }
}

/// A published sample a page asked for, answered to the page that asked: the codex32
/// worksheet's set. A sample spend and a tool's text are not answered from here yet.
fn asked(ask: SampleAsk) -> Effects<Msg, Out> {
    match ask {
        SampleAsk::Codex32 => {
            let set: Vec<Codex32> = SAMPLES
                .keys
                .iter()
                .find(|k| k.name == "sample_codex32_shares")
                .map(|k| {
                    k.parts
                        .iter()
                        .filter_map(|p| Codex32::parse(p).ok())
                        .collect()
                })
                .unwrap_or_default();
            if set.is_empty() {
                Effects::none()
            } else {
                Effects::none().out(Out::Codex32(set))
            }
        }
        SampleAsk::Spend | SampleAsk::ToolText(_) => Effects::none(),
    }
}
