//! The sheet organism: a sheet on a small panel, a dialog and a side sheet. Each is as tall as
//! what it holds, its buttons kept at its foot, and what is above them scrolled when it is
//! taller than the panel (09 §3.3).
//!
//! The sheet does not draw the frost under it: the screen template calls `frost::draw` before it
//! and clears the presses under it (the cost is one reduce-and-blur of the whole canvas a frame
//! while a sheet is up).

use faraday_atoms::button::{self, ButtonModel, Style};
use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, Close, Glyph, Offered, Pressed, Shown, Ui};
use faraday_molecules::buttons::{self, ButtonsModel};
use faraday_molecules::status;
use faraday_tokens::dims::{
    BODY_M, BODY_S, BUTTON_H, DIALOG_MAX, DIALOG_MIN, DIALOG_PAD, GAP, GAP_SMALL, ICON, ICON_GAP,
    ICON_GLYPH_SMALL, LABEL_L, PAD, SCAN_CODE_LEAST, SCAN_CODE_LEAST_COMPACT, SCAN_CODE_MOST,
    SHAPE_XL, SIDE_SHEET_PAD, TOUCH, VIEWFINDER_RATIO, VIEWFINDER_WIDE,
};
use faraday_tokens::elevation::ELEVATION_SHEET;
use faraday_tokens::palette::{Paint, Role};
use faraday_tokens::type_roles::{HEADLINE_S, sheet_head};

use crate::content::{self, Block, Content, Organism};

/// The tone of a sheet's head, as `HoldTone` is a hold's: a feature names what it means and never
/// a palette role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadTone {
    /// A plain question or notice.
    Plain,
    /// What goes on or has happened.
    Primary,
    /// What wants care.
    Warning,
    /// What can lose money if it is taken as it is.
    Error,
}

impl HeadTone {
    /// The paint of the head's icon and title.
    #[must_use]
    pub fn paint(self) -> Paint {
        match self {
            HeadTone::Plain => Role::OnSurface.paint(),
            HeadTone::Primary => Role::Primary.paint(),
            HeadTone::Warning => Role::Warning.paint(),
            HeadTone::Error => Role::Error.paint(),
        }
    }
}

/// A sheet's title: its icon and its words.
pub struct Head<'s> {
    /// The glyph drawn at the head's start.
    pub icon: Glyph,
    /// The palette paint the icon is drawn in.
    pub tone: Paint,
    /// The title words beside the icon.
    pub title: Shown<'s>,
}

/// A sheet on a small panel (04 §12.3): its head, what it holds, its buttons at its foot, the
/// press beside it that closes it, and the scroll of what is above the foot.
pub struct SheetModel<'s, A> {
    /// The head line.
    pub head: Option<Head<'s>>,
    /// The body text.
    pub body: Content<'s, A>,
    /// Kept at the sheet's foot, outside what scrolls.
    pub foot: ButtonsModel<'s, A>,
    /// The press taken on the page beside the sheet.
    pub beside: Option<A>,
    /// What Back and Escape do while it is the top layer: the press of its way out, or held
    /// (04 §12.6.5, V29).
    pub close: Close<A>,
    /// Keys the scroll of what is above the foot.
    pub scroll: Anchor,
}

/// A dialog (Material's basic dialog, `docs/DESIGN.md` §4.11): a sheet whose actions are at its
/// end on a wide panel, `want` wide where that is between [`DIALOG_MIN`] and [`DIALOG_MAX`].
pub struct DialogModel<'s, A> {
    /// The sheet's anchor.
    pub sheet: SheetModel<'s, A>,
    /// The dialog's wanted width, clamped between the dialog minimum and maximum.
    pub want: f32,
}

/// Material's standard side sheet (Material 3, Side sheets; `docs/DESIGN.md` §4.16): docked
/// against the right edge, its container the surface with a divider along its leading edge and
/// no scrim, so what lies beside it stays as it is and takes presses. Drawn at rest: nothing
/// draws it yet (the guide's side sheet is not built), and it will slide in by `Ui::slid_in`.
pub struct SideSheetModel<'s, A> {
    /// The head line.
    pub head: Head<'s>,
    /// At the header's end, as a text button.
    pub close: ButtonModel<'s, A>,
    /// The body text.
    pub body: Content<'s, A>,
    /// Buttons kept at the side sheet's foot, outside what scrolls.
    pub foot: ButtonsModel<'s, A>,
    /// The anchor that keys the scroll of what is above the foot.
    pub scroll: Anchor,
}

/// Draws the sheet on a small panel `w` by `h`: the panel's width less a margin, as tall as what
/// it holds (measured first, drawing nothing), centred.
pub fn draw<A: Pressed>(m: &SheetModel<'_, A>, ui: &mut Ui<'_, A>, (w, h): (f32, f32)) {
    scroll_sheet(m, ui, (GAP, w - 2.0 * GAP), (h, GAP, PAD));
}

/// A sheet `sw` wide at `sx`, as tall as what it holds and at most `h` less `margin` above and
/// below, centred, with `pad` inside: what is above its buttons scrolls when it is taller. The
/// sheet on a small panel; a long sheet on the desktop too.
pub fn scroll_sheet<A: Pressed>(
    m: &SheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    place: (f32, f32),
    frame: (f32, f32, f32),
) {
    framed(
        m,
        ui,
        place,
        frame,
        (false, Role::SurfaceContainerLow, Tall::Held),
    );
}

/// The least room, `(width, height)` in units, the full-screen dialog ([`full_screen_dialog`])
/// leaves for its blocks under its title on a window `w` by `h` units: the window less its padding
/// at each side, its title row (one line of the largest sheet head) and its actions row (a touch
/// tall, a pad above and below it). A count that must hold in the whole window is worked out from
/// this.
pub fn full_screen_room_least(w: f32, h: f32) -> (f32, f32) {
    let wide = w - 2.0 * DIALOG_PAD;
    let title = HEADLINE_S.line + GAP;
    let actions = TOUCH + 2.0 * DIALOG_PAD;
    let tall = h - DIALOG_PAD - title - actions;
    (wide.max(0.0), tall.max(0.0))
}

/// Draws Material's full-screen dialog (Material 3, Dialogs, full-screen dialogs) over the whole
/// frame `w` by `h` whose left edge is at `x0`: no margin, no corners and no shadow, filled in the
/// surface role; what it holds from its top, its title first, scrolled where it is taller than the
/// frame; its actions at its bottom end. A held device's sheet, which a press beside cannot close
/// and which has no × in its head (F202).
pub fn full_screen_dialog<A: Pressed>(
    m: &DialogModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x0, w, h): (f32, f32, f32),
) {
    let pad = if ui.compact { PAD } else { DIALOG_PAD };
    framed(
        &m.sheet,
        ui,
        (x0, w),
        (h, 0.0, pad),
        (true, Role::Surface, Tall::Whole),
    );
}

/// Draws the dialog centred in a frame `w` by `h` whose left edge is at `x0`. On a small panel
/// (`Ui::compact`) it is the panel's width less a margin and its actions share its width;
/// elsewhere it is [`DIALOG_MIN`] to [`DIALOG_MAX`] wide with [`DIALOG_PAD`] inside and its
/// actions at its end as wide as their labels.
pub fn dialog<A: Pressed>(m: &DialogModel<'_, A>, ui: &mut Ui<'_, A>, (x0, w, h): (f32, f32, f32)) {
    // A dialog with a field of its own is centred in the room above the on-screen keyboard,
    // where one stands; one with none is the keyboard's to leave.
    let h = if m.sheet.body.takes_typing() {
        ui.above_keyboard(h)
    } else {
        h
    };
    let (place, frame, end) = if ui.compact {
        ((x0 + GAP, w - 2.0 * GAP), (h, GAP, PAD), false)
    } else {
        let dw = m.want.clamp(DIALOG_MIN, DIALOG_MAX).min(w - 2.0 * PAD);
        ((x0 + (w - dw) / 2.0, dw), (h, PAD, DIALOG_PAD), true)
    };
    framed(
        &m.sheet,
        ui,
        place,
        frame,
        (end, Role::SurfaceContainerHigh, Tall::Held),
    );
}

/// [`dialog`] for one that holds the camera's picture, [`VIEWFINDER_WIDE`] dp wide (the picture
/// is its content's width and [`VIEWFINDER_RATIO`] of it tall): the dialog grows past [`DIALOG_MAX`] to
/// hold it where the window has the room, and the picture is made narrower where the dialog,
/// with its head, what is under the picture and its actions, would be taller than the window less
/// its margins, so the head and the actions stay in view. Never narrower than the least dialog's
/// content, and never wider than the window's room. On a small panel it is [`dialog`]: the
/// panel's width less a margin.
pub fn dialog_picture<A: Pressed>(
    m: &DialogModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x0, w, h): (f32, f32, f32),
) {
    if ui.compact {
        return dialog(m, ui, (x0, w, h));
    }
    let least = DIALOG_MIN - 2.0 * DIALOG_PAD;
    let most = (w - 2.0 * PAD - 2.0 * DIALOG_PAD).max(least);
    let mut iw = VIEWFINDER_WIDE.min(most);
    // The dialog's height at this width, as `framed_by` stands it: the body and a pad, then the
    // actions between pads. The picture is the one part whose height follows the width.
    let sheet = &m.sheet;
    let body = ui.measured(|ui| body_of(sheet.head.as_ref(), &sheet.body, ui, (0.0, 0.0, iw)));
    let foot = if sheet.foot.items.is_empty() {
        0.0
    } else {
        buttons::height_as(&sheet.foot, true, ui, iw) + 2.0 * DIALOG_PAD
    };
    let over = body + DIALOG_PAD + foot - (h - 2.0 * PAD);
    if over > 0.0 {
        iw = (iw - over / VIEWFINDER_RATIO).max(least.min(iw));
    }
    let dw = iw + 2.0 * DIALOG_PAD;
    framed(
        sheet,
        ui,
        (x0 + (w - dw) / 2.0, dw),
        (h, PAD, DIALOG_PAD),
        (true, Role::SurfaceContainerHigh, Tall::Held),
    );
}

/// What a sheet that shows a code to scan holds: what stands over the code, the code, and what
/// stands under it.
pub struct CodeDialogModel<'s, A: Pressed> {
    /// What is drawn over the code.
    pub above: Vec<Block<'s, A>>,
    /// The code on show.
    pub code: Option<&'s faraday_codec::qr::QrMatrix>,
    /// When the next code of several goes up, on the frame's clock: a frame is drawn then.
    pub next_at: Option<u64>,
    /// What is drawn under the code.
    pub below: Vec<Block<'s, A>>,
    /// The actions, what a press beside it does, its × and its scroll, as any dialog's.
    pub foot: ButtonsModel<'s, A>,
    /// What a press beside the dialog does.
    pub beside: Option<A>,
    /// What Escape and Back do.
    pub close: Close<A>,
    /// The dialog's scroll.
    pub scroll: Anchor,
}

/// [`dialog`] for one that shows a code another device scans: the code is as large as the window
/// holds (`main`'s `qr_sheet`), from [`SCAN_CODE_LEAST`] to [`SCAN_CODE_MOST`] wide, so that its
/// modules are wide enough for a camera. On the wide layout everything the dialog holds is in
/// view with it; on a small panel the code is in view with what stands over it and the actions,
/// and what stands under it is scrolled to.
pub fn dialog_code<A: Pressed>(
    m: CodeDialogModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x0, w, h): (f32, f32, f32),
) {
    if let Some(at) = m.next_at {
        ui.turns_at(at);
    }
    let (edge, pad, least) = if ui.compact {
        (GAP, PAD, SCAN_CODE_LEAST_COMPACT)
    } else {
        (PAD, DIALOG_PAD, SCAN_CODE_LEAST)
    };
    let most = (w - 2.0 * edge - 2.0 * pad).min(SCAN_CODE_MOST);
    let above = Content(m.above);
    let below = Content(m.below);
    let end = !ui.compact;
    let over = ui.measured(|ui| {
        let mut held = content::draw(&above, ui, (0.0, 0.0, most)) + 2.0 * GAP;
        if end {
            held += content::draw(&below, ui, (0.0, 0.0, most));
        }
        held
    });
    let actions = buttons::height_as(&m.foot, end, ui, most) + 2.0 * pad;
    let side = (h - 2.0 * edge - pad - over - actions)
        .min(most)
        .max(least.min(most));
    let mut blocks = above.0;
    if let Some(code) = m.code {
        blocks.push(Block::Part(Organism::ScanCode(code, side)));
    }
    blocks.extend(below.0);
    let dialog = DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(blocks),
            foot: m.foot,
            beside: m.beside,
            close: m.close,
            scroll: m.scroll,
        },
        want: side + 2.0 * pad,
    };
    if ui.compact || dialog.want <= DIALOG_MAX {
        return self::dialog(&dialog, ui, (x0, w, h));
    }
    framed(
        &dialog.sheet,
        ui,
        (x0 + (w - dialog.want) / 2.0, dialog.want),
        (h, edge, pad),
        (true, Role::SurfaceContainerHigh, Tall::Held),
    );
}

/// The head and the body, from y, `iw` wide at `ix`. Returns the height.
fn body_of<A: Pressed>(
    head: Option<&Head<'_>>,
    body: &Content<'_, A>,
    ui: &mut Ui<'_, A>,
    (ix, y, iw): (f32, f32, f32),
) -> f32 {
    let mut cy = y;
    if let Some(head) = head {
        cy += sheet_head_at(ui, (ix, cy, iw), head);
    }
    cy += content::draw(body, ui, (ix, cy, iw));
    cy - y
}

/// How tall a sheet stands in its frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tall {
    /// As tall as what it holds, at most the frame less its margins, centred, with extra-large
    /// corners and a shadow: a sheet or a dialog.
    Held,
    /// The whole frame, square, with no shadow: the full-screen dialog.
    Whole,
}

/// The sheet, its buttons at its end when `end`, else sharing its width; filled in the container
/// role `fill` (a sheet's is surface-container-low, a dialog's surface-container-high, a
/// full-screen dialog's surface: `docs/THEMES.md` §6), as tall as `Tall` says.
fn framed<A: Pressed>(
    m: &SheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    place: (f32, f32),
    frame: (f32, f32, f32),
    how: (bool, Role, Tall),
) {
    let body = |ui: &mut Ui<'_, A>, at| body_of(m.head.as_ref(), &m.body, ui, at);
    let held = Held {
        foot: &m.foot,
        beside: m.beside.as_ref(),
        close: &m.close,
        scroll: m.scroll,
    };
    framed_by(&body, &held, ui, place, frame, how);
}

/// What draws a sheet's body from (x, y, w): its height.
pub(crate) type Body<'a, A> = dyn Fn(&mut Ui<'_, A>, (f32, f32, f32)) -> f32 + 'a;

/// The foot with its ending drawn outlined: the button whose press is the sheet's own close
/// (Cancel, Close, Keep going) is Material's outlined button whatever style the sheet gave it,
/// so no sheet can get it wrong (`docs/DESIGN.md` §5, "Ending a sheet"). A button that is filled,
/// tonal or an error stays as the sheet drew it, and a held sheet has no ending. `None` where
/// nothing changes.
fn ending_outlined<'s, A: Pressed>(
    foot: &ButtonsModel<'s, A>,
    close: &Close<A>,
) -> Option<ButtonsModel<'s, A>> {
    let Close::Press(own) = close else {
        return None;
    };
    let ends = |b: &ButtonModel<'s, A>| {
        matches!(b.style, Style::Text | Style::Outlined)
            && match &b.offered {
                Offered::Yes(p) | Offered::Refused(p, _) => p == own,
                Offered::No => false,
            }
    };
    if foot
        .items
        .iter()
        .all(|b| !ends(b) || b.style == Style::Outlined)
    {
        return None;
    }
    Some(ButtonsModel {
        items: foot
            .items
            .iter()
            .map(|b| ButtonModel {
                label: b.label.clone(),
                style: if ends(b) { Style::Outlined } else { b.style },
                offered: b.offered.clone(),
                chosen: b.chosen,
                icon: b.icon,
            })
            .collect(),
        end: foot.end,
        rule: foot.rule.clone(),
    })
}

/// What a sheet keeps outside its body: the buttons at its foot, the press beside it, its close
/// and the scroll's key.
pub(crate) struct Held<'a, 's, A> {
    pub foot: &'a ButtonsModel<'s, A>,
    pub beside: Option<&'a A>,
    pub close: &'a Close<A>,
    pub scroll: Anchor,
}

/// [`framed`] for a body that is drawn by `body` from (x, y, w) and returns its height: the
/// compact menu's lines are one.
pub(crate) fn framed_by<A: Pressed>(
    body: &Body<'_, A>,
    held: &Held<'_, '_, A>,
    ui: &mut Ui<'_, A>,
    (sx, sw): (f32, f32),
    (h, margin, pad): (f32, f32, f32),
    (end, fill, tall): (bool, Role, Tall),
) {
    let (ix, iw) = (sx + pad, sw - 2.0 * pad);
    // Measured first, drawing nothing: the body's height and the buttons'.
    let ch = ui.measured(|ui| body(ui, (ix, 0.0, iw)));
    // A refused press on this sheet: its reason stands in the foot, above the buttons (04
    // §12.6.2, V26).
    let refused = ui.take_refusal(ui.layer);
    let rh = refused
        .as_ref()
        .map_or(0.0, |r| status::refused_height(r, ui, iw));
    let outlined = ending_outlined(held.foot, held.close);
    let held = &Held {
        foot: outlined.as_ref().unwrap_or(held.foot),
        ..*held
    };
    let has_buttons = !held.foot.items.is_empty();
    let has_foot = has_buttons || refused.is_some();
    let bh = if has_buttons {
        buttons::height_as(held.foot, end, ui, iw)
    } else {
        0.0
    };
    let between = if has_buttons && refused.is_some() {
        GAP
    } else {
        0.0
    };
    // The foot (the refusal's line and the buttons' row), a pad above it and one below, is
    // outside what scrolls: a control of the body cut at the scroll's edge is a pad from the
    // buttons, and leaves each button its whole touch target. What scrolls is the body with a
    // pad above it, and below it where there is no foot; unscrolled, the sheet is laid out as if
    // the foot were simply under the body.
    let foot = if has_foot {
        rh + between + bh + 2.0 * pad
    } else {
        0.0
    };
    let content = ch + if has_foot { pad } else { 2.0 * pad };
    let (sh, sy) = match tall {
        Tall::Held => {
            let sh = (content + foot).min(h - 2.0 * margin);
            (sh, ((h - sh) / 2.0).max(margin))
        }
        Tall::Whole => (h - 2.0 * margin, margin),
    };
    // On the small panel a sheet or dialog slides up from the foot of its frame (F352 point 3):
    // it stands at its place at the end, and at once under Reduce motion.
    let sy = if tall == Tall::Held && ui.compact {
        sy + (1.0 - ui.slid_in(held.scroll)) * (h - sy)
    } else {
        sy
    };
    if let Some(a) = held.beside {
        ui.press_plain((sx, sy, sw, sh), faraday_atoms::Plain::Beside, a.clone());
    }
    if tall == Tall::Held {
        // Material's dialog and sheet: extra-large corners.
        ui.shadow(sx, sy, sw, sh, SHAPE_XL, ELEVATION_SHEET);
        ui.fill(sx, sy, sw, sh, SHAPE_XL, fill);
        // At High contrast, where it casts no shadow, its outline sets it apart
        // (`docs/THEMES.md` §9); elsewhere its shadow and scrim do.
        if ui.theme.is_high_contrast() {
            ui.stroke(sx, sy, sw, sh, SHAPE_XL, Role::Outline);
        }
    } else {
        // The full-screen dialog is the whole window: square, and nothing beside it to set it
        // apart from.
        ui.fill(sx, sy, sw, sh, 0.0, fill);
    }
    // Taller than the panel: what is above the buttons' row scrolls. Unscrolled, nothing is cut,
    // and the body's own controls keep the room down to the buttons for their touch targets.
    let view = sh - foot;
    let max = (content - view).max(0.0);
    let room = if max > 0.0 || !has_foot {
        view
    } else {
        view + pad
    };
    let clip = ui.rect(sx, sy, sw, room);
    // Its edges fade into its own container (`docs/THEMES.md` §7).
    ui.region(Region::new(held.scroll, clip).on(fill), |ui| {
        body(ui, (ix, sy + pad, iw));
        max
    });
    if has_foot {
        if max > 0.0 {
            ui.fill(
                sx + 1.0,
                sy + view,
                sw - 2.0,
                1.0,
                0.0,
                Role::OutlineVariant,
            );
        }
        let mut fy = sy + view + pad;
        if let Some(r) = &refused {
            fy += status::draw_refused(r, ui, (ix, fy, iw)) + between;
        }
        if has_buttons {
            buttons::draw_as(held.foot, end, ui, (ix, fy, iw));
        }
    }
    // Drawn last of what is under it: Back and Escape are its close (04 §12.6.5, V29).
    ui.close(held.close.clone());
}

/// Draws the side sheet docked against `right`, from `top` down `h`, `w` wide. Its header holds
/// the head and, at its end, the close button; what the body holds is under it, scrolling where
/// it is taller than the sheet, and the buttons are pinned at its foot.
pub fn side_sheet<A: Pressed>(
    m: &SideSheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (right, top, w, h): (f32, f32, f32, f32),
) {
    let pad = SIDE_SHEET_PAD;
    let sx = right - w;
    let (ix, iw) = (sx + pad, w - 2.0 * pad);
    ui.fill(sx, top, w, h, 0.0, Role::Surface);
    ui.fill(sx, top, 1.0, h, 0.0, Role::OutlineVariant);
    // The header: the title, and Close at its end in a touch target.
    let close_w = ui.measure_as(LABEL_L, m.close.label.as_str()) + 2.0 * pad;
    let th = sheet_head_at(ui, (ix, top + pad, iw - close_w - GAP), &m.head);
    let touch = ui.touch;
    button::draw(
        &m.close,
        ui,
        (
            sx + w - pad / 2.0 - close_w,
            top + pad / 2.0 + (touch - BUTTON_H) / 2.0,
            Some(close_w),
            BUTTON_H,
        ),
    );
    let body_top = top + pad + th.max(touch - pad / 2.0);
    side_body(m, ui, (sx, body_top, w, top + h - body_top));
    // Its Close is what Back and Escape do while it is up (04 §12.6.5, V29); a Close not offered
    // holds them.
    ui.close(match &m.close.offered {
        Offered::Yes(press) | Offered::Refused(press, _) => Close::Press(press.clone()),
        Offered::No => Close::Held,
    });
}

/// A side sheet's body in the box (x, y, w, h): what the content draws, scrolled where it is
/// taller than the box, and the foot's buttons under a divider while it scrolls.
fn side_body<A: Pressed>(
    m: &SideSheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (sx, sy, sw, sh): (f32, f32, f32, f32),
) {
    let pad = SIDE_SHEET_PAD;
    let (ix, iw) = (sx + pad, sw - 2.0 * pad);
    let ch = ui.measured(|ui| content::draw(&m.body, ui, (ix, 0.0, iw)));
    let has_foot = !m.foot.items.is_empty();
    let bh = buttons::height(&m.foot, ui, iw);
    let foot = if has_foot { bh + 2.0 * pad } else { 0.0 };
    let view = (sh - foot).max(0.0);
    let max = (ch + pad - view).max(0.0);
    let clip = ui.rect(sx + 1.0, sy, sw - 1.0, view);
    ui.region(Region::new(m.scroll, clip), |ui| {
        content::draw(&m.body, ui, (ix, sy, iw));
        max
    });
    if has_foot {
        if max > 0.0 {
            ui.fill(
                sx + 1.0,
                sy + view,
                sw - 1.0,
                1.0,
                0.0,
                Role::OutlineVariant,
            );
        }
        buttons::draw(&m.foot, ui, (ix, sy + view + pad, iw));
    }
}

/// A sheet's title: its icon, and the words wrapped beside it in Material's headline small, title
/// large on the small panel. Returns its height.
pub fn sheet_head_at<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    head: &Head<'_>,
) -> f32 {
    let role = sheet_head(ui.compact);
    let line = ui.line_as(role);
    // The glyph is drawn at the display's density in units of the layout's own: the box is at
    // least as wide as the glyph, so the gap to the words holds at every density.
    let glyph = ICON_GLYPH_SMALL * ui.c.scale().factor() / ui.f.max(f32::EPSILON);
    let boxw = ICON.max(glyph);
    let iy = y + (ui.line(role.size, role.face.into()) - boxw) / 2.0;
    ui.icon(
        x - GAP_SMALL,
        iy,
        boxw,
        head.icon,
        ICON_GLYPH_SMALL,
        head.tone,
    );
    let lead = boxw + ICON_GAP - GAP_SMALL;
    let at = (x + lead, y, w - lead);
    let th = ui.showing(&head.title, |ui| {
        ui.wrap_as(at, role, Role::OnSurface, head.title.as_str())
    });
    th.max(line) + GAP
}

/// A label over its value, each wrapped, a rule under. Returns its height.
pub fn kv<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (key, value): (Shown<'_>, Shown<'_>),
    tone: Paint,
) -> f32 {
    ui.showing(&key, |ui| {
        ui.showing(&value, |ui| {
            let vy =
                ui.wrap_as((x, y, w), BODY_S, Role::OnSurfaceVariant, key.as_str()) + GAP_SMALL;
            let vh = ui.wrap_as((x, y + vy, w), BODY_M, tone, value.as_str());
            ui.rule(x, y + vy + vh + GAP_SMALL, w, Role::OutlineVariant);
            vy + vh + GAP_SMALL + GAP
        })
    })
}

/// The dialog that says what a lock does: a title, a line, rows of what happens to what, and its
/// actions. The rows are facts in the content's own tone.
pub fn kv_sheet<'s, A: Pressed>(
    head: Head<'s>,
    sub: Option<Shown<'s>>,
    rows: Vec<(Shown<'s>, Shown<'s>)>,
    foot: ButtonsModel<'s, A>,
    close: Close<A>,
    scroll: Anchor,
) -> DialogModel<'s, A> {
    use crate::content::Block;
    let mut blocks = Vec::new();
    if let Some(sub) = sub.filter(|s| !s.as_str().is_empty()) {
        blocks.push(Block::Para(faraday_molecules::flow_text::FlowText {
            runs: vec![(sub, false)],
            role: BODY_M,
        }));
    }
    for (label, value) in rows {
        blocks.push(Block::Fact {
            label,
            value,
            mono: false,
        });
    }
    DialogModel {
        sheet: SheetModel {
            head: Some(head),
            body: Content(blocks),
            foot,
            beside: None,
            close,
            scroll,
        },
        want: DIALOG_MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::button::Style;
    use faraday_atoms::motion::{ComponentId, Motion, MotionStore};
    use faraday_atoms::ui::testing::{P, canvas};
    use faraday_atoms::{Offered, Pointer, Theme};

    use crate::content::Block;

    /// The sheet's scroll, keyed by this anchor.
    const SCROLL: Anchor = Anchor {
        scope: "dialog",
        n: 1,
    };

    fn button(label: &'static str, style: Style, press: u8) -> ButtonModel<'static, P> {
        ButtonModel {
            label: Shown::plain(label),
            style,
            offered: Offered::Yes(P(press)),
            chosen: false,
            icon: None,
        }
    }

    /// A dialog whose body is `lines` headings and then a button, with Cancel at its foot.
    fn dialog_of(lines: usize) -> DialogModel<'static, P> {
        let mut blocks: Vec<Block<'static, P>> = (0..lines)
            .map(|_| Block::Heading(Shown::plain("A line of what the dialog says")))
            .collect();
        blocks.push(Block::Buttons(vec![button("Hold", Style::Outlined, 2)]));
        DialogModel {
            sheet: SheetModel {
                head: Some(Head {
                    icon: Glyph::Stick,
                    tone: Role::Warning.paint(),
                    title: Shown::plain("Save it?"),
                }),
                body: Content(blocks),
                foot: ButtonsModel::row(vec![button("Cancel", Style::Text, 1)]),
                beside: None,
                close: Close::Press(P(1)),
                scroll: SCROLL,
            },
            want: 360.0,
        }
    }

    /// Invariant: A dialog's action takes a press anywhere in its whole touch target, at any length of the dialog's body and however far the body is scrolled.
    /// Regression: A control of the body cut at the edge of what scrolls takes part of the action's target (main 046a47e7f)
    /// Owner: kit
    #[test]
    fn a_dialogs_action_keeps_its_whole_touch_target_however_its_body_is_scrolled() {
        let mut short = Vec::new();
        for compact in [true, false] {
            for lines in (0..14).step_by(2) {
                for offset in (0..240).step_by(48) {
                    let mut c = canvas(160);
                    let mut store = MotionStore::new();
                    let page = Anchor { scope: "", n: 0 };
                    store.set(
                        ComponentId(page, SCROLL),
                        Motion::Region {
                            offset: offset as f32,
                            velocity: 0.0,
                            stretch: 0.0,
                            extent: 0.0,
                            bar_shown_ms: 0,
                        },
                    );
                    let pointer = Pointer {
                        at: None,
                        down: false,
                        focused: None,
                        hovered: None,
                        pressed: None,
                        left: None,
                    };
                    let mut ui =
                        Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, false);
                    ui.compact = compact;
                    dialog(&dialog_of(lines), &mut ui, (0.0, 360.0, 320.0));
                    let floor = ui.px(ui.touch);
                    for hit in ui.finish().hits.iter().filter(|h| h.press == P(1)) {
                        if hit.target.w < floor || hit.target.h < floor {
                            short.push(format!(
                                "compact {compact}, {lines} lines, scrolled {offset}: Cancel's target {} x {}",
                                hit.target.w, hit.target.h
                            ));
                        }
                    }
                }
            }
        }
        assert!(short.is_empty(), "{short:#?}");
    }

    /// Invariant: On the small panel a sheet or dialog opens below the foot of its frame, is part way up after, and stands at its place after the slide's time; on a wide window and under Reduce motion it stands at its place at once.
    /// Regression: A bottom sheet drawn at rest in its first frame, so it never slides in; or one that slides on a wide window, where the dialog only blends.
    /// Owner: kit
    #[test]
    fn a_sheet_on_the_small_panel_slides_up_from_the_foot() {
        use faraday_atoms::motion::SLIDE_MS;
        use faraday_atoms::ui::testing::{at_rest, frame_in};
        // Where Cancel's hit is, none while it is wholly off the canvas, and how tall the canvas
        // is, in pixels.
        let cancel_y = |compact: bool, still: bool, store: &mut MotionStore, now: u64| {
            let mut c = canvas(160);
            let out = frame_in(&mut c, &at_rest(None), (store, now), |ui| {
                ui.compact = compact;
                ui.set_reduce_motion(still);
                dialog(&dialog_of(2), ui, (0.0, 360.0, 480.0));
            });
            let y = out
                .hits
                .iter()
                .find(|hit| hit.press == P(1))
                .map(|hit| hit.rect.y);
            store.keep_slides(&out.slides);
            (y, c.height())
        };
        let mut store = MotionStore::new();
        let (first, tall) = cancel_y(true, false, &mut store, 1_000);
        let (mid, _) = cancel_y(true, false, &mut store, 1_300);
        let (end, _) = cancel_y(true, false, &mut store, 1_000 + SLIDE_MS);
        let (mid, end) = (mid.expect("part way up"), end.expect("up"));
        assert!(
            first.is_none_or(|y| y >= tall),
            "below the frame's foot: {first:?} of {tall}"
        );
        assert!(end < mid && mid < tall, "{mid} then {end}");
        let mut still = MotionStore::new();
        assert_eq!(
            cancel_y(true, true, &mut still, 1_000).0,
            Some(end),
            "reduced"
        );
        let mut wide = MotionStore::new();
        let (at, _) = cancel_y(false, false, &mut wide, 1_000);
        assert!(
            at.is_some_and(|y| y < tall),
            "a dialog on a wide window is on the frame"
        );
        assert_eq!(cancel_y(false, false, &mut wide, 1_300).0, at, "no slide");
    }

    /// Invariant: A sheet's Cancel, Close or Keep going, the button whose press is the sheet's own close, is drawn outlined whatever style the sheet gave it, and a sheet held until it is answered has no ending to outline.
    /// Regression: Each sheet named its ending's style, and twenty-one drew it as a text button.
    /// Owner: kit
    #[test]
    fn a_sheets_ending_is_drawn_outlined_whatever_the_sheet_passes() {
        use faraday_atoms::ui::testing::{at_rest, frame};
        let drawn = |style: Style, close: Close<P>| {
            let mut m = dialog_of(0);
            m.sheet.foot = ButtonsModel::row(vec![button("Cancel", style, 1)]);
            m.sheet.close = close;
            let mut c = canvas(160);
            frame(&mut c, &at_rest(None), |ui| {
                dialog(&m, ui, (0.0, 360.0, 480.0));
            });
            c.pixels().rgba.to_vec()
        };
        let outlined = drawn(Style::Outlined, Close::Press(P(1)));
        assert_eq!(drawn(Style::Text, Close::Press(P(1))), outlined);
        assert_ne!(
            drawn(Style::Text, Close::Held),
            outlined,
            "text where nothing ends it"
        );
        assert_ne!(
            drawn(Style::Text, Close::Press(P(9))),
            outlined,
            "not the close's press"
        );
        assert_ne!(
            drawn(Style::Filled, Close::Press(P(1))),
            outlined,
            "a filled action stays"
        );
    }

    /// Invariant: A refused press's reason kept for the sheet's layer stands in the sheet's foot, above its buttons and under its body, and leaves the buttons their whole place; one kept for another layer is not drawn.
    /// Regression: A refusal on a sheet reached no screen, or its line overlapped Cancel.
    /// Owner: kit
    #[test]
    fn a_refused_press_on_a_sheet_stands_above_its_buttons() {
        use faraday_atoms::ui::testing::{at_rest, frame, ink_text_at};
        let drawn = |layer: u8| {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                ui.compact = true;
                ui.layer = 1;
                ui.set_refusal(Some(faraday_atoms::ui::Refusal {
                    layer,
                    on: faraday_atoms::Anchor {
                        scope: "sheet",
                        n: 0,
                    },
                    line: Shown::plain("Not now"),
                }));
                dialog(&dialog_of(2), ui, (0.0, 360.0, 480.0));
            });
            (ink_text_at(&c, "Not now"), out)
        };
        let (at, out) = drawn(1);
        let (_, y, _, h) = at.expect("the reason is drawn");
        let rect = |p: u8| {
            out.hits
                .iter()
                .find(|hit| hit.press == P(p))
                .expect("drawn")
                .rect
        };
        let (cancel, body) = (rect(1), rect(2));
        assert!(y + h <= cancel.y, "above Cancel: {y} {h} {cancel:?}");
        assert!(y >= body.y + body.h, "under the body: {y} {body:?}");
        assert!(
            drawn(0).0.is_none(),
            "the page's refusal is not the sheet's"
        );
    }
}
