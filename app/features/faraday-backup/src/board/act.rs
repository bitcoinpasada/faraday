//! A press on the board (`docs/BACKUP-FLOW.md` §17.2, §17.3 on `main`): what each does to the
//! plan, and what each refuses. The gates, in the order `main` has them:
//!
//! - Read-only until Customize: any press not in {Customize, Plan, Software, LetGo, SeesKeep,
//!   SeesUndo, PartialsWholeOff, PartialsKeep, MenuClose} returns with nothing changed.
//! - A press outside the open menu closes it first; a chip tapped in the narrow Add sheet opens
//!   its menu; `Menu` only for the software or a movable chip; `MenuVerb` and `MenuTo` only the
//!   open menu's choices; `MenuVerb(Kef)` only for a list seed chip.
//! - A flow past its lock keeps its paper and files as made: Plan, Software, Partials,
//!   RemoveSoftware and a software drop are refused with the line "Files and paper stay as made
//!   after the lock"; so is a placed paper, file or public chip (not a vault) on Chip, on Zone
//!   with nothing held, on Off and on Form.

use faraday_forms::Form as KeyForm;
use faraday_kernel::{Ctx, StepFlow};
use faraday_plan::{Answers, At, Edit, Found, MAX_PLACES, Mapped, Shape, Spot, What};
use faraday_strings::EN;
use faraday_text::Text;

use super::lines::sees_line;
use super::menu::{self, Input as MenuInput, Verb};
use super::view::{self, Input as ViewInput, place_name};
use super::{
    BoardPress, Chip, Kind, Sees, Thing, Zone, added, at_of, form_toggled, forms_in, kind,
    map_edit, movable, moved, stays_after_lock, takes, target, things_at,
};
use crate::state::Stage;
use crate::{BackUp, Refusal};

impl BackUp {
    /// The wallet's shape as the board reads it: said by the plan's own answers.
    fn board_shape(&self) -> Shape {
        let mut shape = self.shape().clone();
        shape.said = self.answers().written_text();
        shape
    }

    /// The map the board shows now.
    fn board_map(&self) -> Vec<Spot> {
        faraday_plan::stored_map(&self.board_shape(), self.answers())
    }

    /// Whether zone `z` takes the thing `t` now: as [`takes`], before or after the lock.
    fn board_takes(&self, z: Zone, t: Thing) -> bool {
        takes(&self.board_shape(), target(z, t), t, self.past_lock())
    }

    /// Whether `c` can be picked up now.
    pub fn board_movable(&self, c: Chip) -> bool {
        movable(&self.board_shape(), self.answers(), self.past_lock(), c)
    }

    /// The plan's edit `f`, made to the plan as the checklist reads it.
    pub(crate) fn board_change(&mut self, cx: &Ctx<'_>, f: &dyn Fn(&mut Answers, &Shape)) {
        let shape = self.shape().clone();
        let mut a = self.answers().clone();
        f(&mut a, &shape);
        if a != *self.answers() {
            self.set_answers(a, cx);
        }
    }

    /// Works the board out again, after the plan, the keys or what the board holds changed.
    pub(crate) fn board_refresh(&mut self, cx: &Ctx<'_>) {
        if !self.begun() {
            return;
        }
        let shape = self.board_shape();
        let mapped = Mapped::of(cx.compute, &shape, self.answers());
        let policy = self
            .wallet()
            .and_then(|id| cx.view.session.wallet(id))
            .map(|w| &w.policy);
        let built = view::build(&ViewInput {
            shape: &shape,
            answers: self.answers(),
            mapped: &mapped,
            compute: cx.compute,
            state: self.board(),
            locked: self.past_lock(),
            medium: cx.view.facts.medium,
            policy,
        });
        let mut built = built;
        for c in &mut built.places {
            if let Some(name) = self.names().get(c.p).filter(|n| !n.is_empty()) {
                c.name = faraday_text::Text::of(name);
            }
        }
        self.set_view(built);
    }

    /// What a menu is worked out from.
    fn menu_input<'a>(
        &'a self,
        shape: &'a Shape,
        cx: &'a Ctx<'a>,
        kef: &'a dyn Fn(usize) -> bool,
    ) -> MenuInput<'a> {
        MenuInput {
            shape,
            answers: self.answers(),
            locked: self.past_lock(),
            empty: &self.board().empty,
            medium: cx.view.facts.medium,
            kef_offered: kef,
        }
    }

    /// The menu of chip `c`, opened: what is held and asked is let go, and the menu is the
    /// board's.
    fn board_menu_open(&mut self, c: Chip, cx: &Ctx<'_>) {
        let shape = self.board_shape();
        let view = &cx.view;
        let kef = |i: usize| self.kef_offered(view, i);
        let from_list = self.board().list_open;
        let m = menu::open(c, &self.menu_input(&shape, cx, &kef), from_list);
        let board = self.board_mut();
        board.let_go();
        board.list_open = false;
        board.menu = Some(m);
    }

    /// Records, for the notes to follow, what a press took from `from`: each thing that left it
    /// and is now at `to` moved there, each other dropped. `before` is the map before the press.
    fn board_edits_made(&mut self, before: &[Spot], from: Zone, to: Option<Zone>) {
        let after = self.board_map();
        let Some(at_from) = at_of(before, from) else {
            return;
        };
        let at_to = to.and_then(|z| at_of(before, z));
        let now = faraday_plan::holds_at(&after, at_from);
        for w in faraday_plan::holds_at(before, at_from) {
            if now.contains(&w) {
                continue;
            }
            // What now holds it where it was not held: the zone's spot, or, for a thing kept on
            // a stick dropped on a place's card, the place's stick it went to.
            let arrived = |t: At| {
                faraday_plan::holds_at(&after, t).contains(&w)
                    && !faraday_plan::holds_at(before, t).contains(&w)
            };
            let spot = at_to.and_then(|t| match t {
                _ if arrived(t) => Some(t),
                At::Place(p) => after
                    .iter()
                    .map(|s| s.at)
                    .find(|&a| matches!(a, At::Stick(q, _) if q == p) && arrived(a)),
                _ => None,
            });
            let edit = match spot {
                Some(t) => Edit::Move(at_from, w, t),
                None => Edit::Drop(at_from, w),
            };
            self.note_edit(edit);
        }
    }

    /// Records the thing a drop from the list added to zone `to`, for the checklist to open at
    /// its item once the plan is saved. `before` is the map before the press.
    fn board_added(&mut self, before: &[Spot], to: Zone) {
        let after = self.board_map();
        let Some(at) = at_of(before, to) else {
            return;
        };
        let was = faraday_plan::holds_at(before, at);
        if let Some(w) = faraday_plan::holds_at(&after, at)
            .into_iter()
            .rev()
            .find(|w| !was.contains(w))
        {
            self.note_added(at, w);
        }
    }

    /// A press on the board. The refusal is the line to show, where the press is refused with
    /// one; a press refused silently, or not taken, changes nothing and says nothing.
    pub(crate) fn board_press(&mut self, press: BoardPress, cx: &Ctx<'_>) -> Option<Refusal> {
        // The board is Back up's plan, shown at the plan stage.
        if !self.begun() || self.stage() != Stage::Plan {
            return None;
        }
        let state = self.board().clone();
        let locked = self.past_lock();
        let refusal = self.board_act(press, &state, locked, cx);
        self.board_refresh(cx);
        refusal
    }

    fn board_act(
        &mut self,
        press: BoardPress,
        state: &super::BoardState,
        locked: bool,
        cx: &Ctx<'_>,
    ) -> Option<Refusal> {
        let after_lock = Some(Refusal::FilesAfterLock);
        // Until Customize backup the board shows the placement and takes no change.
        if !self.answers().custom
            && !matches!(
                press,
                BoardPress::Customize
                    | BoardPress::Plan(_)
                    | BoardPress::Software
                    | BoardPress::LetGo
                    | BoardPress::SeesKeep
                    | BoardPress::SeesUndo
                    | BoardPress::PartialsWholeOff
                    | BoardPress::PartialsKeep
                    | BoardPress::MenuClose
            )
        {
            return None;
        }
        // A press on anything but the open menu closes it first: its **Take off** is the chip's
        // ×.
        let in_menu = matches!(
            press,
            BoardPress::Menu(_)
                | BoardPress::MenuVerb(_)
                | BoardPress::MenuTo(_)
                | BoardPress::MenuClose
        );
        if !in_menu && state.menu.is_some() {
            self.board_mut().menu = None;
        }
        // A chip pressed in the narrow column's Add sheet opens its menu, as its dots do: the
        // sheet places by the menu, not by a tap on a chip then a box.
        if let BoardPress::Chip(c @ Chip::List(_)) = press
            && state.list_open
        {
            return self.board_act(BoardPress::Menu(c), state, locked, cx);
        }
        match press {
            BoardPress::Menu(c) => {
                self.board_mut().let_go();
                if c != Chip::List(Thing::Software) && !self.board_movable(c) {
                    return None;
                }
                self.board_menu_open(c, cx);
            }
            BoardPress::MenuVerb(v) => {
                let menu = state.menu.as_ref()?;
                if !menu.presses().contains(&press) {
                    return None;
                }
                // **Krux code…** is a list seed chip's; the others a placed chip's.
                let (chip, title) = match (v, menu.chip) {
                    (Verb::Kef, Chip::List(Thing::Seed(i))) => {
                        (Chip::List(Thing::Kef(i)), EN.board_menu_kef_to)
                    }
                    (Verb::Kef, _) | (_, Chip::List(_)) => return None,
                    (Verb::Copy, c) => (c, EN.board_menu_copy),
                    (_, c) => (c, EN.board_menu_move),
                };
                let shape = self.board_shape();
                let view = &cx.view;
                let kef = |i: usize| self.kef_offered(view, i);
                let rows = menu::boxes(chip, &self.menu_input(&shape, cx, &kef));
                if let Some(m) = self.board_mut().menu.as_mut() {
                    m.verb = Some(v);
                    m.title = Text::of(title);
                    m.rows = rows;
                }
            }
            BoardPress::MenuTo(z) => {
                let menu = state.menu.as_ref()?;
                if !menu.presses().contains(&press) {
                    return None;
                }
                self.board_mut().menu = None;
                self.board_mut().let_go();
                // The same edit a drop makes, with all that follows it: from the list for Add
                // to… and Copy to… (a second drop from the list), from its box for Move to….
                let t = match (menu.verb, menu.chip.thing()) {
                    (Some(Verb::Kef), Thing::Seed(i)) => Thing::Kef(i),
                    (_, t) => t,
                };
                return match (menu.verb, menu.chip) {
                    (Some(Verb::Move), Chip::Placed(from, _)) => {
                        self.board_put(Chip::Placed(from, t), z, cx)
                    }
                    (Some(_), _) => self.board_put(Chip::List(t), z, cx),
                    (None, _) => None,
                };
            }
            BoardPress::MenuClose => {
                self.board_mut().menu = None;
                if state.menu.as_ref().is_some_and(|m| m.from_list) {
                    self.board_mut().list_open = true;
                }
            }
            BoardPress::Customize => {
                self.board_mut().let_go();
                self.board_change(cx, &|a, _| a.custom = true);
            }
            BoardPress::Plan(r) => {
                self.board_mut().let_go();
                if locked {
                    return after_lock;
                }
                self.board_change(cx, &|a, shape| {
                    let custom = a.custom;
                    *a = r.answers(shape);
                    a.custom = custom;
                });
            }
            BoardPress::Software => {
                self.board_mut().let_go();
                if locked {
                    return after_lock;
                }
                self.board_change(cx, &|a, shape| a.toggle_software(cx.compute, shape));
            }
            BoardPress::SeesKeep => self.board_mut().sees = None,
            BoardPress::SeesUndo => {
                let before = self.board_mut().sees.take();
                if let Some(sees) = before {
                    self.board_change(cx, &|a, _| *a = sees.before.clone());
                }
            }
            BoardPress::Partials => {
                self.board_mut().let_go();
                if locked {
                    return after_lock;
                }
                if self.answers().partials_on() {
                    self.board_change(cx, &|a, shape| a.remove_partials(shape));
                    return None;
                }
                self.board_change(cx, &|a, shape| {
                    a.add_partials(cx.compute, shape);
                });
                self.board_partials_ask(cx);
            }
            BoardPress::PartialsWholeOff => {
                let offered = state.partials.as_ref().is_some_and(|(_, off)| *off);
                self.board_mut().partials = None;
                if offered {
                    self.board_change(cx, &|a, shape| a.whole_off_places(shape));
                }
            }
            BoardPress::PartialsKeep => self.board_mut().partials = None,
            BoardPress::OpenList => {
                let board = self.board_mut();
                board.let_go();
                board.list_open = true;
            }
            BoardPress::CloseList => self.board_mut().list_open = false,
            BoardPress::Chip(c) => {
                if c == Chip::List(Thing::Software) {
                    self.board_mut().let_go();
                    return self.board_put(Chip::List(Thing::Software), Zone::Scanned, cx);
                }
                if locked
                    && let Chip::Placed(z, t) = c
                    && stays_after_lock(z, t)
                {
                    self.board_mut().let_go();
                    return after_lock;
                }
                if !self.board_movable(c) || state.held == Some(c) {
                    self.board_mut().let_go();
                    return None;
                }
                let board = self.board_mut();
                board.let_go();
                board.held = Some(c);
            }
            BoardPress::Zone(z) => {
                // A press on + stick with nothing held adds an empty stick there, before and
                // after the lock.
                if let (None, Zone::NewStick(p)) = (state.held, z) {
                    let board = self.board_mut();
                    if board.empty.len() <= p {
                        board.empty.resize(p + 1, 0);
                    }
                    board.empty[p] += 1;
                    return None;
                }
                let Some(c) = state.held else {
                    // After the lock a press on paper or a stick's files says why nothing there
                    // changes.
                    if locked && matches!(kind(z), Some(Kind::Paper | Kind::Files | Kind::Public)) {
                        return after_lock;
                    }
                    return None;
                };
                self.board_mut().let_go();
                return self.board_put(c, z, cx);
            }
            BoardPress::Off(z, t) => {
                self.board_mut().let_go();
                // After the lock paper and files stay as made; a vault's stick changes as the
                // lock allows.
                if locked && stays_after_lock(z, t) {
                    return after_lock;
                }
                let before = self.board_map();
                self.board_change(cx, &|a, shape| {
                    map_edit(a, shape, |m| moved(shape, m, z, t, Zone::List));
                });
                self.board_edits_made(&before, z, None);
            }
            BoardPress::Form(z, t, k) => {
                if locked {
                    return after_lock;
                }
                self.board_change(cx, &|a, shape| {
                    // A SeedQR drawn in part is destroyed by its toggle: it goes from the
                    // answers, and the map stays as it was.
                    if let (Zone::Paper(p), Thing::Seed(i)) = (z, t)
                        && forms_in(shape, Kind::Paper, t).get(usize::from(k))
                            == Some(&What::seed_qr(i))
                        && faraday_plan::is_part(a, At::Place(p), What::seed_qr(i))
                        && !faraday_plan::holds_at(
                            &faraday_plan::stored_map(shape, a),
                            At::Place(p),
                        )
                        .contains(&What::seed_qr(i))
                    {
                        a.part.retain(|&x| x != (p, i));
                        return;
                    }
                    map_edit(a, shape, |m| form_toggled(shape, m, z, t, usize::from(k)));
                });
            }
            BoardPress::LetGo => self.board_mut().let_go(),
            BoardPress::AddPlace => {
                self.board_mut().let_go();
                // At most one place per key; a plan saved with more keeps them.
                self.board_change(cx, &|a, shape| {
                    if a.places < MAX_PLACES.min(faraday_plan::codex32::max_places_of(shape, a)) {
                        a.add_place(shape);
                    }
                });
                self.board_partials_refresh(cx);
            }
            BoardPress::RemovePlace(p) => {
                self.board_mut().let_go();
                // After the lock only the last place goes: a place before another would renumber
                // sticks already named.
                if locked && p + 1 != self.answers().places {
                    return None;
                }
                // A place that holds something asks first, with what it holds, as a vault does.
                let holds = !things_at(&self.board_map(), p).is_empty();
                if holds && state.removing_place != Some(p) {
                    self.board_mut().removing_place = Some(p);
                    return None;
                }
                return self.board_act(BoardPress::RemovePlaceSure(p), state, locked, cx);
            }
            BoardPress::RemovePlaceSure(p) => {
                self.board_mut().let_go();
                let places = self.answers().places;
                if locked && p + 1 != places {
                    return None;
                }
                self.board_change(cx, &|a, shape| a.remove_place(shape, p));
                if self.answers().places < places {
                    self.note_edit(Edit::RemovePlace(p));
                    self.place_removed(p);
                }
                self.board_partials_refresh(cx);
                // Its empty sticks go with it; the places after move down with theirs.
                if self.answers().places < places {
                    let board = self.board_mut();
                    if p < board.empty.len() {
                        board.empty.remove(p);
                    }
                }
            }
            BoardPress::AddVault => {
                self.board_mut().let_go();
                self.board_change(cx, &|a, shape| {
                    a.add_vault(shape);
                });
            }
            BoardPress::RemoveVault(v) => {
                // A vault that holds something asks first, with what it holds.
                let holds = !faraday_plan::holds_at(&self.board_map(), At::Vault(v)).is_empty();
                self.board_mut().let_go();
                if holds && state.removing != Some(v) {
                    self.board_mut().removing = Some(v);
                    return None;
                }
                self.board_change(cx, &|a, shape| a.remove_vault(shape, v));
            }
            BoardPress::VaultKeeps(v) => {
                self.board_mut().let_go();
                self.board_change(cx, &|a, _| {
                    let keeps = a.keeps_plan(v);
                    a.set_keeps_plan(v, !keeps);
                });
            }
            BoardPress::RemoveVaultSure(v) => {
                self.board_mut().let_go();
                self.board_change(cx, &|a, shape| a.remove_vault(shape, v));
            }
            BoardPress::RemoveStick(p, s) => {
                self.board_mut().let_go();
                // After the lock files stay as made: a stick that carries any goes only once it
                // carries a vault alone.
                let held = faraday_plan::holds_at(&self.board_map(), At::Stick(p, s));
                if locked && held.iter().any(|w| !matches!(w, What::VaultStick(_))) {
                    return after_lock;
                }
                self.board_change(cx, &|a, shape| {
                    map_edit(a, shape, |m| {
                        faraday_plan::edited(&m, Edit::Clear(At::Stick(p, s)), &[])
                    });
                });
                // The notes of what the stick held (kept on its place) go with it, unless the
                // place still keeps the thing.
                let after = self.board_map();
                for w in held {
                    let kept = after.iter().any(|x| {
                        matches!(x.at, At::Place(q) | At::Stick(q, _) if q == p)
                            && x.holds.iter().any(|(h, _)| *h == w)
                    });
                    if !kept {
                        self.note_edit(Edit::Drop(At::Stick(p, s), w));
                    }
                }
            }
            BoardPress::RemoveEmpty(p) => {
                let board = self.board_mut();
                board.let_go();
                board.one_empty_fewer(p);
            }
            BoardPress::RemoveSoftware => {
                self.board_mut().let_go();
                if locked {
                    return after_lock;
                }
                self.board_change(cx, &|a, shape| {
                    map_edit(a, shape, |m| {
                        let m = faraday_plan::edited(&m, Edit::Clear(At::Software), &[]);
                        faraday_plan::edited(&m, Edit::Clear(At::Files), &[])
                    });
                });
            }
        }
        None
    }

    /// Chip `c` put on zone `z`: kept there, moved there, or taken off on the list; refused when
    /// the zone does not take it, with the line about the lock after the lock.
    pub(crate) fn board_put(&mut self, c: Chip, z: Zone, cx: &Ctx<'_>) -> Option<Refusal> {
        let t = c.thing();
        let locked = self.past_lock();
        if t == Thing::Software {
            if locked {
                return Some(Refusal::FilesAfterLock);
            }
            self.board_change(cx, &|a, shape| {
                if !a.software_on(cx.compute, shape) {
                    a.toggle_software(cx.compute, shape);
                }
            });
            return None;
        }
        if z == Zone::List {
            if let Chip::Placed(from, _) = c {
                return self.board_act(BoardPress::Off(from, t), &self.board().clone(), locked, cx);
            }
            return None;
        }
        let to = target(z, t);
        if !self.board_takes(z, t) {
            return (locked && kind(to).is_some()).then_some(Refusal::FilesAfterLock);
        }
        let was = self.answers().clone();
        let before = self.board_map();
        match c {
            Chip::List(_) => {
                self.board_change(cx, &|a, shape| {
                    map_edit(a, shape, |m| added(shape, m, to, t))
                });
                self.board_added(&before, to);
            }
            Chip::Placed(from, _) => {
                self.board_change(cx, &|a, shape| {
                    map_edit(a, shape, |m| moved(shape, m, from, t, to))
                });
                self.board_edits_made(&before, from, Some(to));
            }
        }
        // A drop on an empty stick makes it the place's next stick of the plan: one empty stick
        // fewer there, the rest in their order.
        if let Zone::Empty(p, _) = to
            && self.board_map() != before
        {
            self.board_mut().one_empty_fewer(p);
        }
        self.board_sees_ask(was, cx);
        None
    }

    /// After a drop: where it brought a place keeping two seeds or more nearer a spend, or let a
    /// place see the balance it could not see before, the sheet that says so, with the plan as it
    /// was for **Take it off**. The check of each place before and after, a map worked out each.
    fn board_sees_ask(&mut self, was: Answers, cx: &Ctx<'_>) {
        let shape = self.board_shape();
        let now = self.answers().clone();
        if now == was {
            return;
        }
        let places = now.places.min(was.places);
        // Each plan mapped once for every place asked of it.
        let (now_m, was_m) = (
            Mapped::of(cx.compute, &shape, &now),
            Mapped::of(cx.compute, &shape, &was),
        );
        // Nearer a spend, at a place keeping more than one seed that signs: asked before the
        // balance. A single key's one seed is never asked about.
        let near = (0..places).filter(|_| shape.multi()).find_map(|p| {
            let r = faraday_plan::reach_on(&shape, &now_m, p)?;
            (r.seeds >= 2 && r.nearer_than(faraday_plan::reach_on(&shape, &was_m, p)))
                .then_some((p, r))
        });
        if let Some((p, r)) = near {
            let place = place_name(p);
            let k = Text::num(r.more as u64);
            let title = match (r.more, r.vault) {
                (0, false) => Text::fill(EN.board_spend_title_alone, &[place.as_str()]),
                (0, true) => Text::fill(EN.board_spend_title_alone_vault, &[place.as_str()]),
                (1, false) => Text::fill(EN.board_spend_title_one, &[place.as_str()]),
                (1, true) => Text::fill(EN.board_spend_title_vault_one, &[place.as_str()]),
                (_, false) => Text::fill(EN.board_spend_title_more, &[place.as_str(), k.as_str()]),
                (_, true) => Text::fill(
                    EN.board_spend_title_vault_more,
                    &[place.as_str(), k.as_str()],
                ),
            };
            let line = Text::fill(
                if r.vault {
                    EN.board_spend_line_vault
                } else {
                    EN.board_spend_line
                },
                &[
                    place.as_str(),
                    Text::num(r.seeds as u64).as_str(),
                    Text::num(r.of as u64).as_str(),
                ],
            );
            self.board_mut().sees = Some(Sees {
                before: was,
                title,
                line,
                spend: true,
            });
            return;
        }
        let sees = |a: &Answers, m: &Mapped, p: usize| {
            let x = faraday_plan::alone_on(&shape, a, m, At::Place(p));
            x.balance == Found::Yes && x.spend != Found::Yes
        };
        let Some(p) = (0..places).find(|&p| sees(&now, &now_m, p) && !sees(&was, &was_m, p)) else {
            return;
        };
        let held = faraday_plan::holds_at(&now_m.places, At::Place(p));
        self.board_mut().sees = Some(Sees {
            before: was,
            title: Text::fill(EN.board_sees_title, &[place_name(p).as_str()]),
            line: sees_line(&held),
            spend: false,
        });
    }

    /// While partial descriptions are on, a place added or taken off has them handed out again,
    /// every place one. Works out the hand-out, a search.
    fn board_partials_refresh(&mut self, cx: &Ctx<'_>) {
        if self.past_lock() || !self.answers().partials_on() {
            return;
        }
        self.board_change(cx, &|a, shape| {
            a.add_partials(cx.compute, shape);
        });
    }

    /// The sheet after partial descriptions are added: where the whole description is still
    /// kept, and **Take it off every place** where taking it off leaves any `M` places able to
    /// rebuild it. Works out the hand-out again, a search.
    fn board_partials_ask(&mut self, cx: &Ctx<'_>) {
        let shape = self.board_shape();
        let a = self.answers().clone();
        if !a.partials_on() {
            return;
        }
        let whole: Vec<Text> = a
            .whole_at(cx.compute, &shape)
            .into_iter()
            .map(place_name)
            .collect();
        let rebuilds = faraday_plan::hand_out(cx.compute, &shape, &a).rebuilds;
        let each = Text::of(EN.board_partials_each);
        let line = match whole.as_slice() {
            [] => each,
            [one] => Text::formatted(format_args!(
                "{} {}",
                each.as_str(),
                Text::fill(EN.board_partials_whole, &[one.as_str()]).as_str()
            )),
            [rest @ .., last] => Text::formatted(format_args!(
                "{} {}",
                each.as_str(),
                Text::fill(
                    EN.board_partials_whole,
                    &[Text::fill(
                        EN.board_sees_both,
                        &[Text::joined(rest, ", ").as_str(), last.as_str()],
                    )
                    .as_str()],
                )
                .as_str()
            )),
        };
        let off = rebuilds && !whole.is_empty();
        self.board_mut().partials = Some((line, off));
    }
}

/// The plan `a` read back, without the Krux code of a seed that is here and cannot have one (a
/// seed loaded another way since). A seed not loaded keeps its code. `refused(i)` says whether
/// seed `i` is here and refused one.
pub fn kef_dropped(mut a: Answers, refused: &dyn Fn(usize) -> bool) -> Answers {
    for spot in a.map.iter_mut().flatten() {
        spot.holds.retain(|(w, _)| match w {
            What::Written(c) if c.form == KeyForm::Krux => !refused(c.seed),
            _ => true,
        });
    }
    a
}
