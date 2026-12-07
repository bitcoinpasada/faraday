//! The screen template: the navigation, the top app bar, the page, the sheets over it, the
//! on-screen keyboard, the snackbar and the tooltip (04 §4, §12.4). Its layouts: the small panel
//! (`Ui::compact`) has the page between the top app bar and the navigation bar at its foot, or
//! beside a rail; the wide window has the sidebar at its left and the page under the top app bar.
//! A strip of stick pills stands across the top where the model has one.

mod pills;
mod selftest;

pub use pills::{PillsModel, PillsPlace, StripPill};
pub use selftest::{SelftestFailed, draw_selftest_failed};

use faraday_atoms::button::ButtonModel;
use faraday_atoms::hits::Shape;
pub use faraday_atoms::ui::Refusal;
use faraday_atoms::{Anchor, FlowWay, Icon, Pressed, Shown, Ui};
use faraday_atoms::{Offered, Style};
use faraday_molecules::buttons::ButtonsModel;
use faraday_molecules::status::{self, BusyModel};
use faraday_organisms::keyboard::{self, KeyboardModel};
use faraday_organisms::menu::{self, MenuLine, MenuModel};
use faraday_organisms::nav::{
    self, BackLink, BarTool, NavModel, RailModel, SearchBarModel, SidebarModel, TopBarModel,
    WaysModel,
};
use faraday_organisms::snackbar::{self, SnackbarModel};
use faraday_organisms::tooltip::{self, TipModel};
use faraday_tokens::dims::{
    APP_BAR_H, GAP, GAP_SMALL, KEYBOARD_BUTTON, KEYBOARD_BUTTON_GLYPH, KEYBOARD_BUTTON_TIP,
    KEYBOARD_BUTTON_Y, MARGIN_COMPACT, MENU_GAP, NAV_BAR_H, RAIL_W, SEARCH_BAR_H, SEARCH_FIELD_MAX,
    TOUCH,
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
    /// Large and extra large, not low: the sidebar.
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
    } else if class >= WindowClass::Large && !window.low() {
        Nav::Sidebar
    } else if class == WindowClass::Compact && !window.low() {
        Nav::Bar
    } else {
        Nav::Rail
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

/// The on-screen keyboard: it takes the foot and the page stands above it, the runtime scrolling
/// the focused field into the room left (04 §12.6.7, K20); its typing keys are the focused field's
/// route and no page builds a press for them. On the one-column layouts it is up while a typed
/// field is focused; on the wide window only from its button.
pub struct Keyboard<'s, R> {
    /// The keyboard's keys and layout.
    pub model: KeyboardModel<'s, R>,
    /// Up whether or not a typed field is focused (a keyboard of a page that is only a keypad).
    pub always: bool,
    /// The wide window's keyboard button, a tool of the top app bar, `lit` while the keyboard is
    /// up: on the wide layout the keyboard is up only from it, and the bar carries it where a
    /// typed field is focused or while the keyboard is up (`docs/DESIGN.md` §4.3). The one-column
    /// layouts raise the keyboard under a focused field and draw no button.
    pub button: Option<BarTool<'s, R>>,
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
            always: false,
            button: None,
        }
    }
}

/// A note that stays until it is closed (what was plugged in at start, the keyboards waiting):
/// its words and the press of its ×.
pub struct Notice<'s, R> {
    /// The words of the note.
    pub text: Shown<'s>,
    /// What a press to close sends.
    pub close: R,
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
    /// The tooltip on show (`Tips::model` over the anchors the last frame carried).
    pub tip: Option<TipModel<'s>>,
    /// The notices that stay, over the page and any sheet at the window's foot, the first lowest
    /// and the rest above it, the page's note above them all.
    pub notices: Vec<Notice<'s, R>>,
    /// The keyboard button of a wide window where a sheet has a field of its own.
    pub keyboard_button: Option<KeyboardButton<'s, R>>,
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
                pill_w: 0.0,
                item_name: false,
                in_sheet: false,
                under: None,
                right: f32::MAX,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                leave: None,
            },
            busy: None,
            search: None,
            side: Side::None,
            keyboard: None,
            pills: None,
            tip: None,
            notices: Vec::new(),
            keyboard_button: None,
            held: None,
        }
    }
}

/// The bar over a step flow (`docs/DESIGN.md` §4.1): its way back is the flow's Back, named after
/// the step before (on the first step, after the page the bar names, which Back leaves the flow
/// for); Cancel stands at its right end while the flow can be left, or on the compact layouts is
/// the ⋮'s first row, so the bar has one way out. Where the flow does not take Back, the page's
/// own way back stays. Over a page of cards' open card it names the card, and its way back
/// returns to the list (`docs/MENU-PAGE.md` §7).
fn flow_bar<'t, R: Pressed>(
    top: &TopBarModel<'t, R>,
    way: &'t FlowWay<R>,
    compact: bool,
) -> TopBarModel<'t, R> {
    let mut bar = top.clone();
    if let Some(title) = &way.title {
        bar.title = title.clone();
    }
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
    bar
}

/// The room the page has, `(width, height)` in units, read inside the body closure of [`draw`]:
/// the area between the top app bar and what stands at the foot.
pub fn page_room<A: Pressed>(ui: &Ui<'_, A>) -> (f32, f32) {
    let c = ui.seen_clip();
    (c.w as f32 / ui.f, c.h as f32 / ui.f)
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
    note: Option<&SnackbarModel<'s>>,
    refused: Option<Refusal>,
) {
    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
    ui.set_page(page);
    // The last refused press's reason, for the template of the layer pressed to take and draw
    // at its foot: a step's card, a sheet's, else the page area's below (04 §12.6.2, V26).
    ui.set_refusal(refused);
    ui.clear(Role::Surface);

    // The strip of pills across the top; everything else stands below it.
    let strip = frame
        .pills
        .as_ref()
        .map_or(0.0, |p| pills::strip_height(p, ui, w));
    // A held app has no frame of its own beside the page and above it.
    let held = frame.held.is_some();
    let side_w = match &frame.side {
        _ if held => 0.0,
        Side::None => 0.0,
        Side::Rail(_) => RAIL_W,
        Side::Sidebar(s) => s.w,
    };
    let area_w = w - side_w;
    // The keyboard rises on the small panel while a typed field is focused (K20), of the kind
    // that field takes: the runtime lends what the last frame's focused field took, so the page
    // is given what that keyboard leaves before it is drawn. On the wide layout it is up only
    // from its button.
    let osk = frame.keyboard.as_ref().filter(|k| {
        k.always
            || if ui.compact {
                ui.typing().is_some()
            } else {
                k.button.as_ref().is_some_and(|b| b.lit)
            }
    });
    let kb_kind = osk.map(|k| keyboard::kind_for(k.model.kind, ui.typing()));
    // It takes the foot, so the page stands above it, and the runtime brings the field typing
    // goes to into the room left.
    let kb_h = kb_kind.map_or(0.0, |kind| keyboard::height(kind, ui.compact));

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
    let page_h = (h - strip - kb_h - bar_h - busy_h - top).max(0.0);

    // The page, under the top app bar, which the page scrolls under, beside the rail or sidebar.
    let (ox, oy) = (ui.ox, ui.oy);
    ui.ox = ox + side_w;
    ui.oy = oy + strip;
    let clip = ui.rect(0.0, top, area_w, page_h);
    ui.c.push_clip(clip);
    ui.oy += top;
    ui.anchor(page);
    body(ui);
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
    // On the wide layout the keyboard's button stands among the bar's tools where typing goes or
    // while the keyboard is up.
    let with_keys;
    let bar = match frame
        .keyboard
        .as_ref()
        .and_then(|k| k.button.as_ref())
        .filter(|b| !ui.compact && !held && (b.lit || ui.typing().is_some()))
    {
        Some(button) => {
            with_keys = TopBarModel {
                tools: bar.tools.iter().chain([button]).cloned().collect(),
                ..bar.clone()
            };
            &with_keys
        }
        None => bar,
    };
    // A refused press on a page with no foot of its own (not a step flow, which took it or, on
    // another step, dropped it): its reason stands pinned at the foot of the page area, over the
    // page on its surface, which takes the presses of the controls it covers.
    ui.refusal_shows(0, page);
    if let Some(line) = ui.take_refusal(0) {
        ui.oy = oy + strip;
        let lw = area_w - 2.0 * MARGIN_COMPACT;
        let lh = status::refused_height(&line, ui, lw);
        let y = top + page_h - lh - GAP;
        ui.fill(0.0, y - GAP, area_w, lh + 2.0 * GAP, 0.0, Role::Surface);
        let band = ui.rect(0.0, y - GAP, area_w, lh + 2.0 * GAP);
        ui.cover_presses(band);
        status::draw_refused(&line, ui, (MARGIN_COMPACT, y, lw));
    }

    if let Some(busy) = &frame.busy {
        let y = h - strip - kb_h - bar_h - busy_h + MENU_GAP / 2.0;
        ui.oy = oy + strip;
        status::draw_busy(busy, ui, (MARGIN_COMPACT, y, area_w - 2.0 * MARGIN_COMPACT));
    }
    ui.ox = ox;
    ui.oy = oy + strip;
    if let Some(back) = &frame.held {
        ui.back(back.clone());
    }
    if bar_h > 0.0 {
        nav::draw_bar(&frame.nav, ui, (h - strip - kb_h - bar_h, w));
    }
    match &frame.side {
        _ if held => {}
        Side::None => {}
        Side::Rail(r) => nav::draw(r, ui, h - strip),
        Side::Sidebar(s) => nav::draw_sidebar(s, ui, h - strip),
    }

    // The top app bar over the page, the search in it on the wide layout, the pills in it where
    // they stand there.
    ui.ox = ox + side_w;
    let taken = frame.pills.as_ref().map_or(0.0, |p| pills::bar_room(p, ui));
    if !held {
        nav::draw_top_less(bar, ui, area_w, taken);
    }
    if let (false, false, Some(search)) = (held, ui.compact, &frame.search) {
        let back = if bar.back.is_some() { 48.0 } else { 0.0 };
        let name = ui.measure_as(TITLE_L, bar.title.as_str());
        let from = MARGIN_COMPACT + back + name + bar.pill_w + MENU_GAP;
        // Clear of the power button and the tools at the bar's right end.
        let ends = bar.tools.iter().map(|_| TOUCH).sum::<f32>()
            + if bar.power.is_some() { TOUCH } else { 0.0 };
        let to = (bar.right - taken - GAP_SMALL).min(area_w - 2.0 * GAP_SMALL - ends);
        nav::draw_group(
            &search.field,
            search.ways.as_ref(),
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
        pills::draw(p, ui, w);
    }

    // The ⋮ menu, the lowest of the sheets: the rows before the tools that went in, those tools'
    // rows and the rows after them.
    if let Some(more) = bar.more.as_ref().filter(|m| m.open) {
        let mut lines = more.first.clone();
        for i in nav::went_in(bar, ui) {
            let tool = &bar.tools[i];
            lines.push(MenuLine::Item(
                tool.row.clone(),
                Offered::Yes(tool.press.clone()),
                false,
            ));
        }
        lines.extend(more.last.iter().cloned());
        let model = MenuModel {
            title: Some(more.tip.clone()),
            icon: Icon::Ellipsis.into(),
            lines,
            at: None,
            anchor: None,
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
        ui.ox = ox;
        ui.oy = oy;
        ui.clear_hits();
        ui.backdrop(MENU);
        ui.add_sheet(MENU);
        ui.layer += 1;
        ui.refusal_shows(ui.layer, MENU);
        menu::draw_sheet(&model, ui, (w, h));
    }
    // The sheets, the lowest first: each frosts what is under it and takes the presses alone.
    for (id, sheet) in over {
        ui.clear_hits();
        ui.backdrop(*id);
        ui.add_sheet(*id);
        ui.layer += 1;
        ui.refusal_shows(ui.layer, *id);
        draw_over(sheet, ui);
    }
    // A sheet with a field of its own: the keyboard button stays within reach, over it.
    if let Some(b) = &frame.keyboard_button {
        ui.ox = ox;
        keyboard_button(b, ui);
    }
    // The keyboard over everything the page and its sheets drew, at the foot of the page's area:
    // the keys of the field of the top layer typing goes to, the one the focus ring is on before
    // the one drawn focused, so none over a sheet with no field of its own (04 §12.6.7).
    let route = ui.typing_field();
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
    // What was plugged in at start, over the page and any sheet at the foot of the window (above
    // the keyboard), the first lowest; the page's note above them.
    ui.ox = ox;
    ui.oy = oy;
    let mut notices_foot = h - kb_h;
    for n in &frame.notices {
        let m = SnackbarModel {
            text: n.text.clone(),
        };
        notices_foot -= snackbar::draw_held(&m, ui, (w, notices_foot), n.close.clone());
    }
    if let Some(note) = note {
        let foot = (h - kb_h - bar_h - busy_h).min(notices_foot);
        snackbar::draw_at(note, ui, (w, foot));
    }
    if let Some(tip) = &frame.tip {
        tooltip::draw(tip, ui);
    }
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
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame, ink_text_at};
    use faraday_organisms::nav::Dest;

    /// Invariant: The navigation reads the window at its text size and Display scale: a 1280 × 800 window at 160 dpi has the sidebar at Standard and the rail at Larger, a 1920 × 1080 one keeps the sidebar at Larger, Display scale 200 % on 1280 × 800 takes the rail, and the Pi's 480 × 640 panel at 286 dpi is the menu at every text size.
    /// Regression: The window's class reads its pixels at a density of one, or leaves the text size out, so Larger text runs past a sidebar's room, or the Pi's panel takes a bar it has no room for.
    /// Owner: kit
    #[test]
    fn the_navigation_steps_down_at_larger_text_and_a_larger_scale() {
        assert!(matches!(nav_of(1280, 800, 160, 1.0), Nav::Sidebar));
        assert!(matches!(nav_of(1280, 800, 160, 1.4), Nav::Rail));
        assert!(matches!(nav_of(1920, 1080, 160, 1.4), Nav::Sidebar));
        assert!(matches!(nav_of(1280, 800, 160, 2.0), Nav::Rail));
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
                pill_w: 0.0,
                item_name: false,
                in_sheet: false,
                under: None,
                right: 640.0,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                leave: None,
            },
            busy: None,
            search: None,
            side: Side::None,
            keyboard: None,
            pills: None,
            tip: None,
            notices: Vec::new(),
            keyboard_button: None,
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
                        title: None,
                        before: before.map(|name| {
                            (
                                Shown::plain(name).kept(),
                                Shown::plain("Back to Kind").kept(),
                            )
                        }),
                        back: Some(P(3)),
                        cancel: Some((Shown::plain("Cancel").kept(), P(4))),
                        again: Some(P(5)),
                    });
                },
                &[] as &[(Anchor, ())],
                |_, _| {},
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
        let mut c = canvas(160);
        let mut room = (0.0, 0.0);
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = compact;
            draw(
                anchor(1),
                m,
                ui,
                |ui| room = page_room(ui),
                &[] as &[(Anchor, ())],
                |_, _| {},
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
            always: true,
            button: None,
        });
        let (room, out) = room_of(&m, true);
        let kb = keyboard::height(keyboard::KeyboardKind::Pin, true);
        assert!((bare.1 - room.1 - kb).abs() < 0.5);
        assert!(out.hits.iter().any(|h| h.press == P(9)));
    }

    /// Invariant: On the wide layout the keyboard is up only from its button: the bar carries the button where a typed field is focused or while the keyboard is up, and the keyboard is drawn under a focused field only while the button is lit, taking the page's foot as on the small panel so the field is brought into the room above it.
    /// Regression: The wide keyboard rising by itself under every focused field over the page, or the button missing where typing goes so the keyboard cannot be brought up.
    /// Owner: kit
    #[test]
    fn the_wide_keyboard_is_up_only_from_its_bar_button() {
        fn act(_: keyboard::OskPress) -> P {
            P(9)
        }
        let drawn = |lit: bool, typing: bool| {
            let mut room = (0.0, 0.0);
            let mut m = model("Home", 0);
            let mut k = Keyboard::for_fields(Shown::plain("Done"), keyboard::Keys::default(), act);
            k.button = Some(BarTool {
                icon: Icon::Keyboard.into(),
                tip: Shown::plain("Keyboard"),
                row: Shown::plain("Show keyboard"),
                press: P(8),
                lit,
                goes: 0,
            });
            m.keyboard = Some(k);
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                ui.compact = false;
                if typing {
                    ui.set_typing(Some(faraday_atoms::KeyKind::Text));
                }
                draw(
                    anchor(1),
                    &m,
                    ui,
                    |ui| {
                        room = page_room(ui);
                        if typing {
                            let field = faraday_atoms::field::FieldModel {
                                label: None,
                                text: Shown::plain(""),
                                focused: true,
                                error: None,
                                offered: faraday_atoms::Offered::Yes(P(5)),
                                edit: None,
                                keys: faraday_atoms::KeyFn::new(|_| P(6)),
                            };
                            faraday_atoms::field::draw(&field, ui, (0.0, 0.0, 200.0));
                        }
                    },
                    &[] as &[(Anchor, ())],
                    |_, _| {},
                    None,
                    None,
                );
            });
            let has = |p: P| out.hits.iter().any(|h| h.press == p);
            ((has(P(8)), has(P(9))), room.1)
        };
        let ((_, _), bare) = drawn(false, true);
        let ((_, up), short) = drawn(true, true);
        let kb = keyboard::height(keyboard::KeyboardKind::Passphrase, false);
        assert!(
            up && (bare - short - kb).abs() < 0.5,
            "the keyboard takes the page's foot"
        );
        let drawn = |lit, typing| drawn(lit, typing).0;
        assert_eq!(
            drawn(false, false),
            (false, false),
            "nothing types: no button"
        );
        assert_eq!(
            drawn(false, true),
            (true, false),
            "a field types: the button, no keyboard"
        );
        assert_eq!(
            drawn(true, false),
            (true, false),
            "lit: the button, no field to type in"
        );
        assert_eq!(
            drawn(true, true),
            (true, true),
            "lit: the keyboard under the field"
        );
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
                close: P(5),
            },
            Notice {
                text: Shown::plain("Wireless keyboard"),
                close: P(6),
            },
        ];
        let (_, out) = room_of(&m, false);
        let y = |p: u8| out.hits.iter().find(|h| h.press == P(p)).map(|h| h.rect.y);
        assert!(y(5).is_some() && y(6).is_some());
        assert!(y(6) < y(5));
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
