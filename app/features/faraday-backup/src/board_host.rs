//! Back up as the backup board's host (`faraday_board::act`): whose plan the board edits, when it
//! takes a press, and the view worked out after it.

use faraday_kernel::{Ctx, StepFlow, View};
use faraday_plan::{Answers, At, Edit, Mapped, Shape, What};
use faraday_text::Text;

use crate::board::act::{self, FilesAfterLock, Host};
use crate::board::view::{Input, build};
use crate::board::{BoardPress, BoardState, Chip, Zone};
use crate::state::Stage;
use crate::{BackUp, Refusal};

impl From<FilesAfterLock> for Refusal {
    fn from(_: FilesAfterLock) -> Self {
        Refusal::FilesAfterLock
    }
}

impl Host for BackUp {
    type Refused = Refusal;

    fn shape(&self) -> &Shape {
        // Past its lock the plan is the flow's, made while the keys were here.
        if self.past_lock() {
            self.kept_shape()
        } else {
            BackUp::shape(self)
        }
    }

    fn answers(&self) -> &Answers {
        BackUp::answers(self)
    }

    fn set_answers(&mut self, a: Answers, cx: &Ctx<'_>) -> Result<(), Refusal> {
        BackUp::set_answers(self, a, cx);
        Ok(())
    }

    fn past_lock(&self) -> bool {
        BackUp::past_lock(self)
    }

    fn board(&self) -> &BoardState {
        BackUp::board(self)
    }

    fn board_mut(&mut self) -> &mut BoardState {
        BackUp::board_mut(self)
    }

    fn kef_offered(&self, view: &View<'_>, i: usize) -> bool {
        BackUp::kef_offered(self, view, i)
    }

    fn note_edit(&mut self, edit: Edit) {
        BackUp::note_edit(self, edit);
    }

    fn note_added(&mut self, at: At, w: What) {
        BackUp::note_added(self, at, w);
    }

    fn place_removed(&mut self, p: usize) {
        BackUp::place_removed(self, p);
    }
}

impl BackUp {
    /// Whether `c` can be picked up now.
    pub fn board_movable(&self, c: Chip) -> bool {
        act::movable_now(self, c)
    }

    /// The plan's edit `f`, made to the plan as the checklist reads it.
    pub(crate) fn board_change(&mut self, cx: &Ctx<'_>, f: &dyn Fn(&mut Answers, &Shape)) {
        // Back up takes every change of its plan.
        let _ = act::change(self, cx, f);
    }

    /// Chip `c` put on zone `z`, as a drop on the board does.
    pub(crate) fn board_put(&mut self, c: Chip, z: Zone, cx: &Ctx<'_>) -> Option<Refusal> {
        act::put(self, c, z, cx).err()
    }

    /// Works the board out again, after the plan, the keys or what the board holds changed.
    pub(crate) fn board_refresh(&mut self, cx: &Ctx<'_>) {
        if !self.begun() {
            return;
        }
        let shape = act::shape_now(self);
        let mapped = Mapped::of(cx.compute, &shape, self.answers());
        let policy = self
            .wallet()
            .and_then(|id| cx.view.session.wallet(id))
            .map(|w| &w.policy);
        let mut built = build(&Input {
            shape: &shape,
            answers: self.answers(),
            mapped: &mapped,
            compute: cx.compute,
            state: self.board(),
            locked: self.past_lock(),
            medium: cx.view.facts.medium,
            policy,
        });
        for c in &mut built.places {
            if let Some(name) = self.names().get(c.p).filter(|n| !n.is_empty()) {
                c.name = Text::of(name);
            }
        }
        self.set_view(built);
    }

    /// A press on the board. The refusal is the line to show, where the press is refused with
    /// one; a press refused silently, or not taken, changes nothing and says nothing.
    pub(crate) fn board_press(&mut self, press: BoardPress, cx: &Ctx<'_>) -> Option<Refusal> {
        // The board is Back up's plan, shown at the plan stage.
        if !self.begun() || self.stage() != Stage::Plan {
            return None;
        }
        let refusal = act::press(self, press, cx).err();
        self.board_refresh(cx);
        refusal
    }
}
