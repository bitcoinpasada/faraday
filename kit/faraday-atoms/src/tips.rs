//! The tooltip's state (09 §3.3, `docs/DESIGN.md` §4, Tooltip): which tooltip shows, which is
//! coming and why, moved by the pointer, the keyboard and a finger, and the model of the one on
//! show. It draws nothing: the runtime keeps a [`Tips`], moves it by what the person does and
//! hands the frame [`Tips::model`], which the screen template draws over everything else.
//!
//! When it shows: the pointer resting on the anchor for [`TIP_DELAY_MS`], or the keyboard on its
//! owner for as long; a finger held on it for [`TIP_LONG_PRESS_MS`], whose lift then presses
//! nothing, for a rich one only: a plain tooltip is for the pointer and the keyboard, never for
//! a finger (Material). When it goes: the pointer leaving, the keyboard moving on, Escape, any
//! press.

use faraday_text::Text;
use faraday_tokens::dims::{TIP_DELAY_MS, TIP_LONG_PRESS_MS};

use crate::icon_button::{TipAnchor, TipKind};
use crate::{Pressed, Shown};

/// What brought a tooltip up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipBy {
    /// The pointer resting on the anchor.
    Hover,
    /// The keyboard on the anchor's owner.
    Focus,
    /// A finger held on the anchor.
    Touch,
    /// A press of the anchor's own button.
    Press,
}

/// The tooltip to draw: its words, which kind it is and the box of what it is about, in pixels.
#[derive(Clone)]
pub struct TipModel<'s> {
    /// What it says.
    pub text: Shown<'s>,
    /// Plain or rich.
    pub kind: TipKind,
    /// The anchor's box in pixels: x, y, width, height.
    pub at: (i32, i32, i32, i32),
}

/// Which tooltip shows, which is coming, and why: kept by the app, moved by its events, read by
/// drawing.
#[derive(Debug, Clone)]
pub struct Tips<A> {
    /// The anchors the last frame drew.
    anchors: Vec<TipAnchor<A>>,
    /// A tooltip on its way: whose, why, and since when (ms).
    coming: Option<(A, TipBy, u64)>,
    /// The tooltip showing, and why.
    shown: Option<(A, TipBy)>,
}

impl<A> Default for Tips<A> {
    fn default() -> Self {
        Tips {
            anchors: Vec::new(),
            coming: None,
            shown: None,
        }
    }
}

impl<A: Pressed> Tips<A> {
    /// The owner whose tooltip shows.
    pub fn shown(&self) -> Option<A> {
        self.shown.as_ref().map(|(a, _)| a.clone())
    }

    /// What brought the showing tooltip up.
    pub fn shown_by(&self) -> Option<TipBy> {
        self.shown.as_ref().map(|(_, by)| *by)
    }

    /// Whether a tooltip is on its way: ticks move it.
    pub fn waiting(&self) -> bool {
        self.coming.is_some()
    }

    /// The anchor under (x, y), the topmost drawn.
    fn under(&self, x: i32, y: i32) -> Option<&TipAnchor<A>> {
        self.anchors.iter().rev().find(|t| t.rect.contains(x, y))
    }

    /// Whether the last frame drew an anchor of `owner`.
    fn drawn(&self, owner: &A) -> bool {
        self.anchors.iter().any(|t| &t.press == owner)
    }

    /// Hides the tooltip. Returns whether one showed.
    fn hide(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// Takes the anchors a frame drew; a tooltip, or one coming, whose anchor the frame no
    /// longer drew goes. Returns whether one that showed went.
    pub fn set_anchors(&mut self, anchors: Vec<TipAnchor<A>>) -> bool {
        self.anchors = anchors;
        if self.coming.as_ref().is_some_and(|(a, _, _)| !self.drawn(a)) {
            self.coming = None;
        }
        match &self.shown {
            Some((a, _)) if !self.drawn(a) => self.hide(),
            _ => false,
        }
    }

    /// Starts waiting for `a`'s tooltip for `by` unless it already waits for it.
    fn expect(&mut self, a: A, by: TipBy, now: u64) {
        if self.shown().as_ref() != Some(&a)
            && !self
                .coming
                .as_ref()
                .is_some_and(|(c, b, _)| *c == a && *b == by)
        {
            self.coming = Some((a, by, now));
        }
    }

    /// Stops waiting for a tooltip `by` brought.
    fn stop(&mut self, by: TipBy) {
        if self.coming.as_ref().is_some_and(|(_, b, _)| *b == by) {
            self.coming = None;
        }
    }

    /// The pointer is at `at` with no button down, or gone (`None`), at `now` ms. Returns
    /// whether what shows changed.
    pub fn hover(&mut self, at: Option<(i32, i32)>, now: u64) -> bool {
        let over = at
            .and_then(|(x, y)| self.under(x, y))
            .map(|t| t.press.clone());
        let mut changed = false;
        if self
            .shown
            .as_ref()
            .is_some_and(|(a, by)| *by == TipBy::Hover && over.as_ref() != Some(a))
        {
            changed = self.hide();
        }
        match over {
            Some(a) => self.expect(a, TipBy::Hover, now),
            None => self.stop(TipBy::Hover),
        }
        changed
    }

    /// The keyboard is on `focused`, at `now` ms. Returns whether what shows changed.
    pub fn focus(&mut self, focused: Option<A>, now: u64) -> bool {
        let on = focused.filter(|a| self.drawn(a));
        let mut changed = false;
        if self
            .shown
            .as_ref()
            .is_some_and(|(a, by)| *by == TipBy::Focus && on.as_ref() != Some(a))
        {
            changed = self.hide();
        }
        match on {
            Some(a) => self.expect(a, TipBy::Focus, now),
            None => self.stop(TipBy::Focus),
        }
        changed
    }

    /// A finger or a button went down at (x, y), at `now` ms: any tooltip goes, and a rich one on
    /// the anchor there starts its long press (a plain one never shows to a finger). Returns
    /// whether what shows changed.
    pub fn press_down(&mut self, (x, y): (i32, i32), now: u64) -> bool {
        let changed = self.hide();
        self.coming = self
            .under(x, y)
            .filter(|t| t.kind == TipKind::Rich)
            .map(|t| (t.press.clone(), TipBy::Touch, now));
        changed
    }

    /// The finger moved to (x, y): off the anchor, or into a scroll, the long press is not one.
    pub fn press_moved(&mut self, (x, y): (i32, i32), scrolling: bool) {
        let off = match &self.coming {
            Some((a, TipBy::Touch, _)) => {
                scrolling || self.under(x, y).is_none_or(|t| &t.press != a)
            }
            _ => false,
        };
        if off {
            self.coming = None;
        }
    }

    /// The finger lifted: a press too short to be a long press is a press. A rich tooltip the
    /// long press showed stays until the next press.
    pub fn press_up(&mut self) {
        self.stop(TipBy::Touch);
    }

    /// A press of `owner`'s own button (Material: a rich tooltip may open on a click of its
    /// icon): its tooltip shows at once, and stays until the next press or Escape.
    pub fn show(&mut self, owner: A) {
        if self.drawn(&owner) {
            self.coming = None;
            self.shown = Some((owner, TipBy::Press));
        }
    }

    /// Escape: the tooltip goes. Returns whether one showed.
    pub fn dismiss(&mut self) -> bool {
        self.coming = None;
        self.hide()
    }

    /// Time moved on to `now` ms: a tooltip whose wait is over shows. Returns whether what shows
    /// changed.
    pub fn tick(&mut self, now: u64) -> bool {
        let Some((a, by, since)) = self.coming.take() else {
            return false;
        };
        let wait = if by == TipBy::Touch {
            TIP_LONG_PRESS_MS
        } else {
            TIP_DELAY_MS
        };
        if now < since + wait {
            self.coming = Some((a, by, since));
            return false;
        }
        self.shown = Some((a, by));
        true
    }

    /// The tooltip that shows, if the last frame drew its anchor: what [`draw`] takes. Its words
    /// are the anchor's own.
    pub fn model(&self) -> Option<TipModel<'static>> {
        let (owner, _) = self.shown.as_ref()?;
        let t = self.anchors.iter().find(|t| &t.press == owner)?;
        let r = t.rect;
        Some(TipModel {
            text: Shown::made(Text::from_utf8_lossy(t.text.as_bytes())),
            kind: t.kind,
            at: (r.x, r.y, r.w, r.h),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::P;
    use faraday_draw::Rect;

    fn spot(press: P, kind: TipKind) -> TipAnchor<P> {
        TipAnchor {
            rect: Rect::new(10, 10, 40, 40),
            press,
            text: "Help".to_string(),
            kind,
        }
    }

    /// Invariant: A plain tooltip shows once the pointer has rested on its anchor for the delay and goes when the pointer leaves, and a finger never brings it up.
    /// Regression: A plain tooltip pops up the moment the pointer arrives or on a touch, or stays after the pointer has left.
    /// Owner: kit
    #[test]
    fn a_plain_tooltip_is_for_the_pointer_and_waits_for_its_delay() {
        let mut tips = Tips::default();
        tips.set_anchors(vec![spot(P(1), TipKind::Plain)]);
        tips.hover(Some((20, 20)), 0);
        assert!(!tips.tick(1));
        assert!(tips.tick(10_000));
        assert_eq!(tips.shown(), Some(P(1)));
        assert!(tips.hover(None, 10_001));
        assert_eq!(tips.shown(), None);
        tips.press_down((20, 20), 0);
        assert!(!tips.waiting());
    }

    /// Invariant: A rich tooltip shows to a finger held on its anchor for the long press, and a press that lifts sooner shows nothing.
    /// Regression: The long press never fires, or fires after the finger lifted.
    /// Owner: kit
    #[test]
    fn a_rich_tooltip_shows_to_a_held_finger_only() {
        let mut tips = Tips::default();
        tips.set_anchors(vec![spot(P(2), TipKind::Rich)]);
        tips.press_down((20, 20), 0);
        tips.press_up();
        assert!(!tips.tick(10_000));
        tips.press_down((20, 20), 0);
        assert!(tips.tick(10_000));
        assert_eq!(tips.shown_by(), Some(TipBy::Touch));
    }
}
