//! The quick paper backup's tests' ways in (`docs/BACKUP-FLOW.md` §19): the test wallet's backup
//! begun as Make a new wallet begins it, and the presses that take it through its screens, each
//! through the runner's routing as the page draws them.

use faraday_kernel::{Ctx, Feature, FlowMsg, Line, StepFlow, WalletId};
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;

use super::{Pressing, Run, Seen, drawn, press_bar, press_drawn};
use crate::{BackUp, From, Out, Own, Press, QuickPress};

/// The test seed's word, twenty-four times over.
pub(super) const WORD: &str = "bacon";

/// The backup of the test wallet begun from `from`, as its Begin is routed.
pub(super) fn begun_quick(cx: &Ctx<'_>, from: From) -> (Run, Seen) {
    let (mut state, _) = <BackUp as Feature>::start(&mut faraday_kernel::Carried::empty(), cx);
    let fx = begin(&mut state, cx, from);
    (state, fx)
}

/// Begin on the test wallet, from `from`.
pub(super) fn begin(state: &mut Run, cx: &Ctx<'_>, from: From) -> Seen {
    faraday_app_test::seen(faraday_kernel::route::<BackUp>(
        state,
        FlowMsg::Own(Own::Begin {
            wallet: WalletId::minted(0),
            from,
        }),
        cx,
    ))
}

/// A press of one of the quick paper backup's controls.
pub(super) fn quick(p: QuickPress) -> Pressing {
    FlowPress::Own(Press::Quick(p))
}

/// The title of the screen shown, where it is one of the fixed ones.
pub(super) fn title(state: &Run) -> Option<&'static str> {
    faraday_app_test::with_show(|show| {
        let flow = state.inner();
        match ShowFlow::title(flow, flow.at(), show) {
            Line::Fixed(t) => Some(t),
            _ => None,
        }
    })
}

/// Show the seed (or the SeedQR) pressed as `p`, and the device check's answer to its ask.
pub(super) fn show_by(state: &mut Run, cx: &Ctx<'_>, p: Pressing) {
    let fx = press_drawn(state, cx, false, p);
    let gate = match fx.outs.as_slice() {
        [Out::Reveal(gate)] => *gate,
        _ => panic!("Show asks the device check"),
    };
    crate::tests_copy::answer(state, cx, gate);
}

/// Show the seed pressed and answered.
pub(super) fn show_seed(state: &mut Run, cx: &Ctx<'_>) {
    show_by(state, cx, FlowPress::Own(Press::CopyShow));
}

/// The seed shown and I wrote them down pressed: Check my copy is open.
pub(super) fn written(state: &mut Run, cx: &Ctx<'_>) {
    show_seed(state, cx);
    let (texts, _) = drawn(state, cx, false);
    assert!(texts.iter().any(|t| t == EN.quick_wrote_them), "{texts:?}");
    let _ = press_drawn(state, cx, false, Pressing::continue_hit());
    assert_eq!(title(state), Some(EN.quick_check_title));
}

/// The seed's words typed back on Check my copy, from the computer's keyboard: what each key's
/// routing sent out, in order.
pub(super) fn typed_back(state: &mut Run, cx: &Ctx<'_>) -> Vec<Out> {
    let mut outs = Vec::new();
    let text = [WORD; 24].join(" ");
    for key in text
        .chars()
        .map(Key::Char)
        .chain(core::iter::once(Key::Enter))
    {
        let fx = press_bar(
            state,
            cx,
            FlowPress::Own(Press::CopyKey(Typed {
                key,
                by: KeyBy::Hardware,
            })),
        );
        outs.extend(fx.outs);
    }
    outs
}
