//! A field: its box and label, a typed line with caret and selection (09 §3.2).

use faraday_draw::Rect;
use faraday_tokens::palette::{Paint, Role};

use std::sync::Arc;

use faraday_port::values::Typed;

use crate::Pressed;
use crate::hits::Shape;
use crate::offered::Offered;
use crate::shown::Shown;
use crate::ui::Ui;
use crate::ui::W;
use faraday_draw::text;
use faraday_tokens::dims::{
    BODY_L, BODY_S, DISABLED_CONTAINER, DISABLED_CONTENT, FIELD_EDGE, FIELD_EDGE_ACTIVE, FIELD_GAP,
    FIELD_PAD, FIELD_RADIUS,
};
use faraday_tokens::type_roles::TypeRole;

/// How a key typed becomes a press of the field's page: the one route from the root to the
/// focused field (04 §12.6.7). A page declares it with its field and never reads a key itself;
/// the runtime sends each key the focused field takes through it, and the screen template fills
/// the on-screen keyboard from it.
pub struct KeyFn<A>(
    Option<Arc<dyn Fn(Typed) -> A + Send + Sync>>,
    KeyKind,
    /// The field takes Tab now (a words field whose letters can be one word only): Tab goes to
    /// it before the focus walk.
    bool,
    /// How a press on the field becomes the press that puts its caret where the press landed,
    /// when its owner keeps the caret (the text-field part does).
    Option<Arc<dyn Fn(Place) -> A + Send + Sync>>,
    /// The keys of the field's keyboard that lead somewhere now, as the keyboard's key mask; the
    /// rest are drawn dimmed and press nothing. `None`: every key.
    Option<u64>,
    /// Whether what is typed in it is secret, declared with the route and never defaulted.
    Typing,
);

/// Whether what a field takes is secret, declared by every field with its route
/// ([`KeyFn::new`], [`KeyFn::root`]) and never defaulted, so a new field cannot be public by
/// omission. With a stick in, the runtime sends no key, typed or tapped on the on-screen
/// keyboard, to a field declared secret (SECURITY-MODEL, "A stick plugged in while a vault is
/// open").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typing {
    /// What is typed is no secret, and says what it is.
    Public(PublicField),
    /// What is typed is secret: a seed's words, a share, a passphrase, a private key, entropy, a
    /// vault entry. (Not named `Secret`: that is the wiping type's name, which `lint-secrets`
    /// keys on.)
    Private,
}

impl Typing {
    /// The field takes a secret.
    #[must_use]
    pub fn is_private(self) -> bool {
        matches!(self, Typing::Private)
    }
}

/// What a public field takes: the reason it may take keys with a stick in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublicField {
    /// A search of what is listed.
    Search,
    /// A name the person gives a file, a wallet, a vault or a stick.
    Name,
    /// A label or a note on something public.
    Label,
    /// An address, a public key or an extended public key to check or use.
    Address,
    /// A derivation path.
    Path,
    /// A number, a time or a date.
    Number,
    /// A message, a hash or a code that is public: to sign, to check, to decode.
    Message,
}

/// Where a press on a field puts its caret: between the two characters nearest the pointer,
/// counted in the whole text typed, worked out by the runtime from the edges the last frame drew
/// (TEXT-CURSOR, never while drawing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The characters of the text before the caret.
    pub to: usize,
    /// A second press on the field soon after one that placed its caret, at the same field: it
    /// selects all of the field, or puts the caret at `to` where all was selected (TEXT-CURSOR).
    pub double: bool,
    /// The press began a drag across the field's characters: the caret goes to `to` and the
    /// selection runs from where the drag began, which the field kept.
    pub drag: bool,
}

/// What a routed field takes, so the on-screen keyboard raised for it is the one that fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyKind {
    /// Any printable text: a passphrase, a name.
    #[default]
    Text,
    /// BIP-39 words, typed on the Latin letters.
    Words,
    /// Words of a list typed on a keyboard of its own: kana.
    Kana,
    /// Words of a list typed on a keyboard of its own: jamo.
    Jamo,
    /// Words of a list typed on a keyboard of its own: pinyin.
    Pinyin,
    /// Words of a list typed on a keyboard of its own: 注音.
    Zhuyin,
    /// Hex digits.
    Hex,
    /// A derivation path.
    Path,
}

impl<A> Clone for KeyFn<A> {
    fn clone(&self) -> Self {
        KeyFn(
            self.0.clone(),
            self.1,
            self.2,
            self.3.clone(),
            self.4,
            self.5,
        )
    }
}

impl<A> core::fmt::Debug for KeyFn<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(if self.0.is_some() {
            "KeyFn(routed)"
        } else {
            "KeyFn(root)"
        })
    }
}

impl<A> PartialEq for KeyFn<A> {
    fn eq(&self, other: &Self) -> bool {
        if self.1 != other.1 || self.2 != other.2 || self.4 != other.4 || self.5 != other.5 {
            return false;
        }
        let keys = match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        keys && match (&self.3, &other.3) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl<A> Eq for KeyFn<A> {}

impl<A: 'static> KeyFn<A> {
    /// The press a key makes, as the page's press variant takes it
    /// (`KeyFn::new(Typing::Private, Press::Key)`), and whether what is typed is secret.
    pub fn new(typing: Typing, press: fn(Typed) -> A) -> KeyFn<A> {
        KeyFn(
            Some(Arc::new(press)),
            KeyKind::Text,
            false,
            None,
            None,
            typing,
        )
    }

    /// No route of its own: the key goes to the root's `input` as before. A field declared so is
    /// one a page has not moved onto the route yet; `lint-layers` counts it and the count only
    /// falls. It still says whether what is typed is secret.
    pub fn root(typing: Typing) -> KeyFn<A> {
        KeyFn(None, KeyKind::Text, false, None, None, typing)
    }

    /// Whether what is typed in the field is secret, as it declared.
    pub fn typing(&self) -> Typing {
        self.5
    }

    /// Whether the field declared what is typed in it secret.
    pub fn secret(&self) -> bool {
        self.5 == Typing::Private
    }

    /// The field takes `kind`: the keyboard that rises for it is that kind's.
    #[must_use]
    pub fn of(mut self, kind: KeyKind) -> KeyFn<A> {
        self.1 = kind;
        self
    }

    /// What the field takes.
    pub fn kind(&self) -> KeyKind {
        self.1
    }

    /// The field takes Tab in this frame: a words field whose letters typed can be one word
    /// only, which Tab finishes (04 §12.6.7). Otherwise Tab is the focus walk's.
    #[must_use]
    pub fn tab(mut self, takes: bool) -> KeyFn<A> {
        self.2 = takes;
        self
    }

    /// Whether the field takes Tab in this frame.
    pub fn takes_tab(&self) -> bool {
        self.2
    }

    /// A press on the field puts its caret where it landed, as `place` makes that press of the
    /// page (`.placed(|p| Press::Field(Field::At(p.to)))`).
    #[must_use]
    pub fn placed(mut self, place: impl Fn(Place) -> A + Send + Sync + 'static) -> KeyFn<A> {
        self.3 = Some(Arc::new(place));
        self
    }

    /// The press that puts the caret at `place`, when the field's owner keeps its caret.
    pub fn place(&self, place: Place) -> Option<A> {
        self.3.as_ref().map(|f| f(place))
    }

    /// The keys that lead somewhere, as the keyboard's key mask, for the keyboard raised for the
    /// field to dim the rest; the same route with `mask` set.
    pub fn live(mut self, mask: u64) -> Self {
        self.4 = Some(mask);
        self
    }

    /// The live keys the route declared; `None` where every key is live.
    pub fn live_keys(&self) -> Option<u64> {
        self.4
    }

    /// Whether a press on the field places its caret.
    pub fn places(&self) -> bool {
        self.3.is_some()
    }

    /// Whether the field has a route.
    pub fn routed(&self) -> bool {
        self.0.is_some()
    }

    /// The press of one key, when the field has a route.
    pub fn press(&self, typed: Typed) -> Option<A> {
        self.0.as_ref().map(|f| f(typed))
    }

    /// The same route lifted to the parent's press, as every press is lifted.
    pub fn lifted<B: 'static>(&self, lift: impl Fn(A) -> B + Send + Sync + 'static) -> KeyFn<B> {
        let lift = Arc::new(lift);
        let to = Arc::clone(&lift);
        KeyFn(
            self.0
                .clone()
                .map(|f| Arc::new(move |t| lift(f(t))) as Arc<dyn Fn(Typed) -> B + Send + Sync>),
            self.1,
            self.2,
            self.3
                .clone()
                .map(|f| Arc::new(move |p| to(f(p))) as Arc<dyn Fn(Place) -> B + Send + Sync>),
            self.4,
            self.5,
        )
    }
}

/// A text field: its label above, its box, the line typed in it and an error line under it
/// (04 §12.1).
pub struct FieldModel<'s, A> {
    /// The text shown.
    pub label: Option<Shown<'s>>,
    /// What is typed (dots already for a masked field).
    pub text: Shown<'s>,
    /// The typing goes to it: primary edge, caret.
    pub focused: bool,
    /// The error line, if any.
    pub error: Option<Shown<'s>>,
    /// The press that focuses it.
    pub offered: Offered<A>,
    /// Where the caret and the selection are in `text`, and how far into the whole text it
    /// starts, when the field's owner keeps them (the text-field part does); `None` reads
    /// [`Ui::edit`].
    pub edit: Option<FieldEdit>,
    /// How a key typed becomes a press of the page.
    pub keys: KeyFn<A>,
}

/// A field's caret and selection as its owner keeps them, for a `text` that may be only a window
/// of what is typed: worked out by the owner when the text changes, only read while drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FieldEdit {
    /// The characters of the typed text before `text`: what a press or a drag placed in `text`
    /// is counted from.
    pub first: usize,
    /// The caret in `text`; at its end when `None`.
    pub caret: Option<usize>,
    /// The selection's other end in `text`, while something is selected.
    pub anchor: Option<usize>,
}

/// Draws the field with its label's top-left at (x, y), `w` wide. Returns the height it takes.
pub fn draw<A: Pressed>(
    m: &FieldModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let focused = ui.live_focus(m.focused, &m.offered);
    let mut top = y;
    if let Some(label) = &m.label {
        top += ui.field_label(x, top, label.as_str());
    }
    let error = m.error.as_ref().map(Shown::as_str);
    let fh = ui.field_h();
    let off = matches!(
        m.offered,
        Offered::No | Offered::Refused(_, crate::offered::Drawn::Dimmed)
    );
    let height = if off {
        // A field that takes no press still says why its value is refused, in the line a field
        // in error draws under itself (04 §12.6.2).
        match error {
            Some(e) => {
                let at = (x + FIELD_PAD, top + fh + FIELD_GAP, w - 2.0 * FIELD_PAD);
                fh + FIELD_GAP + ui.wrap_as(at, BODY_S, Role::Error, e)
            }
            None => fh,
        }
    } else {
        ui.field_box((x, top, w), focused, error)
    };
    ui.showing(&m.text, |ui| {
        ui.offered(&m.offered, |ui, press, off| match press {
            Some(action) if !off => {
                ui.hit_drawn(x, top, w, fh, action.clone());
                let host = m.edit.map(|e| {
                    std::mem::replace(
                        &mut ui.edit,
                        Edit {
                            field: None,
                            caret: e.caret,
                            anchor: e.anchor,
                        },
                    )
                });
                let before = ui.fields.len();
                ui.typed(
                    x + FIELD_PAD,
                    top,
                    fh,
                    FIELD_TEXT.size,
                    W::R,
                    Role::OnSurface,
                    m.text.as_str(),
                    w - 2.0 * FIELD_PAD,
                    focused,
                    action,
                );
                for f in &mut ui.fields[before..] {
                    f.keys = m.keys.clone();
                }
                if focused {
                    ui.focus_keys = Some(m.keys.clone());
                }
                if let (Some(e), Some(host)) = (m.edit, host) {
                    ui.edit = host;
                    for f in &mut ui.fields[before..] {
                        f.first += e.first;
                    }
                }
            }
            press => {
                ui.field_box_off((x, top, w));
                let ink = Role::OnSurface.at(DISABLED_CONTENT);
                ui.text_mid(
                    x + FIELD_PAD,
                    top,
                    fh,
                    FIELD_TEXT.size,
                    W::R,
                    ink,
                    m.text.as_str(),
                );
                if let Some(action) = press {
                    ui.press_dimmed((x, top, w, fh), action);
                }
            }
        })
    });
    top - y + height
}

/// The fill behind selected text: secondary-container, the selected colour
/// (`docs/THEMES.md` §7).
pub(crate) const SELECTION_FILL: Role = Role::SecondaryContainer;
/// Text on [`SELECTION_FILL`] where it is not drawn in on-surface: on-secondary-container.
pub(crate) const SELECTION_INK: Role = Role::OnSecondaryContainer;
/// A text field's label kept outside it, above (`docs/LAYOUT.md` §8): Material's body small.
pub const FIELD_LABEL: TypeRole = BODY_S;
/// What is typed in a text field: Material's body large.
pub const FIELD_TEXT: TypeRole = BODY_L;
/// The smallest rectangle holding both.
fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(
        x,
        y,
        a.right().max(b.right()) - x,
        a.bottom().max(b.bottom()) - y,
    )
}

/// Where the caret and the selection are in the field typing goes to,
/// in characters from the field's start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edit<A> {
    /// The field they are in, by the action that focuses it. In any
    /// other field the caret is at the end and nothing is selected.
    pub field: Option<A>,
    /// The caret; at the end when `None`.
    pub caret: Option<usize>,
    /// The selection's other end, while something is selected.
    pub anchor: Option<usize>,
}

impl<A> Default for Edit<A> {
    fn default() -> Self {
        Edit {
            field: None,
            caret: None,
            anchor: None,
        }
    }
}

impl<A> Edit<A> {
    /// The caret in a text `len` characters long.
    pub fn caret_in(&self, len: usize) -> usize {
        self.caret.map_or(len, |c| c.min(len))
    }

    /// The characters selected in a text `len` characters long, from
    /// and to, when any are.
    pub fn selected(&self, len: usize) -> Option<(usize, usize)> {
        let a = self.anchor?.min(len);
        let c = self.caret_in(len);
        (a != c).then(|| (a.min(c), a.max(c)))
    }

    /// Whether the whole of a text `len` characters long is selected.
    pub fn all(&self, len: usize) -> bool {
        len > 0 && self.selected(len) == Some((0, len))
    }
}

/// Where a line of typing drew its characters: the pixel column of the
/// edge before each character in view, the first of them `first`, and
/// the one after the last. A press or a drag there places the caret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldAt<A> {
    /// The action the field is pressed with.
    pub action: A,
    /// The first character in view.
    pub first: usize,
    /// The edges, in pixels.
    pub edges: Vec<i32>,
    /// The pixel rows the line stands in, top and bottom, for a field
    /// of several lines ([`Ui::typed_lines`]); `None` for one line.
    pub band: Option<(i32, i32)>,
    /// How a key typed in it becomes a press; set by the field part that drew it.
    pub keys: KeyFn<A>,
}

impl<A> FieldAt<A> {
    /// The place between characters nearest pixel column `x`.
    pub fn index_at(&self, x: i32) -> usize {
        let j = self
            .edges
            .iter()
            .enumerate()
            .min_by_key(|(_, e)| (**e - x).abs())
            .map_or(0, |(j, _)| j);
        self.first + j
    }
}

impl<A: Pressed> Ui<'_, A> {
    /// The selection behind text `shown` drawn at (x, y) in a field of
    /// height `h`, when the field is focused and all of it is selected:
    /// for a field drawn as one string, whose caret stays at its end. The
    /// text drawn on it is written in [`SELECTION_INK`].
    #[allow(
        clippy::too_many_arguments,
        reason = "a selection's position, height, size, weight, text and state, as the text helpers take them"
    )]
    pub fn selection(&mut self, x: f32, y: f32, h: f32, size: f32, w: W, shown: &str, on: bool) {
        if on && self.edit.all(shown.chars().count()) {
            let tw = self.measure(size, w, shown);
            let _ = self.selected_band(x, y, h, tw);
        }
    }

    /// The band behind selected text `tw` wide from x, in a field `h`
    /// tall at y ([`Ui::selection_band`]). Returns where it is, in
    /// pixels.
    pub(crate) fn selected_band(&mut self, x: f32, y: f32, h: f32, tw: f32) -> Rect {
        use faraday_tokens::dims::{SELECTION_BAND, SELECTION_PAD};
        let bh = h * SELECTION_BAND;
        let at = (x - SELECTION_PAD, y + (h - bh) / 2.0);
        self.selection_band(at.0, at.1, tw + 2.0 * SELECTION_PAD, bh);
        self.rect(at.0, at.1, tw + 2.0 * SELECTION_PAD, bh)
    }

    /// The band behind selected text, at (x, y), `w` by `h`: one selection
    /// paint wherever text is selected, [`SELECTION_FILL`], the text on
    /// it in [`SELECTION_INK`], which reads on it at 4.5:1 or more in
    /// every scheme and 7:1 at High contrast.
    pub(crate) fn selection_band(&mut self, x: f32, y: f32, w: f32, h: f32) {
        use faraday_tokens::dims::SHAPE_XS;
        self.fill(x, y, w, h, SHAPE_XS, SELECTION_FILL);
    }

    /// One line of typing: `text`, dots
    /// already for a masked field, from x in the middle of a box `h`
    /// tall at y, at most `room` wide. While `focused`, what is selected
    /// is drawn behind it and the caret at its place, and the part in
    /// view is the end or, with the caret before that, from the caret.
    /// Where each character starts is kept for `action`, so a press or
    /// a drag there places the caret. Returns the width drawn.
    #[allow(
        clippy::too_many_arguments,
        reason = "a typed field's position, height, size, weight, colour, text, room, focus and action"
    )]
    pub fn typed(
        &mut self,
        x: f32,
        y: f32,
        h: f32,
        size: f32,
        w: W,
        color: impl Into<Paint>,
        text: &str,
        room: f32,
        focused: bool,
        action: A,
    ) -> f32 {
        // The field Escape just left draws no caret and takes no focus, whatever its owner says.
        let focused = focused && !self.is_left(&action);
        let color: Paint = color.into();
        // The byte offset of each character's start, and of the end: the
        // text itself is never copied.
        let at: Vec<usize> = text
            .char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(text.len()))
            .collect();
        let n = at.len() - 1;
        // Each edge by the advances so far, one pass: what
        // [`Ui::measure`] gives each start of the text.
        let face = self.face(size, w);
        let mut pen = 0u32;
        let edge: Vec<f32> = std::iter::once(0.0)
            .chain(text.chars().map(|c| {
                pen += face.advance_64(c);
                text::px_from_64(pen) as f32 / self.f
            }))
            .collect();
        let edit = if focused {
            self.edit.clone()
        } else {
            Edit::default()
        };
        let caret = edit.caret_in(n);
        let mut from = 0;
        while from < n && edge[n] - edge[from] > room {
            from += 1;
        }
        let mut to = n;
        if caret < from {
            from = caret;
            while to > from && edge[to] - edge[from] > room {
                to -= 1;
            }
        }
        let left = |i: usize| x + edge[i] - edge[from];
        let selected = edit.selected(n);
        let shown = &text[at[from]..at[to]];
        let band = selected.and_then(|(lo, hi)| {
            let (lo, hi) = (lo.clamp(from, to), hi.clamp(from, to));
            (hi > lo).then(|| self.selected_band(left(lo), y, h, edge[hi] - edge[lo]))
        });
        match band {
            // What is selected is written in the selection's own ink, the
            // rest beside it as asked.
            Some(b) => {
                // The row, with room for a letter's overhang at its ends.
                let row = self.rect(x - h, y, room + 2.0 * h, h);
                let before = Rect::new(row.x, row.y, (b.x - row.x).max(0), row.h);
                let after = Rect::new(b.right(), row.y, (row.right() - b.right()).max(0), row.h);
                for (clip, ink) in [
                    (before, color),
                    (after, color),
                    (Rect::new(b.x, row.y, b.w, row.h), SELECTION_INK.paint()),
                ] {
                    if clip.w > 0 {
                        self.c.push_clip(clip);
                        self.text_mid(x, y, h, size, w, ink, shown);
                        self.c.pop_clip();
                    }
                }
            }
            None => {
                self.text_mid(x, y, h, size, w, color, shown);
            }
        }
        if focused {
            self.note_focus(x, y, room, h);
            self.focus_action = Some(action.clone());
        }
        if focused && selected.is_none() {
            use faraday_tokens::dims::{CARET_MIN, CARET_OVER};
            let ch = (size + CARET_OVER).max(CARET_MIN);
            self.caret(left(caret) + 1.0, y + (h - ch) / 2.0, ch);
        }
        let edges = (from..=to).map(|i| self.px(left(i) + self.ox)).collect();
        self.fields.push(FieldAt {
            action,
            first: from,
            edges,
            band: None,
            keys: KeyFn::root(crate::Typing::Private),
        });
        edge[to] - edge[from]
    }

    /// The caret of the field typing goes to, `h` units tall at (x, y),
    /// in the off half of its blink not drawn.
    pub fn caret(&mut self, x: f32, y: f32, h: f32) {
        self.caret_drawn = true;
        self.caret_foot = Some(y + h + self.oy + self.oy_px as f32 / self.f);
        self.note_focus(x, y, 2.0, h);
        if self.caret_on {
            self.fill(x, y, 2.0, h, 1.0, Role::Primary);
        }
    }

    /// Part of the field typing goes to, drawn at (x, y), `w` by `h`
    /// units: its box, its line or its caret, joined into
    /// [`Ui::focus_box`] with the label drawn just above it.
    pub fn note_focus(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let top = match self.label_at {
            Some((label, foot)) if (foot - (y + self.oy)).abs() < 0.5 => label - self.oy,
            _ => y,
        };
        let part = self.rect(x, top, w, y + h - top);
        if self.focus_box.is_none() {
            self.focus_in = self.open.clone();
        }
        self.focus_box = Some(self.focus_box.map_or(part, |b| union(b, part)));
    }

    /// The caret as a character after the text typed, for a field drawn
    /// as one string: a bar, or nothing in the off half of its blink.
    pub fn caret_char(&mut self) -> &'static str {
        self.caret_drawn = true;
        if self.caret_on { "|" } else { "" }
    }

    /// A chip inside the empty entry field at (`x`, `y`, `w`, `h`), at its
    /// text inset, secondary-styled and vertically centred
    /// (`docs/MODES.md` §6.1). Its hit target is the chip, at the touch
    /// floor's height on a small panel and the field's on a wide one.
    /// Returns the chip's width; the caller passes `label`, the shorter
    /// one where the field is narrower than the chip.
    pub fn field_action(&mut self, x: f32, y: f32, w: f32, h: f32, label: &str, action: A) -> f32 {
        use faraday_tokens::dims::SHAPE_S;
        use faraday_tokens::dims::{
            FIELD_ACTION_HEIGHT as CH, FIELD_ACTION_INSET as IN, FIELD_ACTION_TEXT as TX,
        };
        // A one-line slot: the field's inset either side of the chip and
        // the chip's own inside it; larger text fits down to Standard
        // (`docs/TEXT-SIZE.md` §3).
        let room = (w - 2.0 * IN) - 2.0 * IN;
        let tw = self.text_fit_width(TX, label, room);
        let width = (tw + 2.0 * IN).min(w - 2.0 * IN);
        let (cx, cy) = (x + IN, y + (h - CH) / 2.0);
        let hit_h = if self.compact {
            self.touch.max(CH)
        } else {
            h.max(CH)
        };
        let target = (cx, y + (h - hit_h) / 2.0, width, hit_h);
        let shape = Shape::new(cx, cy, width, CH, SHAPE_S);
        self.press_to(shape, target, Role::Primary.paint(), action);
        self.stroke(cx, cy, width, CH, SHAPE_S, Role::Outline);
        let band = (cx + (width - tw) / 2.0, cy, CH, room);
        self.text_fit_as(band, TX, Role::Primary, label);
        width
    }
}

impl<A: Pressed> Ui<'_, A> {
    /// A text field's label kept outside it, at (x, y) above where the
    /// field goes. Returns the height it takes with the gap under it.
    pub fn field_label(&mut self, x: f32, y: f32, label: &str) -> f32 {
        self.text_as(x, y, FIELD_LABEL, Role::OnSurfaceVariant, label);
        let h = self.line_as(FIELD_LABEL) + FIELD_GAP;
        self.label_at = Some((y + self.oy, y + h + self.oy));
        h
    }

    /// An outlined text field's box (Material 3 Text fields) at (x, y),
    /// `w` wide and [`FIELD_H`] tall: a 1 dp outline at rest, 2 dp in
    /// primary while `focused`, 2 dp in error with `error` as a line under
    /// it while there is one. What is typed is the caller's, from
    /// [`FIELD_PAD`] in. Returns the height with the error line.
    pub fn field_box(&mut self, at: (f32, f32, f32), focused: bool, error: Option<&str>) -> f32 {
        let fh = self.field_h();
        self.field_box_sized(at, fh, (focused, true), error)
    }

    /// [`Ui::field_box`] `fh` tall: a field that grows with its lines.
    /// `(focused, whole)`: `whole` keeps the whole field in view above a
    /// keyboard; a field that grows with its text leaves it to the caller,
    /// which keeps the line being typed. Returns the height with the
    /// error line.
    pub fn field_box_sized(
        &mut self,
        (x, y, w): (f32, f32, f32),
        fh: f32,
        (focused, whole): (bool, bool),
        error: Option<&str>,
    ) -> f32 {
        let (edge, width) = match (error, focused) {
            (Some(_), _) => (Role::Error, FIELD_EDGE_ACTIVE),
            (None, true) => (Role::Primary, FIELD_EDGE_ACTIVE),
            (None, false) => (Role::Outline, FIELD_EDGE),
        };
        if focused && whole {
            let h = self.field_height(w, error).max(fh);
            self.note_focus(x, y, w, h);
        }
        let rect = self.rect(x, y, w, fh);
        let color = self.col(edge);
        let line = (width * self.f).max(1.0);
        self.c
            .stroke_rounded_rect(rect, FIELD_RADIUS * self.f, line, color);
        match error {
            Some(e) => {
                let at = (x + FIELD_PAD, y + fh + FIELD_GAP, w - 2.0 * FIELD_PAD);
                fh + FIELD_GAP + self.wrap_as(at, BODY_S, Role::Error, e)
            }
            None => fh,
        }
    }

    /// A disabled outlined text field's box (Material 3 Text fields,
    /// disabled state): one even 1 dp outline at on-surface 12%, and
    /// nothing behind or over it, a trailing icon's area included. What
    /// the field holds is drawn by the caller at on-surface 38%
    /// (`DISABLED_CONTENT`).
    pub fn field_box_off(&mut self, (x, y, w): (f32, f32, f32)) {
        let rect = self.rect(x, y, w, self.field_h());
        let color = self.col(Role::OnSurface.at(DISABLED_CONTAINER));
        let line = (FIELD_EDGE * self.f).max(1.0);
        self.c
            .stroke_rounded_rect(rect, FIELD_RADIUS * self.f, line, color);
    }

    /// A field's supporting text (Material 3 Text fields) under it at
    /// (x, y), `w` wide, in body small and `color`: while `focused` it
    /// is part of the field typing goes to ([`Ui::focus_box`]), kept in
    /// view above the keyboard with it. Returns its height.
    pub fn field_supporting(
        &mut self,
        (x, y, w): (f32, f32, f32),
        color: impl Into<Paint>,
        text: &str,
        focused: bool,
    ) -> f32 {
        let h = self.wrap_as((x, y, w), BODY_S, color, text);
        if focused {
            self.note_focus(x, y, w, h);
        }
        h
    }

    /// The height [`Ui::field_box`] takes `w` wide with `error`.
    pub fn field_height(&self, w: f32, error: Option<&str>) -> f32 {
        let fh = self.field_h();
        match error {
            Some(e) => fh + FIELD_GAP + self.wrap_height_as(BODY_S, e, w - 2.0 * FIELD_PAD),
            None => fh,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ui::testing::*;
    use faraday_draw::canvas::InkKind;

    /// What a field's owner keeps of a window of a long text: the field drawn and what the host saw.
    fn drawn_window(edit: Option<crate::field::FieldEdit>) -> (usize, usize, usize, bool) {
        use crate::offered::Offered;
        let mut canvas = canvas(160);
        let (mut first, mut edges, mut texts, mut host_kept) = (0, 0, 0, false);
        frame(&mut canvas, &at_rest(None), |ui| {
            ui.clear(page());
            let m = crate::field::FieldModel {
                keys: crate::KeyFn::root(crate::Typing::Private),
                label: None,
                text: crate::Shown::plain("abcde"),
                focused: true,
                error: None,
                offered: Offered::Yes(P(1)),
                edit,
            };
            crate::field::draw(&m, ui, (16.0, 16.0, 280.0));
            first = ui.fields[0].first;
            edges = ui.fields[0].edges.len();
            host_kept = ui.edit == crate::field::Edit::default();
        });
        for i in canvas.ink() {
            if matches!(i.kind, InkKind::Text { .. }) {
                texts += 1;
            }
        }
        (first, edges, texts, host_kept)
    }

    /// Invariant: A field handed a window of a long text, with the caret and selection in it and where it starts, counts a press or a drag in it from the start of the whole text, draws the selection it was given, and leaves the host's own caret as it was.
    /// Regression: A press in the window of a long field placed the caret from the window's start, not the text's, or the drawn caret ignored the owner's and sat at the end.
    /// Owner: kit
    #[test]
    fn a_field_given_a_window_counts_from_the_start_of_the_whole_text() {
        let (first, edges, plain, kept) = drawn_window(None);
        assert_eq!((first, edges, kept), (0, 6, true));
        let own = |caret, anchor| {
            Some(crate::field::FieldEdit {
                first: 1000,
                caret,
                anchor,
            })
        };
        let (first, edges, _, kept) = drawn_window(own(Some(2), None));
        assert_eq!((first, edges, kept), (1000, 6, true));
        let (_, _, selected, _) = drawn_window(own(Some(3), Some(1)));
        assert!(
            selected > plain,
            "the selection is not drawn in its own ink"
        );
    }

    /// Invariant: A press on a field whose owner keeps the caret becomes the press that puts the caret between the two characters nearest where it landed, counted from the start of the whole text; a field whose owner keeps none gives no such press.
    /// Regression: The frame drops the edges the field drew its characters at, or counts them from the window's start, so a press in a field leaves the caret where it was or puts it at the wrong character.
    /// Owner: kit
    #[test]
    fn a_press_on_a_field_puts_its_caret_between_the_nearest_characters() {
        use crate::offered::Offered;
        let draw = |keys: crate::KeyFn<P>| {
            let mut canvas = canvas(160);
            let out = frame(&mut canvas, &at_rest(None), |ui| {
                ui.clear(page());
                let m = crate::field::FieldModel {
                    keys,
                    label: None,
                    text: crate::Shown::plain("abcde"),
                    focused: true,
                    error: None,
                    offered: Offered::Yes(P(1)),
                    edit: Some(crate::field::FieldEdit {
                        first: 10,
                        caret: None,
                        anchor: None,
                    }),
                };
                crate::field::draw(&m, ui, (16.0, 16.0, 280.0));
            });
            let (x, y, w, h) = ink_text_at(&canvas, "abcde").expect("the text is drawn");
            (out, (x, y + h / 2, w))
        };
        let (out, (x, y, w)) =
            draw(crate::KeyFn::root(crate::Typing::Private).placed(|p| P(100 + p.to as u8)));
        let between = |chars: i32| x + w * chars / 5;
        // Just past the second character's middle: between the second and the third.
        assert_eq!(
            out.place_at(&P(1), (between(2) - 1, y), false),
            Some(P(112))
        );
        assert_eq!(out.place_at(&P(1), (x - 40, y), false), Some(P(110)));
        assert_eq!(out.place_at(&P(1), (x + w + 40, y), false), Some(P(115)));
        assert_eq!(out.place_at(&P(2), (between(2), y), false), None);
        let (out, _) = draw(crate::KeyFn::root(crate::Typing::Private));
        assert_eq!(out.place_at(&P(1), (between(2), y), false), None);
    }

    /// Invariant: A field in error says what is wrong in a line under the field, in the error colour, and takes that line's room; a field at rest shows no such line, and its label stands above it.
    /// Regression: The error line is drawn over the field, past its room, or in the text colour.
    /// Owner: kit
    #[test]
    fn a_field_in_error_says_why_under_it() {
        let why = "Not an address on this network";
        let mut canvas = canvas(160);
        let (mut rest, mut wrong, mut top, mut field_h) = (0.0, 0.0, 0.0, 0.0);
        frame(&mut canvas, &at_rest(None), |ui| {
            ui.clear(page());
            field_h = ui.field_h();
            top = 16.0 + ui.field_label(16.0, 16.0, "Address");
            rest = ui.field_box((16.0, top, 280.0), false, None);
            wrong = ui.field_box((320.0, top, 280.0), false, Some(why));
        });
        assert!(wrong > rest, "{wrong} {rest}");
        let error = error_in(crate::Theme::default());
        let mut said = false;
        for i in canvas.ink() {
            if let InkKind::Text { text, color, .. } = &i.kind {
                if text == "Address" {
                    assert!(
                        i.rect.bottom() as f32 <= top,
                        "the label is inside the field"
                    );
                }
                if text == why {
                    said = true;
                    assert_eq!(*color, error);
                    assert!(i.rect.x >= 320, "the error line is not under its field");
                    assert!(
                        i.rect.y as f32 >= top + field_h,
                        "{:?} not under the field",
                        i.rect
                    );
                    assert!(
                        i.rect.bottom() as f32 <= top + wrong,
                        "{:?} past its room",
                        i.rect
                    );
                }
            }
        }
        assert!(said, "the error is not shown");
    }
}
