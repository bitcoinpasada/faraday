//! What Back up tells the person now, for the backup model test (`tools/faraday-backup-model`),
//! which holds it against its own reading of the vaults.

use faraday_plan::{Answers, Item};

use crate::state::Stage;
use crate::{Refusal, State};
use faraday_kernel::{Onward, StepFlow, View};

/// What Back up says.
pub struct Said {
    /// A backup is begun.
    pub begun: bool,
    /// The plan's page is up, not the checklist.
    pub planning: bool,
    /// The plan as the board leaves it.
    pub answers: Answers,
    /// The checklist's items, each with its done mark; none before Make the checklist.
    pub rows: Vec<(Item, bool)>,
    /// The item open.
    pub open: Option<Item>,
    /// The backup is past its lock.
    pub past_lock: bool,
    /// The vaults Save into was pressed for: each one's identifier and the plan's vault it is.
    pub saved_into: Vec<([u8; 32], Option<usize>)>,
    /// The board as it is drawn: what a press on it can name.
    pub board: Option<crate::board::BoardView>,
    /// The seeds' question before a save is up (what their records keep).
    pub asks: bool,
    /// The question whether to replace strings is up.
    pub replaces: bool,
    /// What each vault of the plan holds beside the plan, as its item names it.
    pub stays: Vec<(usize, Vec<faraday_kernel::vaults::Part>)>,
    /// The codex32 strings that read checked and not skipped, by their seed and their place.
    pub checked: Vec<(usize, usize)>,
    /// The string open in a codex32 item was typed whole and holds.
    pub holds: bool,
    /// The codex32 strings each seed's item lists, by seed.
    pub listed: Vec<Vec<usize>>,
    /// The strings a vault waits for, by their seed and their place in its set: each is to be typed.
    pub to_type: Vec<(usize, usize)>,
    /// The open vaults keep copies of the plan that differ.
    pub differ: bool,
    /// A save of the plan waits for its answer.
    pub saving: bool,
    /// Continue as it is offered now.
    pub onward: Onward<Refusal>,
}

/// What Back up says of `state` in `view`.
#[must_use]
pub fn said(state: &State, view: &View<'_>) -> Said {
    let b = state.inner();
    let open = b.open_row().and_then(|n| b.rows().get(n)).map(|r| r.item);
    Said {
        begun: b.begun(),
        planning: b.stage() == Stage::Plan,
        answers: b.answers().clone(),
        rows: b.rows().iter().map(|r| (r.item, r.done)).collect(),
        open,
        past_lock: b.past_lock(),
        saved_into: b.saved_into().iter().map(|s| (s.id, s.number)).collect(),
        board: b.view().cloned(),
        asks: b.keeping().is_some(),
        replaces: b.replacing().is_some(),
        stays: (0..b.vaults_planned())
            .map(|v| (v, b.staying_needs(v).iter().map(|n| n.part).collect()))
            .collect(),
        checked: {
            let m = b.marks();
            let all = m.strings.iter().filter(|x| !m.skipped.contains(x));
            all.copied().collect()
        },
        holds: b
            .open_codex()
            .and_then(|i| b.codex().item(i))
            .is_some_and(|st| matches!(st.found(), Some(crate::codex32::Found::Holds(_)))),
        listed: (0..b.shape().seeds.len())
            .map(|i| b.paper_of(i).to_vec())
            .collect(),
        to_type: b.strings_to_type(view),
        differ: b.plans_differ(),
        saving: b.save_waiting(),
        onward: b.onward(view),
    }
}
