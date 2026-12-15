# The pane container

**Kind:** Spec
**Open:** F350's pane shape stands on the menu pages (points 1 to 6). Not built: a flow's pair for a wide flow (point 11: `at_edge` and the flow's own pane stand as before; a column flow's pair is built, `panes::fixed` with the step's column centred in the menu pane's place and `FLOW_DIVIDER_CLEAR` clear of the divider, point 7), Guide's side sheet (points 8 and 9: the pane slides in over 600 ms, `Ui::slid_in`, as the menu pane's edge glides over the same time, `glided_card`; below the threshold the strip stands, not the side sheet), Settings' cards beyond two columns (`draw_cards` is built for two), and the sidebar's first-frame glide anchors, which still report the session pane's place. Guide's pane and the tile's foot still reach the container as closures, Files' session-pane content as the template's closure over the sections the page declares, and an open row's details through the page's model (§1). `Left::Own`, a page's own pane as a `Content`, is built for no page (Your choices, Check an address' scanner frame and a list and detail's list are not drawn through it); Files, its one user, declares the session pane in Files' mode.

Every page is made of panes (F322: a page draws only chrome, up to two panes, the guide
as a third, sheets, the toast and the tooltip). One template says where they stand, so a page or a
flow declares its panes and never works out a place itself. On `next` that template is the pane
container, the `panes` module of `faraday-templates` (spec 04 §12.4; spec 08 §3.2), and a page has
nothing else to place a pane with (spec 01 K6, K8). The rule it follows is F350's: minimise
motion; on the desktop sizes two full-height panes stand in the same two places on every page, and
this document is how the container is asked and what it owns.

Checked against Material 3's supporting pane canonical layout
(https://m3.material.io/foundations/layout/canonical-layouts/supporting-pane) and its side sheets
(https://m3.material.io/components/side-sheets/overview); F350 says how the shape differs from
Material (the panes keep their place and the full height whatever the page) and F322 the rules for
what a pane holds.

## 1. How a page declares its panes

A page or a flow gives one `Panes` in its model, filled by its `present`; a menu page cannot be built without it (`MenuPageModel::new` takes it, `Results` carries one):

| Field | What it says |
|---|---|
| `left` | what stands in the session pane's place: the session pane (`Left::Session`, which holds no model: the session owner presents the pane, the product frame fills it into the page's `MenuPageModel` through the composites' `fill_session` in the page's own press, and the container draws it in the page's mode; in Files' mode, `Mode::Files`, the pane's content is the page's declared sections, which the container stands in the pane with its heading and scroll), or, once a page declares one (`Left::Own`, not built), the page's own pane (Your choices, Check an address' scanner frame, a list and detail's list), a `Content` of the content organism's blocks that the page's model holds as data and the container draws through that organism, a pane no plain block draws being a `Block::Part` of its organism (spec 04 §12.4) |
| `tile` | the width rule of the content in the menu pane, which is always at the same place (§3): `Tile::Card`, reading content, one column up to `COLUMN_MAX` centred in the pane (a flow's step, Wallets, Vaults, Files' stick, Explore, Lightning, Check an address); `Tile::Fill`, wide content centred on the same line, its tiles of one fixed width and as many columns as the pane holds (Tools, Check, Settings, Home); `Tile::Detail`, a detail beside a list pane: the list pane at the left, the detail to the right margin, none where the room holds less than both (List and detail) |
| `narrow` | what a room too narrow for the pair gets (§3, "Where the pair stands"): `Narrow::OneColumn` (no pair; a flow's Your choices is the bar's sheet) or `Narrow::PaneAtRight` (a full-width step, whose list stands at the right of its work, `pane_beside_work`) |


The container has no `Tile::Equal`, no `Panes::stacks` and no look as an input: a page cannot ask for a place other than the two (F350 point 4).

`Panes` is a field of the page's model (`MenuPageModel::panes`, `Results::panes`), declared in
the page's `present` beside its code; it holds no model (the frame fills the session pane) and no coordinate (spec 04 V9). What a page gives besides its panes is in its model, never a field
of `Panes` (spec 04 §12.4), and all of it data, never a closure: its own left pane (a `Content`), the
anchor whose `Laid::Placed` it wants (`on_placed`), the tile's scroll, and the tile's foot
(`foot`: at the foot of the list where the tile holds it, pinned at the tile's foot under a
divider where the tile scrolls, the surface drawn round both by the container). The page gives
nothing for an open row's details, which come with the session pane the frame fills (the
session pane organism draws them from the session's state, `docs/SESSION-PANE.md` §2), nor for
Guide's pane, which the screen template draws from the Guide feature's model while Guide
stands as a pane. A menu page gives its parts through its `MenuPageModel` (`with_on_placed`, `tile_scroll`,
Files' session-pane content, the line at the top of the menu pane), built only through `new` and `with_*`; the template builds `Parts` from it, and
`Parts` is the templates' own.

**Open:** `Parts` is public and takes Files' session-pane content (`files`, `FilesPart`), the line at the top of the menu pane (`line`) and the tile's foot (`foot`,
`FootPane`) as closures drawn at the place given (`kit/faraday-templates/src/panes.rs`); Guide's pane is the screen
template's, which sets `Ui::stand_guide` for the container; a menu page declares Files' session-pane content as data
(`MenuPageModel::with_files`, `menu_page::FilesPane`, sections) and the template makes the closure it gives; the open
row's details come through the page's model
(`Parts::details`, `MenuPageModel::with_details` and `fill_details`, filled by the frame
through Home's, Tools', Check's and Wallets' models). The session pane has no glide of its own: it stands still (F350 point 9).

| Who (crate) | `left` | `tile` | `narrow` |
|---|---|---|---|
| Tools, Check (`faraday-tools-area`, `faraday-checks-area`) | `Session(Mode::Page)`: the page's mode | `Fill` | `OneColumn` |
| Home (`faraday-home`) | `Session(Mode::Home)`: Home's rows | `Fill`: the four first actions, an open row's details or a typed search's results | `OneColumn` |
| A typed search's results (the one search's, filled in by the frame: `Results`) | `Session`: the page's, or Home's rows | `Fill` | `OneColumn` |
| Settings (`faraday-settings`) | `Session(Mode::Page)` | `Fill`: its tonal cards | `OneColumn` |
| A step flow (the step-flow template) | `Own`: Your choices | `Card` | `OneColumn` |
| Explore (`faraday-addresses`) | `Session`: the session pane in a supporting role, filtered to the keys Explore acts on | `Card` | `OneColumn` |
| Lightning (`faraday-lightning`) | `Session`: the session pane in a supporting role, filtered to the keys Lightning acts on | `Card` | `OneColumn` |
| Check an address (`faraday-addresses`) | `Own`: the scanner's frame | `Card` | `OneColumn` |
| Files (`faraday-files-area`, `faraday-stick-visit`) | `Session(Mode::Files)`: In Faraday (F290's list) in the session pane, drawn by the session pane container | `Card`: On the stick | `OneColumn`: primary tabs |
| Backups (`faraday-backups-list`) | `Session(Mode::Page)` | `Card`: the list, a backup's detail replacing it (a fade), Back returning | `OneColumn`: the detail, turned with Previous and Next |
| Wallets and a wallet's page (`faraday-wallets`) | `Session(Mode::Wallets)`: Wallets' mode | `Card` | `OneColumn` |
| Vaults (`faraday-vault-list`) | `Session`: Vaults' mode | `Card` | `OneColumn` |
| A page whose work fills the room, its list a panel at the right (the backup board, `faraday-backup`) | `Own` | `Card` | `PaneAtRight`, asking only `pane_beside_work`: the flow template gives a full-width step's content that pane (`Ui::set_pane_beside`) and the board's list stands in it, under the places where none is given |

Every menu page declares the session pane and has a menu pane: Home, Check, Wallets, Files, Vaults, Tools, Settings and Explore, none without one (F350 point 2; the documents said before that Home declared no tile, that Settings had no pane and that Explore took the whole space). Files declares its row's `Session` (In Faraday, the session pane filtered to the files Faraday holds) with or without a stick (today `Own`, below). On the small panel no page has
panes: the templates draw the compact layouts (spec 04 V10).

A page never lists what the session holds (`docs/SESSION-PANE.md`; spec 01 K8 rule d): where a
page acts on some of it, its pane is the session pane in a supporting role, filtered to what the
page acts on, never a page's own `Content` of the session's rows.

**Open:** a page's own pane still lists what the session holds: Lightning's keys
(`app/features/faraday-lightning/src/present.rs:564`); the session pane has no
supporting role filtered to a page's items. Files' In Faraday is the session pane's, in Files' mode
(`app/composites/faraday-files-area/src/present.rs`): its lists of the session's Outbox and Inbox
without a stick (`in_faraday_lists`), and with one the stick visit's In Faraday card, listed from the same
(`app/features/faraday-stick-visit/src/present.rs`), are the page's declared sections, which the pane
container draws in the pane.

Built: Tools, Check, Home, Wallets, Files, Settings, Backups and Explore declare theirs (Backups: `Left::Session(Mode::Page)` beside a `Card` tile through the template's `draw_beside_by`, the tile holding the list of wallets or, once one is chosen, its detail with Back in it, and Back and Escape returning the list; on one column the detail stands alone with Previous and Next; Explore: `Left::Session(Mode::Keys)`, the session pane filtered to the keys, beside a `Card` tile through the menu page template's `draw_beside`; on one column, the compact window included, the keys stand over the card as rows where the session holds more than one key, `supporting_above`); the other pages do not yet. Files' In Faraday is the session pane in Files' mode (`Left::Session(Mode::Files)`), its content declared as sections (`menu_page::FilesPane`: the Found panel, then Files' lists or the stick visit's In Faraday card as a `menu_page::Body::Child`), which the pane container stands, with the pane's heading and scroll, at the session pane's place beside On the stick (the visit's card) and the menu page template draws in it; on one column the template draws Material's primary tabs over the shown card (F328 point 1, DESIGN §5's Files row), Files keeping which is shown.

## 2. What it answers

All of it is arithmetic on the room, with no state and nothing worked out from what is loaded, and
with no setting: the one shape is F350's. The room is the window less the navigation.

- `Panes::place(room, xl)` (`fixed`): the pair's `Place`, or none. The session pane stands `MARGIN_WIDE` from
  the room's left edge, `SESSION_PANE` (400 dp) wide below the extra-large class (1600 dp,
  `docs/LAYOUT.md` §2) and `SESSION_PANE_XL` (480 dp) from it; a `SPACER` right of it the menu pane
  stands and ends `MARGIN_WIDE` from the room's right edge, with no cap on a wide window. Both run
  from the first line under the top bar (`SUPPORT_PANE_TOP`) to `MARGIN_WIDE` above the window's
  foot: a pane's height is the window's and never its content's. The answer is none where the menu
  pane would be narrower than `FLOW_CARD_MIN` (560 dp): `narrow` says what the page gets then.
- `Panes::place_by(room, xl, guide)`: the same with Guide's pane beside the menu pane. `guide` is
  whether the pane stands (it counts only where `holds_guide(room, xl)`); the menu pane's right edge is
  then a `SUPPORT_PANE` and a `SPACER` left of where it was and the session pane stands still.
- `holds_guide(room, xl)`: whether the menu pane keeps `FLOW_CARD_MIN` with Guide's pane beside it, the
  one rule that replaces the thresholds of 1536, 1600 and 1920 dp. With the 240 dp sidebar and the
  480 dp session pane the window is 240 + 24 + 480 + 24 + 560 + 24 + 400 + 24 = 1776 dp. Below it the ? opens the guide as a
  side sheet over the right of the menu pane (`guide_sheet_place`), `SUPPORT_PANE` wide and as
  high as Guide's pane, Material's modal side sheet: a scrim over the rest, closed by the scrim, Escape, its close button and the ? again.
- `column(menu)`, `wide(menu)`, `Panes::content(menu)` (the one of the two the page's `Tile` takes): where content stands in the menu pane. Reading content
  is one column of `COLUMN_MAX` centred in the pane (the pane less `MARGIN_WIDE` at each side where it
  is narrower); wide content takes the pane less `MARGIN_WIDE` at each side, centred on the same
  line, its grid by the tile rule (§3, "Where content stands").
- `at_edge(room)`: a wide flow's place: the card from `MARGIN_WIDE` to the pane at the right edge,
  the work width between them (a full-width step's: the joined card's width).
- `pane_beside_work(area_w)`: the pane's width at the right of content that fills the menu pane (a
  flow's full-width step, the backup board's list); the step-flow template hands it to the content
  it draws (`Ui::set_pane_beside`).
- `limits`, `tile_surface`, `card`, `pair_card` and `divider`: the top and foot the panes scroll
  between, a menu page's tile, a flow's raised card, that card round the pair and the divider (§3,
  "The heights").
- `guide_place(room)`, `guide_room(room)`: where Guide's pane stands at the right edge and the room
  it leaves; the guide's slide and the dice sheet's column read it, no page works it out.
- `column_stands(cw, compact)`, `draw_column`: whether a page area stands a column at the right of
  its work (the work keeping `CODEX32_MAIN_MIN` beside Guide's room) and its drawing in Guide's
  place, scrolling within itself. A page declares the column's content as `Block::Beside` in its
  body; the menu page template's `draw_content` stands it there and narrows the body by
  `guide_room()`, or draws it in the body where no column stands (Make codex32 shares' dice sheet).
- `STEP_MS`: how long a step of a flow takes, half the Speed's time (`docs/MOTION.md` §3.5).

`draw` and `draw_with` draw the panes placed: the session pane through its organism, the page's own
pane through the content organism, an open row's details in the menu pane's place through the session
pane organism and Guide's pane through the content organism, all from `Parts`; in the menu page's
one column the pane above the tile for Home (whole) and Explore (its keys), and none for the other pages (Tools, Check, Settings, Wallets, Vaults: the page's own content alone, as on a compact window). A typed search's results stand in the menu pane: every menu
page declares its panes. What fills the menu pane is the page's (`docs/MENU-PAGE.md`).

Where the page stood comes back as `Laid::Placed` (`Beside` or `OneColumn`) for the anchor the page
names (spec 04 §7.3), in place of `main`'s memo written while drawing (spec 04 §7.2).

## 3. What it owns

- **The two panes' place.** Wherever the room holds the pair, the session pane and the menu pane
  stand at the places above on every page reached from the navigation, Home among them: left edge,
  top, width and height of both, and the gap, the same on every page. Nothing moves when a person
  moves between pages, enters a flow, leaves it or locks (F350 point 1); only what is drawn in them
  changes, by a fade (§3, "The time of a change of page"). The session pane is worked out from the
  room and Guide's pane alone, never from the page.
- **Where the pair stands.** From the window width where the menu pane keeps `FLOW_CARD_MIN`: with
  the rail (80 dp) from 1112 dp (80 + 2 × `MARGIN_WIDE` + 400 + `SPACER` + 560) and with the sidebar (240 dp) from
  1280 dp (the sidebar starts there, and needs 1272); below it `narrow` says: one column, as the rail's narrow windows, the phone-size window and the Pi's
  panel have it. The menu pane then is the room less the margins, the gap and the session
  pane: 568 dp at 1280, 654 at 1366, 824 at 1536, 1128 at 1920 and 1768 at 2560 (with the sidebar). A window
  resized across a threshold changes the page by a fade.
- **Where content stands.** In the menu pane, top-aligned: every page's content starts at one top
  line, the pane's `PAD` under its top, whatever the page, and a longer page scrolls inside the
  pane (the pane's edges and rounded corners stay still); only an empty state (DESIGN §4.14), "Nothing
  loaded" among them, is centred vertically in its pane when it is the pane's whole content; where the page has a foot (Wallets' and Vaults' ways in) the empty state stands at the top line with the foot under it. Reading content is one column of at most
  `COLUMN_MAX`, centred horizontally in the menu pane, so every reading page, a flow's step among
  them, stands in the same place. Wide content (Settings' tiles, Tools' and Check's grid, tables,
  worksheets) is centred on the same centre line and is wider; its grid takes as many columns of at least `CATALOG_TILE_MIN` as the pane's column holds, the tiles sharing the width equally up to `CATALOG_TILE_MAX` (one column at 568 dp). In the session pane the content fills the pane's width
  with the same padding and the same top line on every page; what is loaded keeps its place, and a
  page's own part of it (Files' In Faraday) fades in in its own place.
- **A flow's pair** is the same two places: Your choices at the session pane's place and width, the
  step at the menu pane's place, the two one card (the heights, below) whose divider stands in the
  middle of the gap between them with `FLOW_DIVIDER_CLEAR` (24 dp) of content clear on each side, so
  the step's content starts at least 24 dp right of the line. The step's column is the 720 dp
  column centred in the menu pane, so entering a flow puts the step where the menu's content was.
  A pane no longer narrows in a flow. A full-width step (Make codex32 shares' entry, the backup
  board) takes the whole joined card's width, Your choices fading out into the bar's button (F350 point 11); its work width is the card's less its padding, with the board's list at the right where it has one (`pane_beside_work`).
- **Guide beside.** Where `holds_guide` is true the guide's pane stands at the right edge and the
  menu pane's right edge, with its centred column, moves left to a `SPACER` before it: the one
  movement of a pane, over the Speed's time on the emphasized curve, the guide sliding in from just
  off the window's right edge as the edge moves, the gap between them constant, the menu pane's
  centred column moving half as far as the edge; the session pane stands still. Closing is the
  reverse. With Motion Off it is a jump. Where `holds_guide` is false the guide is the side sheet.
  Guide's pane runs from `SUPPORT_PANE_TOP` to `MARGIN_WIDE` above the window's foot, and opening or
  closing it changes no pane's height.
- **The heights** (F331: everything raised rests at level 1, and in a flow the flow's
  card alone is raised). A menu page's menu pane rests at level 1, filled surface-container-low,
  outlined in its place at High contrast (`tile_surface`); the session pane is its own card at the same
  level. A flow's pair is one card with an inset divider (F324): the card spans the two panes,
  rises to level 3 with a surface-container-low fill and has no outline but at High contrast, in
  outline-variant (`card`, `pair_card`); the divider stands in the middle of the gap, inset at its top and foot by the card's padding, and runs the card's height
  (`divider`); the panes scroll between `limits`. The surfaces do not move: the two panes become
  one card in a fade (the next point). What else goes flat in a flow is the screen template's and the
  step-flow template's (`docs/FLOW-CONTAINER.md`).
- **The time of a change of page** and what the Motion setting does in it
  (`docs/MOTION.md` §3.5, F352): under On a change of menu page fades through the surface in 600 ms
  and a step inside a flow in 300 ms; under Off the change is shown at once. The rule is the kit's
  (`faraday_atoms::motion::page_turn`, `kept_at`); the runtime keeps the frame before, runs the
  time and blends the two inside the page's area (spec 04 §8.3). A frame that shows a secret is kept as
  a fade's source like any other and emptied when the fade ends or is cut short (F350 point 13, spec
  04 V19). Between two menu pages, and into and out of a flow, nothing moves: the panes stand where
  they are and what they hold fades. The sidebar, rail or bottom bar, the top
  bar, the search and the Start button never go through the surface.
- **Guide's side sheet** slides in from the window's right edge over 600 ms and out the
  same way, the only sheet that slides; the other sheets keep their 200 ms blend. It stands over the
  right of the menu pane.

## 4. Where the code is

`kit/faraday-templates/src/panes.rs`: the declaration, the `Parts`, the pair's arithmetic, the
lines of a pair, the drawing of the panes placed and the rule of a change of page. Beside it in
`faraday-templates`: `menu_page.rs`, a menu page drawn placed; `flow.rs`, a flow's pair; and
`screen.rs`, the frame round the page. The session pane, an open row's details and Guide's pane
are organisms (`kit/faraday-organisms/src/{session_pane,row_details,guide}.rs`). The change of
page's kept frames are the runtime's (`runtime/faraday-runtime/src/frame.rs`). A page's
declaration is in its feature's or composite's `present` module.

## 5. What holds it

`next` has no counted lint for it (spec 08 §3.2): a page has only the templates and organisms to
draw with (spec 01 K6, K8), and the pane container is the only template that places a pane. For
that to hold, the container's arithmetic is its own: a page names `Panes`, `Left`, `Tile`,
`Narrow` and its own pane's `Content`, never `Parts`, a closure, a pane's width, a `Place` or the room a pane
leaves (`main`'s `pane-own-place`), and never the time of a change of page (`main`'s
`page-own-time`), which only the runtime and the templates read. Today every answer of `panes`
is public.

## 6. A new page

Declares its `Panes` in its model, gives its pane's content as the page's declared sections where it declares
`Left::Session(Mode::Files)`, adds its row to §1's table, and draws nothing: the screen template draws its model
(spec 04 §2).
