//! The dice working organisms (`docs/DESIGN.md` §4, "Dice, coin, card keys"; `main`'s
//! `keygen/dice_panel.rs`, `dice_strip.rs` and `rolled_words`): the count of entries with the last
//! one and its bar; the strip of the word being made (each entry's face over its bits, the eleven
//! bits, the number and the word); and Words so far, a row a word (its entries' faces over their
//! bits, the last word's checksum bits, the word and its number in the list). A word takes a press
//! that opens it in the BIP-39 list. Drawing only: every value is the model's, and what is masked
//! comes with no value at all.

use faraday_atoms::hits::Shape;
use faraday_atoms::{Anchor, Pressed, Shown, Ui};
use faraday_tokens::dims::{
    BODY_M, BODY_S, DICE_STRIP_BIT_H, DICE_STRIP_BIT_W, DICE_STRIP_BITS_ACROSS,
    DICE_STRIP_FACE_SHARE, DICE_STRIP_INSET, DICE_STRIP_SLOT, GAP, GAP_SMALL, GRID, LABEL_S,
    PRESS_EMPHASIS, SHAPE_S, SHAPE_XS, STATE_PRESS, TAG_H, TAG_PAD, TITLE_M, TITLE_S,
};
use faraday_tokens::motion::{EASE_EMPHASIZED_DECELERATE, MOTION_MEDIUM2};
use faraday_tokens::palette::Role;

/// What a masked face or bit is drawn as.
const MASK: &str = "\u{2022}";

/// The count of entries: "25 of 70 rolls", the last entry at its end, and the bar.
pub struct DiceCountModel<'s> {
    /// The count.
    pub line: Shown<'s>,
    /// "Last: 4", where an entry is in.
    pub last: Option<Shown<'s>>,
    /// How much is in, 0 to 1.
    pub done: f32,
}

/// One entry: its face, the bits the key keeps of it and the bits it drops. Empty where it is
/// masked.
pub struct DiceCell<'s> {
    /// The face: a die's digit, or H or T.
    pub face: Shown<'s>,
    /// The bits the key keeps.
    pub bits: Shown<'s>,
    /// The bits the key drops (the last word's last roll), drawn struck.
    pub dropped: Shown<'s>,
}

/// One of the number's eleven bits in the strip.
pub enum DiceBit<'s> {
    /// Not in yet.
    Empty,
    /// Given by the entry at this place in the word (its tint alternates by entry).
    Given(Shown<'s>, usize),
    /// The checksum's, once the words are made, or a dot until then.
    Checksum(Shown<'s>),
}

/// A word's press: the word, its line ("= 877 · word 878 of the list") and what a press sends.
pub struct DiceWord<'s, A> {
    /// The word.
    pub word: Shown<'s>,
    /// Its number and place in the list.
    pub line: Shown<'s>,
    /// Opens it in the list, where the step takes the press.
    pub press: Option<A>,
}

/// The strip of the word being made.
pub struct DiceStripModel<'s, A> {
    /// "Word being made".
    pub head: Shown<'s>,
    /// "Word 5".
    pub place: Shown<'s>,
    /// The entries in, then empty slots to `per`.
    pub cells: Vec<DiceCell<'s>>,
    /// The entries the word takes.
    pub per: usize,
    /// A 5 or 6 rolled again: its face and "Rolled again", struck after the entries in.
    pub struck: Option<(Shown<'s>, Shown<'s>)>,
    /// The number's eleven bits.
    pub bits: Vec<DiceBit<'s>>,
    /// "= 877", once the bits are all in.
    pub number: Option<Shown<'s>>,
    /// The word, once it is one.
    pub word: Option<DiceWord<'s, A>>,
    /// The faces and bits are masked.
    pub masked: bool,
    /// The info button after the head, opening the Guide where the dice's rules are, where the
    /// step offers it, and its tooltip.
    pub guide: Option<(A, Shown<'s>)>,
}

/// One word's row in Words so far.
pub struct DiceRow<'s, A> {
    /// Its place in the key, from 1.
    pub place: Shown<'s>,
    /// Its entries in so far.
    pub cells: Vec<DiceCell<'s>>,
    /// The entries it takes.
    pub per: usize,
    /// The last word's checksum: its label and its bits, one each (dots until the words are
    /// made).
    pub checksum: Option<(Shown<'s>, Vec<Shown<'s>>)>,
    /// The word, once it is one.
    pub word: Option<DiceWord<'s, A>>,
    /// What is still to come ("5 of 6 rolls"), where it is not a word yet.
    pub note: Shown<'s>,
}

/// Words so far: a row a word, under its head and the line that says a word opens in the list.
pub struct DiceRowsModel<'s, A> {
    /// "Words so far".
    pub head: Shown<'s>,
    /// "Press a word to see it in the list".
    pub hint: Shown<'s>,
    /// The rows.
    pub rows: Vec<DiceRow<'s, A>>,
}

/// The two tints that alternate entry by entry.
fn tint(odd: bool) -> (Role, Role) {
    if odd {
        (Role::SurfaceContainerHighest, Role::OnSurface)
    } else {
        (Role::SecondaryContainer, Role::OnSecondaryContainer)
    }
}

/// `text` centred in the band (x, y, w, h), masked where `masked`.
fn centred<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    role: faraday_tokens::type_roles::TypeRole,
    ink: Role,
    text: &Shown<'_>,
    masked: bool,
) {
    let s = if masked { MASK } else { text.as_str() };
    if s.is_empty() {
        return;
    }
    let tw = ui.measure_as(role, s);
    ui.showing(text, |ui| {
        ui.text_mid_as((x + (w - tw) / 2.0, y, h), role, ink, s);
    });
}

/// A word in its pill with its line beside it; the press is a touch target tall at least.
/// Returns the width used.
fn word<A: Pressed>(ui: &mut Ui<'_, A>, (x, y): (f32, f32), m: &DiceWord<'_, A>) -> f32 {
    let role = BODY_M.mono();
    let pw = ui.measure_as(role, m.word.as_str()) + 2.0 * TAG_PAD;
    ui.showing(&m.word, |ui| {
        ui.fill(x, y, pw, TAG_H, SHAPE_S, Role::SurfaceContainerHighest);
        ui.stroke(x, y, pw, TAG_H, SHAPE_S, Role::Outline);
        ui.text_mid_as(
            (x + TAG_PAD, y, TAG_H),
            role,
            Role::OnSurface,
            m.word.as_str(),
        );
    });
    if let Some(press) = &m.press {
        let band = ui.touch.max(TAG_H);
        ui.press(
            Shape::new(x, y + (TAG_H - band) / 2.0, pw, band, SHAPE_S),
            Role::OnSurface.paint(),
            press.clone(),
        );
    }
    // The number names the word: drawn as the secret the word is.
    let lw = ui.showing(&Shown::secret(""), |ui| {
        ui.text_mid_as(
            (x + pw + GRID, y, TAG_H),
            BODY_S,
            Role::OnSurfaceVariant,
            m.line.as_str(),
        )
    });
    pw + GRID + lw
}

/// Draws the count from (x, y), `w` wide. Returns its height.
pub fn draw_count<A: Pressed>(
    m: &DiceCountModel<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let line = ui.line_as(TITLE_M);
    ui.text_as(x, y, TITLE_M, Role::OnSurface, m.line.as_str());
    if let Some(last) = &m.last {
        let tw = ui.measure_as(BODY_M.mono(), last.as_str());
        ui.showing(last, |ui| {
            ui.text_mid_as(
                (x + w - tw, y, line),
                BODY_M.mono(),
                Role::OnSurfaceVariant,
                last.as_str(),
            );
        });
    }
    let by = y + line + GRID;
    ui.fill(
        x,
        by,
        w,
        GAP_SMALL,
        GAP_SMALL / 2.0,
        Role::SurfaceContainerHighest,
    );
    let done = m.done.clamp(0.0, 1.0);
    if done > 0.0 {
        let ink = if done >= 1.0 { Role::Ok } else { Role::Primary };
        ui.fill(x, by, w * done, GAP_SMALL, GAP_SMALL / 2.0, ink);
    }
    by + GAP_SMALL + GAP - y
}

/// Draws the strip from (x, y), `w` wide. Returns its height.
pub fn draw_strip<A: Pressed>(
    m: &DiceStripModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    // The head is a touch target tall where it holds the info button.
    let head = if m.guide.is_some() {
        ui.line_as(TITLE_S).max(ui.touch)
    } else {
        ui.line_as(TITLE_S)
    };
    let inset = DICE_STRIP_INSET;
    let (ix, iw) = (x + inset, w - 2.0 * inset);
    let mut cy = y + inset;
    let lw = ui.text_mid_as((ix, cy, head), TITLE_S, Role::OnSurface, m.head.as_str());
    if let Some((press, tip)) = &m.guide {
        let (bx, by, side) = faraday_molecules::options::info_button(
            ui,
            (ix + lw + GAP_SMALL, cy + head / 2.0),
            press,
        );
        ui.tip_plain((bx, by, side, side), press, tip.as_str());
    }
    let pw = ui.measure_as(BODY_S, m.place.as_str());
    ui.text_mid_as(
        (ix + iw - pw, cy, head),
        BODY_S,
        Role::OnSurfaceVariant,
        m.place.as_str(),
    );
    cy += head + GRID;
    // The slots: as wide as the strip lets, at most the slot's own size.
    let slots = m.per + usize::from(m.struck.is_some());
    let side = ((iw - GRID * (slots.saturating_sub(1)) as f32) / slots.max(1) as f32)
        .min(DICE_STRIP_SLOT)
        .floor();
    let face_h = side * DICE_STRIP_FACE_SHARE;
    for k in 0..m.per {
        let sx = ix + k as f32 * (side + GRID);
        match m.cells.get(k) {
            Some(c) => {
                let (bg, ink) = tint(k % 2 == 1);
                ui.fill(sx, cy, side, side, SHAPE_S, bg);
                centred(ui, (sx, cy, side, face_h), TITLE_M, ink, &c.face, m.masked);
                centred(
                    ui,
                    (sx, cy + face_h, side, side - face_h),
                    BODY_S.mono(),
                    ink,
                    &c.bits,
                    m.masked,
                );
            }
            None => ui.stroke(sx, cy, side, side, SHAPE_S, Role::OutlineVariant),
        }
    }
    let mut extra = 0.0;
    if let Some((face, caption)) = &m.struck {
        let sx = ix + m.per as f32 * (side + GRID);
        ui.stroke(sx, cy, side, side, SHAPE_S, Role::Error);
        centred(
            ui,
            (sx, cy, side, side),
            TITLE_M,
            Role::Error,
            face,
            m.masked,
        );
        // The face struck through.
        ui.fill(
            sx + GRID,
            cy + side / 2.0,
            side - 2.0 * GRID,
            1.0,
            0.0,
            Role::Error,
        );
        let cw = ui.measure_as(BODY_S, caption.as_str());
        let cx = (sx + side - cw).max(ix);
        ui.text_as(
            cx,
            cy + side + GAP_SMALL,
            BODY_S,
            Role::Error,
            caption.as_str(),
        );
        extra = ui.line_as(BODY_S) + GAP_SMALL;
    }
    cy += side + extra + GRID;
    // The number's eleven bits, each in the tint of the entry that gave it.
    let bw = DICE_STRIP_BIT_W.min((iw / DICE_STRIP_BITS_ACROSS).floor());
    for (k, bit) in m.bits.iter().enumerate() {
        let bx = ix + k as f32 * (bw + GAP_SMALL / 2.0);
        match bit {
            DiceBit::Empty => {
                ui.stroke(bx, cy, bw, DICE_STRIP_BIT_H, SHAPE_XS, Role::OutlineVariant)
            }
            DiceBit::Given(b, entry) => {
                let (bg, ink) = tint(entry % 2 == 1);
                ui.fill(bx, cy, bw, DICE_STRIP_BIT_H, SHAPE_XS, bg);
                centred(
                    ui,
                    (bx, cy, bw, DICE_STRIP_BIT_H),
                    BODY_S.mono(),
                    ink,
                    b,
                    m.masked,
                );
            }
            DiceBit::Checksum(b) => {
                ui.fill(
                    bx,
                    cy,
                    bw,
                    DICE_STRIP_BIT_H,
                    SHAPE_XS,
                    Role::ChecksumContainer,
                );
                centred(
                    ui,
                    (bx, cy, bw, DICE_STRIP_BIT_H),
                    BODY_S.mono(),
                    Role::OnChecksumContainer,
                    b,
                    m.masked,
                );
            }
        }
    }
    let mut nx = ix + m.bits.len() as f32 * (bw + GAP_SMALL / 2.0) + GRID;
    if let Some(n) = &m.number
        && !m.masked
    {
        nx += GRID
            + ui.showing(&Shown::secret(""), |ui| {
                ui.text_mid_as(
                    (nx, cy, DICE_STRIP_BIT_H),
                    BODY_M.mono(),
                    Role::OnSurface,
                    n.as_str(),
                )
            });
    }
    cy += DICE_STRIP_BIT_H + GRID;
    if let Some(wd) = &m.word
        && !m.masked
    {
        // On a narrow strip the word goes under the bits; else after the number.
        let room = ix + iw - nx;
        let need = ui.measure_as(BODY_M.mono(), wd.word.as_str())
            + 2.0 * TAG_PAD
            + GRID
            + ui.measure_as(BODY_S, wd.line.as_str());
        if need <= room {
            word(
                ui,
                (
                    nx,
                    cy - GRID - DICE_STRIP_BIT_H + (DICE_STRIP_BIT_H - TAG_H) / 2.0,
                ),
                wd,
            );
        } else {
            word(ui, (ix, cy), wd);
            cy += TAG_H + GRID;
        }
    }
    cy += inset - GRID;
    ui.stroke(x, y, w, cy - y, SHAPE_S, Role::OutlineVariant);
    cy - y + GAP_SMALL
}

/// Draws Words so far from (x, y), `w` wide. Returns its height.
pub fn draw_rows<A: Pressed>(
    m: &DiceRowsModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let muted = Role::OnSurfaceVariant;
    let mut cy = y;
    ui.text_as(x, cy, TITLE_S, Role::OnSurface, m.head.as_str());
    cy += ui.line_as(TITLE_S) + GAP_SMALL;
    cy += ui.wrap_as((x, cy, w), BODY_S, muted, m.hint.as_str()) + GRID;
    let mono = BODY_M.mono();
    let line = ui.line_as(mono);
    let num_w = ui.measure_as(mono, "00");
    let cell = ui.measure_as(mono, "00") + DICE_STRIP_INSET;
    let cells_x = x + num_w + GRID * 2.0;
    // The word made last glides down into its row, its emphasis easing away; under Reduce motion
    // it stands in place at once.
    let newest = m.rows.iter().rposition(|r| r.word.is_some());
    for (r, row) in m.rows.iter().enumerate() {
        let nw = ui.measure_as(mono, row.place.as_str());
        ui.text_mid_as((x + num_w - nw, cy, line), mono, muted, row.place.as_str());
        let mut cx = cells_x;
        for k in 0..row.per {
            match row.cells.get(k) {
                Some(c) => {
                    centred(
                        ui,
                        (cx, cy, cell, line),
                        mono,
                        Role::OnSurface,
                        &c.face,
                        false,
                    );
                    let both = c.bits.as_str().len() + c.dropped.as_str().len();
                    let bw = ui.measure_as(mono, &"0".repeat(both.max(1)));
                    let bx = cx + (cell - bw) / 2.0;
                    let kept = ui.showing(&c.bits, |ui| {
                        ui.text_as(bx, cy + line, mono, muted, c.bits.as_str())
                    });
                    if !c.dropped.as_str().is_empty() {
                        let dx = bx + kept;
                        let dw = ui.showing(&c.dropped, |ui| {
                            ui.text_as(
                                dx,
                                cy + line,
                                mono,
                                Role::OutlineVariant,
                                c.dropped.as_str(),
                            )
                        });
                        ui.fill(
                            dx,
                            cy + line + line / 2.0,
                            dw,
                            1.0,
                            0.0,
                            Role::OnSurfaceVariant,
                        );
                    }
                }
                None => {
                    let dot = Shown::plain("\u{00b7}");
                    centred(ui, (cx, cy, cell, line), mono, muted, &dot, false);
                }
            }
            cx += cell;
        }
        if let Some((label, bits)) = &row.checksum {
            let lw = ui.text_as(cx + GRID, cy, LABEL_S, muted, label.as_str());
            let mut bx = cx + GRID;
            for b in bits {
                bx += ui.showing(b, |ui| ui.text_as(bx, cy + line, mono, muted, b.as_str()));
            }
            cx += GRID * 2.0 + lw.max(bx - cx - GRID);
        }
        // What the entries name: beside them where there is room, else under them.
        let need = row.word.as_ref().map_or_else(
            || ui.measure_as(BODY_S, row.note.as_str()),
            |wd| {
                ui.measure_as(mono, wd.word.as_str())
                    + 2.0 * TAG_PAD
                    + GRID
                    + ui.measure_as(BODY_S, wd.line.as_str())
            },
        );
        let beside = cx + GRID + need <= x + w;
        let (wx, wy) = if beside {
            (cx + GRID, cy + (2.0 * line - TAG_H) / 2.0)
        } else {
            (cells_x, cy + 2.0 * line + GAP_SMALL)
        };
        match &row.word {
            Some(wd) if newest == Some(r) => {
                let came = ui.shown_fraction(
                    Anchor {
                        scope: "dice word made",
                        n: r as u32,
                    },
                    MOTION_MEDIUM2,
                    EASE_EMPHASIZED_DECELERATE,
                );
                let from = (1.0 - came) * 2.0 * line;
                let pw = word(ui, (wx, wy - from), wd);
                if came < 1.0 {
                    let tag = ui.measure_as(mono, wd.word.as_str()) + 2.0 * TAG_PAD;
                    let wash = Role::OnSurface.at((STATE_PRESS + PRESS_EMPHASIS) * (1.0 - came));
                    ui.fill(wx, wy - from, tag.min(pw), TAG_H, SHAPE_S, wash);
                }
            }
            Some(wd) => {
                word(ui, (wx, wy), wd);
            }
            None => {
                ui.wrap_as((wx, wy, x + w - wx), BODY_S, muted, row.note.as_str());
            }
        }
        cy += 2.0 * line + GRID;
        if !beside {
            cy += TAG_H + GAP_SMALL;
        }
    }
    cy - y
}
