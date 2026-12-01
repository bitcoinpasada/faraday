use faraday_bip::keys::Fingerprint;
use faraday_kernel::{AtLock, Ctx, Flow, Holds, View, WalletId};
use faraday_plan::{Answers, Mapped, Shape, sets};

use crate::From;
use crate::checklist::{self, Marks, Row};
use crate::shape::{kept_key, seed_fingerprints, shape_of};

/// The flow's own state.
///
/// It holds no secret: what a copy, a part or a codex32 string shows or takes in comes with the
/// cards that handle it, and each such card holds it in a wiping type of its own.
pub struct BackUp {
    /// The wallet backed up.
    wallet: Option<WalletId>,
    /// Where it was begun from.
    from: Option<From>,
    /// Which stage the backup is at.
    stage: Stage,
    /// The plan's answers.
    answers: Answers,
    /// What the plan is for, as the session's keys leave it.
    shape: Shape,
    /// The plan mapped: worked out when the answers or the shape change, read by `present`.
    mapped: Option<Mapped>,
    /// The fingerprint of each seed of the wallet.
    fps: Vec<Fingerprint>,
    /// How many parts each seed's Seed XOR set has, none where it has no set.
    parts: Vec<usize>,
    /// What the person did that the plan does not show.
    marks: Marks,
    /// The checklist's rows.
    rows: Vec<Row>,
    /// The row whose card is open.
    open: Option<usize>,
}

/// The two stages of a wallet's backup (`wallet-backup.md`): the plan, then its checklist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Plan,
    Checklist,
}

/// A lock ends the backup, as it does on `main`: nothing of the wallet, its plan or what was
/// checked stays (the Backups record keeps what the person did, on its own). Nothing the backup
/// holds is a secret that stays on screen across a step, so what a hide takes off is none.
impl AtLock for BackUp {
    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.end();
    }
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<BackUp>;

impl BackUp {
    pub(crate) fn new() -> BackUp {
        BackUp {
            wallet: None,
            from: None,
            stage: Stage::Plan,
            answers: Answers::default(),
            shape: Shape {
                paths: Vec::new(),
                m: 1,
                keys: 1,
                seeds: Vec::new(),
                splits: false,
                vaults: 0,
                seed_alone_fails: false,
                text_files: false,
                silent: false,
                said: false,
            },
            mapped: None,
            fps: Vec::new(),
            parts: Vec::new(),
            marks: Marks::default(),
            rows: Vec::new(),
            open: None,
        }
    }

    pub(crate) fn wallet(&self) -> Option<WalletId> {
        self.wallet
    }

    /// Whether the backup was begun from the wallet just made: its card says what comes then.
    pub(crate) fn after_create(&self) -> bool {
        matches!(self.from, Some(From::Create))
    }

    pub(crate) fn stage(&self) -> Stage {
        self.stage
    }

    pub(crate) fn set_stage(&mut self, stage: Stage) {
        self.stage = stage;
        self.open = None;
    }

    pub(crate) fn answers(&self) -> &Answers {
        &self.answers
    }

    pub(crate) fn shape(&self) -> &Shape {
        &self.shape
    }

    pub(crate) fn mapped(&self) -> Option<&Mapped> {
        self.mapped.as_ref()
    }

    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub(crate) fn open_row(&self) -> Option<usize> {
        self.open
    }

    #[cfg(test)]
    pub(crate) fn marks(&self) -> &Marks {
        &self.marks
    }

    pub(crate) fn marks_mut(&mut self) -> &mut Marks {
        &mut self.marks
    }

    /// How many parts seed `i`'s Seed XOR set has in the session, none where it has no set.
    pub(crate) fn parts_of(&self, i: usize) -> usize {
        self.parts.get(i).copied().unwrap_or(0)
    }

    /// Seed `i`'s Seed XOR set has `n` parts, as a set just made says.
    pub(crate) fn set_part_count(&mut self, i: usize, n: usize) {
        if let Some(slot) = self.parts.get_mut(i) {
            *slot = n;
        }
    }

    /// Opens row `n`, or closes the open one.
    pub(crate) fn set_open(&mut self, n: Option<usize>) {
        self.open = n;
    }

    /// The first row not done: the rows after it wait for it.
    pub(crate) fn waiting(&self) -> Option<usize> {
        checklist::waiting(&self.rows)
    }

    pub(crate) fn reachable(&self, n: usize) -> bool {
        checklist::reachable(&self.rows, n)
    }

    pub(crate) fn all_done(&self) -> bool {
        self.waiting().is_none()
    }

    /// Takes up wallet `id`: its shape, the plan's answers it starts from and its checklist.
    /// False where the wallet is not loaded.
    pub(crate) fn begin(&mut self, id: WalletId, from: From, cx: &Ctx<'_>) -> bool {
        *self = BackUp::new();
        self.wallet = Some(id);
        self.from = Some(from);
        if !self.read_shape(&cx.view) {
            *self = BackUp::new();
            return false;
        }
        self.answers = Answers::defaults(&self.shape);
        let (xor, slip39) = self.set_facts(&cx.view);
        sets::sync_placed(&mut self.answers, &self.shape, &xor, &slip39);
        self.rebuild(cx);
        true
    }

    /// The shape and the seeds as the session's keys are now. False where the wallet is gone.
    fn read_shape(&mut self, view: &View<'_>) -> bool {
        let Some(wallet) = self.wallet.and_then(|id| view.session.wallet(id)) else {
            return false;
        };
        self.shape = shape_of(view, wallet);
        self.fps = seed_fingerprints(&wallet.policy);
        self.parts = self
            .fps
            .iter()
            .map(|&fp| {
                kept_key(view, fp)
                    .and_then(|k| k.xor.as_ref())
                    .map_or(0, |x| x.parts.len())
            })
            .collect();
        true
    }

    /// Each seed's Seed XOR and SLIP-39 set, where its key is here and keeps one: what the plan
    /// takes as paper parts.
    pub(crate) fn set_facts(
        &self,
        view: &View<'_>,
    ) -> (
        Vec<Option<faraday_vault::xor::XorFacts>>,
        Vec<Option<faraday_vault::slip39::Slip39Facts>>,
    ) {
        let key = |fp: &Fingerprint| kept_key(view, *fp);
        (
            self.fps
                .iter()
                .map(|fp| key(fp).and_then(|k| k.xor.clone()))
                .collect(),
            self.fps
                .iter()
                .map(|fp| key(fp).and_then(|k| k.slip39.clone()))
                .collect(),
        )
    }

    /// Works the plan's map and the checklist out again, after the answers or the keys changed.
    /// An open row that is no longer the next to do closes.
    pub(crate) fn rebuild(&mut self, cx: &Ctx<'_>) {
        let mapped = Mapped::of(cx.compute, &self.shape, &self.answers);
        let cards = matches!(cx.view.facts.medium, faraday_port::values::Medium::SdCard);
        self.rows = checklist::rows(
            &self.shape,
            &self.answers,
            &mapped,
            &self.marks,
            &self.parts,
            cards,
        );
        self.mapped = Some(mapped);
        self.open = self.open.filter(|&n| checklist::reachable(&self.rows, n));
    }

    /// A key came or went: the shape is read again and the rows with it. False where the wallet
    /// is gone.
    pub(crate) fn keys_changed(&mut self, cx: &Ctx<'_>) -> bool {
        if !self.read_shape(&cx.view) {
            return false;
        }
        self.rebuild(cx);
        true
    }

    /// Replaces the plan's answers and works the checklist out again.
    pub(crate) fn set_answers(&mut self, answers: Answers, cx: &Ctx<'_>) {
        self.answers = answers;
        self.rebuild(cx);
    }

    /// Recomputes the rows' done marks from what was done, without working the map out again.
    pub(crate) fn remark(&mut self) {
        for r in &mut self.rows {
            r.done = checklist::done(r.item, &self.marks, &self.parts);
        }
        self.open = self.open.filter(|&n| checklist::reachable(&self.rows, n));
    }

    /// Ends the backup: nothing of the wallet stays.
    pub(crate) fn end(&mut self) {
        *self = BackUp::new();
    }
}
