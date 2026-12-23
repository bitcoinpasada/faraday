use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Ctx, Flow, HoldDone, Holds, Ticket, View, WaitingSet, WalletId};
use faraday_plan::{Answers, At, Edit, Item, Mapped, Shape, What, sets};
use faraday_present::FlowPress;
use faraday_present::board::Naming;

use crate::board::{BoardState, BoardView};
use crate::checklist::{self, Marks, Row};
use crate::codex32::Codex;
use crate::codex32::set::SetStep;
use crate::plain_files::{HeldFor, PlainAsk};
use crate::shape::{kept_key, seed_fingerprints, shape_of};
use crate::{From, Out, Press, Step};

/// The longest place name, in bytes.
const NAME_MOST: usize = 40;

/// Whether a vault is open: a place's name is typed only while one is, to be kept in it.
pub(crate) fn vault_open(view: &View<'_>) -> bool {
    view.vaults.open().ids().next().is_some()
}

/// What a backup under way holds that a lock loses and that is no secret: it is "something a
/// lock loses" (`Holds::session`) from its first change until the lock, and a lock puts back
/// what it started as.
pub(crate) struct Lost<T> {
    value: T,
    up: bool,
    fresh: fn() -> T,
}

impl<T> Lost<T> {
    fn new(fresh: fn() -> T) -> Lost<T> {
        Lost {
            value: fresh(),
            up: false,
            fresh,
        }
    }

    pub(crate) fn set(&mut self, value: T) {
        self.value = value;
        self.up = true;
    }

    /// Writes `value`; a write of the starting value to a field not yet changed holds nothing.
    pub(crate) fn put(&mut self, value: T)
    where
        T: PartialEq,
    {
        if !self.up && value == (self.fresh)() {
            self.value = value;
        } else {
            self.set(value);
        }
    }
}

impl<T> core::ops::Deref for Lost<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> core::ops::DerefMut for Lost<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.up = true;
        &mut self.value
    }
}

impl<T> AtLock for Lost<T> {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            session: self.up,
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.value = (self.fresh)();
        self.up = false;
    }
}

/// The flow's own state.
///
/// Its secrets are the codex32 items' strings (`codex`), the Krux code items' passphrases (`kef`)
/// and the copy items' seed or passphrase on show and typed back (`copy`), each `#[lock(typed)]`
/// in a wiping type of its own and wiped at a lock. A backup under
/// way is something a lock loses (A11): every field says so, and a lock ends the backup as it
/// does on `main`, where nothing of the wallet, its plan or what was checked stays (the Backups
/// record keeps what the person did, on its own).
#[derive(AtLock)]
pub struct BackUp {
    /// The wallet backed up.
    #[lock(session)]
    wallet: Lost<Option<WalletId>>,
    /// Where it was begun from.
    #[lock(session)]
    from: Lost<Option<From>>,
    /// Which stage the backup is at.
    #[lock(session)]
    stage: Lost<Stage>,
    /// The plan's answers.
    #[lock(session)]
    answers: Lost<Answers>,
    /// What the plan is for, as the session's keys leave it.
    #[lock(session)]
    shape: Lost<Shape>,
    /// [`BackUp::shape`] with each seed whose key was here in this backup, removed since or not: what
    /// the vaults of the plan are to hold does not change because a key is gone.
    #[lock(session)]
    kept: Lost<Shape>,
    /// The plan mapped: worked out when the answers or the shape change, read by `present`.
    #[lock(session)]
    mapped: Lost<Option<Mapped>>,
    /// The same for every key that was here in this backup, whether or not it is now.
    #[lock(session)]
    kept_mapped: Lost<Option<Mapped>>,
    /// The fingerprint of each seed of the wallet.
    #[lock(session)]
    fps: Lost<Vec<Fingerprint>>,
    /// What the person did that the plan does not show.
    #[lock(session)]
    marks: Lost<Marks>,
    /// The checklist's rows.
    #[lock(session)]
    rows: Lost<Vec<Row>>,
    /// The item whose card is open: by what it is, so that a change of rows moves no press onto
    /// another item.
    #[lock(session)]
    open: Lost<Option<Item>>,
    /// What the board holds between presses: the chip held, the menu, the empty sticks.
    #[lock(session)]
    board: Lost<BoardState>,
    /// A vault keeps the wallet's plan for the other key order, which the wallet does not read:
    /// read at Begin, and a Make is refused while it is so.
    #[lock(session)]
    other_order: Lost<bool>,
    /// The open vaults keep copies of the wallet's plan that differ: read at Begin and whenever
    /// the vaults change, and Lock and write is refused while it is so.
    #[lock(session)]
    plans_differ: Lost<bool>,
    /// The places' names the saved plan kept: written back with every save, so that a save never
    /// writes empty names over kept ones.
    #[lock(session)]
    names: Lost<Vec<String>>, // public text: a place's name and the plan's public text
    /// The place whose name is being typed, and its field.
    #[lock(session)]
    naming: Lost<Option<(usize, faraday_text_field::State)>>,
    /// A vault holds this backup's plan, saved at Make the checklist: later changes to it are
    /// saved too, as `main` saved them.
    #[lock(session)]
    saved: Lost<bool>,
    /// The wallet's flow is past its lock: paper and files stay as made. Set by the flow that
    /// writes the backup (`Own::PastLock`); a backup begun here is not.
    #[lock(session)]
    past_lock: Lost<bool>,
    /// The plan shown is that flow's (`Own::PlanNow`), and a change of it goes there.
    #[lock(session)]
    flow_plan: Lost<bool>,
    /// The edits the board made to the map since the plan was last saved, in order: the notes on
    /// the map follow them when it is saved.
    #[lock(session)]
    edits: Lost<Vec<Edit>>,
    /// The sets Make new parts replaced since the plan was last saved, by seed: the notes on their
    /// parts follow them to the kept old parts when it is saved.
    #[lock(session)]
    replaced: Lost<Vec<(usize, faraday_plan::xor::Xor)>>,
    /// How many of `replaced` the save sent and not yet answered carried.
    #[lock(session)]
    replaced_sent: Lost<usize>,
    /// The save sent and not yet answered: how many of the edits it carried, and whether a change
    /// came while it waited (held, and sent once when the answer comes: Rule A26).
    #[lock(session)]
    sending: Lost<Option<(usize, bool)>>,
    /// The files Lock and write made for the sticks, until each is in the Outbox.
    #[lock(session)]
    putting: Lost<Option<crate::stick_files::Putting>>,
    /// Those files, each asked of the Outbox: one live ask per thing of the plan, by its place among
    /// them.
    #[lock(session)]
    puts: WaitingSet<usize>,
    /// The holds kept for the seeds' files the plan has on sticks, each with the one file it is for.
    #[lock(session)]
    plain_holds: Lost<Vec<(HeldFor, HoldDone)>>,
    /// The hold asked for such a file.
    #[lock(session)]
    plain_asked: Lost<Option<PlainAsk>>,
    /// The last thing the board added to the map since the plan was last saved, and where.
    #[lock(session)]
    added: Lost<Option<(At, What)>>,
    /// The board as it is drawn: worked out when the plan, the keys or the board's state change.
    #[lock(session)]
    view: Lost<Option<BoardView>>,
    /// The strings placed on paper for each seed's codex32 set, by seed: what the codex32 item
    /// has to check.
    #[lock(session)]
    paper: Lost<Vec<Vec<usize>>>,
    /// What checking each seed's copies by hand asks for under the current plan, by seed: what
    /// the copy item's done mark is read against.
    #[lock(session)]
    copies: Lost<Vec<faraday_plan::CopyChecks>>,
    /// What the plan puts in each of its vaults, by vault: what a vault item's done mark is read
    /// against and what its Save into writes.
    #[lock(session)]
    wants: Lost<Vec<crate::vault::Planned>>,
    /// Each seed without its passphrase, by its number: the fingerprint of its words alone, the
    /// seed's name where it is not known. Kept once known, whatever becomes of the key.
    #[lock(session)]
    bases: Lost<Vec<faraday_text::Text>>,
    /// The vault item whose Save into waits for the vault owner's answer, with what it sent.
    #[lock(session)]
    saving_vault: Lost<Option<crate::vault::Saving>>,
    /// The open vaults Save into was pressed for in this backup, each with what it held before.
    #[lock(session)]
    saved_into: Lost<Vec<crate::vault::SavedInto>>,
    /// The sheet over a vault item whose Save into waits for what the seeds' records keep.
    #[lock(session)]
    keeping: Lost<Option<crate::vault::Keeping>>,
    /// The question whether to replace the strings a vault holds under the names of the plan's.
    #[lock(session)]
    replacing: Lost<Option<crate::vault::Replacing>>,
    /// What the person left out of the seeds' records in this backup, and the seeds asked about.
    #[lock(session)]
    keeps: Lost<faraday_present::keep::KeepLeft>,
    /// The codex32 items' strings, made here or typed back: secret, wiped at a lock.
    #[lock(typed)]
    codex: Codex,
    /// The Krux code items: the codes made and the open item's passphrases, wiped at a lock.
    #[lock(typed)]
    kef: crate::kef::Kef,
    /// The open copy item's seed or passphrase on show and its typed check: wiped at a lock.
    #[lock(typed)]
    copy: crate::copy::Copy,
    /// The Seed XOR parts just made of a seed, until they are put away: wiped at a lock.
    #[lock(typed)]
    split: crate::split::Split,
    /// The quick paper backup under way (`docs/BACKUP-FLOW.md` §19): the screen shown and what
    /// its presses left, none on the board's way.
    #[lock(session)]
    quick: Lost<Option<crate::quick::Quick>>,
    /// **Make a backup plan** was pressed on the quick paper backup: the wallet's backup is the
    /// board's for good, and Begin again opens on it.
    #[lock(session)]
    boarded: Lost<bool>,
    /// The kept old Seed XOR parts and SLIP-39 shares answered **Still kept** in this visit
    /// (`docs/BACKUP-FLOW.md` §17.26): their rows read so, and offer I destroyed it alone.
    #[lock(session)]
    old_answered: Lost<Vec<crate::old::Old>>,
}

/// The two stages of a wallet's backup (`wallet-backup.md`): the plan, then its checklist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Stage {
    #[default]
    Plan,
    Checklist,
}

fn empty_shape() -> Shape {
    Shape {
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
    }
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<BackUp>;

impl BackUp {
    /// The codex32 strings made or typed back are wiped (the page is left, A13).
    /// A page left: the codex32 strings on show are put away and their ask dropped, so a late
    /// answer opens nothing; what was typed and made is kept until a lock (A13).
    pub(crate) fn left_page(&mut self) {
        self.codex.put_away();
    }

    pub(crate) fn forget_typed(&mut self) {
        AtLock::at_lock(&mut self.codex);
        self.kef.put_away();
        self.copy.put_away();
        self.split.put_away();
    }

    pub(crate) fn new() -> BackUp {
        BackUp {
            wallet: Lost::new(|| None),
            from: Lost::new(|| None),
            stage: Lost::new(Stage::default),
            answers: Lost::new(Answers::default),
            shape: Lost::new(empty_shape),
            kept: Lost::new(empty_shape),
            mapped: Lost::new(|| None),
            kept_mapped: Lost::new(|| None),
            fps: Lost::new(Vec::new),
            marks: Lost::new(Marks::default),
            rows: Lost::new(Vec::new),
            open: Lost::new(|| None),
            board: Lost::new(BoardState::default),
            other_order: Lost::new(|| false),
            plans_differ: Lost::new(|| false),
            names: Lost::new(Vec::new),
            naming: Lost::new(|| None),
            saved: Lost::new(|| false),
            past_lock: Lost::new(|| false),
            flow_plan: Lost::new(|| false),
            edits: Lost::new(Vec::new),
            replaced: Lost::new(Vec::new),
            replaced_sent: Lost::new(|| 0),
            sending: Lost::new(|| None),
            putting: Lost::new(|| None),
            puts: WaitingSet::default(),
            plain_holds: Lost::new(Vec::new),
            plain_asked: Lost::new(|| None),
            added: Lost::new(|| None),
            view: Lost::new(|| None),
            paper: Lost::new(Vec::new),
            copies: Lost::new(Vec::new),
            wants: Lost::new(Vec::new),
            bases: Lost::new(Vec::new),
            saving_vault: Lost::new(|| None),
            saved_into: Lost::new(Vec::new),
            keeping: Lost::new(|| None),
            replacing: Lost::new(|| None),
            keeps: Lost::new(faraday_present::keep::KeepLeft::default),
            codex: Codex::default(),
            kef: crate::kef::Kef::default(),
            copy: crate::copy::Copy::default(),
            split: crate::split::Split::default(),
            quick: Lost::new(|| None),
            boarded: Lost::new(|| false),
            old_answered: Lost::new(Vec::new),
        }
    }

    /// Where it was begun from, as the finishing `Out` names it.
    pub(crate) fn finished(&self) -> Out {
        match *self.from {
            Some(From::Create) => Out::Finished(From::Create),
            Some(From::Wallet) => Out::Finished(From::Wallet),
            Some(From::Vault) => Out::Finished(From::Vault),
            Some(From::Restore) => Out::Finished(From::Restore),
            Some(From::Key(fp)) => Out::Finished(From::Key(fp)),
            None => Out::Leave(faraday_kernel::Ending::Finished),
        }
    }

    /// Where it was begun from.
    pub(crate) fn begun_from(&self) -> Option<From> {
        match *self.from {
            Some(From::Create) => Some(From::Create),
            Some(From::Wallet) => Some(From::Wallet),
            Some(From::Vault) => Some(From::Vault),
            Some(From::Restore) => Some(From::Restore),
            Some(From::Key(fp)) => Some(From::Key(fp)),
            None => None,
        }
    }

    /// The quick paper backup under way, none on the board's way.
    pub(crate) fn quick(&self) -> Option<&crate::quick::Quick> {
        (*self.quick).as_ref()
    }

    pub(crate) fn quick_mut(&mut self) -> Option<&mut crate::quick::Quick> {
        (*self.quick).as_mut()
    }

    pub(crate) fn set_quick(&mut self, quick: Option<crate::quick::Quick>) {
        self.quick.put(quick);
    }

    /// **Make a backup plan**: the backup is the board's for good.
    pub(crate) fn set_boarded(&mut self) {
        self.boarded.set(true);
    }

    /// Whether the quick paper backup under way was made the board's.
    pub(crate) fn boarded(&self) -> bool {
        *self.boarded
    }

    /// A vault keeps the wallet's plan for the other key order, which it does not read.
    pub(crate) fn other_order(&self) -> bool {
        *self.other_order
    }

    /// The open vaults keep copies of the wallet's plan that differ.
    pub(crate) fn plans_differ(&self) -> bool {
        *self.plans_differ
    }

    pub(crate) fn set_other_order(&mut self, on: bool) {
        self.other_order.set(on);
    }

    /// Where the places' names can be typed, and the field of the one being typed.
    pub(crate) fn naming<'s>(&'s self, view: &View<'_>) -> Naming<'s, FlowPress<Step, Press>> {
        Naming {
            open: vault_open(view),
            field: self.naming.as_ref().map(|(p, f)| (*p, f)),
            rename: |p| FlowPress::Own(Press::Rename(p)),
            at: |p| FlowPress::Own(Press::NameBox(p)),
            key: |t| FlowPress::Own(Press::NameKey(t)),
        }
    }

    /// The field of the name being typed, with its place.
    pub(crate) fn naming_mut(&mut self) -> Option<&mut (usize, faraday_text_field::State)> {
        self.naming.as_mut()
    }

    /// The place's name is typed: its field holds the name it has.
    pub(crate) fn name_open(&mut self, p: usize, cx: &Ctx<'_>) {
        use faraday_text_field::{Msg, Rules, State, update};
        let now = self.names.get(p).cloned().unwrap_or_default();
        let mut field = State::new(Rules::public().capped(NAME_MOST));
        let _ = update(
            &mut field,
            Msg::Fill(faraday_text::secret::SecretText::of(&now)),
            cx,
        );
        self.naming.set(Some((p, field)));
    }

    /// The name typing is over: with `keep`, the typed name is the place's.
    pub(crate) fn name_close(&mut self, keep: bool) {
        let Some((p, field)) = self.naming.take() else {
            return;
        };
        if keep {
            let mut names = self.names.to_vec();
            if names.len() <= p {
                names.resize(p + 1, String::new()); // public text: a place's name and the plan's public text
            }
            names[p] = field.read(0).text().trim().to_owned(); // public text: a place's name and the plan's public text
            self.names.set(names);
        }
    }

    /// The places' names the saved plan kept.
    #[rustfmt::skip]
    pub(crate) fn names(&self) -> &[String] { // public text: the places' names, as typed for public labels
        &self.names
    }

    /// Whether the plan was saved at Make the checklist.
    pub(crate) fn saved(&self) -> bool {
        *self.saved
    }

    pub(crate) fn set_saved(&mut self, on: bool) {
        self.saved.set(on);
    }

    /// A save goes out: held (and sent after the answer) where one is waiting. Whether it goes now.
    pub(crate) fn sending_begins(&mut self) -> bool {
        match *self.sending {
            Some((n, _)) => {
                self.sending.set(Some((n, true)));
                false
            }
            None => {
                self.sending.set(Some((self.edits.len(), false)));
                self.replaced_sent.set(self.replaced.len());
                true
            }
        }
    }

    /// Whether a save went out and its answer has not come.
    pub(crate) fn save_waiting(&self) -> bool {
        self.sending.is_some()
    }

    /// The save's answer came: whether a change was held while it waited, and how many edits it
    /// carried.
    pub(crate) fn sending_ends(&mut self) -> Option<(usize, bool)> {
        let was = *self.sending;
        if was.is_some() {
            self.sending.set(None);
        }
        was
    }

    /// The first `n` edits are in the vault now: the ones that came after are still to save.
    pub(crate) fn edits_saved_first(&mut self, n: usize) {
        let n = n.min(self.edits.len());
        let rest = self.edits[n..].to_vec();
        self.edits.set(rest);
        let n = (*self.replaced_sent).min(self.replaced.len());
        let rest = self.replaced[n..].to_vec();
        self.replaced.set(rest);
    }

    /// A place removed from the board takes its name with it, so the names after it stay on their
    /// own places.
    pub(crate) fn place_removed(&mut self, p: usize) {
        if p < self.names.len() {
            let mut names = self.names.to_vec();
            names.remove(p);
            self.names.set(names);
        }
    }

    /// The board's edits and the thing it added are in the vault now.
    pub(crate) fn edits_saved(&mut self) {
        self.edits.set(Vec::new());
        self.replaced.set(Vec::new());
        self.added.set(None);
    }

    /// Reads the open vaults again for a plan of the other key order, which a vault opened since
    /// Begin may keep, and for copies of the plan that differ.
    pub(crate) fn reread_other_order(&mut self, cx: &Ctx<'_>) {
        let Some(w) = (*self.wallet).and_then(|id| cx.view.session.wallet(id)) else {
            return;
        };
        let kept = crate::plan::kept(cx.compute, &cx.view, &w.policy, &self.shape);
        self.other_order.set(kept.other_order);
        self.plans_differ.set(kept.differ);
    }

    /// Whether Back up is open on wallet `id`.
    pub fn is_on(&self, id: WalletId) -> bool {
        self.wallet() == Some(id)
    }

    pub(crate) fn wallet(&self) -> Option<WalletId> {
        *self.wallet
    }

    /// Whether the backup was begun from the wallet just made: its card says what comes then.
    pub fn after_create(&self) -> bool {
        matches!(*self.from, Some(From::Create))
    }

    pub(crate) fn stage(&self) -> Stage {
        *self.stage
    }

    pub(crate) fn set_stage(&mut self, stage: Stage) {
        self.stage.put(stage);
        self.open.put(None);
        // The board's empty sticks, its menu and its list go when it is left.
        if stage != Stage::Plan {
            self.board.tidy();
        }
    }

    /// What the board holds between presses.
    pub fn board(&self) -> &BoardState {
        &self.board
    }

    pub(crate) fn board_mut(&mut self) -> &mut BoardState {
        &mut self.board
    }

    /// Whether the wallet's flow is past its lock.
    pub fn past_lock(&self) -> bool {
        *self.past_lock
    }

    pub(crate) fn set_past_lock(&mut self, past: bool) {
        self.past_lock.put(past);
    }

    /// Whether the plan shown is the one of the wallet's flow past its lock.
    pub(crate) fn flow_plan(&self) -> bool {
        *self.flow_plan
    }

    pub(crate) fn set_flow_plan(&mut self, its: bool) {
        self.flow_plan.put(its);
    }

    /// What the wallet's flow past its lock knows of each seed is known here, and then what is here
    /// now.
    pub(crate) fn take_shape(&mut self, shape: Shape, view: &View<'_>) {
        self.kept.set(shape.clone());
        self.shape.set(shape);
        // The wallet is loaded: its flow was found by it.
        let _ = self.read_shape(view);
    }

    /// The board as it is drawn, once the backup is begun.
    pub fn view(&self) -> Option<&BoardView> {
        (*self.view).as_ref()
    }

    pub(crate) fn set_view(&mut self, view: BoardView) {
        self.view.set(Some(view));
    }

    /// The edits the board made to the map since the plan was last saved.
    pub fn edits(&self) -> &[Edit] {
        &self.edits
    }

    /// The last thing the board added to the map since the plan was last saved, and where.
    pub fn added(&self) -> Option<(At, What)> {
        *self.added
    }

    /// The sets Make new parts replaced since the plan was last saved.
    pub(crate) fn replaced(&self) -> &[(usize, faraday_plan::xor::Xor)] {
        &self.replaced
    }

    /// Make new parts replaced seed `seed`'s set `old`: the notes follow it at the next save.
    pub(crate) fn note_replaced(&mut self, seed: usize, old: faraday_plan::xor::Xor) {
        self.replaced.push((seed, old));
    }

    /// The kept old parts and shares answered Still kept in this visit.
    pub(crate) fn old_answered(&self) -> &[crate::old::Old] {
        &self.old_answered
    }

    pub(crate) fn old_answered_mut(&mut self) -> &mut Vec<crate::old::Old> {
        &mut self.old_answered
    }

    pub(crate) fn note_edit(&mut self, edit: Edit) {
        self.edits.push(edit);
    }

    pub(crate) fn note_added(&mut self, at: At, what: What) {
        self.added.set(Some((at, what)));
    }

    /// The board's last press is undone: the first `edits` stay, and `added` is what it added last.
    pub(crate) fn edits_back(&mut self, edits: usize, added: Option<(At, What)>) {
        self.edits.truncate(edits);
        self.added.set(added);
    }

    /// Whether a Krux code can be made of seed `i`: 12 or 24 words of the English list, a lookup
    /// of what is kept beside the key (`docs/KEF.md` §6 on `main`).
    pub(crate) fn kef_offered(&self, view: &View<'_>, i: usize) -> bool {
        self.fps
            .get(i)
            .and_then(|&fp| kept_key(view, fp))
            .is_some_and(|k| k.kef_offered())
    }

    /// The bytes of seed `i`'s words, which the code holds.
    pub(crate) fn kef_plain(&self, i: usize, view: &View<'_>) -> usize {
        self.fps
            .get(i)
            .and_then(|&fp| kept_key(view, fp))
            .and_then(|k| k.word_count)
            .map_or(0, |n| usize::from(n) * 4 / 3)
    }

    /// The identifiers the codex32 forms of the plan in hand carry, lower case, for a set made
    /// elsewhere to take none of (`docs/CODEX32.md` §6.4.5). A lookup.
    #[must_use]
    pub fn codex32_identifiers(&self) -> Vec<[u8; 4]> {
        let lower = |id: [u8; 4]| id.map(|b| b.to_ascii_lowercase());
        self.answers
            .codex32
            .iter()
            .map(|form| lower(form.identifier))
            .collect()
    }

    pub(crate) fn answers(&self) -> &Answers {
        &self.answers
    }

    pub(crate) fn shape(&self) -> &Shape {
        &self.shape
    }

    /// What the plan is for, each seed whose key was here in this backup counted as here.
    pub(crate) fn kept_shape(&self) -> &Shape {
        &self.kept
    }

    /// Costs a map of the plan. The plan's places as the wallet's chart shows them.
    pub(crate) fn chart_now(&self, c: &Compute) -> faraday_present::plan_row::Backup {
        faraday_present::plan_row::mapped(
            c,
            (self.shape().clone(), (*self.fps).clone()),
            self.answers(),
            Vec::new(),
            &[],
        )
    }

    pub(crate) fn mapped(&self) -> Option<&Mapped> {
        (*self.mapped).as_ref()
    }

    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The place of the row whose card is open.
    pub(crate) fn open_row(&self) -> Option<usize> {
        (*self.open).and_then(|item| self.index_of(item))
    }

    /// The place of the row of `item`, none where the checklist does not list it.
    pub(crate) fn index_of(&self, item: Item) -> Option<usize> {
        self.rows.iter().position(|r| r.item == item)
    }

    pub(crate) fn marks(&self) -> &Marks {
        &self.marks
    }

    pub(crate) fn marks_mut(&mut self) -> &mut Marks {
        &mut self.marks
    }

    /// How many parts the plan's current Seed XOR set of seed `i` has, none where it has no set.
    pub(crate) fn parts_of(&self, i: usize) -> usize {
        self.answers.xor(i).map_or(0, |x| x.parts.len())
    }

    /// Opens row `n`, or closes the open one.
    pub(crate) fn set_open(&mut self, n: Option<usize>) {
        let item = n.and_then(|n| self.rows.get(n)).map(|r| r.item);
        if *self.open != item {
            self.codex.put_away();
            self.copy.put_away();
            self.keeping.put(None);
            self.replacing.put(None);
            // The parts made stay while the item open is of their seed, or none is: they come of
            // fresh randomness, and parts made again are another set.
            if let Some(seed) = item.and_then(crate::split::seed_of) {
                self.split.keep_of(seed);
            }
        }
        self.kef.open(BackUp::is_kef(item));
        self.open.put(item);
    }

    /// The first row not done: the rows after it wait for it.
    pub(crate) fn waiting(&self) -> Option<usize> {
        checklist::waiting(&self.rows)
    }

    /// Whether row `n` may open: every row before it done, or on the quick paper backup the
    /// copy and the Krux code before the templates' and the envelopes' marks
    /// ([`BackUp::quick_reaches`]).
    pub(crate) fn reachable(&self, n: usize) -> bool {
        checklist::reachable(&self.rows, n) || self.quick_reaches(n)
    }

    /// Whether every item is done and the plan keeps every seed and passphrase somewhere: a
    /// checklist with no items is no backup, so it is not done.
    pub(crate) fn all_done(&self) -> bool {
        !self.rows.is_empty() && self.waiting().is_none() && self.kept_nowhere().is_none()
    }

    /// The map of the plan for every key that was here in this backup.
    pub(crate) fn kept_mapped(&self) -> Option<&Mapped> {
        self.kept_mapped.as_ref()
    }

    /// Takes up wallet `id`: its shape, the plan's answers it starts from and its checklist.
    /// False where the wallet is not loaded.
    pub(crate) fn begin(&mut self, id: WalletId, from: From, cx: &Ctx<'_>) -> bool {
        let boarded = *self.wallet == Some(id) && *self.boarded;
        let checked = *self.wallet == Some(id) && self.copy_checked(0);
        self.end();
        if boarded {
            self.boarded.set(true);
        }
        self.wallet.set(Some(id));
        self.from.set(Some(from));
        if !self.read_shape(&cx.view) {
            self.end();
            return false;
        }
        // The last plan a vault saved for the wallet, else the defaults.
        let saved = (*self.wallet)
            .and_then(|id| cx.view.session.wallet(id))
            .map(|w| crate::plan::kept(cx.compute, &cx.view, &w.policy, &self.shape));
        self.other_order
            .set(saved.as_ref().is_some_and(|k| k.other_order));
        self.plans_differ
            .set(saved.as_ref().is_some_and(|k| k.differ));
        self.names
            .set(saved.as_ref().map(|k| k.names.clone()).unwrap_or_default());
        let had_plan = saved.as_ref().is_some_and(|k| k.answers.is_some());
        if let Some(k) = &saved {
            let mut shape = self.shape.clone();
            crate::plan::with_passphrases(&mut shape, &k.pass);
            self.kept.set(shape.clone());
            self.shape.set(shape);
        }
        let mut answers = match saved.and_then(|k| k.answers) {
            Some(mut a) => {
                self.kef_dropped(&cx.view, &mut a);
                a
            }
            None => {
                let mut answers = Answers::defaults(&self.shape);
                // A key with a codex32 set places that set: one string per place
                // (`docs/CODEX32.md` §9.5).
                let c32 = self.c32_sets(&cx.view);
                if c32.iter().any(Option::is_some) {
                    answers = faraday_plan::codex32::standard_over(
                        cx.compute,
                        &self.shape,
                        &c32,
                        answers,
                    );
                }
                answers
            }
        };
        let (xor, slip39) = self.set_facts(&cx.view);
        sets::sync_placed(&mut answers, &self.shape, &xor, &slip39);
        if had_plan {
            // A stored plan puts in its vaults only seeds whose keys were here when it was made: a
            // vault is to hold each of them whether or not its key is loaded now.
            let mut kept = self.kept.clone();
            for (i, seed) in kept.seeds.iter_mut().enumerate() {
                seed.here |= answers.vaults.iter().any(|row| row.get(i) == Some(&true));
            }
            self.kept.set(kept);
        }
        self.answers.set(answers);
        self.rebuild(cx);
        // Make a new wallet's and Restore's single key backed up as words opens on the quick
        // paper backup (`docs/BACKUP-FLOW.md` §19.1), unless it was made the board's.
        // Nor where its words were checked already.
        if !boarded && !checked && self.quick_takes(had_plan, &cx.view) {
            let name = (*self.wallet)
                .and_then(|id| cx.view.session.wallet(id))
                .map(|w| w.name.clone())
                .unwrap_or_default();
            self.quick_begin(name, cx);
        }
        true
    }

    /// A plan read back without the Krux code of a seed that is here and cannot have one (loaded
    /// another way since); a seed not here keeps its code (`main`'s `kef_dropped`).
    fn kef_dropped(&self, view: &View<'_>, answers: &mut Answers) {
        let refused = |i: usize| {
            self.fps
                .get(i)
                .and_then(|&fp| kept_key(view, fp))
                .is_some_and(|k| !k.kef_offered())
        };
        let Some(mut map) = answers.map.clone() else {
            return;
        };
        let holds = |m: &[faraday_plan::Spot]| m.iter().map(|s| s.holds.len()).sum::<usize>();
        let before = holds(&map);
        for spot in &mut map {
            spot.holds.retain(|(w, _)| match w {
                What::Written(c) if c.form == faraday_forms::Form::Krux => !refused(c.seed),
                _ => true,
            });
        }
        if holds(&map) != before {
            // A stick left with nothing on it is no stick of the plan, as after any edit.
            map.retain(|s| s.at != faraday_plan::At::Files || !s.holds.is_empty());
            answers.set_map(map);
        }
    }

    /// The shape and the seeds as the session's keys are now. False where the wallet is gone.
    fn read_shape(&mut self, view: &View<'_>) -> bool {
        let Some(wallet) = (*self.wallet).and_then(|id| view.session.wallet(id)) else {
            return false;
        };
        let mut shape = shape_of(view, wallet);
        // A seed whose key was removed since keeps what it has: its passphrase and its kind are
        // still what the plan keeps of it.
        for (seed, was) in shape.seeds.iter_mut().zip(&self.shape.seeds) {
            if !seed.here && seed.name == was.name {
                seed.passphrase |= was.passphrase;
                seed.electrum |= was.electrum;
            }
        }
        // Its copies are no longer asked for, and the vaults of the plan are to hold it all the same.
        let mut kept = shape.clone();
        for (seed, was) in kept.seeds.iter_mut().zip(&self.kept.seeds) {
            seed.here |= was.here && seed.name == was.name;
            // A key without words, which a vault alone holds, is one of the plan's as much.
            seed.shares |= was.shares && seed.name == was.name && !seed.here;
        }
        self.kept.set(kept);
        self.shape.set(shape);
        self.fps.set(seed_fingerprints(&wallet.policy));
        true
    }

    /// Each seed's codex32 set, where its key here keeps one.
    pub(crate) fn c32_sets(
        &self,
        view: &View<'_>,
    ) -> Vec<Option<faraday_vault::codex32::SetFacts>> {
        self.fps
            .iter()
            .map(|fp| kept_key(view, *fp).and_then(|k| k.codex32.clone()))
            .collect()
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
        let mut paper: Vec<Vec<usize>> = (0..self.shape.seeds.len())
            .map(|i| faraday_plan::codex32::paper_strings(&self.answers, &mapped, i))
            .collect();
        let copies = self.copy_asks(&mapped, &cx.view);
        self.bases.set(self.bases_now(cx));
        let kept = Mapped::of(cx.compute, &self.kept, &self.answers);
        let wants = self.vault_plans(&kept, cx);
        self.wants.set(wants);
        // A string a vault lacks that is not here either is typed in its set's item too, whether or
        // not the plan has the set on paper.
        let typed = self.strings_to_type(&cx.view);
        for &(i, j) in &typed {
            if let Some(of) = paper.get_mut(i).filter(|of| !of.contains(&j)) {
                of.push(j);
            }
        }
        let whole = self.vaults_whole();
        let cards = matches!(cx.view.facts.medium, faraday_port::values::Medium::SdCard);
        let asks = checklist::Asks {
            plan: &self.answers,
            paper: &paper,
            copies: &copies,
            vaults: &whole,
        };
        let rows = checklist::rows(
            &self.shape,
            &self.answers,
            &mapped,
            &self.marks,
            asks,
            cards,
        );
        let rows = if *self.kept == *self.shape {
            rows
        } else {
            // The vaults and their sticks as the plan has them with every key it had here.
            let asks = checklist::Asks {
                plan: &self.answers,
                paper: &paper,
                copies: &copies,
                vaults: &whole,
            };
            let all = checklist::rows(&self.kept, &self.answers, &kept, &self.marks, asks, cards);
            let listed = |i: Item| rows.iter().any(|r| r.item == i);
            let of = |r: &Row| matches!(r.item, Item::Vault(_) | Item::Sticks) || listed(r.item);
            all.into_iter().filter(of).collect()
        };
        let mut rows = rows;
        for &(i, _) in &typed {
            let item = Item::Codex32(i);
            if !rows.iter().any(|r| r.item == item) {
                let at = rows.iter().position(|r| matches!(r.item, Item::Vault(_)));
                let row = Row {
                    item,
                    done: checklist::done(item, &self.marks, asks),
                    title: checklist::title(item, &self.shape, &self.answers, &mapped, cards),
                };
                rows.insert(at.unwrap_or(rows.len()), row);
            }
        }
        self.kept_mapped.set(Some(kept));
        self.paper.set(paper);
        self.copies.set(copies);
        self.rows.set(rows);
        self.mapped.set(Some(mapped));
        self.holds_prune();
        // The files the plan now asks for, read against the Outbox as it stands.
        self.files_reread(cx);
        self.keep_open();
        self.board_refresh(cx);
    }

    /// What checking each seed's copies by hand asks for under the plan's map `mapped`: by the
    /// forms the map copies it in, whether a camera is listed and whether its words are English.
    fn copy_asks(&self, mapped: &Mapped, view: &View<'_>) -> Vec<faraday_plan::CopyChecks> {
        let camera = !view.facts.cameras.is_empty();
        (0..self.shape.seeds.len())
            .map(|i| {
                let english = self
                    .fps
                    .get(i)
                    .and_then(|fp| view.session.keys().find(*fp))
                    .is_some_and(|k| k.language == faraday_bip::bip39::Language::English);
                faraday_plan::copy_forms_on(mapped, i).checks(camera, english)
            })
            .collect()
    }

    /// What the copies ask for, read again from the view as it is (a camera listed since): at a
    /// match, so the done mark reads what Scan my copy was offered against.
    pub(crate) fn recheck_copies(&mut self, view: &View<'_>) {
        if let Some(mapped) = (*self.mapped).as_ref() {
            let copies = self.copy_asks(mapped, view);
            self.copies.set(copies);
        }
    }

    /// The open item closes once it is no longer listed or no longer the next to do.
    fn keep_open(&mut self) {
        if self.open.is_some() && self.open_row().is_none_or(|n| !self.reachable(n)) {
            self.codex.put_away();
            self.copy.put_away();
            self.open.set(None);
        }
    }

    /// Costs what `vaults_reread` costs. A key came or went: the shape is read again, what the vaults
    /// saved into hold and the rows with it. False where the wallet
    /// is gone.
    pub(crate) fn keys_changed(&mut self, cx: &Ctx<'_>) -> bool {
        if !self.read_shape(&cx.view) {
            return false;
        }
        // What a vault holds is read against the keys: which of its secrets are held here too, and
        // which are others than the ones here.
        self.vaults_reread(cx);
        self.rebuild(cx);
        true
    }

    /// Replaces the plan's answers and works the checklist out again. A Krux code checked while
    /// it was off Paper and put on Paper now, with a camera listed, is to check again: its drawn
    /// copy is yet to be scanned (with no camera it stays checked).
    pub(crate) fn set_answers(&mut self, answers: Answers, cx: &Ctx<'_>) {
        let seeds = self.shape.seeds.len();
        let before: Vec<bool> = (0..seeds).map(|i| self.kef_on_paper(i)).collect();
        let papers = self.passphrase_papers();
        self.answers.set(answers);
        self.rebuild(cx);
        self.papers_changed(&papers);
        let camera = !cx.view.facts.cameras.is_empty();
        let unscanned: Vec<usize> = (0..seeds)
            .filter(|&i| camera && !before[i] && self.kef_on_paper(i) && !self.kef().scanned(i))
            .collect();
        if self.marks().kef.iter().any(|i| unscanned.contains(i)) {
            self.marks_mut().kef.retain(|i| !unscanned.contains(i));
            self.remark();
        }
    }

    /// The hold kept for `file`.
    pub(crate) fn plain_hold(&self, file: &HeldFor) -> Option<&HoldDone> {
        let mut holds = self.plain_holds.iter();
        holds.find(|(f, _)| f == file).map(|(_, hold)| hold)
    }

    /// How many holds are kept.
    #[cfg(test)]
    pub(crate) fn plain_held_count(&self) -> usize {
        self.plain_holds.len()
    }

    /// A hold held for `file` is kept.
    pub(crate) fn plain_held(&mut self, file: HeldFor, hold: HoldDone) {
        self.plain_holds.push((file, hold));
    }

    /// The holds of the files `stays` says stay; the others go.
    pub(crate) fn plain_holds_keep(&mut self, stays: impl Fn(&HeldFor) -> bool) {
        if !self.plain_holds.is_empty() {
            self.plain_holds.retain(|(f, _)| stays(f));
        }
    }

    /// The hold asked for now.
    pub(crate) fn plain_asked(&self) -> Option<&PlainAsk> {
        self.plain_asked.as_ref()
    }

    pub(crate) fn set_plain_asked(&mut self, ask: Option<PlainAsk>) {
        self.plain_asked.set(ask);
    }

    pub(crate) fn take_plain_asked(&mut self) -> Option<PlainAsk> {
        self.plain_asked.as_ref()?;
        self.plain_asked.take()
    }

    /// A Lock and write puts its files in the Outbox: what it is to hand over, and the asks.
    pub(crate) fn putting_begins(
        &mut self,
        putting: crate::stick_files::Putting,
    ) -> &mut WaitingSet<usize> {
        self.putting.set(Some(putting));
        self.puts.forget_all();
        &mut self.puts
    }

    /// Whether a file a Lock and write put is not answered yet.
    pub(crate) fn putting(&self) -> bool {
        self.puts.any()
    }

    /// The answer to one ask, `None` for one of an earlier Lock and write: which it was, and what is
    /// under way.
    pub(crate) fn put_answered(
        &mut self,
        ticket: Ticket,
    ) -> Option<(usize, crate::stick_files::Putting)> {
        let at = self.puts.take(ticket)?;
        let putting = self.putting.take();
        // Emptied, it would still read as something a lock loses.
        self.putting = Lost::new(|| None);
        Some((at, putting?))
    }

    /// The same put back, for the answers still to come.
    pub(crate) fn putting_goes_on(&mut self, putting: crate::stick_files::Putting) {
        self.putting.set(Some(putting));
    }

    /// The places that keep each seed's passphrase on paper.
    fn passphrase_papers(&self) -> Vec<Vec<usize>> {
        let seeds = 0..self.shape.seeds.len();
        seeds
            .map(|i| self.copy_places(What::Passphrase(i)))
            .collect()
    }

    /// The plan changed from one with the passphrases on paper at `was`. One whose key is not here is
    /// not listed to be checked again, so a paper the change moved is no longer the one typed back.
    fn papers_changed(&mut self, was: &[Vec<usize>]) {
        if self.past_lock() {
            return;
        }
        let now = self.passphrase_papers();
        let changed = |i: usize| {
            let here = self.shape.seeds.get(i).is_some_and(|s| s.here);
            !here && was.get(i) != now.get(i)
        };
        let marked = self.marks().phrased.iter().copied();
        let gone: Vec<usize> = marked.filter(|&i| changed(i)).collect();
        if !gone.is_empty() {
            self.marks_mut().phrased.retain(|i| !gone.contains(i));
            self.remark();
        }
    }

    /// Recomputes the rows' done marks from what was done, without working the map out again.
    pub(crate) fn remark(&mut self) {
        let whole = self.vaults_whole();
        for r in self.rows.iter_mut() {
            let asks = checklist::Asks {
                plan: &self.answers,
                paper: &self.paper,
                copies: &self.copies,
                vaults: &whole,
            };
            r.done = checklist::done(r.item, &self.marks, asks);
        }
        self.keep_open();
    }

    /// The strings placed on paper for seed `i`'s codex32 set.
    pub(crate) fn paper_of(&self, i: usize) -> &[usize] {
        self.paper.get(i).map_or(&[], Vec::as_slice)
    }

    /// The vault item whose Save into waits for its answer, with what it sent.
    pub(crate) fn saving_vault(&self) -> Option<&crate::vault::Saving> {
        self.saving_vault.as_ref()
    }

    pub(crate) fn set_saving_vault(&mut self, to: Option<crate::vault::Saving>) {
        self.saving_vault.set(to);
    }

    /// The open vaults Save into was pressed for in this backup.
    pub(crate) fn saved_into(&self) -> &[crate::vault::SavedInto] {
        &self.saved_into
    }

    pub(crate) fn saved_into_mut(&mut self) -> &mut Lost<Vec<crate::vault::SavedInto>> {
        &mut self.saved_into
    }

    /// The sheet that asks what the seeds' records keep, while the vault item it is over is open.
    pub(crate) fn keeping(&self) -> Option<&crate::vault::Keeping> {
        self.keeping
            .as_ref()
            .filter(|k| *self.open == Some(Item::Vault(k.vault)))
    }

    /// The question whether to replace strings, while the vault item it is over is open.
    pub(crate) fn replacing(&self) -> Option<&crate::vault::Replacing> {
        self.replacing
            .as_ref()
            .filter(|r| *self.open == Some(Item::Vault(r.vault)))
    }

    pub(crate) fn set_replacing(&mut self, asked: Option<crate::vault::Replacing>) {
        self.replacing.put(asked);
    }

    pub(crate) fn keeping_mut(&mut self) -> &mut Lost<Option<crate::vault::Keeping>> {
        &mut self.keeping
    }

    /// What was left out of the seeds' records in this backup.
    pub(crate) fn keeps(&self) -> &faraday_present::keep::KeepLeft {
        &self.keeps
    }

    pub(crate) fn keeps_mut(&mut self) -> &mut Lost<faraday_present::keep::KeepLeft> {
        &mut self.keeps
    }

    /// How many vaults the plan has, by the highest number.
    pub(crate) fn vaults_planned(&self) -> usize {
        self.wants.len()
    }

    /// What the plan puts in its vault `v`.
    pub(crate) fn want(&self, v: usize) -> &[faraday_kernel::vaults::Need] {
        self.wants.get(v).map_or(&[], |p| p.needs.as_slice())
    }

    /// What the plan keeps out of its vault `v`.
    pub(crate) fn barred(&self, v: usize) -> Option<&faraday_kernel::vaults::Bars> {
        self.wants.get(v).map(|p| &p.bars)
    }

    /// Each seed without its passphrase, by its number.
    pub(crate) fn bases(&self) -> &[faraday_text::Text] {
        &self.bases
    }

    /// The fingerprint of seed `i`.
    pub(crate) fn fingerprint_of(&self, i: usize) -> Option<Fingerprint> {
        self.fps.get(i).copied()
    }

    pub(crate) fn codex(&self) -> &Codex {
        &self.codex
    }

    /// Whether the page's press draws the system's randomness: a codex32 set being rotated, at
    /// **Make the new set** (`docs/OWN-RANDOMNESS.md` §8.1 row 12).
    #[must_use]
    pub fn draws_at_press(&self) -> bool {
        self.open_codex()
            .and_then(|i| self.codex.item(i))
            .is_some_and(|s| matches!(s.set(), SetStep::Scheme(..)))
    }

    pub(crate) fn codex_mut(&mut self) -> &mut Codex {
        &mut self.codex
    }

    pub(crate) fn kef(&self) -> &crate::kef::Kef {
        &self.kef
    }

    pub(crate) fn kef_mut(&mut self) -> &mut crate::kef::Kef {
        &mut self.kef
    }

    pub(crate) fn copy(&self) -> &crate::copy::Copy {
        &self.copy
    }

    pub(crate) fn split(&self) -> &crate::split::Split {
        &self.split
    }

    pub(crate) fn split_mut(&mut self) -> &mut crate::split::Split {
        &mut self.split
    }

    pub(crate) fn copy_mut(&mut self) -> &mut crate::copy::Copy {
        &mut self.copy
    }

    /// The codex32 item whose card is open, by its seed.
    pub(crate) fn open_codex(&self) -> Option<usize> {
        match (*self.open)? {
            Item::Codex32(i) => Some(i),
            _ => None,
        }
    }

    /// Ends the backup: nothing of the wallet stays. The files a Lock and write is putting in the Outbox
    /// are waited for, to go again: an answer is no other backup's.
    pub(crate) fn end(&mut self) {
        let left = self.putting.take().filter(|_| self.puts.any());
        let puts = match left {
            Some(_) => core::mem::take(&mut self.puts),
            None => self.puts.carry(),
        };
        *self = BackUp::new();
        self.puts = puts;
        // Set to nothing, an ended backup would still read as something a lock loses.
        if let Some(left) = left {
            self.putting.set(Some(left.left()));
        }
    }
}
