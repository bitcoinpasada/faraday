//! The wiping frame buffer, painting the call list, the last `FrameOut` (05 §2.5).

use core::borrow::Borrow;
use std::collections::VecDeque;

use faraday_atoms::{
    Anchor, ComponentId, FrameOut, KeptFrost, KeptRows, Laid, Pan, Pointer, Pressed, Step,
    TextSize, Theme, Ui,
    motion::{
        FADE_OUT_SHARE, FIRST_STEP_MS, MAX_STEP_MS, PageMotion, PageTurn, SHEET_FADE_MS,
        STEP_FADE_MS, STEP_FADE_OUT_MS, kept_at, lerp_rect, page_turn, pane_glide, turn_ease,
        turn_surface,
    },
};
use faraday_crypto::WipedBytes;
use faraday_draw::canvas::{Calls, Canvas};
use faraday_draw::geom::{Rect as Target, Scale};
use faraday_kernel::{Note, NoteUp, Running, ViewOrder, session, settings, shared, vaults};
use faraday_port as port;
use faraday_port::event::{Input, Key, TouchPhase};
use faraday_port::values::{Pace, Point};

use crate::facts::{Lent, build_view, frame_view, show_of};
use crate::queue::Item;
use crate::root::{Addr, Root, Tops};
use crate::runtime::{Phase, Runtime};
use crate::seen::Mark;

use faraday_tokens::dims::SCROLL_VIEW_KEEP;
pub(crate) use faraday_tokens::dims::TOAST_SHOW_MS;
pub(crate) use faraday_tokens::motion::MOTION_SHORT4;

/// How far a wheel notch scrolls, in design units, and how many pixels the adapters send a notch
/// (`Input::Wheel`): a notch covers the same part of the page on every screen.
const WHEEL_NOTCH_UNITS: f32 = 56.0;
const WHEEL_NOTCH_PX: f32 = 48.0;
/// How far a finger moves, in design units, before it scrolls rather than presses.
const SLOP_UNITS: f32 = 8.0;
/// How soon a second press on a field that placed its caret must follow the first to be a double
/// press, ms: main's window (TEXT-CURSOR).
const DOUBLE_PRESS_MS: u64 = 450;
/// How long two-finger scrolling may pause before it is taken to have ended, for a shell that
/// sends no end.
const SCROLL_QUIET_MS: u64 = 300;

/// The region a pan moves, as it stood when the pan began (units).
#[derive(Clone, Copy)]
pub(crate) struct PanState {
    id: ComponentId,
    max: f32,
    view: f32,
    began: bool,
    last_ms: u64,
}

/// A scrollbar held (`docs/MOTION.md` §3.8): the region it moves and where on the thumb it was
/// taken, in pixels, until the lift.
#[derive(Clone, Copy)]
pub(crate) struct BarHeld {
    id: ComponentId,
    /// How far the region scrolls, units.
    max: f32,
    /// The region's view, pixels.
    view: faraday_draw::geom::Rect,
    /// From the thumb's top to where it was taken, pixels.
    grab: i32,
}

mod kept_place;

/// A frosted page kept under a sheet (04 K16), in a wiping buffer (02 P13).
pub(crate) struct KeptCopy {
    pub(crate) sheet: Anchor,
    pub(crate) page: Anchor,
    pub(crate) taken_at: u64,
    /// The `secret` flag of the frame it was copied from: V19 refuses a frame that is set, so it
    /// is clear in every copy kept.
    pub(crate) secret: bool,
    /// The scheme the copy was drawn in: a copy is lent only to a frame in the same one.
    theme: Theme,
    pub(crate) pixels: WipedBytes,
}

/// The kit's scheme an appearance names; must agree with `faraday-settings`' `file::scheme`:
/// theme, mode and contrast as one row of the table, a theme off it the default scheme.
fn theme_of(a: &settings::Appearance) -> Theme {
    let contrast = match a.contrast {
        settings::Contrast::Standard => 0,
        settings::Contrast::Medium => 1,
        settings::Contrast::High => 2,
    };
    let row = usize::from(a.theme.0) * 6 + usize::from(a.dark) * 3 + contrast;
    Theme::from_row(row).unwrap_or_default()
}

/// The kit's page motion an appearance names.
fn motion_of(a: &settings::Appearance) -> PageMotion {
    match a.motion {
        settings::Motion::On => PageMotion::On,
        settings::Motion::Off => PageMotion::Off,
    }
}

/// The kit's text size the person's choice names (`docs/TEXT-SIZE.md` §2).
fn text_of(t: settings::TextSize) -> TextSize {
    match t {
        settings::TextSize::Standard => TextSize::Standard,
        settings::TextSize::Large => TextSize::Large,
        settings::TextSize::Larger => TextSize::Larger,
    }
}

/// Pixels per design unit on `display` at Display scale `pct` percent: the density it is laid out
/// at (160 dpi is one pixel a unit; a panel under 360 units across at its own is laid out at 360,
/// F342) times the scale (F101), as the canvas draws at it.
pub(crate) fn units(display: &port::values::Display, pct: u16) -> f32 {
    Scale::new(faraday_draw::geom::laid_dpi(display))
        .at_pct(pct)
        .factor()
}

impl KeptCopy {
    fn wipe(&mut self) {
        let pixels = self.pixels.expose_mut();
        pixels.fill(0);
        pixels.clear();
    }
}

/// The rows of a region that moves, kept for a frame that only moves it (04 K16), in a wiping
/// buffer (02 P13).
pub(crate) struct KeptRegion {
    pub(crate) page: Anchor,
    pub(crate) region: Anchor,
    pub(crate) view: Target,
    pub(crate) px: i32,
    pub(crate) taken_at: u64,
    /// The scale the rows were drawn at, as the frame was.
    scale: f32,
    /// The size of the display's buffer the rows were drawn on.
    display: usize,
    /// The scheme the rows were drawn in, as the frame was.
    theme: Theme,
    /// The `secret` flag of the frame the rows were copied from: V19 refuses a frame that is set,
    /// so it is clear in every copy kept.
    pub(crate) secret: bool,
    pub(crate) pixels: WipedBytes,
}

impl KeptRegion {
    fn wipe(&mut self) {
        let pixels = self.pixels.expose_mut();
        pixels.fill(0);
        pixels.clear();
    }
}

/// A step's fade through, begun and not over (04 §8.3, V19, F337): the picture of the last frame
/// before the step changed, kept in a wiping buffer (02 P13) for the fade out alone.
pub(crate) struct StepFade {
    pub(crate) page: Anchor,
    pub(crate) step: Anchor,
    pub(crate) began_ms: u64,
    /// The frame the picture was copied from showed a secret.
    pub(crate) secret: bool,
    /// Where the step fades through: the card's place in both frames, or the whole frame.
    rect: Target,
    /// The picture of `rect`: empty once the fade out has ended or was cut short.
    pub(crate) pixels: WipedBytes,
}

impl StepFade {
    fn wipe(&mut self) {
        let pixels = self.pixels.expose_mut();
        pixels.fill(0);
        pixels.clear();
    }
}

/// A change of page or of the sheets drawn, begun and not over (04 §8.3, V19): a copy of the last
/// frame before it, kept in a wiping buffer (02 P13) until the change ends. A frame that showed
/// a secret is never copied: the change from it is shown at once.
pub(crate) struct Turning {
    /// The page and the sheets the change is to: another change ends this one.
    pub(crate) page: Anchor,
    sheets: Vec<Anchor>,
    pub(crate) began_ms: u64,
    turn: PageTurn,
    ms: u64,
    /// The progress follows Material's emphasized curve (a page), else it is linear (a sheet).
    eased: bool,
    /// Where the kept frame shows: the page's area, or the whole frame.
    rect: Target,
    /// The session pane's place in the frame before and in the new one, while the change is a
    /// page's into or out of a flow (or between pages not both menu pages): the pane is drawn
    /// moved between them (`motion::pane_glide`).
    pane: Option<(Target, Target)>,
    /// The kept frame showed a secret: the frames of the turn count as showing one, and the copy
    /// is emptied when the turn ends or is cut short (F350 point 13).
    pub(crate) secret: bool,
    pub(crate) pixels: WipedBytes,
}

impl Turning {
    fn wipe(&mut self) {
        let pixels = self.pixels.expose_mut();
        pixels.fill(0);
        pixels.clear();
    }
}

/// A change of theme, mode or contrast cross-fading, begun and not over (`docs/MOTION.md` §3.6):
/// a copy of the whole frame before it, kept in a wiping buffer (02 P13) until the fade ends. A
/// frame that showed a secret is never copied: the change from it is shown at once.
pub(crate) struct ThemeFade {
    pub(crate) began_ms: u64,
    pub(crate) pixels: WipedBytes,
}

impl ThemeFade {
    fn wipe(&mut self) {
        let pixels = self.pixels.expose_mut();
        pixels.fill(0);
        pixels.clear();
    }
}

/// The smallest rectangle holding both.
fn union(a: Target, b: Target) -> Target {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Target::new(
        x,
        y,
        a.right().max(b.right()) - x,
        a.bottom().max(b.bottom()) - y,
    )
}

/// What a fade's step that draws nothing does (`Painted::step_kept`): the rows the kept frame
/// differs from the frame drawn in, where it shows, and every row the step writes, the pane's
/// glide's too; `(first, end)` runs, top to bottom.
#[derive(Default)]
pub(crate) struct KeptStep {
    rows: Vec<(usize, usize)>,
    touched: Vec<(usize, usize)>,
}

/// The frame as drawn, where it is kept, and the rows a fade shows the kept frame over it in.
type Shown<'a> = (Option<&'a [u8]>, Option<&'a [(usize, usize)]>);

/// The rows of `rect`, as one run; none where it is empty.
fn rows_of(rect: Target) -> Vec<(usize, usize)> {
    match (usize::try_from(rect.y), usize::try_from(rect.bottom())) {
        (Ok(a), Ok(b)) if a < b && rect.w > 0 => vec![(a, b)],
        _ => Vec::new(),
    }
}

/// Both sets of runs as one, top to bottom, runs that touch joined.
fn merged(a: &[(usize, usize)], b: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut all: Vec<(usize, usize)> = a.iter().chain(b).copied().collect();
    all.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (first, end) in all {
        match out.last_mut() {
            Some(last) if first <= last.1 => last.1 = last.1.max(end),
            _ => out.push((first, end)),
        }
    }
    out
}

/// The rows of `rect` in which the kept frame and the frame drawn, both `width` pixels wide,
/// differ inside its columns, compared in bands of rows as `most` allows.
fn differ_in(
    frames: (&[u8], &[u8]),
    width: usize,
    rect: Target,
    most: usize,
) -> Vec<(usize, usize)> {
    let (Ok(top), Ok(bottom), Ok(x), Ok(w)) = (
        usize::try_from(rect.y),
        usize::try_from(rect.bottom()),
        usize::try_from(rect.x),
        usize::try_from(rect.w),
    ) else {
        return Vec::new();
    };
    let bands = crate::bands::for_pixels(
        most,
        u16::try_from(width).unwrap_or(u16::MAX),
        u16::try_from(bottom.saturating_sub(top)).unwrap_or(u16::MAX),
    );
    crate::changed::differing(frames, width, top..bottom, x * 4..(x + w) * 4, bands)
}

/// A step's fade through at `now_ms` (`Painted::step_fade`): over the frame drawn, or over
/// `drawn`, the frame as it was drawn, put back where the live card comes in. False once it is
/// over.
fn show_step(fade: &mut StepFade, canvas: &mut Canvas, now_ms: u64, drawn: Option<&[u8]>) -> bool {
    let elapsed = now_ms.saturating_sub(fade.began_ms);
    if elapsed >= STEP_FADE_MS {
        return false;
    }
    let rect = fade.rect;
    // The card's surface, under its top left corner: the page's own where there is no card.
    let at = (rect.x, rect.y);
    let e = turn_ease(elapsed as f32 / STEP_FADE_MS as f32);
    if elapsed < STEP_FADE_OUT_MS && fade.pixels.expose().len() == len_of(rect) {
        canvas.fade_region(rect, fade.pixels.expose(), 0.0);
        canvas.fade_to_background(rect, at, 1.0 - (e / FADE_OUT_SHARE).min(1.0));
    } else {
        fade.wipe();
        if let Some(drawn) = drawn {
            canvas.put_back(rect, drawn);
        }
        let into = (e - FADE_OUT_SHARE) / (1.0 - FADE_OUT_SHARE);
        canvas.fade_to_background(rect, at, into.clamp(0.0, 1.0));
    }
    true
}

/// A change of page or of sheets at `now_ms` (`Painted::page_turn`): the kept frame shown over
/// the frame drawn, or over `drawn` in the rows given, and the pane glided between its two
/// places where the frame as drawn is given; a step that draws nothing (`again`) puts the
/// pane's rows back first. False once it is over.
fn show_turn(
    turning: &Turning,
    canvas: &mut Canvas,
    (now_ms, surface): (u64, faraday_tokens::palette::Color),
    (drawn, rows): Shown<'_>,
    again: bool,
) -> bool {
    let elapsed = now_ms.saturating_sub(turning.began_ms);
    if elapsed >= turning.ms {
        return false;
    }
    let t = elapsed as f32 / turning.ms as f32;
    let e = if turning.eased { turn_ease(t) } else { t };
    let pane = turning.pane.zip(drawn);
    if again && let Some(((from, to), drawn)) = pane {
        canvas.put_back(union(from, to), drawn);
    }
    let kept = turning.pixels.expose();
    let how = kept_at(turning.turn, e);
    match (drawn, rows) {
        (Some(drawn), Some(rows)) => {
            canvas.show_kept_between((turning.rect, rows), (kept, drawn), surface, how);
        }
        _ => canvas.show_kept(turning.rect, kept, surface, how),
    }
    // The pane glide blends the two frames' pane pixels, moved by the eased lerp of their
    // places; both places are the pane's alone while it moves, the page fades through around.
    if let Some(((from, to), drawn)) = pane {
        canvas.fill_rect(from, surface);
        canvas.fill_rect(to, surface);
        canvas.blend_shifted(
            (kept, drawn),
            (from, to),
            lerp_rect(from, to, turn_ease(t)),
            turn_ease(t),
            [surface.r, surface.g, surface.b, surface.a],
        );
    }
    true
}

/// A change of theme at `now_ms` (`Painted::theme_fade`): the kept frame blended over the frame
/// drawn, or over `drawn` in the rows given. False once it is over.
fn show_shade(
    shade: &ThemeFade,
    canvas: &mut Canvas,
    (now_ms, surface): (u64, faraday_tokens::palette::Color),
    (drawn, rows): Shown<'_>,
) -> bool {
    let elapsed = now_ms.saturating_sub(shade.began_ms);
    if elapsed >= faraday_tokens::motion::MOTION_MEDIUM3 {
        return false;
    }
    let t = elapsed as f32 / faraday_tokens::motion::MOTION_MEDIUM3 as f32;
    let e = faraday_draw::ease::ease(faraday_tokens::motion::EASE_STANDARD, t);
    let how = faraday_draw::canvas::Kept::Blend(e);
    let whole = canvas.bounds();
    let kept = shade.pixels.expose();
    match (drawn, rows) {
        (Some(drawn), Some(rows)) => {
            canvas.show_kept_between((whole, rows), (kept, drawn), surface, how);
        }
        _ => canvas.show_kept(whole, kept, surface, how),
    }
    true
}

/// The pixels of `rect` in a frame `width` pixels wide, row by row, into `pixels` (a kept
/// buffer, emptied first); none where `rect` is not inside the frame.
fn crop_into(mut pixels: Vec<u8>, frame: &[u8], width: i32, rect: Target) -> Vec<u8> {
    pixels.clear();
    let stride = width.max(0) as usize * 4;
    let n = rect.w.max(0) as usize * 4;
    let fits = rect.x >= 0
        && rect.y >= 0
        && rect.right() <= width
        && rect.bottom() as usize * stride <= frame.len();
    if !fits {
        return pixels;
    }
    pixels.reserve(n * rect.h.max(0) as usize);
    for row in rect.y..rect.bottom() {
        let at = row as usize * stride + rect.x as usize * 4;
        pixels.extend_from_slice(&frame[at..at + n]);
    }
    pixels
}

/// The most regions whose rows are kept.
const MOVING_REGIONS: usize = 4;

/// What the last frame keeps until the next (§2.5): the buffer, the output, the waiting orders.
pub(crate) struct Painted<R: Root> {
    /// P13: wiping.
    buffer: WipedBytes,
    /// The size the buffer was last made for.
    size: (u16, u16),
    calls: Option<Calls>,
    /// The rows the frames drawn since the shell last took one changed, as bands of whole rows
    /// (spec 02 §5): what the shell copies, converts and damages.
    changed: Vec<port::frame::Rect>,
    /// The shell took the last frame: the next frame drawn starts the changed list again.
    taken: bool,
    /// The next frame drawn says the whole display changed: the first, and the first after a
    /// lock zeroed the buffer, whose rows the shell does not hold.
    whole_next: bool,
    pub(crate) out: Option<FrameOut<R::Press>>,
    /// The number of the last frame drawn.
    number: u64,
    /// `Fx::View` orders waiting for their anchor to be drawn.
    pub(crate) orders: Vec<ViewOrder>,
    /// The last laid fact sent for each `Anchor` the last frame drew (V17).
    sent: Vec<(Anchor, Laid)>,
    /// The pointer and the focus as the last frame left them (04 §7.1).
    pub(crate) pointer: Pointer<R::Press>,
    /// The press under the pointer when it went down.
    down: Option<R::Press>,
    /// While a preview is shown: the window made for it, kept as the app's canvas is, where the
    /// frame stands placed with the host round it (`docs/DESKTOP-HOST.md` §10.2).
    host_canvas: Option<Canvas>,
    /// Where the app's frame stood in the window in the last frame, while a preview is shown.
    pub(crate) placed: Option<crate::host::Placed>,
    /// Where the host's presses and regions held the window in the last frame.
    zone: Vec<Target>,
    /// The presses of the last frame as they stand in the window, while a preview is shown.
    pub(crate) seen_hits: Option<Vec<faraday_atoms::Hit<R::Press>>>,
    /// Where the pointer is in the window's own pixels, which the host is drawn at.
    window_at: Option<Point>,
    /// The plane the press that is down began in, held to its end.
    held_plane: Option<crate::host::Plane>,
    /// A frame is wanted by something other than a dispatch: a tick, a note.
    pub(crate) wanted: bool,
    /// The frosted pages kept under the sheets drawn (K16); none outlives its sheet, a lock, a
    /// hide or the page.
    pub(crate) frosts: Vec<KeptCopy>,
    /// The rows of the regions that move, as the last frame drew them (K16); replaced at each
    /// frame, and none outlives a lock, a hide, the page or a sheet.
    pub(crate) rows: Vec<KeptRegion>,
    /// The step fade running, with the one kept picture it fades out from (V19).
    pub(crate) fade: Option<StepFade>,
    /// The change of page or of sheets running, with the kept frame it turns from (V19).
    pub(crate) turn: Option<Turning>,
    /// The theme the last frame was drawn in, and the change of theme running from it.
    theme_last: Option<Theme>,
    pub(crate) shade: Option<ThemeFade>,
    /// The wiped, empty buffer of the last fade to end, kept for the next one so a fade does not
    /// allocate a frame's worth of pixels each time (`docs/SPEED.md`).
    spare: WipedBytes,
    /// The frame last drawn while a fade runs, as the root drew it, before the fade was shown
    /// over it (02 P13: wiping): the step's buffer, kept from fade to fade. It holds a frame only
    /// while `drawn_held`: for a pane's glide, and while `step` is set.
    drawn: WipedBytes,
    drawn_held: bool,
    /// The fade's next step needs no frame drawn (`Painted::step_kept`): one fade runs, the
    /// frame drawn showed no secret and the root drew it at rest.
    step: Option<KeptStep>,
    /// Nothing but a fade running asked for the frame about to be drawn.
    fade_only: bool,
    /// Every step of a fade is drawn: a check's, to compare the two.
    pub(crate) draw_each_step: bool,
    /// The frames the root drew, and the steps of a fade taken without drawing: what
    /// `Runtime::seen` tells a check.
    frames_drawn: u64,
    steps_kept: u64,
    /// The rows a region kept before, given back to the next frame as room for its own
    /// (`Ui::set_spare_rows`), so a frame allocates and wipes none (K16). Wiped where the scope
    /// goes, as the rows are.
    spare_rows: Vec<WipedBytes>,
    /// Where the room lent to the frame being drawn starts, and the regions' rows taken since
    /// the runtime started into room not lent: what `Runtime::seen` tells a check.
    lent_room: Vec<usize>,
    rows_room: u64,
    /// The canvas the frames are drawn on, kept from one to the next with its glyph and shape
    /// caches, so a frame drawn again fills no outline the last one filled (`docs/FRAMES.md`).
    /// Made anew where the display's size or scale changed; dropped at a lock (§7.2 step 7).
    canvas: Option<Canvas>,
    /// The canvases made so far: what `Runtime::seen` tells a check (05 §9).
    canvases: u64,
    /// The most bands of rows a pass over a frame's pixels runs in: the machine's cores, at most
    /// four; 1 runs it on the root's thread alone.
    pub(crate) bands: usize,
    /// A whole frame is recorded as a call list and painted in those bands
    /// (`bands::records`): the device app on the Pi.
    pub(crate) records: bool,
    /// A frame is recorded and not painted (`Runtime::leave_unpainted`): a check's.
    #[cfg(feature = "test-support")]
    pub(crate) unpainted: bool,
    /// The most bands a pass over the last frame's pixels ran in, as the canvas ran it: what
    /// `Runtime::seen` tells a check.
    painted_in: usize,
    /// The glyphs the last frame found cached as it began, for the same.
    glyphs_found: usize,
    /// Nothing but a region's motion asked for the frame about to be drawn.
    motion_only: bool,
    /// Nothing but the pointer coming over another control asked for the frame about to be
    /// drawn: it waits for the tick, as motion does, and shows the control hovered.
    hover_only: bool,
    /// The last frame drew a control hovered or pressed: the rows it kept carry the tint.
    last_hot: bool,
    /// What the frames drawn since the shell last took one did to the rows of a region (05 §9).
    since: Since,
    /// Regions drawn as moved frames, so far.
    #[cfg(test)]
    pub(crate) moved: usize,
    /// Frames are drawn whole.
    #[cfg(test)]
    pub(crate) whole_only: bool,
    /// A hold was held to its end this event and its press is not yet sent.
    pub(crate) hold_ready: Option<R::Press>,
    /// The press of the hold sent for the contact now down: a contact sends it once.
    hold_sent: bool,
    /// A frame drew the hold under the contact full: its press goes with the next frame, so the
    /// person sees it complete before what it does.
    pub(crate) hold_full: bool,
    /// What the field typing goes to in the last frame takes, when there is one: the screen
    /// template raises the on-screen keyboard of that kind while it holds (04 §12.6.7).
    typing: Option<faraday_atoms::KeyKind>,
    /// Which tooltip shows or is coming, moved by the pointer, the keyboard and a finger and
    /// read by the next frame (`faraday_atoms::tips`).
    pub(crate) tips: faraday_atoms::tips::Tips<R::Press>,
    /// The field the last key typed went to, until the next frame is drawn: where the page drew
    /// another focused by then, the ring goes on with it (`ring_goes_on`).
    typed_in: Option<R::Press>,
    /// The field the on-screen keyboard last brought into view: its press, and its top and
    /// height in its page's content, pixels (`Runtime::osk_follow`).
    followed: Option<(R::Press, i32, i32)>,
    /// A press just put the caret in a field: it is followed again, where the page was scrolled
    /// away from what it types into.
    follow_again: bool,
    /// Shift is held: an arrow, Home, End and a press in a field grow its selection.
    shift: bool,
    /// The ask a template made to bring a part into view and focus it (`FrameOut::bring`) that
    /// was last taken, with the page it was drawn on: its serial, and whether it is done (its
    /// first press has the focus, or a scroll of the person's ended it). Kept across frames that
    /// draw no ask, so a serial is taken once; a lock forgets it (`Runtime::bring_follow`).
    brought: Option<(Anchor, u32, bool)>,
    /// What was last pressed on the page, for a root that keeps it in place; a lock forgets it.
    place: Option<kept_place::KeptPlace<R::Press>>,
    /// The region the fingers are moving.
    pan: Option<PanState>,
    /// The scrollbar a press took, until the lift.
    bar: Option<BarHeld>,
    /// Where a finger dragging a region last was, pixels: set while a drag goes on.
    drag_last: Option<Point>,
    /// The field a drag went down on, while the drag selects its characters (TEXT-CURSOR); a drag
    /// elsewhere pans.
    drag_field: Option<R::Press>,
    /// The pointer was last over the area that takes its moves (Pointer and keys').
    moving_over: bool,
    /// The field press that last placed a caret and the frame clock then, while a second press
    /// on it would be a double press (TEXT-CURSOR).
    placed_last: Option<(R::Press, u64)>,
    /// Where the contact now down went down, pixels, while it has not moved past the slop.
    touch_from: Option<Point>,
    /// The frame clock at the last advance of the regions' own motion.
    motion_ms: Option<u64>,
    /// The frame clock at the last key or press: the caret's blink starts on from it.
    caret_from: u64,
    /// Whether the last frame's caret blinks, and if so whether it was drawn in its on half:
    /// none where no caret was drawn or Reduce motion holds it steady.
    caret_blinks: Option<bool>,
    /// A frame was drawn that `Runtime::frame` has not handed out.
    fresh: bool,
    /// The ink record is on (04 V21).
    pub(crate) ink: bool,
    /// Tests that do not draw (the kit's drawing is not built when this is written).
    #[cfg(test)]
    pub(crate) skip: bool,
}

impl<R: Root> Painted<R> {
    pub(crate) fn new() -> Self {
        Painted {
            buffer: WipedBytes::new(Vec::new()),
            size: (0, 0),
            calls: None,
            changed: Vec::new(),
            taken: false,
            whole_next: true,
            out: None,
            number: 0,
            orders: Vec::new(),
            sent: Vec::new(),
            pointer: Pointer {
                at: None,
                down: false,
                focused: None,
                hovered: None,
                pressed: None,
                left: None,
            },
            down: None,
            wanted: false,
            frosts: Vec::new(),
            rows: Vec::new(),
            fade: None,
            turn: None,
            theme_last: None,
            shade: None,
            spare: WipedBytes::new(Vec::new()),
            drawn: WipedBytes::new(Vec::new()),
            drawn_held: false,
            step: None,
            fade_only: false,
            draw_each_step: false,
            frames_drawn: 0,
            steps_kept: 0,
            spare_rows: Vec::new(),
            lent_room: Vec::new(),
            rows_room: 0,
            canvas: None,
            host_canvas: None,
            placed: None,
            zone: Vec::new(),
            seen_hits: None,
            window_at: None,
            held_plane: None,
            canvases: 0,
            bands: crate::bands::for_machine(),
            #[cfg(feature = "test-support")]
            unpainted: false,
            records: crate::bands::records(
                R::BANDS_ON_ARM,
                crate::bands::ARM,
                crate::bands::for_machine(),
            ),
            painted_in: 0,
            glyphs_found: 0,
            motion_only: false,
            hover_only: false,
            last_hot: false,
            since: Since::Nothing,
            #[cfg(test)]
            moved: 0,
            #[cfg(test)]
            whole_only: false,
            hold_ready: None,
            hold_sent: false,
            hold_full: false,
            typing: None,
            tips: faraday_atoms::tips::Tips::default(),
            typed_in: None,
            followed: None,
            follow_again: false,
            shift: false,
            brought: None,
            place: None,
            pan: None,
            bar: None,
            drag_last: None,
            drag_field: None,
            moving_over: false,
            placed_last: None,
            touch_from: None,
            motion_ms: None,
            caret_from: 0,
            caret_blinks: None,
            fresh: false,
            ink: false,
            #[cfg(test)]
            skip: false,
        }
    }

    /// The frame, once, when one was drawn since the last call.
    pub(crate) fn handed(&mut self) -> Option<port::Frame<'_>> {
        if !self.fresh {
            return None;
        }
        self.fresh = false;
        self.taken = true;
        let moved = match std::mem::replace(&mut self.since, Since::Nothing) {
            Since::Moved(m) => Some(m),
            Since::Nothing | Since::Whole => None,
        };
        Some(port::Frame {
            width: self.size.0,
            height: self.size.1,
            rgba: self.buffer.expose().as_slice(),
            changed: &self.changed,
            moved,
            regions: &[],
            pace: self.pace(),
        })
    }

    /// Whether the caret the last frame drew is in the other half of its blink at `now_ms`, so a
    /// frame is wanted to show it (`docs/MOTION.md` §3.8).
    pub(crate) fn caret_turned(&self, now_ms: u64) -> bool {
        self.caret_blinks
            .is_some_and(|on| on != faraday_atoms::ui::caret_on(now_ms, self.caret_from))
    }

    /// Whether what the last frame drew has changed by itself at `now_ms`: the next code of an
    /// animated one is due (`Ui::turns_at`).
    pub(crate) fn turned(&self, now_ms: u64) -> bool {
        self.out
            .as_ref()
            .and_then(|out| out.turns_at)
            .is_some_and(|at| now_ms >= at)
    }

    /// What the last frame said about the next tick.
    pub(crate) fn pace(&self) -> Pace {
        self.out.as_ref().map_or(Pace::Rest, |out| out.pace)
    }

    /// What the frame just drawn did to the rows the shell took before: its biggest moved
    /// region, composed with the frames drawn since the shell last took one. A frame drawn
    /// whole, or two that moved other regions, leave nothing to say.
    fn slid(&mut self, out: &FrameOut<R::Press>) {
        let plan = out
            .slid
            .iter()
            .max_by_key(|(view, _)| i64::from(view.w) * i64::from(view.h))
            .and_then(|&(view, dy)| {
                Some(port::frame::Moved {
                    band: port::frame::Rect {
                        x: view.x,
                        y: view.y,
                        w: view.w,
                        h: view.h,
                    },
                    dy: i16::try_from(dy).ok()?,
                })
            });
        self.since = match (std::mem::replace(&mut self.since, Since::Whole), plan) {
            (Since::Nothing, Some(m)) => Since::Moved(m),
            (Since::Moved(was), Some(m)) => then(was, m).map_or(Since::Whole, Since::Moved),
            _ => Since::Whole,
        };
    }

    /// The focus ring's control, while the last frame still offers it within reach. Unlike
    /// `focus_reachable` it keeps the focus: a control under a sheet has it back once the sheet
    /// is put away.
    fn ring(&self) -> Option<&R::Press> {
        let out = self.out.as_ref()?;
        self.pointer.focused.as_ref().filter(|f| {
            out.reach
                .iter()
                .any(|&i| out.hits.get(i).is_some_and(|hit| hit.press == **f))
        })
    }

    /// `ViewOrder::Focus` (04 §8.2): the focus ring goes to the first Tab-reachable control drawn
    /// inside the anchor's rectangle (a field, or the first of a card's controls); an order
    /// whose anchor the frame did not draw is kept for a later one. The last order carried wins.
    fn carry_focus(&mut self) -> bool {
        let Some(out) = self.out.as_ref() else {
            return false;
        };
        let mut target = None;
        let mut kept = Vec::new();
        for order in std::mem::take(&mut self.orders) {
            let ViewOrder::Focus(anchor) = order else {
                kept.push(order);
                continue;
            };
            let at = out
                .anchors
                .iter()
                .find(|(a, _)| *a == anchor)
                .map(|(_, r)| *r);
            let press = at.and_then(|rect| {
                out.reach
                    .iter()
                    .filter_map(|&i| out.hits.get(i))
                    .find(|hit| {
                        rect.contains(hit.rect.x, hit.rect.y) && !out.holds.contains(&hit.press)
                    })
                    .map(|hit| hit.press.clone())
            });
            match press {
                Some(p) => target = Some(p),
                None => kept.push(ViewOrder::Focus(anchor)),
            }
        }
        self.orders = kept;
        match target {
            Some(p) => {
                self.pointer.focused = Some(p);
                self.pointer.left = None;
                true
            }
            None => false,
        }
    }

    /// A key that took the page on from the field it was typed in to the next one (Enter in the
    /// first of two passphrase boxes) takes the focus ring along: typing follows the ring (04
    /// §12.6.7), so left behind it would take what is typed next back to the first. Only a ring on
    /// that very field moves, while the field is still drawn. Returns whether it moved.
    fn ring_goes_on(&mut self) -> bool {
        let Some(from) = self.typed_in.take() else {
            return false;
        };
        let Some(out) = self.out.as_ref() else {
            return false;
        };
        let to = out
            .drawn_focus
            .as_ref()
            .filter(|to| **to != from && out.typed.contains(&from));
        match to {
            Some(to) if self.pointer.focused.as_ref() == Some(&from) => {
                self.pointer.focused = Some(to.clone());
                true
            }
            _ => false,
        }
    }

    /// The typed field of the top layer typing goes to in the last frame, as
    /// `faraday_atoms::typing_field` decides it (04 §12.6.7).
    fn typing_field(&self) -> Option<&faraday_atoms::Keyed<R::Press>> {
        let out = self.out.as_ref()?;
        let route = |p: &R::Press| out.keyed.iter().find(|k| k.press == *p);
        let fields = out.typed.iter().map(|p| (p, route(p).map(|k| &k.keys)));
        let ring = self.pointer.focused.as_ref();
        let (press, _) = faraday_atoms::typing_field(
            fields,
            (&out.hits, &out.reach),
            |p| ring == Some(p),
            out.drawn_focus.as_ref(),
        )?;
        // The field Escape just left takes nothing until a press or Tab reaches it again.
        route(press).filter(|k| self.pointer.left.as_ref() != Some(&k.press))
    }

    /// What the field typing goes to in the last frame takes, when there is one.
    pub(crate) fn typing_now(&self) -> Option<faraday_atoms::KeyKind> {
        self.typing_field().map(|k| k.keys.kind())
    }

    /// A frame is wanted by something that is not a region's motion.
    pub(crate) fn want(&mut self) {
        self.fade_only = false;
        self.wanted = true;
        self.motion_only = false;
        self.hover_only = false;
    }

    /// A frame is wanted by the pointer coming over another control, or off one: drawn at the
    /// next tick, with whatever else comes before it. A frame already wanted is left as it is.
    pub(crate) fn want_hover(&mut self) {
        self.fade_only = false;
        if !self.wanted {
            self.hover_only = true;
        }
        self.wanted = true;
    }

    /// A frame is wanted by a region's motion: it stays the only reason when nothing else asked.
    pub(crate) fn want_motion(&mut self) {
        // A hover waiting for the tick is motion's too: content moving under the pointer is
        // hovered once it rests, so the frame stays one a region's rows can stand for.
        self.fade_only = false;
        if !self.wanted || self.hover_only {
            self.motion_only = true;
            self.hover_only = false;
        }
        self.wanted = true;
    }

    /// Wipes and drops every kept image (V19: a lock, a hide, a page left, a sheet closed).
    pub(crate) fn drop_kept(&mut self) {
        for kept in &mut self.frosts {
            kept.wipe();
        }
        self.frosts.clear();
        for kept in &mut self.rows {
            kept.wipe();
        }
        self.rows.clear();
        // Each wipes as it drops.
        self.spare_rows.clear();
        self.end_fade();
        self.end_turn();
        self.end_shade();
        self.wipe_drawn();
        self.since = Since::Whole;
    }

    /// Wipes the kept frame of a change of page or of sheets and ends the change.
    pub(crate) fn end_turn(&mut self) {
        if let Some(mut turn) = self.turn.take() {
            turn.wipe();
            let kept = std::mem::take(turn.pixels.expose_mut());
            self.keep_spare(kept);
        }
    }

    /// Wipes the kept frame of a change of theme and ends it.
    pub(crate) fn end_shade(&mut self) {
        if let Some(mut shade) = self.shade.take() {
            shade.wipe();
            let kept = std::mem::take(shade.pixels.expose_mut());
            self.keep_spare(kept);
        }
    }

    /// Keeps a wiped, empty buffer for the next fade, the larger of it and the one already kept.
    fn keep_spare(&mut self, kept: Vec<u8>) {
        if kept.capacity() > self.spare.expose().capacity() {
            *self.spare.expose_mut() = kept;
        }
    }

    /// The kept buffer, empty, for a fade to fill.
    fn take_spare(&mut self) -> Vec<u8> {
        std::mem::take(self.spare.expose_mut())
    }

    /// Wipes the step fade's picture and ends the fade.
    pub(crate) fn end_fade(&mut self) {
        if let Some(mut fade) = self.fade.take() {
            fade.wipe();
            let kept = std::mem::take(fade.pixels.expose_mut());
            self.keep_spare(kept);
        }
    }

    /// A step change fades through (04 §8.3, V19), at the card's place in both frames (the whole
    /// frame where a step has none), on Material's emphasized curve over `STEP_FADE_MS`: the one
    /// kept picture of that place in the frame before goes out to the card's surface over the
    /// first `STEP_FADE_OUT_MS` (35% of the eased progress), then the live card comes in from it.
    /// A change of the step on one page begins it; another change, the page left, a lock
    /// (`keeping` clear) or the Motion setting off ends it, and the picture is wiped when the fade
    /// out has run, whichever comes first. Where the frame before showed a secret, the frames of
    /// the fade out are marked as showing one, so nothing else keeps them.
    fn step_fade(
        &mut self,
        out: &mut FrameOut<R::Press>,
        canvas: &Canvas,
        now_ms: u64,
        (still, keeping): (bool, bool),
        len: usize,
    ) {
        let change = match (&self.out, out.step) {
            (Some(last), Some(step)) => {
                last.page == out.page && last.step.is_some_and(|was| was != step)
            }
            _ => false,
        };
        let live = self.fade.as_ref().is_some_and(|f| {
            keeping && !still && !change && f.page == out.page && Some(f.step) == out.step
        });
        if !live {
            let secret = self.out.as_ref().is_some_and(|last| last.secret);
            // A fade out from a secret card still being read: what the buffer holds is that
            // card's picture faded, and no copy of it is kept again (V19).
            let reading = self
                .fade
                .as_ref()
                .is_some_and(|f| f.secret && !f.pixels.expose().is_empty());
            self.end_fade();
            if change && keeping && !still && !reading && self.buffer.expose().len() == len {
                let whole = canvas.bounds();
                let card = |frame: &FrameOut<R::Press>| {
                    let step = frame.step?;
                    frame
                        .anchors
                        .iter()
                        .find(|(a, _)| *a == step)
                        .map(|(_, r)| *r)
                };
                let rect = match (self.out.as_ref().and_then(card), card(out)) {
                    (Some(a), Some(b)) => union(a, b).intersect(&whole),
                    _ => whole,
                };
                let spare = self.take_spare();
                let pixels = crop_into(spare, self.buffer.expose(), canvas.width(), rect);
                self.fade = Some(StepFade {
                    page: out.page,
                    step: out.step.unwrap_or(out.page),
                    began_ms: now_ms,
                    secret,
                    rect,
                    pixels: WipedBytes::new(pixels),
                });
            }
        }
        // The frames of the fade out from a secret card show it.
        if let Some(fade) = &self.fade
            && now_ms.saturating_sub(fade.began_ms) < STEP_FADE_OUT_MS
            && fade.pixels.expose().len() == len_of(fade.rect)
        {
            out.secret |= fade.secret;
        }
    }

    /// A change of page, or of the sheets over one, turns from a copy of the frame before (04
    /// §8.3, `docs/MOTION.md`, V19): a page by the Motion setting, through the surface when it is
    /// On, on Material's emphasized curve over `PAGE_TURN_MS`,
    /// inside the page's area where both frames have the same one and no sheet; a sheet blends in
    /// or out over `SHEET_FADE_MS`, linear. What both frames share is never
    /// touched. A change of page from a frame that showed a secret turns like any other, from
    /// the copy in the wiping buffer, and the frames of the turn count as showing a secret; a
    /// sheet's blend is never copied from one, and the change is shown at once. Another change,
    /// a lock (`keeping` clear), a hide or the Motion setting off ends the turn and wipes the
    /// copy (F350 point 13).
    fn page_turn(
        &mut self,
        out: &mut FrameOut<R::Press>,
        canvas: &Canvas,
        now_ms: u64,
        (motion, keeping): (PageMotion, bool),
        len: usize,
    ) {
        // What changed since the frame before: the page, or else the sheets over it; and whether
        // that frame may be copied.
        let began = self.out.as_ref().and_then(|last| {
            let page = last.page != out.page;
            let sheets = !page && last.sheets != out.sheets;
            let place = |frame: &FrameOut<R::Press>| {
                frame
                    .anchors
                    .iter()
                    .find(|(a, _)| *a == frame.page)
                    .map(|(_, r)| *r)
            };
            let same_place = last.sheets.is_empty()
                && out.sheets.is_empty()
                && place(last).is_some()
                && place(last) == place(out);
            let pane = (page && !last.secret && !out.secret)
                .then(|| pane_glide(&last.anchors, &out.anchors))
                .flatten();
            // A page's change turns from a frame that showed a secret like any other, from the
            // wiping buffer (F350 point 13); a sheet's blend over one is never copied (V19).
            (page || sheets).then(|| {
                (
                    page,
                    (page || !last.secret, page && last.secret),
                    same_place.then(|| place(out)).flatten(),
                    pane,
                )
            })
        });
        let goes_on = self
            .turn
            .as_ref()
            .is_some_and(|t| t.page == out.page && t.sheets == out.sheets);
        if began.is_some() || !goes_on || !keeping || motion == PageMotion::Off {
            self.end_turn();
        }
        if let Some((page, (may_copy, secret), place, pane)) = began {
            let how = if page {
                page_turn(motion).map(|(turn, ms)| (turn, ms, true))
            } else if motion == PageMotion::Off {
                None
            } else {
                Some((PageTurn::Crossfade, SHEET_FADE_MS, false))
            };
            let copy = keeping && may_copy && self.buffer.expose().len() == len;
            if let (Some((turn, ms, eased)), true) = (how, copy) {
                let whole = canvas.bounds();
                let mut pixels = self.take_spare();
                pixels.extend_from_slice(self.buffer.expose());
                self.turn = Some(Turning {
                    page: out.page,
                    sheets: out.sheets.clone(),
                    began_ms: now_ms,
                    turn,
                    ms,
                    eased,
                    rect: place.map_or(whole, |r| r.intersect(&whole)),
                    pane,
                    secret,
                    pixels: WipedBytes::new(pixels),
                });
            }
        }
        // The frames of a turn from a secret page show it, so nothing else keeps them.
        if let Some(t) = &self.turn
            && t.secret
            && now_ms.saturating_sub(t.began_ms) < t.ms
        {
            out.secret = true;
        }
    }

    /// A change of theme, mode or contrast cross-fades the whole frame from a copy of the one
    /// before over `MOTION_MEDIUM3` on the standard curve (`docs/MOTION.md` §3.5, §3.6); a second
    /// change mid-fade starts from the frame on screen. A frame that showed a secret is never
    /// copied, so the change from it is shown at once, as under Motion Off (`still`); a lock
    /// (`keeping` clear) ends it and wipes the copy. A change of page that begins in the same
    /// frame has its own kept frame, and the theme comes in with it.
    fn theme_fade(
        &mut self,
        out: &FrameOut<R::Press>,
        (now_ms, theme): (u64, Theme),
        (still, keeping): (bool, bool),
        len: usize,
    ) {
        let changed = self.theme_last.is_some_and(|last| last != theme);
        self.theme_last = Some(theme);
        if changed || still || !keeping || self.turn.is_some() {
            self.end_shade();
        }
        let may_copy = self.out.as_ref().is_some_and(|last| !last.secret)
            && !out.secret
            && self.buffer.expose().len() == len;
        if changed && !still && keeping && self.turn.is_none() && may_copy {
            let mut pixels = self.take_spare();
            pixels.clear();
            pixels.extend_from_slice(self.buffer.expose());
            self.shade = Some(ThemeFade {
                began_ms: now_ms,
                pixels: WipedBytes::new(pixels),
            });
        }
        if out.secret {
            self.end_shade();
        }
    }

    /// After the fades are begun or ended for a frame drawn: the fade running shown over it (04
    /// §8.3, V19, `docs/MOTION.md` §3.5, §3.6), the step's fade first, then a change of page or
    /// of sheets, then of theme. Where one alone runs, the frame showed no secret and the root
    /// drew it at rest with nothing hovered or pressed (`at_rest`), the frame as drawn is kept with the rows the fade writes, so
    /// the later steps nothing else asks for draw nothing (`Painted::step_kept`); otherwise
    /// the copy is wiped.
    fn show_fades(
        &mut self,
        out: &mut FrameOut<R::Press>,
        canvas: &mut Canvas,
        (now_ms, theme): (u64, Theme),
        at_rest: bool,
    ) {
        self.step = None;
        let fades = usize::from(self.fade.is_some())
            + usize::from(self.turn.is_some())
            + usize::from(self.shade.is_some());
        // A step's fade from a secret card keeps nothing more of the frames after it.
        let from_secret = self.fade.as_ref().is_some_and(|f| f.secret)
            || self.turn.as_ref().is_some_and(|t| t.secret);
        let keep = fades == 1 && !out.secret && !from_secret && at_rest;
        let surface = turn_surface(theme);
        let width = usize::try_from(canvas.width()).unwrap_or(0);
        let most = self.bands;
        // The frame as drawn is in `drawn`: taken before a fade is shown over it.
        let mut taken = false;
        let mut step = KeptStep::default();
        if let Some(fade) = &mut self.fade {
            if keep {
                canvas.snapshot_into(self.drawn.expose_mut());
                self.drawn_held = true;
            }
            let rows = rows_of(fade.rect.intersect(&canvas.bounds()));
            if show_step(fade, canvas, now_ms, None) {
                out.pace = Pace::Moving;
                step.rows.clone_from(&rows);
                step.touched = rows;
            } else {
                self.end_fade();
            }
        }
        if let Some(turning) = &self.turn {
            let pane = turning.pane.filter(|_| !out.secret);
            if (keep || pane.is_some()) && !taken {
                canvas.snapshot_into(self.drawn.expose_mut());
                self.drawn_held = true;
                taken = true;
            }
            let drawn = taken.then(|| self.drawn.expose().as_slice());
            let rect = turning.rect.intersect(&canvas.bounds());
            let rows = match drawn.filter(|_| keep) {
                Some(drawn) => differ_in((turning.pixels.expose(), drawn), width, rect, most),
                None => rows_of(rect),
            };
            let shown = (drawn, keep.then_some(rows.as_slice()));
            if show_turn(turning, canvas, (now_ms, surface), shown, false) {
                out.pace = Pace::Moving;
                step.touched = merged(
                    &rows,
                    &pane.map_or_else(Vec::new, |(a, b)| {
                        rows_of(union(a, b).intersect(&canvas.bounds()))
                    }),
                );
                step.rows = rows;
            } else {
                self.end_turn();
            }
        }
        if let Some(shade) = &self.shade {
            if keep && !taken {
                canvas.snapshot_into(self.drawn.expose_mut());
                self.drawn_held = true;
                taken = true;
            }
            let drawn = taken.then(|| self.drawn.expose().as_slice());
            let whole = canvas.bounds();
            let rows = match drawn {
                Some(drawn) => differ_in((shade.pixels.expose(), drawn), width, whole, most),
                None => rows_of(whole),
            };
            let shown = (drawn, drawn.map(|_| rows.as_slice()));
            if show_shade(shade, canvas, (now_ms, surface), shown) {
                out.pace = Pace::Moving;
                step.rows.clone_from(&rows);
                step.touched = rows;
            } else {
                self.end_shade();
            }
        }
        let running = self.fade.is_some() || self.turn.is_some() || self.shade.is_some();
        if keep && running && self.drawn_held {
            self.step = Some(step);
        } else {
            self.wipe_drawn();
        }
    }

    /// A step of the fade running that nothing else asked for (05 §2.5): the kept frame shown
    /// over the frame as it was last drawn (`drawn`), in the rows the fade writes, and nothing
    /// drawn; the same pixels as the frame drawn again and the fade shown over it. At its end
    /// the rows are put back as drawn. False where there is no such step to take, so the frame
    /// is drawn.
    fn step_kept(&mut self, now_ms: u64, (width, height): (u16, u16)) -> bool {
        let len = usize::from(width) * usize::from(height) * 4;
        let (true, true, Some(theme)) =
            (self.step.is_some(), self.canvas.is_some(), self.theme_last)
        else {
            return false;
        };
        let (Some(step), Some(mut canvas)) = (self.step.take(), self.canvas.take()) else {
            return false;
        };
        let fits = canvas.width() == i32::from(width)
            && canvas.height() == i32::from(height)
            && self.drawn.expose().len() == len;
        if !fits {
            self.canvas = Some(canvas);
            self.wipe_drawn();
            return false;
        }
        let surface = turn_surface(theme);
        let drawn = self.drawn.expose().as_slice();
        let shown = (Some(drawn), Some(step.rows.as_slice()));
        let running = if let Some(fade) = &mut self.fade {
            show_step(fade, &mut canvas, now_ms, Some(drawn))
        } else if let Some(turning) = &self.turn {
            show_turn(turning, &mut canvas, (now_ms, surface), shown, true)
        } else if let Some(shade) = &self.shade {
            show_shade(shade, &mut canvas, (now_ms, surface), shown)
        } else {
            false
        };
        let pace = if running {
            Pace::Moving
        } else {
            // The frame at rest, as it was drawn.
            for &(first, end) in &step.touched {
                let (y, h) = (i32::try_from(first), i32::try_from(end - first));
                if let (Ok(y), Ok(h)) = (y, h) {
                    canvas.put_back(Target::new(0, y, i32::from(width), h), drawn);
                }
            }
            Pace::Rest
        };
        if let Some(out) = &mut self.out {
            out.pace = pace;
        }
        self.painted_in = canvas.painted_in_bands().max(1);
        self.paint_rows((width, height), canvas.pixels().rgba, &step.touched);
        self.canvas = Some(canvas);
        if running {
            self.step = Some(step);
        } else {
            self.end_fade();
            self.end_turn();
            self.end_shade();
            self.wipe_drawn();
        }
        self.since = Since::Whole;
        self.number += 1;
        self.fresh = true;
        self.wanted = false;
        self.motion_only = false;
        self.hover_only = false;
        self.fade_only = false;
        // The fade came to rest under the pointer: the next frame shows what it is over.
        if !running && self.pointer.at.is_some() {
            self.want();
        }
        self.steps_kept += 1;
        true
    }

    /// Wipes the frame kept as drawn, where one is held.
    fn wipe_drawn(&mut self) {
        self.step = None;
        if std::mem::take(&mut self.drawn_held) {
            self.drawn.expose_mut().fill(0);
        }
    }

    /// Whether a frame may put back the rows it kept: nothing but a region's motion asked for
    /// it, and the last frame was one a region's rows can stand for: no sheet, no secret, no
    /// hold, and nothing under the pointer or pressed.
    fn may_move(&self, only_motion: bool) -> bool {
        #[cfg(test)]
        if self.whole_only {
            return false;
        }
        only_motion
            && self.fade.is_none()
            && self.turn.is_none()
            && self.shade.is_none()
            && self.motion_only
            && self.pointer.hovered.is_none()
            && self.pointer.pressed.is_none()
            && !self.last_hot
            && self.out.as_ref().is_some_and(|out| {
                out.sheets.is_empty() && !out.secret && out.holds.is_empty() && !out.caret
            })
    }

    /// After a frame: the rows kept before are wiped; the rows the frame took are kept unless
    /// the frame showed a secret or a sheet (V19), the page or the size is not what they were
    /// drawn for, or the scope is going (`keeping` clear).
    fn keep_rows(
        &mut self,
        out: &mut FrameOut<R::Press>,
        (now_ms, scale, theme): (u64, f32, Theme),
        keeping: bool,
        len: usize,
    ) {
        // The rows kept before are the next frame's room: overwritten there, not wiped here.
        for kept in self.rows.drain(..) {
            self.spare_rows.push(kept.pixels);
        }
        self.spare_rows
            .extend(out.spare_rows.drain(..).map(WipedBytes::new));
        #[cfg(test)]
        {
            self.moved += out.moved;
        }
        for made in out.rows.drain(..) {
            let mut rows = made.rows;
            if !self.lent_room.contains(&rows.as_ptr().addr()) {
                self.rows_room += 1;
            }
            let new = keeping
                && self.fade.is_none()
                && self.turn.is_none()
                && self.shade.is_none()
                && !out.secret
                && out.sheets.is_empty()
                && rows.len() == len_of(made.view)
                && made.page == out.page
                && self.rows.len() < MOVING_REGIONS;
            if new {
                self.rows.push(KeptRegion {
                    page: made.page,
                    region: made.region,
                    view: made.view,
                    px: made.px,
                    taken_at: now_ms,
                    scale,
                    display: len,
                    theme,
                    secret: false,
                    pixels: WipedBytes::new(rows),
                });
            } else {
                rows.fill(0);
                self.spare_rows.push(WipedBytes::new(rows));
            }
        }
        if !keeping {
            // Each wipes as it drops.
            self.spare_rows.clear();
        }
        // Dropped past the most regions kept: wiped as they go.
        self.spare_rows.truncate(MOVING_REGIONS);
    }

    /// After a frame: the copies whose sheet is no longer drawn, whose page was left or whose
    /// size is not the display's are wiped; the frosts the frame made are kept unless the frame
    /// showed a secret (V19) or the scope is going (`keeping` clear). `len` is the buffer's size.
    fn keep_frosts(
        &mut self,
        out: &mut FrameOut<R::Press>,
        (now_ms, theme): (u64, Theme),
        keeping: bool,
        len: usize,
    ) {
        let mut i = 0;
        while i < self.frosts.len() {
            let k = &self.frosts[i];
            let stays = keeping
                && k.page == out.page
                && k.pixels.expose().len() == len
                && out.sheets.contains(&k.sheet);
            if stays {
                i += 1;
            } else {
                let mut gone = self.frosts.swap_remove(i);
                gone.wipe();
            }
        }
        for made in out.frosts.drain(..) {
            let mut pixels = made.pixels;
            let new = keeping
                && self.fade.is_none()
                && !out.secret
                && pixels.len() == len
                && made.page == out.page
                && out.sheets.contains(&made.sheet)
                && !self.frosts.iter().any(|k| k.sheet == made.sheet);
            if new {
                self.frosts.push(KeptCopy {
                    sheet: made.sheet,
                    page: made.page,
                    taken_at: now_ms,
                    secret: false,
                    theme,
                    pixels: WipedBytes::new(pixels),
                });
            } else {
                pixels.fill(0);
            }
        }
    }

    /// The press of a hold that is full under the contact now down, once per contact.
    fn finish_hold(&mut self) {
        let Some(down) = self.down.as_ref() else {
            return;
        };
        let Some(out) = self.out.as_ref() else {
            return;
        };
        let top = out.top_layer();
        let on_top = out
            .hits
            .iter()
            .any(|hit| hit.layer == top && hit.press == *down);
        if !self.hold_sent && on_top && out.held.contains(down) {
            if self.hold_full {
                self.hold_sent = true;
                self.hold_ready = Some(down.clone());
            } else {
                self.hold_full = true;
                if let Some(out) = self.out.as_mut() {
                    out.pace = Pace::Moving;
                }
            }
        }
    }

    /// Whether `press` is a hold's: one presses it by holding, never by a lift or a key.
    fn is_hold(&self, press: &R::Press) -> bool {
        self.out
            .as_ref()
            .is_some_and(|out| out.holds.contains(press))
    }

    /// The page the last frame drew, the sheets over it and the ink record, for `Seen`.
    pub(crate) fn last(&self) -> Option<&FrameOut<R::Press>> {
        self.out.as_ref()
    }

    /// The press under a point: the top layer drawn takes presses, and of its hits the last
    /// drawn wins (04 §7.1).
    fn hit_at(&self, at: Point) -> Option<R::Press> {
        let out = self.out.as_ref()?;
        let top = out.top_layer();
        out.hits
            .iter()
            .rev()
            .find(|hit| hit.layer == top && inside(&hit.target, at))
            .map(|hit| hit.press.clone())
    }
}

fn inside(target: &Target, at: Point) -> bool {
    at.x >= target.x && at.x < target.x + target.w && at.y >= target.y && at.y < target.y + target.h
}

/// The notes waiting and the one on show (04 §10).
pub(crate) struct Notes {
    waiting: VecDeque<Note>,
    up: Option<Up>,
    next_id: u32,
    /// The last refused press's reason, with the layer pressed and what that layer showed (04
    /// §12.6.2, V26): kept beside the queue, never in it, until the next press, Back, a lock or
    /// a frame where that layer shows something else.
    refused: Option<(Note, u8, Anchor)>,
}

struct Up {
    note: Note,
    id: u32,
    since_ms: u64,
}

impl Notes {
    pub(crate) fn new() -> Self {
        Notes {
            waiting: VecDeque::new(),
            up: None,
            next_id: 0,
            refused: None,
        }
    }

    /// `Fx::Refused`: the reason kept with the layer pressed and what it showed, in place of any
    /// kept before.
    pub(crate) fn refuse(&mut self, note: Note, layer: u8, on: Anchor) {
        self.refused = Some((note, layer, on));
    }

    /// A frame was drawn: the refusal kept goes when its layer no longer shows what was pressed
    /// on (another step, page or sheet, or no sheet there), whatever changed it (04 §12.6.2).
    pub(crate) fn refused_still_shown<R: Pressed>(&mut self, out: &FrameOut<R>) {
        if self
            .refused
            .as_ref()
            .is_some_and(|(_, layer, on)| shown_on(out, *layer) != Some(*on))
        {
            self.refused = None;
        }
    }

    /// The refusal kept goes (a press, Back, a lock). True when one was kept.
    pub(crate) fn clear_refused(&mut self) -> bool {
        self.refused.take().is_some()
    }

    pub(crate) fn refused(&self) -> Option<(&Note, u8, Anchor)> {
        self.refused.as_ref().map(|(n, layer, on)| (n, *layer, *on))
    }

    /// A note kept: it comes up at once when none is up. True when the note on show changed.
    pub(crate) fn queue(&mut self, note: Note, now_ms: u64) -> bool {
        if self.up.is_none() {
            self.raise(note, now_ms);
            true
        } else {
            self.waiting.push_back(note);
            false
        }
    }

    /// The next note comes up once the one before has been up for `TOAST_SHOW_MS`; with none
    /// waiting the note goes. True when a frame is wanted: the note on show changed, or it is in
    /// its fade (its last `MOTION_SHORT4` ms), which nothing else marks as moving.
    pub(crate) fn tick(&mut self, now_ms: u64) -> bool {
        let Some(since) = self.up.as_ref().map(|up| up.since_ms) else {
            return false;
        };
        let end = since.saturating_add(TOAST_SHOW_MS);
        if now_ms < end {
            return now_ms >= end.saturating_sub(MOTION_SHORT4);
        }
        match self.waiting.pop_front() {
            Some(next) => self.raise(next, now_ms),
            None => self.up = None,
        }
        true
    }

    fn raise(&mut self, note: Note, now_ms: u64) {
        self.next_id = self.next_id.wrapping_add(1);
        self.up = Some(Up {
            note,
            id: self.next_id,
            since_ms: now_ms,
        });
    }

    pub(crate) fn up(&self, now_ms: u64) -> Option<NoteUp<'_>> {
        self.up.as_ref().map(|up| NoteUp {
            note: &up.note,
            id: up.id,
            left_ms: TOAST_SHOW_MS.saturating_sub(now_ms.saturating_sub(up.since_ms)),
        })
    }

    /// `Fx::DropNotes`: the notes that name `key` go, the one on show and the ones waiting; when
    /// the one on show goes the next waiting comes up at once. True when the note on show changed.
    pub(crate) fn drop_naming(&mut self, names: impl Fn(&Note) -> bool, now_ms: u64) -> bool {
        self.waiting.retain(|n| !names(n));
        if self.up.as_ref().is_some_and(|up| names(&up.note)) {
            self.up = None;
            if let Some(next) = self.waiting.pop_front() {
                self.raise(next, now_ms);
            }
            return true;
        }
        false
    }

    /// At a lock and an end: no note outlives the scope (§7.2).
    pub(crate) fn drop_all(&mut self) {
        self.waiting.clear();
        self.up = None;
        self.refused = None;
    }
}

impl<R: Root> Runtime<R> {
    /// After an event: a frame when anything was dispatched or one is wanted (§2.5), and the
    /// laid facts it made handled as one event after, with at most one more frame. A hold found
    /// held to its end has its press handled here too, and the frame that press leads to is a
    /// frame of its own, its facts sent and settled the same way.
    pub(crate) fn draw_after(&mut self) {
        if self.mode.is_none() {
            return;
        }
        if !self.queue.drawn_for() && !self.frame.wanted {
            return;
        }
        // Input that only moved a region (a wheel, a trackpad, a finger's drag, a key that
        // scrolls) is drawn at the next tick, with whatever else came before it: a burst of input
        // between two refreshes is one frame, at the last of it. A press, a key a field takes and
        // anything dispatched draw now (§2.5, MOTION §3.2).
        if self.queue.input
            && !self.queue.drawn_for()
            && (self.frame.motion_only || self.frame.hover_only)
        {
            return;
        }
        let mut laid = self.draw_and_follow(true);
        // A hold held to its end sends its press as any press is sent (V24's mark included),
        // behind what its frame laid.
        if let Some(press) = self.frame.hold_ready.take() {
            let before = self.queue.dispatched;
            self.push_laid(laid);
            self.pressed_held(press);
            self.drain();
            if self.queue.dispatched == before {
                return;
            }
            laid = self.draw_and_follow(true);
        }
        if laid.is_empty() {
            return;
        }
        let before = self.queue.dispatched;
        self.push_laid(laid);
        self.drain();
        if self.queue.dispatched > before {
            self.draw_and_follow(false);
        }
    }

    /// A frame, drawn again where its region keeps its place, and what follows a frame.
    fn draw_and_follow(&mut self, send: bool) -> Vec<R::Press> {
        let mut laid = self.draw(send);
        if self.keep_place() {
            laid.extend(self.draw(send));
        }
        self.osk_follow();
        self.bring_follow();
        self.carry_views();
        laid
    }

    /// The laid facts of a frame, each as its message.
    fn push_laid(&mut self, laid: Vec<R::Press>) {
        for press in laid {
            self.queue.push(Item::Msg(R::press(press)));
        }
    }

    /// A template's ask to bring a part into view and focus it (a card a search found,
    /// `FrameOut::bring`): the region it stands in glides, once for each serial, to put
    /// its top at the view's top, and when its top is in view its first press takes the keyboard focus,
    /// once. A scroll the person makes after moves nothing back; the last serial taken is kept
    /// across frames that draw no ask, until a lock, so no serial is brought twice.
    fn bring_follow(&mut self) {
        let Some(out) = self.frame.out.as_ref() else {
            return;
        };
        let Some(at) = out.bring.as_ref() else {
            return;
        };
        let regions = || {
            at.regions
                .iter()
                .rev()
                .filter_map(|(id, _)| out.regions.iter().rev().find(|r| r.id == *id))
        };
        let Some(region) = regions()
            .find(|r| r.extent.h > r.view.h)
            .or_else(|| regions().last())
        else {
            return;
        };
        let (id, view, rect) = (ComponentId(out.page, region.id), region.view, at.rect);
        let room = (region.extent.h - region.view.h).max(0);
        let (serial, press) = (at.serial, at.press.clone());
        let f = self.scale().max(0.1);
        let page = out.page;
        let reach = |p: &R::Press| {
            out.reach
                .iter()
                .any(|&i| out.hits.get(i).is_some_and(|hit| hit.press == *p))
        };
        let press = press.filter(reach);
        match self.frame.brought {
            Some((a, n, _)) if a == page && n == serial => {
                if let Some((_, _, false)) = self.frame.brought {
                    let top_in = rect.y >= view.y && rect.y < view.bottom();
                    if let (true, Some(press)) = (top_in, press) {
                        self.frame.pointer.focused = Some(press);
                        self.frame.pointer.left = None;
                        self.frame.brought = Some((page, serial, true));
                        self.frame.want();
                    }
                }
            }
            _ => {
                self.frame.brought = Some((page, serial, false));
                let by = rect.y - view.y;
                if by != 0 {
                    self.glide(id, by as f32 / f, room as f32 / f);
                }
            }
        }
    }

    /// `ViewOrder::Top` and `ViewOrder::Reveal` (04 §8.2): each order whose anchor the last frame
    /// drew moves the motion store. `Top` puts the region named at its top at once. `Reveal`
    /// glides the region the anchor's place is in (the innermost of the highest layer) until the
    /// place is at the view's top, or as far as the region goes, at once under Reduce motion. The
    /// next frame draws it moved. Where the same region has both, `Top` goes first and `Reveal`
    /// is worked from where the frame drew the place, so a guide opens at its section from the
    /// top. `Down` glides the region named a view down, less the strip kept in view. An order whose anchor the frame did not draw waits, one of the same anchor replaced
    /// by the later.
    fn carry_views(&mut self) {
        if self.frame.orders.is_empty() {
            return;
        }
        let Some(out) = self.frame.out.as_ref() else {
            return;
        };
        let f = self.scale().max(0.1);
        let now_ms = self.clock.now_ms;
        // Each move: the region, how far it scrolls (units) and where it goes (units), none for
        // the top.
        let mut moves: Vec<(ComponentId, f32, Option<f32>)> = Vec::new();
        let mut kept: Vec<ViewOrder> = Vec::new();
        for order in std::mem::take(&mut self.frame.orders) {
            let found = match order {
                ViewOrder::Top(anchor) => out
                    .regions
                    .iter()
                    .find(|r| r.id == anchor)
                    .map(|r| (r, None)),
                ViewOrder::Down(anchor) => out.regions.iter().find(|r| r.id == anchor).map(|r| {
                    let offset = self.motion.offset_of(&ComponentId(out.page, r.id));
                    let view = r.view.h as f32 / f;
                    (r, Some(offset + (view - SCROLL_VIEW_KEEP).max(1.0)))
                }),
                ViewOrder::Reveal(anchor) => out
                    .anchors
                    .iter()
                    .find(|(a, _)| *a == anchor)
                    .and_then(|(_, rect)| {
                        let top = out.regions.iter().map(|r| r.layer).max()?;
                        let holds = |r: &&faraday_atoms::Scrolled| {
                            let offset = self.motion.offset_of(&ComponentId(out.page, r.id)) * f;
                            let from = r.view.y - offset.round() as i32;
                            rect.x >= r.view.x
                                && rect.x < r.view.right()
                                && rect.y >= from
                                && rect.y < from + r.extent.h
                        };
                        let region = (0..=top).rev().find_map(|layer| {
                            out.regions.iter().filter(|r| r.layer == layer).find(holds)
                        })?;
                        let offset = self.motion.offset_of(&ComponentId(out.page, region.id));
                        let to = offset + (rect.y - region.view.y) as f32 / f;
                        Some((region, Some(to)))
                    }),
                ViewOrder::Focus(_) => {
                    kept.push(order);
                    continue;
                }
            };
            match found {
                Some((r, to)) => {
                    let max = (r.extent.h - r.view.h).max(0) as f32 / f;
                    moves.push((ComponentId(out.page, r.id), max, to));
                }
                None => {
                    kept.retain(|k| *k != order);
                    kept.push(order);
                }
            }
        }
        self.frame.orders = kept;
        for (id, max, to) in moves {
            self.sync_motion();
            match to {
                None => {
                    if self.motion.top_region(id, max, now_ms) {
                        self.frame.want_motion();
                    }
                }
                Some(to) => {
                    let by = to.clamp(0.0, max) - self.motion.offset_of(&id);
                    if by != 0.0 {
                        self.glide(id, by, max);
                    }
                }
            }
        }
    }

    /// A scroll the person makes ends a template's ask still gliding: the focus it would give
    /// is dropped.
    fn bring_given_up(&mut self) {
        if let Some((_, _, done)) = self.frame.brought.as_mut() {
            *done = true;
        }
    }

    /// The on-screen keyboard keeps the field it types into in view (04 §12.6.7, K20): when it
    /// rises, when the field drawn focused changes while it is up, and when that field grows or
    /// moves in its page (a line wraps), the region the field was drawn in scrolls only as far as
    /// brings the field, with the label drawn above it, within the region's view,
    /// `KEYBOARD_CLEAR` clear of the view's top and foot. Where the view is too short for the
    /// field and both clears, the clears give way; where it is too short for the field, the
    /// field's top shows. A scroll the person makes after moves nothing back, and with the
    /// keyboard put away nothing moves.
    fn osk_follow(&mut self) {
        let Some(out) = self.frame.out.as_ref() else {
            return;
        };
        let found = out.keyboard.as_ref().and_then(|(field, _)| {
            let at = out.focus_at.as_ref().filter(|at| at.press == *field)?;
            let regions = || {
                at.regions.iter().rev().filter_map(|(id, px)| {
                    out.regions
                        .iter()
                        .rev()
                        .find(|r| r.id == *id)
                        .map(|r| (r, *px))
                })
            };
            // The innermost region it was drawn in that scrolls down, else the outermost.
            let (region, px) = regions()
                .find(|(r, _)| r.extent.h > r.view.h)
                .or_else(|| regions().last())?;
            Some((
                (field.clone(), at.rect.y + px, at.rect.h),
                ComponentId(out.page, region.id),
                at.rect,
                // Where the keyboard stands over the page, the view ends at its top.
                out.keyboard_top.map_or(region.view, |top| {
                    let mut v = region.view;
                    v.h = v.h.min(top - v.y).max(0);
                    v
                }),
                (region.extent.h - region.view.h).max(0),
            ))
        });
        let Some((key, id, rect, view, room)) = found else {
            self.frame.followed = None;
            self.frame.follow_again = false;
            return;
        };
        // Where the field stands in its page, not on the screen: a scroll does not move it.
        // A field taller than its view is never whole in it: a press inside one moves nothing.
        let again = core::mem::take(&mut self.frame.follow_again) && rect.h <= view.h;
        if self.frame.followed.as_ref() == Some(&key) && !again {
            return;
        }
        self.frame.followed = Some(key);
        let f = self.scale().max(0.1);
        // Where the glide the page is on will leave the field: a field that changes on the way (a
        // word typed fast, its candidates one row fewer) is followed from there, not twice.
        let mut rect = rect;
        rect.y -= (self.motion.glide_left(&id) * f).round() as i32;
        let by = faraday_atoms::FocusAt::<R::Press>::follow_by(rect, view, f);
        if by != 0 {
            self.glide(id, by as f32 / f, room as f32 / f);
        }
    }

    /// §2.5, steps 1 to 7: build `View` and `Show`, call `R::frame`, finish, paint, send the
    /// laid facts, keep the frame. Returns the presses of the laid facts that changed, when
    /// `send` is set; the second frame of an event sends none (step 6).
    pub(crate) fn draw(&mut self, send: bool) -> Vec<R::Press> {
        // §5.3: the jobs' progress is read at each frame, so a job that reports none still shows.
        self.running = self.pool.running();
        #[cfg(test)]
        if self.frame.skip {
            self.frame.wanted = false;
            return Vec::new();
        }
        let Some(mode) = self.mode else {
            return Vec::new();
        };
        let started = self.started;
        let keeping = !matches!(self.phase, Phase::Locking | Phase::Ending);
        // Nothing but motion asked for it: no message was dispatched, the frame is the first
        // of its event and no job's progress is shown.
        let only_motion = send && self.queue.dispatched == 0 && self.running.is_empty();
        // A fade's step nothing else asked for blends the frames kept and draws nothing.
        let previewed = self
            .facts
            .window
            .preview
            .is_some_and(|p| p.chosen.is_some());
        if only_motion
            && keeping
            && self.frame.fade_only
            && !self.frame.draw_each_step
            && !previewed
        {
            let display = &self.facts.facts.display;
            let size = (display.width, display.height);
            if self.frame.step_kept(self.clock.now_ms, size) {
                return Vec::new();
            }
        }
        let Runtime {
            root,
            tops,
            facts,
            clock,
            running,
            readers,
            compute: _,
            motion,
            frame,
            memo,
            notes,
            ..
        } = &mut *self;
        let Some(lent_tops) = Tops::lend(tops) else {
            return Vec::new();
        };
        let fallback = shared::Settings::default();
        let settings: &shared::Settings = tops
            .settings
            .as_ref()
            .map_or(&fallback, |s| Borrow::<shared::Settings>::borrow(s));
        let readers: &shared::Empty = readers;
        let running: &[Running] = running;
        let lent = Lent {
            settings,
            session: tops
                .session
                .as_ref()
                .map_or(readers as &dyn session::Read, |s| s as &dyn session::Read),
            vaults: tops
                .vaults
                .as_ref()
                .map_or(readers as &dyn vaults::Read, |v| v as &dyn vaults::Read),
        };
        let scale = units(&facts.facts.display, settings.scale_pct);
        let view = frame_view(
            lent,
            &facts.facts,
            mode,
            clock,
            running,
            started,
            &facts.clock_read,
        );
        let show = show_of(memo, notes.up(clock.now_ms), notes.refused());
        let mut canvas = frame.canvas_for(&facts.facts.display, settings.scale_pct);
        // A kept frame shown over the frame drawn (a change of page, of sheets or of theme) and a
        // pane's glide run in bands of rows across the cores; the drawing itself is painted as
        // each call is made (05 §2.5 step 4).
        let bands = crate::bands::for_rows(frame.bands, canvas.height());
        canvas.set_bands(bands, crate::bands::paint, crate::bands::rows);
        // On the Pi the frame is recorded and painted in those bands as a call reads the pixels
        // and at its end (`bands::records`).
        canvas.record_calls(frame.records);
        #[cfg(feature = "test-support")]
        {
            canvas.leave_unpainted(frame.unpainted);
            canvas.record_calls(frame.records || frame.unpainted);
        }
        // The kit's `Theme` is mapped from `Settings::appearance` (04 §12.2).
        let theme = theme_of(&settings.appearance);
        // The press under the pointer and the press a button or a finger is down on, from the
        // frame seen: what a control asks to draw its hovered and pressed state (04 §7.1).
        let under = frame.pointer.at.and_then(|at| frame.hit_at(at));
        frame.pointer.pressed = frame.down.clone();
        // Content that moves under a pointer at rest is hovered once it rests: a frame only
        // motion asked for draws none, so that its rows stand for the next one.
        let moving = only_motion && frame.motion_only;
        frame.pointer.hovered = if frame.pointer.down || moving {
            None
        } else {
            under
        };
        let size =
            usize::from(facts.facts.display.width) * usize::from(facts.facts.display.height) * 4;
        let lent_frosts: Vec<KeptFrost<'_>> = frame
            .frosts
            .iter()
            .filter(|k| k.pixels.expose().len() == size && k.theme == theme)
            .map(|k| KeptFrost {
                sheet: k.sheet,
                page: k.page,
                pixels: k.pixels.expose().as_slice(),
            })
            .collect();
        let may_move = frame.may_move(only_motion);
        let lent_rows: Vec<KeptRows<'_>> = frame
            .rows
            .iter()
            .filter(|k| {
                may_move
                    && k.display == size
                    && k.scale == scale
                    && k.theme == theme
                    && k.pixels.expose().len() == len_of(k.view)
            })
            .map(|k| KeptRows {
                page: k.page,
                region: k.region,
                view: k.view,
                px: k.px,
                rows: k.pixels.expose().as_slice(),
            })
            .collect();
        let spare_rows: Vec<Vec<u8>> = frame
            .spare_rows
            .iter_mut()
            .map(|s| std::mem::take(s.expose_mut()))
            .collect();
        frame.spare_rows.clear();
        frame.lent_room.clear();
        frame
            .lent_room
            .extend(spare_rows.iter().map(|r| r.as_ptr().addr()));
        let mut ui = Ui::new(&mut canvas, theme, scale, motion, &frame.pointer, frame.ink);
        ui.set_kept(&lent_frosts);
        ui.set_rows(&lent_rows);
        ui.set_spare_rows(spare_rows);
        ui.set_now_ms(clock.now_ms);
        ui.set_typing(frame.typing);
        ui.set_tip(frame.tips.model());
        let still = settings.appearance.motion == settings::Motion::Off;
        ui.set_reduce_motion(still);
        // The caret blinks from the last key or press, steady under Reduce motion (MOTION §3.8).
        let caret_on = faraday_atoms::ui::caret_on(clock.now_ms, frame.caret_from);
        ui.caret_on = still || caret_on;
        // The text size first: the window's class counts it (`docs/TEXT-SIZE.md` §4).
        ui.set_text_size(text_of(settings.appearance.text));
        ui.size_class();
        root.frame(&lent_tops, &view, &show, &mut ui);
        let mut out = ui.finish();
        // The anchors this frame drew move what shows: a tooltip whose control is gone goes.
        let tip_gone = frame.tips.set_anchors(std::mem::take(&mut out.tips));
        // What slid in stays under its entry; what was not drawn begins again when it opens.
        motion.keep_slides(&out.slides);
        canvas.record_calls(false);
        frame.frames_drawn += 1;
        // Whether the root drew a frame at rest, before a fade says it moves, with nothing
        // hovered or pressed: a frame only motion asks for draws neither, so a fade's step that
        // draws nothing may stand for it.
        let at_rest = out.pace == Pace::Rest
            && frame.pointer.hovered.is_none()
            && frame.pointer.pressed.is_none();
        drop(lent_frosts);
        drop(lent_rows);
        if tip_gone {
            frame.want();
        }
        frame.caret_blinks = (out.caret && !still).then_some(caret_on);
        frame.step_fade(&mut out, &canvas, clock.now_ms, (still, keeping), size);
        let page_motion = motion_of(&settings.appearance);
        frame.page_turn(
            &mut out,
            &canvas,
            clock.now_ms,
            (page_motion, keeping),
            size,
        );
        frame.theme_fade(&out, (clock.now_ms, theme), (still, keeping), size);
        frame.show_fades(&mut out, &mut canvas, (clock.now_ms, theme), at_rest);
        frame.keep_frosts(&mut out, (clock.now_ms, theme), keeping, size);
        frame.keep_rows(&mut out, (clock.now_ms, scale, theme), keeping, size);
        frame.slid(&out);
        frame.last_hot = frame.pointer.hovered.is_some() || frame.pointer.pressed.is_some();
        // A preview of another size: the app's frame stands placed in the window and the host is
        // drawn round it, in the window's pixels (`docs/DESKTOP-HOST.md` §10.2).
        let mut window_canvas = None;
        if previewed {
            let win = facts.window;
            let f_window = units(&win, settings.scale_pct);
            let placed = crate::host::Placed::of(
                (i32::from(win.width), i32::from(win.height)),
                (canvas.width(), canvas.height()),
                f_window,
                scale,
            );
            let mut wc = frame.host_canvas_for(&win, settings.scale_pct);
            let host_pointer = Pointer {
                at: frame.window_at,
                down: frame.pointer.down,
                focused: frame.pointer.focused.clone(),
                hovered: frame.pointer.hovered.clone(),
                pressed: frame.pointer.pressed.clone(),
                left: None,
            };
            let host_out = {
                let mut hui = Ui::new(&mut wc, theme, f_window, motion, &host_pointer, frame.ink);
                hui.set_now_ms(clock.now_ms);
                hui.set_reduce_motion(still);
                hui.set_text_size(text_of(settings.appearance.text));
                hui.size_class();
                hui.host_space();
                let at = placed.at;
                hui.c
                    .place_scaled((at.x, at.y, at.w, at.h), &canvas.pixels());
                // The host stands over everything the app drew, as the strip does in the window.
                hui.layer = u8::try_from(out.sheets.len()).unwrap_or(u8::MAX);
                root.host(&lent_tops, &view, &show, &mut hui, placed.told());
                hui.finish()
            };
            let (seen, zone) = placed.merge(&mut out, host_out);
            frame.placed = Some(placed);
            frame.zone = zone;
            frame.seen_hits = Some(seen);
            // What moved in the app's rows is not what moved in the window.
            frame.since = Since::Whole;
            window_canvas = Some(wc);
        } else {
            frame.placed = None;
            frame.zone.clear();
            frame.seen_hits = None;
            frame.host_canvas = None;
        }
        // The content came to rest under the pointer: the next frame shows what it is over.
        let settled = moving && out.pace == Pace::Rest && frame.pointer.at.is_some();

        let mut pending = Vec::new();
        // A fact of an anchor this frame did not draw is forgotten: a page drawn again (Tools
        // after Home) reports where it stands afresh (V17).
        if send {
            frame
                .sent
                .retain(|(a, _)| out.laid.iter().any(|(b, _, _)| a == b));
        }
        for (anchor, laid, press) in &out.laid {
            let sent = frame.sent.iter().position(|(a, _)| a == anchor);
            if sent.is_some_and(|i| frame.sent[i].1 == *laid) {
                continue;
            }
            pending.push(press.clone());
            if send {
                match sent {
                    Some(i) => frame.sent[i].1 = *laid,
                    None => frame.sent.push((*anchor, *laid)),
                }
            }
        }
        debug_assert!(send || pending.is_empty(), "layout settles in one frame");
        // A frame that reports a changed fact is drawn again once the app has it, and the page
        // under a sheet with it: its frost is not kept, nor the one it was drawn over.
        if !pending.is_empty() {
            for kept in &mut frame.frosts {
                kept.wipe();
            }
            frame.frosts.clear();
        }
        notes.refused_still_shown(&out);
        // Whether a step flow is on screen, as the flow template marked the frame: the idle
        // power-off reads it (05 §1.1).
        facts.facts.flow_shown = out.step.is_some();
        // A sheet closed since the last frame opens at its top the next time: what its
        // regions were scrolled to goes with it.
        if let Some(last) = frame.out.as_ref() {
            for region in &last.regions {
                let sheet = usize::from(region.layer)
                    .checked_sub(1)
                    .and_then(|i| last.sheets.get(i));
                if sheet.is_some_and(|sheet| !out.sheets.contains(sheet)) {
                    motion.remove(&ComponentId(last.page, region.id));
                }
            }
        }
        frame.out = Some(out);
        let gone_on = frame.ring_goes_on();
        if frame.carry_focus() {
            frame.want();
        }
        frame.finish_hold();
        frame.wanted = false;
        frame.motion_only = false;
        frame.hover_only = false;
        frame.fade_only = false;
        // The keyboard rises, goes or changes kind with the focus on a typed field: one more
        // frame shows it.
        let typing = frame.typing_now();
        if typing != frame.typing {
            frame.typing = typing;
            frame.want();
        }
        if settled || gone_on {
            frame.want();
        }
        frame.number += 1;
        frame.fresh = true;
        frame.painted_in = canvas.painted_in_bands().max(1);
        if let Some(wc) = window_canvas {
            let win = &facts.window;
            frame.paint(win.width, win.height, wc.pixels().rgba);
            frame.host_canvas = Some(wc);
        } else {
            let display = &facts.facts.display;
            frame.paint(display.width, display.height, canvas.pixels().rgba);
        }
        frame.canvas = Some(canvas);
        self.memo_frame_end();
        if send { pending } else { Vec::new() }
    }

    /// A press of the last frame becomes its top state's message; a hiding press (`Pressed::hides`)
    /// is recorded as `Mark::Hides` for the event (04 §11.1, 05 §9). A refusal kept from the press
    /// before goes (04 §12.6.2).
    fn pressed(&mut self, press: R::Press) {
        self.note_press(&press);
        let to = R::press(press);
        self.before_press(&to);
        self.queue.push(Item::Msg(to));
    }

    /// What the root sends before a press's own message.
    fn before_press(&mut self, to: &Addr<R>) {
        let first = Tops::lend(&self.tops).and_then(|tops| self.root.before_press(&tops, to));
        if let Some(first) = first {
            self.queue.push(Item::Msg(first));
        }
    }

    /// A control of the last frame pressed: its press, and after it the one the on-screen
    /// keyboard put behind that key (Shift going off after a letter).
    fn pressed_control(&mut self, press: R::Press) {
        let then = self.frame.out.as_ref().and_then(|out| {
            let (_, then) = out.keyboard_follows.iter().find(|(key, _)| *key == press)?;
            Some(then.clone())
        });
        self.pressed(press);
        if let Some(then) = then {
            self.pressed(then);
        }
    }

    /// The press of a hold held to its end, sent as any press is, and handled with the person's
    /// completed hold lent (`Ctx::hold`, 05 R21a).
    fn pressed_held(&mut self, press: R::Press) {
        self.note_press(&press);
        let to = R::press(press);
        self.before_press(&to);
        self.queue.push(Item::Held(to));
    }

    fn note_press(&mut self, press: &R::Press) {
        // Any press reaches a field again: the one Escape left is typed in once more, and is drawn
        // so though its page, which kept its focus, has nothing new to draw.
        if self.frame.pointer.left.take().is_some() {
            self.frame.want();
        }
        if faraday_atoms::Pressed::hides(press) {
            self.marks.push(Mark::Hides);
        }
        if self.notes.clear_refused() {
            self.frame.want();
        }
    }

    /// The pointer moved with no button down: the area that takes its moves is told where, and once
    /// that it left. No note is cleared, as a move presses nothing.
    fn moved(&mut self, at: Option<Point>) {
        let Some(out) = self.frame.out.as_ref().filter(|_| !self.frame.pointer.down) else {
            return;
        };
        let over = at.and_then(|p| out.move_over((p.x, p.y)));
        let was = std::mem::replace(&mut self.frame.moving_over, over.is_some());
        let sent = match over {
            Some(press) => Some(press),
            None if was => out.move_off(),
            None => None,
        };
        if let Some(press) = sent {
            self.queue.push(Item::Msg(R::press(press)));
        }
    }

    /// A touch: the press goes down on the hit under it, and is sent when the contact lifts on
    /// the same hit (R9: against the last frame handed out, the one the person saw). A contact
    /// that moves past the slop is a pan of the region it went down in and presses nothing.
    fn touch(&mut self, at: Point, phase: TouchPhase) {
        self.frame.pointer.at = Some(at);
        match phase {
            TouchPhase::Down => {
                if self.frame.tips.press_down((at.x, at.y), self.clock.now_ms) {
                    self.frame.want();
                }
                self.frame.pointer.down = true;
                self.frame.down = self.frame.hit_at(at);
                self.frame.hold_sent = false;
                self.frame.hold_full = false;
                self.frame.touch_from = Some(at);
                // A press in the strip along a region's right edge takes its scrollbar.
                if self.hold_bar(at) {
                    self.frame.touch_from = None;
                    self.frame.down = None;
                    self.frame.want();
                    return;
                }
                // A touch stops a coast where it is.
                if let Some((id, _, _)) = self.region_at(at, 0.0)
                    && self.motion.stop_coast(id)
                {
                    self.frame.touch_from = None;
                    self.frame.down = None;
                }
                // A frame shows the press down: a hold begins to fill.
                self.frame.want();
            }
            TouchPhase::Move => {
                if !self.frame.pointer.down {
                    return;
                }
                if self.frame.bar.is_some() {
                    self.drag_bar(at);
                    return;
                }
                if let Some(from) = self.frame.touch_from {
                    let slop = SLOP_UNITS * self.scale();
                    let (dx, dy) = ((at.x - from.x) as f32, (at.y - from.y) as f32);
                    if dx.hypot(dy) < slop {
                        return;
                    }
                    // A drag, not a press: the region it went down in follows the finger.
                    self.frame.touch_from = None;
                    self.frame.tips.press_moved((at.x, at.y), true);
                    let down = self.frame.down.take();
                    self.frame.hold_sent = false;
                    self.frame.hold_full = false;
                    self.frame.hold_ready = None;
                    self.frame.pan = None;
                    self.frame.drag_last = Some(from);
                    self.frame.want();
                    // A drag that went down on a field whose owner keeps the caret selects: the
                    // caret goes where it began and the drag extends from there.
                    let start = down.and_then(|down| {
                        let place =
                            self.frame
                                .out
                                .as_ref()?
                                .place_at(&down, (from.x, from.y), false)?;
                        Some((down, place))
                    });
                    if let Some((down, place)) = start {
                        self.frame.pointer.focused = None;
                        self.frame.placed_last = None;
                        self.frame.drag_field = Some(down.clone());
                        self.pressed(down);
                        self.pressed(place);
                    }
                }
                if let Some(last) = self.frame.drag_last {
                    self.frame.drag_last = Some(at);
                    if let Some(field) = self.frame.drag_field.clone() {
                        let to = self
                            .frame
                            .out
                            .as_ref()
                            .and_then(|out| out.drag_at(&field, (at.x, at.y)));
                        if let Some(to) = to {
                            self.pressed(to);
                        }
                    } else {
                        self.pan(last, (last.y - at.y) as f32);
                        self.pan_across(last, (last.x - at.x) as f32);
                    }
                }
            }
            TouchPhase::Up => {
                self.frame.tips.press_up();
                if self.frame.bar.take().is_some() {
                    self.frame.pointer.down = false;
                    self.frame.want();
                    return;
                }
                self.frame.pointer.down = false;
                self.frame.hold_sent = false;
                self.frame.hold_full = false;
                self.frame.hold_ready = None;
                self.frame.touch_from = None;
                self.frame.want();
                if self.frame.drag_last.take().is_some() {
                    if self.frame.drag_field.take().is_none() {
                        self.release_pan();
                    }
                    self.frame.down = None;
                    return;
                }
                let down = self.frame.down.take();
                if let (Some(down), Some(up)) = (down, self.frame.hit_at(at))
                    && down == up
                    && !self.frame.is_hold(&up)
                {
                    // A field touched is the one typing goes to: the focus ring left on another
                    // field by Tab would take the keys back to that one (04 §12.6.7).
                    let field = self
                        .frame
                        .out
                        .as_ref()
                        .is_some_and(|out| out.keyed.iter().any(|k| k.press == up));
                    if field {
                        self.frame.pointer.focused = None;
                    }
                    // A key of the on-screen keyboard types into the field it was filled for:
                    // where the page has not drawn that field focused (the ring moved to it), the
                    // field's own press goes first, as for a key typed on the real keyboard. The
                    // ring stays where it is, unless the key takes the page on (`ring_goes_on`).
                    // With a stick in, a key of the on-screen keyboard raised for a field
                    // declared secret types nothing: the tap is dropped (SECURITY-MODEL).
                    let stick_in = self.facts.facts.stick_in();
                    let refused = self.frame.out.as_ref().is_some_and(|out| {
                        out.keyboard.as_ref().is_some_and(|(to, keys)| {
                            stick_in
                                && out.secret_typed.contains(to)
                                && out
                                    .hits
                                    .get(keys.clone())
                                    .is_some_and(|hits| hits.iter().any(|h| h.press == up))
                        })
                    });
                    if refused {
                        return;
                    }
                    let to = self.frame.out.as_ref().and_then(|out| {
                        let (to, keys) = out.keyboard.as_ref()?;
                        let on_key = out.hits.get(keys.clone())?.iter().any(|h| h.press == up);
                        on_key.then(|| (to.clone(), out.drawn_focus.as_ref() != Some(to)))
                    });
                    if let Some((to, unfocused)) = to {
                        self.frame.typed_in = Some(to.clone());
                        if unfocused {
                            self.pressed(to);
                        }
                    }
                    // A press on a field whose owner keeps the caret puts it between the two
                    // characters nearest where it landed, from the edges the last frame drew
                    // (TEXT-CURSOR): the field's own press first, so typing goes there. A second
                    // press on the same field soon after is a double press; a third starts again.
                    let now = self.clock.now_ms;
                    let double = self.frame.placed_last.take().is_some_and(|(last, then)| {
                        last == up && now.saturating_sub(then) <= DOUBLE_PRESS_MS
                    });
                    let place =
                        self.frame
                            .out
                            .as_ref()
                            .and_then(|out| match self.frame.shift && !double {
                                true => out.drag_at(&up, (at.x, at.y)),
                                false => out.place_at(&up, (at.x, at.y), double),
                            });
                    // With Shift held in the field typed into, the selection grows from its caret,
                    // which the field's own press might move.
                    let grows = self.frame.shift
                        && place.is_some()
                        && self.frame.typing_field().is_some_and(|k| k.press == up);
                    if place.is_some() && !double {
                        self.frame.placed_last = Some((up.clone(), now));
                    }
                    self.mark_place(&up);
                    if !grows {
                        self.pressed_control(up);
                    }
                    if let Some(place) = place {
                        self.frame.follow_again = true;
                        self.pressed(place);
                    }
                }
            }
        }
    }

    /// Whether the control a key would press is one the last frame still offers: a sheet raised
    /// over the page takes the controls beneath it out of `reach`, and the focus on one of them
    /// is dropped, not pressed.
    fn focus_reachable(&mut self) -> Option<R::Press> {
        let focused = self.frame.pointer.focused.clone()?;
        let reachable = self.frame.out.as_ref().is_some_and(|out| {
            out.reach
                .iter()
                .any(|&i| out.hits.get(i).is_some_and(|hit| hit.press == focused))
        });
        if reachable {
            Some(focused)
        } else {
            self.frame.pointer.focused = None;
            self.frame.want();
            None
        }
    }

    /// Tab and Back-tab move the focus along the last frame's `reach` order and Enter presses
    /// the focused control, if the last frame still offers it; any other key is the root's
    /// (§2.2), and so is Enter with no control to press. Tab and Back-tab go to the root first, and
    /// the focus moves only if the root takes nothing (`root_takes` says whether it did).
    fn key(&mut self, key: Key) {
        // The one route to the focused field of the top layer (04 §12.6.7): a key the field
        // takes goes through its declared press, from the real keyboard here and from the
        // on-screen one by its own hits.
        if self.field_takes(key) {
            return;
        }
        // A line with no route of its own that the focus ring is on, declared secret, takes no
        // key with a stick in either: the key that would edit it is dropped, not sent to the root.
        if self.facts.facts.stick_in()
            && matches!(
                key,
                Key::Char(_) | Key::Backspace | Key::Delete | Key::Paste | Key::SelectAll
            )
            && self.frame.ring().is_some_and(|ring| {
                self.frame
                    .out
                    .as_ref()
                    .is_some_and(|out| out.secret_typed.contains(ring))
            })
        {
            return;
        }
        match key {
            Key::Escape if self.frame.tips.dismiss() => self.frame.want(),
            Key::Escape if self.leave_field() => {}
            Key::Tab | Key::BackTab => {
                // The root first (a page's own fields, a sheet that takes the next input); the
                // focus moves only where it takes nothing.
                if !self.root_takes(&Input::Key(key)) {
                    self.move_focus(key == Key::BackTab);
                }
            }
            Key::Enter | Key::Char(' ') => match self.focus_reachable() {
                // No key sets off a hold (04 V31): it is pressed only by holding it to its end,
                // so Enter or Space on one that has the focus sends nothing.
                Some(press) if self.frame.is_hold(&press) => {}
                // Enter, or Space on a control that is not a typed line, presses it (§12.6.7
                // step 2); Space on a line with no route is its page's, through the root.
                Some(press) if key == Key::Enter || !self.is_typed(&press) => {
                    self.pressed_control(press);
                }
                _ => self.root_input(&Input::Key(key)),
            },
            Key::Left | Key::Right => {
                // A focused typed line took these above (its caret moves); one with no route of
                // its own leaves them to the page; else the region the focus is in pans across.
                if self.focused_unrouted() || !self.key_pan(key) {
                    self.root_input(&Input::Key(key));
                }
            }
            Key::Up | Key::Down if self.frame.out.as_ref().is_some_and(|out| out.menu) => {
                // Over an open menu they move the keyboard between its items, the one it is on
                // tinted and ringed, and wrap round (04 §12.6.7).
                self.move_focus(key == Key::Up);
            }
            Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::Home | Key::End => {
                // A focused typed line with no route takes these first: they move its caret. A
                // routed one took what it takes above; a line of its own leaves them to the page.
                if self.focused_unrouted() || !self.key_scroll(key) {
                    self.root_input(&Input::Key(key));
                }
            }
            _ => self.root_input(&Input::Key(key)),
        }
    }

    /// Sends `key` to the field typing goes to through its route (`typing_field`), if it takes
    /// the key. Enter and Space with the focus ring on a control that is not a field are that
    /// control's (§12.6.7 step 2); Up and Down are only a field's of several lines; Tab only a
    /// field's that takes it now (a word to finish); Escape is never sent to a field's route: the
    /// runtime leaves the field itself (`leave_field`). Where the ring is on a field the page has
    /// not drawn focused, the field's own press goes first, so the keys follow the ring.
    pub(crate) fn field_takes(&mut self, key: Key) -> bool {
        let Some(field) = self.frame.typing_field().cloned() else {
            return false;
        };
        let takes = match key {
            Key::Char(_)
            | Key::Backspace
            | Key::Delete
            | Key::Left
            | Key::Right
            | Key::Home
            | Key::End
            | Key::SelectAll
            | Key::Paste => true,
            Key::Up | Key::Down => field.lines,
            Key::Tab => field.keys.takes_tab(),
            Key::Enter => true,
            _ => false,
        };
        let control = self.frame.ring().is_some_and(|f| *f != field.press);
        if !takes || (control && matches!(key, Key::Enter | Key::Char(' '))) {
            return false;
        }
        // With a stick in, a field declared secret takes no key: the key is dropped here, the
        // one route every field's keys go by, whatever the page behind it does (SECURITY-MODEL,
        // "A stick plugged in while a vault is open"). Tab still walks the focus.
        if field.keys.secret() && self.facts.facts.stick_in() {
            return key != Key::Tab;
        }
        // Up, Down and, with Shift held, every key that moves the caret go by where the last frame
        // drew the characters, which no field knows: they are the press that puts it there.
        let out = self.frame.out.as_ref();
        let grow = self.frame.shift;
        let step = match key {
            Key::Up => Some(Step::Up),
            Key::Down => Some(Step::Down),
            Key::Left if grow => Some(Step::Left),
            Key::Right if grow => Some(Step::Right),
            Key::Home if grow => Some(Step::Home),
            Key::End if grow => Some(Step::End),
            _ => None,
        };
        let placed = step
            .zip(out)
            .and_then(|(step, out)| out.step_at(&field.press, step, grow));
        // On the first line and the last, Up and Down go on, to scroll.
        let kept = |out: &FrameOut<R::Press>| out.placing.iter().any(|f| f.action == field.press);
        if placed.is_none() && matches!(key, Key::Up | Key::Down) && out.is_some_and(kept) {
            return false;
        }
        let Some(press) = placed.or_else(|| {
            field.keys.press(port::event::Typed {
                key,
                by: port::event::KeyBy::Hardware,
            })
        }) else {
            return false;
        };
        self.frame.typed_in = Some(field.press.clone());
        let out = self.frame.out.as_ref();
        if out.is_some_and(|out| out.drawn_focus.as_ref() != Some(&field.press)) {
            self.pressed(field.press);
        }
        self.pressed(press);
        true
    }

    /// A key let go is the root's.
    fn key_up(&mut self, key: Key) {
        self.root_input(&Input::KeyUp(key));
    }

    fn move_focus(&mut self, back: bool) {
        let Some(out) = self.frame.out.as_ref() else {
            return;
        };
        // A hold is not in the Tab order (04 V31): it is pressed only by holding it. A control
        // drawn twice (the one eye of two passphrase boxes) is in it once, where it comes first:
        // the ring is kept by its press, so from the second the walk would go back to the first
        // and never past it.
        let mut reach: Vec<usize> = Vec::with_capacity(out.reach.len());
        for &i in &out.reach {
            let skip = out.hits.get(i).is_some_and(|hit| {
                let before = |&j: &usize| out.hits.get(j).is_some_and(|h| h.press == hit.press);
                out.holds.contains(&hit.press) || reach.iter().any(before)
            });
            if !skip {
                reach.push(i);
            }
        }
        let count = reach.len();
        if count == 0 {
            return;
        }
        // The walk goes on from the ring's control, or from the field drawn focused where the
        // ring is on nothing the frame still offers.
        let from = self.frame.ring().or(out.drawn_focus.as_ref());
        let at = from.and_then(|focused| {
            reach
                .iter()
                .position(|&i| out.hits.get(i).is_some_and(|hit| hit.press == *focused))
        });
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(i), false) => (i + 1) % count,
            (Some(i), true) => (i + count - 1) % count,
        };
        let focus = reach
            .get(next)
            .and_then(|&i| out.hits.get(i))
            .map(|hit| hit.press.clone());
        // The keyboard resting on a control brings its tooltip up, as the pointer does.
        self.frame.tips.focus(focus.clone(), self.clock.now_ms);
        self.frame.pointer.focused = focus;
        self.frame.pointer.left = None;
        self.frame.want();
    }

    /// Escape in a field (04 §12.6.7, step 1): with no sheet, dialog or menu up to close first,
    /// the field typing goes to is left. Its page keeps what it holds (the words typed, the
    /// passphrase) and its focus; the field is drawn unfocused and takes no key, and the
    /// on-screen keyboard goes down, until a press or Tab reaches it again. The next Escape finds
    /// no field and is the page's way back. Whether a field was left.
    fn leave_field(&mut self) -> bool {
        if self
            .frame
            .out
            .as_ref()
            .is_none_or(|out| out.close.is_some())
        {
            return false;
        }
        let Some(field) = self.frame.typing_field().map(|k| k.press.clone()) else {
            return false;
        };
        self.frame.pointer.focused = None;
        self.frame.pointer.left = Some(field);
        self.frame.want();
        true
    }

    /// Input the last frame did not take is `Root::input`'s. Back, and Escape where `leave_field`
    /// found no field to leave, go first to the top layer's way out, the close press its sheet, dialog or menu recorded (04 §12.6.5, V29): the
    /// layer closes and the page under it stays. A layer that is held (`Close::Held`) takes them
    /// and does nothing; with no layer up they press the page's way back where the frame drew one
    /// (`Ui::back`), and are the root's back where it drew none. The mouse's forward button presses
    /// the frame's forward where it drew one (`Ui::forward`).
    fn root_input(&mut self, input: &Input) {
        if matches!(input, Input::Back | Input::Key(Key::Escape)) {
            let close = self.frame.out.as_ref().and_then(|out| out.close.clone());
            match close {
                // `pressed` lets a refusal kept go (04 §12.6.2).
                Some(faraday_atoms::Close::Press(press)) => {
                    self.pressed(press);
                    return;
                }
                Some(faraday_atoms::Close::Held) => {
                    if self.notes.clear_refused() {
                        self.frame.want();
                    }
                    return;
                }
                // With no layer up, the page's own way back drawn in the top app bar takes them
                // (DESIGN §4.1, the way back): the bar's chevron is the one press they make.
                None => {
                    let back = self.frame.out.as_ref().and_then(|out| out.back.clone());
                    if let Some((press, _)) = back {
                        self.pressed(press);
                        return;
                    }
                    // Else Back and Escape become the root's back: a refusal kept goes with them.
                    if self.notes.clear_refused() {
                        self.frame.want();
                    }
                }
            }
        }
        // The mouse's forward button, with no layer up, opens again the step a step flow's Back
        // left where the frame drew one (`Ui::forward`); else it is the root's forward.
        if matches!(input, Input::Forward) {
            let forward = self
                .frame
                .out
                .as_ref()
                .filter(|out| out.close.is_none())
                .and_then(|out| out.forward.clone());
            if let Some(press) = forward {
                self.pressed(press);
                return;
            }
        }
        self.root_takes(input);
    }

    /// `Root::follows`: what the root asks to keep the app in step with the window and the page
    /// as they stand after an event's messages, queued before the frame is drawn. True when it
    /// queued any.
    pub(crate) fn follow_root(&mut self) -> bool {
        if matches!(self.phase, Phase::Locking | Phase::Ending) {
            return false;
        }
        let Some(mode) = self.mode else {
            return false;
        };
        let started = self.started;
        let Runtime {
            root,
            tops,
            facts,
            clock,
            running,
            readers,
            ..
        } = &*self;
        let Some(lent_tops) = Tops::lend(tops) else {
            return false;
        };
        let fallback = shared::Settings::default();
        let settings: &shared::Settings = tops
            .settings
            .as_ref()
            .map_or(&fallback, |s| Borrow::<shared::Settings>::borrow(s));
        let readers: &shared::Empty = readers;
        let running: &[Running] = running;
        let lent = Lent {
            settings,
            session: tops
                .session
                .as_ref()
                .map_or(readers as &dyn session::Read, |s| s as &dyn session::Read),
            vaults: tops
                .vaults
                .as_ref()
                .map_or(readers as &dyn vaults::Read, |v| v as &dyn vaults::Read),
        };
        let view = build_view(lent, &facts.facts, mode, clock, running, started);
        let asked = root.follows(&lent_tops, &view);
        let any = !asked.is_empty();
        for addr in asked {
            self.queue.push(Item::Msg(addr));
        }
        any
    }

    /// `Root::input`, and whether the root took it: it gave a message to send.
    fn root_takes(&mut self, input: &Input) -> bool {
        // A failed self-test leaves only Power off (06 §7), which is a drawn control the focus
        // ring and the touch reach: the root takes no key, so no page behind it moves or types.
        if matches!(
            self.facts.facts.selftest,
            faraday_kernel::SelfTest::Failed(_)
        ) {
            return false;
        }
        let Some(tops) = Tops::lend(&self.tops) else {
            return false;
        };
        let Some(addr) = self.root.input(&tops, input) else {
            return false;
        };
        self.queue.push(Item::Msg(addr));
        true
    }

    /// §2.2: what an `Input` becomes. Every `Input` is dropped while the scope is locking or
    /// ending.
    pub(crate) fn input(&mut self, input: Input) {
        if matches!(self.phase, Phase::Locking | Phase::Ending) {
            return;
        }
        self.clock.last_input_ms = self.clock.now_ms;
        // Every key, whoever takes it (the frame's focus, scroll or pan, the root): a wait for a
        // quiet keyboard reads the one before the key it handles (06 §7, F202).
        if matches!(input, Input::Key(_)) {
            self.clock.prev_key_ms = self.last_key_ms;
            self.last_key_ms = self.clock.now_ms;
        }
        if matches!(
            input,
            Input::Key(_)
                | Input::Touch {
                    phase: TouchPhase::Down,
                    ..
                }
        ) {
            self.frame.caret_from = self.clock.now_ms;
        }
        let input = self.carried(input);
        match input {
            Input::Touch { at, phase } => self.touch(at, phase),
            Input::Hover(at) => {
                // The bar shows in full while the pointer is over its edge: a frame when it
                // comes or goes.
                let before = self
                    .frame
                    .pointer
                    .at
                    .is_some_and(|p| self.bar_strip_at(p).is_some());
                self.frame.pointer.at = at;
                self.moved(at);
                if before != at.is_some_and(|p| self.bar_strip_at(p).is_some()) {
                    self.frame.want();
                }
                // The pointer resting on a control brings its tooltip up after the delay; a
                // button down hovers nothing.
                if !self.frame.pointer.down
                    && self
                        .frame
                        .tips
                        .hover(at.map(|p| (p.x, p.y)), self.clock.now_ms)
                {
                    self.frame.want();
                }
                // A control shows it is under the pointer: a frame when the pointer comes over
                // another control or off the one drawn hovered, none while it moves within one
                // (04 §7.1). A button or a finger down hovers nothing.
                if !self.frame.pointer.down
                    && at.and_then(|p| self.frame.hit_at(p)) != self.frame.pointer.hovered
                {
                    self.frame.want_hover();
                }
            }
            // The motion store moves against the last frame's regions (04 §8.1): no message.
            Input::Scroll { at, dx, dy } => {
                if dy != 0 {
                    self.bring_given_up();
                    self.pan(at, f32::from(dy));
                }
                self.pan_across(at, f32::from(dx));
            }
            Input::Wheel { at, dx, dy } => {
                if dy != 0 {
                    self.bring_given_up();
                    self.scroll(
                        at,
                        f32::from(dy) / WHEEL_NOTCH_PX * WHEEL_NOTCH_UNITS * self.scale(),
                    );
                }
                self.pan_across(
                    at,
                    f32::from(dx) / WHEEL_NOTCH_PX * WHEEL_NOTCH_UNITS * self.scale(),
                );
            }
            Input::ScrollEnd { .. } => self.release_pan(),
            Input::Key(key) => self.key(key),
            Input::KeyUp(key) => self.key_up(key),
            Input::Shift { held } => {
                self.frame.shift = held;
                self.root_input(&Input::Shift { held });
            }
            other => self.root_input(&other),
        }
    }

    /// A pointer's input in the plane the frame was drawn in: while a preview is shown, a point
    /// of the window is in the host's where one of its presses or regions holds it, else in the
    /// app's frame (`docs/DESKTOP-HOST.md` §10.2); a press begun in the frame follows the pointer
    /// to the frame's edge.
    fn carried(&mut self, input: Input) -> Input {
        let (at, phase) = match &input {
            Input::Touch { at, phase } => (Some(*at), Some(*phase)),
            Input::Hover(at) => (*at, None),
            Input::Scroll { at, .. } | Input::Wheel { at, .. } | Input::ScrollEnd { at } => {
                (Some(*at), None)
            }
            _ => return input,
        };
        self.frame.window_at = at;
        let (Some(placed), Some(at)) = (self.frame.placed, at) else {
            return input;
        };
        let held = match phase {
            Some(TouchPhase::Move | TouchPhase::Up) if self.frame.pointer.down => {
                self.frame.held_plane
            }
            _ => None,
        };
        let (to, plane) = placed.carry(at, &self.frame.zone, held);
        match phase {
            Some(TouchPhase::Down) => self.frame.held_plane = Some(plane),
            Some(TouchPhase::Up) => self.frame.held_plane = None,
            _ => {}
        }
        match input {
            Input::Touch { phase, .. } => Input::Touch { at: to, phase },
            Input::Hover(_) => Input::Hover(Some(to)),
            Input::Scroll { dx, dy, .. } => Input::Scroll { at: to, dx, dy },
            Input::Wheel { dx, dy, .. } => Input::Wheel { at: to, dx, dy },
            Input::ScrollEnd { .. } => Input::ScrollEnd { at: to },
            other => other,
        }
    }

    /// Pixels per design unit: the display's density times the person's Display scale, as the
    /// frame is drawn.
    fn scale(&self) -> f32 {
        let pct = self
            .tops
            .settings
            .as_ref()
            .map_or(100, |s| Borrow::<shared::Settings>::borrow(s).scale_pct);
        units(&self.facts.facts.display, pct)
    }

    /// The region of the top layer under `at` that takes a move toward `toward` (down is
    /// positive, 0 for no direction): its entry, how far it scrolls and how tall it is seen, in
    /// units. A region is reported once it is drawn, so one inside another comes first: the
    /// innermost that can still move that way takes the wheel and the fingers, and one at its end
    /// passes them to the region outside it. Where none can, the innermost that has somewhere to
    /// go keeps them (it stretches), else the outermost.
    fn region_at(&self, at: Point, toward: f32) -> Option<(ComponentId, f32, f32)> {
        let f = self.scale().max(0.1);
        let out = self.frame.out.as_ref()?;
        let top = out.top_layer();
        let here = || {
            out.regions
                .iter()
                .filter(move |r| r.layer == top && r.view.contains(at.x, at.y))
        };
        let region = here()
            .filter(|_| toward != 0.0)
            .find(|r| {
                let max = (r.extent.h - r.view.h).max(0) as f32 / f;
                r.extent.h > r.view.h
                    && self
                        .motion
                        .can_move(&ComponentId(out.page, r.id), toward, max)
            })
            .or_else(|| here().find(|r| r.extent.h > r.view.h))
            .or_else(|| here().next_back())?;
        let max = (region.extent.h - region.view.h).max(0) as f32 / f;
        Some((
            ComponentId(out.page, region.id),
            max,
            region.view.h as f32 / f,
        ))
    }

    /// The region of the top layer whose scrollbar strip (its right edge, `BAR_GRAB` units in)
    /// holds `at`, and that has somewhere to go: its entry, how far it scrolls (units) and its
    /// view (pixels).
    fn bar_strip_at(&self, at: Point) -> Option<(ComponentId, f32, faraday_draw::geom::Rect)> {
        let f = self.scale().max(0.1);
        let out = self.frame.out.as_ref()?;
        let top = out.top_layer();
        let strip = (faraday_atoms::BAR_GRAB * f).round() as i32;
        let region = out.regions.iter().find(|r| {
            r.layer == top
                && r.extent.h > r.view.h
                && r.view.contains(at.x, at.y)
                && at.x >= r.view.right() - strip
        })?;
        let max = (region.extent.h - region.view.h) as f32 / f;
        Some((ComponentId(out.page, region.id), max, region.view))
    }

    /// A press in a region's bar strip takes the bar: on the thumb from where it was taken, on
    /// the track with the thumb's middle brought to the press (`docs/MOTION.md` §3.8). Whether
    /// it took one.
    fn hold_bar(&mut self, at: Point) -> bool {
        let Some((id, max, view)) = self.bar_strip_at(at) else {
            return false;
        };
        let f = self.scale().max(0.1);
        let g = faraday_atoms::BarGeometry::of(view, max, f);
        let offset = match self.motion.get(&id) {
            Some(faraday_atoms::Motion::Region { offset, .. }) => *offset,
            _ => 0.0,
        };
        let thumb_top = g.top + g.at(offset, max);
        let on_thumb = at.y >= thumb_top && at.y < thumb_top + g.thumb;
        let grab = if on_thumb {
            at.y - thumb_top
        } else {
            g.thumb / 2
        };
        self.frame.bar = Some(BarHeld {
            id,
            max,
            view,
            grab,
        });
        self.drag_bar(at);
        true
    }

    /// The held bar follows the pointer: the region scrolls to where the thumb's top is.
    fn drag_bar(&mut self, at: Point) {
        let Some(held) = self.frame.bar else { return };
        let f = self.scale().max(0.1);
        let g = faraday_atoms::BarGeometry::of(held.view, held.max, f);
        let room = (g.track - g.thumb).max(1) as f32;
        let share = ((at.y - held.grab - g.top) as f32 / room).clamp(0.0, 1.0);
        let offset = match self.motion.get(&held.id) {
            Some(faraday_atoms::Motion::Region { offset, .. }) => *offset,
            _ => 0.0,
        };
        if self.motion.scroll_region(
            held.id,
            share * held.max - offset,
            held.max,
            self.clock.now_ms,
        ) {
            self.frame.want_motion();
        }
    }

    /// Moves the region of the top layer under `at` by `dy` pixels (down is positive): the motion
    /// store's offset and the time its scrollbar shows from are set from the frame's clock when
    /// the offset changes (04 §8.1). A wheel: the content glides there, stopping any coast (at
    /// once under Reduce motion).
    fn scroll(&mut self, at: Point, dy: f32) {
        let f = self.scale().max(0.1);
        let Some((id, max, _)) = self.region_at(at, dy) else {
            return;
        };
        self.glide(id, dy / f, max);
    }

    /// The region of the top layer under `at` that pans across: its entry and how far it pans,
    /// in units. The innermost comes first, as for [`Self::region_at`].
    fn across_at(&self, at: Point) -> Option<(ComponentId, f32)> {
        let f = self.scale().max(0.1);
        let out = self.frame.out.as_ref()?;
        let top = out.top_layer();
        let region = out
            .regions
            .iter()
            .find(|r| r.layer == top && r.view.contains(at.x, at.y) && r.extent.w > r.view.w)?;
        Some((
            ComponentId(out.page, region.id),
            (region.extent.w - region.view.w) as f32 / f,
        ))
    }

    /// Moves the region under `at` that pans across by `dx` pixels (right is positive), at once
    /// and within its content. A region that does not pan across takes none of it.
    fn pan_across(&mut self, at: Point, dx: f32) {
        if dx == 0.0 {
            return;
        }
        let f = self.scale().max(0.1);
        let Some((id, max)) = self.across_at(at) else {
            return;
        };
        if self.motion.pan_across(id, dx / f, max, self.clock.now_ms) {
            self.frame.want_motion();
        }
    }

    /// Left or Right pans the region the focused press is in, or else the top layer's last
    /// region that pans across, a notch. Whether there was one to move.
    fn key_pan(&mut self, key: Key) -> bool {
        let at = self.frame.pointer.focused.as_ref().and_then(|focused| {
            let out = self.frame.out.as_ref()?;
            let hit = out.hits.iter().find(|hit| hit.press == *focused)?;
            Some(Point {
                x: hit.rect.x + hit.rect.w / 2,
                y: hit.rect.y + hit.rect.h / 2,
            })
        });
        let f = self.scale().max(0.1);
        let found = at.and_then(|at| self.across_at(at)).or_else(|| {
            let out = self.frame.out.as_ref()?;
            let top = out.top_layer();
            let region = out
                .regions
                .iter()
                .rev()
                .find(|r| r.layer == top && r.extent.w > r.view.w)?;
            Some((
                ComponentId(out.page, region.id),
                (region.extent.w - region.view.w) as f32 / f,
            ))
        });
        let Some((id, max)) = found else {
            return false;
        };
        let by = if key == Key::Right {
            WHEEL_NOTCH_UNITS
        } else {
            -WHEEL_NOTCH_UNITS
        };
        if self.motion.pan_across(id, by, max, self.clock.now_ms) {
            self.frame.want_motion();
        }
        true
    }

    /// Asks the region `id` to glide `by` units (a jump under Reduce motion).
    fn glide(&mut self, id: ComponentId, by: f32, max: f32) -> bool {
        self.sync_motion();
        let moved = self.motion.glide_region(id, by, max, self.clock.now_ms);
        if moved {
            self.frame.want_motion();
        }
        moved
    }

    /// Whether the person's Reduce motion is on, given to the motion store before it moves.
    fn sync_motion(&mut self) {
        let off = self.tops.settings.as_ref().is_some_and(|s| {
            Borrow::<shared::Settings>::borrow(s).appearance.motion == settings::Motion::Off
        });
        self.motion.set_rigid(off);
    }

    /// An arrow key, Page Up or Down, Home or End scrolls the region under the focused press,
    /// or else the top layer's last region: a notch, a page less a notch, or
    /// the whole way. Whether there was a region to move.
    fn key_scroll(&mut self, key: Key) -> bool {
        self.bring_given_up();
        let at = self.frame.pointer.focused.as_ref().and_then(|focused| {
            let out = self.frame.out.as_ref()?;
            let hit = out.hits.iter().find(|hit| hit.press == *focused)?;
            Some(Point {
                x: hit.rect.x + hit.rect.w / 2,
                y: hit.rect.y + hit.rect.h / 2,
            })
        });
        let toward = match key {
            Key::Down | Key::PageDown | Key::End => 1.0,
            Key::Up | Key::PageUp | Key::Home => -1.0,
            _ => 0.0,
        };
        let region = at
            .and_then(|at| self.region_at(at, toward))
            .or_else(|| self.top_region());
        let Some((id, max, view)) = region else {
            return false;
        };
        if max <= 0.0 {
            return false;
        }
        let page = (view - WHEEL_NOTCH_UNITS).max(WHEEL_NOTCH_UNITS);
        let by = match key {
            Key::Down => WHEEL_NOTCH_UNITS,
            Key::Up => -WHEEL_NOTCH_UNITS,
            Key::PageDown => page,
            Key::PageUp => -page,
            Key::End => max,
            Key::Home => -max,
            _ => return false,
        };
        self.glide(id, by, max);
        true
    }

    /// Whether the focused press is a typed line of the last frame with no route of its own.
    fn focused_unrouted(&self) -> bool {
        match (&self.frame.pointer.focused, self.frame.out.as_ref()) {
            (Some(focused), Some(out)) => {
                out.typed.contains(focused) && !out.keyed.iter().any(|k| k.press == *focused)
            }
            _ => false,
        }
    }

    /// Whether `press` is a typed line's of the last frame.
    fn is_typed(&self, press: &R::Press) -> bool {
        self.frame
            .out
            .as_ref()
            .is_some_and(|out| out.typed.contains(press))
    }

    /// The last region the top layer drew, as `region_at` gives one.
    fn top_region(&self) -> Option<(ComponentId, f32, f32)> {
        let out = self.frame.out.as_ref()?;
        let top = out.top_layer();
        let region = out
            .regions
            .iter()
            .rev()
            .find(|region| region.layer == top)?;
        let f = self.scale().max(0.1);
        Some((
            ComponentId(out.page, region.id),
            (region.extent.h - region.view.h).max(0) as f32 / f,
            region.view.h as f32 / f,
        ))
    }

    /// The fingers moved the region under `at` by `dy` pixels: it follows them at once and
    /// stretches past an end; the region the pan began in keeps it.
    fn pan(&mut self, at: Point, dy: f32) {
        let f = self.scale().max(0.1);
        let now_ms = self.clock.now_ms;
        self.sync_motion();
        let state = match self.frame.pan {
            Some(state) => state,
            None => {
                let Some((id, max, view)) = self.region_at(at, dy) else {
                    return;
                };
                PanState {
                    id,
                    max,
                    view,
                    began: true,
                    last_ms: now_ms,
                }
            }
        };
        let pan = Pan {
            by: dy / f,
            view: state.view,
            began: state.began,
        };
        self.frame.pan = Some(PanState {
            began: false,
            last_ms: now_ms,
            ..state
        });
        if self.motion.pan_region(state.id, pan, state.max, now_ms) {
            self.frame.want_motion();
        }
    }

    /// The fingers lifted: a stretch springs back, a flick coasts on.
    fn release_pan(&mut self) {
        let f = self.scale().max(0.1);
        self.sync_motion();
        if let Some(state) = self.frame.pan.take()
            && self.motion.release_region(state.id, f, self.clock.now_ms)
        {
            self.frame.want_motion();
        }
    }

    /// At each tick of the frame clock: a pan that went quiet has ended, and what coasts or
    /// springs moves by the time since the last tick. A frame is wanted while any does.
    pub(crate) fn advance_motion(&mut self, now_ms: u64) {
        if self
            .frame
            .pan
            .is_some_and(|p| now_ms.saturating_sub(p.last_ms) > SCROLL_QUIET_MS)
        {
            self.release_pan();
        }
        self.sync_motion();
        let last = self.frame.motion_ms.replace(now_ms);
        let dt = match last {
            Some(t) if now_ms.saturating_sub(t) <= 4 * MAX_STEP_MS => now_ms.saturating_sub(t),
            _ => FIRST_STEP_MS,
        };
        let f = self.scale().max(0.1);
        let panning = self.frame.pan.map(|p| p.id);
        let moved = self.motion.advance(dt, f, panning);
        if moved
            || self.frame.fade.is_some()
            || self.frame.turn.is_some()
            || self.frame.shade.is_some()
        {
            // A fade alone, nothing else wanting the frame: its step may draw nothing.
            let fade_only = !moved && !self.frame.wanted;
            self.frame.want_motion();
            self.frame.fade_only = fade_only;
        }
    }

    /// §7.2 step 7: the buffer zeroed, the call list and the frame's output dropped.
    pub(crate) fn wipe_frame(&mut self) {
        self.frame.buffer.expose_mut().fill(0);
        // The canvas goes with it: the last frame's pixels and the record of the glyphs drawn.
        self.frame.canvas = None;
        self.frame.host_canvas = None;
        self.frame.placed = None;
        self.frame.seen_hits = None;
        self.frame.zone.clear();
        self.frame.glyphs_found = 0;
        self.frame.brought = None;
        self.frame.place = None;
        self.frame.drop_kept();
        self.frame.hold_ready = None;
        self.frame.hold_sent = false;
        self.frame.hold_full = false;
        self.frame.pan = None;
        self.frame.bar = None;
        self.frame.drag_last = None;
        self.frame.drag_field = None;
        self.frame.touch_from = None;
        self.frame.calls = None;
        self.frame.out = None;
        self.facts.facts.flow_shown = false;
        self.facts.facts.hiding = false;
        self.facts.hide_asked = false;
        self.frame.changed.clear();
        self.frame.whole_next = true;
        self.frame.orders.clear();
        self.frame.sent.clear();
        self.frame.down = None;
        self.frame.pointer.focused = None;
        self.frame.pointer.left = None;
        self.frame.typed_in = None;
        self.frame.pointer.down = false;
    }
}

impl<R: Root> Painted<R> {
    /// The canvas of the window for the next frame while a preview is shown: the one kept,
    /// begun again, where it was made for this window; a new one otherwise.
    fn host_canvas_for(&mut self, display: &port::values::Display, pct: u16) -> Canvas {
        match self.host_canvas.take() {
            Some(mut kept) if kept.made_for(display, pct) => {
                kept.begin_again();
                kept
            }
            _ => Canvas::at_pct(display, pct),
        }
    }

    /// The canvas for the next frame: the one kept, begun again, where it was made for this
    /// display at this scale; a new one otherwise (`Canvas::made_for`).
    fn canvas_for(&mut self, display: &port::values::Display, pct: u16) -> Canvas {
        let canvas = match self.canvas.take() {
            Some(mut kept) if kept.made_for(display, pct) => {
                kept.begin_again();
                kept
            }
            _ => {
                self.canvases += 1;
                Canvas::at_pct(display, pct)
            }
        };
        self.glyphs_found = canvas.cached_glyphs();
        canvas
    }

    /// What the canvas kept tells a check: the canvases made, the glyphs the last frame found
    /// cached as it began, and the glyphs cached now.
    pub(crate) fn canvas_seen(&self) -> crate::seen::CanvasSeen {
        crate::seen::CanvasSeen {
            made: self.canvases,
            glyphs_found: self.glyphs_found,
            glyphs: self.canvas.as_ref().map_or(0, Canvas::cached_glyphs),
            bands: self.painted_in,
            drawn: self.frames_drawn,
            steps_kept: self.steps_kept,
            rows_room: self.rows_room,
        }
    }

    /// The frame kept as drawn while a fade runs, where one is held: what `Runtime::seen`
    /// lists among the images kept.
    pub(crate) fn drawn_kept(&self) -> Option<&[u8]> {
        self.drawn_held.then(|| self.drawn.expose().as_slice())
    }

    /// Costs a pass over the frame drawn and the one kept, and a copy of the rows that differ
    /// (`changed::copy_changed`). The canvas's pixels go into the buffer the shell is handed, and
    /// the rows that differ from the frame before are added to the changed list, which holds
    /// what every frame drawn since the shell last took one changed. A frame whose change
    /// cannot be bounded (the first, a new size, the first after a lock, a canvas not the
    /// display's size) says the whole display; a frame that changed no row says its first, so
    /// the list is never empty, which would mean unknown (spec 02 §5).
    fn paint(&mut self, width: u16, height: u16, drawn: &[u8]) {
        let len = usize::from(width) * usize::from(height) * 4;
        let mut whole = std::mem::replace(&mut self.whole_next, false);
        if self.size != (width, height) {
            let buffer = self.buffer.expose_mut();
            buffer.fill(0);
            buffer.clear();
            buffer.resize(len, 0);
            self.size = (width, height);
            whole = true;
        }
        if std::mem::replace(&mut self.taken, false) {
            self.changed.clear();
        }
        // The canvas paints as it is drawn on: its pixels are the frame, premultiplied.
        if drawn.len() != len {
            whole = true;
        } else if whole {
            self.buffer.expose_mut().copy_from_slice(drawn);
        } else {
            let bands = crate::bands::for_pixels(self.bands, width, height);
            let runs = crate::changed::copy_changed(
                self.buffer.expose_mut(),
                drawn,
                usize::from(width),
                bands,
            );
            crate::changed::add_rows(&mut self.changed, &runs, width);
            if self.changed.is_empty() {
                crate::changed::add_rows(&mut self.changed, &[(0, 1)], width);
            }
        }
        if whole {
            self.changed.clear();
            self.changed.push(port::frame::Rect {
                x: 0,
                y: 0,
                w: i32::from(width),
                h: i32::from(height),
            });
        }
    }
}

impl<R: Root> Painted<R> {
    /// Costs a pass over the rows `rows` of the frame drawn and the one kept, and a copy of
    /// those that differ. `Painted::paint` for a frame that changed no row outside `rows`
    /// (`(first, end)` runs): a fade's step that drew nothing. Where the next frame is to say the
    /// whole display, or the size is not the buffer's, the frame is painted whole.
    fn paint_rows(&mut self, (width, height): (u16, u16), drawn: &[u8], rows: &[(usize, usize)]) {
        let len = usize::from(width) * usize::from(height) * 4;
        if self.whole_next || self.size != (width, height) || drawn.len() != len {
            self.paint(width, height, drawn);
            return;
        }
        if std::mem::replace(&mut self.taken, false) {
            self.changed.clear();
        }
        let runs = crate::changed::copy_changed_in(
            self.buffer.expose_mut(),
            drawn,
            usize::from(width),
            rows,
            self.bands,
        );
        crate::changed::add_rows(&mut self.changed, &runs, width);
        if self.changed.is_empty() {
            crate::changed::add_rows(&mut self.changed, &[(0, 1)], width);
        }
    }
}

/// What the frames the shell has not taken did to the rows of a region.
#[derive(Clone, Copy)]
enum Since {
    /// No frame since the shell took the last.
    Nothing,
    /// Moved frames of one region since.
    Moved(port::frame::Moved),
    /// A frame drawn whole, or moves that do not compose.
    Whole,
}

/// `first`, then `next` on the same band: one move by both; none where `next` moves another
/// band, or the two together leave no row of the band in view.
fn then(first: port::frame::Moved, next: port::frame::Moved) -> Option<port::frame::Moved> {
    let dy = first.dy.checked_add(next.dy)?;
    (first.band == next.band && i32::from(dy).abs() < first.band.h - 1)
        .then_some(port::frame::Moved { dy, ..first })
}

/// The bytes of the rows of a view, as the canvas copies them.
fn len_of(view: Target) -> usize {
    (view.w.max(0) as usize) * (view.h.max(0) as usize) * 4
}

/// What layer `layer` of a frame shows: the step of the step flow on the page, else the page;
/// the sheet at that layer. None where the frame has no such layer (04 §12.6.2).
pub(crate) fn shown_on<R: Pressed>(out: &FrameOut<R>, layer: u8) -> Option<Anchor> {
    match layer {
        0 => Some(out.step.unwrap_or(out.page)),
        n => out.sheets.get(usize::from(n) - 1).copied(),
    }
}
