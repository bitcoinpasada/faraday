//! What the backup does with the codex32 item's presses: they reach the item's state, the
//! plan's form of the seed and the session's key (`docs/CODEX32.md` §9.4).

use faraday_bip::codex32::Codex32;
use faraday_kernel::reveal::Answer;
use faraday_kernel::session::{Draw, KeepStrings, NoRandomness, StringsKept};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, Gate, Ticket, View};
use faraday_plan::codex32::C32;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use super::rules::Mark;
use super::set::{Note, SetStep};
use super::{Found, rules};
use crate::{BackUp, Own, Refusal};

/// What the container's Continue stands for on an open codex32 item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum C32Onward {
    /// The item itself: on to the next.
    Item,
    /// The old strings marked: counted, the set action goes on.
    Counted,
    /// A string typed back: checked, then the next string.
    Typed,
}

impl BackUp {
    /// Seed `i`'s codex32 form, where the plan has one.
    pub(crate) fn c32_form(&self, i: usize) -> Option<C32> {
        self.answers().c32(i).cloned()
    }

    /// Strings of seed `seed`'s set were made here: kept, and none of them is checked yet.
    pub(crate) fn c32_made(&mut self, seed: usize, strings: Vec<(usize, SecretText)>) {
        if self.wallet().is_none() {
            return;
        }
        let js: Vec<usize> = strings.iter().map(|s| s.0).collect();
        self.codex_mut().keep(seed, strings);
        let marks = self.marks_mut();
        marks.strings.retain(|&(i, j)| {
            i != seed
                || !js.contains(&j)
                || crate::brk("a_share_replaced_is_made_at_its_index_and_checked_anew")
        });
        marks
            .skipped
            .retain(|&(i, j)| i != seed || !js.contains(&j));
        self.remark();
    }

    /// What is held of the strings of each seed whose key is not here goes with the key, as on `main`
    /// (`key_removed`; `docs/CODEX32.md` §9.4): those typed back or made, wiped, and which read
    /// checked or skipped. They were held against that key's own, and the key loaded next may have
    /// another set's. Another seed's stay.
    pub(crate) fn c32_gone(&mut self, view: &View<'_>) {
        let seeds = 0..self.shape().seeds.len();
        let here = |i: usize| {
            let fp = self.fingerprint_of(i);
            fp.is_some_and(|fp| view.session.keys().position(fp).is_some())
        };
        let gone: Vec<usize> = seeds.filter(|&i| !here(i)).collect();
        for &i in &gone {
            if self.codex().item(i).is_some() {
                self.codex_mut().start_over(i);
            }
        }
        let marks = self.marks_mut();
        marks.strings.retain(|(i, _)| !gone.contains(i));
        marks.skipped.retain(|(i, _)| !gone.contains(i));
    }

    /// Opens string `j` of the open codex32 item.
    pub(crate) fn c32_open(&mut self, j: usize) {
        let Some(i) = self.open_codex() else {
            return;
        };
        if self.c32_form(i).is_some_and(|f| f.indices.contains(&j)) {
            self.codex_mut().item_mut(i).open(j);
        }
    }

    /// A press on Show (or Hide) of string `j` made here: the gate of the device check it asks,
    /// or none where it hides the string or nothing is made at `j`.
    pub(crate) fn c32_show(&mut self, j: usize) -> Option<Gate> {
        let i = self.open_codex()?;
        self.codex_mut().press_show(i, j)
    }

    /// How many characters of the open codex32 string are typed or scanned in.
    #[must_use]
    pub fn codex32_typed(&self) -> usize {
        self.open_codex()
            .and_then(|i| self.codex().item(i))
            .map_or(0, |st| st.typed.len())
    }

    /// Whether the open codex32 item shows a string made here: the device check cleared it.
    #[must_use]
    pub fn codex32_shown(&self) -> bool {
        self.open_codex()
            .and_then(|i| self.codex().shown(i))
            .is_some()
    }

    /// The device check answered: the string asked for opens, if the answer is to its own ask and
    /// it is still the string at hand.
    pub(crate) fn c32_revealed(&mut self, a: Answer) {
        self.codex_mut().revealed(a);
    }

    /// Why a press of the set's actions is refused. A Make makes a secret, which Practice does
    /// not (`docs/spec/03-application.md`, Rule A32). Add a share, Replace, Rotate the set and
    /// their Make need a vault open: the new strings' index and identifier are kept only in the
    /// plan the vault keeps, as the session records no codex32 set made yet, so a share made
    /// with none open would be forgotten at the lock and could outlive a later rotation. A Make
    /// over a plan of the other key order would be lost with that plan.
    pub(crate) fn c32_refusal(press: &Own, view: &View<'_>, other_order: bool) -> Option<Refusal> {
        let set_action = matches!(
            press,
            Own::SetAdd | Own::SetReplace(_) | Own::SetRotate | Own::SetMake
        );
        match press {
            Own::SetMake
                if view.mode.practice
                    && !crate::brk("practice_makes_no_share_and_asks_no_draw") =>
            {
                Some(Refusal::Practice)
            }
            _ if set_action
                && !crate::state::vault_open(view)
                && !crate::brk("the_set_actions_need_a_vault_to_keep_what_they_make") =>
            {
                Some(Refusal::SetNeedsVault)
            }
            Own::SetMake
                if other_order
                    && !crate::brk(
                        "make_share_is_drawn_refused_over_a_plan_of_the_other_key_order",
                    ) =>
            {
                Some(Refusal::OtherKeyOrder)
            }
            _ => None,
        }
    }

    /// The indices of seed `i`'s set that its key's facts mark destroyed, where the facts are of
    /// the set `form` is: a string typed or scanned at one is not taken, and no share is added at
    /// one (`main`'s fix of the destroyed index).
    pub(crate) fn c32_destroyed(&self, i: usize, form: &C32, view: &View<'_>) -> Vec<usize> {
        let sets = self.c32_sets(view);
        let Some(Some(set)) = sets.get(i) else {
            return Vec::new();
        };
        if set.identifier != form.identifier || set.threshold != form.k {
            return Vec::new();
        }
        set.strings
            .iter()
            .filter(|(_, st)| matches!(st, faraday_vault::codex32::State::Destroyed))
            .filter_map(|&(c, _)| faraday_plan::codex32::index_of(c))
            .collect()
    }

    /// Whether the open string is one made here that has a drawn copy to scan: the Codex32QR is
    /// drawn for a string of 48 characters alone (`main`'s `screen.rs:281`).
    pub(crate) fn c32_can_scan(&self) -> bool {
        self.open_codex()
            .and_then(|i| self.codex().item(i))
            .is_some_and(|st| {
                st.at()
                    .and_then(|j| st.made(j))
                    .is_some_and(|s| s.len() == 48)
            })
    }

    /// The shown string's Codex32QR, drawn or put away.
    pub(crate) fn c32_qr(&mut self, cx: &Ctx<'_>) {
        if let Some(i) = self.open_codex() {
            self.codex_mut().toggle_qr(i, cx.compute);
        }
    }

    /// Marks block (or row) `b` of the Codex32QR.
    pub(crate) fn c32_mark(&mut self, b: usize) {
        if let Some(st) = self
            .open_codex()
            .and_then(|i| self.codex_mut().existing_mut(i))
        {
            st.mark(b);
        }
    }

    /// Marks the Codex32QR by rows or by blocks.
    pub(crate) fn c32_mark_rows(&mut self, rows: bool) {
        if let Some(st) = self
            .open_codex()
            .and_then(|i| self.codex_mut().existing_mut(i))
        {
            st.mark_rows(rows);
        }
    }

    /// A press of the set's actions on the open codex32 item (`docs/CODEX32.md` §9.7).
    pub(crate) fn c32_set(&mut self, action: SetAction, cx: &Ctx<'_>) {
        let Some(i) = self.open_codex() else {
            return;
        };
        let Some(form) = self.c32_form(i) else {
            return;
        };
        // What the gate refuses (no vault to keep the new strings in) starts no walk here either.
        if matches!(
            action,
            SetAction::Add | SetAction::Replace(_) | SetAction::Rotate
        ) && !crate::state::vault_open(&cx.view)
        {
            return;
        }
        let destroyed = self.c32_destroyed(i, &form, &cx.view);
        let past_lock = self.past_lock();
        let st = self.codex_mut().item_mut(i);
        // Past a flow's lock the set's actions are refused at their start, before a string is
        // typed or destroyed.
        if past_lock
            && matches!(
                action,
                SetAction::Add | SetAction::Replace(_) | SetAction::Rotate
            )
        {
            st.say(Note::PastLock);
            return;
        }
        match action {
            SetAction::Leave => st.set_leave(),
            SetAction::K(d) => st.step_scheme(true, d),
            SetAction::N(d) => st.step_scheme(false, d),
            SetAction::Add => st.set_add(&form, None, &destroyed),
            SetAction::Replace(j) => st.set_add(&form, Some(j), &destroyed),
            SetAction::Rotate => st.set_rotate(&form),
            SetAction::Mark(j, m) => st.set_mark(j, m),
            SetAction::Counted => st.set_counted(&form),
            SetAction::Destroyed(j) => st.set_destroyed(&form, j),
        }
    }

    /// Back to the item's list of strings.
    pub(crate) fn c32_list(&mut self) {
        if let Some(st) = self
            .open_codex()
            .and_then(|i| self.codex_mut().existing_mut(i))
        {
            st.list();
        }
    }

    /// A key typed on the open string. A string that holds is kept towards the rebuild; one at
    /// an index the set's facts mark destroyed is not.
    pub(crate) fn c32_key(&mut self, key: Key, cx: &Ctx<'_>) {
        let Some(i) = self.open_codex() else {
            return;
        };
        let Some(form) = self.c32_form(i) else {
            return;
        };
        let destroyed = self.c32_destroyed(i, &form, &cx.view);
        let Some(st) = self.codex_mut().existing_mut(i) else {
            return;
        };
        let whole = if st.at().is_some() {
            st.key(&form, &destroyed, key)
        } else if matches!(st.set(), SetStep::Typing(_) | SetStep::Scheme(..)) {
            // A set action's own typing: the strings of the set, or the new identifier.
            st.type_in(&form, &destroyed, key)
        } else {
            None
        };
        if let Some(whole) = whole {
            self.c32_hold(i, whole, &cx.view);
        }
    }

    /// Keeps `whole`, a string of seed `i`'s set typed or read back, unless the key here has another
    /// in its place, which is said: its checksum holds, so it is no copying error but another set's.
    fn c32_hold(&mut self, i: usize, whole: SecretText, view: &View<'_>) -> bool {
        let own = self.c32_own(i, view);
        let index = whole.as_str().as_bytes().get(8).copied();
        let differs = own.zip(index).is_some_and(|((key, _), x)| {
            let (keys, whole) = (view.session.keys(), whole.as_str().as_bytes());
            keys.codex32_reads_as(key, x.to_ascii_lowercase(), whole) == Some(false)
        });
        let Some(st) = self.codex_mut().existing_mut(i) else {
            return false;
        };
        if differs {
            st.not_the_keys();
        } else {
            st.hold(whole);
        }
        !differs
    }

    /// The place of seed `i`'s key among the session's, and how many strings of the plan's set it
    /// has; `None` where it is not here or knows no such set.
    pub(crate) fn c32_own(&self, i: usize, view: &View<'_>) -> Option<(usize, usize)> {
        let (form, keys) = (self.answers().c32(i)?, view.session.keys());
        let key = keys.position(self.fingerprint_of(i)?)?;
        let set = keys.info(key)?.codex32.as_ref()?;
        let same = set.threshold == form.k
            && set.identifier.eq_ignore_ascii_case(&form.identifier)
            && set.length == form.length;
        let all = faraday_plan::codex32::CHARSET.iter();
        same.then(|| (key, all.filter(|&&x| keys.holds_codex32(key, x)).count()))
    }

    /// The text a camera read off the Codex32QR drawn of the open string. A string made here
    /// that it equals is checked; any other waits for the strings that prove it. One at an index
    /// the set's facts mark destroyed is not taken.
    pub(crate) fn c32_scanned(&mut self, text: &SecretText, cx: &Ctx<'_>) -> Option<Found> {
        let i = self.open_codex()?;
        let form = self.c32_form(i)?;
        let destroyed = self.c32_destroyed(i, &form, &cx.view);
        let st = self.codex_mut().existing_mut(i)?;
        let j = st.at()?;
        if let Some((whole, made_here)) = st.scanned(&form, &destroyed, text.as_str())
            && self.c32_hold(i, whole, &cx.view)
            && (made_here || crate::brk("a_scan_counts_only_for_a_string_made_here"))
        {
            self.codex_mut().item_mut(i).prove_index(j);
            self.mark_checked(i, j);
            self.remark();
        }
        self.codex().item(i)?.found()
    }

    fn mark_checked(&mut self, i: usize, j: usize) {
        let marks = self.marks_mut();
        if !marks.strings.contains(&(i, j)) {
            marks.strings.push((i, j));
        }
    }

    /// **Skip**: a first press asks, a second skips string `j` and goes on.
    pub(crate) fn c32_skip(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let Some(i) = self.open_codex() else {
            return none;
        };
        let Some(st) = self.codex_mut().existing_mut(i) else {
            return none;
        };
        let Some(j) = st.at() else {
            return none;
        };
        if !st.skip() {
            return none;
        }
        // Skipped, not checked: it reads so on the list.
        let marks = self.marks_mut();
        if !marks.strings.contains(&(i, j)) {
            marks.skipped.push((i, j));
        }
        self.mark_checked(i, j);
        self.c32_next(cx)
    }

    /// The strings of seed `i`'s set that hold, made here or typed back, given to the session to keep
    /// with their key (`docs/CODEX32.md` §9.5): a vault and a stick take a string from there. The
    /// session proves each with those it holds, so one typed alone may be enough, and keeps none it
    /// cannot prove.
    pub(crate) fn strings_kept(&self, i: usize) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let (Some(form), Some(key)) = (self.c32_form(i), self.fingerprint_of(i)) else {
            return none;
        };
        let strings = self
            .codex()
            .item(i)
            .map_or_else(Vec::new, |st| st.strings_here());
        if strings.is_empty() {
            return none;
        }
        let made = faraday_vault::codex32::State::Made;
        let set = faraday_vault::codex32::SetFacts {
            threshold: form.k,
            identifier: form.identifier,
            length: form.length,
            unknown: form.unknown,
            strings: form
                .indices
                .iter()
                .map(|&j| (faraday_plan::codex32::CHARSET[j], made))
                .collect(),
        };
        let keep = KeepStrings { key, set, strings };
        none.change(keep, false, |_, kept| FlowMsg::Own(Own::StringsKept(kept)))
    }

    /// The session's answer to [`BackUp::strings_kept`]: what the key has now is read again, with the
    /// vaults and the rows; one that differs from the key's own is said.
    pub(crate) fn strings_answered(&mut self, kept: StringsKept, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        match kept {
            StringsKept::Kept => {
                self.keys_changed(cx);
                none
            }
            StringsKept::Nothing => none,
            StringsKept::Differs => none.note(Refusal::StringDiffers),
        }
    }

    /// What the container's Continue does on codex32 item `i`: the card of a set action counts the
    /// old strings, the card of a string typed back checks it, any other card is the item's.
    pub(crate) fn c32_onward(&self, i: usize) -> C32Onward {
        let Some(st) = self.codex().item(i) else {
            return C32Onward::Item;
        };
        match st.set() {
            SetStep::Marking(_) => C32Onward::Counted,
            SetStep::None if st.at().is_some() => C32Onward::Typed,
            _ => C32Onward::Item,
        }
    }

    /// `c32_onward` of the open item, `Item` where none is codex32.
    pub(crate) fn open_c32_onward(&self) -> C32Onward {
        self.open_codex()
            .map_or(C32Onward::Item, |i| self.c32_onward(i))
    }

    /// **Continue** on a string: it must be typed back the same, or checked already. Once enough
    /// strings are typed, they must rebuild this seed with the strings already proved
    /// (`docs/CODEX32.md` §9.4); one that does not stops the item. Then the next string on paper
    /// not yet checked, or the list once every one is.
    pub(crate) fn c32_next(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let Some(i) = self.open_codex() else {
            return FlowFx::<BackUp>::none();
        };
        let Some(form) = self.c32_form(i) else {
            return FlowFx::<BackUp>::none();
        };
        let Some(key) = self
            .fingerprint_of(i)
            .and_then(|fp| cx.view.session.keys().position(fp))
        else {
            return FlowFx::<BackUp>::none();
        };
        let paper = self.paper_of(i).to_vec();
        let Some(st) = self.codex().item(i) else {
            return FlowFx::<BackUp>::none();
        };
        let Some(j) = st.at() else {
            return FlowFx::<BackUp>::none();
        };
        let keys = cx.view.session.keys();
        // The strings of the set the key here has: what is typed is held against them, and goes
        // with them, before typed strings prove each other.
        let own = self.c32_own(i, &cx.view).map_or(0, |x| x.1);
        let is_own =
            |x: usize| own > 0 && keys.holds_codex32(key, faraday_plan::codex32::CHARSET[x]);
        // Each string typed back, by its index: those proved, one for each index, and those
        // waiting for the strings that prove them.
        let mut base_at: Vec<usize> = Vec::new();
        let mut good: Vec<&str> = Vec::new();
        let mut pending: Vec<(usize, &str)> = Vec::new();
        for (x, h) in st.held() {
            if st.proven().contains(&x) && !base_at.contains(&x) {
                base_at.push(x);
                if !is_own(x) {
                    good.push(h);
                }
            } else if !pending.iter().any(|(y, _)| *y == x) {
                pending.push((x, h));
            }
        }
        let makes = |texts: &[&str]| {
            // Sized once, each share wiped on drop: the shares' symbols are never copied by a
            // regrowth into a buffer left unwiped.
            let mut parts = Vec::<Codex32>::with_capacity(texts.len());
            for t in texts {
                if let Some(share) = faraday_intake::codex32::read(t) {
                    parts.push(share);
                }
            }
            (parts.len() == texts.len())
                .then(|| keys.codex32_rebuilds_with_own(cx.compute, key, parts))
                .flatten()
        };
        // One the key has too is held against it whole; `c32_hold` let in none that differs, but the
        // key may have come since.
        let is = |x: usize, h: &str| {
            let at = faraday_plan::codex32::CHARSET[x];
            is_own(x).then(|| keys.codex32_reads_as(key, at, h.as_bytes()) == Some(true))
        };
        let said: Vec<Option<bool>> = pending.iter().map(|(x, h)| is(*x, h)).collect();
        let open: Vec<usize> = (0..pending.len()).filter(|&n| said[n].is_none()).collect();
        let strings: Vec<&str> = open.iter().map(|&n| pending[n].1).collect();
        let mut proof = rules::prove(form.need(), own, &good, &strings, makes);
        for n in &mut proof.proved {
            *n = open[*n];
        }
        proof
            .proved
            .extend((0..pending.len()).filter(|&n| said[n] == Some(true)));
        proof.failed |= said.contains(&Some(false));
        let rebuilds = (st.rebuilds().is_none() && proof.proved.is_empty() && !proof.failed)
            .then(|| {
                let held = st.all_held();
                (held.len() >= form.need()).then(|| makes(&held)).flatten()
            })
            .flatten();
        let now_proved: Vec<usize> = proof.proved.iter().map(|&n| pending[n].0).collect();
        let left: Vec<usize> = pending
            .iter()
            .enumerate()
            .filter(|(n, _)| !proof.proved.contains(n))
            .map(|(_, p)| p.0)
            .collect();
        let failed = proof.failed;
        for &x in &now_proved {
            if !crate::brk("strings_that_rebuild_the_key_finish_the_item") {
                self.mark_checked(i, x);
            }
            let marks = self.marks_mut();
            marks.skipped.retain(|&s| s != (i, x));
        }
        let Some(st) = self.codex_mut().existing_mut(i) else {
            return FlowFx::<BackUp>::none();
        };
        for &x in &now_proved {
            st.prove_index(x);
        }
        if failed {
            // What was typed does not rebuild this key: none of the strings waiting counts,
            // and each is typed again.
            st.drop_held(&left);
            st.set_rebuilds(Some(false));
            st.list();
            self.remark();
            return FlowFx::<BackUp>::none();
        }
        if !now_proved.is_empty() {
            st.set_rebuilds(Some(true));
        } else if let Some(r) = rebuilds {
            st.set_rebuilds(Some(r));
        }
        self.c32_go_on(i, j, &paper, &left);
        self.remark();
        self.strings_kept(i)
    }

    /// Past string `j` of seed `i` once it is typed back: on to the next string on paper not yet
    /// checked nor waiting for the strings that prove it, or the list; stays where nothing was
    /// typed.
    fn c32_go_on(&mut self, i: usize, j: usize, paper: &[usize], waiting: &[usize]) {
        let checked = self.marks().strings.clone();
        if !checked.contains(&(i, j)) && !waiting.contains(&j) {
            return;
        }
        let next = paper
            .iter()
            .copied()
            .find(|x| !checked.contains(&(i, *x)) && !waiting.contains(x));
        if let Some(st) = self.codex_mut().existing_mut(i) {
            match next {
                Some(x) => st.open(x),
                None => st.list(),
            }
        }
    }
}

/// A press of the set's actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetAction {
    Leave,
    Add,
    Replace(usize),
    Rotate,
    Mark(usize, Mark),
    Counted,
    Destroyed(usize),
    /// The new set's threshold, one more or one fewer.
    K(i8),
    /// The new set's strings, one more or one fewer.
    N(i8),
}

/// What a press of Make works out before it asks for a draw or makes a string.
enum Making {
    /// A share at this index, from the strings typed in.
    Share(usize),
    /// A new set of this threshold, under the identifier typed.
    Set(u8),
}

impl BackUp {
    /// The place of seed `i`'s key among the session's.
    fn c32_key_of(&self, i: usize, cx: &Ctx<'_>) -> Option<usize> {
        self.fingerprint_of(i)
            .and_then(|fp| cx.view.session.keys().position(fp))
    }

    /// The new set's identifier for seed `i`, or what refuses the rotation before it draws.
    fn c32_rotation_refusal(&self, i: usize, form: &C32, typed: &str) -> Result<[u8; 4], Note> {
        if self.past_lock() {
            return Err(Note::PastLock);
        }
        let id = <[u8; 4]>::try_from(typed.as_bytes()).map_err(|_| Note::Identifier)?;
        if id == form.identifier
            && !crate::brk("a_rotated_set_is_made_under_a_new_identifier_from_a_full_draw")
            || self.answers().rotated_id(i, id)
        {
            return Err(Note::IdentifierOld);
        }
        Ok(id)
    }

    /// **Make share E** (a share added or replaced, from the strings typed in) or **Make the new
    /// set** (a rotation, whose draw is asked for under a ticket): the step stays where it is
    /// when refused. Practice makes no secret, and with no vault open nothing would keep the new
    /// strings' place: what the gate refuses is refused here too, for a Make that reaches the
    /// flow another way.
    pub(crate) fn c32_make(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        if cx.view.mode.practice || !crate::state::vault_open(&cx.view) {
            return none;
        }
        let Some(i) = self.open_codex() else {
            return none;
        };
        let Some(form) = self.c32_form(i) else {
            return none;
        };
        let Some(key) = self.c32_key_of(i, cx) else {
            return none;
        };
        // A backup past its lock keeps its plan until its writes are done: a set made or a
        // share added changes it, so neither is made then.
        if self.past_lock() && !crate::brk("past_a_flows_lock_no_string_is_made") {
            self.say(i, Note::PastLock);
            return none;
        }
        let Some(st) = self.codex().item(i) else {
            return none;
        };
        let making = match st.set() {
            SetStep::Typing(j) => Making::Share(*j),
            SetStep::Scheme(k, _) => Making::Set(*k),
            SetStep::None | SetStep::Marking(_) | SetStep::Destroying { .. } => return none,
        };
        match making {
            Making::Share(j) => {
                let held = st.all_held();
                if held.len() < form.need() {
                    let need = form.need();
                    self.say(i, Note::TypeMore(need));
                    return none;
                }
                // Sized once, each share wiped as it drops.
                let mut parts = Vec::<Codex32>::with_capacity(held.len());
                for t in &held {
                    if let Some(share) = faraday_intake::codex32::read(t) {
                        parts.push(share);
                    }
                }
                let keys = cx.view.session.keys();
                let made = keys.codex32_derive(
                    cx.compute,
                    key,
                    &parts,
                    faraday_plan::codex32::CHARSET[j],
                    faraday_keys::Reveal::PaperForm,
                );
                // A share of an older set of the same name does not go with the key's own strings.
                let of_older = |text: &str| {
                    let share = faraday_intake::codex32::read(text);
                    let share = share.into_iter().collect();
                    keys.codex32_rebuilds_with_own(cx.compute, key, share) == Some(false)
                };
                match made {
                    Ok(text)
                        if of_older(&text)
                            && !crate::brk("strings_of_an_older_set_make_no_share") =>
                    {
                        self.say(i, Note::NotThisSeed);
                        none
                    }
                    Ok(text) => {
                        let s = SecretText::of(&text);
                        self.c32_added(i, j, s, cx)
                    }
                    Err(_) => {
                        self.say(i, Note::NotThisSeed);
                        none
                    }
                }
            }
            Making::Set(k) => {
                if let Err(note) = self.c32_rotation_refusal(i, &form, st.typed()) {
                    self.say(i, note);
                    return none;
                }
                let len = faraday_keys::codex32_random_len(k);
                let ticket = self.codex_mut().draw_begin();
                if let Some(st) = self.codex_mut().existing_mut(i) {
                    st.ask_draw(len);
                }
                none.change(
                    Draw {
                        what: "codex32 set",
                        n: len,
                    },
                    ticket,
                    |ticket, got| FlowMsg::Own(Own::SetDrawn { ticket, got }),
                )
            }
        }
    }

    fn say(&mut self, i: usize, note: Note) {
        if let Some(st) = self.codex_mut().existing_mut(i) {
            st.say(note);
        }
    }

    /// The share made at index `j` joins the set: its form takes the index, the string is kept
    /// and opened to be written down, and what was checked of it is no longer so. The plan
    /// changed is kept in the vault (`c32_keep`).
    fn c32_added(&mut self, i: usize, j: usize, s: SecretText, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let Some(mut form) = self.c32_form(i) else {
            return FlowFx::<BackUp>::none();
        };
        if !form.indices.contains(&j) {
            form.indices.push(j);
        }
        let mut answers = self.answers().clone();
        answers.set_c32(self.shape(), i, Some(form));
        self.set_answers(answers, cx);
        if let Some(st) = self.codex_mut().existing_mut(i) {
            st.set_leave();
        }
        self.c32_made(i, vec![(j, s)]);
        self.c32_open(j);
        self.c32_keep(cx).and(self.strings_kept(i))
    }

    /// The plan a share or a set made changed is saved to the vault, the one place the set's new
    /// strings are kept. A plan saved before is saved again by the flow (`own`); here the plan
    /// whose first save has not been answered yet, which is then saved once that answer comes,
    /// or which was never saved.
    fn c32_keep(&mut self, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        if self.saved() || crate::brk("a_share_is_added_from_its_own_field_and_kept_in_the_vault") {
            FlowFx::<BackUp>::none()
        } else {
            self.plan_fx(cx)
        }
    }

    /// What the new set waits for arrived: the draw asked under `ticket`, which must be the
    /// draw last asked and still waited for, at least as long as asked. The set is split from
    /// the key's seed under the identifier typed, becomes the plan's set for the seed (kept in
    /// the vault, `c32_keep`) and replaces every string the item held; on anything else
    /// the old set stays whole. Practice, and no vault open, make nothing here either.
    pub(crate) fn c32_drawn(
        &mut self,
        ticket: Ticket,
        got: Result<Bytes, NoRandomness>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        if !self.codex_mut().draw_take(ticket)
            && !crate::brk("a_new_set_is_made_only_from_the_draw_its_make_asked")
        {
            return none;
        }
        let Some(i) = self.open_codex() else {
            return none;
        };
        if (cx.view.mode.practice || !crate::state::vault_open(&cx.view))
            && !crate::brk("a_draw_that_comes_with_no_vault_open_makes_no_set")
        {
            if let Some(st) = self.codex_mut().existing_mut(i) {
                st.stop_asking();
            }
            return none;
        }
        let Some(form) = self.c32_form(i) else {
            return none;
        };
        let Some(key) = self.c32_key_of(i, cx) else {
            return none;
        };
        let Some(st) = self.codex().item(i) else {
            return none;
        };
        let (SetStep::Scheme(k, n), Some(asked)) = (st.set(), st.asked()) else {
            return none;
        };
        let (k, n) = (*k, *n);
        let Ok(bytes) = got else {
            self.say(i, Note::NoRandomness);
            return none;
        };
        let random = bytes.expose();
        if random.len() < asked {
            self.say(i, Note::NoRandomness);
            return none;
        }
        let id = match self.c32_rotation_refusal(i, &form, st.typed()) {
            Ok(id) => id,
            Err(note) => {
                self.say(i, note);
                return none;
            }
        };
        let made = cx.view.session.keys().codex32_new_set(
            cx.compute,
            key,
            (k, n),
            id,
            random,
            faraday_keys::Reveal::PaperForm,
        );
        let list: Vec<(usize, SecretText)> = match made {
            Ok(strings) => strings
                .iter()
                .filter_map(|s| {
                    Some((
                        faraday_intake::codex32::index_of(s.as_str())?,
                        SecretText::of(s),
                    ))
                })
                .collect(),
            Err(faraday_keys::Paper::Refused(e)) => {
                let line = faraday_text::Text::fill(EN.paper_codex32, &[e.as_str()]);
                self.say(i, Note::Said(line));
                return none;
            }
            Err(_) => {
                if let Some(st) = self.codex_mut().existing_mut(i) {
                    st.stop_asking();
                }
                return none;
            }
        };
        let fixed = C32 {
            seed: i,
            k,
            length: form.length,
            indices: list.iter().map(|(j, _)| *j).collect(),
            identifier: id,
            unknown: 0,
        };
        let mut answers = self.answers().clone();
        answers.rotate_c32(self.shape(), i, fixed);
        self.set_answers(answers, cx);
        // The old set's strings are gone: the item starts over with the new set's.
        self.codex_mut().start_over(i);
        let marks = self.marks_mut();
        marks.strings.retain(|&(x, _)| x != i);
        marks.skipped.retain(|&(x, _)| x != i);
        self.c32_made(i, list);
        if let Some(&j) = self.paper_of(i).first() {
            self.c32_open(j);
        }
        self.c32_keep(cx).and(self.strings_kept(i))
    }
}
