//! What the backup does with the codex32 item's presses: they reach the item's state, the
//! plan's form of the seed and the session's key (`docs/CODEX32.md` §9.4).

use faraday_bip::codex32::Codex32;
use faraday_kernel::{Ctx, Gate, View};
use faraday_plan::codex32::C32;
use faraday_port::event::Key;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use super::rules::Mark;
use super::set::{Note, SetStep};
use super::{Found, Strings, rules};
use crate::{BackUp, Own, Refusal};

/// What the container's Continue stands for on an open codex32 item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum C32Onward {
    /// The item itself: on to the next.
    Item,
    /// The old strings marked: counted, the set action goes on.
    Counted,
    /// A string typed back: checked, then the next string.
    String,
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
        self.codex_mut().item_mut(seed).keep(strings);
        let marks = self.marks_mut();
        marks
            .strings
            .retain(|&(i, j)| i != seed || !js.contains(&j));
        marks
            .skipped
            .retain(|&(i, j)| i != seed || !js.contains(&j));
        self.remark();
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

    /// The gate of the device check a press to show a string made here waits for.
    pub(crate) fn c32_gate() -> Gate {
        Gate::app(1)
    }

    /// A press to show string `j` made here: whether it asks the device check (a string not
    /// made here has nothing to show).
    pub(crate) fn c32_ask_show(&mut self, j: usize) -> bool {
        let Some(i) = self.open_codex() else {
            return false;
        };
        self.codex_mut()
            .existing_mut(i)
            .is_some_and(|st| st.ask_show(j))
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
            .and_then(|i| self.codex().item(i))
            .is_some_and(|st| st.shown().is_some())
    }

    /// The device check answered a gate: the string asked for shows, if it is the gate asked.
    pub(crate) fn c32_cleared(&mut self, gate: Gate) {
        if gate != BackUp::c32_gate() {
            return;
        }
        if let Some(i) = self.open_codex()
            && let Some(st) = self.codex_mut().existing_mut(i)
        {
            st.cleared();
        }
    }

    /// Why a press of the set's actions is refused: Add a share, Replace and Rotate the set start
    /// a walk whose input nothing sends yet (the typed strings, the draw), so they are refused
    /// until something does, and no walk to destroying a paper string can start; a Make makes a
    /// secret, which Practice does not (`docs/spec/03-application.md`, Rule A32).
    pub(crate) fn c32_refusal(press: &Own, view: &View<'_>, other_order: bool) -> Option<Refusal> {
        match press {
            Own::SetAdd | Own::SetReplace(_) | Own::SetRotate => Some(Refusal::SetNeedsInput),
            Own::SetMake if view.mode.practice => Some(Refusal::Practice),
            Own::SetMake if other_order => Some(Refusal::OtherKeyOrder),
            _ => None,
        }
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
        if let Some(st) = self
            .open_codex()
            .and_then(|i| self.codex_mut().existing_mut(i))
        {
            st.toggle_qr(cx.compute);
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

    /// Hides the string shown.
    pub(crate) fn c32_hide(&mut self) {
        if let Some(i) = self.open_codex()
            && let Some(st) = self.codex_mut().existing_mut(i)
        {
            st.unshow();
        }
    }

    /// A press of the set's actions on the open codex32 item (`docs/CODEX32.md` §9.7).
    pub(crate) fn c32_set(&mut self, action: SetAction) {
        let Some(i) = self.open_codex() else {
            return;
        };
        let Some(form) = self.c32_form(i) else {
            return;
        };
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
            SetAction::Add => st.set_add(&form, None),
            SetAction::Replace(j) => st.set_add(&form, Some(j)),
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

    /// A key typed on the open string. A string that holds is kept towards the rebuild.
    pub(crate) fn c32_key(&mut self, key: Key) {
        let Some(i) = self.open_codex() else {
            return;
        };
        let Some(form) = self.c32_form(i) else {
            return;
        };
        let Some(st) = self.codex_mut().existing_mut(i) else {
            return;
        };
        if st.at().is_none() {
            // A set action's own typing: the strings of the set, or the new identifier.
            if matches!(st.set(), SetStep::Typing(_) | SetStep::Scheme(..))
                && let Some(whole) = st.type_in(&form, key)
            {
                st.hold(whole);
            }
            return;
        }
        if let Some(whole) = st.key(&form, key) {
            st.hold(whole);
        }
    }

    /// The text a camera read off the Codex32QR drawn of the open string. A string made here
    /// that it equals is checked; any other waits for the strings that prove it.
    pub(crate) fn c32_scanned(&mut self, text: &SecretText) -> Option<Found> {
        let i = self.open_codex()?;
        let form = self.c32_form(i)?;
        let st = self.codex_mut().existing_mut(i)?;
        let j = st.at()?;
        if let Some((whole, made_here)) = st.scanned(&form, text.as_str()) {
            st.hold(whole);
            if made_here {
                st.prove_index(j);
                self.mark_checked(i, j);
                self.remark();
            }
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
    pub(crate) fn c32_skip(&mut self, cx: &Ctx<'_>) {
        let Some(i) = self.open_codex() else {
            return;
        };
        let Some(st) = self.codex_mut().existing_mut(i) else {
            return;
        };
        let Some(j) = st.at() else {
            return;
        };
        if !st.skip() {
            return;
        }
        // Skipped, not checked: it reads so on the list.
        let marks = self.marks_mut();
        if !marks.strings.contains(&(i, j)) {
            marks.skipped.push((i, j));
        }
        self.mark_checked(i, j);
        self.c32_next(cx);
    }

    /// What the container's Continue does on codex32 item `i`: the card of a set action counts the
    /// old strings, the card of a string typed back checks it, any other card is the item's.
    pub(crate) fn c32_onward(&self, i: usize) -> C32Onward {
        let Some(st) = self.codex().item(i) else {
            return C32Onward::Item;
        };
        match st.set() {
            SetStep::Marking(_) => C32Onward::Counted,
            SetStep::None if st.at().is_some() => C32Onward::String,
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
    pub(crate) fn c32_next(&mut self, cx: &Ctx<'_>) {
        let Some(i) = self.open_codex() else {
            return;
        };
        let Some(form) = self.c32_form(i) else {
            return;
        };
        let Some(key) = self
            .fingerprint_of(i)
            .and_then(|fp| cx.view.session.keys().position(fp))
        else {
            return;
        };
        let paper = self.paper_of(i).to_vec();
        let Some(st) = self.codex().item(i) else {
            return;
        };
        let Some(j) = st.at() else {
            return;
        };
        // Each string typed back, by its index: those proved, one for each index, and those
        // waiting for the strings that prove them.
        let mut base_at: Vec<usize> = Vec::new();
        let mut good: Vec<&str> = Vec::new();
        let mut pending: Vec<(usize, &str)> = Vec::new();
        for (x, h) in st.held() {
            if st.proven().contains(&x) && !base_at.contains(&x) {
                base_at.push(x);
                good.push(h);
            } else if !pending.iter().any(|(y, _)| *y == x) {
                pending.push((x, h));
            }
        }
        let keys = cx.view.session.keys();
        let makes = |texts: &[&str]| {
            // Sized once, each share wiped on drop: the shares' symbols are never copied by a
            // regrowth into a buffer left unwiped.
            let mut parts = Vec::<Codex32>::with_capacity(texts.len());
            for t in texts {
                if let Ok(share) = Codex32::parse(t) {
                    parts.push(share);
                }
            }
            (parts.len() == texts.len())
                .then(|| keys.codex32_rebuilds(cx.compute, key, &parts))
                .flatten()
        };
        let strings: Vec<&str> = pending.iter().map(|p| p.1).collect();
        let proof = rules::prove(form.need(), &good, &strings, makes);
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
            self.mark_checked(i, x);
            let marks = self.marks_mut();
            marks.skipped.retain(|&s| s != (i, x));
        }
        let Some(st) = self.codex_mut().existing_mut(i) else {
            return;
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
            return;
        }
        if !now_proved.is_empty() {
            st.set_rebuilds(Some(true));
        } else if let Some(r) = rebuilds {
            st.set_rebuilds(Some(r));
        }
        self.c32_go_on(i, j, &paper, &left);
        self.remark();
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
        if id == form.identifier || self.answers().rotated_id(i, id) {
            return Err(Note::IdentifierOld);
        }
        Ok(id)
    }

    /// **Make share E** (a share added or replaced, from the strings typed in) or **Make the new
    /// set** (a rotation, whose draw is asked for): the step stays where it is when refused.
    pub(crate) fn c32_make(&mut self, cx: &Ctx<'_>) {
        let Some(i) = self.open_codex() else {
            return;
        };
        let Some(form) = self.c32_form(i) else {
            return;
        };
        let Some(key) = self.c32_key_of(i, cx) else {
            return;
        };
        // A backup past its lock keeps its plan until its writes are done: a set made or a
        // share added changes it, so neither is made then.
        if self.past_lock() {
            if let Some(st) = self.codex_mut().existing_mut(i) {
                st.say(Note::PastLock);
            }
            return;
        }
        let Some(st) = self.codex().item(i) else {
            return;
        };
        let making = match st.set() {
            SetStep::Typing(j) => Making::Share(*j),
            SetStep::Scheme(k, _) => Making::Set(*k),
            SetStep::None | SetStep::Marking(_) | SetStep::Destroying { .. } => return,
        };
        match making {
            Making::Share(j) => {
                let held = st.all_held();
                if held.len() < form.need() {
                    let need = form.need();
                    self.say(i, Note::TypeMore(need));
                    return;
                }
                // Sized once, each share wiped as it drops.
                let mut parts = Vec::<Codex32>::with_capacity(held.len());
                for t in &held {
                    if let Ok(share) = Codex32::parse(t) {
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
                match made {
                    Ok(text) => {
                        let s = SecretText::of(&text);
                        self.c32_added(i, j, s, cx);
                    }
                    Err(_) => self.say(i, Note::NotThisSeed),
                }
            }
            Making::Set(k) => {
                if let Err(note) = self.c32_rotation_refusal(i, &form, st.typed()) {
                    self.say(i, note);
                    return;
                }
                let len = faraday_keys::codex32_random_len(k);
                if let Some(st) = self.codex_mut().existing_mut(i) {
                    st.ask_draw(len);
                }
            }
        }
    }

    fn say(&mut self, i: usize, note: Note) {
        if let Some(st) = self.codex_mut().existing_mut(i) {
            st.say(note);
        }
    }

    /// The share made at index `j` joins the set: its form takes the index, the string is kept
    /// and opened to be written down, and what was checked of it is no longer so.
    fn c32_added(&mut self, i: usize, j: usize, s: SecretText, cx: &Ctx<'_>) {
        let Some(mut form) = self.c32_form(i) else {
            return;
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
    }

    /// What the new set waits for arrived: `random` is the draw, at least as long as asked.
    /// The set is split from the key's seed under the identifier typed, becomes the plan's set
    /// for the seed and replaces every string the item held.
    pub(crate) fn c32_drawn(&mut self, random: &[u8], cx: &Ctx<'_>) {
        let Some(i) = self.open_codex() else {
            return;
        };
        let Some(form) = self.c32_form(i) else {
            return;
        };
        let Some(key) = self.c32_key_of(i, cx) else {
            return;
        };
        let Some(st) = self.codex().item(i) else {
            return;
        };
        let (SetStep::Scheme(k, n), Some(asked)) = (st.set(), st.asked()) else {
            return;
        };
        let (k, n) = (*k, *n);
        if random.len() < asked {
            self.say(i, Note::NoRandomness);
            return;
        }
        let id = match self.c32_rotation_refusal(i, &form, st.typed()) {
            Ok(id) => id,
            Err(note) => {
                self.say(i, note);
                return;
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
                        faraday_plan::codex32::index_of(*s.as_bytes().get(8)?)?,
                        SecretText::of(s),
                    ))
                })
                .collect(),
            Err(faraday_keys::Paper::Refused(e)) => {
                let line = faraday_text::Text::fill(EN.paper_codex32, &[e.as_str()]);
                self.say(i, Note::Said(line));
                return;
            }
            Err(_) => {
                if let Some(st) = self.codex_mut().existing_mut(i) {
                    st.stop_asking();
                }
                return;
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
        *self.codex_mut().item_mut(i) = Strings::new(i);
        let marks = self.marks_mut();
        marks.strings.retain(|&(x, _)| x != i);
        marks.skipped.retain(|&(x, _)| x != i);
        self.c32_made(i, list);
        if let Some(&j) = self.paper_of(i).first() {
            self.c32_open(j);
        }
    }
}
