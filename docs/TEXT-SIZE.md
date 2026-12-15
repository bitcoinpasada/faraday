# Text size

**Kind:** Spec
**Open:** §1, §2, §5 and §6 are main's text, not yet checked against next's kit (but for §6's settings file, whose write is checked against `keep_settings`), and what they cite of main's `faraday-core` resolves at main's frozen commit. Of §7's tests, 1 to 4 and 7 are built (1 and 2 in the device product's journeys, 3 in the settings owner's file tests, 4 and 7 the navigation's test in the templates); 5 and 6 are built (the device product's tests, `nothing_is_cut_or_overlapped_at_larger_on_*` and `word_entrys_keys_are_all_on_the_screen_at_larger_and_type`); only the first screenful of each page is checked, and a sheet's heading block wraps where it does not fit (the Power sheet's lead "The computer powers off, or restarts" is whole at Larger on the wide window); 8 and 9 are not built, nor the Starter's setting.

Settings › Appearance gains **Text size**: Standard, Large, Larger. It
makes text larger and lets the layout make room for it. It is kept as
the theme is kept. The Starter has the same setting. The owner's
choices are F85 (2026-10-23).

## 1. How type size works now

- **Design units.** A screen is laid out in dp. `Faraday::display`
  (`faraday/faraday-core/src/lib.rs`) works out `f`, the pixels per dp:
  the window's fit to 1280 × 800 dp on a wide display (no more than a
  quarter beyond the screen's density), the density itself on a small
  panel and inside the Starter, times the person's **Display scale**
  (`scale_pct`, Settings' 75 % to 200 %). Every length and every text
  size is multiplied by `f`.
- **Text size.** `Ui` carries the person's factor (`Ui::set_text_size`,
  once a frame, from `Settings`); `Ui::font` multiplies every size by
  it and `Ui::line_as` every role's line, so the type roles
  (`kit/faraday-atoms`) and the sizes written in place both
  scale. `Ui::fixed_text` draws at factor 1; `Ui::text_fit_as` fits a
  one-line slot down to Standard; `Ui::row_height`, `button_height`,
  `field_h` and `row_icon` give a component's height and its row's icon
  at the text size, each its token at Standard (§5).
- **The size class's type scale.** `faraday_draw::geom::Scale` carries
  `tokens::type_scale_pct` (Small 100, Mobile 110, Wide 130) and the
  narrow cut on Small (`tokens::narrow_text`). The class is
  `SizeClass::of` the canvas's display, by its diagonal in inches.
- **faraday-ui cancels the class's scale.** `Ui::font`
  (`kit/faraday-atoms`) divides a size by `tr`, the canvas's
  type factor over its length factor, so a size a Faraday or Starter
  screen asks for is that many dp at every class. The class's type scale
  reaches only what `faraday-draw` draws with `Font` directly. The narrow
  cut on Small stays.
- **The ramp.** `kit/faraday-tokens` names TITLE 20, BODY
  16, LABEL 14, CAPTION 12 and a few sizes of their own
  (`FIELD_ACTION_TEXT`, `SCAN_TILE_TEXT`, `PASS_CODE_TEXT`). Many screens still write a size in place
  (`ui.text(x, y, 13.0, …)`) and a line's advance in place (`y += 24.0`);
  `tools/lint-tokens.counts` counts them.
- **Heights.** Rows, buttons and fields have heights named in tokens
  (`ROW` 56, `MENU_ROW` 72, `MENU_ROW_SMALL` 52, `FIELD` 52,
  `TEXT_FIELD` 40) or written in place (`wrap_buttons(…, 38.0, …)`).
  Text is placed in them by `text_mid`. Paragraphs wrap (`Ui::wrap`,
  `wrap_slices`) and their cards grow with them.
- **The layout.** `self.compact` (one column) is decided from the
  window in dp at its density times the Display scale (F101), divided
  by the text factor (`Faraday::layout_window`, §4).
- **Kept.** `stick/settings.rs`'s `settings_body` writes `scale=`,
  `theme=`, `text=`, `motion=` and the rest; the kept set carries it across a
  lock, and `faraday-settings.txt` on the boot stick across a power-off.
  The desktop app's kept set is in memory (`Boxes::Memory`), so it lasts
  across a lock but not across quitting. The Starter keeps its Text
  size only once installed, in a settings file of its own (§6).

**Finding.** The Display scale was applied after the one-column
decision: a 1280 × 800 window at 160 dpi with Display scale 200 % kept
the wide layout and drew it into 640 × 400 dp, so the sidebar and the
page were cut off. The Display scale now counts in the same decision as
Text size (§4): that window is 640 × 400 dp and takes one column
(`faraday/faraday-core/tests/all/text_size.rs`).

## 2. The setting

| Choice | Factor | Token |
|---|---|---|
| Standard | × 1.0 | none |
| Large | × 1.2 | `TEXT_LARGE_PCT` = 120 |
| Larger | × 1.4 | `TEXT_LARGER_PCT` = 140 |

- `faraday_ui::TextSize` (beside `Theme`): `Standard`, `Large`,
  `Larger`, with `id()` (`standard`, `large`, `larger`), `from_id` and
  `pct()`, read from the two tokens. One type for Faraday and the
  Starter.
- The factor multiplies the size a screen asks for, after the session's
  `f` and the Display scale, and leaves the class's own handling as it
  is: the narrow cut on Small stays, and `Ui::font` still cancels the
  class's ramp for faraday-ui text.
- Settings › Appearance: a **Text size** row under Contrast, its
  options as Contrast's are, the chosen one selected: Standard, Large
  and Larger (`TextSize::OFFERED`). A stored `text=larger` reads as
  Larger. Pressing one lays the screen out again at once (as
  `Action::Scale` does: `display` again with the last display) and saves
  the kept set.
- The strings, in `core/faraday-strings/src/en/`:
  `settings_text_size` "Text size", `settings_text_standard`
  "Standard", `settings_text_large` "Large", `settings_text_larger`
  "Larger".

## 3. What scales and what does not

The factor is applied in one place, `Ui::font`, so `measure`, `line`,
`wrap`, `wrap_slices`, `text` and everything built on them see the larger
size. What must keep its size draws inside `Ui::fixed_text`, which sets
the factor to 1 for what it draws and puts it back.

| Text | At Large and Larger |
|---|---|
| Paragraphs, notes, Learn and About pages, sheets' text, step text, results | Larger; wraps; the card or page grows and scrolls. |
| A row's label and value (list rows, menu rows, value rows, stacked rows) | Larger; wraps to a second line where it does not fit; the row grows to its lines (§5). |
| Titles: a page's title, a card's title | Larger; wraps. |
| A button's label, a choice's label | Larger; the button grows to its line (height) and `wrap_buttons` puts fewer on a line. |
| One-line slots that cannot grow: the small panel's bar title, a mode pill, a chip, a tag, a board chip's name, a chart node's name, the viewfinder's state line, the field above a keyboard | Fit-down: the largest size from the asked size × factor down to the asked size that fits the slot's width (`Ui::text_fit_as`), then cut with an ellipsis. Never smaller than Standard. |
| A tab's label | Larger; a tab row whose labels do not fit takes each tab at its own width and scrolls; a label wider than the whole row wraps to two lines and the row grows (Material 3 Tabs). |
| Data in the mono face: fingerprints, hex, paths, addresses, xpubs, txids, descriptors | Larger; addresses and keys already break by character and wrap. Inside a chip or a node, fit-down. |
| Keyboards: keys, the candidate strip, the kana grid, the card pad, the dice pad | Unchanged (`fixed_text`). Their sizes are set by what must fit on the panel. |
| QR codes and SeedQR, the scanner's picture | Unchanged: they are pictures. Their captions are text and grow. |
| The booklet's drawings in Make codex32 shares: the checksum and translation worksheets' cells (their characters, box numbers, letters and `+` `=` marks), the string's boxes and their numbers, and the die tracks' pads and dice | Unchanged (`fixed_text`): each is drawn in a cell or pad sized for it, as the booklet prints it (`docs/CODEX32.md` §7.1, §5.5). The worksheet's heading, the tracks' heads and each die's name are text; a die's name before its track fits down. |
| A row's icon (the leading icon of a list, menu or value row) | Grows with its label, by the same factor (F85); the row's height is §5's. |
| Other icons (`ICON`, `ICON_SMALL` elsewhere, glyphs, the wordmark) | Unchanged. |
| The structure chart's lines and the board's boxes | Lengths unchanged; their text as one-line slots or wrapping labels as above. |

No length grows with the text except a height that text sets (§5).

## 4. How each layout copes at Larger

The window's class counts the text factor and the Display scale. Let
`t` be the text factor (1.0, 1.2, 1.4) and `s` the Display scale
(0.75 to 2.0). The window is the display's size in dp at the density
it is laid out at, times `s` (pixels per dp is dpi / 160 × `s`, F101;
a display under 360 dp across at its own density is laid out at 360,
F342), both sides divided
by `t` (`Window::of_px`, `Ui::size_class`, `faraday_present::window_by`);
its class by width and whether it is short or low choose the
navigation and the columns as `docs/LAYOUT.md` §2 and §3 say, the
window classes of Material 3 (F92):

- compact and short (under 600 dp wide and 480 dp tall, the Pi panel):
  Home is the menu of places;
- compact, not low: the navigation bar at the foot;
- medium and expanded (600 dp and over), and a low window that is not
  compact and short: the rail;
- large and extra-large (1200 dp and over) and not low (600 dp tall):
  the expanded rail.

So Larger needs a window 1.4 times the size Standard needs for each
step, the same step a narrow window takes. The pixels per dp are
unchanged by `t`: the expanded rail at Larger draws at the same dp
widths with larger text. The thresholds are the window classes' own
tokens; no number is written in place for them.

At 160 dpi (density 1) and Display scale 100 %, the smallest window
that takes each:

| | Standard | Large | Larger |
|---|---|---|---|
| The rail | 600 dp wide | 720 dp wide | 840 dp wide |
| The expanded rail | 1200 × 600 | 1440 × 720 | 1680 × 840 |

So a 1280 × 800 desktop window at Larger takes the rail; a 1920 × 1080
window keeps the expanded rail. The Starter's held app and its own
pages follow the same classes once the Starter is built on `next`.

**The small panel** (the Pi's 480 × 640 at 286 dpi and the smallest,
240 × 320 at 143, both laid out at 359 × 479 dp, F342) has no smaller layout to step down
to. There, at Larger:

- Home's menu: a label that no longer fits the 144 dp between icon and
  chevron wraps to two lines and its row grows; Home scrolls instead of
  showing every row at once.
- A step page: its text wraps and the page scrolls; the step's buttons
  stay at its foot.
- The bar across the top: its title fits down (§3).
- A screen with a keyboard (word entry, passphrase, the dice pad): the
  keyboard and the candidates are unchanged; the field above them fits
  down; the label above the field wraps, and when the label and field
  do not fit above the keyboard, the label's lines scroll inside the
  space left, as the candidates' strip does today.
- A sheet: its text wraps and the sheet scrolls; its buttons stay at
  its foot.

**Mobile** (the class a phone-sized display gets; only a saved QR's PNG
uses it, `docs/DESIGN.md` §3): no screen is laid out for it, so nothing
changes.

## 5. Heights that text sets

A height that holds text becomes the larger of its token and what its
text needs:

- `Ui::row_height(token, lines, pad)`: `token` at Standard; at a
  larger size `token`, or the lines' height (`Ui::line_as` per line)
  plus `pad` above and below, whichever is larger.
  List items (`Ui::list_item`), multi-choice rows, the switch row,
  segmented choices, buttons (`Ui::button`, a sheet's and a dialog's),
  text fields (`Ui::field_box`), the small panel's menu row
  (`compact::row`, its icon by `Ui::row_icon`) and the board's menu rows
  take it; their touch target is the grown row.
  A list item's headline that does not fit its line at a larger size
  takes a second line, and the item grows by it.
  `CHART_SHEET_ROW` and `MODE_ROW` hold Larger's line as they are. The
  screens' own value and stacked rows take it too.
- `wrap_buttons` and `wrap_buttons_height` take the button's height as
  a floor and grow it to the label's line plus padding.
- A line's advance written in place (`y += 24.0` after a 13 dp line) is
  replaced by the line's height and the gap the screen means:
  `ui.line_as(role)` plus a spacing token where the advance is the
  role's line and such a gap, else `ui.advance_as(role, 24.0)` (or
  `ui.advance(size, w, 24.0)` for a size written in place), which is the
  advance at Standard and grows by what the line grows. A height worked
  out ahead of drawing (a card's, for passing over one out of sight)
  adds `ui.line_grown_as` for each line it holds. Each replacement that
  drops a number lowers `tools/lint-tokens.counts`.
- `TOUCH` (48 dp) stays the floor: nothing becomes smaller than today.

Drawing reads: the row heights come from `measure` and `line`, which
are lookups in the glyph cache, so no new costly work enters drawing.
A screen that today works out a list's total height for its scroll
(`measured`) does so with the grown heights.

## 6. Kept

- **Faraday.** `text=standard|large|larger`, a line of `settings_body`
  beside `theme=`, so it is in the kept set (across a lock) and in
  `faraday-settings.txt` on the boot stick (across a power-off, read
  before the passphrase as the theme is). `apply_setting` takes only
  those three values; anything else on the line is ignored and the
  setting stays as it was. The field lives on the `Settings` area
  struct (`docs/STRUCTURE-PASS.md` §7.3), not on `Faraday`, so the
  ratchet on Faraday's fields does not rise.
- **Faraday Demo** keeps it as it keeps the theme: in memory, across
  a lock, not across quitting (F85).
- **The Starter.** The Starter's own field (`Starter::text_size`), and
  its held app's: one choice, so Transfer and Learn inside the Starter
  follow the Starter's pages (`Faraday::draw_text_at`, which keeps
  nothing). A **Text size** row at the top of the Starter's About page
  (§3.7 of `docs/STARTER.md`, F85), drawn by `Ui::text_size_row` as
  Settings draws Faraday's. It is kept only once the Starter is
  installed, as `settings.txt` (Linux
  `~/.local/share/faraday-starter/settings.txt`, Windows
  `%LOCALAPPDATA%\Programs\Faraday Starter\settings.txt` beside the
  installed Starter) holding one
  `text=` line, written whole by the desktop adapter's `keep_settings` through the
  shells' one atomic write (`faraday_storage::atomic`), so a failed write leaves the
  file that was there and nothing beside it. The shell
  reads it at start (`StarterEvent::TextKept`); the Starter asks for it
  to be written (`StarterCommand::KeepTextSize`) while a Starter is
  installed and the size chosen is not the one kept, so also at install
  for a size chosen before it. Installed's record lists it; Uninstall
  removes it and the folder it alone was in. A Starter run with nothing
  installed keeps the size for that run only, so `docs/STARTER.md`
  §5.1's "no settings or state file" holds for it.
- **Open Faraday Demo** (`docs/STARTER.md` §5.3) runs the Demo in the
  Starter's own window (F126), so the Demo takes the Starter's choice
  and a choice made in the Demo is the Starter's for the session, as
  the theme is. The desktop app's `--text larger` starts it at a size
  from the command line.

## 7. Tests

Each states what a person would notice.

In `faraday/faraday-core/tests/all/` (a new `text_size.rs`, and
`settings_file.rs` for the kept line):

1. With Larger chosen, a label on Settings is drawn taller than at
   Standard, and Large's between the two (`drawn_text_boxes`: the
   label's ink height).
2. Larger is kept across a lock: chosen, the kept set saved, a new
   `Faraday` restored from it draws the label at Larger.
3. A stick's settings file with `text=larger` gives Larger before the
   passphrase; `text=huge` and `text=` leave Standard.
4. A 1280 × 800 window at 160 dpi shows the sidebar at Standard and not
   at Larger; a 1920 × 1080 window shows it at Larger.
5. At Larger, on 240 × 320 at 143 dpi and on 1280 × 800 at 160 dpi,
   Home, Settings, New key's first steps, word entry, a sheet and a
   Learn page draw no text cut at its right edge and no two lines of
   text over each other. The canvas notes a text whose ink crosses the
   right edge of its clip (`InkKind::Text` gains `cut`); a clip's top
   or bottom edge is a scroll and is not counted.
6. At Larger on 240 × 320, word entry's keys are all on the screen and
   a press on each types its letter.
7. The Display scale at 200 % on a 1280 × 800 window gives the
   one-column layout (the §1 finding).

In `faraday/faraday-starter/tests/all/text_size.rs`:

8. The Starter at Larger draws its Home label taller than at Standard,
   and the held Transfer page follows.
9. An installed Starter at Larger is at Larger when started again; one
   run without installing writes no file. The file itself, written,
   read back and removed by Uninstall with its folder, is checked in
   the shell's install tests (`faraday/shells/starter/tests/all/`:
   `install.rs`, `windows.rs`).

The snapshot shell takes `FARADAY_SNAP_TEXT=large|larger` as it takes
`FARADAY_SNAP_THEME`, and writes `cut.txt` beside the frames listing any
frame with text noted cut or drawn over other text (test 5's check), for
the review; a snackbar, a menu or a tooltip standing over the page is
listed too and is not a fault. The
Starter's `snap` example takes the same variable (`just
faraday-starter-snap`, into `out/snapshots/starter/WxH-larger/`), and
lists the same in its `cut.txt`; the held Transfer and Learn are
Faraday's own screens, checked by Faraday's renders.
