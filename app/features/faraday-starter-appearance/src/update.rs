use faraday_kernel::settings::{Appearance, Choice, Set, TextSize};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_port::Text;
use faraday_port::ask::Settings as KeepSetting;

use crate::{Msg, Out, Page, Press, StarterAppearance, State};

/// Why a message is refused before `update` sees it. A choice is always taken.
#[derive(Public)]
pub enum Refusal {}

/// The line the Starter's settings file keeps for a text size (`docs/STARTER.md` §5.2).
pub(crate) fn text_line(text: TextSize) -> &'static str {
    match text {
        // not wording: file line
        TextSize::Standard => "text=standard",
        // not wording: file line
        TextSize::Large => "text=large",
        // not wording: file line
        TextSize::Larger => "text=larger",
    }
}

impl Feature for StarterAppearance {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (
            State {
                page: Page::Appearance,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Show(page) => {
                state.page = page;
                Effects::none()
            }
            Msg::Press(Press::Choose(a)) => choose(cx.view.settings.appearance, a),
            Msg::Set | Msg::Kept(_) => Effects::none(),
        }
    }

    fn notice(_state: &mut State, _notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}

/// A choice is drawn at once: the settings owner takes the appearance (its theme, mode and
/// contrast are not kept, §5.1). A text size changed is also asked of the settings file, which
/// keeps it only while the Starter is installed (`main`'s `KeepTextSize`; TEXT-SIZE §6).
fn choose(was: Appearance, a: Appearance) -> Effects<Msg, Out> {
    let fx = Effects::none().change(Set(Choice::Appearance(a)), (), |(), ()| Msg::Set);
    if a.text == was.text {
        return fx;
    }
    fx.ask(KeepSetting(Text::of(text_line(a.text))), (), |(), kept| {
        Msg::Kept(kept.is_ok())
    })
}
