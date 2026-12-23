//! A wallet's plan card after its lock as the backup board's host (`faraday_board::act`;
//! `docs/BACKUP-FLOW.md` §15.8, §17.12 item 8): the board edits the plan the flow keeps, and each
//! change is the flow's to take or refuse (`wallet_edit.rs`). No wallet is loaded then, so the
//! board names no place and offers no passphrase.

use faraday_board::act::{self, FilesAfterLock, Host};
use faraday_board::view::{BoardView, Input, build};
use faraday_board::{BoardPress, BoardState};
use faraday_kernel::{Ctx, FlowFx, plain_at_lock};
use faraday_plan::{Answers, Mapped, Shape};
use faraday_port::values::Medium;
use faraday_text::Text;

use crate::{BackupFlow, Said, Stays, Step};

/// The plan card's board: what it holds between presses, and the view drawn, with what that was
/// worked out from.
#[derive(Default)]
pub struct PlanBoard {
    pub(crate) state: BoardState,
    pub(crate) view: Option<BoardView>,
    from: Option<(Text, bool, Medium)>,
    /// The step a change moved the flow from, while a question on the board waits for its answer.
    moved: Option<Step>,
}

plain_at_lock!(PlanBoard);

impl From<FilesAfterLock> for Stays {
    fn from(_: FilesAfterLock) -> Self {
        Stays::Files
    }
}

/// The flow for one press, with its plan read: the flow keeps the plan as text.
struct PlanHost<'f> {
    flow: &'f mut BackupFlow,
    shape: Shape,
    answers: Answers,
}

impl Host for PlanHost<'_> {
    type Refused = Stays;

    fn shape(&self) -> &Shape {
        &self.shape
    }

    fn answers(&self) -> &Answers {
        &self.answers
    }

    fn set_answers(&mut self, a: Answers, cx: &Ctx<'_>) -> Result<(), Stays> {
        self.flow.wallet_plan(&a, cx.compute)?;
        self.answers = a;
        Ok(())
    }

    fn past_lock(&self) -> bool {
        self.flow.board_locked()
    }

    fn board(&self) -> &BoardState {
        &self.flow.live.board.state
    }

    fn board_mut(&mut self) -> &mut BoardState {
        &mut self.flow.live.board.state
    }
}

impl BackupFlow {
    /// Paper and files stay as made, and everything does once the backup is finished.
    fn board_locked(&self) -> bool {
        self.made
    }

    /// The wallet's plan, read.
    fn plan_read(&self) -> Option<(Shape, Answers)> {
        let part = self.wallet.as_ref().filter(|_| self.kind.is_wallet())?;
        Some((part.shape.shape(), part.answers()?))
    }

    /// Costs what the press costs (`act::press`), with two maps of the plan where it changes it. A
    /// press on the plan card's board: taken only on the card shown, past the lock, with no write
    /// or copy under way. A change that sends the flow to another card opens it, once the board's
    /// own question of that change is answered.
    pub(crate) fn board_press(&mut self, press: BoardPress, cx: &Ctx<'_>) -> FlowFx<BackupFlow> {
        let none = FlowFx::<BackupFlow>::none();
        if self.shown() != Step::Where {
            return none;
        }
        if self.kind.is_wallet() && self.step == Step::Done {
            return none.note(Said::Stays(Stays::Done));
        }
        if !self.plan_changes() {
            return none;
        }
        let Some((shape, answers)) = self.plan_read() else {
            return none;
        };
        let was = self.step;
        let before = self.wallet.as_ref().map(|w| w.answers.clone());
        let mut host = PlanHost {
            flow: self,
            shape,
            answers,
        };
        let refused = act::press(&mut host, press, cx).err();
        let board = &mut self.live.board;
        // What the board holds changed, whatever the plan did.
        board.from = None;
        if self.step != was {
            board.moved.get_or_insert(was);
        }
        if board.state.sees.is_none()
            && let Some(from) = board.moved.take()
            && from != self.step
        {
            self.leave_board();
            self.live.open = Some(self.step);
        }
        if let Some(why) = refused {
            return none.note(Said::Stays(why));
        }
        // Back up's board, open on the same wallet, shows the plan as it is now.
        let part = self.wallet.as_ref();
        let changed = part.filter(|w| Some(&w.answers) != before.as_ref());
        let checksum = changed.and_then(|w| w.checksum.clone());
        let now = checksum.and_then(|c| self.plan_now(&c));
        now.into_iter().fold(none, |fx, out| fx.out(out))
    }

    /// The board is left: its empty sticks, its menu and what it asked go; they hold nothing.
    pub(crate) fn leave_board(&mut self) {
        let board = &mut self.live.board;
        board.state.let_go();
        board.state.sees = None;
        board.state.tidy();
        board.from = None;
        board.moved = None;
    }

    /// Costs what `view::build` costs, where the plan, the medium or what the board holds changed
    /// since it was drawn last: the board of the wallet's plan, for the card to read.
    pub(crate) fn board_follow(&mut self, cx: &Ctx<'_>) {
        if !self.made || !self.kind.is_wallet() {
            return;
        }
        let (locked, medium) = (self.board_locked(), cx.view.facts.medium);
        let Some(text) = self.wallet.as_ref().map(|w| &w.answers) else {
            return;
        };
        let same = |(t, l, m): &(Text, bool, Medium)| t == text && *l == locked && *m == medium;
        if self.live.board.from.as_ref().is_some_and(same) {
            return;
        }
        let from = (text.clone(), locked, medium);
        let Some((mut shape, answers)) = self.plan_read() else {
            return;
        };
        shape.said = answers.written_text();
        let mapped = Mapped::of(cx.compute, &shape, &answers);
        let board = &mut self.live.board;
        board.view = Some(build(&Input {
            shape: &shape,
            answers: &answers,
            mapped: &mapped,
            compute: cx.compute,
            state: &board.state,
            locked,
            medium,
            policy: None,
        }));
        board.from = Some(from);
    }
}
