# Layout at every window size

**Kind:** Spec
**Open:** main's text, not yet checked against next's kit but for §2's rule on text at the Pi's panel, §4's Pi menu and §15's floating Scan of Home, which are built and checked, and §3's navigation table and power button, checked against the frame's one fill (`faraday_device::nav`): the pages it describes are built on next only in part (the Starter's pages are not), and what it cites of main's `faraday-core` resolves at main's frozen commit. Not built: F350's flow pair at the session pane's place and width and Guide's edge glide and side sheet (§5, §6, §14; the menu pages' two fixed panes and their centred content are built), and the floating Scan of the phone-size window's other top pages (Check, Wallets, Files, Vaults and Tools; Home's is built). §16.1's table of windows and work widths is re-derived from the joined card's width when the worksheet is built. On next, §16.1's dice column stands (a page's `Block::Beside` content, drawn at the right by `menu_page::draw_content` where `panes::column_stands` holds), but the page scrolls beside it and the worksheet's view is not sized to the height left above an input panel, which next does not draw yet.

Faraday lays its screens out by Material 3's layout and navigation
rules at every size, from the Pi's 2.8-inch panel to a full monitor.
Only the rules are Material's: the look stays Faraday's own
(`faraday-ui`, DESIGN's tokens, components and themes). The owner asked
for Material 3 and left the design calls to this spec (2026-10-23).
The Starter follows the same rules
(`docs/STARTER.md` §3.1d, F91). DESIGN §3 states these rules in
short.

## 2. Size classes

A window's class is read from its size in dp at the screen's density
(§7), divided by the text size factor (F85), so a larger text steps the
layout down as a smaller window would.

| Class | Width | Typical screen |
|---|---|---|
| Compact | under 600 dp | the Pi panel (359 × 479), a narrow window, a 7-inch panel in portrait (565 × 964 at its 170 dpi) |
| Medium | 600 to 839 dp | a half-screen window |
| Expanded | 840 to 1199 dp | a 7-inch panel in landscape (964 × 565), a 10-inch panel in portrait (853 × 1365 at its 150 dpi), a small laptop window |
| Large | 1200 to 1599 dp | the desktop app's default window (1280 × 800), a 10-inch panel in landscape |
| Extra-large | 1600 dp and over | a full monitor at 1×: 1920 × 1080, 2560 × 1440 |

Height matters where it is short. Under 480 dp tall is a **short**
window (the Pi panel), and under 600 dp tall a **low** one (the 7-inch
panel): §3 says what each changes.

A press is taken on at least 48 × 48 dp (`TOUCH`); on the compact and
short layout, the Pi panel, the floor is 44 × 44 dp
(`TOUCH_COMPACT_SHORT`, `tokens::touch`, F188). Text on the Pi panel takes the type scale's roles at their own
sizes in dp, as on every window and as main's Pi did (owner, 2026-12-10): no role is drawn smaller there, and a
label set smaller to fit the panel is a bug.
A button or chip drawn smaller than that (a 40 dp button, a 32 dp
chip) keeps its container and takes its press on the floor square round
it (`Ui::reach_for`); a column of them is spaced a touch target apart so
the squares do not share their overlap.

Every class lays the screen out again at its own width. Nothing is
scaled to fill a window.

**The pair** (F350). Where the window holds it, a page is two full-height
panes beside the navigation (§5): the session pane at the left,
`SESSION_PANE` (400 dp) wide below the extra-large class and
`SESSION_PANE_XL` (480 dp) from 1600 dp, and the menu pane, the page's own,
taking the rest of the room up to `MARGIN_WIDE` from the window's edge. The
pair stands where the menu pane keeps at least `FLOW_CARD_MIN` (560 dp): from
1112 dp of window with the 80 dp rail (80 + 2 × `MARGIN_WIDE` + 400 + `SPACER`
+ 560) and from 1280 dp with the 240 dp sidebar (which needs 1272 and starts at 1280: a window of 1200 to 1279 dp has the rail, a static breakpoint). Below that the page is one column, as the
phone-size window's and the Pi's panel's are always. The Guide's pane stands
beside the menu pane where the menu pane keeps 560 dp with it too: 1776 dp with
the sidebar (240 + 24 + 480 + 24 + 560 + 24 + 400 + 24); below that the guide is
a side sheet (§6). A person resizing a window across either width sees the page
change by a fade.

## 3. Navigation

Faraday's places: **Home, Check, Wallets, Files, Vaults, Tools** (the
destinations a person moves between; Check on the rails and the Pi's
Home menu only, F255), **Guide** and **Settings** (opened,
then closed), **Lock**, and **Transfer**, which appears in the desktop
app. A stick is no destination: it is a card of Files (F235, F290).

| Class | Navigation | Guide, Settings, Lock |
|---|---|---|
| Compact, short (the Pi) | Home is the menu, a button for each place in the rail's order but for the top pair (Wallets, Check, Files, Vaults, Tools, then Guide and Settings); every other page has the 44-unit bar with its back chevron | on Home's menu; Lock and Power off at its foot |
| Compact | the navigation bar at the foot, 80 dp: Home, Wallets, Files, Vaults, Tools; Check is reached from Home's Check tile, as Material 3 gives the bar three to five destinations (F255). The bar is not drawn on a step of the flow container (a flow, a tool or check drawn on it, the backup board) nor while a stick is written or a key made, and the page takes its room; the top app bar keeps its ⋮ menu, Lock and Power there, and a step is left by its Back. Every other page keeps the bar | the top app bar: the ? (Guide at the page's section), the power button (Lock, Restart, Power off), the ⋮ menu (Settings) |
| Medium; Expanded; Large under 1280 dp | the navigation rail at the left, 80 dp: the shield mark at its top (no wordmark), the six destinations, Check under Home, then Settings under a divider | Settings on the rail; the guide is the top app bar's ?, which opens the page's section; the power button in the top app bar; the bar names the page and has no way back on a destination's top page (F307) |
| Expanded and low (the 7-inch panel) | the rail, as above | on the rail |
| Large from 1280 dp; Extra-large | the expanded rail at the left, 240 dp: today's sidebar, its tabs drawn as Material's destinations (icon and label in a row, the current one on an accent pill), Check under Home, its sections under caption headings; nothing at its foot but the idle lock's pill while the lock is held | Settings on the expanded rail, no Guide (the bar's ? opens it, F307), no way back on a destination's top page; the power button in the top app bar |

**The power button** (owner, 2026-11-21; F304) stands in the top app bar's
actions beside the ?, on every window that has the bar over its page (the
bar, the rail and the expanded rail; the Pi's panel keeps Lock and Power
off as rows on Home's menu and in its ⋮). It opens Material's menu under
it: **Lock** (only while something is held), **Restart** (where the computer
offers it) and **Power off**, each with its icon; in the desktop app **Lock**
and **Quit**. Lock does what Lock does elsewhere; Restart and Power off
open the power sheet (`docs/FLOWS.md`, Restart), which names both.

**Transfer** joins the destinations in the desktop app: on the rail and
the expanded rail after Tools, on the bar in place of Tools (Tools stays
on Home's grid). The bar never gives Tools up for a stick.

**The stick in Files** (F235, F290): Files is one page whether a stick is
in or not, two panes from under the top app bar to a page margin above the page's foot, **In
Faraday**, the session pane at the left of the page filtered to what Faraday holds, and **On the stick**, the menu pane: side by side where the pair stands (§2);
on compact and medium windows primary tabs **In Faraday · On {stick}**,
both always present; on the Pi each tab draws its column as the Pi's
compact pages do. On the small panel, an On the stick tab taller than the
space scrolls as one page under the tabs: the card at its own height with
every file row, then the unprotected-secrets notice and the log; the file
list does not scroll within it. At the top of In Faraday's list the Inbox's summary
(wallets to load, keys, backups short of parts) stands open while it is
short; past two wallets or a few kinds it is one line, an expandable row
with Show, and Hide folds it again. An incomplete share's row says how many
keys are in hand on its supporting line. On compact and medium windows with a
usable stick in, the file rows come first: the Inbox's summary follows them,
as does the line that nothing waits to be written, and Select all stands on
Write's row at the card's foot, left of the filled Write button (over the list
where the row is too narrow for both).

**What the sidebar lists** besides its tabs (no row for a flow in progress: the tab it is opened from carries their number as a badge; no "open" text on Vaults, its badge counts the vaults open; the loaded keys and wallets are on Home, `docs/HOME.md` §3) stays on the expanded rail. Where there is no expanded
rail, it is **Home's box of what is loaded** (§4): one card with the same
rows as plain lines, at the top of Home (on the small panel under its
mark and name), each opening what its sidebar row opens. A flow in
progress also shows its chip at the top of every destination while it
waits, so it is never more than one press away. Home states what is going on as the first rows of its
box (F302, `docs/HOME.md` §3); the sidebar and the rail carry state as badges only,
on Files, Wallets and Vaults (F303); on the sidebar a tab with flows in progress also carries their number as a second badge, and the tab lights while its flow is on screen.

**The top app bar** (every class but compact short), 64 dp across the
page: the back arrow where the page has a way back (F77), the page's
title with where the arrow goes under it, "Back to Tools" (F146), and
at the right end its actions: the mode pill off mainnet, the
keyboard button where typing goes, the ? where the page has a Guide
page, and the ⋮ menu where the page has more. It replaces the wide
layout's back link, title row and top-right row (DESIGN §4.1). It stays
while the page scrolls under it.

**Beside the expanded rail** every page has the top app bar across the room from the rail to the
window's edge (the side sheet's room left out), drawn after the page,
which is clipped under its foot and scrolls under it; the bar takes the
surface-container colour while the page is scrolled. The page hands its
name and its way back to the bar as it is drawn (`screens::bar_head`),
the same way back its back link took; a page with none, a destination,
shows its name alone. The mode pill, the keyboard button and the ? stand
at the bar's right end, Files' stick chip left of them; what stood beside
a page's title (Vaults' Create a
vault, a vault's state, Rename and Lock, Tools'
Find) leads the page under the bar. List and detail panes start under
it (`PANE_TOP_BAR`), every other page `PAGE_TOP_BAR` under it. Over a
step flow the bar carries the flow's name and way back, Cancel and the
codex32 eye, as the one-column layouts' bar does; the flow's column keeps
its chip at its head. Home's bar reads Home; the
wordmark stays at the head of the expanded rail. Supporting panes start
level with the page's first line under the bar.

**The name on Home's bar** (owner, 2026-10-25): the mark, then the
wordmark where it ends before the bar's actions. Faraday Demo's name,
FARADAY DEMO, and the device's, FARADAY OFFLINE (F165; owner,
2026-10-26), stand on one line where they fit; where they do not
(Narrow's 400 dp, a phone-wide window, the Pi's panel with the mode
pill beside the name) DEMO or OFFLINE stands under FARADAY at 0.7 of its
height, 0.3 of it below, both from the same left edge, the pair centred
where the line would be (`Ui::wordmark_stacked`, `WORDMARK_STACK_WORD`,
`WORDMARK_STACK_GAP`), made smaller where FARADAY needs it down to
capitals 8 dp tall (`WORDMARK_CAP_MIN`); under
that the mark stands alone (`Ui::wordmark_fitted`). The expanded rail's
head holds the name on one line, its capitals 9 dp tall.

**Faraday Demo's sticks** stand outside the app, in its host strip
at the window's foot (owner, 2026-10-25; F118, `docs/DESKTOP-HOST.md`),
with Samples, the preview size and the screen's practice aids: the app's
bar holds what the device's does, the mode pill and the ?. Held bare
(`--panel`), the app draws the pills as the stick and the Pi do while
a backup flow uses sticks: beside the expanded rail in the top app bar,
in one row left of its actions, in the longest form that fits beside
the room kept for the page's name (`APP_BAR_PILLS_TITLE_ROOM`), so the page under the bar stays where it is as they come and go
(`stick::pills::bar`); on the one-column layouts in a strip above the
bar or beside the rail.

**A flow** (Make a new wallet, the backup flow, Add a key, a spend) keeps
the navigation beside it, so a person can leave and come back to it
(its chip says where); a step that must not be left (writing a stick,
a key being made) hides the navigation for that step, as DESIGN's
Cancel already rules (F51).

## 4. Home

Home is Material's feed layout: the lead tile while something is under
way or waiting (`docs/FLOWS.md`, Home), then the tiles in a grid. On the
windows with the page area to themselves, the whole page (the search
bar, the lead, the first actions, the wallets and the Keys) is drawn by the
menu page container (`docs/MENU-PAGE.md`), in the two panes every page has where the
pair stands (§2, §5, F350): Home's session pane at the left and a menu pane
holding the first actions at its right; on the one-column layouts the page
takes the area less `MARGIN_COMPACT` at each side.

- **The box of what is loaded** (every window without the expanded
  rail, the small panel included, but not the rail's windows, which have
  `docs/HOME.md` §3's wallets-and-Keys tiles instead): one card, the loaded wallets and keys as plain
  lines in it, at the top, under the mark and name on the small panel
  (§3). The small panel's summary card under it stands only while
  vaults are open; its menu follows it. On the 480 by 640 panel with a
  flow, a key and a wallet loaded, the menu's first row shows and the
  rest scrolls.
- **The search bar** (every window but the small panel's menu, the
  Pi's compact, short Home; checked against Material's Search bar,
  m3.material.io, Components, Search): a search bar at the top of the
  page, still while the page scrolls under it, centred on the wide layout, drawn as the vault's is (`SEARCH_BAR_H`, 56 dp, fully rounded,
  `SurfaceContainerHigh`, the magnifying glass leading), full width on the
  one-column layouts, with the hint "Search" and, on the phone-size
  window, at the top of the page under the box of what is loaded.
  Typing on Home lands in it with no press first (its caret blinks while
  it is empty once it is pressed), Escape or its × clears it. Its hover
  layer takes the bar's rounded shape.
  Something typed shows the matching tiles of Tools as buttons under
  the bar and takes the page: the lead, the first actions, the wallets,
  the keys and Backups are not drawn until it is cleared (only the
  results scroll; the phone-size window keeps the whole page scrolling
  as one where it leaves no room under the bar for about three rows), a
  line saying none matches when none does; a result opens as its Tools tile does and
  clears the search.
- **The first actions** (every window but the small panel's menu; on the
  phone-size window only while nothing is loaded): on the wide layout **New wallet**,
  **Restore**, **Spend** and **Tips** in Home's menu pane (`docs/HOME.md` §5; Tips
  opens the guide at its Tips page); on the rail's windows (one column) **Make a new wallet**, **Restore an existing wallet** and
  **Spend from a backup** as like buttons, heading only, the whole button
  the press, under the bar: one row where three
  columns leave each heading room within two lines, else one under the
  other at full width; the phone-size window always stacks them.
- **The lead tile**: its icon, its line and its one button at its end,
  as wide as that needs and at most `LEAD_MAX` (560 dp); the plain Import
  lead has no button and is pressed whole.
- **The tiles**: each its icon beside its name and one line under the
  name, `CATALOG_TILE_MIN` (360 dp) wide in the menu pane and at least that on the one-column layouts, as every menu page's
  tiles are (`docs/MENU-PAGE.md` §4). The grid takes as many columns as
  fit, at least one, centred in the menu pane; a row with fewer tiles than columns leaves the rest
  empty. The Pi's panel menu is one column, as main draws it (owner, 2026-12-10): a full-width row for
  each place, its icon in its tonal container at the start, the name in Title M with its one line under it, the
  chevron at the end, each row at least 56 dp tall (Material's list item with a leading icon); never a grid, and
  no name breaks inside a word. The tiles keep their order, the fourth Check's, always, and none
  for Vaults (`docs/FLOWS.md`, Home; F255).
- **Scan** stands under Settings in the navigation on these windows (§3, §15); the floating button at the bottom right is the Pi's menu's and the phone-size window's.

Home is drawn by layout, three Homes, and the destinations stand in one
order: `docs/HOME.md`.

Wallets with none loaded (`WalletsStart`) stands in the same column, so
Home, Wallets and Tools line up on a large monitor and on a small laptop
all take the room.

## 5. Panes

Where the pair stands (§2), every page is two panes (F350): the **session
pane** at the left and the **menu pane**, the page's own, at its right. Both
run from the top app bar to `MARGIN_WIDE` above the window's foot, with
`MARGIN_WIDE` at the start of the room and at its end and `SPACER` between,
and no cap on a wide window. They stand in the same place and at the same
width on every page, Home, Check, Wallets, Files, Vaults, Tools, Settings and
Explore among them, and nothing about them moves when a person goes from one
page to another, enters a flow or leaves it: the screen fades (the aim is the
least motion on screen, `docs/MOTION.md` §3.5). A pane's height is the
window's, never its content's. Tools and Check do not stack under This
session's card; their grid stands in the menu pane.

**What stands in the menu pane.** Reading content (lists, rows, fields, text,
a flow's step) is one column of at most `COLUMN_MAX` (720 dp), centred
horizontally in the menu pane, the column the pane less `MARGIN_WIDE` at each
side where the pane is narrower; every reading page stands in exactly the same
place. Content starts at one top line under the bar on every page; a longer
page scrolls inside the pane while the pane's edges and rounded corners stay
still; only an empty state is centred vertically (§14). Wide content
(Settings' tiles, Tools' grid, tables, worksheets) is centred on the same
centre line, wider; its grid takes as many columns of at least `CATALOG_TILE_MIN` as the pane's column holds, the tiles sharing the width equally up to `CATALOG_TILE_MAX` (one column at a menu pane of 568 dp). In the session pane the content fills the pane's width, with
the same padding and the same top line on every page; what is loaded keeps its
place, and a page's own part of it (Files' In Faraday) fades in in its own
place.

**A flow's two panes are one card** (F324, F350): Your choices at the session
pane's place and width, the step at the menu pane's place, the divider centred
in the gap the panes had and content at least 24 dp clear of it on each side,
so the step's content starts at least 24 dp right of the line. The step's
column is the same 720 dp column, centred in the step's area, so a flow opens
with its step where the menu's content stood, and nothing moves.

Wallets is a pair, never stacked: the session pane in Wallets' mode
(`docs/WORKSPACE.md` §2) and at its right the tile of the wallets (Wallets
start), replaced by the chosen wallet's page when one is opened, Back
returning the tile. Backups is the pair too: the session pane at the left, its list in the menu pane, a backup's detail replacing the list there (a fade) and Back returning the list. Where the pair does
not stand, list and detail holds for Wallets, Files, Vaults and Backups.

Material's canonical layouts, by what a screen shows:

| Screen | One column (below the pair, §2) | Where the pair stands |
|---|---|---|
| Wallets, Files, Backups (a list, and the one chosen); Vaults | the list; choosing one opens its page | Wallets, Files and Vaults: **the pair**, the session pane (Files: In Faraday) at the left and the page in the menu pane (Vaults: the tile of vault files; Unlock keeps list and detail). Backups: **the pair**, its list in the menu pane and a backup's detail replacing the list there (a fade), Back returning it (F350) |
| Settings | compact: the list of its sections, each opening as its own page; medium: every section on one page, one column | the pair: the session pane and every section on one page in the menu pane, as tonal group cards, wide content centred, two columns or more where they fit (§17) |
| Home | §4 | the pair: the session pane and the four first actions (§4) |
| A form, a sheet's page | one column, at most `COLUMN_MAX` (720 dp), centred in the space beside the navigation | the same in the menu pane, with the session pane at its left; Guide beside or as a side sheet (§6) |
| A flow's step (every step flow; `docs/FLOW-CONTAINER.md`) | one card at one fixed place, the column's first heading; the page scrolls when the card is taller; Your choices is a sheet (§6) | the two panes one card: Your choices at the session pane's place and width, the step's column centred in the menu pane's place (§5), and Guide beside or as a side sheet (§6) |
| The backup board, the structure chart | the whole space beside the navigation | the board: the whole joined card's width (F350 point 11); the chart: the menu pane |
| Explore | the card with the keys over it | the pair: the session pane filtered to the keys at the left, its card in the menu pane |
| A sheet | the window's width less a margin (compact), centred at most `SHEET_MAX` (560 dp) wide otherwise | the same |

Panes are separated by a 24 dp spacer and each has its own scroll. Every
step flow draws one step's card at a time; no flow stacks its finished
steps above the open one. A flow's full-width step (Make codex32 shares'
entry, the backup board) takes the whole joined card's width and no pane for Your choices (§6, §16; F350 point 11).

## 6. The supporting pane

Guide opens as a pane at the right, `SUPPORT_PANE` (400 dp) wide, beside the menu
pane it explains, where the menu pane keeps at least `FLOW_CARD_MIN` (560 dp)
with it: one rule, and one number once the sidebar and the 480 dp session pane
are counted, 240 + 24 + 480 + 24 + 560 + 24 + 400 + 24 = 1776 dp (F350). It
follows the page's steps as the person moves on, stays open across pages and
flows, and its close button puts it away. The menu pane's right edge moves left
to a `SPACER` before the guide, and its centred column with it (the one
movement of a pane, `docs/MOTION.md` §3.5); the session pane does not move.
Where the menu pane would keep less than 560 dp, the ? opens the guide on top
as a side sheet over the right of the menu pane, `SUPPORT_PANE` wide, sliding
in from the window's right edge as Material's modal side sheet does: a scrim over the rest, closed by the scrim, Escape, its close button and the ? again. Where the pair does not stand (one column, the small panel and the
phone) Guide is the sheet it is today.

A supporting pane holds its place (owner, 2026-10-24): it does not
scroll with the page, which scrolls beside it, and a pane taller than
the window scrolls within itself. Its top is the page content's first
line under the top app bar (`SUPPORT_PANE_TOP`), its foot `MARGIN_WIDE` above the window's (F350), against the right edge with the 24 dp margin
(`MARGIN_WIDE`) and the 24 dp spacer from the page (`SPACER`). On a
window too narrow for the page beside it, what the person acts on in
it sits in a strip pinned at the window's foot that opens to the whole
pane over the page and never scrolls away. Built for Make codex32
shares' dice sheet in its column (§16.1, `codex32/pane_screen.rs`)
and for Guide (`screens/guide_pane.rs`). The "Demo only" card that stood here is
Faraday Demo's host strip now, outside the app (F118,
`docs/DESKTOP-HOST.md`).

Guide's pane, where the menu pane keeps `FLOW_CARD_MIN` beside it: the ? and the
bar's Cryptography open it beside the menu pane, so nothing of the page is
under it and the page takes presses as before. The session pane and the
panes' tops, feet and heights stay; the menu pane ends a `SPACER` left of the
guide, and its centred column is centred in what is left, moving half as far as
the pane's edge. Home's search results and a row's details are in the menu pane
and move with it.
Beside every page, a pair and a page of one column alike, the pane is
the window's full height within the usual margins: it runs from
`SUPPORT_PANE_TOP` to `MARGIN_WIDE` above the window's foot, however
tall the page is; opening or closing it changes no pane's
height (F350). The top bar's search stands where it does with the guide shut, placed from the bar's whole room (the pane stands under the bar), at every width; nothing else opens it, on any screen or size (owner,
2026-10-29). The pane
is a card in the surface-container role, Material's large shape. Its
header row, as Material's side sheet has, holds, at its end, the close
button (no headline: F308), Material's standard icon button in a 48 dp
target (`GUIDE_PANE_CLOSE_TOP`). The tabs stand under it (`GUIDE_PANE_TABS_TOP`)
across the pane's whole width, a single divider under them, so
each label shows whole (Material 3 Tabs: Guide, and Cryptography
where the screen offers it). Its tabs are the sheet's; the guide's
page title is in Title L, pinned under the tabs while the text scrolls
under it, its section headings in Title S and its text in Body M; the
scrollbar is always shown while the page is longer than the pane (F308). The close button, the
? pressed again, Escape and the mouse's back button put it away; the
top bar's back arrow goes back a page with the guide left open
(owner, 2026-11-25). It
stays open across pages and flows until it is closed, and has no pin
(owner, 2026-11-22). When the step or the screen changes, the pane shows
that screen's page of the guide, at the section of the step.
One pane stands at a time: the codex32 entry (its dice sheet's
column), Back up and a wallet's backup flow (the board's lists) keep
the place for their own, and Guide is the side sheet there; a pane open on
arriving there waits and comes back after it. Every other flow, one whose card is a column too, has the one rule above (`docs/FLOW-CONTAINER.md` §4). A window resized across the width of 1776 dp (with the sidebar) moves
Guide between the pane and the side sheet, on the page it shows.

**Your choices** (`docs/FLOW-CONTAINER.md` §4) stands among the panes for
every flow (all draw on the container): on the wide layout it is the session
pane's place, at its width, scrolling within itself and holding its place as the
page scrolls, and it and the step are one card (§5); on every one-column layout a sheet
the top app bar's Your choices button opens (`docs/DESIGN.md` §4.1). Guide's pane
stands beside the card by the rule above, the menu pane's edge moving and
Your choices not; where the menu pane would keep less than 560 dp the guide
is the side sheet.
Your choices scrolls within its pane, by one
offset for every flow, set back to the top when a flow is opened. On a
full-width step (Make codex32 shares' entry, the backup board) no Your
choices pane stands: the board's list stays in its own supporting pane at
the right and Your choices opens from the bar's button as a sheet; the
card's head keeps its place.

## 7. Density

A window is laid out at the screen's density: the desktop app at the
compositor's scale, the stick on a screen of 11 inches or less at the
density its EDID gives (the pixels over the inches of its diagonal,
`docs/ORIENTATION.md` §2.1) and on any other screen at the kernel
command line's `faraday.dpi` (160, doubled from 2,800 pixels wide,
F101), the Pi panel at its 286 dpi. A display whose shorter side is
under 360 dp at its own density is laid out at the whole dpi that makes
that side 360 dp or just under, Material's narrowest phone (F342): the
Pi panel at 214 dpi, 359 × 479 dp. The wide layout's fit of 1280 × 800 to the
window, and F78's floor, go: a scale-2 laptop shows a large layout at
the compositor's scale, and a half-screen window on it a medium one,
each at the text size the person's system asks for.

## 8. Components keep their size

- **Buttons** are as wide as their label and padding. A row of them
  sits at the start of its column. Only on compact may a card's or a
  sheet's buttons take its width, one under another where they do not
  fit side by side.
- **Nothing is cut off at the sides**, down to the Pi's panel (359 dp
  wide): a line and the button beside it put the button under the
  line where the two do not fit; a button whose label names more than
  the column holds (Sign with three fingerprints) has that label as a
  line above it and a short label of its own (Sign); a name and its
  source beside a step's Continue wrap in the room left of it. Text
  wraps or is shortened with an ellipsis; it never runs past its card,
  its sheet or the panel, and no line is drawn over another. A view
  that pans sideways (a codex32 worksheet) is scrolled there, not cut.
  The small panel's bar holds Back, the page's name, the eye and
  the ?, and a ⋮ whose first row is a flow's Cancel (owner, 2026-11-11; likewise on a window under 600 dp wide), and off mainnet the mode pill at the end of the first line, left of them
  and level with the name: the name steps down, then wraps onto the second
  line (F246), is shortened only where one word does not fit, or left off
  where the tools leave it no room, and the ?
  where they and the pill would reach Back's target (DESIGN §4.1). Where the page offers a cryptographic action, **How
  Faraday does it** stands left of the ? and goes into the ⋮ first,
  before the ?, its row the menu's first (not built;
  `docs/CRYPTO-LEARN.md` §8.3). The test is `faraday/faraday-host/tests/all/pi_panel.rs`: on the stick's
  Pi (480 × 640 at 286 dpi) and in Faraday Demo's Pi preview, on
  Mainnet, Testnet and in Practice, it walks every screen and sheet
  (listed by a match that fails to build when one is added), each step
  card, tab and section a page offers, and the flows' steps (New key
  with BIP-39, SLIP-39 and Make codex32 shares from New key and from
  Make a new wallet, every kind of Make a new wallet and Restore, a
  spend, the Spend tab, a vault's contents, the backup flow of each
  kind at each step, every Tools tile), scrolled top to foot, and fails
  on a control or a line past the sides of its clip, a line drawn over
  another, or two touch targets of the bar that overlap.
- **Cards and tiles** sit in grids of columns with a minimum width,
  never stretched beyond the grid's column.
- **Text** runs at most about 70 characters a line (`MEASURE`, at the
  body size); a column wider than that keeps its text to the measure.
- **Fields** are as wide as what they take: a word box, an amount, a
  path, a passphrase each have their width; a descriptor or an address
  takes the column.
- **Margins and spacers** are Material's: 16 dp on compact, 24 dp
  otherwise, on the 4 dp grid.
- **One size set** (owner, 2026-10-23, from the Material 3 review):
  - every button 40 dp tall (`BUTTON_H`), its label 14;
  - every text field 56 dp tall (`FIELD_H`), outlined: a 1 dp
    outline edge, 2 dp primary when focused, 2 dp error with its
    error line under it, the label kept outside. The desktop is not
    drawn denser: a field is 56 on every window, Material's default
    density, since Material keeps its denser steps for a dense layout
    used with a pointer alone, and the same screens are touched on the
    Pi and the stick;
  - list rows 56, 72 or 88 dp by one, two or three lines (`LIST_1`,
    `LIST_2`, `LIST_3`), the headline 16 and the supporting line 14.

  Built (L5, part 1): the sizes are tokens in
  `core/faraday-draw/src/tokens.rs` (`BUTTON_H`, `BUTTON_PAD`,
  `FIELD_H`, `FIELD_EDGE`, `FIELD_EDGE_ACTIVE`, `FIELD_PAD`,
  `FIELD_GAP`, `LIST_1` to `LIST_3`), and `faraday-ui` draws them:
  `Ui::button` labels every button in `LABEL_L`; `Ui::field_label` and
  `Ui::field_box` are the outlined field, its label above it and its
  error line under it (`Ui::field_height` measures it); `Ui::list_item`
  is the one-, two- or three-line list item, by how much its
  supporting text takes (`faraday_ui::roles::ListItem`). The
  multi-choice list's rows are list items, `parts::button_rows` and the
  sheets' and dialogs' buttons are `BUTTON_H`. A key of the on-screen
  keyboards and pads keeps its own label (`key_label`).

  Built (L5, part 2, the shell of `faraday-core`): Home, Wallets and
  its start, Restore, Settings, the sidebar, the compact screens and
  their top bar, the step flows' head and cards (`flow.rs`), the Files
  menu, the in-progress and visit-taken sheets, the menus, Glance, the
  Modes sheet, Explore, the word lists and the list pane's item write
  their text by role and their buttons at `BUTTON_H`; the segmented
  buttons are `SEGMENTED_H` with `LABEL_L`. A step flow's heading is
  `HEADLINE_S` in its medium face on every flow; a sheet's head is
  `sheet_head`. The compact bar is Material's small top app bar, `APP_BAR_H`
  (64 dp) on every compact window and on the Pi's panel: the page's name
  in `TITLE_L` (or `TITLE_M`, below) over the place Back goes in `LABEL_M`, its actions each in
  a 48 dp target and Cancel Material's text button (on the compact layouts, the ⋮'s first row instead); where Title L would be
  cut beside the actions the name is Title M, shortened with an ellipsis
  only where that is cut too (DESIGN §4.1), and
  the actions that would reach the back arrow's target go into
  Material's overflow menu, a ⋮ at the bar's end: the ?, then the
  keyboard button, then the codex32 eye (DESIGN §4.1). The text fields that were boxes filled and edged in
  place (Explore's path, index and address, the word list's search, the
  rename fields, the passphrase field of the small panel, Glance's
  field) are `Ui::field_box`, 56 dp, their text in `BODY_L`; the list
  pane's item is `Ui::list_item`.

  Built (L5, part 2): Files and the stick visit, Spend, the sheets (the
  scanner, the dialogs, Guide), Decode, the entry forms, the tool
  catalogue, Check a message, Sign a message, Set the time, Add
  randomness, Transfer and Tools: every line of text is a
  `TypeRole` (`text_as`, `wrap_as` and the rest), every button
  `BUTTON_H` tall, the Kind rows' names `TITLE_S` and their second lines
  `BODY_S`; a monospaced value is its role `.mono()`.

  Built (L5, part 2): Spend from a backup, the seeds, Backups, Wipe, Vanity, Codes,
  Boot import, Lightning, the plan's cards, BIP 85, Silent payments and
  the roller's five-dice screen draw by role and `BUTTON_H`.

  Built (L5, part 3): the key generator, the codex32 screens (work,
  dice, worksheet, backup and correction), Create and
  the Board draw by role and `BUTTON_H`. The worksheet's and the string
  boxes' characters, and the cell notes, keep the sizes their cell
  geometry gives. The vault and backup flow screens still write their
  own sizes.

  Built (L5, part 3): Faraday Demo's host strip, its menus and Samples
  sheet, the samples' own sheet, and Faraday Starter's pages draw by
  role: the strip's controls and a menu's rows `LABEL_L`, its section
  head and a menu's sub-heading `TITLE_S`; the Starter's section labels
  and card headings `TITLE_S`, its lines and value rows `BODY_M`, step
  heads `TITLE_M`, every button `BUTTON_H`. The Starter's rows that
  open or choose something (the checklist, a row that opens a page, the
  write modes, a choice) are list items: `LIST_2` with a headline in
  `BODY_L` over its line in `BODY_M`, `LIST_1` with the headline alone,
  a value at the right in `LABEL_S`.
- **Type** is Material's roles, by size: `HEADLINE_M` 28, `HEADLINE_S`
  24, `TITLE_L` 22, `TITLE_M` 16, `TITLE_S` 14, `BODY_L` 16, `BODY_M`
  14, `BODY_S` 12, `LABEL_L` 14, `LABEL_M` 12, `LABEL_S` 11. They
  replace the fifteen sizes the screens write today, each moved to its
  nearest role by use (13 to 12 or 14, 15 to 14 or 16, 17 to 16, 26 to
  24 or 28, 10 to 11). A page's title is `HEADLINE_M`, a step flow's
  heading one of 28 or 24 for every flow, a sheet's head 24 (22 on the
  small panel), and `TITLE` 20 is retired. Each role carries its line
  height. The typeface stays Noto (F91, F92).

  Built (L5, part 1): the roles are `TypeRole` values in
  `core/faraday-draw/src/tokens.rs`, each its size, its line height
  and its face (`TypeFace`): Material's regular is Noto Sans, its
  medium Noto Sans SemiBold, the heavier text face Faraday has;
  `.mono()` sets a role in Noto Sans Mono for data, and `.medium()` and
  `.regular()` change its face. `faraday-ui` draws text by role
  (`faraday/faraday-ui/src/roles.rs`): `Ui::text_as`, `text_mid_as`,
  `text_right_as`, `measure_as`, `fit_as`, `wrap_as`, `wrap_lines_as`,
  `wrap_height_as` and `line_as`, each the method of the same name at
  the role's size and face, so `ui.text(x, y, 12.0, W::R, ink, s)`
  becomes `ui.text_as(x, y, BODY_S, ink, s)`; `line_as` is the role's
  line height and `wrap_as` spaces its lines by it. A page's title
  (`parts::title`) is `HEADLINE_M`, a section's label `TITLE_S`, a
  sheet's or dialog's head `tokens::sheet_head`, the top app bar's
  title `TITLE_L`, the navigation labels `LABEL_M` (the rail's rows
  `LABEL_L`), the snackbar and a rich tooltip `BODY_M`, a plain
  tooltip `BODY_S`.

  On a low window that is not compact (the 7-inch panel, 1024 × 600),
  a note, `BODY_S` regular or monospaced, is set one step up, as
  `BODY_M` in the same face: `Ui::stepped`, which every `_as` method
  applies (`Ui::note_up`, set by `Ui::size_class`). The compact panels
  and every taller window keep `BODY_S`.

## 9. Tokens

In `core/faraday-draw/src/tokens.rs`: the class widths
(`WINDOW_MEDIUM` 600, `WINDOW_EXPANDED` 840, `WINDOW_LARGE` 1200,
`WINDOW_EXTRA_LARGE` 1600, `WINDOW_SIDEBAR` 1280: the sidebar's start inside the large class) and heights (`WINDOW_SHORT` 480,
`WINDOW_LOW` 600); `RAIL_W` 80, the expanded rail 240 (today's sidebar
width), `NAV_BAR_H` 80, `APP_BAR_H` 64, `NAV_PILL_W` 56, `NAV_PILL_H`
32; `MARGIN_COMPACT` 16, `MARGIN_WIDE` 24, `SPACER` 24;
`LEAD_MAX` 560, `LIST_PANE` 360 (the flow's Your choices), `SESSION_PANE` 400, `SESSION_PANE_XL` 480, `CATALOG_TILE_MAX` 560, `PLAIN_PAGE_W` (a plain page that is not a menu page), `COLUMN_MAX` 720, `SHEET_MAX`
560, `SUPPORT_PANE` 400, `SUPPORT_PANE_TOP` 96 (below the top-right
strip's two 48 dp rows), `MEASURE` 70 characters; the size set and
the type roles of §8 (`BUTTON_H`, `FIELD_H`, `LIST_1` to `LIST_3`,
`HEADLINE_M` to `LABEL_S`). The Starter's
(`docs/STARTER.md` §3.1d) are the same names where they are the same
thing.

## 11. Tests

User-facing, each at the sizes that show it: a 359 × 479 panel (the Pi's, F342) shows
Home's menu and no bar; a 400 × 800 window shows the bar's five
destinations and each opens its screen; 760 × 1000 and 960 × 580 show
the rail with Settings; 1280 × 800 and 1920 × 1080 show
the expanded rail with a flow in progress listed; Home's tiles never
grow past their column and a row of two at 1920 leaves columns empty;
Wallets at 1280 shows the list and the chosen wallet together, and at
760 the list alone; a flow in progress shows its chip on every
destination; at 1920 × 1080 Guide opens beside the page; a scale-2
window of 1440 × 900 pixels lays out as medium at 720 dp; Larger text
at 1280 lays out a class down, at 914 × 571 dp, with the rail. On the Pi's 480 × 640 panel at 286 dpi,
every screen (empty, with a wallet and its keys, online and in Practice),
the stateless sheets, the scanners, every step of a spend and the
sample spend draw no control and no text past a side of the panel or
of the card or sheet it is in, at every place the page scrolls to (the
Tools word lists, thousands of rows each, through their first 80
steps) (`faraday-host` `pi_panel`, `faraday-samples` `pi_panel`).

Built (L7): `navigation`, `window_class` and `home` in
`faraday-core`'s tests hold each of these; a short row of Home's tiles
at 1920 keeps its column's width (`home`). The list and its chosen item
of Wallets and Backups are the pane container's (the session pane at the left, the page's
tile at the right, `docs/HUB-LAYOUT.md` §1).

The snapshot tours (`just tours`) take a window of every
class: 1280x800, 1920x1080, 2000x1090, 2560x1440 and 3840x2160,
1024x768, the half-screen 760x1000, the Pi's 480x640 at 286 dpi and
240x320 at 143, and the stick's 7-inch and 10-inch panels at both
orientations (1024x600 and 600x1024 at 170 dpi, which stand for
960x580@133, 1280x800 and 800x1280 at 150), each again at Larger.

## 14. Reading width and wide content

The owner's call, recorded as F114 (`docs/decisions/F114.md`).

A page holds two kinds of content, and each has its own width:

- **Reading content** (text, fields, buttons, a flow's card heads and
  rows, lists of rows): at most `COLUMN_MAX` (720 dp), its text at
  most `MEASURE` (§8). Material keeps body text to a readable line
  length and gives a larger window more panes, not longer lines
  (Material 3, Layout: canonical layouts and window size classes;
  Android's adaptive guidance, "Canonical layouts" and "Use window size
  classes", developer.android.com).
- **Wide content** (a worksheet, the dice tracks and tree, the backup
  board, the structure chart, the Codex32QR copy grid, a table, a grid
  of tiles): the **work width**, the whole room between the navigation
  and the supporting pane, less `MARGIN_WIDE` at the start and `SPACER`
  before the pane (or `MARGIN_WIDE` at the window's edge where no pane
  stands). Wide content never stretches what it draws (§8): it uses the
  room to show more of itself at once, or its cells larger up to a
  token maximum (§16.1).

In a flow on the container where the pair stands the work width is the menu pane's, the room right of the divider; on
a full-width step, which has no pane, it ends `MARGIN_WIDE` before the
joined card's edge (the card spans both panes' area). The card's own rules no longer run the work width (F296).

A page of reading content only is centred in the room beside the
navigation (left of a supporting pane where one stands), whenever the room is wider than its area, whatever the window; where the pair stands (§2), reading content keeps `COLUMN_MAX` and is centred in the menu pane (F350), and wide content is centred on the same line and is wider, its tiles of one fixed width; in a held app (the Starter's, `docs/STARTER.md` §3.1d) the room is the whole frame, as it has no navigation. New key is such a page until it holds Make codex32 shares, whose
sheets and input panel are wide content and take the work width. The quick paper backup after Make a new wallet is one too: its column and its side panel centred as a pair, where the board's page starts at the navigation. A page that
holds wide content starts at the navigation's edge plus its margin: its
reading parts keep their width at the start, and its wide parts run on
to the work width's end. A page whose card can hold wide content starts
there on every card, the wide card open or not, so nothing moves when it
opens (Back up and a wallet's backup flow, whose plan holds the backup
board). A flow whose steps can hold wide content keeps its card at the
navigation's edge plus `MARGIN_WIDE` on every step, whether or not the
step is wide, so the card does not move between steps (a flow with a
full-width step does so on every step). The card's head and rows stay
where the column puts them; no rules run the work width. On one-column windows (the rail's, §3) a page sits in a
`COLUMN_MAX` column centred beside the rail, except Make codex32 shares,
whose string, sheets and input panel take the whole area beside the rail
(owner, 2026-10-25; `screens/mod.rs`, `whole_area`).

## 15. The right edge

The page area is the window less the navigation, at every size: the
1600 dp cap goes. What stands at the right stands against the window's
edge:

- the top app bar's actions (§3): the ?, the mode pill, the keyboard,
  the codex32 eye and a flow's Cancel, each in its 48 dp target from
  the bar's end, as Material's top app bar puts its trailing actions;
- a supporting pane (§6): its right edge `MARGIN_WIDE` from the
  window's, its top `SUPPORT_PANE_TOP`, `SPACER` from the page;
- The Scan button where it floats (the phone-size window: Home, and the top
  page of Check, Wallets, Files, Vaults and Tools; the Pi's menu: Home
  alone): `MARGIN_WIDE` from the window's right and foot;
- toasts and notices: centred on the page area, as today.

On the rail's windows Scan does not float (F312): it stands in the navigation
directly under Settings, on every page, never scrolled apart from the
destinations (`docs/WORKSPACE.md` §4): in the sidebar a filled tonal button
(icon and "Scan"), on the rail a filled tonal icon button. In the sidebar, on a
page that stands the session pane, a press shows the viewfinder in that pane;
elsewhere, and on the rail, it opens the scan sheet.
It is there on every page, so no page draws a Scan button of its own on these
windows: the floating Scan of Home, Check, Wallets, Files, Vaults and Tools is
gone from them, and those pages keep no room at their foot for it. The Pi's
menu and the phone-size window keep it floating, on the pages above. A tool's
own Scan inside its card (a tool with nothing to read) is that tool's, not the
navigation's.

Material's pane scaffold keeps a 24 dp spacer between panes from
expanded windows up, allows up to three panes side by side from large
widths, and gives a pane 360 dp by default (412 dp from large up)
(Compose Material 3 adaptive, `PaneScaffoldDirective`). Faraday keeps
`SUPPORT_PANE` at 400 dp. At 1280 × 800 nothing moves: the page area
already ends at the window's edge.

The Starter's held frame keeps its own rule (`docs/STARTER.md` §3.1d).

## 16. Make codex32 shares on a wide window

Where this section names the "Demo only" card, its column or its strip,
read Faraday Demo's host strip (F118, `docs/DESKTOP-HOST.md` §3.1):
the card is gone from the app, and the entry and its sheets take the
room it took.

Make codex32 shares is a run of steps of Make a new key, drawn by the
container (`docs/FLOW-CONTAINER.md` §5): while its sheet, tracks, tree and
input panel are on screen the step is full width, taking the whole joined
card's width at every desktop size (the card spans the session pane's and the
menu pane's area, its outer edges never moving; the sidebar stays as it is), with no Your choices pane: Your choices fades out into the bar's Your choices
button, which opens the list as a sheet (F350 point 11). At 1280 dp a 48-character
worksheet pans slightly (about 992 dp of work width against about 1008 at the smallest cell): accepted. Its cards carry step numbers of their
own in Make a new key's order, and its made card ends the flow.

### 16.1 The checksum worksheet fits where the window allows

A worksheet's cell is chosen from the room: the largest size between
`CODEX32_CELL_FIT_MIN` (20 dp, the size compact windows draw today) and
`CODEX32_CELL_FIT_MAX` (32 dp) at which the whole sheet fits the work
width (beside the input panel where it stands beside, §16.3) and the
view's height, the window's height less the input panel at the foot and
`MARGIN_WIDE` above and below; where the dice sheet's column stands (below),
the width it leaves and the height left above the input panel under the
heading, the characters' boxes and the tabs. The characters scale with the cell (16 at
28 dp, as today: four sevenths of the cell). Where it fits, the sheet is
drawn whole: no view, no pan, a drag on it does nothing, and the page
scrolls to it (§16.4). Where it does not, the worksheet is as today: the
class's cell (`codex32_cell`), a view as wide as the work width and at
most `codex32_sheet_view` tall (on extra-large, as tall as the view's
height above, up to the sheet's), panning both ways by drag, wheel and
keys (`docs/CODEX32.md` §7.5); where the dice sheet's column stands, the
view is the height left (below).

A 48-character sheet at cell c is 48c + 48 dp wide and 35c + 72 tall
(35 rows, 48 columns, the booklet's gaps). With the Demo only card
beside the page and d6 dice:

| Window (dp) | The input panel | The worksheet |
|---|---|---|
| 1280 × 800 | at the foot, 132 dp | beside the dice column, a view of the height left, panning |
| 1920 × 1080 | at the foot, the column beside the page | the largest cell the room left holds, else the view |
| 2560 × 1440 | beside, 424 dp | whole at the largest cell the room left holds (27 dp for 48 characters) |

The work width runs from the card column's edge (after the input panel
where it stands beside) to the room's margin at its end (F296), so the
cells are the largest the room and the view's height allow, not the
sizes of an older, narrower column.

A 74-character sheet (61 rows, 74 columns: 74c + 76 by 61c + 124)
fits from about 3840 × 2160 at one dp a pixel; below that it pans in
its view. The cell is a function of the window's size in dp and the
sheet's shape alone, so drawing and the follow (§16.4) take the same
one; it is arithmetic, worked out where the sheet is laid out (beside
the dice column it also takes the height the last drawing found left
above the panel, after the boxes' rows and the chip). The
translation worksheets and the review's tabs (`docs/CODEX32.md` §6.5)
take the same rule; a tab's sheet that fits shows no scroll of its own.

**Side by side.** The dice sheet's tree and tracks stand side by side
wherever the work width holds the tracks at full size and the tree at
`CODEX32_TREE_MIN_W` (300 dp) or more, the tree growing to
`CODEX32_TREE_MAX_W` (owner, 2026-10-25), the rolls having moved to the
input panel (§16.3). A track runs only as far as the dice's faces: d6
shows pads 1 to 6 and no "Die pads (d7+)" group, d8 up to 8, d10 up to
10, d12 up to 12, d20 all twenty, the booklet's places otherwise kept;
changing the dice shows or hides the pads past 6. Tracks and tree stand
side by side from a 566 dp work width for six-faced dice and from 776 dp
for twenty-faced ones (for d6 from 960 × 580 up, in Testnet and in Practice, where the "Demo only" card narrows to its 118 dp column (small buttons, 12 dp card padding), 8 dp from the window's edge, on 1280 × 800 and smaller so they do, the work width running up to `SPACER` before it, `docs/CODEX32.md` §5.5). The dice sheet stands only with the
Checksum tab of the share being rolled, never with a derived share's
tab or the Secret's (owner, 2026-10-24). Its head row, "Dice
de-biasing" with Material's expand chevron, is one 48 dp press that
opens it to its tracks and tree or closes it; it closes by itself when
a share's rolling is done, keeping the last tracks for a look, and
each roll opens it again. **The dice sheet's column** (owner,
2026-10-24, 2026-11-24): wherever the page keeps `CODEX32_MAIN_MIN` beside
it (any height; owner, 2026-11-24), the dice
sheet stands in a column at the right, in the supporting pane's place, the
tree over the tracks, with the Demo only card under it, and the checksum
worksheet at the left, whole at the cell the room left holds (the width
the column leaves, the height under the characters' boxes and tabs down to the
input panel) or panning in its view; the page does not scroll there: the
heading, the characters' boxes and the tabs stay at the top and the
worksheet's view takes the height left above the input panel (the sheet's own
pan moves within it). Where fewer than `CODEX32_VIEW_MIN_ROWS` (6) rows of the
class's cell are left for that view (a 74-character set on 1366 × 768 or
1280 × 720), the view is the class's `codex32_sheet_view` and the page scrolls
to it as where no column stands; the column stays at the right. The one
constant turns this off (0). The column is drawn
at the size that fits: the tree at up to `CODEX32_TREE_MAX_W` and the
tracks at `CODEX32_TRACK_UNIT`, the tree then down to `CODEX32_TREE_MIN_W`
and the tracks down to `CODEX32_TRACK_UNIT_MIN` (dice of six faces or
fewer; larger dice keep the full unit) where the window is lower, the
rest of its height `CODEX32_COLUMN_FIXED_H`; the column scrolls within
itself where the window is lower than the least that fits (on a window
768 dp tall the tree is on screen and the tracks are reached by scrolling the
column) or text is drawn larger. Its offset is kept within what the column
reaches now, as the input panel's is, so smaller dice or a taller window bring
it back. Where the page keeps no `CODEX32_MAIN_MIN`
beside it (compact windows, whose pages are one column) both sheets stand in the page, the sheet of
the work in hand first: the dice sheet while a character is rolled, the
worksheet otherwise. The
Codex32QR copy grid (`copy_grid`,
`faraday/faraday-core/src/screens/parts.rs`) already sizes its cells
from its width up to `C32_GRID_MAX` (more where a block of five cells
would be under the 48 px touch floor, so a 33 x 33 code gets 10 px cells
and 50 px blocks) and stands its zoom beside the grid
where the width holds both: given the work width in place of the
column's, it gains the same way.

### 16.2 The string's boxes

The share's string over the sheets ("Share A · character 7 of 26", box
1 to 48, each numbered) runs **24 boxes a row**, six groups of four: 48
characters are two even rows, 74 three rows of 24 and one of 2, 127
five of 24 and one of 7. The box is as large as the room gives, between
`CODEX32_STRING_BOX_MIN` (24 dp) and `CODEX32_STRING_BOX_MAX` (40 dp);
its character at 0.6 of the box and its number at 0.4 of the box,
never under `TEXT_MIN`. Where 24 do not fit at the least size, a row
takes the first of 16, 12, 8 or 4 that does. Compact windows take as
many whole groups of four as fit at `codex32_box` (the Pi: two groups,
8 a row). The groups of four start at box 1 and the numbers are the
booklet's (`docs/CODEX32.md` §3, §7.5). The row of 24 is Faraday's own:
the booklet's worksheets bring the string down two boxes at a time
under a first row of 16, and neither they nor secretcodex32.com set a
row length for writing a string out; the cards print it in groups of
four. At the sizes above: 16 a row at 27 dp (1280), 24 a row at 40 dp
(1920 and up).

### 16.3 The input panel: the pad and the rolls in one view

What the person presses and what it fills stand together. The **input
panel** holds: the rolls of the character being entered (each die's
name over its marker, the first roll, beside its die, the second, as
the tracks draw them, and "lower · 0" or "higher · 1" under them, the
five dice in one row; the latest equal pair struck under the row; moved
here from the dice sheet, which keeps the tree and the tracks, so the
rolls are drawn once) and the pad: "Your
dice" at the start of its first row (under it the face waiting for its
units digit, or ten-faced dice's "0 is 10"), then a key per face and
Backspace, each `PAD_KEY_W` (48 dp) square, `GAP_SMALL` apart, no
padding of their own (§8), in one row where it fits, else in as few
even rows as fit; six-faced dice keep their keys in one row, larger
dice take a second row only where it makes the panel shorter. A face is
one key, so nothing waits from the pad; digits typed on a computer's
keyboard settle on the next key or Enter. The dice's size is not in the
panel (owner, 2026-10-25): it is chosen with the dice's colours on the
Entropy card, Material's segmented button of d4 to d20, d6 the default,
at every size, and the panel follows it; to change it the person goes
back to that card.
Once every character is in, **Continue** stands in the
pad's place, the flow's one way on; the page has no Continue of its own
while the panel stands out of it (owner, 2026-10-24). At the foot the
panel takes the shortest of the arrangements the width allows (owner,
2026-10-25: as few rows as the width allows, no empty rows): the rolls
and the pad in one row, the latest struck pair under the rolls or under
the pad's keys; or the rolls over the pad. "Your dice" is left
out where the keys of dice under ten faces fit one row only without it.
The pad's key of the roll just entered stands pressed: Material's
pressed state layer in the accent (`STATE_PRESS`). It stands:

- **Beside**, where the work width holds `CODEX32_ENTRY_W` (424 dp),
  `SPACER` and the worksheet at `CODEX32_CELL_FIT_MIN` (1456 dp in
  all; 2560 × 1440): a column at the work area's start that holds its
  place as the page scrolls beside it, its top at `SUPPORT_PANE_TOP` (under a
  contained flow's card head until that has scrolled away),
  scrolling within itself where it is taller than the window, as the
  supporting pane does (§6). The sheets stand beside it. Built: it stands
  beside wherever the work width holds it, however low the window, and
  where it is taller than the window it is as tall as the window less
  the margin and scrolls on its own under the pointer, the page beside
  it keeping its place (`Slot::InputPanel`); its rolls' heads fit their
  columns at a larger text.
- **At the foot** everywhere else from medium up, and on compact
  windows that are not short: pinned at the window's foot across the
  page area (beside the rail or the expanded rail, above the bar),
  surface-container-low with a rule along its top, as Material's
  bottom-anchored input (the on-screen keyboard) stands; its parts in
  the shortest of the arrangements above. The page leaves room under its last row so it
  scrolls clear of it, as it does for the keyboard. The supporting pane
  stands above it (its foot `SPACER` over the panel's top), and so does
  the Demo only strip where the card does not fit beside (§6).
- **In the page**, as today, where the panel would take more than
  `INPUT_PANEL_MAX` (40 %) of the window's height (a d20's pad on a low
  window, a phone-wide compact one), with the small panel's tiles and
  context over the pad on a compact window.
- **On the Pi panel** (compact, short) as today: the tiles, one context
  panel and the pad under it, all on screen (`docs/CODEX32.md` §6.4.7).

Characters typed (`docs/CODEX32.md` §5.2) put the codex32 keyboard in
the panel's place by the same rule; a computer's own keyboard types at
every size. Create a vault's **Generate with dice** (`docs/CODEX32.md` §5.6)
takes the same panel: its pad, its entries' latest group and the
progress line in one view.

Built for both, differently: New key's Entries card, while dice are
pressed one at a time, stands the pad of six faces in the card, not in
the panel and never pinned at the foot, in every window (the page
scrolls with it): the count of rolls with the roll just made at its end
and the bar, then, for Dice words, Dice flips and Coins, the strip of the word being made
(`keygen/dice_strip.rs`), the pad, and Words so far (below the pad; behind a
"Words so far · n" button and its page on the Pi's panel), the check and
the card's buttons below (`keygen/dice_panel.rs`). Generate with dice, at
the foot by the same rule (not on the Pi panel, and in the card where the
panel would take more than `INPUT_PANEL_MAX` of the window's height),
stands the rolls' field, the strength line and a pad of the six faces and
Backspace in the panel, the list's choice, the words and Use these
words in the card (`dice_entry/screen.rs`). While the on-screen keyboard
is up for the rolls' field, its keys are the pad and the panel stands
in the card. The page scrolls clear of the panel. Dice typed as one
string keep their field in the card.

Make a new wallet's Keys step takes dice rolls in the card, not in the
panel: the count with its bar, Typed or Buttons (the box, or the pad of
six faces), the words so far with their bits and the checksum row, and
Undo and Clear, drawn by the functions New key's Entries card uses
(`keygen::screen::rolled_entry`), so the two show the same.

### 16.4 The view follows the work

The view moves only where the work would otherwise be off screen, and
never while a character is being rolled (owner, 2026-10-25):

- **A roll moves nothing.** While a character's rolls are entered (a
  face on the pad, a digit, Backspace), nothing scrolls or pans: the
  die tracks and the tree change in place, the pad
  stays put, and the dice sheet keeps its layout (the tree's line
  naming the leaf keeps its room while empty).
- **A character in its box glides once.** When a character goes into
  its box (its last roll, a character typed, Use a sample), the view
  goes to that box with the timed move of `docs/CODEX32.md` §7.5
  (`motion::SHEET_FOLLOW_MS`, Material's standard curve; at once under
  Reduce motion), however the person last dragged it, and not at all
  where the box is on screen already; the page moves first only where
  too little of the worksheet's view stands above the input panel to
  hold it (`Faraday::worksheet_follow_calm`, `codex32::Follow`).

Only the small panel (`docs/CODEX32.md` §6.4.7), whose pad stands in
the page, keeps the page at the entry's foot at every press. Besides:

- **The page follows a whole sheet.** Where the worksheet is drawn
  whole (§16.1) it has no view to move, so the page's own scroll makes
  the same least move, over the same time on the same curve, to bring
  the cell being worked into the room above the input panel.
- **Panned across, a scrollbar along the foot.** While the worksheet's
  view pans sideways its overlay scrollbar runs along the view's foot
  as well as down its right edge, as Material's horizontal scrollbar
  does, and fades with it.
- **The top strip's actions keep a surface.** On every wide page the
  mode pill, the ? and the eye keep the surface under them, from the
  left of the row to the window's edge and `SUPPORT_PANE_TOP` down
  (`screens::top_actions_clear`, one rule for every page), so a page
  scrolls under them as under Material's top app bar.
- **The dice sheet glides.** Its head row's chevron, a roll and a
  share's last roll open and close it by a reveal of its height over
  `MOTION_MEDIUM2` on the standard easing, at once under Reduce motion.
- **One cell size.** `Codex32Make::follow_front` places by
  `Geom::of(class)`; it takes the fitted cell (§16.1), so the follow
  and the drawing agree.

### 16.5 The step-through's buttons stay put

Moved out with the step-through (F260): nothing of it is left to place.

## 17. The other screens

Home, the tools' catalogue, Check, Wallets with none loaded and Settings are
drawn by one menu page container (`docs/MENU-PAGE.md`, F298); the rows
below say what each draws.

| Screen | Rule |
|---|---|
| Home | the feed (§4) on the menu page container: the pair where it stands, the four first actions in the menu pane; as many columns as fit tiles `CATALOG_TILE_MIN` wide, centred, on the one-column layouts, each at the row's share, the rest of a short row empty; on the one-column layouts the places a grid by the same rule, one full-width row each on the Pi's panel; Scan in the sidebar or rail (§15), floating on the Pi's menu and the phone-size window |
| Wallets, Files, Vaults, Backups | the pair where it stands (§5, F350: the session pane, the page in the menu pane, Backups' detail replacing its list); where it does not, list and detail (§5, L4) in the whole page area, the list first and the detail after it; the detail's reading parts at `COLUMN_MAX`, its chart and tables in the detail's width. Files is the pair, In Faraday (the session pane) and On the stick (the menu pane), each from under the bar to a page margin above the page's foot (F290, F350); its stick status chip is in the top bar. The bar of a wallet beside the list names the page and has no back arrow or "Back to Wallets" line, as the list is in view (Material's list-detail shows a back only where one pane hides the other); where the card stands alone, or the trail leads elsewhere ("Back to Home"), the line stays |
| The structure chart (a wallet's detail, the chart sheet) | wide content in the detail's width; its nodes keep their size (§8); the wallet's actions lead the card's body, above the facts and the chart (DESIGN §5). A node's sheet is Material's standard side sheet at the window's right edge, `SIDE_SHEET_W` wide, the page's room narrowed by it so the chart and its highlighted lines stand beside it (DESIGN §4.16), and where the room left cannot hold the list pane and a card at least as wide beside it (`panes::screen::fits`), the wallet's card stands alone in it, as on a medium window, until the sheet closes; on the rail's and the bar's windows the centred sheet or the panel's page, as before |
| Back on a compact window | closes what is open on the page before it leaves it: the search view of a vault's items or of the codes (the bar's back arrow, naming the list, and the system Back close it as Done and Escape do, the query kept and the list filtered), then a Settings section to the list |
| A tool's page (`Screen::Tools`) | reading content in its own area (`READING_TOOLS_W`), centred: its `TOOLS_COLUMN_W` column after its inset. The sidebar's Tools is the tools' catalogue, the next row |
| The tools' catalogue, Check, Wallets' first page | a grid of tiles on the menu page container (`docs/MENU-PAGE.md`): each tile as tall as its own list (`docs/MENU-PAGE.md` §4); as many columns as `CATALOG_TILE_MIN` leaves room for with `MENU_GAP` between, at least one (no column floor, so a tile is never narrower than its minimum unless the page is), each at the row's share up to `CATALOG_TILE_MAX`, the grid centred in the menu pane with no cap on the page (F350 point 4); a tile shows its name and line, its standards only as what Find searches; Tools' search bar stands still while the tiles scroll under it |
| Transfer | reading content in its own area centred in the room: Send and Receive side by side, `TRANSFER_W` at most (`READING_TRANSFER_W`), between two `PAGE_INSET`s |
| The backup board | wide content: the places laid out in as many columns as the work width holds at the board's place width, so three places stand side by side at 2560 and two at 1920; the board's lists (seeds, vaults, watch-only software) a supporting pane at the right edge (§15); the page it is on (Back up, a wallet's backup flow) starts at the navigation on every card, so its cards stand still when the board's card opens, and the open card's rules run the work width (§14) |
| Explore | reading content: the path field as wide as a path (§8), the values in mono in the column, wrapping in groups; the addresses table as wide as its columns, at the start. On the Path page with a key loaded and room for the pair (`flow::pair`) the keys stand in a pane at the left of the card and the page takes the work width (`Area::Work`), the pair centred in it |
| Spend and every step flow | reading content in the column, centred (§14); a table in a step (Spend's transaction) as wide as its columns; on extra-large Guide in the supporting pane (§6, L6) |
| Settings | (owner, 2026-10-25) On a compact window, the Pi panel and narrow windows, Material's list and detail one pane at a time: the sections as list items, Mode first with the mode it is on, opening the mode sheet; any other opens that section's card as its own page, the top app bar naming it, and Back (the bar's and the app's) returns to the list where it was scrolled. From medium windows up, no list: every section's card on one page of the menu page container (`docs/MENU-PAGE.md`), where the pair stands in the menu pane beside the session pane (F350), all of them inside one tile (a card at the pane's level, `PAD` in from its edge, the cards in it tonal, as Tools' tile holds its sections; owner, 2026-11-22), wide content centred in the pane, in as many columns as fit at a tile's width (`CATALOG_TILE_MIN`, 360 dp), else one, `MENU_GAP` between cards. The cards stand in the order of `docs/WORKSPACE.md` §9, Mode first as in the compact list (owner, 2026-11-25), and read down the first column and then the second, divided where the two columns' heights come out closest at the window's width, text size and scale (owner, 2026-11-21); a card may move between the columns as these change. Medium keeps one page: measured at 160 dpi with no keys loaded, the page is 2,235 dp tall at 600 × 900 (2.7 screens), 2,039 dp at 768 × 1024 (2.1) and 1,981 dp at 800 × 1280 (1.6; 2.0), at or under about three screens, which a list would only split into a press and a Back per section |
| Guide | the sheet where the pair does not stand; where it does, the supporting pane beside the menu pane where it keeps 560 dp (1776 dp with the sidebar), else the side sheet (§6, L6), at the right edge (§15), except on the codex32 entry, where it stays a sheet and the Demo only card keeps the pane (owner, 2026-10-24), and on Back up and a wallet's backup flow, whose board's lists keep it; a flow whose card is a column has the same rule, beside the card (§6) |
| The Starter | the same rules (`docs/STARTER.md` §3.1d): its page area is the window less the rail, its top bar's actions at the window's edge, a destination's cards in a column of at most `CONTENT_MAX` and a task page's text in `COL_W`, centred in the room beside the rail; nothing is capped by the window |
| Sheets and dialogs | as §5: `SHEET_MAX`, centred |
| The Pi panel and compact windows | unchanged by §14 to §17, but for the input panel on compact windows that are not short (§16.3) |
