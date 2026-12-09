# Cheaper drawing: what is left

**Kind:** Spec
**Open:** all but these changes: the shadow worked out from kept columns and rows (§5), the bands shared out by what they paint (§6), the glyph cache searched once, the glyph blit a row at a time and the clear as a copy of memory (§7), a region's rows kept only where it scrolls (§3, §10), and a fade's later steps drawing nothing and blending only the rows that differ, in bands (§6), are built and counted by instructions; every other figure is a forecast reasoned from the code and from the measurements of `docs/FRAMES.md` §1 and §7, to be timed as `docs/SPEED.md` §7 says before a change is made. A recorded frame painted in bands on threads measured slower on a PC than painting it as it is drawn (§6), and on the desktop that was measured again after §10 and still holds, so the runtime records and paints a whole frame in bands on the Pi alone. On next also: main's text, not yet checked against next's kit: the pages it describes are built on next only in part (the Starter's pages are not), and what it cites of main's `faraday-core` resolves at main's frozen commit.

`docs/SPEED.md` holds what keeps costly work out of drawing and
`docs/FRAMES.md` how a frame reaches the panel at its refresh rate. This
document holds what a read of the drawing code found after both: where a
frame still spends time it need not, what each change would give, and what
was looked at and is not worth building. The rules of `docs/FRAMES.md` §2
hold for every change here: the same pixels, a fallback that is always
right, drawing reads, nothing tuned to one machine.

## 1. What to expect

No change left doubles the speed of every frame. A frame drawn whole can
become 1.1 to 1.5 times quicker, depending on the screen; a few kinds of
frame can become ten times cheaper or more.

- **A caret's blink, a clock's second, a tick while a job runs.** Each is a
  whole frame now: about 13 ms on Home and up to about 37 ms on Files on a
  Pi 3B+ at full clock (`docs/FRAMES.md` §1). Repainting only what changed
  (§3) would make each 1 to 2 ms.
- **A whole frame of a screen with long lists** (Files, Vault contents,
  Wallets): 1.2 to 1.5 times quicker, from §2.
- **A whole frame of any other screen:** 1.1 to 1.2 times quicker, from §5
  to §7.
- **A scroll step** costs what the frame does beside its pixels and a
  strip, so §2 is what shortens it, and §3 keeps it a moved frame in more
  cases.
- **A scroll step in Faraday Demo in a large window:** 1.2 to 1.4 times
  quicker, from §4.
- **A fade's step on the stick:** one comparison of the whole frame less,
  0.5 to 1 ms on the Pi, from §4.
- **A frame on a panel turned a quarter or a half:** its conversion 3 to 4
  times quicker, from §4.

For smooth scrolling on the Pi, §2 comes first: Files and Vault contents
miss a refresh on the work beside their pixels alone (`docs/FRAMES.md`
§3.5). Then §3's cases where a scroll step falls back to a whole frame,
and the refresh wait that does not follow the screen on the Pi
(`docs/FRAMES.md` §6, open there), which is what tearing and pacing depend
on. §5 to §7 shorten a frame drawn whole (a change of screen, a sheet's
first frame) and do nothing for a scroll step.

## 2. Lists worked out more than once a frame

What a frame does beside its pixels is 46 to 78 per cent of it
(`docs/FRAMES.md` §1). Most of what is left of that is a list built again
on every call, reached through `View`'s deref to `Faraday` and so past the
drawing memo (`docs/SPEED.md` §3.3). Each fits the memo as `backups()`
does (`faraday/faraday-core/src/drawing/memo.rs`): filled once in a frame,
gone when the frame ends, so nothing kept can go stale and a decision
still works from the state as it is.

- **`vault_files()`** (`faraday/faraday-core/src/vault/mod.rs`) builds its
  list on every call, copying every item's facts, and removes doubles by
  comparing each pair (`vault/area.rs`, `same_vault_files`,
  `summary_of_file`). It has 57 call sites; Home, Vault contents and Files
  call it several times a frame.
- **`vault_wallets_with_keys`** (`drawing/kept.rs`) keeps nothing and walks
  the vault's rows again (`vault_rows_now`) for each open vault, twice a
  frame on Files. This is the item `docs/FRAMES.md` §7 leaves open under
  Files.
- **`loose_keys()`** (`faraday/faraday-core/src/wallet.rs`) asks for a
  wallet's slots, a new list, for each key and each wallet; Wallets and
  three other screens call it. The fingerprints in use, gathered once,
  answer the same question.
- **Home** (`faraday/faraday-core/src/screens/home.rs`): `home_jobs` builds
  the lead of every rule and `home_job` keeps the first; `home_ways` makes
  new strings of subtitles that are fixed text; `tiles` measures each label
  twice. This is most of Home's allocations a frame. The rules are tried in
  the same order, stopping at the first that holds.
- **A list row out of sight** is measured about four times before it is
  passed over (`faraday/faraday-ui/src/roles.rs`, `list_item_as` and
  `list_item_height`, which each ask for the row's lines). The height stays
  exact, since the scroll's extent is worked out from it.
- **A file card** is measured and then drawn, two walks of its wraps and
  two lists made (`faraday/faraday-core/src/screens/files.rs`); `docs/FRAMES.md`
  §7 names it.
- **Small things made each frame:** the date as text for the wallet chart,
  the lists of hits, reach and tips in `render_frame`.

The budget tests count a frame's allocations (`docs/SPEED.md` §8.3); the
ceilings there fall with these changes.

## 3. A whole frame drawn where a rectangle changed

A tick sets the frame to be drawn whole (`Out::redraw`) when the caret
blinks, while a job runs and when a clock's second passes
(`faraday/faraday-core/src/lib.rs`, the tick). So a focused field draws the
whole screen twice a second, a running job at every tick, and Settings, Set
the time, Codes and a vault entry with a one-time code once a second.

A scroll step is a moved frame only when nothing else asked for the frame
(`docs/FRAMES.md` §3.3). It is drawn whole while a sheet is open, a toast
shows, a clock is in view, a job runs, or something is pressed or under
the pointer (`faraday/faraday-core/src/fade.rs`, where the moved frame is
refused). A scroll on a vault entry's page with its code showing is
therefore never a moved frame.

The design: a frame asked for by one of these alone repaints the
rectangle that changed (the field's caret, the clock's text, the busy
mark) over the frame kept from before, and tells the shell that rectangle
in `Parts::changed`. A scroll step with one of them in view is a moved
frame and that rectangle. The caret already tells the moved frame it was
drawn (`moved_drew`). It is held as the moved frame is: a test that draws
each such frame both ways on every screen and compares the bytes, with a
whole frame wherever the rectangle cannot be told. This is new design, not
a tuning; it comes after §2 and is timed first.

Built beside it: a region takes its rows for a later step to move only
while its content does not fit its view (`kit/faraday-atoms/src/region.rs`,
`region_rows`): no step can move a region that does not scroll, and the
copy, and its wipe when the next frame replaces it, cost as much as the
view's pixels. The rows are taken into room sized for them at once
(`Canvas::copy_region`), not grown a row at a time. Held by the device
product's `rows_kept` test and measured in §10.

## 4. What the core knows about a frame and the shells do not use

- **Faraday Demo's host** gives the window no moved region and no changed
  bands but a fade's (`faraday/faraday-host/src/lib.rs`), so every other
  frame hashes every row of the window (`faraday/shells/window/src/view.rs`,
  `Shown::copy`): at 3840 × 2160 about 33 MB read for a scroll step. With
  the moved region passed on, the window puts the region's rows without
  hashing them and hashes only the rows outside it. `docs/FRAMES.md` §3.6
  says the Demo ignores the moved region; this uses it for the hash alone
  and still moves no rows inside the window's buffer.
- **The stick is given no bands for a fade's step**
  (`faraday/faraday-core/src/fade.rs`, `parts_moved`, which leaves
  `changed` empty; only the host reads `take_changed`). And where the frame
  is written unconverted, on the Pi, the presenter returns before it reads
  the bands (`faraday/shells/stick/src/present.rs`, `present_unconverted`,
  `present_staged`) and compares the whole frame with the panel's kept
  copy. Taking the bands there, as `Panel::write_known` does on the
  converting path, removes that comparison on each step. On next this is
  built: the runtime's frame says the rows it changed, and the Pi's path
  writes those rows alone (`Presenter::present_parts`, `docs/FRAMES.md` §1
  step 4).
- **Bands given beside a moved region are not used** (`present.rs`): the
  frame is then compared whole. The bands serve for the rows the move did
  not bring.
- **A turned frame is converted on the calling thread**, a pixel at a time
  in tiles (`adapters/faraday-stick-adapter/src/fb.rs`). The panel's rows are disjoint
  slices, so they split across the cores as the unturned conversion does.
- **On a PC the converted frame is copied once more** into the panel's kept
  copy (`adapters/faraday-stick-adapter/src/panel.rs`).
- **The conversion starts its threads at every frame** (`fb.rs`,
  `convert_keep`, `compare_convert_keep`); see §6.
- **A window buffer of unknown age** takes every row at every frame
  (`view.rs`). `--timings` on a Wayland desktop says whether the age is
  given.

## 5. Shadows

Built. A shadow works out once what depends on its column alone (the
distance outside the shape's straight part, and the darkness of a row level
with it) and once per row what depends on the row alone, so a side pixel is
a lookup and only a corner's pixel takes the root
(`kit/faraday-draw/src/surface.rs`, `shadow`, `ShadowRoom`): the same bytes.
Its table of darkness and its columns are kept, in the canvas's list for a
shadow painted on the whole canvas and in each band's room, so a shadow
allocates nothing once they have grown. Counted with `tools/op-cost`
(`draw-cards-1366x768`, six frames of a page of twelve raised cards at
1366x768): 337.2 million instructions before, 274.9 million after, a fifth
of the frame. A square root computed another way would move some pixels and
is not proposed.

## 6. The bands

- **Bands are shared out by what they paint.** Built: before a run of
  calls is painted in bands, each call's box (a line of text's rows and
  about as many columns as it has characters) is added to the rows it
  covers, and the rows are cut where each band has about as much to paint
  (`kit/faraday-draw/src/canvas/list/bands.rs`, `Split::share`). Any split
  gives the same bytes. Counted on `draw-cards-banded-1366x768` with each
  band painted alone: the largest of four bands fell from 88.1 to 77.6
  million instructions, an eighth; the four together cost 2 per cent more
  (more shapes cross an edge and go through a band's scratch).
- **A frame recorded and painted in four bands on threads was slower than
  painted as it is drawn on a PC**, so the runtime records it on the Pi
  alone (the device app on an ARM target with more than one core,
  `bands::records`), as main did there (main's Pi 3B+: a mean frame of 13.1
  ms fell to 9.5, the slowest of five seconds from 36 to 16.5). On the desktop
  painting as it is drawn stayed faster when measured again after §10.
  Timed in
  Faraday Demo (release, the build machine, twelve threads; Settings
  opened and left six times, a tick each 16 ms, the time of the runtime's
  draw per tick): the drawing and its paint took 2.6 ms whole and 3.1 ms
  banded at 1366x768, 4.4 and 6.5 at 1920x1080, 15 and 27 at 3840x2160 at
  1.5. The four bands' own times added up to 6.1 ms at 1366x768, 2.3 times
  the whole drawing on one thread; callgrind puts most of it in tiny-skia's
  path fill: a band paints every path that crosses into it whole, into a
  scratch the canvas's size, and every path in a band but the first goes
  through that scratch. Painting a path wholly inside a band straight into
  its rows, moved up by the band's top, changes pixels (the band tests
  fail), so that is not a way. What is left: a path rasterized once for
  all the bands it crosses.
- **A kept frame shown over the new one and a pane's glide run in bands of
  rows** (`Canvas::show_kept`, `Canvas::blend_shifted`; the kit's
  `Canvas::over_rows`, the runtime's `bands.rs`): at most four, each at
  least 256 Ki pixels. Built. The same timing per tick of a change of page:
  4.6 ms on one thread and 4.2 in bands at 1366x768, 9.3 and 7.7 at
  1920x1080, 32.7 and 30.5 at 3840x2160 at 1.5 (8 bands: 29.5). A step's
  card fade (`fade_region`, `fade_to_background`) runs in the same bands.
- **A fade's later steps draw nothing.** Built: the frame as drawn is kept
  and each step shows the kept frame over it in the rows the two differ in
  alone (`Canvas::show_kept_between`, the kit's `Canvas::over_runs` sharing
  those rows among the bands; the runtime's `Painted::step_kept`), the same
  bytes as drawing the frame again. Counted with callgrind on one band, the
  device app's Home to Settings, five steps 16 ms apart (a scratch bench, the
  release profile): 186.5 million instructions a step
  before and 126.6 after at 1920x1080, 593.6 and 411.3 at 3840x2160 at 1.5
  (the first of the five steps is still drawn, since the press left its
  control hovered; the figures include the test harness's own copy of each
  frame). `tools/op-cost` holds the step itself
  (`fade-step-1920x1080`, `fade-step-3840x2160`, six steps over every row).
- **A frame at rest takes a region's rows into the room of the rows kept
  before** (`Ui::set_spare_rows`): no allocation, wipe or free at each
  frame. Counted the same way, a frame of Home drawn again at rest:
  58.9 million instructions before and 31.0 after at
  1920x1080, 346.8 and 113.7 at 3840x2160 at 1.5. No ARM count: callgrind
  was run on the build machine only.
- **Threads are started for each pass** (`runtime/faraday-runtime/src/bands.rs`,
  `std::thread::scope`, as main's `faraday/faraday-core/src/fade/bands.rs`). Threads kept from frame to frame, given the same
  rows, save their starting: 0.1 to 0.3 ms a whole frame on the Pi, a
  guess. `docs/FRAMES.md` §7 measured what a round of threads costs when it
  tried the frost in bands.
- **A band's scratch is zeroed over the canvas's whole width** for the rows
  a shape touched, where only the shape's columns were written (`bands.rs`,
  `clear_scratch`). Measured and left: zeroing only the shapes' columns,
  row by row, cost 5.9 million instructions more on
  `draw-cards-banded-1366x768` than the one whole fill, since a page's
  shapes reach across most of its width.

## 7. Text and small loops

- **A glyph found in the cache is searched for once.** Built
  (`kit/faraday-draw/src/fonts.rs`, `GlyphCache::glyph`): a cache the last
  miss took over its budget is emptied before the next search rather than
  as the miss is filled. 276.4 million instructions before, 274.9 million
  after on `draw-cards-1366x768`. A table by character for ASCII, for each
  face and size, is what is left of this.
- **A wrapped line's advances are added three times:** by the wrap, by
  `text::width`, and as the line is drawn (`canvas.rs`, `text_wrapped`;
  `Ui::wrap_marked`). The wrap holds the width when it ends a line and can
  return it.
- **`Ui::fit` and `Ui::wrap_lines`** do not use the table of ASCII advances
  that `text::wrap` builds for long text, and `fit` adds the whole string
  before it adds the part that fits.
- **The glyph blit takes a row as one slice** and writes a fully covered
  pixel of an opaque colour as the colour (`surface.rs`, `blit_glyph`):
  the same bytes. Built: 280.5 million instructions before, 274.9 million
  after on `draw-cards-1366x768`.
- **A frame painted in bands looks each glyph up when the call is recorded
  and again when it is painted** (`canvas.rs`, `text_with_face`). The cache
  must be filled before the bands paint, so only a glyph wholly inside the
  clip could give its advance without the lookup: a small gain for a change
  that is easy to get wrong.
- **`Canvas::text` and `Canvas::icon`** find the face at every call; `Ui`
  keeps it (`docs/FRAMES.md` §7).
- **The clear** is a copy of memory. Built: it writes the first row a
  pixel at a time and then copies what is filled after itself, doubling
  (`surface.rs`, `fill_rows`, for the canvas and a band alike): the same
  bytes, at the speed of a copy whatever the optimizer makes of the loop.
  At 3840x2160 it fell from 33 million instructions a frame to about 5
  million, nearly all of them the copy (§10). The camera preview
  divides in floating point for each pixel (`surface.rs`, `luma`), on the
  scanner sheet alone; `fade_to_background` blends a channel at a time, on
  a disabled control alone.

## 8. Looked at and not proposed

- **A cache of stroked outlines**, the candidate `docs/SPEED.md` §3.3
  leaves open. It would keep the outline's making and not its filling,
  which is most of a stroke: a few per cent of a frame at most. The
  stroker's own share is timed before anything is built.
- **The core's canvas handed to the panel** to save the Pi's last copy
  (`docs/FRAMES.md` §6 point 4). The core needs its canvas for the next
  moved frame, so the copy would move into the core; 0.1 to 0.3 ms.
- **A second buffer for the write's thread**, so a frame is not held for
  the write before it: another copy of the frame, and not before §4.
- **Least-recently-used eviction in the glyph cache** removes one slow
  frame in a session at the largest sizes (`docs/SPEED.md` §3.8) and
  nothing from any other.

Found tight, with nothing to change: a rectangle's fill, opaque and
translucent; the fade's blend; a QR code's modules; the rounded fill; a
path's put-back outside the clip; the conversion loops; the Pi's
unconverted write; the arrow; the host's hand-over of the app's frame;
glyphs placed on whole pixels with icons kept as glyphs; lines out of sight
measured and not drawn.

## 9. What comes first

§2 needs nothing before it and is the least risk. §4's items are small
and separate from each other. §3 is the largest change and the largest
gain for typing, waiting and a clock in view; it follows §2, so that the
whole frame it falls back to is already cheaper. §5 to §7 are each on
their own. Each is timed before and after as `docs/SPEED.md` §7 says, and
on a Pi's dev card with `--timings` where the gain is the Pi's.

## 10. A whole frame at desktop sizes

Measured on next's device product (release, symbols kept, one thread;
Home, Vault contents with the test vault's wallets loaded, and Files, each
drawn whole again at rest, nothing moving), the build machine, the median
of 21 frames; and with callgrind, the instructions of the runtime's
`draw` over 36 frames (nine of each screen), divided by them. A frame at 480x640 cost no more than main's,
but it grew with the pixels three times as fast: at 3840x2160 at scale 1.5
it was 285 million instructions a frame, and 55 ms for Home. Where it grew, per frame at 3840x2160:

| What | Before | After |
|---|---|---|
| The wipe of the region's rows kept the frame before (`zeroize`, when the next frame replaced them) | 158 M | 0 on a page that fits |
| The copy of the region's rows (`Canvas::copy_region`, grown as it was filled) | 32 M | 0 on a page that fits; one copy where it scrolls |
| The clear (`Canvas::clear`) | 33 M | under 1 M of its own, about 5 M in the copy it makes |
| The shadows (`surface::shadow`) | 35 M | 35 M |
| The whole `draw` | 285 M | 66 M |

At 480x640 the whole `draw` went from 17.4 to 13.7 million; main's whole
frame at 3840x2160 was 137 million on one band (`docs/FRAMES.md` §1's session). In wall time
(ms, before and after, Home, Vault contents, Files):

| Size | Home | Vault contents | Files |
|---|---|---|---|
| 480x640@286 | 0.92 → 0.72 | 1.10 → 1.09 | 0.52 → 0.25 |
| 1920x1080@160 | 4.8 → 2.3 | 3.9 → 2.5 | 5.8 → 2.8 |
| 1892x2079@240 | 9.5 → 5.0 | 8.9 → 6.0 | 13.6 → 8.7 |
| 3840x2160@240 | 54.9 → 10.0 | 33.3 → 11.8 | 56.2 → 17.3 |

Of what is left at 3840x2160, the copy into the frame buffer
(`Painted::paint`, 2.9 to 5.2 ms) and the canvas zeroed as it begins again
(1.6 to 2.0 ms) are each a pass over the whole frame. `tools/op-cost`
holds a frame of a page of cards at each of the four sizes
(`frame-page-*`; 1967.6 million instructions before and 1883.9 million
after at 3840x2160, a page of shadowed cards where the shadows weigh
most).

**Bands on the desktop**, measured again after this in Faraday Demo
(Home drawn whole, the drawing recorded and painted in four bands on
threads against painted as it is drawn, the build machine, the median of
41 frames): 1.63 against 2.14 ms at 1366x768, 2.86 against 5.04 at
1920x1080, 6.09 against 10.68 at 1892x2079 and 10.42 against 20.89 at
3840x2160. Painting as it is drawn stays the desktop's way; §6 says why
bands are slower.
