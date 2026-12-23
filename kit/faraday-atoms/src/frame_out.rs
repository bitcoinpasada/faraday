//! What a frame gives back (04 §7.1, §7.3).

use faraday_draw::canvas::Ink;
use faraday_draw::geom::Rect;
use faraday_port::values::{Anchor, Pace};

use crate::Pressed;
use crate::hits::Hit;
use crate::region::Scrolled;

/// What the runtime keeps of the last frame. Generic over the root's press type.
pub struct FrameOut<R: Pressed> {
    /// Rect, touch target, press, sheet layer; last drawn wins.
    pub hits: Vec<Hit<R>>,
    /// The Tab order: indices into hits, in drawing order.
    pub reach: Vec<usize>,
    /// The page drawn, set by the screen template.
    pub page: Anchor,
    /// The sheets drawn over it, lowest first, set by the same.
    pub sheets: Vec<Anchor>,
    /// What slid in this frame (`Ui::slid_in`): the runtime drops the entry of what is not here.
    pub slides: Vec<Anchor>,
    /// The step of the step flow drawn, set by its template: the runtime fades through a change
    /// of it (04 §8.3, V19).
    pub step: Option<Anchor>,
    /// The screen's back link and the index in `hits` of its own press: the mouse's back button.
    pub back: Option<(R, usize)>,
    /// What Back, Escape and the mouse's back button do over the top layer drawn: a sheet's,
    /// dialog's, menu's or view's close (04 §12.6.5, V29). None: no layer is up, and they go to
    /// the root.
    pub close: Option<Close<R>>,
    /// The top layer is a menu: Up and Down move the keyboard between its items rather than
    /// scroll (04 §12.6.7).
    pub menu: bool,
    /// What the mouse's forward button presses with no layer up: a step flow's step Back left
    /// (`FlowMsg::ForwardAgain`); none, and it is the root's forward.
    pub forward: Option<R>,
    /// The anchors the frame drew, each with its rectangle.
    pub anchors: Vec<(Anchor, Rect)>,
    /// Id, view, extent: what a wheel or a finger moves.
    pub regions: Vec<Scrolled>,
    /// The anchors the frame placed, each with how it was laid and its press.
    pub laid: Vec<(Anchor, Laid, R)>,
    /// The presses of the typed lines the frame drew: a key that edits or moves a caret is
    /// theirs when one is focused.
    pub typed: Vec<R>,
    /// Of those, the ones of the top layer with a route of their own (04 §12.6.7); a line with
    /// no route, or under a sheet, is left out.
    pub keyed: Vec<Keyed<R>>,
    /// Of the typed lines, routed or not, the ones that declared what they take secret
    /// (`Typing::Private`): with a stick in the runtime sends them no key (SECURITY-MODEL).
    pub secret_typed: Vec<R>,
    /// The lines of the fields whose owner keeps the caret, each with the edges it drew its
    /// characters at: what a press on one turns into a place for the caret (`place_at`).
    pub placing: Vec<crate::field::FieldAt<R>>,
    /// The area that takes the pointer's moves (`move_over`), where the frame drew one.
    pub moves: Option<crate::moves::Moves<R>>,
    /// The press of the routed field of the top layer drawn focused, which typing goes to while
    /// the focus ring is on no field.
    pub drawn_focus: Option<R>,
    /// The field the page draws focused, where it was drawn: what the runtime scrolls into view
    /// above the on-screen keyboard (04 §12.6.7).
    pub focus_at: Option<FocusAt<R>>,
    /// The part of the page a template asked to be brought into view and focused (a card a
    /// search found): the runtime scrolls to its top once, then puts the keyboard on its first
    /// press.
    pub bring: Option<BringAt<R>>,
    /// The field the on-screen keyboard types into and its keys' indices in `hits`: a tap on
    /// one of them goes to that field, wherever the page draws its focus (04 §12.6.7).
    pub keyboard: Option<(R, core::ops::Range<usize>)>,
    /// Keys of the on-screen keyboard that send a second press after their own, and that press
    /// (Shift going off after a letter).
    pub keyboard_follows: Vec<(R, R)>,
    /// Where the keyboard's top is, pixels, when it stands over the page (the wide window's):
    /// what the field it types into is kept above (04 §12.6.7).
    pub keyboard_top: Option<i32>,
    /// The tooltip anchors the frame drew and the screen template did not take (`Ui::take_tips`):
    /// where each control with a tooltip is, its press and its text.
    pub tips: Vec<crate::icon_button::TipAnchor<R>>,
    /// The presses of the holds the frame drew (a hold sends its press when it is held to its
    /// end, never when the contact lifts).
    pub holds: Vec<R>,
    /// The holds among them that are full this frame.
    pub held: Vec<R>,
    /// The frost made under each sheet this frame for the runtime to keep (K16): none where the
    /// runtime gave one back.
    pub frosts: Vec<crate::keeps::MadeFrost>,
    /// The rows taken of each region that moves, for the runtime to keep (K16).
    pub rows: Vec<crate::keeps::MadeRows>,
    /// The room given for rows (`Ui::set_spare_rows`) that no region took.
    pub spare_rows: Vec<Vec<u8>>,
    /// How many regions were drawn as moved frames: their rows put back, only the strip painted.
    pub moved: usize,
    /// Where each of them moved: the region's view and the rows its kept rows now stand lower
    /// by (higher when negative), for the shell (05 §9).
    pub slid: Vec<(Rect, i32)>,
    /// A caret was drawn, shown or in the off half of its blink: nothing kept of this frame
    /// stands for the next while it blinks.
    pub caret: bool,
    /// When what was drawn changes by itself next, on the runtime's clock (`Ui::turns_at`).
    pub turns_at: Option<u64>,
    /// A secret was drawn (04 §11).
    pub secret: bool,
    /// Rest or Moving: motion wants another frame.
    pub pace: Pace,
    /// Only when the record is on (04 §9, V21).
    pub ink: Option<Ink>,
}

/// What Back and Escape do over a layer (04 §12.6.5, V29): every sheet, dialog, menu and view
/// that Back ends before the page gives one to its model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Close<A> {
    /// The layer's own close: the press of its way out (Cancel, Close, Keep going).
    Press(A),
    /// Back and Escape do nothing while the layer is up: a sheet that stays until it is answered
    /// (the New input sheet, F202).
    Held,
}

impl<A> Close<A> {
    /// The same close with its press lifted into the parent's.
    #[must_use]
    pub fn lifted<B>(self, lift: impl FnOnce(A) -> B) -> Close<B> {
        match self {
            Close::Press(a) => Close::Press(lift(a)),
            Close::Held => Close::Held,
        }
    }
}

/// A layout answer, never a coordinate (04 §7.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Laid {
    /// Whether there is room for it.
    Room(bool),
    /// Whether it fits.
    Fits(bool),
    /// How many rows it takes.
    Rows(u16),
}

/// A typed field of the top layer with its route (04 §12.6.7): its press, how a key typed in it
/// becomes a press, and whether it holds several lines (Up and Down are its only then).
#[derive(Clone, Debug)]
pub struct Keyed<R> {
    /// The field's press.
    pub press: R,
    /// How a key typed in it becomes a press.
    pub keys: crate::field::KeyFn<R>,
    /// Whether it holds several lines.
    pub lines: bool,
}

/// The field the page draws focused: its press, its box (with the label drawn above it) in
/// pixels, wherever the clip left it, and the regions it was drawn in, outermost first, each with
/// the pixels its offset moved the content by.
#[derive(Debug, Clone, PartialEq)]
pub struct FocusAt<R> {
    /// The field's press.
    pub press: R,
    /// Its box, label, line and caret, in pixels, as drawn this frame.
    pub rect: Rect,
    /// The regions open where it was drawn, outermost first, with each one's offset in pixels.
    pub regions: Vec<(Anchor, i32)>,
}

/// What a template asked to be brought into view: the box in pixels as drawn this frame, the
/// regions it was drawn in (outermost first, each with the pixels its offset moved the content
/// by), and the first press drawn inside it, none while that is scrolled out of sight.
#[derive(Debug, Clone, PartialEq)]
pub struct BringAt<R> {
    /// Its box, in pixels, as drawn this frame.
    pub rect: Rect,
    /// The regions open where it was drawn.
    pub regions: Vec<(Anchor, i32)>,
    /// The first press in view inside it.
    pub press: Option<R>,
    /// Which ask this is: a new number is a new ask, brought again.
    pub serial: u32,
}

impl<R> FocusAt<R> {
    /// How far, pixels (down is positive), the region seen through `view` scrolls to bring a
    /// field drawn at `rect` within it, `KEYBOARD_CLEAR` clear of its top and foot, `f` pixels a
    /// unit: as far as that and no further. Where the view is too short for the field and both
    /// clears, the clears give way; where it is too short for the field, the field's top shows.
    #[must_use]
    pub fn follow_by(rect: Rect, view: Rect, f: f32) -> i32 {
        let clear = ((faraday_tokens::dims::KEYBOARD_CLEAR * f).round() as i32)
            .min(((view.h - rect.h) / 2).max(0));
        if rect.h > view.h || rect.y < view.y + clear {
            rect.y - (view.y + clear)
        } else if rect.bottom() > view.bottom() - clear {
            rect.bottom() - (view.bottom() - clear)
        } else {
            0
        }
    }
}

/// A move of a field's caret from where it is, as a key asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// One character back.
    Left,
    /// One character on.
    Right,
    /// The text's start.
    Home,
    /// The text's end.
    End,
    /// The line above.
    Up,
    /// The line below.
    Down,
}

impl<R: Pressed> FrameOut<R> {
    /// The top layer this frame drew: the highest layer of any control or scroll region, 0 for
    /// the page. A sheet none of whose controls is on screen (the dice sheet's tracks over a
    /// small panel) is still the top layer, so it takes the wheel and the finger and what is
    /// under it takes neither (04 §7.1).
    #[must_use]
    pub fn top_layer(&self) -> u8 {
        let hits = self.hits.iter().map(|h| h.layer);
        hits.chain(self.regions.iter().map(|r| r.layer))
            .max()
            .unwrap_or(0)
    }

    /// The press that puts the caret of the field pressed with `press` where a press at pixel
    /// `(x, y)` landed: between the two characters nearest it on the line under it, or the
    /// nearest line, as this frame drew them; `double` where it is a second press soon after one
    /// that placed the caret. `None` where the field's owner keeps no caret.
    pub fn place_at(&self, press: &R, at: (i32, i32), double: bool) -> Option<R> {
        self.place_with(press, at, double, false)
    }

    /// The press that extends the selection of the field pressed with `press` to where a drag
    /// at pixel `(x, y)` is, the drag having begun in the field.
    pub fn drag_at(&self, press: &R, at: (i32, i32)) -> Option<R> {
        self.place_with(press, at, false, true)
    }

    /// The press that moves the caret of the field pressed with `press` by `step`, from where this frame drew it; `grow` (Shift held) runs the selection from where
    /// it was. `None` where the field's owner keeps no caret, no caret is drawn in it, or Up is
    /// pressed on its first line or Down on its last.
    pub fn step_at(&self, press: &R, step: Step, grow: bool) -> Option<R> {
        let lines: Vec<_> = self.placing.iter().filter(|f| f.action == *press).collect();
        let (row, caret) = lines
            .iter()
            .enumerate()
            .find_map(|(n, f)| f.caret.map(|c| (n, c)))?;
        let line = lines[row];
        let here = line.first + caret;
        let to = match step {
            Step::Left => here.saturating_sub(1),
            Step::Right => here + 1,
            Step::Home => 0,
            // The field holds it to its text's end.
            Step::End => usize::MAX,
            Step::Up | Step::Down => {
                let x = *line.edges.get(caret)?;
                let next = if step == Step::Up {
                    row.checked_sub(1)?
                } else {
                    row + 1
                };
                lines.get(next)?.index_at(x)
            }
        };
        line.keys.place(crate::field::Place {
            to,
            double: false,
            drag: grow,
        })
    }

    fn place_with(&self, press: &R, (x, y): (i32, i32), double: bool, drag: bool) -> Option<R> {
        let line = self
            .placing
            .iter()
            .filter(|f| f.action == *press)
            .min_by_key(|f| {
                let rows = match f.band {
                    Some((top, _)) if y < top => top - y,
                    Some((_, bottom)) if y >= bottom => y - bottom + 1,
                    _ => 0,
                };
                let (l, r) = f.reach.unwrap_or((
                    f.edges.first().copied().unwrap_or(x),
                    f.edges.last().copied().unwrap_or(x),
                ));
                (rows, (l - x).max(x - r).max(0))
            })?;
        line.keys.place(crate::field::Place {
            to: line.index_at(x),
            double,
            drag,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Step;
    use crate::field::{FieldAt, KeyFn};
    use crate::ui::testing::{P, at_rest, canvas};
    use crate::{MotionStore, Theme, Ui};

    /// Invariant: Up and Down take the caret of a field to the character nearest its column on the line above or below, a line's first character being of that line; on the first line and the last there is no such place, and with Shift the press grows the selection.
    /// Regression: Up on the first line jumps to the text's start instead of being left to the page to scroll, or a caret at a line's start is taken for the end of the line before.
    /// Owner: kit
    #[test]
    fn a_caret_key_steps_from_where_the_caret_was_drawn() {
        // Two lines of three characters, the caret before character `at`.
        let out = |at: usize| {
            let mut c = canvas(160);
            let mut store = MotionStore::new();
            let pointer = at_rest(None);
            let mut ui: Ui<'_, P> =
                Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
            for first in [0, 3] {
                ui.fields.push(FieldAt {
                    action: P(1),
                    first,
                    edges: vec![0, 10, 20, 30],
                    band: Some((first as i32 * 10, first as i32 * 10 + 30)),
                    keys: KeyFn::root(crate::Typing::Private)
                        .placed(|p| P(p.to.min(50) as u8 + if p.drag { 100 } else { 0 })),
                    reach: None,
                    caret: (at / 3 == first / 3).then(|| at - first),
                });
            }
            ui.finish()
        };
        let step = |at, by, grow| out(at).step_at(&P(1), by, grow);
        assert_eq!(step(4, Step::Up, false), Some(P(1)));
        assert_eq!(step(3, Step::Up, false), Some(P(0)));
        assert_eq!(step(1, Step::Down, true), Some(P(104)));
        assert_eq!(step(1, Step::Up, false), None);
        assert_eq!(step(4, Step::Down, false), None);
        assert_eq!(step(3, Step::Left, true), Some(P(102)));
        assert_eq!(step(4, Step::End, true), Some(P(150)));
        assert_eq!(out(1).step_at(&P(2), Step::Down, false), None);
    }
}
