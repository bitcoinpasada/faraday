//! What a check reads from the runtime (05 §9).

use faraday_atoms::{Anchor, ComponentId, Hit};
use faraday_draw::canvas::Ink;

use crate::root::Root;
use crate::runtime::Runtime;

const NO_PAGE: Anchor = Anchor { scope: "", n: 0 };

impl<R: Root> Runtime<R> {
    /// What the last frame shows and keeps, and what the last event did.
    pub fn seen(&self) -> Seen<'_> {
        let out = self.frame.last();
        Seen {
            ink: out.and_then(|out| out.ink.as_ref()),
            kept: self
                .frame
                .frosts
                .iter()
                .map(|k| KeptImage {
                    id: ComponentId(k.page, k.sheet),
                    taken_at: k.taken_at,
                    secret: k.secret,
                    pixels: k.pixels.expose().as_slice(),
                })
                .chain(self.frame.rows.iter().map(|k| KeptImage {
                    id: ComponentId(k.page, k.region),
                    taken_at: k.taken_at,
                    secret: k.secret,
                    pixels: k.pixels.expose().as_slice(),
                }))
                .chain(
                    self.frame
                        .fade
                        .iter()
                        .filter(|f| !f.pixels.expose().is_empty())
                        .map(|f| KeptImage {
                            id: ComponentId(f.page, f.step),
                            taken_at: f.began_ms,
                            secret: f.secret,
                            pixels: f.pixels.expose().as_slice(),
                        }),
                )
                .chain(self.frame.turn.iter().map(|t| KeptImage {
                    id: ComponentId(t.page, t.page),
                    taken_at: t.began_ms,
                    secret: t.secret,
                    pixels: t.pixels.expose().as_slice(),
                }))
                .chain(self.frame.drawn_kept().map(|pixels| {
                    let page = out.map_or(NO_PAGE, |out| out.page);
                    KeptImage {
                        id: ComponentId(page, page),
                        taken_at: self.clock.now_ms,
                        secret: out.is_some_and(|out| out.secret),
                        pixels,
                    }
                }))
                .collect(),
            page: out.map_or(NO_PAGE, |out| out.page),
            sheets: out.map_or(&[], |out| out.sheets.as_slice()),
            marks: &self.marks,
            turning: self.frame.fade.is_some() || self.frame.turn.is_some(),
            sliding: self.motion.slide_running(self.clock.now_ms),
            #[cfg(feature = "test-support")]
            scrolled: out.map_or_else(Vec::new, |out| {
                let at = |id| self.motion.offset_of(&ComponentId(out.page, id));
                out.regions.iter().map(|r| (r.id, at(r.id))).collect()
            }),
            canvas: self.frame.canvas_seen(),
        }
    }

    /// The press targets the last frame drew, in drawing order: what the tour root's touch-target
    /// walk reads (07 §5.2). Read-only, like `seen`.
    pub fn hits(&self) -> &[Hit<R::Press>] {
        if let Some(seen) = self.frame.seen_hits.as_deref() {
            return seen;
        }
        self.frame.last().map_or(&[], |out| out.hits.as_slice())
    }

    /// The press the keyboard focus is on: what a product's test reads of where a template put
    /// the focus. Read-only, like `seen`.
    pub fn focused(&self) -> Option<&R::Press> {
        self.frame.pointer.focused.as_ref()
    }

    /// Whether a note is on show (04 §10): read-only, like `seen`, for a product's test.
    pub fn note_shown(&self) -> bool {
        self.notes.up(self.clock.now_ms).is_some()
    }

    /// Turn the ink record on (04 V21). The tour root's, the leak crate's and test support's
    /// only (clippy `disallowed-methods`).
    pub fn record_ink(&mut self, on: bool) {
        self.frame.ink = on;
    }

    /// The frames after this run their passes over the pixels (a kept frame shown, a pane's
    /// glide) in at most `n` bands of rows across threads; 1 runs them on the root's thread
    /// alone. A check's, to compare the two.
    pub fn paint_in_bands(&mut self, n: usize) {
        self.frame.bands = n.max(1);
    }

    /// The frames after this are recorded as a call list and painted in the bands
    /// `paint_in_bands` allows (on), or painted as they are drawn (off), whatever the machine:
    /// what the device app does on the Pi. A check's, to compare the two.
    pub fn record_in_bands(&mut self, on: bool) {
        self.frame.records = on;
    }

    /// The frames after this are drawn without being painted (on): the hits, the ink, the regions
    /// and the motion are those of a painted frame, and the pixels mean nothing. Off, what was
    /// kept unpainted is dropped and the next frame is painted whole. A check's, for a run that
    /// looks at no picture.
    #[cfg(feature = "test-support")]
    pub fn leave_unpainted(&mut self, on: bool) {
        if self.frame.unpainted && !on {
            self.frame.drop_kept();
        }
        self.frame.unpainted = on;
        self.frame.want();
    }

    /// Every step of a fade after this is drawn (on), rather than shown over the frame as last
    /// drawn with nothing drawn (off, as the app runs). A check's, to compare the two.
    pub fn draw_each_step(&mut self, on: bool) {
        self.frame.draw_each_step = on;
    }
}

/// What the runtime saw of a frame.
pub struct Seen<'a> {
    /// The last frame's `FrameOut::ink`; `None` unless the record is on.
    pub ink: Option<&'a Ink>,
    /// Every image the runtime keeps: a sheet's frost, a moved region's rows, a fade's frame, a
    /// change of page's or of sheets' frame.
    pub kept: Vec<KeptImage<'a>>,
    /// `FrameOut::page`, set by the screen template.
    pub page: Anchor,
    /// `FrameOut::sheets`, the lowest first.
    pub sheets: &'a [Anchor],
    /// For the last event.
    pub marks: &'a [Mark],
    /// The last frame is part way through a step's fade or a change of page or of sheets: what
    /// it shows is not yet the screen the state draws.
    pub turning: bool,
    /// A pane or a sheet is part way through sliding in: what a person waits for before pressing
    /// in it (F352 point 3).
    pub sliding: bool,
    /// How far each region of the last frame is scrolled, in design units, in drawing order.
    #[cfg(feature = "test-support")]
    pub scrolled: Vec<(Anchor, f32)>,
    /// The canvas the runtime keeps from frame to frame.
    pub canvas: CanvasSeen,
}

/// What the canvas kept from frame to frame shows a check: that a frame drawn again starts with
/// the glyphs the one before filled, and that a lock leaves none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CanvasSeen {
    /// The canvases made since the runtime started: one, and one more at each change of the
    /// display's size or scale and at the first frame after a lock.
    pub made: u64,
    /// The glyph bitmaps the last frame found cached when it began.
    pub glyphs_found: usize,
    /// The glyph bitmaps cached now; none after a lock.
    pub glyphs: usize,
    /// The most bands of rows a pass over the last frame's pixels ran in, across threads; 1
    /// where it ran on the root's thread alone, or there was none.
    pub bands: usize,
    /// The frames the root drew since the runtime started.
    pub drawn: u64,
    /// The steps of a fade shown since the runtime started without a frame drawn: the kept
    /// frame shown over the frame as it was last drawn.
    pub steps_kept: u64,
    /// The regions' rows the frames took since the runtime started into room of their own, not
    /// the room the rows kept before were given back as: none on a frame at rest.
    pub rows_room: u64,
}

/// What the runtime marked as it worked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// A lock began.
    LockBegun,
    /// A screen was hidden.
    Hidden,
    /// Screens were hidden.
    Hides,
    /// A model was dropped.
    ModelDropped,
    /// A model was built.
    ModelBuilt,
}

/// An image of a component kept for a test.
pub struct KeptImage<'a> {
    /// The component's id.
    pub id: ComponentId,
    /// The time the image was taken.
    pub taken_at: u64,
    /// Whether it shows a secret.
    pub secret: bool,
    /// The image's pixels.
    pub pixels: &'a [u8],
}
