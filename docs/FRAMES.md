# Frames: what the runtime draws, keeps and hands out

**Kind:** Spec
**Open:** The runtime builds `View` and `Show`, calls the root's frame, keeps the hit targets, the Tab order, the pointer state and the laid facts and sends the laid facts once, and runs the blends of a change of page, of sheets or of theme in bands across the cores; the painting of the kit's call list into the buffer in bands (built on the Pi alone, §1 step 4), the motion store's moves (scrolling, `Fx::View` orders, page offsets), the frames kept for fades and sheets and the hold control's completion are the kit's and wait for it (spec 04 §7, §8).

This is how the runtime draws a frame (spec 05 §2.5) and what it keeps between frames. The kit draws
(spec 04); the runtime owns what outlives a frame.

## 1. One frame

1. `View` and `Show` are built from shared borrows (05 §4.1): `Show` carries the wording, the memo
   and the note on show, and goes to `present` alone.
2. A `Ui` is built over the canvas with the last frame's pointer state, the motion store and the
   theme from `view.settings`; `Root::frame` presents then draws. The screen model is a local of
   `Root::frame` and is dropped when it returns. The canvas is the runtime's, kept from frame to
   frame (`Painted::canvas`): each frame clears its pixels in place (`Canvas::begin_again`) and
   keeps its glyph and shape caches, so a screen drawn again fills no outline again and allocates
   no pixels. It is made anew only where the display's size or the scale changed
   (`Canvas::made_for`), and a lock drops it (05 §7.2 step 7).
3. `Ui::finish` gives the `FrameOut`: hits, the Tab (`reach`) order, anchors, scrolled regions, laid
   facts, the `secret` flag, the pace and the page's and sheets' anchors.
4. The drawing is painted as each call is made; a kept frame shown over the new one and a pane's
   glide run in bands of rows across the cores, the first on the root's thread
   (`runtime/faraday-runtime/src/bands.rs`, spec 05 §2.5 step 4); on the Pi the device app's
   whole frame is recorded and painted in those bands. A fade's later steps that nothing else
   asks for draw nothing: the frame as drawn is kept and the kept frame shown over it in the rows
   the two differ in (`Painted::step_kept`). The frame drawn is compared
   with the frame buffer (wiping, P13) a row at a time, in bands of at least 64 rows and 256 Ki
   pixels, and only the rows that differ are copied into it
   (`runtime/faraday-runtime/src/changed.rs`): the frame's changed list is those rows, for every
   frame drawn since the root last took one, so the window copies, converts, keeps and damages
   them alone (`adapters/faraday-window`, `Shown::copy`, `keep_into`) and the stick's panel takes
   them alone, converted or as they are (`Presenter::present_parts`). The first frame, a new size
   and the first frame after a lock say the whole display. A frame the window or the stick did
   not put out makes the next one it puts out compared whole, since the next list counts from
   the frame not put out.
5. The laid facts are compared with the last one sent for each anchor. Each that differs, or is the
   first, becomes the root's `press(press)` and is handled as one event after the frame; one more
   frame is drawn if that dispatched anything. A fact that changes again in that frame is sent after
   the next event; a debug build asserts that layout settles in one frame.

## 2. What the runtime keeps

- The last frame's `FrameOut`, the pointer (position, down, the focused press) and the focus
  order. No model or state holds any of them (V3).
- A press is hit-tested against the last frame handed out, the one the person saw: the top layer
  drawn (the highest layer of any control or scroll region) takes presses and, of its hits, the last drawn wins. The press is sent when the contact
  lifts on the hit it went down on, then passes `refuses` against the current state (R9).
- Tab and Back-tab move the focus along `reach`; Enter presses the focused control; any other key
  is the root's `input`.
- While one fade runs over a frame drawn at rest, that frame as drawn and the rows the fade
  writes, wiped when the fade ends, at a lock and at a change; and the room a region's rows were
  kept in, given back to the next frame for its own (both listed in `Runtime::seen`'s `kept` or
  counted in its `canvas`).
- Notes queue; one comes up when the one before has been up for the note interval by the runtime's
  clock, and the change draws a frame.

## 3. At a lock

The frame buffer is zeroed, the call list and the frame's output are dropped and the waiting view
orders are dropped (spec 05 §7.2, step 7), so no pixel of the screen before the hide stays in the
runtime.
