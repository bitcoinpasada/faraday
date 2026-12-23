//! The quick paper backup (`docs/BACKUP-FLOW.md` §19): a single key backed up as words, begun
//! from Make a new wallet or Restore's Back up this wallet, opens on the checklist of Paper only
//! (made as Make the checklist makes it) and goes through it as screens of its own: **Make a copy**
//! and **Check my copy** (the copy item's two halves), the Krux code's card where it was added,
//! and the end card. Check my copy's match records the blank templates' and the envelopes'
//! presses, so the checklist is complete there; **Make a backup plan** opens the board on the plan
//! as it stands, and the backup is the board's from then on.

use faraday_kernel::{Ctx, FlowFx, View};
use faraday_plan::{At, Item, What};
use faraday_text::Text;

use crate::board::{Chip, Ready, Thing, Zone, map_edit};
use crate::copy::{Of, Shows};
use crate::state::Stage;
use crate::{BackUp, From, Out, QuickPress, Refusal};

/// Which of the quick paper backup's screens is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuickAt {
    /// **Make a copy**: the seed behind Show the seed.
    Copy,
    /// **Check my copy**: the seed typed back.
    Check,
    /// The Krux code's card, after Check my copy where **Krux code** was pressed.
    Kef,
    /// The end card.
    End,
}

/// The quick paper backup under way: no secret, only the screen shown and what its presses left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Quick {
    /// The screen shown, and the one Continue the backup opens again.
    pub(crate) at: QuickAt,
    /// The seed (or its SeedQR) was shown on Make a copy: **I wrote them down** goes on from then.
    pub(crate) shown: bool,
    /// The Blank template sheet is open: a line or two, so every opening starts at its top.
    pub(crate) sheet: bool,
    /// The wallet's first receive address, worked out as the checklist completes, for the end
    /// card's row.
    pub(crate) receive: Option<Text>,
    /// The checklist's completion was told (`Out::Complete`).
    pub(crate) told: bool,
    /// The wallet's name, as the end card's title names it.
    pub(crate) name: Text,
}

impl BackUp {
    /// Whether the wallet just begun takes the quick paper backup (`docs/BACKUP-FLOW.md` §19.1):
    /// begun from Make a new wallet, Restore or a key's Back up this key, with no plan a vault keeps for it (`had_plan`);
    /// one key whose words are here, with no passphrase, whose seed alone gives the wallet back
    /// ([`faraday_plan::Shape::words_alone`]); no vault set up before; and the key backed up as
    /// words, with no codex32, Seed XOR or SLIP-39 set of its own.
    pub(crate) fn quick_takes(&self, had_plan: bool, view: &View<'_>) -> bool {
        if !matches!(
            self.begun_from(),
            Some(From::Create | From::Restore | From::Key(_))
        ) || had_plan
        {
            return false;
        }
        if crate::brk("a_single_key_from_create_or_restore_opens_on_make_a_copy") {
            return false;
        }
        let shape = self.shape();
        if !shape.words_alone() || shape.vaults > 0 {
            return false;
        }
        let (xor, slip39) = self.set_facts(view);
        xor.iter().all(Option::is_none)
            && slip39.iter().all(Option::is_none)
            && self.c32_sets(view).iter().all(Option::is_none)
    }

    /// The quick paper backup begins: the plan Paper only builds for the wallet, made into its
    /// checklist, and Make a copy open on the seed's copy.
    pub(crate) fn quick_begin(&mut self, name: Text, cx: &Ctx<'_>) {
        self.set_quick(Some(Quick {
            at: QuickAt::Copy,
            shown: false,
            sheet: false,
            receive: None,
            told: false,
            name,
        }));
        let answers = Ready::PaperOnly.answers(self.shape());
        self.set_answers(answers, cx);
        self.set_stage(Stage::Checklist);
        self.quick_open(cx);
    }

    /// The item of the screen shown is the one open: the seed's copy on Make a copy and Check my
    /// copy (its typed check open again on Check my copy, where leaving wiped it), the Krux
    /// code's on its card, none at the end.
    pub(crate) fn quick_open(&mut self, cx: &Ctx<'_>) {
        let Some(at) = self.quick().map(|q| q.at) else {
            return;
        };
        let item = match at {
            QuickAt::Copy | QuickAt::Check => Some(Item::Copy(0)),
            QuickAt::Kef => Some(Item::KefCode(0)),
            QuickAt::End => None,
        };
        let n = item.and_then(|i| self.index_of(i));
        if self.open_row() != n {
            self.set_open(n);
        }
        let of = Of::Words(0);
        if at == QuickAt::Check && !self.quick_copied() && self.copy().check(of).is_none() {
            self.copy_forward(of, cx);
        }
    }

    /// Whether the seed's copy is done: Check my copy matched.
    pub(crate) fn quick_copied(&self) -> bool {
        self.row_done(Item::Copy(0))
    }

    /// Whether `item`'s row is done.
    fn row_done(&self, item: Item) -> bool {
        self.index_of(item)
            .and_then(|n| self.rows().get(n))
            .is_some_and(|r| r.done)
    }

    /// Whether the plan holds the seed's Krux code: its card follows Check my copy.
    pub(crate) fn quick_has_kef(&self) -> bool {
        self.index_of(Item::KefCode(0)).is_some()
    }

    /// Whether row `n` opens on the quick paper backup though an item before it is not done: the
    /// blank templates and the envelopes are recorded at the match, so the copy opens first, and
    /// the Krux code once the copy is done.
    pub(crate) fn quick_reaches(&self, n: usize) -> bool {
        if self.quick().is_none() {
            return false;
        }
        let rows = self.rows();
        rows.get(n)
            .is_some_and(|r| matches!(r.item, Item::Copy(_) | Item::KefCode(_)))
            && rows[..n]
                .iter()
                .all(|r| r.done || matches!(r.item, Item::Templates | Item::Envelopes))
    }

    /// **I wrote them down** (Make a copy's Continue): refused until the seed was shown.
    pub(crate) fn quick_wrote_refusal(&self) -> Option<Refusal> {
        match self.quick() {
            Some(q)
                if q.at == QuickAt::Copy
                    && !q.shown
                    && !crate::brk("i_wrote_them_down_waits_for_the_seed_shown") =>
            {
                Some(Refusal::SeedNotShown)
            }
            _ => None,
        }
    }

    /// The quick paper backup's own Continue: **I wrote them down** hides the seed and opens Check
    /// my copy; once matched, **Next** opens the Krux code's card or **Done** the end card; the
    /// Krux code's card, its item done, goes on to the end card. `None` where the open item's
    /// own Continue goes on (the check's, the Krux code's Make and Check, the end's Done).
    pub(crate) fn quick_forward(
        &mut self,
        cx: &Ctx<'_>,
    ) -> Option<Result<FlowFx<BackUp>, Refusal>> {
        let at = self.quick()?.at;
        let to = match at {
            QuickAt::Copy => {
                if let Some(why) = self.quick_wrote_refusal() {
                    return Some(Err(why));
                }
                QuickAt::Check
            }
            QuickAt::Check if self.quick_copied() && self.quick_has_kef() => QuickAt::Kef,
            QuickAt::Check if self.quick_copied() => QuickAt::End,
            QuickAt::Kef if self.row_done(Item::KefCode(0)) => QuickAt::End,
            QuickAt::Check | QuickAt::Kef | QuickAt::End => return None,
        };
        self.quick_go(to, cx);
        Some(Ok(FlowFx::<BackUp>::none()))
    }

    /// Whether the quick paper backup's own Continue is the one at the foot (`quick_forward`).
    pub(crate) fn quick_onward(&self) -> bool {
        match self.quick().map(|q| q.at) {
            Some(QuickAt::Copy) => true,
            Some(QuickAt::Check) => self.quick_copied(),
            Some(QuickAt::Kef) => self.row_done(Item::KefCode(0)),
            Some(QuickAt::End) | None => false,
        }
    }

    /// Goes to screen `to`, its item open.
    fn quick_go(&mut self, to: QuickAt, cx: &Ctx<'_>) {
        if let Some(q) = self.quick_mut() {
            q.at = to;
            q.sheet = false;
        }
        self.quick_open(cx);
    }

    /// After a step: Show the seed pressed on Check my copy wiped the check, and Make a copy is
    /// back; the seed or its SeedQR on show lets **I wrote them down** go on.
    pub(crate) fn quick_follow(&mut self) {
        let Some(at) = self.quick().map(|q| q.at) else {
            return;
        };
        let of = Of::Words(0);
        let back = !crate::brk("show_the_seed_on_check_my_copy_goes_back_to_make_a_copy")
            && at == QuickAt::Check
            && !self.quick_copied()
            && self.copy().check(of).is_none()
            && self.copy().reveal().asked(Shows::Text(of));
        let shown = self.copy().shown(of).is_some() || self.copy().qr().is_some();
        if let Some(q) = self.quick_mut() {
            if back {
                q.at = QuickAt::Copy;
                q.shown = false;
            }
            if shown && q.at == QuickAt::Copy {
                q.shown = true;
            }
        }
    }

    /// A press on one of the quick paper backup's controls.
    pub(crate) fn quick_press(&mut self, p: QuickPress, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let Some(at) = self.quick().map(|q| q.at) else {
            return none;
        };
        let of = Of::Words(0);
        match p {
            // The board, on the plan as it stands: nothing done is undone, and the backup is the
            // board's from now on.
            QuickPress::Plan => {
                self.set_quick(None);
                if !crate::brk("make_a_backup_plan_opens_the_board_for_good") {
                    self.set_boarded();
                }
                self.set_open(None);
                self.set_stage(Stage::Plan);
                self.board_refresh(cx);
                none
            }
            // The code joins the plan at the place, as the seed chip's Krux code… menu puts it
            // there; its card follows Check my copy.
            QuickPress::Kef
                if at == QuickAt::Copy
                    && !self.quick_has_kef()
                    && self.kef_offered(&cx.view, 0) =>
            {
                let _ = self.board_put(Chip::List(Thing::Kef(0)), Zone::Paper(0), cx);
                self.quick_open(cx);
                none
            }
            // The SeedQR joins the place's copy, and shows behind its own device check.
            QuickPress::SeedQr if at == QuickAt::Copy && self.quick_seedqr_offered(&cx.view) => {
                if !self.copy_forms(of).seedqr {
                    self.board_change(cx, &|a, shape| {
                        map_edit(a, shape, |m| {
                            faraday_plan::with_added(&m, At::Place(0), What::seed_qr(0))
                        });
                    });
                    self.quick_open(cx);
                }
                match self.copy_mut().press_show(Shows::SeedQr(0)) {
                    Some(gate) => none.out(Out::Reveal(gate)),
                    None => none,
                }
            }
            QuickPress::Template if matches!(at, QuickAt::Copy | QuickAt::Check) => {
                if let Some(q) = self.quick_mut() {
                    q.sheet = true;
                }
                none
            }
            QuickPress::Close => {
                if let Some(q) = self.quick_mut() {
                    q.sheet = false;
                }
                none
            }
            QuickPress::Receive if at == QuickAt::End && !self.quick_receive_held(&cx.view) => {
                match self.quick().and_then(|q| q.receive.clone()) {
                    Some(address) => none.out(Out::Code(faraday_kernel::CodeOf::Address, address)),
                    None => none,
                }
            }
            // The wallet's code, as its page shows it; nothing is marked.
            QuickPress::WalletQr if at == QuickAt::End => {
                match self.wallet().and_then(|id| cx.view.session.wallet(id)) {
                    Some(w) => none.out(Out::Code(
                        faraday_kernel::CodeOf::Descriptor(w.id),
                        w.policy.to_descriptor_checksummed(),
                    )),
                    None => none,
                }
            }
            // A control the screen shown does not draw.
            QuickPress::Kef
            | QuickPress::SeedQr
            | QuickPress::Template
            | QuickPress::Receive
            | QuickPress::WalletQr => none,
        }
    }

    /// Why a press on the quick paper backup's controls is refused: **Krux code** for a seed no
    /// code is made of (12 or 24 words of the English list, `docs/KEF.md` §6).
    pub(crate) fn quick_refusal(&self, p: QuickPress, view: &View<'_>) -> Option<Refusal> {
        match p {
            QuickPress::Kef if self.quick().is_some() && !self.kef_offered(view, 0) => {
                Some(Refusal::KefNotOffered)
            }
            QuickPress::Plan
            | QuickPress::Kef
            | QuickPress::SeedQr
            | QuickPress::Template
            | QuickPress::Close
            | QuickPress::Receive
            | QuickPress::WalletQr => None,
        }
    }

    /// Whether **Show the SeedQR** is offered beside the seed: its words are the English list's,
    /// the only words a SeedQR is made of, and the plan does not copy it as one yet (its own
    /// Show the SeedQR stands on the card then).
    pub(crate) fn quick_seedqr_offered(&self, view: &View<'_>) -> bool {
        let of = Of::Words(0);
        !self.copy_forms(of).seedqr && self.copy_english(of, view) && !self.copy_electrum(of, view)
    }

    /// Whether a key of the backup's wallet made here still waits for its backup, as it does where
    /// the plan keeps no copy of its passphrase: the end card shows no receive address then, nor
    /// its code (F31; `main` draws the row only while none is held).
    pub(crate) fn quick_receive_held(&self, view: &View<'_>) -> bool {
        if crate::brk("the_end_card_shows_no_address_while_the_key_waits") {
            return false;
        }
        let held = faraday_present::confirm::held_keys(view);
        self.wallet()
            .and_then(|id| view.session.wallet(id))
            .is_some_and(|w| {
                w.policy
                    .keys()
                    .iter()
                    .any(|k| k.fingerprint().is_some_and(|f| held.contains(&f)))
            })
    }

    /// After a step: the seed's copy matched records the blank templates' and the envelopes'
    /// presses, which check nothing (`docs/BACKUP-FLOW.md` §19.5); the checklist complete works
    /// out the wallet's first receive address for the end card and tells it, once.
    pub(crate) fn quick_settle(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        if self.quick().is_none() || !self.quick_copied() {
            return none;
        }
        let marks = self.marks();
        if !marks.printed || !marks.envelopes {
            let marks = self.marks_mut();
            marks.printed = !crate::brk("the_match_completes_the_checklist_and_is_told_once");
            marks.envelopes = true;
            self.remark();
        }
        if !self.all_done() && !crate::brk("krux_code_adds_its_card_after_check_my_copy")
            || self.quick().is_some_and(|q| q.told)
        {
            return none;
        }
        let receive = self
            .wallet()
            .and_then(|id| cx.view.session.wallet(id))
            .and_then(|w| {
                w.policy
                    .address_at(
                        cx.compute,
                        w.network,
                        false,
                        u32::from(crate::brk(
                            "the_end_card_gives_the_first_address_and_the_wallets_code",
                        )),
                    )
                    .ok()
            })
            .map(|a| Text::of(&a.to_string())); // public text: the wallet's first receive address
        if let Some(q) = self.quick_mut() {
            q.receive = receive;
            q.told = true;
        }
        match self.begun_from() {
            Some(from) => none.out(Out::Complete(from)),
            None => none,
        }
    }
}
