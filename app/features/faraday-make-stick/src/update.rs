use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Notice, Onward, Public, StepFlow, Steps, View,
    Width,
};

use crate::{MakeStick, Out, Own};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {}

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub struct Answer;

impl StepFlow for MakeStick {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<Step> {
        todo!()
    }

    fn at(&self) -> Step {
        todo!()
    }

    fn answer(&self, _s: Step) -> Option<Answer> {
        todo!()
    }

    fn back_stop(&self) -> Option<Step> {
        todo!()
    }

    fn running(&self) -> bool {
        todo!()
    }

    fn begun(&self) -> bool {
        todo!()
    }

    fn cancel(&self) -> CancelOffer {
        todo!()
    }

    fn width(&self, _s: Step) -> Width {
        todo!()
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (MakeStick, FlowFx<MakeStick>) {
        todo!()
    }

    fn onward(&self, _view: &View<'_>) -> Onward<Refusal> {
        Onward::Hidden
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<MakeStick>, Refusal> {
        todo!()
    }

    fn back(&mut self) -> Back {
        todo!()
    }

    fn open(&mut self, _s: Step) -> bool {
        todo!()
    }

    fn own(&mut self, _m: Own, _cx: &Ctx<'_>) -> FlowFx<MakeStick> {
        todo!()
    }

    fn notice(&mut self, _n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<MakeStick> {
        todo!()
    }

    /// The page is left: the flow holds no typed secret.
    fn left(&mut self) {}

    fn refuses(&self, _m: &Own, _view: &View<'_>) -> Option<Refusal> {
        todo!()
    }

    fn cancelled(&mut self) -> Ending {
        todo!()
    }
}
