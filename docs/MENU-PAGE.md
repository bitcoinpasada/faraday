# One menu page template

**Kind:** Spec
**Open:** Check's way back, the Wallets and Vaults pairs with every way in, are not built; Settings' cards stand in at most two columns where F350 point 6 has as many as the pane holds (`draw_cards` is built for two); Files declares the session pane's content as data (`with_files(FilesPane)`), from which the template makes the closure the pane container draws, and an open row's details still come through the page's model (`with_details`, `fill_details`).

The menu pages are the pages a person picks a place or a tool from:
Home (`faraday-home`), Tools (`faraday-tools-area`, the sidebar's Tools),
Check (`faraday-checks-area`), Wallets start (`faraday-wallets`'
`Page::WalletsStart`, Wallets with none chosen) and Settings
(`faraday-settings`); Files (`faraday-files-area`) draws on it too. They are
drawn by one template, Material 3's feed layout: equal items in a grid whose
column count follows the room. Vault contents is not a menu page; it is list
and detail (`docs/LAYOUT.md` §5 on `main`). The decision is F298, one menu
page container for the five pages; this document is how the template draws
and what each page gives it. Section 04 §12.4 of the specification names the
template, and 08 §3.2 makes it the only way a menu page draws: a menu page's
width and columns are the template's alone (rules K6 and K8 of section 01).

Checked against Material 3's feed canonical layout as Android's adaptive
guidance states it (Material's own feed page, m3.material.io, could not be
read when this was written): "A feed layout arranges equivalent content
elements in a configurable grid for quick, convenient viewing of a large
amount of content", and "the grid can adapt from a single, scrolling column
to a multi-column scrolling feed of content" (developer.android.com,
"Canonical layouts"); its sample sizes the grid by a minimum item width
(`GridCells.Adaptive`), not by a fixed column count.

## 1. What a menu page declares

A page's `present` builds, each frame, a `MenuPageModel`
(`faraday_templates::menu_page`) holding only what it alone knows, and its
`page` draws it with `menu_page::draw`. The model holds no coordinate, size
or rectangle (04 V9): widths are what the template works out, columns are
counts.

- **Its name and its way back** are the screen template's, not the menu
  page's (04 §12.4): the product's frame model (`FrameModel::top`, a
  `TopBarModel`) carries the title of the destination shown, and the way
  back where the page has one (Check's does).
- **Its search.** On the wide layout the one search
  stands in the top app bar, which the frame model carries
  (`FrameModel::search`, a `BarSearch`, §3). A page declares that it has
  the search (`MenuPageModel::with_search`, with Home's `ways` or none) and
  builds no field and no results: the frame fills them in from the one
  search's words (`MenuPageModel::fill_find` with a `FindModel`), the row of
  the one-column layouts, drawn by the template and only there, and §4's
  results. The words are one state, held by the device composite
  (`faraday-device`) in the text field part with their caret and selection
  (`FindModel::edit`), so they stay when the page changes and a press on
  them places the caret (`docs/TEXT-CURSOR.md`); the Pi's Home declares
  none.
- **Its sections, in order** (`sections: Vec<Section>`). Each section has
  an optional label and one body (`menu_page::Body`):
  - `Tiles(Vec<Face>)`: faces (`Face`: a `Mark`, the name, the line under
    it, whether the line is a warning, its small tags and an `Offered`
    press), drawn as one section card of list rows (§4);
  - `Cards(Vec<Content>)`: blocks of the content organism (04 §12.3), each
    measured at the column's width and laid out by column (§6; Settings);
  - `Block(Content)`: something drawn across the page's width (Home's lead
    on the small panel, a line saying a search found nothing);
  - `Child(Child)`: a child's content in the child's own press, drawn
    across the page as a block is and its presses lifted into the page's
    (`Child::new(content, lift)`; Files' stick visit cards);
  - no body holds the box of what is loaded on the one-column layouts: that
    box is the session pane organism's compact mode, which the session owner
    fills and the template places (§7, `docs/SESSION-PANE.md` §3).
- **The most columns it takes** (`most_columns`), where fewer than the
  grid's: Settings takes two at most (§6). A tile is always a full-width
  row of its card, on every window and the Pi's panel too: no page holds its
  tiles two to a line (`docs/LAYOUT.md` §4).
- **A floating button** (`with_floating(FabModel)`): Home's Scan on the Pi's
  panel and the phone-size window. The template stands it at the bottom right
  over the page (`MARGIN_WIDE` from the right and the foot, `docs/LAYOUT.md` §15),
  last drawn so its press is its own, and the page's scroll keeps room for it under
  the last row; a page with the pair, or with a card opened alone, draws none.
- **Home's lead** on a one-column layout (`with_lead(Option<LeadModel>)`,
  drawn as `Block::Lead`: one row, 44 dp): the template places it under
  the box of what is loaded on the Pi's panel and under the search row on
  the phone-size window. The box, the session pane in its compact mode,
  is placed by the template itself above the search row (on the Pi under
  the head), where the page's panes say `Left::Session(Mode::Home)`; no
  body holds it (§7).
- **Its panes on the wide layout** (`panes: Option<Panes>`, the pane
  container's model, `docs/HUB-LAYOUT.md`): the session pane at the left
  (`Left::Session(Mode)`: the page names its mode, and `fill_session` keeps
  that mode's rows, `docs/SESSION-PANE.md`)
  or, in Files' mode (`Left::Session(Mode::Files)`), the session pane holding the page's own
  sections as data (`with_files(FilesPane)`, below), the tile's
  width rule (`Tile::Fill` for Tools and Check), and what a narrow room gets. An open row's
  details are not the page's: they come with the session pane the frame
  fills and stand in the tile's place (`docs/SESSION-PANE.md` §2). With the
  panes come `on_placed` (the
  laid fact saying where the page stood, 04 §7.3) and
  `tile_scroll` (the tile's scroll, keyed by an `Anchor` in the motion store,
  04 §8.1). The session pane's glide is the pane container's, not the page's.
  The model's fields are private: a page is built by `MenuPageModel::new`, which takes its `Panes` (a page without them does not compile: a `compile_fail`
  doctest), and its `with_*` calls.
- **Its first actions** (`with_first_actions`, a `nav::FirstActionsModel`: Home's New wallet, Restore, Spend
  and Tips, F350 point 10): the template stands them as a row of text pills at the top of the menu pane's
  content, wrapping to another row where the column is narrow, only where the pair stands and while no
  search's results or open row's details hold the pane; where it does not, the page's search carries the
  three (the bar's, or the page's row on a compact window). The page declares the pills; no page draws or
  places a row of its own.
- **A line** (`with_line`: the page declares the words, none or
  one): the template stands it, a caution in the warning tone, at the top of the menu
  pane where the pair stands (the content it is about), the session pane keeping its
  place and height whether it shows or not (F350 point 5), and over the tabs of
  one column, whichever tab is shown (Files' boot medium: two sticks of this build are in, or the
  stick Faraday started from was not found, `docs/STICK-IDENTITY.md` §5.2).
- **A typed search's results** (`results: Option<Results>`), filled in by
  the frame (`fill_find`): sections in the place of the page's own, in the
  page's own panes (§4).
- **Its pair's tile** where it lists other than the one column
  (`with_tile`, a `PairTile`): the tile's sections, drawn on the wide
  layout in place of the page's, and its foot, which stands at the foot of
  the list where the tile holds it and is pinned at the tile's foot, under
  a divider, where the tile scrolls (the pane container's `Parts::foot`,
  which then draws the tile's surface round both). A typed search's
  results take the tile's place, foot and all. Wallets start's tile (§8).

A page draws nothing of the page's frame itself: not its width, its inset,
its centring, the bar's place, a column count or a gap. 08 §3.2 makes this a
type: the template's model has no field for any of them.

A plain page that is not a menu page but stands in the menu page's width
(Set the time, Add a key's ways in, a vault's list today, Unlock a vault,
Add randomness, the failed self-test and the scan page) draws one
`Content` through `menu_page::draw_content`, which scrolls it under the top
bar in the same span. What such a page declares beside its work
(`Block::Beside`, Make codex32 shares' dice sheet) `draw_content` stands in
a column at the right, in Guide's place and scrolling within itself, where
`panes::column_stands` holds, the body narrowed by Guide's room; elsewhere
it stands in the body where it is declared.

A sheet that covers the window has no top app bar to declare its tools on
(Make codex32 shares' dice sheet: the eye that masks the dice). Its page
declares them as `BarTool`s and draws through `menu_page::draw_content_tools`:
the tools stand in a row of icon actions at the sheet's right end, in the top
bar's height and with the bar's tooltips, and the content scrolls under that
row, its clip starting below it. A sheet with no tools draws as
`draw_content`. Where the sheet holds a field that is typed in, its content ends
where the small panel's on-screen keyboard begins, so its last control (the
codex32 identifier's Continue, Unlock of a vault brought in from the boot
stick) is never under the keys.

## 2. Width and centring

- **On the wide layout** (where the pair stands, `docs/LAYOUT.md` §2) the
  page is the menu pane, the one place every page has at the right of the
  session pane, `SPACER` from it and `MARGIN_WIDE` from the window's edge
  (F350, `docs/HUB-LAYOUT.md`), with no cap on a wide window. Its content
  stands in it by what it is: a reading column of at most `COLUMN_MAX`
  centred in the pane, or wide content (a grid of tiles, Settings' cards) centred on
  the same line, its grid by the tile rule below
  (`menu_page::page_span`). All the menu pages stand in the same pane, so a person
  moving between them sees it stay where it was.
- Home's search stands in the top app bar on
  the wide layout (F314, as amended by F323 point 4 and F350); its three first actions
  and Tips stand in the menu pane (§8).
- **On the one-column layouts** (the rail's windows, the phone-size window
  and the Pi's panel) the page takes the area less `MARGIN_COMPACT` at each
  side. The template reads which layout it is from `Ui::compact`; on
  `main` that was every one-column layout, the rail's windows among them.

## 3. The search bar's place

Material's search bar (`nav::SearchBarModel`, drawn by the navigation
organism, `SEARCH_BAR_H`), 48 dp tall:

- **On the wide layout** it stands in the top app bar on every menu page,
  the same search at the same place, Home's three first actions in the menu pane and no longer beside it
  (F350; built on the five menu pages: Home, Tools, Check, Wallets start and
  Settings; `main`'s `bar_search` had Files and Vaults too, not built here:
  they have no search yet). It is the screen template's (`FrameModel::search`): centred over
  the page's centre line where the bar has room, at most `LEAD_MAX` wide,
  filling what the page's name and the bar's actions leave.
  The page draws none, and its content starts just under the bar. The
  search rests at level 1 (F331 point 1, everything raised
  rests at one level), go flat in a flow and are never dimmed there (F331
  point 4).
- **On the one-column layouts** the five menu pages draw it as their row
  (`MenuPageModel::row`, filled by the frame), the page's full width; Home's
  three first actions are then its top row (`docs/HOME.md` §5 on `main`,
  F314); on the phone-size window it stands under what Home puts above it
  (§1). Typed keys reach it by the key route (04 §12.6.7, the field's
  `KeyFn`) once it is focused, and before it is, by the root's fallback on
  a menu page. The Pi's Home has none (its head, lead, places and Scan are
  all there is).
- **Back over a search view.** A page of plain content with a search box
  of its own (the codes, a vault's list of items) is Material's search
  view on a compact window while its box takes the typing or holds words:
  Back and Escape put it away, emptying the box (`SearchAway`), before they
  leave the page. The page gives the press and the template records it
  (`menu_page::search_view`, 04 §12.6.5, V29); on a wide window Back is
  the page's. Settings' card opened from its list on a compact window is
  closed the same way (§7).
- **It stays still while the page scrolls under it** where the window
  leaves room under it for about three rows (`menu_page::home_pinned`:
  what stands above, the bar and `HOME_RESULTS_ROWS` rows of `TILE_H`), or
  where the page says so (`bar_still`); otherwise the whole page scrolls as
  one. Tools takes Home's rule.
- The wide Home's page does not scroll with its rows: on `main` its box of
  what is going on scrolled within itself under the fixed part, and the
  rail's Home draws no place tiles (`docs/HOME.md` §3 on `main`, F313,
  Home's page stays still and only its box scrolls). On `next` the wide
  Home's page pane is blank (§8), so what scrolls within itself there is
  the session pane.

## 4. Section cards and columns

Each section of a page that lists places or tools (Common, Keys and seeds,
The wallet, Signing, ...) is one flat card, Material's outlined card
(`SurfaceContainer` fill, no shadow, a 1 dp `OutlineVariant` line at its
edge drawn over its rows, m3.material.io/components/cards), holding a
Material list (F317, each section one flat card holding a list). The
section's label is the card's heading inside it, Title S. A row is an icon
in its container where the face has one (`Mark::Beside`, or `Mark::Above`
for a tile too narrow for the text beside it; `Mark::None` starts the text
at the edge), its name, the line under it and a chevron (and a face's small
tags before the chevron, dropped where they meet the text); a press and its
hover are the state layer across the whole row, not a pill. A face not
offered is drawn in the disabled ink and takes no press; a refused one is
drawn dimmed and still takes its press, answered with the refusal's note
(04 V11). A warning face's line is `Role::Warning`. Thin inset dividers
stand between rows; `MENU_ROW_DIVIDERS` false draws none. A row is
Material's two-line list item (`LIST_2`), taller where its name or line
wraps; a section with no label (Wallets start's ways in) has no heading. A
card out of view is not drawn.

The menu pane takes as many columns of `CATALOG_TILE_MIN` (360 dp) as fit with `MENU_GAP` between them (`menu_page::grid`), at least one, with no most on a wide
window (F350; the cap of three and Settings' of two go); the tiles share the width of the pane's column equally, up to a most (`CATALOG_TILE_MAX`, to add: the values are the build's), and the grid is centred
on the pane's centre line; at a menu pane of 568 dp it is one column. The one-column layouts take as many columns as fit of at least `CATALOG_TILE_MIN`. Each card is as tall as its own
list. A run of tile sections divides into the columns in reading order
where the columns come out shortest, then closest in height. The Pi's panel
and the phone-size window take one column of the same cards.

The column count follows the menu pane's width alone, never the window's class, so
a larger text size steps it down as a narrower window would: a menu pane of 568 dp (a 1280 dp window with the sidebar) holds one column
(360 + 2 × `MARGIN_WIDE`), 1128 dp (1920) three and 1768 dp (2560) four.

### On Tools and Check, one tile

On the wide layout every section of Tools and Check stands in one tile, which is
the menu pane (`faraday_templates::panes`, `docs/HUB-LAYOUT.md`): a surface resting at level 1
(`panes::tile_surface`, F331 point 1; an outline in its place at High
contrast), the sections `PAD` in from its edge in the columns that fit its
width, `MENU_GAP` apart, with no search in it (the search is in the top
bar). The tile is the right of the pair, level with the session pane from under the top bar to
a page margin above the window's foot, scrolling within its own region
(`MenuPageModel::tile_scroll`) where the window cuts it. Tools and Check never stack
under This session's card and no tile is wider on one of them: the session pane stands at the one place
every page has it (`Tile::Fill`, wide content centred on the pane's centre line, its sections in as many columns
as fit).

While a search is typed, its results stand in the menu pane, in the same place by the same rule
(`MenuPageModel::results`, `Results::panes`), This session staying at the left. The tile holds the one search's
results: the tools, then Settings' cards, then the glossary words. On Home
the pane is Home's own rows, on Tools Tools' mode. Where the search is not
in the top bar (the phone-size window, the Pi's menu, a rail window of the
compact class) the results take the page. Every menu page declares its panes
(`MenuPageModel::new` takes them), so a search's results always stand in the menu pane beside the session pane. Check
has the same search as the other four menu pages (Home, Tools, Wallets start and
Settings), and a result's press (`SearchPress::Tool`, `Setting`, `Word`) is the frame's:
the device composite opens the tool, shows Settings at the card (the typed words are cleared, or the results would still cover it; §7) or opens the guide at the word.

The page reports where it stood with `on_placed` (`Laid::Placed`, a
message to the frame's navigation, 04 §7.2, carried as
`SessionPress::Placed`).

A change of menu page does not move the session pane: it stands at the one place every page has it, and the
new page fades through over 600 ms (F350, F352, `docs/HUB-LAYOUT.md`; `docs/MOTION.md` §3.5).
Nothing glides on a change of page, into a flow or out of one.

## 5. Spacing and section labels

- **Between tiles and cards**, across and down, one gap: `MENU_GAP`, 16 dp
  (2 × `GRID`).
- **A section's label**: in Title S, `OnSurfaceVariant`, `GRID` under it
  to the first row; inside a section card, the card's heading at
  `LIST_PAD` from its edge. A section without a label starts at the gap.
- **The page's top**: one top line under the pane's top, the same on every page (F350); on the one-column
  layouts `PANE_TOP_BAR` under the top app bar, except where the row carries Home's first actions, which start
  at the top (as `main`'s container drew it).
- **The page's foot**: `MARGIN_WIDE` under the last section, and on a page
  with Scan room for it (`docs/LAYOUT.md` §15 on `main`).
- **A row's height** is Material's two-line list item, and a face that
  does not fit its line wraps and its row grows (the card with it).

## 6. Cards of different heights (Settings)

A page of cards (`Body::Cards`) stands in the same page, at the same edges
and with the same gap as the others. Its columns are worked out as tiles'
are, with `CATALOG_TILE_MIN` the width of a card: one column on a narrow page, as many as fit where the pane is wider.

Cards are of different heights and are not set in rows: each column is a
stack, a card under the one before it with `MENU_GAP` between. The template
divides them where the two columns' heights come out closest (the shorter
taller column on a tie, at least one card in each), at the page's width and
the person's text size and scale, so a card may move from one column to the
other as these change (Settings; owner, 2026-11-21). The order reads down
the first column and then the second, and on one column down the one. The
division is worked out when the width, text size, scale or a card's height
changes, kept in the motion store under the page's anchor (04 §7.2's table:
the menu card split is the menu-page template's), and read while drawing
(`docs/SPEED.md` §3.3): the heights are kept as drawn, and a card whose height
drawn differs from the one kept, its content having changed, asks another
frame, which divides afresh (`Ui::keep_heights_drawn`; inside the tile the
tile's own measure keeps them first, so the frame drawn is divided by them). Each card
stays reading content (`docs/LAYOUT.md` §14): a card is under `COLUMN_MAX`.

On the wide layout Settings' cards stand in one tile of their own, the menu pane, a surface like Tools' tile resting at level 1 (F331 point 1) with each
card in it filled `SurfaceContainer` and outlined in `OutlineVariant`, its
content `LIST_PAD` inside its edge, the columns divided as above inside the
tile's padding. A compact window keeps the list of
sections (§7).

## 7. The one-column layouts and the small panel

On every one-column layout, the 480 × 640 panel and the phone-size window
among them, the template draws the same sections in the area less
`MARGIN_COMPACT` at each side: the top app bar names the page (the screen
template's), what the page puts above the search row, the row full width
(§3), then the sections, tiles by the rule of §4. A compact window is under
600 dp, so it is one column there; a rail window wide enough takes two.

- **Home** on the one-column layouts is drawn by the template too: its
  places are a tiles section. The Pi's panel menu (the screen template's
  `Nav::Menu`, chosen by the display's size, 04 V10) keeps its places one to a
  row, full width, in the panel's order (Wallets, Check, Backups while a wallet is
  known, Files, Vaults, Tools, Guide, Settings, each with what it holds),
  its mark and name and the mode pill above (the frame's head), Lock and
  Power off at its foot (a section of two buttons) (the panel's ⋮ holds them on every other page, 06 §4.5) and
  Scan, which floats over the page with room for it under the page's foot (`with_floating`). On the phone-size window
  the box of what is loaded (the session pane in its compact mode, which
  the template places) stands above the search row, the lead under the row
  and, while nothing is loaded, the first actions stacked under the lead; the
  rail's windows draw the card, not the box. Home declares nothing about the
  box but its `Left::Session(Mode::Home)`.
- **Settings** keeps Material's list and detail one pane at a time on a
  compact window: the list is a section of list items, and a section
  opened is its card alone on the page, the top app bar naming it, Back
  returning to the list where it was scrolled. This is the template's path
  for a page of cards on a compact window; from medium up §6 holds. The
  page gives each card's name, the value shown muted at its row's end where it has one (Settings' Mode row: the mode in use, whose press opens the frame's mode sheet), and its press, the card open and its close
  (`MenuPageModel::with_card_list`, `CardList`); the template draws the
  list as one-line list items with a chevron, or the open card alone under
  its own scroll with no search row over it, and records the close as
  Back's (`Ui::close`). The open card is the page's state: it closes when
  the page is left (Settings' `Press::OpenCard`, `Press::CloseCard`). The
  top app bar names the open card, and Settings again once it closes
  (`faraday_settings::bar_title`, given the window's compactness by
  `faraday_present::compact_window`, the test `Ui::size_class` makes).
  A card the one search found (`Msg::Found`, from `Top::SettingsFound`) is
  opened as a pressed list item on a compact window; from medium up the
  page declares it (`MenuPageModel::with_found`) and the template brings it
  into view and focuses it: once for each ask (`FrameOut::bring`,
  `Runtime::bring_follow`), the tile's region gliding by the follow's
  glide to put the card's top at the view's top, then the card's first
  press taking the keyboard focus. A scroll the person makes after moves
  nothing back, and the ask ends with the next press, a lock or the page
  being left.

## 8. What each page gives it

- **Tools** (`faraday-tools-area`, `present.rs`): one tiles section per
  group, in the order of the catalog's groups, each face from the tool's
  tile (`catalog::tile`, an exhaustive match over the kernel's `Tool`,
  06 §3.3), its line replaced by what it needs first where it does, drawn
  as a warning; the session pane in Tools' mode and `Tile::Fill`; the
  one search's results (§4) in place of the tiles while words are typed.
- **Check** (`faraday-checks-area`, `present.rs`): its way back, one tiles
  section per group of built rows, a row that works from the seed tagged
  Seed; the session pane and `Tile::Fill`, as Tools.
- **Home** (`faraday-home`): on the wide layout the search in the top bar (the
  frame's), the session pane at the one place every page has it, and in the menu pane
  the four first actions: New wallet, Restore, Spend and Tips (F350 point 10, `docs/HOME.md`
  §5), `Tile::Fill`; no lead, heading or line (the owner's call after testing the stick: the
  jobs are in the session pane's Waiting group). A row opened from the
  session pane takes the place a typed search's results have: the row's
  details, in the menu pane (drawn by the session pane organism,
  `docs/WORKSPACE.md` §7). On the one-column layouts: the box of
  what is loaded above the row (the phone-size window), the row with the
  three first actions, the lead as a block, the places as a tiles section;
  on the Pi's panel its places one to a row (§7).
- **Wallets start** (`faraday-wallets`, `Page::WalletsStart`): its name,
  the five ways in as a tiles section (Make a new wallet, Restore an
  existing wallet, Spend from a backup, Add a key, Make a new key), its
  wallets as a section ordered ready first, each saying whether it does not
  match, another key can spend, it can spend, n of m here, or watch only,
  and on the small panel, which has no session pane, the keys in no wallet
  under "Keys with no wallet", each with "Make a wallet from this key",
  which opens Make a new wallet on Keys for a single key's native SegWit
  wallet with that key in its slot (`faraday-create`, `Own::FromKey`). On
  the wide layout it is the pair, never stacked: the session pane in
  Wallets' mode at the left, and a tile of the wallets only in the menu pane, its wallets unheaded (the top bar names the page), with a chevron each and the
  four neutral ways in under them in Home's order (Make a new wallet,
  Restore an existing wallet, Spend from a backup, Add a key: at the list's
  foot where the list fits, pinned at the tile's foot where it scrolls; the
  tile's foot, `PairTile::foot`). With no wallet held the tile has no
  heading and holds the ways alone. On the one-column layouts the wallets
  come first, as on `main`, then the five ways. A
  press on a wallet opens its page in the tile's place, Back returning the
  tile.
- **Vaults** (`faraday-vault-list`): on the wide layout the pair, never
  stacked, as Wallets start is: the session pane in Vaults' mode (Keys,
  then Wallets) at the left, and in the menu pane a tile headed
  "Vaults" with a card for each vault file (View contents and Lock, or
  Unlock), the sample offer where none is held, and the neutral row Make a
  new vault, at the list's foot where it fits and pinned at the tile's foot
  where it scrolls (the ways' row of Wallets start; not shown in a vault
  made from another flow). The phone-size window and the Pi keep the
  same cards in one column. Built on the template (`MenuPageModel` with these panes, the one search
  and the pane's rows' presses filled by the frame): in the tile a card for each vault file
  (`Body::Cards`) with its name, its state and currency lines, and View contents or Unlock, and for an open
  vault Lock (the app's Lock, which asks first on its Lock sheet: the root sends the press to the
  power feature), in one column the same cards (so Lock is there too), each card's state line ("Open · N unsaved changes", or "Open", or, for a locked vault, "Remove the stick to unlock" while a stick is in, "Locked · not written yet" for a vault made and still in the Outbox, or "Locked") and its currency line ("On {stick} · current", "Never written" or "Unchanged"), and the vault marks and Save under a key's or a
  wallet's row of the pane (the sample offer is not built: it is Practice's aids').
- **Settings** (`faraday-settings`, `present.rs`): its sections' cards
  (Mode, Appearance, Lock and power, Time, Display, What is remembered,
  About) as a `Cards` section in the menu pane (wide content, as many columns as fit), the session pane in the
  page's mode at its left (F350 point 2), the one search's
  results in place of them where words are typed, and on a compact window
  the list (§7).
- **Files** (`faraday-files-area`) declares the session pane in Files' mode
  (`Left::Session(Mode::Files)`), whose content, In Faraday, it gives as
  sections (`with_files(FilesPane)`: the Found panel's tiles, a row for each open vault, the settings row where a choice differs, then In Faraday's lists,
  or the stick visit's In Faraday card as a `Child` with a stick in) and
  On the stick, the visit's card as a `Child` (while the boot import's
  list is up, the import's list in its place, F328), as its sections. The
  pane container stands the session pane at the pair's left, with its heading (the tab's label) and its
  scroll, the template draws the sections in it, beside On the stick in the menu pane
  (`docs/HUB-LAYOUT.md`); on one column (a compact
  window, or a room that does not hold the pair) it draws Material's
  primary tabs, In Faraday (This session while the import's list is up)
  and On {stick}, over the shown one's sections
  alone, a tab's press the page's, and Files keeps which is shown (a
  stick arriving and the boot import's list going up bring On the stick
  forward, the last stick going In Faraday). On the wide layout the two
  panes stand from under the top bar to a page margin above the
  page's foot, the pane container raising both and each scrolling its own
  content (`FilesPane::scroll`, the tile's `Panes::tile_scroll`). The page's one
  line, where the medium Faraday started from is not known (`with_line`,
  below), stands at the top of the menu pane, the session pane keeping its
  place, and over the two tabs of one column.
- **A page of one card beside the session pane** (Explore) declares its
  panes and hands the template its content: `draw_beside` stands the
  keys the page acts on (`Left::Session(Mode::Keys)`) at the left and
  the content in the card at the right, raised and padded as a tile is;
  on one column, the compact window too, the keys stand over the content
  where the session holds more than one. A page whose card differs from its
  one-column layout (Backups: the list of wallets or a chosen one's detail in
  the card, the detail alone with Previous and Next on one column) hands
  `draw_beside_by` both contents and the card's way out (the detail's
  Back, which Back and Escape press, and the names the bar's Back chevron reads, "Back to
  Backups"), which it records where the pair stands: the bar's chevron closes the detail as the
  detail's own Back does.

Tokens (`kit/faraday-tokens/src/dims.rs`): `MENU_GAP`, `MENU_ROW_DIVIDERS`, `CATALOG_TILE_MIN`, the one tile minimum, and `CATALOG_TILE_MAX`, its most (560 dp), the grid sharing the width between them and standing centred. The menu page has no cap and no number of columns (F350 point 4: `MENU_PAGE_W`, `READING_MENU_W`, `MENU_CARD_COLUMNS`, `MENU_TILE_MAX` and `MENU_TILE_WIDE_MAX` are gone). `PLAIN_PAGE_W` is the width of a plain page that is not a menu page (the codex32 worksheet), where F350 changes nothing and F114's reading and wide widths stand.

The template is a module of the kit's templates crate beside the step-flow
template and the pane container: `kit/faraday-templates/src/menu_page.rs`,
called from each page's `page` with the page's `MenuPageModel`. It draws
through organisms (the content organism, the navigation organism's search
row, the session pane's rows for the box) and the pane container, and names
no feature (01 K6).

## 9. What the tests hold

What a person sees and does, at the snapshot sizes (the Pi's panel,
480 × 640, a rail window, 1280 × 800, 1920 × 1080), driven through the
product's real frame (`Runtime` with the device or the Demo product) and
the tour root's renders (section 07):

- every tile's name and line show whole, none cut, on every menu page;
- no two tiles or cards overlap, and none runs under the navigation, the
  search bar or Scan, at any scroll position;
- a press on a tile opens what its face says, on every page and layout,
  and a tile not offered takes no press;
- typing on a menu page shows the matching tools, Settings' cards and
  words, a result opens its tool, and clearing the bar brings the page
  back; on the wide layout the results stand under This session's card,
  or beside it where the window is too short;
- the search bar stays in view while the page scrolls under it;
- on the wide layout Tools' and Check's tile scrolls to its last row where
  the window cuts it;
- Settings' cards read in their order down the first column and then the
  second, the two columns come out about equal in height, and on a compact
  window a section opens from the list and Back returns to the list where
  it was scrolled;
- the Pi's panel Home shows its places and Lock and Power off.

The template's own tests (`menu_page.rs`) hold that each offered tile takes
its press, a typed search's results stand in place of the sections, cards
divide into the shortest columns, the box shows only the key rows the room
holds, the search row pins only where three rows fit under it, a page's
own left pane is drawn beside its tile, and on a compact window a page of
cards is a list that opens one card alone under its own scroll, Back
closing it. The device app's test on the small panel holds the same
through Settings. Tests never state a column count, a
width, a token's value or one page's geometry against another's.
