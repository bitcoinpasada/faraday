//! The screen template: the navigation, the top app bar, the page, the sheets over it, the
//! on-screen keyboard, the snackbar and the tooltip (04 §4, §12.4). Its layouts: the small panel
//! (`Ui::compact`) has the page between the top app bar and the navigation bar at its foot, or
//! beside a rail; the wide window has the sidebar at its left and the page under the top app bar.
//! A strip of stick pills stands across the top where the model has one.

mod pills;
mod selftest;

pub use faraday_molecules::stick_pill::StickState;
pub use pills::{PillsModel, PillsPlace, StripPill};
pub use selftest::{SelftestFailed, draw_selftest_failed};

use faraday_atoms::button::ButtonModel;
use faraday_atoms::fab::FabModel;
use faraday_atoms::hits::Shape;
pub use faraday_atoms::ui::Refusal;
use faraday_atoms::{Anchor, FlowWay, Icon, Laid, Pressed, Shown, Ui};
use faraday_atoms::{Offered, Style};
use faraday_molecules::buttons::ButtonsModel;
use faraday_molecules::status::{self, BusyModel};
use faraday_organisms::keyboard::{self, KeyboardModel};
use faraday_organisms::menu::{self, MenuLine, MenuModel};
use faraday_organisms::nav::{
    self, BackLink, BarTool, HeadModel, More, NavModel, RailModel, SearchBarModel, SidebarModel,
    TopBarModel, WaysModel,
};
use faraday_organisms::snackbar::{self, OnShow, SnackbarModel, Tone};
use faraday_organisms::tooltip::{self, TipModel};
use faraday_tokens::dims::{
    APP_BAR_H, GAP, GAP_SMALL, GUIDE_STRIP_H, KEYBOARD_BUTTON, KEYBOARD_BUTTON_GLYPH,
    KEYBOARD_BUTTON_TIP, KEYBOARD_BUTTON_Y, MARGIN_COMPACT, MARGIN_WIDE, MENU_GAP,
    MODE_SHEET_WIDTH, NAV_BAR_H, RAIL_W, REFUSED_BAND_PAD, SEARCH_BAR_H, SEARCH_FIELD_MAX, TOUCH,
};
use faraday_tokens::palette::{Role, on_selected, selected_or};
use faraday_tokens::type_roles::TITLE_L;

/// Whether a display's window is one the navigation bar stands in: compact and not short
/// (`docs/LAYOUT.md` §2 on `main`; 06 §4.5). `by` is the Display scale times the text size's
/// factor (`docs/TEXT-SIZE.md` §4).
#[must_use]
pub fn bar_window(width: u16, height: u16, dpi: u16, by: f32) -> bool {
    use faraday_tokens::dims::{Window, WindowClass};
    let window = Window::of_px(width, height, dpi, by);
    window.class() == WindowClass::Compact && !window.short()
}

/// Whether a display's window is compact (under `WINDOW_MEDIUM` dp wide): the test `Ui::size_class`
/// makes of the canvas, for a page's owner that has to know it before the frame is drawn. `by` is
/// as for [`bar_window`].
#[must_use]
pub fn compact_window(width: u16, height: u16, dpi: u16, by: f32) -> bool {
    use faraday_tokens::dims::{Window, WindowClass};
    Window::of_px(width, height, dpi, by).class() == WindowClass::Compact
}

/// The window, `(width, height)` in the units the frame lays it out in, of a display `width` by
/// `height` pixels at `dpi` at the person's Display scale `scale_pct` percent: the size a sheet
/// over the whole window is drawn at, for an owner that has to know it before the frame is drawn.
#[must_use]
pub fn laid_window((width, height, dpi): (u16, u16, u16), scale_pct: u16) -> (f32, f32) {
    use faraday_tokens::dims::{Window, percent};
    let window = Window::of_px(width, height, dpi, percent(scale_pct));
    (window.width, window.height)
}

/// The open ⋮ menu's anchor: first of the sheets (04 K18), under every entry of `over`.
pub const MENU: Anchor = Anchor {
    scope: "faraday-templates.screen.menu",
    n: 1,
};

/// The open ⋮ menu's scroll.
const MENU_SCROLL: Anchor = Anchor {
    scope: "faraday-templates.screen.menu",
    n: 2,
};

/// The search the top app bar holds on the wide layout, with Home's first actions beside it. The
/// small panel's page draws its own (the menu-page template's).
pub struct BarSearch<'s, A> {
    /// The search bar model held in the top app bar.
    pub field: SearchBarModel<'s, A>,
    /// The ways in shown beside the search, if any.
    pub ways: Option<WaysModel<'s, A>>,
}

/// The sidebar's width, which the sidebar's model carries.
pub use faraday_tokens::dims::SIDEBAR_W;

/// The navigation a window gets, by its size (`docs/LAYOUT.md` §3; `main`'s `Nav::of`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    /// Compact and short (the Pi's panel): Home is the menu of places; no rail, no bar on it.
    Menu,
    /// Compact, not short, not low: the bar at the foot.
    Bar,
    /// Medium and expanded, and a low window that is not compact and short: the rail.
    Rail,
    /// From `WINDOW_SIDEBAR` (1280 dp) wide, not low: the sidebar.
    Sidebar,
}

/// The navigation of a display of `width` x `height` pixels at `dpi`, times `by`: the Display
/// scale times the text size's factor (`docs/TEXT-SIZE.md` §4).
pub fn nav_of(width: u16, height: u16, dpi: u16, by: f32) -> Nav {
    use faraday_tokens::dims::{Window, WindowClass};
    let window = Window::of_px(width, height, dpi, by);
    let class = window.class();
    if class == WindowClass::Compact && window.short() {
        Nav::Menu
    } else if window.has_sidebar() {
        Nav::Sidebar
    } else if class == WindowClass::Compact && !window.low() {
        Nav::Bar
    } else {
        Nav::Rail
    }
}

/// How a display holds Guide when it opens (`docs/LAYOUT.md` §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideFit {
    /// The page area beside the navigation holds the pane next to a flow's pair at its narrowest.
    Pane,
    /// The wide layout, too narrow for the pane: the strip at the window's foot.
    Strip,
    /// The small panel and the phone: the sheet.
    Sheet,
}

/// What a display of `width` x `height` pixels at `dpi`, times `by` (as [`nav_of`]), holds of
/// Guide: the area beside the sidebar or the rail against [`crate::panes::holds_guide`].
pub fn guide_fit(width: u16, height: u16, dpi: u16, by: f32) -> GuideFit {
    use faraday_tokens::dims::Window;
    let side = match nav_of(width, height, dpi, by) {
        Nav::Menu | Nav::Bar => return GuideFit::Sheet,
        Nav::Rail => RAIL_W,
        Nav::Sidebar => SIDEBAR_W,
    };
    let window = Window::of_px(width, height, dpi, by);
    if crate::panes::holds_guide(
        window.width - side,
        window.class() == faraday_tokens::dims::WindowClass::ExtraLarge,
    ) {
        GuideFit::Pane
    } else {
        GuideFit::Strip
    }
}

/// What stands at the window's left edge, beside the page.
pub enum Side<'s, R> {
    /// Nothing: the small panel's page is the whole width.
    None,
    /// The rail of a window of the rail's class (`RAIL_W` wide).
    Rail(RailModel<'s, R>),
    /// The wide window's sidebar (its own width).
    Sidebar(SidebarModel<'s, R>),
}

/// The on-screen keyboard: on the small panel it takes the foot and the page stands above it,
/// while a typed field is focused (04 §12.6.7, K20); its typing keys are the focused field's
/// route and no page builds a press for them. On the wide window it stands over the page's foot,
/// which keeps its height and is drawn `lift` units up to keep the focused field in view; it
/// rises there only while `up`, the product's state of the bar's keyboard button (K20).
pub struct Keyboard<'s, R> {
    /// The keyboard's keys and layout.
    pub model: KeyboardModel<'s, R>,
    /// How many units up the page's foot is drawn to keep the focused field in view.
    pub lift: f32,
    /// Up whether or not a typed field is focused (a keyboard of a page that is only a keypad).
    pub always: bool,
    /// Up on the wide layout, where the bar's keyboard button brought it up.
    pub up: bool,
    /// The wide window's keyboard button, its press and tip: the template adds it to the top
    /// app bar's tools while typing goes somewhere (K20). The small panel never has it.
    pub button: Option<(R, Shown<'s>)>,
}

impl<'s, R> Keyboard<'s, R> {
    /// The keyboard of a product's frame: it rises for a focused typed field, its kind is the
    /// field's, its typing keys are the field's route, and Shift and the symbol layer press
    /// `act`'s presses with the layers as the product keeps them.
    pub fn for_fields(
        done: Shown<'s>,
        keys: keyboard::Keys,
        act: fn(keyboard::OskPress) -> R,
    ) -> Keyboard<'s, R> {
        Keyboard {
            model: KeyboardModel {
                kind: keyboard::KeyboardKind::Passphrase,
                keys,
                compact: false,
                done,
                enabled: keyboard::ALL_KEYS,
                scramble: None,
                act: Some(act),
            },
            lift: 0.0,
            always: false,
            up: false,
            button: None,
        }
    }
}

/// A note that stays until it is closed or what it names is over (what was plugged in at start,
/// the keyboards waiting, a stick in the way): its words and how it stays.
pub struct Notice<'s, R> {
    /// The words of the note.
    pub text: Shown<'s>,
    /// How it stays and what closes it.
    pub stays: Stays<R>,
}

/// How a notice stays (04 §12.4).
pub enum Stays<R> {
    /// A ×, and nothing else closes it: Back and Escape pass it by (the keyboards waiting).
    Closed(R),
    /// A ×, and Back and Escape close it before any sheet, dialog or menu (the list of what was
    /// plugged in at start).
    Escaped(R),
    /// No ×, in the warning tone: it goes when what it names is over (a stick in the way).
    Warns,
}

/// The wide window's keyboard button, in the top row with its right edge at `right`: it brings
/// the docked keyboard up and puts it away. `shown` is whether the keyboard is up.
pub struct KeyboardButton<'s, R> {
    /// Whether shown.
    pub shown: bool,
    /// What a press sends.
    pub press: R,
    /// The tip shown with it, if any.
    pub tip: Shown<'s>,
    /// The x of the button's right edge.
    pub right: f32,
}

/// The screen template's model: the navigation, the top app bar with its pills, the busy line.
/// The template chooses the bar or, on the wide layout, none, by the room (04 V10).
pub struct FrameModel<'s, R> {
    /// The navigation: rail or sidebar.
    pub nav: NavModel<'s, R>,
    /// The top app bar and its pills.
    pub top: TopBarModel<'s, R>,
    /// The busy, if any.
    pub busy: Option<BusyModel<'s>>,
    /// The search in the top app bar, wide layout only.
    pub search: Option<BarSearch<'s, R>>,
    /// The rail or the sidebar.
    pub side: Side<'s, R>,
    /// The keyboard, where one is up.
    pub keyboard: Option<Keyboard<'s, R>>,
    /// The stick pills, in a strip or in the top app bar.
    pub pills: Option<PillsModel<'s, R>>,
    /// The button that floats over the page's foot on the one-column layouts, on the pages that
    /// hold no floating button of their own (Check, Wallets, Files, Vaults and Tools; Home
    /// declares its own): `docs/LAYOUT.md` §15. The template stands it and the page leaves its
    /// last row room above it.
    pub floating: Option<FabModel<'s, R>>,
    /// Where to report, every frame, whether the page stood the session pane (`Laid::Room`): the
    /// press when it did and the press when it did not, of the one that decides what stands in
    /// the pane's place (the sidebar's Scan, `docs/SESSION-PANE.md`).
    pub room: Option<(Anchor, R, R)>,
    /// The anchor of the sheet that only warns and is answered at once (the idle warning): the
    /// session pane's scan stands under it, read card and all, where any other sheet ends the
    /// scan (`docs/SESSION-PANE.md`, the scan in the pane).
    pub warning: Option<Anchor>,
    /// The tooltip on show (`Tips::model` over the anchors the last frame carried).
    pub tip: Option<TipModel<'s>>,
    /// The notices that stay, over the page and any sheet at the window's foot, the first lowest
    /// and the rest above it, the page's note above them all.
    pub notices: Vec<Notice<'s, R>>,
    /// The keyboard button of a wide window where a sheet has a field of its own.
    pub keyboard_button: Option<KeyboardButton<'s, R>>,
    /// The Pi's Home's head, drawn in the top app bar's place: the mark, the name and, off
    /// mainnet, the mode pill.
    pub head: Option<HeadModel<'s, R>>,
    /// The mode sheet the mode pill opens (`docs/MODES.md` §3): its title in `tip`, a row for
    /// each mode in `last`, the one in use chosen, Not now at its foot; `open` while the frame's
    /// stack holds it.
    pub mode: Option<More<'s, R>>,
    /// The menu Home's Start button opens (06 §4.5): New wallet, Restore, Spend from a backup in
    /// `last`, a popup under the button; `open` while the frame's stack holds it.
    pub start: Option<More<'s, R>>,
    /// A held app's frame (the holder draws the top app bar and the way in): no sidebar, rail,
    /// navigation bar or top app bar of its own, the page the whole window; the press is the
    /// holder's way back, the one Back and Escape take.
    pub held: Option<R>,
}

impl<'s, R> FrameModel<'s, R> {
    /// The frame of a page that stands alone (the failed self-test's): no destination, no bar
    /// control, no sheet, no notice, so no hit target but the page's own. `many` is the
    /// navigation's badge word, which nothing draws here.
    pub fn alone(many: Shown<'s>) -> Self {
        FrameModel {
            nav: NavModel {
                dests: Vec::new(),
                many,
            },
            top: TopBarModel {
                back: None,
                title: Shown::plain(""),
                pill: None,
                item_name: false,
                in_sheet: false,
                under: None,
                right: f32::MAX,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                choices: None,
                leave: None,
                close: None,
            },
            busy: None,
            search: None,
            side: Side::None,
            keyboard: None,
            pills: None,
            tip: None,
            floating: None,
            room: None,
            warning: None,
            notices: Vec::new(),
            keyboard_button: None,
            head: None,
            mode: None,
            start: None,
            held: None,
        }
    }
}

/// One destination a product declares for its rail or bar: what it shows, where a press goes and
/// whether its page is the one shown.
pub struct Destination<'s, R> {
    /// The destination's icon.
    pub icon: Icon,
    /// Its name.
    pub label: Shown<'s>,
    /// What a press sends.
    pub press: R,
    /// Its page is the one shown now.
    pub current: bool,
}

impl<'s, R> FrameModel<'s, R> {
    /// The destinations of a product that has only the rail or the bar (no sidebar, no Pi menu):
    /// the rail down the window's left, or, on a compact window, the bar at its foot. The
    /// template places and fills them, so no product builds a navigation model of its own (K8).
    pub fn destinations(
        &mut self,
        compact: bool,
        many: Shown<'s>,
        places: Vec<Destination<'s, R>>,
    ) {
        let dests: Vec<nav::Dest<'s, R>> = places
            .into_iter()
            .map(|d| nav::Dest {
                icon: d.icon.into(),
                label: d.label,
                offered: Offered::Yes(d.press),
                current: d.current,
                badge: nav::Badge::None,
                flows: 0,
                bar: true,
            })
            .collect();
        if compact {
            self.nav.dests = dests;
        } else {
            self.side = Side::Rail(RailModel {
                nav: NavModel { dests, many },
                under: Vec::new(),
                foot: Vec::new(),
                button: None,
                mark: false,
            });
        }
    }
}

/// The wide window's keyboard button as a bar tool (04 K20): only on the wide layout, and only
/// while typing goes somewhere (or the keyboard is a keypad's, `always`), lit while the keyboard
/// is up. It must stay on the bar: folded into the ⋮, its row would go a frame after the menu
/// opens (the menu clears the page's fields, so typing goes nowhere). No product's wide bar has
/// a ⋮ today.
fn keyboard_tool<'t, R: Pressed>(
    keyboard: Option<&Keyboard<'t, R>>,
    placed: usize,
    ui: &Ui<'_, R>,
) -> Option<BarTool<'t, R>> {
    let k = keyboard?;
    let (press, tip) = k.button.as_ref()?;
    if ui.compact || !(k.always || ui.typing().is_some()) {
        return None;
    }
    Some(BarTool {
        icon: Icon::Keyboard.into(),
        tip: tip.clone(),
        row: tip.clone(),
        press: press.clone(),
        lit: k.up,
        goes: u8::try_from(placed).unwrap_or(u8::MAX),
    })
}

/// The bar over a step flow (`docs/DESIGN.md` §4.1): its way back is the flow's Back, named after
/// the step before (on the first step, after the page the bar names, which Back leaves the flow
/// for); Cancel stands at its right end while the flow can be left, or on the compact layouts is
/// the ⋮'s first row, so the bar has one way out. Where the flow does not take Back, the page's
/// own way back stays.
fn flow_bar<'t, R: Pressed>(
    top: &TopBarModel<'t, R>,
    way: &'t FlowWay<R>,
    compact: bool,
) -> TopBarModel<'t, R> {
    let mut bar = top.clone();
    if let Some(press) = &way.back {
        bar.back = match (&way.before, &top.back) {
            (Some((name, phrase)), _) => Some(BackLink {
                name: name.clone(),
                phrase: phrase.clone(),
                tip: phrase.clone(),
                press: press.clone(),
            }),
            // The first step: named after where it leaves to, else the page's own way back.
            (None, own) => top.leave.as_ref().or(own.as_ref()).map(|to| BackLink {
                press: press.clone(),
                ..to.clone()
            }),
        };
    }
    if let Some((label, press)) = &way.cancel {
        match bar.more.as_mut().filter(|_| compact) {
            Some(more) => more.first.insert(
                0,
                MenuLine::Item(label.clone(), Offered::Yes(press.clone()), false),
            ),
            None => bar.cancel = Some((label.clone(), press.clone())),
        }
    }
    // Your choices, where no pane holds it: the bar's labelled text button after Cancel, or on
    // the small panel an icon tool before the others, its tooltip and its menu row the same words.
    if let Some((tip, press, true)) = &way.choices {
        bar.choices = Some((tip.clone(), press.clone()));
    } else if let Some((tip, press, false)) = &way.choices {
        bar.tools.insert(
            0,
            BarTool {
                icon: Icon::List.into(),
                tip: tip.clone(),
                row: tip.clone(),
                press: press.clone(),
                lit: false,
                goes: 0,
            },
        );
        for tool in bar.tools.iter_mut().skip(1) {
            tool.goes = tool.goes.saturating_add(1);
        }
    }
    bar
}

/// The room the page has, `(width, height)` in units, read inside the body closure of [`draw`]:
/// the area between the top app bar and what stands at the foot.
pub fn page_room<A: Pressed>(ui: &Ui<'_, A>) -> (f32, f32) {
    let c = ui.seen_clip();
    (c.w as f32 / ui.f, c.h as f32 / ui.f)
}

/// How Guide stands beside the page: the pane at the area's right edge, or, in a window too
/// narrow for the pane, the strip at the window's foot that opens to the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideKind {
    /// The supporting pane (`docs/LAYOUT.md` §6) at the place [`crate::panes::guide_place`]
    /// gives it; the page's panes stand left of its room.
    Pane,
    /// The strip pinned at the window's foot, `GUIDE_STRIP_H` tall across the page area.
    Strip,
}

/// What draws Guide in the form and the box `(x, y, w, h)` the screen template gives it, in the
/// page's own coordinates for the pane and the area's for the strip.
pub type GuideDraw<'a, R> = &'a dyn Fn(&mut Ui<'_, R>, GuideKind, (f32, f32, f32, f32));

/// Guide's form where the page area `area_w` wide stands it: the pane where the area holds it
/// with the pair at its narrowest, the strip at the foot where it does not, neither on the small
/// panel or in a held app (`narrow`).
fn stand_guide<'a, R: Pressed>(
    guide: Option<(GuideKind, GuideDraw<'a, R>)>,
    area_w: f32,
    narrow: bool,
    xl: bool,
) -> Option<(GuideKind, GuideDraw<'a, R>)> {
    let (kind, draw) = guide.filter(|_| !narrow)?;
    if kind == GuideKind::Pane && !crate::panes::holds_guide(area_w, xl) {
        return Some((GuideKind::Strip, draw));
    }
    Some((kind, draw))
}

/// Draws Guide in the box `at` in its form; the strip takes the presses of what it covers.
fn draw_guide<R: Pressed>(
    ui: &mut Ui<'_, R>,
    guide: Option<(GuideKind, GuideDraw<'_, R>)>,
    at: (f32, f32, f32, f32),
) {
    let Some((kind, draw)) = guide else {
        return;
    };
    if kind == GuideKind::Strip {
        let band = ui.rect(at.0, at.1, at.2, at.3);
        ui.cover_presses(band);
    }
    draw(ui, kind, at);
}

/// The height the strip takes from the page area's foot; none for the pane.
fn guide_strip_h(kind: GuideKind) -> f32 {
    if kind == GuideKind::Strip {
        GUIDE_STRIP_H
    } else {
        0.0
    }
}

/// A refused press on a page with no foot of its own: its reason pinned at the foot of the page
/// area (`area` is its width, top and height), over the page on its surface, taking the presses
/// of the controls it covers.
fn draw_page_refusal<R: Pressed>(ui: &mut Ui<'_, R>, page: Anchor, oy: f32, area: (f32, f32, f32)) {
    let (area_w, top, page_h) = area;
    ui.refusal_shows(0, page);
    if let Some(line) = ui.take_refusal(0) {
        ui.oy = oy;
        let lw = area_w - 2.0 * MARGIN_COMPACT;
        let bh = status::refused_band_height(&line, ui, lw);
        let y = top + page_h - bh + REFUSED_BAND_PAD;
        ui.fill(0.0, y - REFUSED_BAND_PAD, area_w, bh, 0.0, Role::Surface);
        let band = ui.rect(0.0, y - REFUSED_BAND_PAD, area_w, bh);
        ui.cover_presses(band);
        status::draw_refused(&line, ui, (MARGIN_COMPACT, y, lw));
    }
}

/// The sheets, the lowest first: each frosts what is under it and takes the presses alone, but
/// the scan that stands in the session pane's place, which is the page's and takes none of a
/// sheet's scrim or layer (`docs/SESSION-PANE.md`, the scan in the pane). Where only the
/// `warning` sheet stands over the page the scan is drawn first, so that the warning frosts it
/// and takes its presses and the scan goes on; where another sheet stands the scan is drawn
/// after them, finds a sheet over the page (`Ui::sheets_drawn`) and stands aside for it.
fn draw_sheets<R: Pressed, O>(
    over: &[(Anchor, O)],
    warning: Option<Anchor>,
    draw_over: &impl Fn(&O, &mut Ui<'_, R>),
    ui: &mut Ui<'_, R>,
) {
    let pane = |id: &Anchor| *id == faraday_atoms::motion::PANE_SCAN;
    let warns_alone = over
        .iter()
        .filter(|(id, _)| !pane(id))
        .all(|(id, _)| Some(*id) == warning);
    let scan = || over.iter().filter(|(id, _)| pane(id));
    if warns_alone {
        for (_, sheet) in scan() {
            draw_over(sheet, ui);
        }
    }
    for (id, sheet) in over.iter().filter(|(id, _)| !pane(id)) {
        ui.clear_hits();
        ui.backdrop(*id);
        ui.add_sheet(*id);
        ui.layer += 1;
        ui.refusal_shows(ui.layer, *id);
        draw_over(sheet, ui);
    }
    if !warns_alone {
        for (_, sheet) in scan() {
            draw_over(sheet, ui);
        }
    }
}

/// Lays whether the page stood the session pane this frame, if the frame asks (`FrameModel::room`).
fn lay_room<R: Pressed>(frame: &FrameModel<'_, R>, ui: &mut Ui<'_, R>) {
    if let Some((id, stood, not)) = &frame.room {
        let room = ui.session_pane_box().is_some();
        ui.laid_press(
            *id,
            Laid::Room(room),
            if room { stood.clone() } else { not.clone() },
        );
    }
}

/// Draws the frame: the page's anchor, the page under the sheets, the sheets over it (each with
/// its anchor, the lowest first), the keyboard, the note on show and the tooltip. A sheet's
/// presses are the only ones taken: what is under it is frosted and its hits are cleared.
#[expect(
    clippy::too_many_arguments,
    reason = "the frame's parts are the screen template's model, each in its own argument (04 §4)"
)]
pub fn draw<'s, R: Pressed, O>(
    page: Anchor,
    frame: &FrameModel<'s, R>,
    ui: &mut Ui<'_, R>,
    body: impl FnOnce(&mut Ui<'_, R>),
    over: &[(Anchor, O)],
    draw_over: impl Fn(&O, &mut Ui<'_, R>),
    note: Option<(&SnackbarModel<'s>, OnShow<R>)>,
    refused: Option<Refusal>,
    guide: Option<(GuideKind, GuideDraw<'_, R>)>,
) {
    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
    ui.set_page(page);
    // The last refused press's reason, for the template of the layer pressed to take and draw
    // at its foot: a step's card, a sheet's, else the page area's below (04 §12.6.2, V26).
    ui.set_refusal(refused);
    ui.clear(Role::Surface);

    // A held app has no frame of its own beside the page and above it.
    let held = frame.held.is_some();
    let side_w = match &frame.side {
        _ if held => 0.0,
        Side::None => 0.0,
        Side::Rail(_) => RAIL_W,
        Side::Sidebar(s) => s.w,
    };
    let area_w = w - side_w;
    // The strip of pills across the top of the page's room, beside the rail or sidebar, which
    // keeps its edge's line to the window's top; everything else of the page stands below it.
    let strip = frame
        .pills
        .as_ref()
        .map_or(0.0, |p| pills::strip_height(p, ui, area_w));
    // The keyboard rises on the small panel while a typed field is focused, and on the wide
    // window while the bar's keyboard button has it up (K20), of the kind
    // that field takes: the runtime lends what the last frame's focused field took, so the page
    // is given what that keyboard leaves before it is drawn.
    let osk = frame.keyboard.as_ref().filter(|k| {
        k.always
            || (ui.compact && ui.typing().is_some())
            || (!ui.compact && k.up && ui.typing().is_some())
    });
    let kb_kind = osk.map(|k| keyboard::kind_for(k.model.kind, ui.typing()));
    let kb_h = kb_kind.map_or(0.0, |kind| keyboard::height(kind, ui.compact));
    // The small panel's keyboard takes the foot, so the page stands above it; the wide one
    // stands over the page.
    let kb_foot = if ui.compact { kb_h } else { 0.0 };
    if osk.is_some() && !ui.compact {
        ui.keyboard_stands_at(h - kb_h);
    }

    // What stands at the foot, under the page: the navigation bar on the small panel (not while
    // the keyboard takes the foot), then the busy line.
    let bar_h = if !held && ui.compact && kb_h == 0.0 && !frame.nav.dests.is_empty() {
        NAV_BAR_H
    } else {
        0.0
    };
    let busy_h = frame
        .busy
        .as_ref()
        .map_or(0.0, |_| status::busy_height(ui) + MENU_GAP);
    let top = if held { 0.0 } else { APP_BAR_H };
    let guide = stand_guide(guide, area_w, ui.compact || held, ui.session_pane_xl());
    let pane = guide.filter(|(kind, _)| *kind == GuideKind::Pane);
    let strip_h = guide.map_or(0.0, |(kind, _)| guide_strip_h(kind));
    let page_h = (h - strip - kb_foot - bar_h - busy_h - strip_h - top).max(0.0);

    // The page, under the top app bar, which the page scrolls under, beside the rail or sidebar.
    let (ox, oy) = (ui.ox, ui.oy);
    let lift = osk.map_or(0.0, |k| k.lift);
    ui.ox = ox + side_w;
    ui.oy = oy + strip;
    let clip = ui.rect(0.0, top, area_w, page_h);
    ui.c.push_clip(clip);
    ui.oy += top - if ui.compact { 0.0 } else { lift };
    ui.anchor(page);
    ui.stand_guide(pane.is_some());
    ui.set_floating_room(ui.compact && frame.floating.is_some());
    body(ui);
    ui.set_floating_room(false);
    lay_room(frame, ui);
    // It is drawn last of the page, over what scrolled under it: its whole target is its own.
    if let (true, Some(button)) = (ui.compact, &frame.floating) {
        faraday_atoms::fab::draw(button, ui, (area_w - MARGIN_WIDE, page_h - MARGIN_WIDE));
    }
    ui.stand_guide(false);
    // Guide's pane slides in from the area's right edge as the menu pane's edge moves left with
    // it (F352 point 3); closed, it leaves its slide to begin again.
    let (gx, gy, gw, gh) = crate::panes::guide_place((0.0, area_w, page_h));
    let came = if pane.is_some() {
        ui.slid_in(faraday_atoms::motion::GUIDE_SLIDE)
    } else {
        1.0
    };
    draw_guide(ui, pane, (gx + (1.0 - came) * (area_w - gx), gy, gw, gh));
    ui.c.pop_clip();
    // A step flow drawn hands its Back and Cancel to the bar, and the mouse's forward button to
    // the step Back left (`docs/FLOW-CONTAINER.md` §2).
    let way = ui.take_flow_way();
    if let Some(again) = way.as_ref().and_then(|w| w.again.clone()) {
        ui.forward(again);
    }
    let flow_top = way
        .as_ref()
        .map(|way| flow_bar(&frame.top, way, ui.compact));
    let bar = flow_top.as_ref().unwrap_or(&frame.top);
    // The wide window's keyboard button joins the bar's tools where typing goes somewhere (K20).
    let with_button;
    let bar = match keyboard_tool(frame.keyboard.as_ref(), bar.tools.len(), ui) {
        Some(tool) => {
            let mut b = bar.clone();
            b.tools.push(tool);
            with_button = b;
            &with_button
        }
        None => bar,
    };
    // A refused press on a page with no foot of its own (not a step flow, which took it or, on
    // another step, dropped it): its reason stands pinned at the foot of the page area, over the
    // page on its surface, which takes the presses of the controls it covers.
    draw_page_refusal(ui, page, oy + strip, (area_w, top, page_h));

    if let Some(busy) = &frame.busy {
        let y = h - strip - kb_foot - bar_h - busy_h + MENU_GAP / 2.0;
        ui.oy = oy + strip;
        status::draw_busy(busy, ui, (MARGIN_COMPACT, y, area_w - 2.0 * MARGIN_COMPACT));
    }
    // The strip stands over the foot of the page area, above the busy line and the navigation
    // bar, and takes the presses of what it covers.
    ui.oy = oy + strip;
    let y = h - strip - kb_foot - bar_h - busy_h - strip_h;
    draw_guide(
        ui,
        guide.filter(|(kind, _)| *kind == GuideKind::Strip),
        (0.0, y, area_w, strip_h),
    );
    ui.ox = ox;
    ui.oy = oy + strip;
    if let Some(back) = &frame.held {
        ui.back(back.clone());
    }
    if bar_h > 0.0 {
        nav::draw_bar(&frame.nav, ui, (h - strip - kb_foot - bar_h, w));
    }
    // The rail's and the sidebar's edge runs the window's whole height, the strip beside it.
    ui.oy = oy;
    match &frame.side {
        _ if held => {}
        Side::None => {}
        Side::Rail(r) => nav::draw(r, ui, h),
        Side::Sidebar(s) => nav::draw_sidebar(s, ui, h),
    }
    ui.oy = oy + strip;

    // The top app bar over the page, the search in it on the wide layout, the pills in it where
    // they stand there.
    ui.ox = ox + side_w;
    let taken = frame.pills.as_ref().map_or(0.0, |p| pills::bar_room(p, ui));
    let actions = if let (false, Some(head)) = (held, &frame.head) {
        nav::fill_behind(bar, ui, (0.0, area_w, APP_BAR_H));
        // Where the bar's actions share the bar with the head, the name ends before them.
        let head_w = if head.bar {
            nav::draw_actions(bar, ui, area_w, taken) + MARGIN_COMPACT
        } else {
            area_w
        };
        nav::draw_head(head, ui, (nav::HEAD_Y, head_w));
        None
    } else if !held {
        Some(nav::draw_top_less(bar, ui, area_w, taken).1)
    } else {
        None
    };
    if let (false, false, Some(search), Some(ends)) = (held, ui.compact, &frame.search, actions) {
        let back = if bar.back.is_some() { 48.0 } else { 0.0 };
        let name = ui.measure_as(TITLE_L, bar.title.as_str());
        // The group stands between the name and the mode pill, which ends the title's line before
        // the actions.
        let from = MARGIN_COMPACT + back + name + MENU_GAP;
        let to = ends - nav::pill_room(bar, ui) - taken - GAP_SMALL;
        // Where the pair stands the first actions are the menu pane's (F350 point 10) and the bar
        // holds the search alone; on one column they stand beside it.
        let pair = crate::panes::fixed(area_w, ui.session_pane_xl(), false).is_some();
        nav::draw_group(
            &search.field,
            search.ways.as_ref().filter(|_| !pair),
            ui,
            ((from, to), area_w / 2.0),
            ((APP_BAR_H - SEARCH_BAR_H) / 2.0, SEARCH_FIELD_MAX),
        );
    }
    if let Some(p) = frame
        .pills
        .as_ref()
        .filter(|p| matches!(p.place, PillsPlace::Bar { .. }))
    {
        pills::draw(p, ui, area_w);
    }
    // The strip, over the page and under any sheet, which frosts it.
    ui.ox = ox;
    ui.oy = oy;
    if let Some(p) = frame
        .pills
        .as_ref()
        .filter(|p| matches!(p.place, PillsPlace::Strip))
    {
        ui.ox = ox + side_w;
        pills::draw(p, ui, area_w);
        ui.ox = ox;
    }

    let first = ui.layer;
    bar_menus(
        ui,
        (w, h),
        (ox, oy),
        (bar, [frame.mode.as_ref(), frame.start.as_ref()]),
    );
    // On the small panel the keyboard takes the foot under the sheets too: a dialog with a field
    // of its own stands above it, its actions within reach (04 §12.6.7).
    if osk.is_some() && ui.compact && !over.is_empty() {
        ui.keyboard_stands_at(h - kb_h);
    }
    draw_sheets(over, frame.warning, &draw_over, ui);
    // The window's own close stays pressable over a menu or a sheet, as a title bar's does
    // (F266): their scrim cleared its hit, so it is drawn again over them.
    if !held && ui.layer > first {
        ui.ox = ox + side_w;
        ui.oy = oy + strip;
        nav::draw_close(bar, ui, area_w, true);
    }
    // The field of the top layer typing goes to, the one the focus ring is on before the one
    // drawn focused: none over a sheet with no field of its own.
    let route = ui.typing_field();
    // A sheet with a field of its own: the keyboard button stays within reach, over it.
    let wanted = !held && ui.layer > first && route.is_some();
    keyboard_over_sheets(frame, (bar, wanted), ui, (ox, oy + strip), (side_w, area_w));
    // The keyboard over everything the page and its sheets drew, at the foot of the page's area:
    // the keys of that field, so none over a sheet with no field of its own (04 §12.6.7).
    if let (Some(k), Some(kind)) = (osk, kb_kind)
        && (k.always || route.is_some())
    {
        let from = ui.hits_drawn();
        keyboard::draw(
            &k.model,
            ui,
            (side_w, h - kb_h, area_w),
            (kind, route.as_ref().map(|(_, keys)| keys)),
        );
        if let Some((field, _)) = route {
            ui.keyboard_types_into(field, from);
        }
    }
    // The notices that stay, over the page and any sheet at the foot of the window (above the
    // keyboard), the first lowest; the page's note above them. One Back and Escape close is drawn
    // last of all, so it is the top layer's close (04 V29).
    ui.ox = ox;
    ui.oy = oy;
    let mut notices_foot = h - kb_h;
    for n in &frame.notices {
        let m = SnackbarModel {
            text: n.text.clone(),
        };
        let (close, tone) = match &n.stays {
            Stays::Closed(r) | Stays::Escaped(r) => (Some(r.clone()), Tone::Plain),
            Stays::Warns => (None, Tone::Warning),
        };
        notices_foot -= snackbar::draw_held(&m, ui, (0.0, w, notices_foot), close, tone);
        if let Stays::Escaped(r) = &n.stays {
            ui.close(faraday_atoms::Close::Press(r.clone()));
        }
    }
    if let Some((bar, on)) = note {
        let mut foot = (h - kb_foot - bar_h - busy_h).min(notices_foot);
        // A toast stands above the floating button, as Material places it, not over it.
        if let Some((_, top, _, _)) = ui.fab_at {
            foot = foot.min(top);
        }
        snackbar::draw_timed(bar, ui, (side_w, area_w, foot), on);
    }
    // The tooltip the frame names, else the one the runtime lends for what the pointer, the
    // keyboard or a finger rests on.
    if let Some(tip) = frame.tip.clone().or_else(|| ui.tip()) {
        tooltip::draw(&tip, ui);
    }
}

/// The bar's menus, the lowest of the sheets, one at a time: the ⋮'s rows before the tools that
/// went in, those tools' rows and the rows after them; the power button's, a popup under the
/// button on a wide window (F304); the mode pill's sheet. `origin` is where the window's own
/// coordinates begin.
fn bar_menus<R: Pressed>(
    ui: &mut Ui<'_, R>,
    (w, h): (f32, f32),
    (ox, oy): (f32, f32),
    (bar, [mode, start]): (&TopBarModel<'_, R>, [Option<&More<'_, R>>; 2]),
) {
    ui.ox = ox;
    ui.oy = oy;
    if let Some(more) = bar.more.as_ref().filter(|m| m.open) {
        let mut lines = more.first.clone();
        if let (true, Some((label, press))) = (nav::choices_went(ui), &bar.choices) {
            lines.push(MenuLine::Item(
                label.clone(),
                Offered::Yes(press.clone()),
                false,
            ));
        }
        for i in nav::went_in(bar, ui) {
            let tool = &bar.tools[i];
            lines.push(MenuLine::Item(
                tool.row.clone(),
                Offered::Yes(tool.press.clone()),
                false,
            ));
        }
        lines.extend(more.last.iter().cloned());
        bar_menu(ui, (w, h), (more, lines, Icon::Ellipsis), None, None);
    }
    if let Some(power) = bar.power.as_ref().filter(|m| m.open) {
        let lines = power.first.iter().chain(&power.last).cloned().collect();
        let place = ui.anchored(nav::POWER_BUTTON);
        bar_menu(ui, (w, h), (power, lines, Icon::Power), Some(place), None);
    }
    if let Some(start) = start.filter(|m| m.open) {
        let lines = start.first.iter().chain(&start.last).cloned().collect();
        let place = ui.anchored(nav::START_BUTTON);
        // A popup under the button at every window size, the compact ones too (HOME §6).
        let compact = std::mem::replace(&mut ui.compact, false);
        bar_menu(ui, (w, h), (start, lines, Icon::Wallet), Some(place), None);
        ui.compact = compact;
    }
    if let Some(mode) = mode.filter(|m| m.open) {
        let lines = mode.first.iter().chain(&mode.last).cloned().collect();
        // A sheet centred at the Load sheet's width on a wide window (`docs/MODES.md` §3).
        bar_menu(
            ui,
            (w, h),
            (mode, lines, Icon::Warning),
            None,
            Some(MODE_SHEET_WIDTH),
        );
    }
}

/// One of the bar's menus as the lowest sheet (04 K18): a sheet with its way out at its foot, or,
/// where `popup` names the place of the button it came from (`None` there: no popup, `Some(None)`:
/// its button was not drawn) and the window is not compact, Material's popup under that button;
/// `sheet_cap`, the widest the sheet stands where the window is not compact.
fn bar_menu<R: Pressed>(
    ui: &mut Ui<'_, R>,
    (w, h): (f32, f32),
    (more, lines, icon): (&More<'_, R>, Vec<MenuLine<'_, R>>, Icon),
    popup: Option<Option<(i32, i32, i32, i32)>>,
    sheet_cap: Option<f32>,
) {
    let popped = popup.is_some() && !ui.compact;
    let model = MenuModel {
        title: (!popped).then(|| more.tip.clone()),
        icon: icon.into(),
        lines,
        at: None,
        anchor: popup.flatten(),
        cancel: ButtonsModel::row(vec![ButtonModel {
            label: more.close_label.clone(),
            style: Style::Tonal,
            offered: Offered::Yes(more.close.clone()),
            chosen: false,
            icon: None,
        }]),
        beside: Some(more.close.clone()),
        close: faraday_atoms::Close::Press(more.close.clone()),
        scroll: MENU_SCROLL,
    };
    ui.clear_hits();
    // A popup frosts nothing: the page under it is left as it is, out of reach.
    if !popped {
        ui.backdrop(MENU);
    }
    ui.add_sheet(MENU);
    ui.layer += 1;
    ui.refusal_shows(ui.layer, MENU);
    if popped {
        menu::draw(&model, ui, (w, h));
    } else {
        menu::draw_sheet_within(&model, ui, (w, h), sheet_cap);
    }
}

/// The keyboard button over a sheet with a field of its own, which the scrim covers the bar under:
/// the product's own where it places one; else, where `wanted` (a sheet over the page whose field
/// typing goes to), the wide bar's button drawn again in the top row,
/// left of the window's close (`main`'s `wide_keyboard_button`), so a window with no physical
/// keyboard can bring the keys up for the dialog's field (K20).
fn keyboard_over_sheets<R: Pressed>(
    frame: &FrameModel<'_, R>,
    (bar, wanted): (&TopBarModel<'_, R>, bool),
    ui: &mut Ui<'_, R>,
    (ox, oy): (f32, f32),
    (side_w, area_w): (f32, f32),
) {
    if let Some(b) = &frame.keyboard_button {
        ui.ox = ox;
        keyboard_button(b, ui);
        return;
    }
    let Some(tool) = keyboard_tool(frame.keyboard.as_ref(), 0, ui).filter(|_| wanted) else {
        return;
    };
    ui.ox = ox + side_w;
    ui.oy = oy;
    let end = if bar.close.is_some() {
        area_w - TOUCH - GAP
    } else {
        area_w
    };
    let b = KeyboardButton {
        shown: tool.lit,
        press: tool.press,
        tip: tool.tip,
        right: end - GAP_SMALL,
    };
    keyboard_button(&b, ui);
}

/// The wide window's keyboard button: a circle in the top row, its right edge at the model's
/// `right`, filled and edged in the selected tone while the keyboard is up.
fn keyboard_button<R: Pressed>(b: &KeyboardButton<'_, R>, ui: &mut Ui<'_, R>) {
    let (s, y) = (KEYBOARD_BUTTON, KEYBOARD_BUTTON_Y);
    let x = b.right - s;
    let tint = if b.shown {
        Role::SecondaryContainer
    } else {
        Role::Surface
    };
    ui.fill(x, y, s, s, s / 2.0, tint);
    ui.stroke(
        x,
        y,
        s,
        s,
        s / 2.0,
        selected_or(b.shown, Role::OutlineVariant),
    );
    ui.press(
        Shape::new(x, y, s, s, s / 2.0),
        Role::OnSurface.paint(),
        b.press.clone(),
    );
    ui.icon(
        x,
        y,
        s,
        Icon::Keyboard,
        KEYBOARD_BUTTON_GLYPH,
        on_selected(b.shown, Role::OnSurfaceVariant),
    );
    ui.tip_plain(
        (
            x - KEYBOARD_BUTTON_TIP,
            y - KEYBOARD_BUTTON_TIP,
            s + 2.0 * KEYBOARD_BUTTON_TIP,
            s + 2.0 * KEYBOARD_BUTTON_TIP,
        ),
        &b.press,
        b.tip.as_str(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::Shown;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame, frame_in, ink_text_at};
    use faraday_organisms::nav::Dest;

    /// Invariant: The navigation reads the window at its text size and Display scale: a 1280 × 800 window at 160 dpi has the sidebar at Standard and the rail at Larger, a 1920 × 1080 one keeps the sidebar at Larger, Display scale 200 % on 1280 × 800 takes the rail, and a 1279 dp window has the rail where 1280 dp has the sidebar, and the Pi's 480 × 640 panel at 286 dpi is the menu at every text size.
    /// Regression: The window's class reads its pixels at a density of one, or leaves the text size out, so Larger text runs past a sidebar's room, or the Pi's panel takes a bar it has no room for.
    /// Owner: kit
    #[test]
    fn the_navigation_steps_down_at_larger_text_and_a_larger_scale() {
        assert!(matches!(nav_of(1280, 800, 160, 1.0), Nav::Sidebar));
        assert!(matches!(nav_of(1280, 800, 160, 1.4), Nav::Rail));
        assert!(matches!(nav_of(1920, 1080, 160, 1.4), Nav::Sidebar));
        assert!(matches!(nav_of(1280, 800, 160, 2.0), Nav::Rail));
        // The sidebar starts at 1280 dp: a 1200 to 1279 dp window keeps the rail.
        assert!(matches!(nav_of(1279, 800, 160, 1.0), Nav::Rail));
        assert!(matches!(nav_of(1200, 800, 160, 1.0), Nav::Rail));
        assert!(matches!(nav_of(1280, 800, 160, 1.0), Nav::Sidebar));
        for by in [1.0, 1.2, 1.4] {
            assert!(matches!(nav_of(480, 640, 286, by), Nav::Menu));
        }
    }

    fn model<'s>(title: &'static str, dests: usize) -> FrameModel<'s, P> {
        FrameModel {
            nav: NavModel {
                dests: (0..dests)
                    .map(|i| Dest {
                        icon: faraday_atoms::Icon::SEARCH.into(),
                        label: Shown::plain("Home"),
                        offered: faraday_atoms::Offered::Yes(P(i as u8)),
                        current: i == 0,
                        badge: nav::Badge::None,
                        flows: 0,
                        bar: true,
                    })
                    .collect(),
                many: Shown::plain("999+"),
            },
            top: TopBarModel {
                back: None,
                title: Shown::plain(title),
                pill: None,
                item_name: false,
                in_sheet: false,
                under: None,
                right: 640.0,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                choices: None,
                leave: None,
                close: None,
            },
            busy: None,
            search: None,
            side: Side::None,
            keyboard: None,
            pills: None,
            tip: None,
            floating: None,
            room: None,
            warning: None,
            notices: Vec::new(),
            keyboard_button: None,
            head: None,
            mode: None,
            start: None,
            held: None,
        }
    }

    fn anchor(n: u32) -> Anchor {
        Anchor { scope: "t", n }
    }

    /// A page under its own way back (P(10)) and a ⋮ (P(20)) with one row of its own (P(21)), open
    /// where `open`, drawn with a step flow's ways recorded as the flow template records them:
    /// Back P(3) named after `before`, Cancel P(4) and the forward button's P(5); where `leave`,
    /// the frame names Home as where the flow leaves to. Returns the frame and the way back's
    /// phrase it drew.
    fn flow_frame(
        compact: bool,
        open: bool,
        before: Option<&'static str>,
        leave: bool,
    ) -> (faraday_atoms::frame_out::FrameOut<P>, Option<&'static str>) {
        let mut c = faraday_atoms::ui::testing::canvas_sized(160, (900, 600));
        let mut m = model("Make a new wallet", 0);
        m.top.right = f32::MAX;
        m.top.back = Some(BackLink {
            name: Shown::plain("Wallets"),
            phrase: Shown::plain("Back to Wallets"),
            tip: Shown::plain("Back to Wallets"),
            press: P(10),
        });
        m.top.more = Some(nav::More {
            press: P(20),
            tip: Shown::plain("More"),
            open,
            first: Vec::new(),
            last: vec![MenuLine::Item(
                Shown::plain("Settings"),
                Offered::Yes(P(21)),
                false,
            )],
            close: P(22),
            close_label: Shown::plain("Close"),
        });
        m.top.leave = leave.then(|| BackLink {
            name: Shown::plain("Home"),
            phrase: Shown::plain("Back to Home"),
            tip: Shown::plain("Back to Home"),
            press: P(11),
        });
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = compact;
            draw(
                anchor(1),
                &m,
                ui,
                |ui| {
                    ui.flow_way(FlowWay {
                        before: before.map(|name| {
                            (
                                Shown::plain(name).kept(),
                                Shown::plain("Back to Kind").kept(),
                            )
                        }),
                        back: Some(P(3)),
                        cancel: Some((Shown::plain("Cancel").kept(), P(4))),
                        again: Some(P(5)),
                        choices: None,
                    });
                },
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                None,
                None,
            );
        });
        let phrase = ["Back to Kind", "Back to Wallets", "Back to Home"]
            .into_iter()
            .find(|p| ink_text_at(&c, p).is_some());
        (out, phrase)
    }

    /// Invariant: Over a step flow the top app bar's way back is the flow's Back, named after the step before (on the first step, after the page the bar names, or the page the flow was first begun from where the frame names one), and the mouse's back and forward buttons press the flow's Back and its step Back left; Cancel stands on the bar, or on the compact layouts is the ⋮'s first row and not on the bar.
    /// Regression: The bar's way back left the page from a later step, so Back skipped every step before; or Cancel stood on the compact bar beside the chevron, two ways out where Material's small bar has one.
    /// Owner: kit
    #[test]
    fn a_flows_back_and_cancel_are_the_bars() {
        let (out, phrase) = flow_frame(false, false, Some("Kind"), false);
        assert_eq!(out.back.as_ref().map(|b| b.0), Some(P(3)));
        assert_eq!(out.forward, Some(P(5)));
        assert_eq!(phrase, Some("Back to Kind"), "named after the step before");
        let cancel = out.hits.iter().find(|h| h.press == P(4)).expect("Cancel");
        assert!(cancel.rect.y < 64, "on the bar: {}", cancel.rect.y);
        // The first step: Back leaves the flow, named as the page the bar names.
        let (out, phrase) = flow_frame(false, false, None, false);
        assert_eq!(out.back.as_ref().map(|b| b.0), Some(P(3)));
        assert_eq!(phrase, Some("Back to Wallets"));
        // A flow opened again from another page leaves to where it was first begun: named so on
        // its first step, the step before still named on a later one.
        let (out, phrase) = flow_frame(false, false, None, true);
        assert_eq!(out.back.as_ref().map(|b| b.0), Some(P(3)));
        assert_eq!(phrase, Some("Back to Home"));
        let (_, phrase) = flow_frame(false, false, Some("Kind"), true);
        assert_eq!(phrase, Some("Back to Kind"));
        // The compact layouts: Cancel is the ⋮'s first row, the bar keeps the chevron alone.
        let (out, _) = flow_frame(true, false, Some("Kind"), false);
        assert!(
            !out.hits.iter().any(|h| h.press == P(4)),
            "Cancel on the compact bar"
        );
        assert!(out.hits.iter().any(|h| h.press == P(20)), "the ⋮ is drawn");
        let (out, _) = flow_frame(true, true, Some("Kind"), false);
        let row = |p: P| {
            out.hits
                .iter()
                .find(|h| h.press == p)
                .expect("a row")
                .rect
                .y
        };
        assert!(row(P(4)) < row(P(21)), "Cancel is the menu's first row");
    }

    /// Invariant: A press on the page under a sheet is not taken while the sheet is open; the sheet's own press is.
    /// Regression: A page's buttons stay pressable through the scrim of a sheet over it.
    /// Owner: kit
    #[test]
    fn a_page_under_a_sheet_takes_no_press() {
        let mut c = canvas(160);
        let m = model("Home", 0);
        let out = frame(&mut c, &at_rest(None), |ui| {
            draw(
                anchor(1),
                &m,
                ui,
                |ui| {
                    ui.press(
                        faraday_atoms::hits::Shape::new(10.0, 10.0, 80.0, 40.0, 4.0),
                        faraday_atoms::ui::testing::page(),
                        P(1),
                    )
                },
                &[(anchor(2), P(2))],
                |p, ui| {
                    ui.press(
                        faraday_atoms::hits::Shape::new(10.0, 300.0, 80.0, 40.0, 4.0),
                        faraday_atoms::ui::testing::page(),
                        *p,
                    )
                },
                None,
                None,
                None,
            );
        });
        let presses: Vec<P> = out.hits.iter().map(|h| h.press).collect();
        assert!(!presses.contains(&P(1)));
        assert!(presses.contains(&P(2)));
        assert_eq!(out.sheets.len(), 1);
    }

    /// Invariant: On the small panel the navigation bar stands at the foot and takes the destinations' presses; the page's room is what it leaves.
    /// Regression: The bar drawn over the page's last rows, or its destinations unpressable.
    /// Owner: kit
    #[test]
    fn the_small_panels_bar_takes_each_destinations_press() {
        let mut c = canvas(160);
        let m = model("Home", 3);
        let mut room = (0.0, 0.0);
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(
                anchor(1),
                &m,
                ui,
                |ui| room = page_room(ui),
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                None,
                None,
            );
        });
        for i in 0..3u8 {
            assert!(out.hits.iter().any(|h| h.press == P(i)));
        }
        assert!(room.1 > 0.0 && room.1 < 480.0);
    }

    /// Where the reason was drawn (x, y, w, h in pixels), and the frame.
    type RefusedPage = (Option<(i32, i32, i32, i32)>, faraday_atoms::FrameOut<P>);

    /// A plain page on the small panel, a control at its top, with the refusal `refused` kept.
    fn refused_page(refused: Option<Refusal>) -> RefusedPage {
        let mut c = canvas(160);
        let m = model("Home", 3);
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(
                anchor(1),
                &m,
                ui,
                |ui| {
                    ui.press(
                        faraday_atoms::hits::Shape::new(10.0, 10.0, 80.0, 40.0, 4.0),
                        faraday_atoms::ui::testing::page(),
                        P(9),
                    );
                },
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                refused,
                None,
            );
        });
        (ink_text_at(&c, "Not now"), out)
    }

    /// Invariant: On a page that is not a step flow, a refused press's reason kept for the page stands at the foot of the page area, under the page's controls and above the navigation bar; one kept for a sheet's layer is not drawn on the page.
    /// Regression: The reason of a refused press on a plain page reached no screen, stood under the navigation bar, or showed on the page for a press made on a sheet.
    /// Owner: kit
    #[test]
    fn a_refused_press_on_a_plain_page_stands_at_the_page_areas_foot() {
        let kept = |layer, on| Refusal {
            layer,
            on,
            line: Shown::plain("Not now"),
        };
        let (at, out) = refused_page(Some(kept(0, anchor(1))));
        let (_, y, _, h) = at.expect("the reason is drawn");
        let bar = out
            .hits
            .iter()
            .filter(|h| h.press != P(9))
            .map(|h| h.rect.y)
            .min()
            .expect("the bar's destinations");
        let control = out
            .hits
            .iter()
            .find(|h| h.press == P(9))
            .expect("the control")
            .rect;
        assert!(y + h <= bar, "above the bar: {y} {h} {bar}");
        assert!(y >= control.y + control.h, "under the page's controls: {y}");
        let (on_a_sheet, _) = refused_page(Some(kept(1, anchor(1))));
        assert!(on_a_sheet.is_none(), "a sheet's refusal is not the page's");
        let (on_another_page, _) = refused_page(Some(kept(0, anchor(2))));
        assert!(
            on_another_page.is_none(),
            "a refusal pressed on another page"
        );
    }

    /// Invariant: A toast on a page with a floating button stands above the button and not over it.
    /// Regression: A toast on Home drew over the Scan button rather than above it (main f6ff11b56).
    /// Owner: kit
    #[test]
    fn a_toast_stands_above_the_floating_button() {
        let mut c = canvas(160);
        let mut store = faraday_atoms::MotionStore::new();
        let m = model("Home", 3);
        let note = SnackbarModel {
            text: Shown::plain("Copied"),
        };
        let mut fab_top = 0.0;
        // The first frame is the note's first, at the start of its rise; the second is after it.
        for now in [1000, 1400] {
            let on = OnShow {
                id: anchor(7),
                left_ms: 3000,
                close: None,
            };
            frame_in(&mut c, &at_rest(None), (&mut store, now), |ui| {
                ui.compact = true;
                draw(
                    anchor(1),
                    &m,
                    ui,
                    |ui| {
                        let (w, h) = page_room(ui);
                        ui.fab(w - 24.0, h - 24.0, faraday_atoms::Icon::Scan, "Scan", P(9));
                        fab_top = ui.fab_at.map_or(0.0, |(_, y, _, _)| y);
                    },
                    &[] as &[(Anchor, ())],
                    |_, _| {},
                    Some((&note, on)),
                    None,
                    None,
                );
            });
        }
        let (_, y, _, h) = ink_text_at(&c, "Copied").expect("the toast is drawn");
        assert!(
            (y + h) as f32 <= fab_top,
            "above the button: {y} {h} {fab_top}"
        );
    }

    /// Invariant: The band a refused press's reason stands on at the page area's foot takes the presses under it: a control it covers cannot be pressed through it, and one above it keeps its own.
    /// Regression: A tap on the reason pressed the control hidden under its band.
    /// Owner: kit
    #[test]
    fn the_reasons_band_takes_the_presses_of_the_controls_it_covers() {
        let mut c = canvas(160);
        let m = model("Home", 3);
        let line = Refusal {
            layer: 0,
            on: anchor(1),
            line: Shown::plain("Not now"),
        };
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(
                anchor(1),
                &m,
                ui,
                |ui| {
                    let (_, h) = page_room(ui);
                    let page = faraday_atoms::ui::testing::page();
                    ui.press(Shape::new(10.0, 10.0, 80.0, 40.0, 4.0), page, P(8));
                    ui.press(Shape::new(10.0, h - 44.0, 80.0, 40.0, 4.0), page, P(9));
                },
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                Some(line),
                None,
            );
        });
        let (_, y, _, _) = ink_text_at(&c, "Not now").expect("the reason is drawn");
        assert!(
            out.hits.iter().any(|h| h.press == P(8)),
            "the control above"
        );
        assert!(
            out.hits
                .iter()
                .filter(|h| h.press == P(9))
                .all(|h| h.rect.y + h.rect.h <= y),
            "the covered control takes no press over the reason"
        );
    }

    fn room_of(m: &FrameModel<'_, P>, compact: bool) -> ((f32, f32), faraday_atoms::FrameOut<P>) {
        room_typing(m, compact, None)
    }

    fn room_typing(
        m: &FrameModel<'_, P>,
        compact: bool,
        typing: Option<faraday_atoms::KeyKind>,
    ) -> ((f32, f32), faraday_atoms::FrameOut<P>) {
        let mut c = canvas(160);
        let mut room = (0.0, 0.0);
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = compact;
            ui.set_typing(typing);
            draw(
                anchor(1),
                m,
                ui,
                |ui| room = page_room(ui),
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                None,
                None,
            );
        });
        (room, out)
    }

    /// Invariant: A rail at the window's left leaves the page the width beside it, and takes its destinations' presses.
    /// Regression: The page drawn under the rail, or the rail's destinations unpressable.
    /// Owner: kit
    #[test]
    fn a_rail_takes_its_width_from_the_page() {
        let plain = model("Home", 0);
        let (bare, _) = room_of(&plain, true);
        let mut m = model("Home", 0);
        let mut rail_nav = model("Home", 2).nav;
        rail_nav.many = Shown::plain("999+");
        m.side = Side::Rail(RailModel {
            nav: rail_nav,
            under: Vec::new(),
            foot: Vec::new(),
            button: None,
            mark: false,
        });
        let (room, out) = room_of(&m, true);
        assert!(room.0 < bare.0);
        assert!(out.hits.iter().any(|h| h.press == P(0)));
        assert!(out.hits.iter().any(|h| h.press == P(1)));
    }

    /// Invariant: On the small panel the keyboard takes the foot and the page stands above it; its keys take presses.
    /// Regression: The keyboard drawn over the page's last rows, or its keys unpressable.
    /// Owner: kit
    #[test]
    fn the_small_panels_keyboard_takes_the_foot() {
        fn act(_: keyboard::OskPress) -> P {
            P(9)
        }
        let (bare, _) = room_of(&model("Home", 0), true);
        let mut m = model("Home", 0);
        m.keyboard = Some(Keyboard {
            model: KeyboardModel {
                kind: keyboard::KeyboardKind::Pin,
                keys: keyboard::Keys::default(),
                compact: true,
                done: faraday_atoms::Shown::plain("Done"),
                enabled: keyboard::ALL_KEYS,
                scramble: None,
                act: Some(act),
            },
            lift: 0.0,
            always: true,
            up: false,
            button: None,
        });
        let (room, out) = room_of(&m, true);
        let kb = keyboard::height(keyboard::KeyboardKind::Pin, true);
        assert!((bare.1 - room.1 - kb).abs() < 0.5);
        assert!(out.hits.iter().any(|h| h.press == P(9)));
    }

    /// Invariant: A strip of stick pills across the top pushes the page down by its height, and a pill with a press takes it.
    /// Regression: Pills drawn over the page's first rows, or unpressable where the shell's sticks are its own.
    /// Owner: kit
    #[test]
    fn a_strip_of_pills_stands_above_the_page() {
        let (bare, _) = room_of(&model("Home", 0), true);
        let mut m = model("Home", 0);
        m.pills = Some(PillsModel {
            pills: vec![StripPill {
                n: 1,
                state: faraday_molecules::stick_pill::StickState::Inserted,
                long: Shown::plain("Stick 1 in"),
                short: Shown::plain("Stick 1"),
                number: Shown::plain("1"),
                offered: faraday_atoms::Offered::Yes(P(7)),
            }],
            place: PillsPlace::Strip,
        });
        let (room, out) = room_of(&m, true);
        assert!(room.1 < bare.1);
        assert!(out.hits.iter().any(|h| h.press == P(7)));
    }

    /// Invariant: A held app's frame draws no sidebar, top app bar or navigation bar: the page has the whole window, and the holder's way back is the frame's back link.
    /// Regression: A held page drawn with its own sidebar or bar beside the holder's, or without the way back Back and Escape take.
    /// Owner: kit
    #[test]
    fn a_held_frame_gives_the_page_the_whole_window() {
        let (bare, _) = room_of(&model("Home", 3), true);
        let mut m = model("Home", 3);
        m.held = Some(P(7));
        let (room, out) = room_of(&m, true);
        assert_eq!(room.0, 640.0);
        assert!(room.1 > bare.1);
        assert!(!out.hits.iter().any(|h| h.press == P(0)));
        assert_eq!(out.back.map(|b| b.0), Some(P(7)));
    }

    /// Invariant: A notice that stays takes the press of its close over the page, and the page's note stands above it.
    /// Regression: The boot or keyboard notice drawn without a close, or under the note it should carry.
    /// Owner: kit
    #[test]
    fn a_notice_takes_its_close_press() {
        let mut m = model("Home", 0);
        m.notices = vec![
            Notice {
                text: Shown::plain("Keyboard in"),
                stays: Stays::Closed(P(5)),
            },
            Notice {
                text: Shown::plain("Wireless keyboard"),
                stays: Stays::Closed(P(6)),
            },
        ];
        let (_, out) = room_of(&m, false);
        let y = |p: u8| out.hits.iter().find(|h| h.press == P(p)).map(|h| h.rect.y);
        assert!(y(5).is_some() && y(6).is_some());
        assert!(y(6) < y(5));
    }

    /// Invariant: Back and Escape take the list of what was plugged in at start before anything under it, and pass by the keyboards' notice and the stick's warning, which has no ×.
    /// Regression: Escape closed the sheet under the start-up list and left the list up, or took the keyboards' notice.
    /// Owner: kit
    #[test]
    fn back_and_escape_take_only_the_start_up_list() {
        let with = |stays: Stays<P>| {
            let mut m = model("Home", 0);
            m.notices = vec![Notice {
                text: Shown::plain("Plugged in"),
                stays,
            }];
            room_of(&m, false).1
        };
        let out = with(Stays::Escaped(P(5)));
        assert_eq!(out.close, Some(faraday_atoms::Close::Press(P(5))));
        assert!(out.hits.iter().any(|h| h.press == P(5)));
        assert_eq!(with(Stays::Closed(P(6))).close, None);
        let warns = with(Stays::Warns);
        assert_eq!(warns.close, None);
    }

    /// Invariant: The wide window's keyboard button takes its press at the top row.
    /// Regression: The button missing over a sheet with a field of its own.
    /// Owner: kit
    #[test]
    fn the_wide_keyboard_button_takes_its_press() {
        let mut m = model("Home", 0);
        m.keyboard_button = Some(KeyboardButton {
            shown: false,
            press: P(8),
            tip: Shown::plain("Keyboard"),
            right: 600.0,
        });
        let (_, out) = room_of(&m, false);
        assert!(out.hits.iter().any(|h| h.press == P(8)));
    }

    /// Invariant: The wide window's bar carries the keyboard button, pressing the keyboard's press, only while typing goes somewhere; the small panel never draws it.
    /// Regression: The button drawn on a page with no field, a dead button, or on the small panel where the keyboard rises by itself.
    /// Owner: kit
    #[test]
    fn the_bar_carries_the_keyboard_button_only_where_typing_goes() {
        fn act(_: keyboard::OskPress) -> P {
            P(9)
        }
        let mut m = model("Home", 0);
        m.keyboard = Some(Keyboard {
            button: Some((P(7), Shown::plain("Keyboard"))),
            ..Keyboard::for_fields(Shown::plain("Done"), keyboard::Keys::default(), act)
        });
        let typing = Some(faraday_atoms::KeyKind::Text);
        let (_, out) = room_typing(&m, false, None);
        assert!(
            !out.hits.iter().any(|h| h.press == P(7)),
            "no field, no button"
        );
        let (_, out) = room_typing(&m, false, typing);
        assert!(out.hits.iter().any(|h| h.press == P(7)), "typing, wide");
        let (_, out) = room_typing(&m, true, typing);
        assert!(!out.hits.iter().any(|h| h.press == P(7)), "small panel");
    }

    /// Invariant: The failed self-test is the whole screen: it names the check and Exit takes its press.
    /// Regression: A failed self-test with no way out, or drawn under a frame.
    /// Owner: kit
    #[test]
    fn a_failed_selftest_offers_exit() {
        let mut c = canvas(160);
        let m = SelftestFailed {
            title: Shown::plain("Self-test failed"),
            check_row: Shown::plain("Check"),
            check: Shown::plain("sha256"),
            exit_label: Shown::plain("Exit"),
            exit: P(3),
        };
        let out = frame(&mut c, &at_rest(None), |ui| {
            draw_selftest_failed(&m, ui, (640.0, 480.0))
        });
        assert!(out.hits.iter().any(|h| h.press == P(3)));
    }
}
