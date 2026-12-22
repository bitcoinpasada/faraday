//! A page whose content changes in place keeps what was last pressed on it where it was on
//! screen, or where that is gone the nearest control drawn before it, within the page's new
//! length: for a root that asks (`Root::keeps_pressed`; `docs/STARTER.md` §3.1d). A page opened
//! or scrolled since forgets the press.

use faraday_atoms::motion::Motion;
use faraday_atoms::{ComponentId, Hit, Pressed};
use faraday_draw::geom::Rect;
use faraday_port::values::Anchor;

use crate::root::{Root, Tops};
use crate::runtime::Runtime;

/// A control as it stood: its press, its top and its foot in pixels. An edge the region cut off
/// is not known.
type Mark<P> = (P, Option<i32>, Option<i32>);

/// What was last pressed on a page and the controls drawn before it in its region.
pub(crate) struct KeptPlace<P> {
    page: Anchor,
    region: Anchor,
    /// The region's offset, units: any other is a scroll made since.
    offset: f32,
    /// The pressed control first, then those before it, nearest first.
    marks: Vec<Mark<P>>,
}

/// `hit` as it stands in `view`, where it is the page's and shows there.
fn mark_of<P: Pressed>(hit: &Hit<P>, view: Rect) -> Option<Mark<P>> {
    let shows = hit.layer == 0 && !hit.rect.intersect(&view).is_empty();
    shows.then(|| {
        (
            hit.press.clone(),
            (hit.rect.y > view.y).then_some(hit.rect.y),
            (hit.rect.bottom() < view.bottom()).then_some(hit.rect.bottom()),
        )
    })
}

impl<P: Pressed> KeptPlace<P> {
    /// How far down, pixels, the first of the marks still drawn has moved.
    fn moved(&self, hits: &[Hit<P>], view: Rect) -> Option<i32> {
        self.marks.iter().find_map(|(press, top, foot)| {
            let (_, t, b) = hits
                .iter()
                .filter(|h| h.press == *press)
                .find_map(|h| mark_of(h, view))?;
            match (*top, t, *foot, b) {
                (Some(was), Some(is), ..) | (_, _, Some(was), Some(is)) => Some(is - was),
                _ => None,
            }
        })
    }
}

impl<R: Root> Runtime<R> {
    fn keeps_pressed(&self) -> bool {
        let Some(tops) = Tops::lend(&self.tops) else {
            return false;
        };
        self.root.keeps_pressed(&tops)
    }

    /// Notes `press`, released on the page, and the controls drawn before it, where they stand.
    pub(super) fn mark_place(&mut self, press: &R::Press) {
        self.frame.place = None;
        if !self.keeps_pressed() {
            return;
        }
        let Some(out) = self.frame.out.as_ref().filter(|out| out.sheets.is_empty()) else {
            return;
        };
        let Some(at) = out
            .hits
            .iter()
            .rposition(|h| h.layer == 0 && h.press == *press)
        else {
            return;
        };
        let rect = out.hits[at].rect;
        let Some(region) = out
            .regions
            .iter()
            .rev()
            .find(|r| r.layer == 0 && !r.view.intersect(&rect).is_empty())
        else {
            return;
        };
        let marks = core::iter::once(at)
            .chain((0..at).rev())
            .filter_map(|i| mark_of(&out.hits[i], region.view))
            .collect();
        self.frame.place = Some(KeptPlace {
            page: out.page,
            region: region.id,
            offset: self.motion.offset_of(&ComponentId(out.page, region.id)),
            marks,
        });
    }

    /// Each region scrolled past what it now holds (a long sheet answered with one line) comes
    /// back to its end. Returns whether one did.
    fn back_to_their_ends(&mut self) -> bool {
        let f = self.scale().max(0.1);
        let Some(out) = self.frame.out.as_ref() else {
            return false;
        };
        let mut any = false;
        for region in &out.regions {
            let id = ComponentId(out.page, region.id);
            let max = (region.extent.h - region.view.h).max(0) as f32 / f;
            if (self.motion.offset_of(&id) - max) * f < 0.5 {
                continue;
            }
            self.motion.set(
                id,
                Motion::Region {
                    offset: max,
                    velocity: 0.0,
                    stretch: 0.0,
                    extent: max,
                    bar_shown_ms: 0,
                },
            );
            any = true;
        }
        any
    }

    /// After a frame: a region whose content moved what was last pressed scrolls by as far, and
    /// one scrolled past what its page now holds comes back to its end. Returns whether either
    /// did, so the frame is drawn again before it is shown.
    pub(super) fn keep_place(&mut self) -> bool {
        if !self.keeps_pressed() {
            self.frame.place = None;
            return self.back_to_their_ends();
        }
        let f = self.scale().max(0.1);
        let Some(out) = self.frame.out.as_ref() else {
            return false;
        };
        if !out.sheets.is_empty() {
            return self.back_to_their_ends();
        }
        let motion = &mut self.motion;
        let stale = self.frame.place.as_ref().is_some_and(|p| {
            p.page != out.page || motion.offset_of(&ComponentId(p.page, p.region)) != p.offset
        });
        if stale {
            self.frame.place = None;
        }
        let mut any = false;
        for region in out.regions.iter().filter(|r| r.layer == 0) {
            let id = ComponentId(out.page, region.id);
            let offset = motion.offset_of(&id);
            let max = (region.extent.h - region.view.h).max(0) as f32 / f;
            let mut place = self.frame.place.as_mut().filter(|p| p.region == region.id);
            let moved = place
                .as_ref()
                .and_then(|p| p.moved(&out.hits, region.view))
                .unwrap_or(0);
            let to = (offset + moved as f32 / f).clamp(0.0, max);
            if (to - offset).abs() * f < 0.5 {
                continue;
            }
            motion.set(
                id,
                Motion::Region {
                    offset: to,
                    velocity: 0.0,
                    stretch: 0.0,
                    extent: max,
                    bar_shown_ms: 0,
                },
            );
            if let Some(place) = place.take() {
                place.offset = to;
            }
            any = true;
        }
        any
    }
}
