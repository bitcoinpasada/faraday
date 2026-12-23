//! The motion store: what a component's motion needs between frames (04 §8.1).

use faraday_draw::geom::Rect;
use faraday_port::values::Anchor;

/// Owned by the runtime, lent to each frame's `Ui`: entries keyed by (page anchor, component
/// anchor).
pub struct MotionStore {
    entries: Vec<(ComponentId, Motion)>,
    /// How far each region still has to glide, units (down is positive): a wheel notch or an
    /// arrow key asked for it and the offset follows ([`MotionStore::glide_region`]).
    glides: Vec<(ComponentId, f32)>,
    /// The heights of a component's parts, kept for the next frame (04 V15), each list with the
    /// key it was measured under ([`HeightsKey`]): a different key is a different list.
    heights: Vec<(ComponentId, HeightsKey, Vec<f32>)>,
    /// Reduce motion: nothing coasts, stretches or glides; each goes to its end at once.
    rigid: bool,
}

impl MotionStore {
    /// The runtime's only: the one store, empty.
    #[expect(
        clippy::new_without_default,
        reason = "only the runtime makes the motion store (01 R1)"
    )]
    pub fn new() -> MotionStore {
        MotionStore {
            entries: Vec::new(),
            glides: Vec::new(),
            heights: Vec::new(),
            rigid: false,
        }
    }

    /// Sets Reduce motion (04 §8.1): while it is on a pan follows the fingers and stops at an
    /// end, a lift leaves no coast or spring, and a glide is a jump. The runtime's, from the
    /// person's setting, before it handles an input and each tick.
    pub fn set_rigid(&mut self, rigid: bool) {
        self.rigid = rigid;
    }

    /// Whether Reduce motion is on.
    pub fn rigid(&self) -> bool {
        self.rigid
    }

    /// The heights `id` kept under `key`, if it kept them under that key.
    pub fn kept_heights(&self, id: &ComponentId, key: HeightsKey) -> Option<&[f32]> {
        self.heights
            .iter()
            .find(|(k, kk, _)| k == id && *kk == key)
            .map(|(_, _, h)| h.as_slice())
    }

    /// Keeps `heights` for `id` under `key`, replacing its list.
    pub fn keep_heights(&mut self, id: ComponentId, key: HeightsKey, heights: &[f32]) {
        match self.heights.iter_mut().find(|(k, _, _)| *k == id) {
            Some(e) if e.1 == key && e.2 == heights => {}
            Some(e) => *e = (id, key, heights.to_vec()),
            None => self.heights.push((id, key, heights.to_vec())),
        }
    }

    /// The entry of a component, if a frame kept one.
    pub fn get(&self, id: &ComponentId) -> Option<&Motion> {
        self.entries.iter().find(|(k, _)| k == id).map(|(_, m)| m)
    }

    /// Keeps `motion` for a component, replacing its entry.
    pub fn set(&mut self, id: ComponentId, motion: Motion) {
        match self.entries.iter_mut().find(|(k, _)| *k == id) {
            Some(e) => e.1 = motion,
            None => self.entries.push((id, motion)),
        }
    }

    /// Scrolls the region `id` by `by` units (down is positive) within `0..=max` units and, when
    /// that moves it, keeps the time `now_ms` as the moment its content last moved, which is
    /// what shows the overlay scrollbar and fades it (`Motion::Region`). The runtime's, at a
    /// wheel or a finger. Returns whether the offset changed.
    pub fn scroll_region(&mut self, id: ComponentId, by: f32, max: f32, now_ms: u64) -> bool {
        let offset = match self.get(&id) {
            Some(Motion::Region { offset, .. }) => *offset,
            _ => 0.0,
        };
        let moved = (offset + by).clamp(0.0, max.max(0.0));
        if (moved - offset).abs() < f32::EPSILON {
            return false;
        }
        // A jump takes the content where it asks: a coast, a stretch, a glide or a follow stops.
        self.glides.retain(|(k, _)| *k != id);
        self.stop_follow(id);
        self.set(
            id,
            Motion::Region {
                offset: moved,
                velocity: 0.0,
                stretch: 0.0,
                extent: max,
                // 0 means the content has not moved since the region opened.
                bar_shown_ms: now_ms.max(1),
            },
        );
        true
    }

    /// How far the region `id` still has to glide, in units; 0 at rest.
    pub fn glide_left(&self, id: &ComponentId) -> f32 {
        self.glides
            .iter()
            .find(|(k, _)| k == id)
            .map_or(0.0, |(_, left)| *left)
    }

    /// A wheel notch or an arrow key asks the region `id` to move by `by` units (down is
    /// positive) within `0..=max`: it glides there, each frame closing the share of what is left
    /// that `GLIDE_TAU_MS` gives, and a notch before the last has ended adds to it; it ends where
    /// a jump of the same would, and stops hard at an end. Under Reduce motion it is that jump.
    /// A coast stops. Returns whether the offset changed or will.
    pub fn glide_region(&mut self, id: ComponentId, by: f32, max: f32, now_ms: u64) -> bool {
        if self.rigid {
            return self.scroll_region(id, by, max, now_ms);
        }
        let (offset, velocity, stretch, _) = self.region_of(&id);
        let left = self.glide_left(&id);
        let target = (offset + left + by).clamp(0.0, max.max(0.0));
        let left = target - offset;
        self.glides.retain(|(k, _)| *k != id);
        self.stop_follow(id);
        if left.abs() < f32::EPSILON {
            return false;
        }
        self.glides.push((id, left));
        self.set(
            id,
            Motion::Region {
                offset,
                velocity: if stretch == 0.0 { 0.0 } else { velocity },
                stretch,
                extent: max,
                bar_shown_ms: now_ms.max(1),
            },
        );
        true
    }

    /// How far the region `id` is scrolled, units (a glide under way not counted); none kept is 0.
    pub fn offset_of(&self, id: &ComponentId) -> f32 {
        self.region_of(id).0
    }

    /// The region `id` starts at its top at once (a `ViewOrder::Top`): a glide, a coast or a
    /// stretch ends. Returns whether anything moved.
    pub fn top_region(&mut self, id: ComponentId, max: f32, now_ms: u64) -> bool {
        let gliding = self.glides.iter().any(|(k, _)| *k == id);
        self.glides.retain(|(k, _)| *k != id);
        let (offset, _, stretch, _) = self.region_of(&id);
        if offset == 0.0 && stretch == 0.0 {
            return gliding;
        }
        self.set(
            id,
            Motion::Region {
                offset: 0.0,
                velocity: 0.0,
                stretch: 0.0,
                extent: max,
                bar_shown_ms: now_ms.max(1),
            },
        );
        true
    }

    /// Whether the region `id`, scrolling `0..=max` units, can still move in the direction of
    /// `by` (down is positive), counting a glide still under way: it is not at that end. The
    /// wheel goes to the innermost region that can, else the next one out.
    pub fn can_move(&self, id: &ComponentId, by: f32, max: f32) -> bool {
        let (offset, ..) = self.region_of(id);
        let left = self
            .glides
            .iter()
            .find(|(k, _)| k == id)
            .map_or(0.0, |(_, l)| *l);
        let at = (offset + left).clamp(0.0, max.max(0.0));
        if by > 0.0 {
            at < max - f32::EPSILON
        } else if by < 0.0 {
            at > f32::EPSILON
        } else {
            max > 0.0
        }
    }

    /// Where the region `id` is panned across, units: the entry that goes with its own
    /// ([`MotionStore::pan_across`]); none kept is 0.
    pub fn across_of(&self, id: &ComponentId) -> f32 {
        match self.get(&across_key(*id)) {
            Some(Motion::Across { offset, .. }) => *offset,
            _ => 0.0,
        }
    }

    /// The region `id` is panned across by `by` units (right is positive) within `0..=max`, as a
    /// wheel or a finger moves it: at once, no stretch and no coast. Keeps `now_ms` as the moment
    /// it moved, which shows the bar along its foot. Returns whether the offset changed.
    pub fn pan_across(&mut self, id: ComponentId, by: f32, max: f32, now_ms: u64) -> bool {
        self.stop_follow(id);
        let key = across_key(id);
        let (offset, followed, _) = self.across_entry(&key);
        let moved = (offset + by).clamp(0.0, max.max(0.0));
        if (moved - offset).abs() < f32::EPSILON {
            return false;
        }
        self.set(
            key,
            Motion::Across {
                offset: moved,
                followed,
                bar_shown_ms: now_ms.max(1),
            },
        );
        true
    }

    /// Puts the region `id` across at `offset` units on the page's own account (a view that
    /// follows what it shows), keeping `followed` as what it followed; the bar is not shown.
    pub fn set_across(&mut self, id: ComponentId, offset: f32, followed: u32) {
        let key = across_key(id);
        let (_, _, last) = self.across_entry(&key);
        self.set(
            key,
            Motion::Across {
                offset,
                followed,
                bar_shown_ms: last,
            },
        );
    }

    /// What the region `id` last followed (0: nothing).
    pub fn followed_of(&self, id: &ComponentId) -> u32 {
        match self.get(&across_key(*id)) {
            Some(Motion::Across { followed, .. }) => *followed,
            _ => 0,
        }
    }

    fn across_entry(&self, key: &ComponentId) -> (f32, u32, u64) {
        match self.get(key) {
            Some(Motion::Across {
                offset,
                followed,
                bar_shown_ms,
            }) => (*offset, *followed, *bar_shown_ms),
            _ => (0.0, 0, 0),
        }
    }

    /// The region `id` as kept: offset, velocity, stretch, bar time; a fresh one at rest.
    fn region_of(&self, id: &ComponentId) -> (f32, f32, f32, u64) {
        match self.get(id) {
            Some(Motion::Region {
                offset,
                velocity,
                stretch,
                bar_shown_ms,
                ..
            }) => (*offset, *velocity, *stretch, *bar_shown_ms),
            _ => (0.0, 0.0, 0.0, 0),
        }
    }

    /// The fingers moved the region `id` by `by` units (down is positive), seen through a view
    /// `view` units tall and scrolling `0..=max`: the content follows at once and, pushed past an
    /// end, stretches like rubber. `began` is the first move of a pan, which catches a stretch
    /// still springing back where it is and starts the speed again. The speed is kept for the
    /// fling ([`MotionStore::release_region`]). Returns whether the offset or the stretch moved.
    pub fn pan_region(&mut self, id: ComponentId, pan: Pan, max: f32, now_ms: u64) -> bool {
        let Pan { by, view, began } = pan;
        let (offset, velocity, stretch, last) = self.region_of(&id);
        // A region with nothing to scroll stays still: it is not pulled past an end it has no
        // distance to.
        if max <= 0.0 {
            return false;
        }
        if self.rigid {
            return self.scroll_region(id, by, max, now_ms);
        }
        self.glides.retain(|(k, _)| *k != id);
        self.stop_follow(id);
        let recent = !began && last > 0 && now_ms.saturating_sub(last) <= PAN_RECENT_MS;
        let dt = if recent {
            now_ms.saturating_sub(last).max(1)
        } else {
            FIRST_STEP_MS
        } as f32;
        let seen = by / dt;
        let velocity = if recent {
            velocity * 0.4 + seen * 0.6
        } else {
            seen
        };
        let mut pushed = if stretch == 0.0 {
            0.0
        } else {
            unrubber(stretch, view)
        };
        let mut by = by;
        if pushed != 0.0 {
            let back = pushed + by;
            if back.signum() == pushed.signum() {
                // Still past the end: the stretch takes all of it.
                pushed = back;
                by = 0.0;
            } else {
                pushed = 0.0;
                by = back;
            }
        }
        let mut moved = offset;
        if pushed == 0.0 {
            let want = offset + by;
            moved = want.clamp(0.0, max);
            pushed = want - moved;
        }
        let shown = rubber(pushed, view);
        let changed = (moved - offset).abs() >= f32::EPSILON || (shown - stretch).abs() > 1e-4;
        self.set(
            id,
            Motion::Region {
                offset: moved,
                velocity,
                stretch: shown,
                extent: max,
                bar_shown_ms: if changed { now_ms.max(1) } else { last },
            },
        );
        changed
    }

    /// The fingers lifted from the region `id` at `now_ms`: a stretch springs back from rest, a
    /// flick coasts on at the speed the last moves saw, and fingers that stopped before they
    /// lifted leave none. `f` is pixels per unit. Returns whether it keeps moving.
    pub fn release_region(&mut self, id: ComponentId, f: f32, now_ms: u64) -> bool {
        let Some(Motion::Region {
            offset,
            velocity,
            stretch,
            extent,
            bar_shown_ms,
        }) = self.get(&id).copied()
        else {
            return false;
        };
        let fresh = bar_shown_ms > 0 && now_ms.saturating_sub(bar_shown_ms) <= PAN_RECENT_MS;
        let velocity = if stretch != 0.0 || !fresh || (velocity * f).abs() < COAST_STOP_PX_MS {
            0.0
        } else {
            velocity
        };
        self.set(
            id,
            Motion::Region {
                offset,
                velocity,
                stretch,
                extent,
                bar_shown_ms,
            },
        );
        stretch != 0.0 || velocity != 0.0
    }

    /// A touch on the region `id` stops a coast where it is. Returns whether one was going.
    pub fn stop_coast(&mut self, id: ComponentId) -> bool {
        match self.get(&id).copied() {
            Some(Motion::Region {
                offset,
                velocity,
                stretch,
                extent,
                bar_shown_ms,
            }) if stretch == 0.0 && velocity != 0.0 => {
                self.set(
                    id,
                    Motion::Region {
                        offset,
                        velocity: 0.0,
                        stretch,
                        extent,
                        bar_shown_ms,
                    },
                );
                true
            }
            _ => false,
        }
    }

    /// Advances every region's own motion by `dt_ms` of the frame clock, but for the one the
    /// fingers hold (`panning`): a flick coasts and slows (its speed falls by e every
    /// `COAST_TAU_MS`); one that runs into an end carries its speed into a stretch; a stretch
    /// springs back, critically damped. `f` is pixels per unit. Returns whether anything moved.
    pub fn advance(&mut self, dt_ms: u64, f: f32, panning: Option<ComponentId>) -> bool {
        let dt = dt_ms.min(MAX_STEP_MS) as f32;
        let mut moved = self.advance_glides(dt, f);
        for (id, motion) in &mut self.entries {
            let Motion::Region {
                offset,
                velocity,
                stretch,
                extent,
                bar_shown_ms,
            } = motion
            else {
                continue;
            };
            if self.rigid && (*velocity != 0.0 || *stretch != 0.0) {
                // Reduce motion: what coasted or stretched is at rest at once.
                (*velocity, *stretch) = (0.0, 0.0);
                moved = true;
                continue;
            }
            if Some(*id) == panning || (*velocity == 0.0 && *stretch == 0.0) || dt == 0.0 {
                continue;
            }
            moved = true;
            if *stretch == 0.0 {
                let decay = (-dt / COAST_TAU_MS).exp();
                let want = *offset + *velocity * COAST_TAU_MS * (1.0 - decay);
                let held = want.clamp(0.0, extent.max(0.0));
                *offset = held;
                *velocity *= decay;
                if (want - held).abs() < f32::EPSILON {
                    if (*velocity * f).abs() < COAST_STOP_PX_MS {
                        *velocity = 0.0;
                    }
                    *bar_shown_ms = (*bar_shown_ms).max(1);
                    continue;
                }
                // It ran into an end: the speed it had carries into a stretch that springs back.
            }
            let (mut x, mut v) = (*stretch, *velocity);
            for _ in 0..dt as u32 {
                let a = -SPRING_OMEGA * SPRING_OMEGA * x - 2.0 * SPRING_OMEGA * v;
                v += a;
                x += v;
            }
            if (x * f).abs() < 0.5 && (v * f).abs() < 0.05 {
                (x, v) = (0.0, 0.0);
            }
            *stretch = x;
            *velocity = v;
        }
        moved
    }

    /// Moves each glide on by `dt` ms: it closes `1 - e^(-dt / GLIDE_TAU_MS)` of what is left,
    /// all of it once under half a pixel (or at once under Reduce motion). Returns whether any
    /// moved.
    fn advance_glides(&mut self, dt: f32, f: f32) -> bool {
        if self.glides.is_empty() {
            return false;
        }
        let rigid = self.rigid;
        let entries = &mut self.entries;
        self.glides.retain_mut(|(id, left)| {
            let Some(Motion::Region { offset, extent, .. }) =
                entries.iter_mut().find(|(k, _)| k == id).map(|(_, m)| m)
            else {
                return false;
            };
            if dt == 0.0 && !rigid {
                return true;
            }
            let step = if rigid || (*left * f).abs() < 0.5 {
                *left
            } else {
                *left * (1.0 - (-dt / GLIDE_TAU_MS).exp())
            };
            *offset = (*offset + step).clamp(0.0, extent.max(0.0));
            *left -= step;
            *left != 0.0 && *offset > 0.0 && *offset < *extent
        });
        true
    }

    /// A person moved the region `id` (a drag, the wheel, a key): a follow under way stops where
    /// it is.
    fn stop_follow(&mut self, id: ComponentId) {
        let key = follow_key(id);
        self.entries.retain(|(k, _)| *k != key);
    }

    /// Puts the region `id` down at `offset` units on the view's own account (a follow): no
    /// glide, coast or stretch, and the bar not shown.
    pub fn place_region(&mut self, id: ComponentId, offset: f32) {
        self.glides.retain(|(k, _)| *k != id);
        let (_, _, _, bar) = self.region_of(&id);
        let extent = match self.get(&id) {
            Some(Motion::Region { extent, .. }) => *extent,
            _ => f32::MAX,
        };
        self.set(
            id,
            Motion::Region {
                offset: offset.clamp(0.0, extent.max(0.0)),
                velocity: 0.0,
                stretch: 0.0,
                extent,
                bar_shown_ms: bar,
            },
        );
    }

    /// Drops a component's entry.
    pub fn remove(&mut self, id: &ComponentId) {
        self.glides.retain(|(k, _)| k != id);
        self.entries.retain(|(k, _)| k != id);
    }

    /// Drops the entry of every slide ([`Ui::slid_in`]) that is not in `drawn`: what no frame
    /// slid in is closed, and slides in again from its start when it next opens (K11). The
    /// runtime's, after the frame the app drew.
    pub fn keep_slides(&mut self, drawn: &[Anchor]) {
        self.entries
            .retain(|(k, _)| k.0 != SLIDE_PAGE || drawn.contains(&k.1));
    }

    /// Whether a slide ([`Ui::slid_in`]) is still under way at `now_ms`.
    pub fn slide_running(&self, now_ms: u64) -> bool {
        self.entries.iter().any(|(k, m)| {
            k.0 == SLIDE_PAGE
                && matches!(m, Motion::Shown { began_ms, .. }
                    if progress(*began_ms, now_ms, SLIDE_MS) < 1.0)
        })
    }

    /// How many entries are kept.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no entry is kept.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// One move of a pan: how far the fingers went, how tall the region is seen, and whether it is
/// the pan's first.
#[derive(Clone, Copy, Debug)]
pub struct Pan {
    /// How far the fingers moved this step, in pixels.
    pub by: f32,
    /// The visible rectangle.
    pub view: f32,
    /// Whether began.
    pub began: bool,
}

/// Numbers, rectangles and times only (K9).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Motion {
    /// A scrolling region's state.
    Region {
        /// How far the content is scrolled.
        offset: f32,
        /// The speed of the coast after a fling.
        velocity: f32,
        /// How far the content is pulled past its end.
        stretch: f32,
        /// The largest offset the content can scroll to.
        extent: f32,
        /// The time the scrollbar was last shown; 0 means the content has not moved.
        bar_shown_ms: u64,
    },
    /// How far a region is panned across, units, what its view followed last, and when it
    /// last moved (0: not since it opened). Kept beside the region's own entry.
    Across {
        /// How far it is panned across, in units.
        offset: f32,
        /// What its view followed last.
        followed: u32,
        /// When it last moved (0: not since it opened).
        bar_shown_ms: u64,
    },
    /// The session pane, the guide's pane.
    Glide {
        /// Where it starts.
        from: Rect,
        /// Where it ends.
        to: Rect,
        /// The time the glide began, in milliseconds.
        began_ms: u64,
    },
    /// A sheet, a menu, the dice sheet, the snackbar.
    Shown {
        /// How far shown it was when this motion began, 0 to 1.
        at: f32,
        /// The time the motion began, in milliseconds.
        began_ms: u64,
    },
    /// A mark that runs for as long as what it marks is asked for (a stick pill's pulse).
    Mark {
        /// The time the ask began, in milliseconds.
        began_ms: u64,
    },
    /// Hold-to-confirm's fill.
    Hold {
        /// The time the hold began, in milliseconds.
        began_ms: u64,
    },
    /// A segmented control's fill.
    Slide {
        /// Where it starts.
        from: u16,
        /// Where it ends.
        to: u16,
        /// The time the slide began, in milliseconds.
        began_ms: u64,
    },
    /// A page turn, a step's fade through.
    Fade {
        /// Which turn fades.
        kind: Turn,
        /// The time the fade began, in milliseconds.
        began_ms: u64,
    },
    /// A level that moves between 0 and 1 (a border's colour).
    Tint {
        /// Where it started.
        from: f32,
        /// Where it goes.
        to: f32,
        /// The time it began to move, in milliseconds.
        began_ms: u64,
    },
    /// A view that follows the work, under way to where it was asked to go: a part of Material's
    /// standard curve (`crate::follow`), kept beside the region's own entry.
    Follow {
        /// Where the curve starts, across and down.
        from: (f32, f32),
        /// Where it ends.
        to: (f32, f32),
        /// How far along the curve the move entered it, 0 to 1.
        t0: f32,
        /// The speed it took over across its way, units a millisecond.
        carry: (f32, f32),
        /// When it began.
        began_ms: u64,
    },
    /// A last-frame measure of 04 §7.2's table.
    Laid {
        /// The measure taken in the last frame.
        measure: f32,
    },
}

/// What fades: a page turn, or a step's fade through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    /// A page turn.
    Page,
    /// A step's fade through.
    Step,
}

/// What a list of kept heights depends on: the width it was set at, the size of the text, the
/// scale, and a fingerprint of what it measured. Numbers only (K9).
pub type HeightsKey = [u32; 4];

/// A component's key in the store: the page's anchor, the component's anchor.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ComponentId(pub Anchor, pub Anchor);

/// The key a hold's fill is kept under: its own with the next bit down set (`HOLD_BIT`).
fn hold_key(id: ComponentId) -> ComponentId {
    ComponentId(
        id.0,
        Anchor {
            scope: id.1.scope,
            n: id.1.n | HOLD_BIT,
        },
    )
}

/// Marks the anchor a hold's fill is kept under; anchors are small numbers. A hold drawn not
/// pressed takes its entry away each frame, so a hold that shared its anchor with a region (a
/// sheet's scroll) would take the region's offset away with it and the region could not scroll.
const HOLD_BIT: u32 = 1 << 30;

/// The key a region's across entry is kept under: its own with the top bit of the number set.
fn across_key(id: ComponentId) -> ComponentId {
    ComponentId(
        id.0,
        Anchor {
            scope: id.1.scope,
            n: id.1.n | ACROSS_BIT,
        },
    )
}

/// Marks the anchor a region's across entry is kept under; anchors are small numbers.
const ACROSS_BIT: u32 = 1 << 31;

/// The key a view's follow is kept under: its own with `FOLLOW_BIT` set.
pub(crate) fn follow_key(id: ComponentId) -> ComponentId {
    ComponentId(
        id.0,
        Anchor {
            scope: id.1.scope,
            n: id.1.n | FOLLOW_BIT,
        },
    )
}

/// Marks the anchor a view's follow is kept under; anchors are small numbers.
const FOLLOW_BIT: u32 = 1 << 29;

/// How quickly a coast slows: its speed falls by e every this many milliseconds.
const COAST_TAU_MS: f32 = 325.0;
/// The speed in pixels per millisecond below which a coast stops, and below which a lifted pan
/// does not start one.
const COAST_STOP_PX_MS: f32 = 0.02;
/// The spring that takes a stretch back: critically damped, at this angular frequency per
/// millisecond, so it settles in about 300 ms.
const SPRING_OMEGA: f32 = 0.02;
/// How quickly a wheel notch's glide closes: the share of what is left falls by e every this
/// many milliseconds.
const GLIDE_TAU_MS: f32 = 45.0;
/// How stiff the rubber is: the iOS constant.
const RUBBER: f32 = 0.55;
/// The longest step an advance takes, so a frame the panel missed does not throw the content.
pub const MAX_STEP_MS: u64 = 50;
/// How long a step's fade through lasts (04 §8.3): Material's medium 2, the template's `STEP_MS`.
/// The Motion setting does not scale it (it is On or Off).
pub const STEP_FADE_MS: u64 = faraday_tokens::motion::MOTION_MEDIUM2;
/// How much of it the fade out takes: the only time the kept picture of the old card is read
/// (04 V19, F337).
pub const STEP_FADE_OUT_MS: u64 = faraday_tokens::dims::STEP_FADE_OUT_MS;
/// The step assumed for the first move of a pan or a coast, which has none before it.
pub const FIRST_STEP_MS: u64 = 16;
/// How old the last move of a pan may be and still count as the fingers moving.
const PAN_RECENT_MS: u64 = 100;

/// The displayed stretch for a push of `x` past an end, seen through a region `d` tall: it grows
/// ever more slowly and never reaches `d`.
fn rubber(x: f32, d: f32) -> f32 {
    let d = d.max(1.0);
    let s = (1.0 - 1.0 / (x.abs() * RUBBER / d + 1.0)) * d;
    if x < 0.0 { -s } else { s }
}

/// The push that shows as `stretch`: [`rubber`]'s inverse.
fn unrubber(stretch: f32, d: f32) -> f32 {
    let d = d.max(1.0);
    let s = (stretch.abs() / d).min(0.999);
    let x = (1.0 / (1.0 - s) - 1.0) * d / RUBBER;
    if stretch < 0.0 { -x } else { x }
}

/// How long the overlay scrollbar stays after the content stops, and how long it then takes to
/// fade, milliseconds.
const BAR_STAY_MS: u64 = 800;
const BAR_FADE_MS: u64 = 300;
/// How long the indeterminate progress bar takes to cross its track once, milliseconds.
const BUSY_PASS_MS: u64 = 1800;

/// The eased progress of a change of page `t` (0 to 1) of the way in: Material's emphasized
/// easing. Atoms hold the easing (04 §12.1); the templates ask for it here.
pub fn turn_ease(t: f32) -> f32 {
    faraday_draw::ease::ease_path(&faraday_tokens::motion::EASE_EMPHASIZED, t)
}

/// How a change of page looks under the Motion setting (`docs/MOTION.md`, `docs/HUB-LAYOUT.md`
/// §3, F352).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageMotion {
    /// The old page goes out to the surface and the new one comes in.
    On,
    /// The change is shown at once.
    Off,
}

/// What a change of page does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageTurn {
    /// The old page goes out to the surface over the first [`FADE_OUT_SHARE`] of the eased
    /// progress, and the new one comes in over the rest.
    Through,
    /// The two frames blend, eased (a sheet's blend, which is not eased, and the theme's).
    Crossfade,
}

/// How long a change of menu page takes: Material's long 4 (F352 point 3).
pub const PAGE_TURN_MS: u64 = faraday_tokens::motion::MOTION_LONG4;

/// How much of a fade through's eased progress the old frame takes to go out: Material's 35%,
/// about the first 48 ms of a step's 300 ms (`STEP_FADE_OUT_MS`).
pub const FADE_OUT_SHARE: f32 = faraday_tokens::motion::FADE_THROUGH_OUT_SHARE;

/// The page anchor the entries of slides are kept under, so that a change of page does not begin
/// a slide again.
const SLIDE_PAGE: Anchor = Anchor {
    scope: "slide",
    n: 0,
};

/// How long the guide's pane and a bottom sheet take to slide in: a change of page's time
/// (F352 point 3).
pub const SLIDE_MS: u64 = PAGE_TURN_MS;

/// The anchor the guide's pane beside the panes slides in under.
pub const GUIDE_SLIDE: Anchor = Anchor {
    scope: "guide slide",
    n: 0,
};

/// How long a sheet or dialog takes to blend in or out, milliseconds: Material's short 4, linear,
/// whatever the Motion setting's page time (`docs/MOTION.md`).
pub const SHEET_FADE_MS: u64 = faraday_tokens::motion::MOTION_SHORT4;

/// What a change of page does under `motion` and how long it takes; `None` for a change shown
/// at once. The runtime keeps the frames and runs the time (04 §8.3); this is where the rule is.
pub fn page_turn(motion: PageMotion) -> Option<(PageTurn, u64)> {
    match motion {
        PageMotion::On => Some((PageTurn::Through, PAGE_TURN_MS)),
        PageMotion::Off => None,
    }
}

/// How a kept frame shows over the frame drawn `e` (0 to 1, eased) of the way through a change
/// that does `turn`: a fade through goes out to the surface over the first [`FADE_OUT_SHARE`]
/// and comes in over the rest; a cross-fade blends.
pub fn kept_at(turn: PageTurn, e: f32) -> faraday_draw::canvas::Kept {
    use faraday_draw::canvas::Kept;
    match turn {
        PageTurn::Crossfade => Kept::Blend(e),
        PageTurn::Through if e < FADE_OUT_SHARE => Kept::Out(1.0 - e / FADE_OUT_SHARE),
        PageTurn::Through => Kept::In((e - FADE_OUT_SHARE) / (1.0 - FADE_OUT_SHARE)),
    }
}

/// The colour a fade through goes through in `theme`: the page's surface.
pub fn turn_surface(theme: faraday_tokens::Theme) -> faraday_tokens::palette::Color {
    theme.role(faraday_tokens::palette::Role::Surface)
}

/// The rectangle `e` of the way (0 to 1) from `a` to `b`, each edge rounded.
pub fn lerp_rect(a: Rect, b: Rect, e: f32) -> Rect {
    let l = |a: i32, b: i32| (a as f32 + (b - a) as f32 * e).round() as i32;
    Rect {
        x: l(a.x, b.x),
        y: l(a.y, b.y),
        w: l(a.w, b.w),
        h: l(a.h, b.h),
    }
}

/// The anchor a menu page's session pane reports its place under (`Ui::session_pane_at`).
pub const PANE_MENU: Anchor = Anchor {
    scope: "session pane",
    n: 0,
};

/// The anchor of the scan that stands in the session pane's place: the frame draws it as it
/// draws a sheet, without the scrim and the layer a sheet takes.
pub const PANE_SCAN: Anchor = Anchor {
    scope: "session pane",
    n: 2,
};

/// The anchor a flow's pair reports the session pane's place under: Your choices.
pub const PANE_FLOW: Anchor = Anchor {
    scope: "session pane",
    n: 1,
};

/// Where the session pane glides on a change of page (`docs/HUB-LAYOUT.md` §3): the places it
/// stood at in the frame before and stands at in this one, when both frames have the pane, the
/// two places differ, and the pages are not both menu pages (a menu page's pane stands still
/// while the page fades through). Read from the frames' anchors, so the place is the pane's and
/// no page's: the key is the same on every page.
pub fn pane_glide(before: &[(Anchor, Rect)], now: &[(Anchor, Rect)]) -> Option<(Rect, Rect)> {
    let at = |list: &[(Anchor, Rect)]| {
        list.iter()
            .find(|(a, _)| *a == PANE_MENU || *a == PANE_FLOW)
            .copied()
    };
    let ((from_id, from), (to_id, to)) = (at(before)?, at(now)?);
    (from != to && !(from_id == PANE_MENU && to_id == PANE_MENU)).then_some((from, to))
}

/// How far through an animation of `span_ms` begun at `began_ms` the time `now_ms` is, 0 to 1.
pub fn progress(began_ms: u64, now_ms: u64, span_ms: u64) -> f32 {
    if span_ms == 0 {
        return 1.0;
    }
    (now_ms.saturating_sub(began_ms) as f32 / span_ms as f32).min(1.0)
}

/// The overlay scrollbar's opacity, 0 to 255, at `now_ms` for a region whose content last moved at
/// `moved_ms` (0: not since the region opened).
pub fn bar_alpha(moved_ms: u64, now_ms: u64) -> u8 {
    if moved_ms == 0 {
        return 0;
    }
    let age = now_ms.saturating_sub(moved_ms);
    if age <= BAR_STAY_MS {
        255
    } else if age < BAR_STAY_MS + BAR_FADE_MS {
        (255 * (BAR_STAY_MS + BAR_FADE_MS - age) / BAR_FADE_MS) as u8
    } else {
        0
    }
}

/// How far across its track the indeterminate bar of a job begun at `began_ms` is at `now_ms`,
/// 0 to 1; it starts again at the left.
pub fn busy_phase(began_ms: u64, now_ms: u64) -> f32 {
    (now_ms.saturating_sub(began_ms) % BUSY_PASS_MS) as f32 / BUSY_PASS_MS as f32
}

impl<A: crate::Pressed> crate::Ui<'_, A> {
    /// The heights the component `id` kept on an earlier frame under `key`, if it did: a part's
    /// height known without measuring it. A list kept under another key (a new width, text size or
    /// content) is not returned.
    pub fn kept_heights(&self, id: Anchor, key: HeightsKey) -> Option<&[f32]> {
        self.motion.kept_heights(&ComponentId(self.page, id), key)
    }

    /// Keeps `heights` for the component `id` under `key`, replacing what it kept, for the next
    /// frame to read ([`Ui::kept_heights`]).
    pub fn keep_heights(&mut self, id: Anchor, key: HeightsKey, heights: &[f32]) {
        self.motion
            .keep_heights(ComponentId(self.page, id), key, heights);
    }

    /// [`Ui::keep_heights`], and asks another frame where the list kept under the same key differs
    /// from `heights`: a reader that placed parts by the old list draws again by the new one.
    pub fn keep_heights_drawn(&mut self, id: Anchor, key: HeightsKey, heights: &[f32]) {
        let cid = ComponentId(self.page, id);
        if self
            .motion
            .kept_heights(&cid, key)
            .is_some_and(|kept| kept != heights)
        {
            self.moving = true;
        }
        self.motion.keep_heights(cid, key, heights);
    }

    /// Where a pane that moves between two places stands: the box `to`, or, after `to` changed,
    /// the way from where it stood to the new place (`Motion::Glide` under `id`, `span_ms` long
    /// from the frame's time, eased as a page turn is). A pane first drawn, or drawn under Reduce
    /// motion, stands at `to`. Asks another frame while it moves.
    pub fn glide_rect(&mut self, id: Anchor, to: Rect, span_ms: u64) -> Rect {
        let key = ComponentId(self.page, id);
        let held = match self.motion.get(&key) {
            Some(Motion::Glide { from, to, began_ms }) => Some((*from, *to, *began_ms)),
            _ => None,
        };
        let here = |from: Rect, goal: Rect, began_ms: u64| {
            let t = progress(began_ms, self.now_ms, span_ms);
            (lerp_rect(from, goal, turn_ease(t)), t)
        };
        let (from, goal, began_ms) = match held {
            Some((from, goal, began_ms)) if goal == to => (from, goal, began_ms),
            Some((from, goal, began_ms)) => {
                let (now_at, _) = here(from, goal, began_ms);
                (now_at, to, self.now_ms)
            }
            None => (to, to, self.now_ms),
        };
        if self.reduce {
            self.motion.set(
                key,
                Motion::Glide {
                    from: to,
                    to,
                    began_ms: self.now_ms,
                },
            );
            return to;
        }
        self.motion.set(
            key,
            Motion::Glide {
                from,
                to: goal,
                began_ms,
            },
        );
        let (at, t) = here(from, goal, began_ms);
        if t < 1.0 && from != goal {
            self.moving = true;
        }
        at
    }

    /// A level of the component `id` that moves to `to` (0 or 1) over `span_ms` on `curve`, as
    /// far along as it is now: `Motion::Tint`. A level first drawn stands at `to`; under Reduce
    /// motion it is always there at once. Asks another frame while it moves.
    pub fn level_toward(
        &mut self,
        id: Anchor,
        to: f32,
        span_ms: u64,
        curve: faraday_tokens::motion::Easing,
    ) -> f32 {
        let key = ComponentId(self.page, id);
        let here = |from: f32, goal: f32, began_ms: u64, now_ms: u64| {
            let e = faraday_draw::ease::ease(curve, progress(began_ms, now_ms, span_ms));
            from + (goal - from) * e
        };
        let (from, goal, began_ms) = match self.motion.get(&key) {
            Some(Motion::Tint {
                from,
                to: g,
                began_ms,
            }) if *g == to => (*from, *g, *began_ms),
            Some(Motion::Tint {
                from,
                to: g,
                began_ms,
            }) => (here(*from, *g, *began_ms, self.now_ms), to, self.now_ms),
            _ => (to, to, self.now_ms),
        };
        if self.reduce {
            self.motion.set(
                key,
                Motion::Tint {
                    from: to,
                    to,
                    began_ms: self.now_ms,
                },
            );
            return to;
        }
        self.motion.set(
            key,
            Motion::Tint {
                from,
                to: goal,
                began_ms,
            },
        );
        if progress(began_ms, self.now_ms, span_ms) < 1.0 && from != goal {
            self.moving = true;
        }
        here(from, goal, began_ms, self.now_ms)
    }

    /// How much of a hold is filled, 0 to 1 (04 §8.1, `Motion::Hold`): the entry the component
    /// `id` of the page drawn keeps (K10) begins when `pressed` is first seen and goes when it
    /// is not, so letting go empties it. Asks another frame while it fills.
    pub fn hold_fraction(&mut self, id: Anchor, pressed: bool) -> f32 {
        let key = hold_key(ComponentId(self.page, id));
        if !pressed {
            self.motion.remove(&key);
            return 0.0;
        }
        let began_ms = match self.motion.get(&key) {
            Some(Motion::Hold { began_ms }) => *began_ms,
            _ => {
                self.motion.set(
                    key,
                    Motion::Hold {
                        began_ms: self.now_ms,
                    },
                );
                self.now_ms
            }
        };
        let done = progress(began_ms, self.now_ms, faraday_tokens::dims::HOLD_MS);
        if done < 1.0 {
            self.moving = true;
        }
        done
    }

    /// How long ago the ask of the component `id` began, milliseconds (`Motion::Mark`): the
    /// entry begins at the frame `asked` is first seen and goes when it is not, so a new ask
    /// begins again. None while nothing is asked. Does not ask another frame: the mark's own
    /// motion says whether it runs ([`Ui::keep_moving`]).
    pub fn asked_for(&mut self, id: Anchor, asked: bool) -> Option<u64> {
        let key = ComponentId(self.page, id);
        if !asked {
            self.motion.remove(&key);
            return None;
        }
        let began_ms = match self.motion.get(&key) {
            Some(Motion::Mark { began_ms }) => *began_ms,
            _ => {
                self.motion.set(
                    key,
                    Motion::Mark {
                        began_ms: self.now_ms,
                    },
                );
                self.now_ms
            }
        };
        Some(self.now_ms.saturating_sub(began_ms))
    }

    /// How far the pane or sheet `id` has slid in, 0 to 1, eased as a change of page is
    /// (`Motion::Shown`, F352 point 3): from 0 at the frame it is first drawn, over
    /// [`SLIDE_MS`] of the frame's time, and 1 from then on. It is kept under a key of its own
    /// that no page changes, and the runtime drops it at the end of the frame that did not draw
    /// it ([`MotionStore::keep_slides`]), so it begins again when it next opens. Under Reduce
    /// motion, and where the runtime gave the frame no time, it is 1. Asks another frame while
    /// it moves.
    pub fn slid_in(&mut self, id: Anchor) -> f32 {
        self.slides.push(id);
        if self.reduce || !self.clocked {
            return 1.0;
        }
        let key = ComponentId(SLIDE_PAGE, id);
        let began_ms = match self.motion.get(&key) {
            Some(Motion::Shown { began_ms, .. }) => *began_ms,
            _ => {
                self.motion.set(
                    key,
                    Motion::Shown {
                        at: 0.0,
                        began_ms: self.now_ms,
                    },
                );
                self.now_ms
            }
        };
        let t = progress(began_ms, self.now_ms, SLIDE_MS);
        if t < 1.0 {
            self.moving = true;
        }
        turn_ease(t)
    }

    /// Asks another frame: a motion of the component's own is running.
    pub fn keep_moving(&mut self) {
        self.moving = true;
    }

    /// How far a sheet or a menu that is open has come in, 0 to 1 (`Motion::Shown`): its entry
    /// begins at the frame it is first drawn, `span_ms` long on `curve`, and it stays at 1 once
    /// there. Closed, nothing draws it and the store drops the entry (K11). Asks another frame
    /// while it moves.
    pub fn shown_fraction(
        &mut self,
        id: Anchor,
        span_ms: u64,
        curve: faraday_tokens::motion::Easing,
    ) -> f32 {
        if self.reduce {
            return 1.0;
        }
        let key = ComponentId(self.page, id);
        let (at, began_ms) = match self.motion.get(&key) {
            Some(Motion::Shown { at, began_ms }) => (*at, *began_ms),
            _ => {
                self.motion.set(
                    key,
                    Motion::Shown {
                        at: 0.0,
                        began_ms: self.now_ms,
                    },
                );
                (0.0, self.now_ms)
            }
        };
        let t = progress(began_ms, self.now_ms, span_ms);
        if t < 1.0 {
            self.moving = true;
        }
        at + (1.0 - at) * faraday_draw::ease::ease(curve, t)
    }

    /// The overlay scrollbar's opacity for the region `id` of the page drawn, 0 to 255: it
    /// stays after the content moves and then fades (`Motion::Region`'s `bar_shown_ms`). A
    /// region the store holds no motion for, or none since it opened, has none. Asks another
    /// frame while it shows.
    pub(crate) fn bar_alpha_of(&mut self, id: Anchor) -> u8 {
        let moved = match self.motion.get(&ComponentId(self.page, id)) {
            Some(Motion::Region { bar_shown_ms, .. }) if *bar_shown_ms > 0 => *bar_shown_ms,
            _ => return 0,
        };
        self.bar_fade(moved)
    }

    /// The same for the bar along a region's foot, which fades from when it was last panned
    /// across.
    pub(crate) fn bar_alpha_across_of(&mut self, id: Anchor) -> u8 {
        let moved = match self.motion.get(&across_key(ComponentId(self.page, id))) {
            Some(Motion::Across { bar_shown_ms, .. }) if *bar_shown_ms > 0 => *bar_shown_ms,
            _ => return 0,
        };
        self.bar_fade(moved)
    }

    fn bar_fade(&mut self, moved: u64) -> u8 {
        let age = self.now_ms.saturating_sub(moved);
        if self.reduce {
            // No fade: the bar stays, then goes.
            if age < BAR_STAY_MS {
                self.moving = true;
                return 255;
            }
            return 0;
        }
        if age < BAR_STAY_MS + BAR_FADE_MS {
            self.moving = true;
        }
        bar_alpha(moved, self.now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Offered;
    use crate::hold::{HoldModel, HoldTone};
    use crate::shown::Shown;
    use crate::ui::testing::*;
    use faraday_port::values::Pace;

    const ID: Anchor = Anchor {
        scope: "hold",
        n: 1,
    };

    /// Draws a hold offering `offered` at `now_ms` with the press `down` on it or not.
    fn hold_out(
        store: &mut MotionStore,
        offered: Offered<P>,
        down: bool,
        now_ms: u64,
    ) -> crate::FrameOut<P> {
        let mut c = canvas(160);
        let mut pointer = at_rest(None);
        pointer.pressed = down.then_some(P(1));
        let model = HoldModel {
            label: Shown::plain("Erase"),
            tone: HoldTone::Error,
            id: ID,
            offered,
        };
        frame_in(&mut c, &pointer, (store, now_ms), |ui| {
            crate::hold::draw(&model, ui, (10.0, 10.0, 200.0));
        })
    }

    /// Draws a hold at `now_ms` with the press `down` on it or not.
    fn hold_frame(store: &mut MotionStore, down: bool, now_ms: u64) -> Pace {
        hold_out(store, Offered::Yes(P(1)), down, now_ms).pace
    }

    /// Invariant: A region with nothing to scroll stays still under a pan: it moves nothing, takes no stretch and asks for no frame.
    /// Regression: A page with nothing to scroll was pulled past its end by a two-finger scroll (main 5d5967d92).
    /// Owner: kit
    #[test]
    fn a_region_with_nothing_to_scroll_is_not_pulled() {
        let mut store = MotionStore::new();
        let id = ComponentId(ID, ID);
        for began in [true, false] {
            let pan = Pan {
                by: 40.0,
                view: 300.0,
                began,
            };
            assert!(!store.pan_region(id, pan, 0.0, 1_000));
        }
        assert!(store.is_empty());
    }

    /// Invariant: A hold fills while its press is held, asks frames until it is full, and empties the moment it is let go.
    /// Regression: A hold is drawn empty however long it is held, keeps asking frames when full, or keeps its fill after release.
    /// Owner: kit
    #[test]
    fn a_hold_fills_while_held_and_empties_when_let_go() {
        let mut store = MotionStore::new();
        assert_eq!(hold_frame(&mut store, true, 1_000), Pace::Moving);
        assert!(matches!(
            store.get(&hold_key(ComponentId(Anchor { scope: "", n: 0 }, ID))),
            Some(Motion::Hold { began_ms: 1_000 })
        ));
        assert_eq!(hold_frame(&mut store, true, 1_500), Pace::Moving);
        assert_eq!(hold_frame(&mut store, true, 1_000_000), Pace::Rest);
        assert_eq!(hold_frame(&mut store, false, 1_000_001), Pace::Rest);
        assert!(store.is_empty());
    }

    /// Invariant: A hold and a scrolled region given the same anchor each keep their own entry: the region's offset stays while the hold is drawn not pressed, frame after frame.
    /// Regression: The hold, drawn not pressed, took away the entry of the region on its anchor, and a sheet holding one could not be scrolled to it (the wallet confirmation sheet).
    /// Owner: kit
    #[test]
    fn a_hold_and_a_region_on_one_anchor_keep_their_own_entries() {
        let mut store = MotionStore::new();
        let id = ComponentId(Anchor { scope: "", n: 0 }, ID);
        assert!(store.scroll_region(id, 30.0, 100.0, 1));
        assert_eq!(hold_frame(&mut store, false, 1_000), Pace::Rest);
        assert!(matches!(
            store.get(&id),
            Some(Motion::Region { offset, .. }) if (*offset - 30.0).abs() < f32::EPSILON
        ));
        assert_eq!(hold_frame(&mut store, true, 2_000), Pace::Moving);
        assert!(matches!(
            store.get(&id),
            Some(Motion::Region { offset, .. }) if (*offset - 30.0).abs() < f32::EPSILON
        ));
    }

    /// Invariant: A sheet or a menu newly open is drawn at none of its way in and asks frames until it is in; once in, it stays in and asks none.
    /// Regression: A sheet is drawn at rest, fully in, in its first frame, or asks frames for ever.
    /// Owner: kit
    #[test]
    fn a_sheet_comes_in_over_its_time_and_stays_in() {
        let mut store = MotionStore::new();
        let mut seen = Vec::new();
        for now in [2_000, 2_100, 2_200, 9_000] {
            let mut c = canvas(160);
            let pace = frame_in(&mut c, &at_rest(None), (&mut store, now), |ui| {
                seen.push(ui.shown_fraction(ID, 400, [0.0, 0.0, 1.0, 1.0]));
            })
            .pace;
            assert_eq!(pace == Pace::Moving, now < 2_400, "at {now}");
        }
        assert_eq!(seen[0], 0.0);
        assert!(seen[1] > 0.0 && seen[1] < seen[2] && seen[2] < 1.0);
        assert_eq!(seen[3], 1.0);
    }

    /// Invariant: A pane that slides in is drawn at none of its way in at the frame it first opens, part way after, whole after the slide's time, and asks frames until then; a page that changes does not begin it again, what is not drawn for a frame begins again when it opens, and under Reduce motion it is whole at once.
    /// Regression: A pane or sheet is drawn at rest in its first frame; or it slides again at every change of page; or it stays in at its end after being closed, so it never slides in a second time.
    /// Owner: kit
    #[test]
    fn a_pane_slides_in_once_per_opening_and_not_again_with_the_page() {
        let mut store = MotionStore::new();
        let mut seen = Vec::new();
        for (now, on) in [(5_000, 1), (5_300, 1), (5_300 + SLIDE_MS, 2), (9_000, 2)] {
            let mut c = canvas(160);
            let out = frame_in(&mut c, &at_rest(None), (&mut store, now), |ui| {
                ui.set_page(Anchor {
                    scope: "page",
                    n: on,
                });
                seen.push(ui.slid_in(GUIDE_SLIDE));
            });
            store.keep_slides(&out.slides);
            assert_eq!(out.pace == Pace::Moving, now < 5_000 + SLIDE_MS, "at {now}");
        }
        assert_eq!(seen[0], 0.0, "none of the way in at the first frame");
        assert!(seen[1] > 0.0 && seen[1] < 1.0, "part way at 300 ms");
        assert_eq!(seen[2], 1.0, "whole after the slide's time");
        assert_eq!(seen[3], 1.0, "a change of page began no new slide");
        // A frame that does not draw it drops it; the next opening begins again.
        store.keep_slides(&[]);
        assert!(store.is_empty());
        let mut c = canvas(160);
        let again = frame_in(&mut c, &at_rest(None), (&mut store, 20_000), |ui| {
            seen.push(ui.slid_in(GUIDE_SLIDE));
        });
        assert_eq!(seen[4], 0.0, "slides in again");
        assert_eq!(again.pace, Pace::Moving);
        // Reduce motion: whole at once.
        let mut still = MotionStore::new();
        let mut c = canvas(160);
        frame_in(&mut c, &at_rest(None), (&mut still, 0), |ui| {
            ui.set_reduce_motion(true);
            seen.push(ui.slid_in(GUIDE_SLIDE));
        });
        assert_eq!(seen[5], 1.0, "under Reduce motion");
        assert!(still.is_empty());
    }

    /// Invariant: A pane that is moved glides from where it stood to its new place in the span, and stands still under Reduce motion.
    /// Regression: A pane that jumps to its new place, or one that starts from its target and so never moves.
    /// Owner: kit
    #[test]
    fn a_moved_pane_glides_from_where_it_stood_and_stands_still_under_reduce_motion() {
        let a = Rect {
            x: 0,
            y: 0,
            w: 100,
            h: 100,
        };
        let b = Rect {
            x: 200,
            y: 0,
            w: 100,
            h: 100,
        };
        let id = Anchor {
            scope: "pane",
            n: 0,
        };
        let mut c = canvas(160);
        let mut store = MotionStore::new();
        let mut seen = Vec::new();
        for (now, to) in [(0, a), (10, b), (135, b), (1000, b)] {
            frame_in(&mut c, &at_rest(None), (&mut store, now), |ui| {
                ui.set_reduce_motion(false);
                seen.push(ui.glide_rect(id, to, 250));
            });
        }
        assert_eq!(seen[0], a);
        assert_eq!(seen[1], a);
        assert!(seen[2].x > 0 && seen[2].x < 200);
        assert_eq!(seen[3], b);
        let mut still = MotionStore::new();
        for (now, to) in [(0, a), (10, b)] {
            frame_in(&mut c, &at_rest(None), (&mut still, now), |ui| {
                ui.set_reduce_motion(true);
                seen.push(ui.glide_rect(id, to, 250));
            });
        }
        assert_eq!(seen[5], b);
    }

    /// Invariant: A fade through shows the old frame whole at its start and gone to the surface at the end of its out share, then the new frame coming in from the surface until it is whole at the end.
    /// Regression: The fade through shows both frames at once, or never reaches the new frame whole.
    /// Owner: kit
    #[test]
    fn a_fade_through_goes_out_to_the_surface_then_comes_in() {
        use faraday_draw::canvas::Kept;
        assert_eq!(kept_at(PageTurn::Through, 0.0), Kept::Out(1.0));
        assert_eq!(kept_at(PageTurn::Through, FADE_OUT_SHARE), Kept::In(0.0));
        assert_eq!(kept_at(PageTurn::Through, 1.0), Kept::In(1.0));
        assert!(matches!(kept_at(PageTurn::Through, 0.2), Kept::Out(k) if k > 0.0 && k < 1.0));
    }

    /// Invariant: A hold reports its press as held only once it is full, and a hold the app refuses and draws dimmed never fills or reports it, whatever is pressed.
    /// Regression: A hold sends its press from the first frame of the press, or a refused hold fills and fires what it was refused.
    /// Owner: kit
    #[test]
    fn a_hold_reports_its_press_only_once_full_and_a_refused_one_never() {
        use crate::Drawn;
        let mut store = MotionStore::new();
        let begun = hold_out(&mut store, Offered::Yes(P(1)), true, 1_000);
        assert_eq!((begun.holds, begun.held), (vec![P(1)], vec![]));
        let part = hold_out(&mut store, Offered::Yes(P(1)), true, 1_500);
        assert_eq!(part.held, vec![]);
        let full = hold_out(&mut store, Offered::Yes(P(1)), true, 1_000_000);
        assert_eq!(full.held, vec![P(1)]);
        let mut store = MotionStore::new();
        for now in [1_000, 1_000_000] {
            let out = hold_out(&mut store, Offered::Refused(P(1), Drawn::Dimmed), true, now);
            assert_eq!((out.holds, out.held), (vec![], vec![]), "at {now}");
        }
    }

    /// The region the region tests scroll.
    fn region_id() -> ComponentId {
        ComponentId(
            Anchor { scope: "", n: 0 },
            Anchor {
                scope: "region",
                n: 1,
            },
        )
    }

    /// The offset and the stretch the store keeps for the region.
    fn offset_and_stretch(store: &MotionStore) -> (f32, f32) {
        match store.get(&region_id()) {
            Some(Motion::Region {
                offset, stretch, ..
            }) => (*offset, *stretch),
            other => panic!("no region: {other:?}"),
        }
    }

    /// Advances the store in frames until nothing moves, and says how many it took.
    fn advance_to_rest(store: &mut MotionStore) -> usize {
        let mut frames = 0;
        while store.advance(16, 1.0, None) {
            frames += 1;
            assert!(frames < 5_000, "it never comes to rest");
        }
        frames
    }

    /// Invariant: A region scrolls only within its content: by more than is left it goes to the end and no further, a region with nothing to scroll does not move, and it says whether it can still move either way.
    /// Regression: A scroll past the end leaves the offset beyond the content, or a region at its end still claims the wheel from the one outside it.
    /// Owner: kit
    #[test]
    fn a_region_scrolls_within_its_content_and_goes_no_further() {
        let (mut store, id) = (MotionStore::new(), region_id());
        assert!(store.scroll_region(id, 50.0, 30.0, 10));
        assert_eq!(store.offset_of(&id), 30.0);
        assert!(!store.scroll_region(id, 10.0, 30.0, 20));
        assert!(!store.can_move(&id, 1.0, 30.0) && store.can_move(&id, -1.0, 30.0));
        assert!(store.scroll_region(id, -100.0, 30.0, 30));
        assert_eq!(store.offset_of(&id), 0.0);
        assert!(store.can_move(&id, 1.0, 30.0) && !store.can_move(&id, -1.0, 30.0));
        assert!(!store.scroll_region(id, 5.0, 0.0, 40));
        assert_eq!(store.offset_of(&id), 0.0);
    }

    /// Invariant: A region pulled past its end stays at the end, shows the pull as a stretch and springs back to rest there when let go; under Reduce motion it stops at the end with no stretch.
    /// Regression: A pull past the end moves the offset beyond the content, or the stretch never springs back and the region is left drawn pulled.
    /// Owner: kit
    #[test]
    fn a_region_pulled_past_its_end_springs_back_to_rest_at_the_end() {
        let (mut store, id) = (MotionStore::new(), region_id());
        let pull = Pan {
            by: 40.0,
            view: 100.0,
            began: true,
        };
        assert!(store.pan_region(id, pull, 30.0, 1_000));
        let (offset, stretch) = offset_and_stretch(&store);
        assert!(offset == 30.0 && stretch > 0.0, "{offset} {stretch}");
        assert!(store.release_region(id, 1.0, 1_020));
        advance_to_rest(&mut store);
        assert_eq!(offset_and_stretch(&store), (30.0, 0.0));

        let mut rigid = MotionStore::new();
        rigid.set_rigid(true);
        assert!(rigid.pan_region(id, pull, 30.0, 1_000));
        assert_eq!(offset_and_stretch(&rigid), (30.0, 0.0));
    }

    /// Invariant: A flick keeps the region moving after the fingers lift and brings it to rest inside its content.
    /// Regression: A flick stops dead at the lift, or coasts past the end of the content, or never stops.
    /// Owner: kit
    #[test]
    fn a_flick_coasts_on_after_the_lift_and_rests_inside_the_content() {
        let (mut store, id) = (MotionStore::new(), region_id());
        for (i, now) in [1_000, 1_016, 1_032].into_iter().enumerate() {
            let step = Pan {
                by: 20.0,
                view: 200.0,
                began: i == 0,
            };
            assert!(store.pan_region(id, step, 1_000.0, now));
        }
        let lifted = store.offset_of(&id);
        assert!(store.release_region(id, 1.0, 1_040));
        advance_to_rest(&mut store);
        let (rest, stretch) = offset_and_stretch(&store);
        assert!(rest > lifted && rest <= 1_000.0, "{lifted} {rest}");
        assert_eq!(stretch, 0.0);
    }

    /// Invariant: Fingers that stopped before they lifted leave no coast.
    /// Regression: A slow drag that ends with a rest still flings the region on at its last speed.
    /// Owner: kit
    #[test]
    fn fingers_that_stopped_before_they_lifted_leave_no_coast() {
        let (mut store, id) = (MotionStore::new(), region_id());
        let step = |began| Pan {
            by: 20.0,
            view: 200.0,
            began,
        };
        assert!(store.pan_region(id, step(true), 1_000.0, 1_000));
        assert!(store.pan_region(id, step(false), 1_000.0, 1_016));
        let lifted = store.offset_of(&id);
        assert!(!store.release_region(id, 1.0, 1_016 + 500));
        assert!(!store.advance(16, 1.0, None));
        assert_eq!(store.offset_of(&id), lifted);
    }
}
