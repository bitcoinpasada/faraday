use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Notice, Public, StepFlow, Steps, View, Width,
};

use crate::{Out, Own, SpendBackup};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {}

/// Why a press or a read is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// What the intake scanner read is no seed (not a SeedQR or a CompactSeedQR): said, and the
    /// camera stays.
    NotASeed,
    /// A key of a loaded seed with a passphrase is not taken here yet: `main` worked it out for
    /// Check the money's passphrase question, Add its passphrase and Again's replace, and this
    /// port refuses it as the seeds piece does.
    KeyNotTaken,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub struct Answer;

impl StepFlow for SpendBackup {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;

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

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (SpendBackup, FlowFx<SpendBackup>) {
        (SpendBackup::new(), FlowFx::<SpendBackup>::none())
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<SpendBackup>, Refusal> {
        todo!()
    }

    fn back(&mut self) -> Back {
        todo!()
    }

    fn open(&mut self, _s: Step) -> bool {
        todo!()
    }

    fn own(&mut self, _m: Own, _cx: &Ctx<'_>) -> FlowFx<SpendBackup> {
        todo!()
    }

    fn notice(&mut self, _n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<SpendBackup> {
        todo!()
    }

    fn refuses(&self, _m: &Own, _view: &View<'_>) -> Option<Refusal> {
        todo!()
    }

    fn cancelled(&mut self) -> Ending {
        todo!()
    }
}
