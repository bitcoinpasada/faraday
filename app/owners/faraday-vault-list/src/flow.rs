//! Make a new vault as a step flow (FLOW-CONTAINER §8, spec 03 §9): its steps, its answers, its
//! Continue and Cancel. The runner, the container and the fill do the rest.

use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Effects, Ending, FlowFx, Loss, Notice, Onward, Public,
    StepFlow, Steps, View,
};
use faraday_port::values::Medium;
use faraday_text::Text;

use crate::cost::{here_limit, new_file_len};
use crate::form::{CreateForm, Focus, KeyChoice, Step, next_step, open_step};
use crate::problem::Problem;
use crate::state::NewVault;
use crate::update::{before_key, go};
use crate::{Out, Own};

/// What Cancel loses once a passphrase is typed, and what it asks first.
const TYPED: Loss = Loss::new("vault.typed", |s| s.flow_loss_vault_typed);

/// What a step of Make a new vault shows in Your choices: nothing typed in a passphrase.
#[derive(Public)]
pub enum Answer {
    /// The size row chosen, by its index.
    Size(usize),
    /// Customise pressed, and the size no longer one of the rows.
    Custom,
    /// This computer, and the machines chosen, in `MACHINE_MIB`'s order.
    Where(bool, [bool; 5]),
    /// The cost's place (`CUSTOM` for a custom one) and its memory, MiB.
    Cost(usize, u32),
    /// The vault's name, with every passphrase typed twice alike.
    Phrases(Text),
}

/// Why Make a new vault does not go on (`main`'s `create_refusal`, in its order).
#[derive(Public)]
pub enum CreateRefusal {
    /// A stick, or a card or stick, is in: remove it first; the medium it is.
    RemoveFirst(Medium),
    /// Step `n` is not done.
    FinishStep(usize),
    /// A passphrase is empty.
    EveryPassphrase,
    /// A passphrase was not typed twice alike.
    EachPassphrase,
    /// A vault is being made, at this memory (MiB) and passes.
    Making(u32, u32),
}

impl CreateRefusal {
    /// The refusal for one of the problems `before_key` finds.
    pub(crate) fn of(p: Problem, medium: Medium) -> CreateRefusal {
        match p {
            Problem::FinishStep(n) => CreateRefusal::FinishStep(n),
            Problem::EveryPassphrase => CreateRefusal::EveryPassphrase,
            Problem::EachPassphrase => CreateRefusal::EachPassphrase,
            _ => CreateRefusal::RemoveFirst(medium),
        }
    }
}

impl NewVault {
    /// The refusal of the open step's Continue: only the last step's, which makes the vault.
    fn refusal(&self, view: &View<'_>) -> Option<CreateRefusal> {
        let form = self.form()?;
        if form.open != Some(Step::Phrases) {
            return None;
        }
        before_key(form, view.facts.stick_in())
            .map(|(_, p)| CreateRefusal::of(p, view.facts.medium))
    }

    fn form_mut(&mut self) -> Option<&mut CreateForm> {
        self.create.form.as_mut()
    }

    fn take_focus(&mut self, focus: Option<Option<Focus>>) {
        if let Some(focus) = focus {
            self.create.focus = focus;
        }
    }
}

impl StepFlow for NewVault {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = CreateRefusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = crate::JOBS;

    /// Size, Opens on, Unlock cost, Name and passphrases (FLOW-CONTAINER §8): the size stands for
    /// the two after it until Customise (`ShowFlow::row_of`), and the walk skips them till then.
    fn steps(&self) -> Steps<Step> {
        Steps {
            list: vec![Step::Preset, Step::Where, Step::Cost, Step::Phrases],
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.form().and_then(|f| f.open).unwrap_or(Step::Phrases)
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        let form = self.form()?;
        match s {
            Step::Preset => form
                .size_row()
                .map(Answer::Size)
                .or(form.customise.then_some(Answer::Custom)),
            Step::Where if form.done[s.index()] => Some(Answer::Where(!form.not_here, form.on)),
            Step::Cost if form.done[s.index()] => {
                let (k, mem, _) = form.cost(here_limit(self.free_mib, new_file_len()));
                Some(Answer::Cost(k, mem))
            }
            Step::Phrases if form.phrases.iter().all(|f| f.ready()) => {
                Some(Answer::Phrases(Text::of(form.name_text())))
            }
            Step::Where | Step::Cost | Step::Phrases => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        self.busy()
    }

    /// Create a vault is in progress while its form stands (the Vaults destination's count of
    /// flows in progress). It is not resumed: leaving it gives the form up (VAULT §8), so it
    /// is counted only while it is open and is no row to resume.
    fn begun(&self) -> bool {
        self.creating()
    }

    fn cancel(&self) -> CancelOffer {
        if faraday_kernel::AtLock::holds(&self.create).typed {
            CancelOffer::Ask(TYPED)
        } else {
            CancelOffer::Now
        }
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (NewVault, FlowFx<NewVault>) {
        (NewVault::new(), Effects::none())
    }

    /// Continue: the open step is answered and the next one opens; on the last, the press that
    /// makes the vault, refused in `main`'s order before anything is asked.
    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<NewVault>, CreateRefusal> {
        if let Some(why) = self.refusal(&cx.view) {
            return Err(why);
        }
        let at = self.at();
        if at == Step::Phrases {
            return Ok(go(self));
        }
        let focus = self.form_mut().and_then(|form| next_step(form, at));
        self.take_focus(focus);
        Ok(Effects::none())
    }

    /// The last step's Continue is Create vault, except with a key file drawn for the vault: its
    /// hold, which says the key file is saved without encryption, stands in the card instead.
    fn onward(&self, view: &View<'_>) -> Onward<CreateRefusal> {
        let Some(form) = self.form() else {
            return Onward::Hidden;
        };
        if form.open == Some(Step::Phrases) && matches!(form.key, KeyChoice::Make) {
            return Onward::Hidden;
        }
        Onward::of(self.refusal(view))
    }

    fn back(&mut self) -> Back {
        let at = self.at();
        let current = self.create.focus;
        let Some(form) = self.form_mut() else {
            return Back::Leave;
        };
        let order = form.steps();
        match order.iter().position(|&s| s == at) {
            Some(n) if n > 0 => {
                let focus = open_step(form, order[n - 1], current);
                self.take_focus(focus);
                Back::Stepped
            }
            _ => Back::Leave,
        }
    }

    /// A row of Your choices opens its step once every step before it is answered.
    fn open(&mut self, s: Step) -> bool {
        let current = self.create.focus;
        let Some(form) = self.form_mut() else {
            return false;
        };
        let order = form.steps();
        let Some(n) = order.iter().position(|&k| k == s) else {
            return false;
        };
        if !order[..n].iter().all(|k| form.done[k.index()]) {
            return false;
        }
        let focus = open_step(form, s, current);
        self.take_focus(focus);
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<NewVault> {
        crate::update::own(self, m, cx)
    }

    fn begins(m: &Own) -> bool {
        matches!(m, Own::Begin(_))
    }

    fn notice(&mut self, n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<NewVault> {
        crate::update::notice(self, n);
        Effects::none()
    }

    fn discard(&mut self) {
        crate::update::discard(self);
    }

    /// A press on the card while a vault is made says so (A9); the answers the flow waits for
    /// are never refused.
    fn refuses(&self, m: &Own, _view: &View<'_>) -> Option<CreateRefusal> {
        match (m, &self.making) {
            (Own::Press(_), Some(making)) => Some(CreateRefusal::Making(
                making.cost.memory_kib / 1024,
                making.cost.passes,
            )),
            _ => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
