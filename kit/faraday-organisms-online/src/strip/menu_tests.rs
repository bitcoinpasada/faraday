//! The strip's menus and the edges round the app's frame (DESKTOP-HOST §4, §5, §8): a menu fades
//! in and out and takes presses only while it is open, a tall one scrolls inside it, and the
//! border changes colour over its fade.

use super::{AidsModel, Role, StripModel, draw};
use faraday_atoms::motion::MotionStore;
use faraday_atoms::ui::testing::{P, at_point, at_rest, canvas_sized, pixel};
use faraday_atoms::{FrameOut, Offered, Shown, Style, Theme, Ui, button::ButtonModel};

fn one(label: &'static str, press: u8) -> ButtonModel<'static, P> {
    ButtonModel {
        label: Shown::plain(label),
        style: Style::Tonal,
        offered: Offered::Yes(P(press)),
        chosen: false,
        icon: None,
    }
}

/// A strip with a menu of `rows` rows, open or closed with its rows kept.
fn strip(rows: usize, open: bool) -> StripModel<'static, P> {
    StripModel {
        head: Shown::plain(""),
        sticks: Vec::new(),
        marks: Vec::new(),
        fold: None,
        controls: Vec::new(),
        size: one("Size", 1),
        size_short: one("Size", 1),
        menu: (0..rows).map(|i| one("Row", 10 + i as u8)).collect(),
        menu_at_fold: false,
        scroll: 0,
        pan: Box::new(|_| P(2)),
        scroll_key: 0,
        menu_open: open,
        menu_away: Some(P(9)),
        focus: true,
        drop: false,
        aids: AidsModel::none(),
    }
}

/// One frame of `m` at `now_ms` on a 640 by 480 window, the pointer at `at`; the pixel it shows
/// at (400, 330), inside a two-row menu, and the frame's output.
fn frame(
    m: &StripModel<'static, P>,
    motion: &mut MotionStore,
    now_ms: u64,
    reduce: bool,
) -> ((u8, u8, u8), FrameOut<P>) {
    let mut c = canvas_sized(160, (640, 480));
    let pointer = at_rest(None);
    let mut ui = Ui::new(&mut c, Theme::default(), 1.0, motion, &pointer, false);
    ui.set_now_ms(now_ms);
    ui.set_reduce_motion(reduce);
    draw(m, &mut ui);
    let out = ui.finish();
    (pixel(&c, 400, 330), out)
}

fn moving(out: &FrameOut<P>) -> bool {
    format!("{:?}", out.pace) == "Moving"
}

/// Invariant: A strip's menu fades in over Material's medium 1, stands at full strength after, and fades out over its short 3, after which it is gone and asks no more frames; under Reduce motion it is there and gone at once.
/// Regression: The menu appears and vanishes at once, never finishes its fade, or leaves a ghost of itself and keeps asking frames after it has closed.
/// Owner: kit
#[test]
fn a_menu_fades_in_and_out() {
    let (bare, _) = frame(&strip(0, false), &mut MotionStore::new(), 1_000, false);
    let mut m = MotionStore::new();
    let (first, out) = frame(&strip(2, true), &mut m, 1_000, false);
    assert_eq!(first, bare, "it begins unseen");
    assert!(moving(&out));
    let (mid, _) = frame(&strip(2, true), &mut m, 1_125, false);
    let (full, out) = frame(&strip(2, true), &mut m, 1_500, false);
    assert!(!moving(&out), "an open menu at rest asks no frame");
    assert_ne!(full, bare);
    assert_ne!(mid, bare);
    assert_ne!(mid, full, "it is part way in at half its time");
    // Closed, it fades out: whole at the first frame, part way, then gone.
    let (out_first, _) = frame(&strip(2, false), &mut m, 2_000, false);
    assert_eq!(out_first, full);
    let (out_mid, out) = frame(&strip(2, false), &mut m, 2_075, false);
    assert!(out_mid != full && out_mid != bare && moving(&out));
    let (gone, out) = frame(&strip(2, false), &mut m, 2_200, false);
    assert_eq!(gone, bare);
    assert!(!moving(&out));
    // Reduce motion: in at once, gone at once.
    let mut m = MotionStore::new();
    let (now, _) = frame(&strip(2, true), &mut m, 1_000, true);
    assert_eq!(now, full);
    let (now, _) = frame(&strip(2, false), &mut m, 1_001, true);
    assert_eq!(now, bare);
}

/// Invariant: An open menu's rows take a press, and a press outside the menu takes the press that closes it; a menu fading out takes none.
/// Regression: A row of a closing menu still presses, or a press beside an open menu reaches what is under it.
/// Owner: kit
#[test]
fn an_open_menu_takes_presses_and_a_closing_one_takes_none() {
    let mut m = MotionStore::new();
    let (_, open) = frame(&strip(2, true), &mut m, 1_000, false);
    let presses: Vec<u8> = open.hits.iter().map(|h| h.press.0).collect();
    assert!(presses.contains(&10) && presses.contains(&11), "its rows");
    assert!(presses.contains(&9), "a press outside closes it");
    let (_, closing) = frame(&strip(2, false), &mut m, 1_100, false);
    let presses: Vec<u8> = closing.hits.iter().map(|h| h.press.0).collect();
    assert!(!presses.contains(&10) && !presses.contains(&9));
    assert!(closing.hits.iter().all(|h| h.layer == 0));
}

/// Invariant: A menu taller than the room above the strip stands as tall as that room less its margin and scrolls its rows inside it, a region the wheel and a finger move.
/// Regression: A long menu runs off the top of the window with rows no press reaches.
/// Owner: kit
#[test]
fn a_tall_menu_scrolls_inside_the_room_above_the_strip() {
    let (_, out) = frame(&strip(20, true), &mut MotionStore::new(), 1_000, false);
    let region = out
        .regions
        .iter()
        .find(|r| r.id.scope == "strip.Menu")
        .expect("the menu is a scrolled region");
    assert!(region.extent.h > region.view.h, "its rows go past the view");
    assert!(
        region.view.y >= 16,
        "a 16 dp margin is left above it: {:?}",
        region.view
    );
    assert_eq!(region.layer, 1, "it stands over the strip");
}

/// Invariant: A menu is as wide as its widest row needs, from its minimum up to the window's margins, so a long row's name never runs under its check.
/// Regression: Every menu was the one fixed width, so a long row's name ran into its trailing check at a narrow window (main 1d2bae2ad).
/// Owner: kit
#[test]
fn a_menu_grows_to_its_widest_row() {
    let width = |label: &'static str| {
        let mut m = strip(1, true);
        m.menu = vec![one(label, 10)];
        let (_, out) = frame(&m, &mut MotionStore::new(), 1_000, false);
        out.regions
            .iter()
            .find(|r| r.id.scope == "strip.Menu")
            .expect("the menu is a scrolled region")
            .view
            .w
    };
    let short = width("Row");
    let long = width("A row whose name is much longer than the menu's least width allows");
    assert!(long > short, "{long} against {short}");
    assert!(long <= 640 - 32, "within the window's margins: {long}");
}

/// Invariant: A row wider than the window pans sideways by a finger or the wheel: the strip's row is a region with an across extent.
/// Regression: The row scrolls only by its arrows, so a finger dragged along it scrolls nothing.
/// Owner: kit
#[test]
fn a_row_wider_than_the_window_is_a_region_that_pans_across() {
    let mut m = strip(0, false);
    m.controls = (0..8).map(|_| one("A sample control", 3)).collect();
    let (_, out) = frame(&m, &mut MotionStore::new(), 1_000, false);
    let region = out
        .regions
        .iter()
        .find(|r| r.id.scope == "strip.Row")
        .expect("the row is a region");
    assert!(region.extent.w > region.view.w);
}

/// Invariant: The strip's own scheme is the host scheme: the menu stands on the surface container of the app's theme in the opposite mode, at every theme and contrast.
/// Regression: The menu is drawn in the app's own scheme, so it reads as part of the app.
/// Owner: kit
#[test]
fn the_menu_stands_in_the_host_scheme() {
    for theme in Theme::all() {
        let mut c = canvas_sized(160, (640, 480));
        let pointer = at_rest(None);
        let mut motion = MotionStore::new();
        {
            let mut ui = Ui::new(&mut c, theme, 1.0, &mut motion, &pointer, false);
            ui.set_now_ms(1_000);
            ui.set_reduce_motion(true);
            draw(&strip(2, true), &mut ui);
        }
        let want = Role::SurfaceContainer.paint().in_theme(theme.host());
        assert_eq!(
            pixel(&c, 400, 330),
            (want.r, want.g, want.b),
            "{theme:?}: the menu's surface"
        );
    }
}

/// The colour of the border's top edge at (320, 0) after the frames of `focus` at `now_ms`, the
/// pointer at `at` over the window.
fn border(
    focus: bool,
    now_ms: u64,
    motion: &mut MotionStore,
    at: Option<(i32, i32)>,
) -> (u8, u8, u8) {
    let mut c = canvas_sized(160, (640, 480));
    let pointer = at.map_or_else(|| at_rest(None), |(x, y)| at_point(x, y));
    let mut m = strip(0, false);
    m.focus = focus;
    {
        let mut ui = Ui::new(&mut c, Theme::default(), 1.0, motion, &pointer, false);
        ui.set_now_ms(now_ms);
        draw(&m, &mut ui);
    }
    pixel(&c, 320, 0)
}

/// Invariant: The border round the app's frame is primary while the window has the keyboard and the pointer is not on the strip, and outline-variant once the pointer goes to the strip or another window has the keyboard, changing colour over its short fade and not at once.
/// Regression: The border never dims, dims at once, or ignores where the pointer is.
/// Owner: kit
#[test]
fn the_focus_border_changes_colour_over_its_fade() {
    let theme = Theme::default();
    let primary = Role::Primary.paint().in_theme(theme);
    let quiet = Role::OutlineVariant.paint().in_theme(theme);
    let mut m = MotionStore::new();
    let on = border(true, 1_000, &mut m, Some((320, 200)));
    assert_eq!(on, (primary.r, primary.g, primary.b));
    // The window loses the keyboard: part way, then outline-variant.
    border(false, 1_050, &mut m, Some((320, 200)));
    let mid = border(false, 1_125, &mut m, Some((320, 200)));
    assert!(mid != on && mid != (quiet.r, quiet.g, quiet.b), "part way");
    let off = border(false, 1_500, &mut m, Some((320, 200)));
    assert_eq!(off, (quiet.r, quiet.g, quiet.b));
    // The keyboard is back and the pointer goes down to the strip: still quiet.
    border(true, 2_000, &mut m, Some((320, 450)));
    let strip_later = border(true, 2_400, &mut m, Some((320, 450)));
    assert_eq!(strip_later, (quiet.r, quiet.g, quiet.b));
    // Reduce motion: at once.
    let mut c = canvas_sized(160, (640, 480));
    let pointer = at_rest(None);
    let mut motion = MotionStore::new();
    for (now, focus) in [(1_000, true), (1_001, false)] {
        let mut ui = Ui::new(&mut c, theme, 1.0, &mut motion, &pointer, false);
        ui.set_now_ms(now);
        ui.set_reduce_motion(true);
        let mut m = strip(0, false);
        m.focus = focus;
        draw(&m, &mut ui);
    }
    assert_eq!(pixel(&c, 320, 0), (quiet.r, quiet.g, quiet.b));
}

/// Invariant: A file dragged over the window edges the app's frame in the accent; dropped or gone, the edge is gone.
/// Regression: The drop edge never shows, or stays after the file has left.
/// Owner: kit
#[test]
fn a_dragged_file_edges_the_frame_in_the_accent() {
    let theme = Theme::default();
    let primary = Role::Primary.paint().in_theme(theme);
    let with = |drop: bool, focus: bool| {
        let mut c = canvas_sized(160, (640, 480));
        let pointer = at_rest(None);
        let mut motion = MotionStore::new();
        {
            let mut ui = Ui::new(&mut c, theme, 1.0, &mut motion, &pointer, false);
            ui.set_reduce_motion(true);
            let mut m = strip(0, false);
            m.drop = drop;
            m.focus = focus;
            draw(&m, &mut ui);
        }
        pixel(&c, 320, 0)
    };
    // With the keyboard elsewhere the focus border is quiet, so only the drop edge is primary.
    assert_eq!(with(true, false), (primary.r, primary.g, primary.b));
    assert_ne!(with(false, false), (primary.r, primary.g, primary.b));
}
