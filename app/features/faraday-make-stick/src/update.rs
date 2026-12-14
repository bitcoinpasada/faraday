use faraday_kernel::Never;
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Notice, Onward, Public, StepFlow, Steps, View,
};

use crate::{MakeStick, Out, Own};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub struct Answer;

impl StepFlow for MakeStick {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Never;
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

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (MakeStick, FlowFx<MakeStick>) {
        todo!()
    }

    fn onward(&self, _view: &View<'_>) -> Onward<Never> {
        Onward::Hidden
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<MakeStick>, Never> {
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

    /// The person ended the flow: it holds no typed secret.
    fn discard(&mut self) {}

    fn refuses(&self, _m: &Own, _view: &View<'_>) -> Option<Never> {
        todo!()
    }

    fn cancelled(&mut self) -> Ending {
        todo!()
    }
}
