# Scrolling, motion and appearance

**Kind:** Spec
**Open:** the owner's check on real hardware (the stick's panels and the desktop app's compositor-paced frames). On next also: main's text, not yet checked against next's kit except what it says of the Motion setting (§3, the Motion paragraph), the times of a change of page and of a step, the slides of the guide's pane and of a bottom sheet (§3, the Motion list), and the codex32 worksheets' follow (§3.5): the pages it describes are built on next only in part (the Starter's pages are not), and what it cites of main's `faraday-core` resolves at main's frozen commit. Built since: the guide's pane beside the panes and a bottom sheet (the guide's sheet and every sheet and dialog on the small panel) slide in over 600 ms under On (`Ui::slid_in`, F352 point 3). Not built: their slide out (the pane goes at once while the menu pane's edge glides back; a sheet blends out in 200 ms), and the guide's side sheet (F350 points 8 and 9: a window that cannot hold the pane stands the strip at the foot).

The owner's ask: scrolling should feel like any modern native app, the
interface should gain the shadows, fades and transparency a modern app
has, and Settings gains a light mode. Faraday draws every pixel in
software (`faraday-draw`'s tiny-skia canvas) and the stick writes them to the
firmware framebuffer, which has no vsync; everything below is designed
for that.

## 1. Owner's decisions (2026-10-06)

1. **Momentum lives in the core.** The shell says when the fingers that
   were scrolling lift (`Event::ScrollEnd`), and the core coasts. One
   implementation for the stick, the desktop window and a touchscreen.
2. **Hover is added to the shell API** (`Event::Hover`, `Event::HoverEnd`).
3. **Rubber-band at the ends** for touchpad, touchscreen and momentum.
   The wheel and keys stop hard at the ends.
4. **Light mode**, chosen in Settings (Appearance: Dark, Light).

## 3. Design

### 3.1 Shell API (`core/faraday-port`)

New variants only; `Event::Scroll` keeps its meaning (move the content
by `dy` pixels now), so the other cores and shells are unaffected
beyond ignoring the new events.

- `Event::Wheel { x, y, dy }`: a wheel turned. `dy` is pixels the
  content should end up moved, positive up; the core glides there. The
  stick shell sends `notches × 48` and passes hi-res wheel fractions as
  fractional notches (carrying the sub-pixel remainder).
- `Event::ScrollEnd { x, y }`: the gesture that was sending
  `Event::Scroll` ended (two fingers lifted from a touchpad). The core
  coasts with the velocity the gesture had.
- `Event::Hover { x, y }`: the pointer moved with no button down.
- `Event::HoverEnd`: there is no pointer on the panel any more (the
  arrow hid because a finger touched the screen, or the window lost the
  pointer).

The stick shell (`faraday/shells/stick`) sends all four; the desktop
shell sends `Wheel` for `LineDelta`, `Scroll` for `PixelDelta`,
`ScrollEnd` for a touch phase of `Ended`, and `Hover`/`HoverEnd` from
`CursorMoved`/`CursorLeft`. The snapshot shell needs nothing.

### 3.2 Frame pacing (the shells)

- While anything moves the shell draws on a steady 60 Hz grid: a frame
  deadline every 16.67 ms from a fixed epoch, not "16 ms after the last
  pass". The core asks for a frame on every `Tick` while it animates, so
  "the last pass drew" is the shell's signal to keep the grid; a pass
  that drew nothing returns to the 50 ms idle tick.
- Input that arrives between deadlines is collected and goes in at the
  deadline, so each frame carries one even step. A tap is not delayed by
  more than one frame. **On next** the runtime holds the frame that input
  only moving a region asks for (a wheel, a trackpad, a finger's drag, a
  key that scrolls) or the pointer coming over another control asks for
  for the next tick, which draws it with whatever came before it; a press, a key a field takes and anything dispatched draw at
  once (spec 05 §2.5). The window asks for that tick at the screen's next
  refresh (a redraw on Wayland, a tick within a frame under X11), and the
  stick sets its tick a grid step on and raises the CPU clock as the input
  is taken in, before the frame it causes.
- **The wait is the display adapter's** (next, spec 02 §1). The loop
  never sleeps a fixed time: the window's pump waits until input, a
  wake from a worker, the compositor's frame callback or the next tick,
  whichever comes first (`faraday-window`, `Window::wait`), and on the
  stick a pacer thread sleeps to each tick's deadline and wakes the
  loop's gate (`faraday-stick-adapter`, `due.rs`). The frame that starts
  a motion has its first tick a step later, not at the idle tick, and
  the ticks after it are on the grid from there.
- Animation positions are computed from `now_ms`, so a slow frame does
  not slow the motion, it only skips a step.
- The pan's sub-pixel remainder is carried (`cursor.rs`).
- **The desktop window on Wayland is paced by the compositor**
  (2026-10-12). A timer at 60 Hz beside a screen at 60 Hz drifts in and
  out of phase with it: every few seconds a frame is shown twice or not
  at all, and a step of the scroll is doubled or missed, which reads as
  judder however even the steps are. So the shell tells winit before
  each present (`Window::pre_present_notify`), winit holds the next
  `RedrawRequested` until the compositor reports the frame on the
  screen, and the shell sends the `Tick` that moves the content on each
  redraw, just before drawing. Every frame is then computed for the
  refresh that shows it, at the screen's own rate whatever it is, and a
  tick that asks for a frame asks for the next redraw, so the loop runs
  exactly while the core wants frames. The 50 ms timer stays as the idle
  tick, and keeps time (the clock, the idle lock, the physics) while the
  window is hidden and the compositor sends no refreshes. Under X11,
  which delivers a redraw at once, the timer keeps the 60 Hz grid.
- **The grid's step follows what a frame costs** (2026-10-12; the stick,
  and the desktop under X11). A grid finer than the machine can keep
  gives one step of one frame and the next of two, and the content
  stutters however exact its positions. The shell keeps a smoothed cost
  of the passes that drew, from the start of the pass to the end of the
  loop's own part of it: where the Pi's framebuffer is written by a thread
  of its own (`docs/FRAMES.md` §6) that is the draw plus any wait for the
  write before, so a write longer than a draw is the cost of each pass
  once writes stack up, and a write shorter than a draw adds nothing (each pass moves it a fifth of the way, so the
  40 ms frame a sheet opens on changes nothing; a pass counts for no
  more than the coarsest step, since any longer one chooses the same
  step, so a stall does not keep the grid coarse for a second after it)
  and steps by the fewest
  whole refreshes that hold it with 15 % room: one at 60 Hz on a
  machine that draws in a few milliseconds, two (30 Hz) on one that
  takes twenty, up to four. A step is shortened again only when the
  shorter one holds the cost with 40 % room, so a pass costing about
  11.9 ms or less is on one refresh, one over about 14.5 ms is not, and one between
  keeps the step it is on, so it does not flip at the boundary (`adapters/faraday-stick-adapter/src/pace.rs`, with tests;
  `Shell::drew` in the desktop shell, which also takes the refresh
  period from the monitor the window is on, and keeps with 25 % room and
  shortens with 60 %). On Wayland the compositor
  settles the rate the same way by itself: a frame that misses a refresh
  is shown at the next, and the frame after is asked for from there.
- **The grid on the Pi is the screen's own** (the stick, where the
  framebuffer waits for the vblank, `docs/FRAMES.md` §6). The writer
  thread waits for a vblank before it writes a frame and tells the loop
  when it came; the loop takes the refresh's length, measured once, after the
  first write, as the median of sixteen back-to-back waits (waits that all
  return at once are tried again, then the wait is off), for its
  step (one refresh, two, ...: the logic above is unchanged) and puts
  each deadline on the vblank's grid, early enough that the pass ends a
  couple of milliseconds before a vblank, so a frame is written just
  after one instead of at a moment of its own. A deadline is a whole
  number of measured refreshes from the one before, so the grid does not
  drift against the screen on one that is not exactly 60 Hz. Positions
  still come from the clock. Where the call fails, or is not there (a
  PC's firmware framebuffer), the wait is off for the run and the grid
  is the 16.67 ms timer as before. The 2.8-inch panel's pixel clock is
  22 MHz, which refreshes its mode at 59.93 Hz; Waveshare's 32 MHz would
  be 87 Hz (`build/image/panels/any/README.md`). `--timings` says where the refresh comes from, labels the
  `grid` line in milliseconds of that refresh, and says how many refreshes
  carried a new frame and how many were missed while something moved.
- **With the wait working, the step follows the vblank, not the cost**
  (the stick, once the writer has measured the refresh). The 15 % and
  40 % margins above date from a path with no vblank, where a late frame
  was a frame shown at a moment of its own; with the wait a late frame
  costs one refresh and nothing else, and the margins kept about half
  the frames of a Pi 3B+ panel on 30 Hz that fitted one refresh. So a
  frame is late when the writer saw its vblank more refreshes after the
  last than the step allowed (the same count as `missed` in the
  `vblank` line), and the step is lengthened by one refresh only when
  five of the last eight frames were late: one stall, a sheet opening or
  a screen change, is one or two. It is shortened by one after twelve
  frames in a row that were on time and whose smoothed cost holds the
  shorter step with 15 % room, so a screen costing about one refresh
  stays on the step it is on instead of alternating. A fade's steps have
  a step of their own by the same rule. Without a measured refresh (a
  PC's framebuffer, a vblank that never arrives, the wait failing) the
  cost and the margins above choose the step, unchanged. The `grid` line
  of `--timings` adds `late`, `coarsened` and `recovered` to the frames
  by step and the changes: `grid 16.7ms 280 33.3ms 12 50.0ms 0 66.7ms 0
  cost 11.80 changes 2 late 9 coarsened 1 recovered 1`.
- **On every stick a fade's steps keep their own step.** A step that
  only blends the two kept frames is paced by the median of what the
  last five such steps cost, not by the frames drawn in full: the frame
  that shows a change is often the slowest there is, and one step held
  up does not stretch the ones after it
  (`Pace::stepped_fade`, `adapters/faraday-stick-adapter/src/pace.rs`). On a Pi
  3B+ a fade step's pass costs about 34 ms: on the 66 ms grid of the
  frames drawn in full it was over the 55 ms limit below, timed apart it
  steps at 50 ms.
- **On the stick and the Pi the CPU's clock is up while something
  moves.** Both kernels' governor is schedutil, which raises a CPU's
  clock only once work has run a while; a fade starts from idle. On
  CPUs that run schedutil, init lets the app write each CPU group's
  `scaling_min_freq`, and the shell sets it to the highest clock at
  input and while frames are drawn, and back a second after the last
  (`adapters/faraday-stick-adapter/src/clock.rs`). The writes are made in the pass,
  before the frame, so a frame drawn after input has the clock raised. A CPU whose driver sets its own
  clock (intel_pstate with HWP, amd-pstate) runs that driver's
  powersave and is left alone.
- **A shape wholly outside the clip is not drawn** (`Canvas::draw_path`,
  2026-10-12). A page's cards are all drawn every frame, inside the
  scroll region's clip; one scrolled off the page used to be filled in
  full and the rows outside the region put back. Now it costs its layout
  and nothing more, on every machine, so a long page scrolls at the cost
  of the cards in view. The pixel-equality test in `canvas.rs` covers
  shapes wholly above, below and beside the region.
- **The stick's arrow moves at the mouse's own rate** (2026-10-12,
  owner: the mouse was jumpy, and still jumped when the main loop
  painted it as moves arrived, since the loop stalls for 5 to 15 ms
  whenever a pass renders, converts and writes a frame). A desktop's
  arrow is a hardware sprite that moves with every report from the
  mouse, whatever the program is doing; here the input thread that reads
  the mouse paints it. The framebuffer, a copy of the frame it shows
  without the arrow, and the arrow's place live in one `Panel` behind a
  lock (`adapters/faraday-stick-adapter/src/panel.rs`), shared by the main loop
  and the input threads. A reader that decodes a move applies it to the
  shared cursor and calls `Panel::move_arrow`, which rewrites only the
  rows the arrow leaves (put back from the kept copy) and the rows it
  lands on, then sends the loop what the move meant (`Wake::Pointed`: a
  hover, a drag) for the frame's deadline, runs of them collapsed to the
  last. The loop writes a frame in bands of 64 rows, each under its own
  hold of the lock (`Panel::write_rows`, the changed rows of the band
  only, the arrow drawn in where it falls), so a move slips in between
  two bands and the arrow waits at most half a millisecond. A device
  held back until a person claims it moves the arrow through the loop
  until then, and from its own thread after (`evdev::spawn`'s believed
  flag). A finger on the touchscreen takes the arrow away at once. The
  panel's tests write to a file and read it back.
- **The stick writes only the rows that changed** since the last frame
  (`fb::changed_rows`, 2026-10-12): a caret, a toast or the fading bar
  is a strip, a scroll is the scrolled region without the bars around
  it. Fewer bytes cross to the framebuffer each frame, and the window in
  which the beam can catch a frame half written is shorter. The frame
  count and the 60 Hz grid still follow the core's draws, not the bytes.
- **The stick's cursor moves by the arrow's scale** (2026-10-16, F43;
  owner: the mouse was slow on a 3200×1800 screen and fine at 1920×1080
  and below). One
  mouse count moved the cursor one panel pixel, so a dense screen took
  up to three times the hand movement to cross. Now one count moves it
  by the arrow's own scale (`cursor::scale`, a whole number from the
  panel's short side: 1 below 1,800 lines, 2 at 1,800 to 2,999, 3 from
  3,000), times `--pointer-speed` as before: the cursor moves through
  the panel as a desktop's moves through its scaled pixels, and a
  3200×1800 panel crosses like a 1600×900 one. A touchpad's moves are
  scaled the same; the tap's travel limit (`TAP_TRAVEL_PX`) and a
  two-finger pan are measured in the same scaled steps, so a tap is as
  easy at any density. Still no acceleration. Built 2026-10-19. Tests
  (`cursor.rs`): 100 counts right move the cursor 100 pixels on a
  1920×1080 panel and 200 on a 3200×1800 one; the cursor stops at the
  panel's edge at either; a tap at 3200×1800 that travels 5 counts is
  still a tap.
- `faraday --timings` prints once a second what the frames cost on the
  machine it runs on: the wait for the window's buffer (the compositor
  still holding it, which no other figure shows), the render, the copy into the window, and the
  time from one frame to the next while something moved. A
  frame-to-frame mean near the screen's period with a worst case under
  twice it is a motion with no dropped frame. With it, a second line
  says what fades did over the same second, as the dev stick's `fade`
  line does (`Faraday::take_fade_counts`): changes that faded or were
  drawn at once for reduce motion, the steps blended, the recent step
  gaps' median and worst and how many are known (2026-10-29).
- The dev stick's `--timings` (`docs/IMAGES.md` §10.6) writes a
  block every five seconds to `faraday-timings.txt` on the boot stick:
  a frame drawn in full against a fade's blended step (`frame`,
  `blend`), how many frames went out at each step of the frame grid
  (`grid`), the first CPU's clock while drawing with its cpufreq driver
  and governor in the header (`clock`), and what fades did (`fade`: changes that faded or were drawn
  at once for reduce motion, the steps, the recent step gaps' median and
  worst; `Faraday::take_fade_counts`).
  Where a pass's time goes beyond the buckets: a `part` row for the
  input rescan, the stick scan, the timings and boot reports as whole
  calls and each write of the clock, and a `slowest` line with
  the slowest pass that drew and how much of it nothing explains.

### 3.3 Scroll physics (`faraday-core/src/motion.rs`)

One `Motion` state in `Faraday`. `Faraday::scroll_slot()` returns the
active region's offset (the Learn or word-list sheet's, or the
screen's), and `Faraday::with_region` hands it to the physics with its
extent; a motion left from another screen or sheet is stopped.

- **Pixel-rigid offsets.** `Motion` keeps the exact offset and writes
  the region's offset rounded to whole device pixels, carrying the
  remainder. Every item is then translated by the same whole number of
  pixels and the page moves as one sheet.
- **Pan (`Scroll`)**: moves 1:1 at once; the velocity is tracked as an
  exponentially weighted average of `dy / dt` between ticks (about a
  50 ms window).
- **Coast (`ScrollEnd`, touchscreen lift)**: velocity decays as
  `v ← v · e^(−dt/τ)`, τ = 325 ms (Android's and iOS's "normal" feel
  sit between 300 and 500 ms), and stops below 0.02 px/ms. A coast
  is cancelled by any new touch, pan or wheel.
- **Nested regions**: a wheel, a key or a finger goes to the innermost region under it that can still move that way (the distance still to glide counted), else to the one outside it, so a region at its end passes the wheel outward. Only the top layer's regions take any; the top layer is the highest layer of any control or region drawn.
- **Wheel**: each `Wheel` adds to a remaining distance; each tick moves
  `remaining · (1 − e^(−dt/τ))`, τ = 45 ms, so a notch settles in about
  140 ms, and notches that arrive while it glides add up and speed it.
  Keys (Up, Down) use the same glide. Since 2026-10-12 the notch's
  distance is the layout's, not the screen's: the shells send 48 pixels
  a notch (`motion::SHELL_NOTCH_PX`), which the core reads as a count of
  notches and glides `motion::WHEEL_NOTCH` = 56 units each, the keys the
  same. Before, 48 device pixels a notch was 48 units on a 1× screen but
  24 on a scale-2 panel, half of a browser's notch (Chrome 53 CSS pixels,
  Firefox about 57); the owner asked for a shade over a browser's.
- **Rubber band**: a pan or coast that pushes past an end stretches
  instead: the displayed overscroll for a pushed distance `x` is
  `(1 − 1 / (x · 0.55 / d + 1)) · d` with `d` the viewport height (the
  iOS curve). On release, or when a coast reaches the end, the
  overscroll returns with a critically damped spring of about 300 ms
  (a coast's remaining velocity is carried into the stretch first).
  The wheel and keys clamp and never stretch.
  - Ends come from the last frame: each scrolled screen and sheet calls
    `Ui::region(Region, |ui| …)` (or `region_open` and `region_close`
    where one closure does not fit), which clips the view, draws the
    content and reports the view and `max`, and
    `Faraday::extent` keeps that, with the screen and sheet it was drawn
    for. A move is clamped to it, and what a pan pushes past it becomes
    stretch.
  - The stretch is drawn when the region is closed (`Ui::region_close`),
    after the active region's content layer is kept
    (`Canvas::keep_layer`, when a frame asks for it, `docs/FRAMES.md` §3.1): the viewport's pixels
    shift (`Canvas::shift`), the gap is filled with the page colour, and
    hits inside the viewport shift with them. Toasts, the ? button and
    sheets are drawn after, so they stay put.
- **Touchscreen drag**: a press that moves past the slop on a scrolled
  region becomes a pan (the press is cancelled, as now), and the lift is
  a `ScrollEnd`. Faraday Demo's host (its menus, Samples' sheet and the
  strip's row, `faraday-host/src/scroll.rs`, `docs/DESKTOP-HOST.md` §5) and the
  Starter (its page and its sheet, `faraday-starter` `scroll.rs`,
  `docs/STARTER.md` §3.1d) move by the same `Motion`, a `Motion` of
  their own each, past the same slop (`motion::SLOP`).
- **Overlay scrollbar**: a 3-unit thumb at the viewport's right edge,
  shown while the region moves and fading out over 300 ms after 800 ms
  of rest. Regions that do not overflow show none.

### 3.4 Render cost (`core/faraday-draw/src/canvas.rs`)

- **Clipped shapes without a mask.** A shape whose bounds lie inside the
  clip is filled with no mask. A shape whose bounds lie inside the clip's
  columns but cross its top or bottom edge, the scroll case, is filled
  into the band of rows the clip covers, which is a contiguous slice of
  the pixmap (`PixmapMut::from_bytes` over those rows), with no mask.
  Only a shape crossing a side of the clip still takes the mask. Applies
  to every path primitive (rounded rect fill and stroke, circle, line,
  arc).
- **No second frame for a clamp.** A flow page that finds its offset past
  the end clamps and draws again at once (`flow::contained` returns
  `again`); with `Motion` doing the clamp readback, the clamped frame is
  the next animation frame instead of a second full render.
- Measured again after these; only if a column page is still over 4 ms
  at 1920×1080: skip cards wholly outside the viewport, and cache an open
  card's measured height instead of measuring it by drawing it.
- Later, for slow boards only: scroll by copying the rows that stay
  (`Canvas::shift`) and redraw the exposed strip, and
  convert and write only the rows that changed.

### 3.5 Visual polish

- **Hover**: rows, buttons, the sidebar items, a step's Your choices rows
  and the ? button gain a hover look (a state layer in the content
  colour, THEMES §8). `Ui::hovered` is found from
  the last frame's hits, like `pressed`; a frame is drawn only when the
  hovered action changes.
- **Motion** (Settings › Appearance, a two-segment button, Material's segmented button; F352): **On**
  or **Off**, one setting, never two, **On on a first start on every machine and screen**: the
  desktop, the stick, the Pi's panel and its HDMI screen. Its line says what the chosen one does: On,
  "Pages and steps fade; sheets and the guide slide in"; Off, "Everything changes at once". **Off is
  Reduce motion**: nothing slides, glides, coasts, stretches or fades: a change of screen, sheet or
  theme is there at once, a worksheet's follow lands at once, a dice tumble and its pause are
  skipped, and a wheel notch moves at once with no coast and no stretch past an end. There is no
  Speed: the times are fixed (below). It is kept with the other settings (`motion=on|off` in the
  settings file and the kept set, always written; `faraday-settings` `file.rs`). A kept
  `motion=smooth`, `crossfade` or `full` reads as On, `reduced` as Off, and a word the file does not
  know leaves On; a kept `speed=` line is ignored and no longer written. No machine and no screen
  chooses a default of its own, and Motion never changes while Faraday runs: the display's
  `external` fact, which the stick adapter sets when a DRM connector gives an EDID, chooses nothing
  (F222's Off on an external screen is superseded). Faraday reads no system setting for reduced
  motion (no shell reports one). The times are fixed: a change of menu page, a flow's entry and
  leaving and the guide's slide take 600 ms (`motion::PAGE_TURN_MS`, Material's long 4), a step
  inside a flow 300 ms (F350 point 9, spec 04 §8.3); every other duration below is still the one it
  names.
- **The aim** (owner, 2026-12-09, F350): as little motion on screen as the work allows. The panes' surfaces
  never move; between pages the screen only fades out and in. What moves is the guide's slide beside the panes
  and the guide's side sheet (below), the small menus' unroll, progress, the dice and toasts.
- **Motion** (all time-based, all off under Reduce motion):
  - The fade through applies to a change of page or screen
    alone. A sheet or dialog on a computer is not a page change for it: it
    blends over 200 ms (`motion::FADE_MS`), linear, the page staying visible under it, and Off shows it at
    once (owner, 2026-11-23). The guide's tab fades the same way. The
    guide's pane, on a window that holds it beside the menu pane (the menu pane keeps
    `FLOW_CARD_MIN`, 1776 dp of window with the sidebar), slides in from the page area's right
    edge over 600 ms on the emphasized curve (`motion::SLIDE_MS`; the screen template places it by
    `Ui::slid_in`, from the motion store's frame time) while the menu pane's right
    edge moves left with it (the container's glide, over the same time), the `SPACER` between them
    constant and the menu pane's centred
    column moving half as far as the edge; the session pane and the search stay where they are
    (owner, 2026-12-09, replacing the pair's glide of 2026-11-24). Closing is not the reverse yet:
    the pane goes at once and the menu pane's edge glides back. A sheet or dialog on the small panel
    (the Pi and small windows; a bottom sheet) comes up from the foot of its frame over the same
    time (`sheet::framed_by`, by `Ui::slid_in`) on top of the 200 ms blend the runtime gives
    every sheet; it stays 200 ms on a wide window. Where the menu pane would keep less the guide is,
    by the owner's plan, a side sheet over its right, sliding in from the window's right edge: not
    built (next stands the strip at the foot there). Under Off they are there and gone at once. The
    one movement of a pane is this edge's; nothing else glides. A page that showed a secret
    is kept as a fade's source like any other, in a wiping buffer, and emptied when the fade ends or is cut short
    (F350 point 13, `docs/SECRET-LEAKS.md` §5);
  - a toast rises in over 200 ms on Material's standard decelerate
    curve and fades on its standard accelerate (`motion::TOAST_MS`,
    `Out::toast_shown`), shown 4 s (`tokens::TOAST_SHOW_MS`);
  - a change of step in any flow (every step flow is on the container,
    `docs/FLOW-CONTAINER.md`) fades
    through over 300 ms (F350 point 9; `hub_layout::STEP_MS`; Material's medium 2):
    on Material's full emphasized curve (`tokens::EASE_EMPHASIZED`), as
    Material's fade through is: the old card goes out to the page's
    surface over the first 35% of the eased progress
    (`motion::STEP_FADE_OUT`, about the first 105 ms at 300 ms), and the new one
    comes in over the rest (`motion::step_fade`), at the same place, the
    frame outside the card cross-fading over all of it. Material's fade
    through runs 450 ms with the incoming view scaling up from 92%;
    Faraday leaves the scale out until the Pi's timing allows it, and
    keeps 300 ms since a card moves a smaller area than a page (F296). On a
    page scrolled it fades only the card in view and the new step starts
    at its top. With reduce motion the step is there at once. A step that
    shows or takes a secret, or leaves one that does, fades like any other, whole
    (F350 point 13, replacing F337's 48 ms fade out): the outgoing card is a kept copy of the
    last frame in a wiping buffer, emptied when the fade ends or is cut short, and the incoming
    card is drawn live; the step's state is dropped at the press. No card grows
    open and nothing glides to an open card: only the current step is
    drawn, at one place, so there is nothing to grow or to glide to
    (the fade through is every flow's step change; `ease_open` serves
    the chart's side sheet below);
  - a chart node's side sheet, on the wide layout (DESIGN §4.16),
    slides in from the window's right edge over 400 ms on Material's
    emphasized decelerate (`motion::SIDE_SHEET_IN_MS`, medium 4) and
    out over 200 ms on its emphasized accelerate
    (`motion::SIDE_SHEET_OUT_MS`, short 4), the page's room narrowing
    and widening with it; the ticks keep it in step with the open sheet
    (`Faraday::chart_side_tick`), and another node's sheet replaces it
    where it stands;
  - a batch added on Add randomness puts a pressed state layer in the
    accent behind its added line, easing to nothing over 400 ms on
    Material's standard curve (`tokens::PRESS_EMPHASIS_MS`, medium 4,
    `Faraday::own_tick`), from the first tick after the batch, so a
    still picture shows the line at rest;
  - a change of theme, mode or contrast (a different `Theme`, the triple
    of THEMES §3) cross-fades the whole frame the same way, over 350 ms
    (`motion::THEME_FADE_MS`, Material's medium 3), on Material's
    standard curve (`motion::ease_move`),
    since every pixel changes colour: it is a change like any other to
    `Faraday::fade_begin` (the theme is part of what a frame drew), so
    it is at once with reduce motion, runs to its end, and a second theme pressed mid-fade
    starts from the frame on screen;
  - a change of screen or sheet, of the Learn sheet's tab, or of Learn's
    supporting pane (it opening, closing or changing its tab, which
    Material's side sheets animate, LAYOUT §6; `Faraday::fade_begin`
    keeps whether the pane stood in what a frame drew, so the open pane
    following a change of screen is one fade),
    takes 600 ms (F352; `motion::PAGE_TURN_MS`) on the emphasized easing
    (`tokens::EASE_EMPHASIZED`) and shows as the Motion setting says: On fades
    through (a plain blend of the frame before into the new one over an eased 150 ms was
    over in three frames and read as a flash, 2026-10-12): the old page out to
    the surface over the first 35% of the eased progress
    (`motion::STEP_FADE_OUT`) and the new one in over the rest
    (`Fade::page_through`, the same way as a step's card). The session pane and the menu
    pane stand at the one place every page has them (`Ui::session_pane_at`, set by the pane
    container and by a flow's pair, F350), so nothing is moved: the two panes' pixels where
    the two frames agree stay, and what differs fades through, the pane's changed pixels
    blending; a window that is one column on one side and holds the pair on the other
    fades through whole. The pane's glide between two places
    (`Canvas::blend_shifted`, `glide::lerp_rect`) goes with the places. Where Learn's pane opens or
    closes beside the menu pane the edge moves as the guide's slide above says, the rest of the page staying;
    it is not a change of page. A change of menu page takes 600 ms; Off shows the new page at once. A change of page opened mid-fade
    starts from the frame on screen and fades through whole. A step's
    fade, the theme's, a toast's and the chart's side sheet keep their
    own times. The frame that shows the
    change draws the new screen in full, keeps it aside
    (`Canvas::swap_pixels`, no copy) and shows all the old one; the
    fade's clock starts at the tick after it, backdated one frame, so a
    slow first frame does not use the fade up. Each step after that
    nothing else asks a frame for blends the two kept frames
    (`Canvas::blend_within`, `Faraday::fade_step`) and draws nothing
    again, so a screen slow to draw fades as smoothly as any other; a
    frame something else asks for (a hover, a toast, a scroll) is drawn
    in full and kept aside again. Under On a change of page
    changes the whole canvas at every step (it goes out to the surface
    and in), so each step blends the whole canvas and says the whole
    window changed; what follows holds for a theme change and
    a step's fade only. A step blends only where the two
    frames differ (2026-10-29): the frame drawn in full that keeps the
    new one aside blends the whole canvas once and notes the bands
    where the two differ, 16 pixels at a time, rows with about the same
    columns sharing a band (`Canvas::blend_noting`), leaving out the ring
    Faraday Demo's focus border draws over every frame
    (`Faraday::set_edge_drawn_over`); the steps after blend those bands
    alone, and the app says they are what changed
    (`Faraday::take_changed`). Faraday Demo's host passes them on, with
    the strip and the border where its colour changed, as the window's
    rectangles (`Parts::changed`), and the window copies, converts and
    presents those alone and hashes no row (`faraday-window` `Shown`),
    where before every step blended, hashed and converted the whole
    window and gave the compositor every row (`docs/SPEED.md` §13). A step part of the way asks for the
    next itself, so the shell keeps drawing from the first one (the
    desktop shell answers a frame's own asks after presenting it). A frame drawn while a secret was typed or shown fades like any other (F350 point 13): the
    kept copy of it (`Faraday::secret_typed`, `Faraday::secret_shown`) is the fade's source and is
    emptied when the fade ends, at a lock, a hide and when the page is left (`docs/SECRET-LEAKS.md` §5). At
    once with reduce motion, and only then: a machine that shows a fade's
    steps far apart shows steps (2026-11-16; a gate that turned fades off
    when the median step gap was over 55 ms, and back on after a run of
    fast frames, is deleted). The core still times the gap between each
    two steps of a fade that follow one another (not the frame that shows
    the change, not a frame drawn in full, not any other motion, and not
    the steps of a change of theme, whose first frames are slow on a
    small machine), keeps the last nine with when each was taken, and
    reports the median and worst of those under 30 s old
    (`motion::FADE_GAPS_KEPT`, `motion::FADE_GAPS_FRESH_MS`,
    `Fade::step_timed`, `Faraday::take_fade_counts`) in the timings
    lines, which say how smooth fades are on a machine. They change
    nothing. A new display size starts the gaps again.

    Why (2026-10-22, owner: fades on the sidebar's items, none on
    opening Learn, and none on switching tabs after). Each frame of a
    fade used to draw the new screen in full and blend it; the Learn
    sheet's frame draws the page under it, puts back the frosted copy
    and lays out a page of text, and its frosted page differs from the
    page before at every pixel, so its fade's frames cost about 2.3
    times a change of screen's (14 ms against 6 on the build machine
    in a 2560 × 1600 window; on a slower machine past two refreshes,
    three steps in 200 ms). The gate then timed every tick that asked
    for a frame, so those gaps, a scroll of a page slow to draw, and the
    gap from a motion's last frame to the 50 ms idle tick all counted
    against the machine; five slow gaps of nine turned fades off, and
    nothing timed a gap again until something else moved, so they
    stayed off. The Learn sheet's tabs were not a change the fade knew.
    Now a fade's step costs a blend alone (5 ms for Learn, under 3 for
    a change of screen, same window), the blend runs a byte at a time so
    the compiler takes many at once, only a fade's own steps are timed,
    and old gaps are forgotten (`tests/all/transitions.rs`,
    `faraday-core/src/work/budget/fades.rs`).

    The median and the late clock are there because the frame a sheet
    opens on frosts the page under it, the slowest frame the app draws
    (40 ms at 1080p, about twice that in a window with twice 1080p's
    pixels): a smoothed mean counted it, judged the machine too slow and
    cancelled the very fade the sheet had started, which is why the
    owner saw none on the ? button (2026-10-12). `Faraday::settle` ends a
    fade and the next frame is drawn at rest, so the snapshot tool and a
    test that reads pixels see the screen itself;

    The 2026-10-07 removal (item 3.9) judged fades under the timer
    pacing, which doubled or dropped a frame every few seconds: a fade
    shows every such slip as a flicker in brightness. With frames paced
    by the compositor (§3.2) they are tried again;
  - Faraday Demo's host (`docs/DESKTOP-HOST.md` §3 to §5; owner,
    2026-10-25): its menus and Samples' sheet fade in over Material's
    medium 1 on the standard decelerate and out over its short 3 on the
    standard accelerate; the focus border round the app's frame changes
    colour over short 4 on the standard curve; a stick pill the app asks
    for pulses three times, then holds its highlight; the one die tumbles
    for short 4 after its values are entered. Each is at once (the pulse
    a steady highlight) under Reduce motion, and each asks for frames only while it runs;
  - the codex32 worksheets' views (checksum and translation) follow the entry's work
    (`docs/CODEX32.md` §7.5, owner 2026-10-24) as smoothly as the
    fades: the place is worked out once when the front moves to another box, and the
    view moves there, across and down, over 300 ms (`motion::SHEET_FOLLOW_MS`, Material's
    medium 2) on Material's standard curve (`motion::EASE_STANDARD`), each
    frame placed by the time it is drawn at. A new place mid-move
    enters the curve where its speed, for the way left, is the view's,
    so the speed carries on without a step (`faraday-atoms`' `follow`,
    `Ui::follow_view`); a drag, the wheel or a key stops it; motion off
    places the view at once. Only the cells in the view are drawn in each frame.
- **Depth**: soft shadows only under what floats (sheets, toasts, the
  network menu), pre-blurred once per radius and blur and drawn as nine
  pieces, so a shadow costs a few blits. Cards keep a flat surface with
  a 1-unit edge.
- **Scroll edges**: when a column is scrolled away from its top, a
  hairline and a short shadow fade in under the page's top edge.
- **Frosted sheets** (last, optional): when a sheet opens, the page
  under it is blurred once (downscaled, box-blurred, upscaled) and kept
  until the sheet closes; each frame copies it instead of the scrim.

### 3.6 Light mode

Moved to `docs/THEMES.md` (§3, §12) and `docs/DESIGN.md`. Changing the
mode cross-fades from the old colours to the new (§3.5), as a change of
theme does, and is at once under Reduce motion.

### 3.7 Named themes

Moved to `docs/THEMES.md` (§2, §12, §13) and `docs/DESIGN.md`.

### 3.8 The caret and the scrollbar (2026-10-07)

- The caret of the field typing goes to blinks: on 530 ms, off 530 ms
  (`motion::CARET_HALF_MS`), back on at every key or press; steady with
  reduce motion. `Ui::caret` and `Ui::caret_char` draw it; a frame is
  asked for only when a caret was drawn and its half changes. On next
  the runtime keeps the time of the last key or press, sets `Ui::caret_on`
  from it for each frame, and asks a frame at a tick only where the last
  frame drew a caret and its half has changed (`Painted::caret_turned`).
  What else changes by itself says when: an animated code's sheet gives
  `Ui::turns_at` the moment its next code goes up, and the runtime draws
  a frame at the first tick from then and none before for it
  (`Painted::turned`), so each code of a set stands for its whole time.
- The overlay scrollbar is 6 units wide and can be held: a press within
  16 units of a scrolled region's right edge (`ui::BAR_GRAB`) takes it,
  on the thumb from where it was taken, elsewhere on the track with the
  thumb's middle brought to the press, and the page follows the pointer
  or finger until it lifts. With the pointer over that edge the bar
  shows in full. `ui::BarGeometry` is where both drawing and holding
  find it.
- Every scrolled region uses it (2026-10-08): the word-list sheet and
  the Learn sheet, which drew a thin bar of their own that could not be
  held, now report their region with `Ui::region` like a page.
  The stick visit's file list keeps its own bar, which is held and
  dragged by itself (`Action::VisitBar`).

### 3.9 The stick's touchpad: click-and-drag and tap-and-drag (2026-10-19)

Owner-asked 2026-10-19: dragging a scrollbar with a
laptop's touchpad did not work on the stick. The pad should do what a
person's laptop does under Linux (libinput) and Windows (Precision
Touchpad), so the core sees what a mouse sends: Down, Moves, Up.

**What was wrong.** Two gestures failed, for two reasons
(`faraday/shells/stick/src/pointer.rs`, `cursor.rs`):

- *A held click and a second finger.* On a clickpad the finger that
  presses rests on the pad; the drag is made with a second finger. The
  pad was followed by `ABS_X`/`ABS_Y`, the kernel's single-touch
  emulation, which tracks the oldest contact, so the pointer followed
  the resting finger and the moving one moved nothing. And any two
  fingers on the pad (`BTN_TOOL_DOUBLETAP`) were a two-finger scroll,
  held button or not, so the core got scrolls between the Down and the
  Up instead of Moves.
- *Tap-and-drag.* A tap was sent whole on the lift, Down and Up
  together, so there was nothing held for a second touch to drag.

**The standard behaviour.** From libinput's documentation (Tapping,
Clickpad software buttons), its API header (`libinput.h`, drag lock)
and its source (`evdev-mt-touchpad-tap.c`, `-gestures.c`),
and Windows' Settings > Touchpad defaults:

- Tap-to-click: a touch that lifts within the tap timeout (libinput
  180 ms) having moved less than the tap motion threshold (libinput
  1.3 mm) is a tap. libinput presses the button when the finger lifts
  and releases it when the tap timeout runs out with no new touch.
  Windows has tap-to-click on by default and publishes no timings.
- Tap-and-drag: a touch that lands within the tap timeout of a tap's
  lift keeps the button held; the finger then drags, and lifting it
  releases the button. A touch that lifts again at once is a double
  tap: release, press, and the wait again. On in libinput where tapping
  is on, and on in Windows ("Tap twice and drag to multi-select").
- Drag lock: libinput's default is off (lifting ends the drag at once;
  it has an optional timeout or sticky mode, and a short automatic lock
  only when the finger lifts at the pad's very edge). Windows ends the
  drag on lift. Chosen: **no drag lock**.
- A held click and a second finger: the pressing finger is ignored and
  the pointer follows the finger that moves; no finger scrolls while
  the button is held (libinput, `evdev-mt-touchpad-gestures.c`: while
  a clickpad is clicked, or a tap-and-drag holds the button, it forces
  one-finger mode, so the fingers move the pointer and do not scroll;
  a finger in the button area does not move the pointer. Windows: click
  with one finger, drag with another).
- Software button areas (libinput, about 10 mm at the bottom of a
  clickpad, the default on PC clickpads; clickfinger on Apple's) decide
  which button a click is. The core has one button, so every click is
  the left one and the areas are not needed for that. libinput also
  stops a thumb resting in that strip from moving the pointer or
  counting as a scroll's second finger.

**Chosen rules, with numbers.**

- **Contacts by slot.** A pad that reports multitouch axes
  (`ABS_MT_SLOT`, `ABS_MT_TRACKING_ID`, `ABS_MT_POSITION_*`) is followed
  contact by contact. In each packet the contact that travelled
  furthest (|dx| + |dy|) is the one that moves the pointer; a contact's
  first position after it lands moves nothing, so landing or lifting a
  finger never makes the cursor jump. A pad with no multitouch axes is
  followed by `ABS_X`/`ABS_Y` as before.
- **Held click.** While `BTN_LEFT` is held, every finger's travel is a
  move and none is a scroll; two fingers that were scrolling when the
  button went down end their scroll first. So a press is Down at the
  cursor, the moving finger's travel is Moves, the release is Up.
- **Two fingers, no click:** a scroll, as before (natural direction,
  the pan's carry kept).
- **Tap:** a touch that lifts within **180 ms** (`TAP_MS`, libinput's
  tap timeout; 200 ms before) and carried the cursor no further than
  `TAP_TRAVEL_PX` steps (§3.2) presses at the cursor on the lift (Down)
  and holds it for 180 ms. If no finger lands in that time it comes up
  (Up): a click. The main loop asks the cursor for the release on every
  pass (`Cursor::due`); while it is held the loop is on the frame grid,
  so it is at most a frame late.
- **Tap-and-drag:** a finger that lands within 180 ms of the tap's lift
  (measured on the kernel's timestamps) keeps the press held; its
  travel is Moves, and lifting it is Up, whenever that is. Lifted again
  within 180 ms without travel, it is a second tap: Up, Down, and the
  180 ms wait again. A second finger joining the drag moves the pointer
  with it rather than scrolling. A finger that lands later than 180 ms
  after the lift ends the click (Up) first and is a plain touch: it
  moves the pointer, and may be a tap of its own.
- **No drag lock**, as libinput's and Windows' defaults. libinput's
  automatic lock at the pad's edge is not copied: it needs the pad's
  size, which the shell does not read (it uses no ioctls).
- **No acceleration** (F43 stands): one count moves the cursor by the
  arrow's scale times `--pointer-speed`.
- **Not done:** the software button areas and the bottom-strip thumb
  rule, which need the pad's size and resolution in millimetres
  (`EVIOCGABS`). Until then a thumb resting on the pad while another
  finger moves counts as a second finger, and so scrolls unless the
  button is held.

Tests (`faraday/shells/stick/src/pointer.rs`, `pointer::tests::pad`,
synthetic multitouch packets through the pointer and the cursor to the
core's events): a held click and a second finger moving give Down,
Moves following the moving finger, Up; tap, quick touch and move give
Down, Moves, Up on the lift; a single tap is Down then Up after the
wait; two fingers with no click still scroll; a touch 300 ms after a
tap is a plain move; and a held click and a second finger dragging the
scrollbar of Settings at 1280×800 scroll the page to the top and press
nothing. `cursor.rs` tests the tap states directly: the wait, the
drag, the double tap, the slow touch, two fingers during a drag.

## 4. Tests

User-facing behaviour only (`CLAUDE.md`):

- `faraday-core/tests/all/scroll.rs`, rewritten to the new rules: a wheel
  notch glides and ends exactly 48 pixels on; notches in quick
  succession add up; a pan moves at once; a pan then `ScrollEnd` keeps
  moving and comes to rest; a pan past the top stretches and springs
  back to the top; the wheel at an end does not stretch; offsets are
  whole pixels after any of these; a touchscreen drag scrolls a page.
- `faraday-core/tests/all/hover.rs`: hovering a button changes its pixels
  and `HoverEnd` restores them; hovering does not press.
- `faraday-core/tests/all/appearance.rs`: Settings › Light turns the page's
  background light and Dark turns it back; a QR stays black on white.
- `faraday-draw` canvas: a rounded card cut by a scroll region's top and
  bottom draws the same pixels on the fast path as through the mask.
- Stick shell: two fingers lifting send `ScrollEnd`; a hi-res wheel's
  half notch scrolls half a notch; the pan carries its remainder.

## 5. Notes for whoever changes this next

- Every scrolled screen draws its content through `Ui::region` (or
  `region_open` and `region_close`, `region_reported` where it clips
  itself) and gives the extent; a new scrolled
  screen must too, or it has no ends, no stretch, no fades and no bar,
  and must be added to `Faraday::scroll_slot`.
- A driver that takes pictures of the screens calls `Faraday::settle`
  first (the snapshot tool does), and draws a frame after a press before
  scrolling, as a shell does: a scroll stops where the last frame said
  the page ends.
- A fade's steps blend the kept frames only while no frame is wanted;
  anything that changes what a frame shows calls `Out::redraw`, and is
  drawn in full; only the region's own motion (a pan, a wheel's glide, a
  coast, the spring) calls `Out::moved`, a frame that may move the rows
  already drawn (`docs/FRAMES.md` §3.4). A change that alters the screen
  without asking for a frame would be shown only when the fade ends. A tick asks
  for the fade's next step through `fade_due`, not `dirty`.
- Tests that read pixels after a change tick at 16 ms first, as a shell
  does (`tests/all/transitions.rs`, `tests/all/scroll.rs`).
- Settings scrolls now: it outgrew 800 units with Appearance and Motion.
- On the desktop, a `Tick` is sent on every `RedrawRequested` when the
  window is Wayland's (`Shell::paced`); a change that needs a tick before
  a frame gets one there and must not add a second. A shell on a
  compositor that does not send frame callbacks to a hidden window
  relies on the 50 ms timer for its ticks meanwhile; do not remove it.
- The stick compares the converted frame with the one on the panel
  before writing; anything that writes to the framebuffer around the
  shell's `draw` (as `blank` does) clears `previous`, or the next frame
  is written in part over something else. A console sharing the
  framebuffer on a developer's machine is not noticed: its marks stay
  until the rows under them change. The image has no console.

