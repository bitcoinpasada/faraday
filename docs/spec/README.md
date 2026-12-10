# The architecture specification of Faraday next

**Kind:** Spec
**Open:** each section's own **Open:** line says what is not built.

The architecture specification decides how `next` is built, for every feature; what each feature
does is in the feature and area documents (`docs/README.md`, "What the specification is"). It fills in `docs/plan/ARCHITECTURE-PLAN.md` from the inventory of `main`
(`docs/migration/inventory/`): the layers and what each may depend on, the port, the
application, presentation and the UI kit, the runtime, the composition roots, the tests, the
conventions, the skeleton manifest and the method of migration. Each section is a Spec with an
`**Open:**` line; later sections use the names and terms of earlier ones. Open the section that
answers the question and read only the part needed. A reference such as `05 §2.1` is section 05
(the runtime), paragraph 2.1; a rule such as R7 is named in the paragraph cited.

## Overview

`next` is a set of crates in layers; a crate may depend on the layers below it and on nothing
else, and one lint reads each crate's declared layer and refuses every other edge (01 §1, the layers
in one view; `lint-layers`). The product is a state machine. A shell turns what happens (a
touch, a key, a camera frame, a finished disk write) into an event; the application turns an
event into messages, state changes and effects; the shell carries the effects out; and the
screen is drawn again from the state. Nothing in the application does I/O, and no shell knows a
feature.

- **The domain** (01 §2, the domain crates) holds cryptography, Bitcoin and file formats,
  parsers, the key boundary (`faraday-keys`) and the wording. It depends on no other layer.
- **The port** (02, the port) is the one contract between the app and every shell: events in,
  effects out, the frame out (01 §3, P1). Each ask carries an id and its answer comes back as an
  event (02 §2.2); secret-bearing values are wiping types (02 §6).
- **The application** (03) is the kernel's shapes: a `Feature` has a `State`, a `Msg` and an
  `update` that returns `Effects` (03 §2.1); a composite routes its children's messages and is
  the only way one feature reaches another (01 §4.3, A5 and A6); a step flow is one typed state
  machine driven by one runner (03 §9); a worker's answer is a message that carries its own
  context (03 §8.1). The shared owners (the session, the vaults, the settings) are read through
  `View` and changed only by message (03 §7).
- **Presentation and the UI kit** (04) draw in two stages: a feature's `present` works out what
  a screen shows into a model, and its `page` draws that model through the kit's templates and
  organisms; a page draws nothing itself (01 §5, V1; 04 §12.6, K22). The kit goes from tokens
  through atoms, molecules and organisms to templates (01 §6.1).
- **The runtime** (05) owns the model, the queue and the effect dispatch, the worker pool, the
  memo and the last frame. It handles one event and everything it causes before the next, first
  in first out (05 §2.1, R7), hit-tests a press against the frame the person saw (05 §2.2, R9),
  and at a lock seals the vaults, carries what must survive, wipes, drops the model and restarts
  (05 §7.2; 01 §8.4, L2). It is generic over a product and names no feature (01 §7.1, R1).
- **The composition roots** (06) are three products, the device app, Faraday Demo and the
  Starter, plus a tour root that never ships. Each is a binary that holds the command line,
  its adapters and the loop, over a product crate that implements the runtime's `Root` (06 §1).
- **Tests** (07) hold one invariant each, owned by one layer, under a header of Invariant,
  Regression and Owner (07 §1, TS1 and TS2; 07 §3, the header).
- **Conventions** (08) are the repository's rules outside the code: `CLAUDE.md`, the documents
  and their kinds, the decisions record (08 §4 and §5).
- **The manifest** (09) lists every crate and module with its layer, edges, public types and
  function signatures; it is the skeleton the tree is checked against (09, its opening).
- **The migration method** (10) gives each module of `main` one fate (copy, port, rewrite or
  drop), recorded in the mapping, and the order and review of a port (10 §2, MG2; 10 §5).

Key material lives in `faraday-keys` and leaves it only through named reveals; no layer above
the domain defines a type that holds a secret, and the model is never `Clone` (01 §8, K-1 to K-3
and L1).

The layers, from the roots down. An arrow is "may depend on"; the table in 01 §1 is the rule, and
this picture leaves out the edges to the port and the domain that almost every box has.

```text
  ROOTS (06 §1)     device app | Faraday Demo | Starter | tour root (never ships)
                    a binary: command line, its adapters, the loop
                          |                                     |
                          v                                     v
  PRODUCT CRATES (06 §1)                             ADAPTERS (01 §7.2)
  one `Root` per product, its frame                  the shells' I/O: stick, window, camera,
                          |                          scanner, disk and grant processes, the
              +-----------+-----------+              Starter's operating system side; never
              v                       v              the application or the runtime
  RUNTIME (05)              COMPOSITES, FEATURES               |
  queue, dispatch,          a composite routes its children;   |
  workers, memo, lock,      a feature is `State`, `Msg`,       |
  last frame; names no      `update`, and `present` ->         |
  feature                   model -> `page`                    |
              |                       |                        |
              |           +-----------+-----------+            |
              |           v                       v            |
              |   PARTS, KERNEL        PRESENTATION KERNEL     |
              |   `Ctx`, `Effects`     `Present`, `Page`       |
              |           |                       |            |
              |           |                       v            |
              |           |        UI KIT (04, 01 §6.1)        |
              |           |        tokens > atoms > molecules  |
              |           |        > organisms > templates     |
              |           |                       |            |
              +-----------+-----------+-----------+------------+
                                      v
                    PORT (02): events in, effects out, the frame out
                                      v
                    DOMAIN (01 §2): crypto, formats, keys, parsers, wording
```

One press, from the touch to the next drawing (05 §2 and §2.5, 04 §1):

```text
  a touch on the screen
     |   the display's adapter makes an `Input::Touch` event          (02 §3.4)
     v
  root loop: `Adapters::poll` gives the event to the runtime          (02 §1)
     |
     v
  runtime: finds the hit target in the last frame, then `refuses`     (05 §2.2, R9)
     |   `Root::press` addresses a message to a top state
     v
  `route` -> composite -> the feature's `update(state, msg, cx)` -> `Effects`   (03 §2.2, A9)
     |
     v
  runtime walks the effects in order, until the queue is empty        (05 §2.1, R7)
     |   `Then`, `Out`, note   a message at the back of the queue
     |   `Ask`                 root -> adapter `carry`; the answer is a later event (05 §3.1)
     |   job                   worker pool; its end is a message with its context  (05 §5.3)
     |   change                the shared owner's `update`, then `Done`             (05 §3.2)
     v
  runtime draws one frame: `View` and `Show`, then `Root::frame`      (05 §2.5)
     |   `present(&State, &View, &Show)` gives the model; `draw` fills a template
     |   `Ui::finish` gives the hits, anchors and laid facts            (04 §1, V5)
     v
  root paints the frame through the display's adapter; the next press meets this frame
```

| Section | What it decides |
|---|---|
| [01 The layers](01-layers.md) | Every layer, what it may and may never depend on, which crates sit in each, how features reach one another, where key material may live and how it crosses layers, and the lint or compiler rule that holds each |
| [02 The port](02-port.md) | The one contract between app and shells: events in, effects out, storage and the camera behind it |
| [03 The application layer](03-application.md) | Reducers with effects, step flows as typed state machines, and worker answers as messages |
| [04 Presentation and the UI kit](04-presentation.md) | `present` and `draw`, and the kit's components by atomic level |
| [05 The runtime](05-runtime.md) | The queue, the memo, the workers, the lock and the restart |
| [06 The composition roots](06-roots.md) | The device app, Faraday Demo and the Starter, and the features each holds |
| [07 The test architecture](07-tests.md) | One invariant per test, the layer that owns each rule, and the test-header lint |
| [08 Conventions for next](08-conventions.md) | Its `CLAUDE.md`, its documents and its decisions |
| [09 The skeleton manifest](09-manifest.md) | Every crate and module, its public types and traits, and its function signatures |
| [10 The migration method](10-migration.md) | How each of `main`'s modules is copied, ported, rewritten or dropped |
