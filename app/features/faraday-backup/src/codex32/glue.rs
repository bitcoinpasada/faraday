//! What the backup does with the codex32 item's presses: they reach the item's state, the
//! plan's form of the seed and the session's key (`docs/CODEX32.md` §9.4).

use faraday_bip::codex32::Codex32;
use faraday_kernel::{Ctx, Gate};
use faraday_plan::codex32::C32;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use super::rules::Mark;
use super::{Found, rules};
use crate::BackUp;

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

    /// Whether the open string is one made here, which has a drawn copy to scan.
    pub(crate) fn c32_can_scan(&self) -> bool {
        self.open_codex()
            .and_then(|i| self.codex().item(i))
            .is_some_and(|st| st.at().is_some_and(|j| st.made(j).is_some()))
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
        let st = self.codex_mut().item_mut(i);
        match action {
            SetAction::Leave => st.set_leave(),
            SetAction::Add => st.set_add(&form, None),
            SetAction::Replace(j) => st.set_add(&form, Some(j)),
            SetAction::Rotate => st.set_rotate(&form),
            SetAction::Mark(j, m) => st.set_mark(j, m),
            SetAction::Counted => st.set_counted(&form),
            SetAction::Destroyed(j) => st.set_destroyed(j),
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
}
