# The pane container

**Kind:** Spec
**Open:** Not built: the panes of every page but Tools, Check, Home, Wallets, Files, Settings and Explore, a page other than Tools and Check that stacks, a flow's side by side holding the pages after it (no flow reports where it stood), Home's area, Guide's pane beside a page and a flow's pair as the container's one raised card. Guide's pane and the tile's foot still reach the container as closures, a page's own pane as the template's closure over the sections the page declares, and an open row's details through the page's model (§1). The three looks of the pane setting (F341: Centred, Full height, Fill the window) are not built: the container takes no look, and Fill the window's places, Full height's ends and the centred empty list are drawn nowhere.

Every page is made of panes (F322: a page draws only chrome, up to two panes, the guide
as a third, sheets, the toast and the tooltip). One template says where they stand, so a page or a
flow declares its panes and never works out a place itself. On `next` that template is the pane
container, the `panes` module of `faraday-templates` (spec 04 §12.4; spec 08 §3.2), and a page has
nothing else to place a pane with (spec 01 K6, K8). The rules it follows are `docs/WORKSPACE.md`
§4 on `main`; this document is how the container is asked and what it owns.

Checked against Material 3's supporting pane canonical layout
(https://m3.material.io/foundations/layout/canonical-layouts/supporting-pane);
the pair's sizes and the stack are F322's, and the three looks, the level ends and Guide's
pane's height F341's (which says how each look differs from Material).

## 1. How a page declares its panes

A page or a flow gives one `Panes` in its model, filled by its `present`; a menu page cannot be built without it (`MenuPageModel::new` takes it, `Results` carries one):

| Field | What it says |
|---|---|
| `left` | what stands at the left: the session pane (`Left::Session`, which holds no model: the session owner presents the pane, the product frame fills it into the page's `MenuPageModel` through the composites' `fill_session` in the page's own press, and the container draws it in the page's mode), or the page's own pane (`Left::Own`: Your choices, Check an address' scanner frame), a `Content` of the content organism's blocks that the page's model holds as data and the container draws through that organism, a pane no plain block draws being a `Block::Part` of its organism (spec 04 §12.4) |
| `tile` | the width rule of what stands at its right: `Tile::Card`, a flow's step card, up to `COLUMN_MAX`; `Tile::Fill`, the room in two columns or more, up to `MENU_TILE_MAX` (Tools and Check); `Tile::Detail`, a detail beside a list pane: the pane at the left margin, the detail to the right margin, none where the room holds less than both (List and detail); `Tile::Equal`, two columns as wide as each other a `VISIT_GAP` apart, in `READING_VISIT_W` between two `PAGE_INSET`s, centred in the room, none under the pair's least (Files) |
| `stacks` | whether the tile stands under This session's card where the window has the height |
| `narrow` | what a room too narrow for the pair gets: `Narrow::PaneAtRight` (a flow: the card, then its pane at the right) or `Narrow::OneColumn` (no pair) |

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
its own pane), built only through `new` and `with_*`; the template builds `Parts` from it, and
`Parts` is the templates' own.

**Open:** `Parts` is public and takes the page's own pane (`own`, `OwnPane`) and the tile's foot (`foot`,
`FootPane`) as closures drawn at the place given (`kit/faraday-templates/src/panes.rs`); Guide's pane is the screen
template's, which sets `Ui::stand_guide` for the container; a menu page declares its own pane as data
(`MenuPageModel::with_own`, `menu_page::OwnPane`, sections) and the template makes the closure it gives; the open
row's details come through the page's model
(`Parts::details`, `MenuPageModel::with_details` and `fill_details`, filled by the frame
through Home's, Tools', Check's and Wallets' models). The session pane's glide is the container's own: it keys its anchor and times the move.

| Who (crate) | `left` | `tile` | `stacks` | `narrow` |
|---|---|---|---|---|
| Tools, Check (`faraday-tools-area`, `faraday-checks-area`) | `Session(Mode::Page)`: the page's mode | `Fill` | yes | `OneColumn` |
| Home (`faraday-home`): an open row's details or a typed search's results only | `Session(Mode::Home)`: Home's rows | `Fill` | yes | `OneColumn` |
| A typed search's results (the one search's, filled in by the frame: `Results`) | `Session`: the page's, or Home's rows | `Fill` | yes | `OneColumn` |
| A step flow (the step-flow template) | `Own`: Your choices | `Card` | no | `PaneAtRight` |
| Explore (`faraday-addresses`) | `Session`: the session pane in a supporting role, filtered to the keys Explore acts on | `Card` | no | `OneColumn` |
| Lightning (`faraday-lightning`) | `Session`: the session pane in a supporting role, filtered to the keys Lightning acts on | `Card` | no | `OneColumn` |
| Check an address (`faraday-addresses`) | `Own`: the scanner's frame | `Card` | no | `OneColumn` |
| Files (`faraday-files-area`, `faraday-stick-visit`) | `Session`: In Faraday, the session pane in a supporting role, filtered to the files Faraday holds | `Equal`: the stick | no | `OneColumn`: a small panel's tabs, and a room under the pair's least keeps the two columns it had |
| List and detail (`faraday-backups-list`) | `Own`: the list | `Detail` | no | `OneColumn` |
| Wallets and a wallet's page (`faraday-wallets`) | `Session(Mode::Wallets)`: Wallets' mode | `Card` | no | `OneColumn` |
| Vaults (`faraday-vault-list`) | `Session`: Vaults' mode | `Card` | no | `OneColumn` |
| A page whose work fills the room, its list a panel at the right (the backup board, `faraday-backup`) | `Own` | `Card` | no | `PaneAtRight`, asking only `pane_beside_work`: the flow template gives a full-width step's content that pane (`Ui::set_pane_beside`) and the board's list stands in it, under the places where none is given |

Settings declares `Session(Mode::Page)` with `Fill` (its cards are the tile); Files declares its row's `Session` (In Faraday, the session pane filtered to the files Faraday holds) with `Equal`, with or without a stick (today `Own`, below). On the small panel no page has
panes: the templates draw the compact layouts (spec 04 V10).

A page never lists what the session holds (`docs/SESSION-PANE.md`; spec 01 K8 rule d): where a
page acts on some of it, its pane is the session pane in a supporting role, filtered to what the
page acts on, never a page's own `Content` of the session's rows.

**Open:** two pages' own panes still list what the session holds: Lightning's keys
(`app/features/faraday-lightning/src/present.rs:564`) and Files' In Faraday, declared
`Left::Own` (`app/composites/faraday-files-area/src/present.rs:22`), a page listing the session's
files: Files' own lists of the session's Outbox and Inbox without a stick (`present.rs:206-207`, `in_faraday_lists`),
and with one the stick visit's In Faraday card, listed from the same
(`app/features/faraday-stick-visit/src/present.rs:144`, `:199`); the session pane has no
supporting role filtered to a page's items.

Built: Tools, Check, Home, Wallets, Files, Settings and Explore declare theirs (Explore: `Left::Session(Mode::Keys)`, the session pane filtered to the keys, beside a `Card` tile through the menu page template's `draw_beside`; on one column, the compact window included, the keys stand over the card as rows where the session holds more than one key, `supporting_above`); Tools and Check stack, Home's pair always stands, and the others have `stacks` off; the other pages do not yet. Files' In Faraday is its own pane, declared as sections (`menu_page::OwnPane`: the Found panel, then Files' lists or the stick visit's In Faraday card as a `menu_page::Body::Child`), which the menu page template draws at the pair's left beside On the stick (the visit's card) in the `Equal` tile; on one column the template draws Material's primary tabs over the shown card (F328 point 1, DESIGN §5's Files row), Files keeping which is shown.

**Open:** Files in a room under the pair's least does not keep the two columns it had: the template draws its tabs there, as on the small panel.

## 2. What it answers

All of it is arithmetic on the room and the look, with no state and nothing worked out from
what is loaded. A height is asked for only after the one before it did not
fit: the stack needs This session's card and the tile at its width, and only a
page that does not stack is measured as a pair.

**The look** (F341) is an input to every answer below that places or ends a pane: the person's
choice in Settings › Appearance of Centred (the default), Full height or Fill the window, passed
by the screen frame with the room. Below the Large class (1200 dp, `docs/LAYOUT.md` §2), on the
Pi's panel and in the Starter's held frame the frame passes Centred, so the setting changes
nothing there. Centred and Full height place the pair alike and differ in where it ends; Fill the
window places it differently and never stacks.

- `Panes::place(room)` and `Panes::place_by(room, guide)`: the pair's `Place` (the pane's and
  the card's left edges and widths, and the gap), from the room's left edge, or none, in the
  look's widths (§3). `guide` is whether Guide's pane stands at the room's right edge; it counts
  only where `holds_guide(room)`.
- `Panes::place_in_area(room, (ox, cw), guide)`: the pair in an area narrower than the room
  (Home's): beside Guide's pane it keeps the place it has without the guide and moves left only as
  far as the pane needs; where it cannot, the pair is placed beside the pane in the whole room.
- `Panes::stack(top, card_h, tile_h, h)`: the tile's top under This session's card where both fit
  the window `h` tall with a margin under them, or none; always none in Fill the window.
- `pane_beside_work(area_w)`: the pane's width at the right of content that fills the room (a
  flow's full-width step, the backup board's list); the step-flow template hands it to the content
  it draws (`Ui::set_pane_beside`).
- `at_edge(room)`: a wide flow's place: the card from `MARGIN_WIDE` to the pane at the right edge,
  the work width between them.
- `level(a, b, most)`: where the pair ends, level: in Centred the longer of the two, at most
  `most`; in Full height and Fill the window `most`, a `MARGIN_WIDE` above the window's foot.
- `tile_surface`, `card`, `pair_card`, `divider` and `limits`: a menu page's tile, a flow's
  raised card, that card round a pair, the pair's divider, and the top and foot the panes scroll
  between (§3, "The heights").
- `guide_place((x0, cw, h))`, `guide_place_at`, `guide_room`: where Guide's pane stands at the
  right edge and the room it takes; the glide and the dice sheet's column read it, no page works
  it out. Guide's pane is the window's full height within the margins in every look, whatever the
  pair's height (F341), and opening or closing it changes no pane's height.
- `holds_guide(room)`: whether the room holds a flow's pair at its narrowest with Guide's pane
  beside it.
- `home_area(room)`: the area Home's column has, where a page stands that has no pair in this
  room, and where Home's This session stands alone.
- `STEP_MS`: how long a step of a flow takes, and the session pane's glide.

`draw` and `draw_with` draw the panes placed: stacked, side by side, or the pane above the tile in
the menu page's one column; the session pane through its organism, the page's own pane through
the content organism, an open row's details in the tile's place through the session pane organism
(both panes ending as the look ends a pair) and Guide's pane through the content organism, all
from `Parts`. A typed search's results stand in the tile beside the page's pane: every menu page declares its panes.
What fills the tile is the page's (`docs/MENU-PAGE.md` on `main`, the menu-page template).

Where the page stood comes back as `Laid::Placed` (`Stacked`, `Beside` or `OneColumn`) for the
anchor the page names (spec 04 §7.3), in place of `main`'s memo written while drawing (spec 04
§7.2); the device's navigation keeps it (§3, "Side by side holds until Home").

## 3. What it owns

- **The session pane's place.** Wherever the session pane and a page stand side by side, the pane
  has the same place (left edge, top and width; in Full height and Fill the window its height too) on every menu page and every page reached
  from the navigation; only what is right of it differs. Only Home places it elsewhere. It is
  worked out from the room and Guide's pane alone, never from the tile's rule: it is the flow
  pair's pane (the next point), so it does not move when a tool opens, and the tile takes the room
  at its right. In Fill the window it is the set's left pane (the next points). Its height is the
  pair's, as the look ends it (the level ends, below; F341): in Centred it follows the pair, and
  its left edge, top and width stay. Stacked pages are not side by side.
- **Where a flow's pair stands.** The pane is `LIST_PANE` wide, the gap `SPACER`, the card the
  rest up to `COLUMN_MAX`, the pair centred in the room beside the navigation. A narrower room
  narrows the card to `FLOW_CARD_MIN`, then the pane to `CHOICES_PANE_MIN`; narrower still,
  `narrow` says. With Guide's pane the left pane stays and the card ends left of the pane's room where that leaves `FLOW_CARD_MIN`, else the pair moves left only as far as that pane needs (`panes::pair_by`). This is
  the pair's place in Centred and Full height (F341). In Fill the window the pane is `LIST_PANE`
  wide at the left of the set and the card takes the rest of the room, the set (the margins, the
  pane, the gap and the card) at most 1680 dp wide, the room `MENU_TILE_WIDE_MAX` is worked out
  from, and centred in a wider room; the step's reading content keeps `COLUMN_MAX` and is centred
  in the card, its wide content takes the card's width (`docs/LAYOUT.md` §14). Guide's pane is then
  the third pane at the right of the set, inside it: the set's 1680 dp grows by the guide's width and the gap, stays centred, and where the room cannot hold that the page's pane narrows, the session pane keeping its width (F341 point 5).
- **Where the tile fills.** From the pane to the right page margin, at most `MENU_TILE_MAX` (984 dp, two columns at 1920 dp);
  where the room holds one column the tile is as wide as a flow's card. With Guide's pane the
  session pane stays and the tile, or a card, ends a `SPACER` left of it, in one column if need
  be, where that leaves `FLOW_CARD_MIN`; else the pair stands at a flow's place beside Guide's
  pane. Any other page is laid out in the room Guide's pane leaves. In Fill the window the
  tile takes the room right of the left pane as a flow's card does there (the point above), and
  Tools' grid of tiles its whole width.
- **The stack.** Under This session's card as Home has it, as wide, `SPACER` under it, ending a
  `MARGIN_WIDE` above the window's foot, in Centred and Full height; in Fill the window nothing
  stacks and Tools' and Check's pair always stands (F341). While the sidebar's Scan stands on a stacked page, its
  box takes the card's place, as wide as the tile's columns (a `PAD` in from each side), no
  taller than the window holds; the tile moves down under it and the page scrolls. Whether the
  page stacks is still decided by This session's own height, so scanning never changes the
  page's place.
- **Side by side holds until Home.** Once a page or a flow has stood side by side, every page
  after it stands side by side, whether it would fit stacked or not, until Home is shown again
  (`docs/WORKSPACE.md` §4 rule 5 on `main`). The container reports where each page stood
  (`on_placed`, as `SessionPress::Placed`); the frame's navigation keeps a side by side
  (`Nav::stood_beside`, ended when Home is shown by any way), and `present` gives it back
  through the page model's `stand_apart`, which turns its `stacks` off. A page drawn again
  reports afresh: the runtime forgets the fact of an anchor a frame did not draw (spec 04 V17).
- **The level ends** of every pair, in every look (F341): two cards with the gap between them on
  Home and the menu pages, one card with the inset divider in a flow (F324), both sides ending
  level. In Centred the pair, a menu page's and Home's alike, ends at the height its taller side's
  content needs, at most a `MARGIN_WIDE` above the window's foot; in Full height and Fill the
  window every pane (Home's card, a menu page's pair, a flow's pair) ends a `MARGIN_WIDE` above the
  window's foot. Files' two equal cards (F290) end there in every look, each scrolling its own content
  (`Parts::own_scroll`, `Parts::scroll`). Content longer than its pane scrolls inside it: the tile in its own region
  (`Parts::scroll`), the session pane in its organism's.
- **Content at the top.** In every pane content starts at the pane's top and the room below it
  stays empty; a list with nothing in it (the empty state, `docs/DESIGN.md` §4.14), "Nothing
  loaded" among them, is centred in its pane (F341).
- **Guide's pane's height.** From `SUPPORT_PANE_TOP` to a `MARGIN_WIDE` above the window's foot in
  every look, whatever the pair's height; opening or closing it changes no pane's height (F341).
- **The heights** (F331: everything raised rests at level 1, and in a flow the flow's
  card alone is raised). A menu page's tile rests at level 1, filled surface-container-low,
  outlined in its place at High contrast (`tile_surface`). A flow's pair is one card with an
  inset divider (F324): the card spans the pane and the step card a padding outside
  their content, rises to level 3 with a surface-container-low fill and has no outline but at
  High contrast, in outline-variant (`card`, `pair_card`); the divider stands at the middle of
  the gap, inset at its top and foot by the card's padding, and ends where the taller side ends
  (`divider`); the panes scroll between `limits`. The outer edges and everything inside stay
  where two cards would have them. What else goes flat in a flow is the screen template's and the
  step-flow template's (`docs/FLOW-CONTAINER.md`).
- **The time of a change of page** and what the Motion and Speed settings do in it
  (`docs/MOTION.md` §3.5 on `main`): Smooth goes through the surface, Crossfade blends the two
  frames, Off shows the change at once. The rule is the kit's (`faraday_atoms::motion::page_turn`,
  `kept_at`); the runtime keeps the frame before, runs the time and blends the two inside the
  page's area (spec 04 §8.3), and never keeps a frame that shows a secret as a turn's source (spec
  04 V19). Between two menu pages nothing
  moves: the session pane stands at its place, the new page fades through, and what both pages
  share is never touched. Beside Guide's slide a menu page's tile is a container transform: its
  contents fade through, never both layouts at once. The sidebar, rail or bottom bar, the top
  bar, the search and the pills never go through the surface.
- **The glide.** Into a flow and out of it, and between pages that are not both menu pages, the
  session pane glides from its place on the old page to its place on the new one over the page
  turn's time (the pane's pixels of both frames moved by the eased lerp, `Canvas::blend_shifted`;
  the place is reported under an anchor no page owns, spec 04 §8.1); with Motion Off it stands at once
  where it would after the glide.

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
is public, and Backups' list asks `list_detail` and places its columns itself.

## 6. A new page

Declares its `Panes` in its model, gives its own pane as a `Content` where it declares
`Left::Own`, adds its row to §1's table, and draws nothing: the screen template draws its model
(spec 04 §2).
