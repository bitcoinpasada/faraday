# The session pane

**Kind:** Spec
**Open:** Just scanned stands only on the row of what Home's Scan brings in (a key, a wallet, a PSBT waiting, §1, F356), and on Home alone: no row carries Just added (F357; `main` has no such mark), no landing but Home's scan names a row, and a held file has no row to mark. On the compact box a landing whose row the box does not list is marked in none. The compact layout draws no pane but Home's box (§3; Home, Tools and Check show the session in the pane on a wide window, filled by the frame, as do Wallets, Settings and Vaults' list; the pane's one place on every menu page, its full height and its two widths, F350, §2: `SESSION_PANE` 400 dp, `SESSION_PANE_XL` 480 dp from 1600, are built). Not built: a flow in progress's second line says "in progress", not `main`'s open step, which `next` has no names for (§1); a vault's row in the list of vaults opens no details, and the details reach the container through the page's model, not the session pane's (§2); the pane's scan has no strip above a stacked tile, and its enlarged viewfinder does not grow from the pane (§2, the scan in the pane); in the pick (§4), the flows that still build rows of held files (Spend from a backup, Calculators, Read a Bitcoin Core wallet, Check an OpenTimestamps proof), Check's order of a flow begun from there and the ways in of files.

The session pane is the one organism that draws what the session holds as rows: the keys and
wallets loaded, the flows in progress, the files Faraday holds and what waits for the person. It
is `faraday_organisms::session_pane` (`kit/faraday-organisms/src/session_pane.rs`), and no page
keeps a list of its own (01 K8, 08 §3.2: what the session holds is drawn only by this organism).
On `main` this was `screens/session_pane/` with the `lint-components` patterns
`session-pane-own-rows` and `pick-own-rows`; on `next` K8 holds it: rule c counts session rows
or a pane's model built outside the session owner, and rule d counts a flow that iterates the
session's keys, wallets or held files for rows of its own (01 K8). The pane's design for
every page is `docs/WORKSPACE.md` on `main`.

Who does what:

| Part | Where | What it does |
|---|---|---|
| The organism | `kit/faraday-organisms/src/session_pane.rs` | the model types (`SessionPaneModel`, `Group`, `SessionRow`, `ScanModel`, `PickGroup`, `PickRow`) and every drawing of them: the card (`draw`, `draw_in`, `height`), the card over a stacked page (`draw_stacked`, which the build removes with the stack), the page's mode (`draw_page`, `page_content_h`), the scan (`scan_block`), a list of rows (`list_rows`, `rows_h`) and the pick (`draw_pick`) |
| The fill | the session owner, `app/owners/faraday-session/src/present.rs` | the groups from what the session holds (03 §7.1: the key store, the wallets, what waits, the Inbox and Outbox) |
| The frame's additions | the frame (06 §4.4), from `View::session` and the composite's own state | what another owner or the composite holds: the flows in progress, the jobs of a spend or a write, the vaults' marks, the scan |
| The places | the pane container (`Left::Session` of `Panes`, `kit/faraday-templates/src/panes.rs`), the menu-page template (the compact mode's box on the one-column layouts, §3), the step-flow template (the pick, `kit/faraday-templates/src/flow.rs`) | where the pane stands on each page (`docs/HUB-LAYOUT.md`) |
| The presses | `faraday_session::Press` (`Key`, `Wallet`, `Files`, `AddKey`, `Backups`) | the session answers none; each is an opening the root routes to the feature that owns what the row names (01, "areas exchange only messages") |

## 1. The rows as data

The rows are a model, worked out by `present` and never while drawing (04 §2, V9): a
`SessionPaneModel` holds text, icons and presses, no coordinate, and its rows are the same at
every window size but for what `present` chooses by the size class (V10). The runtime's memo of a
`present` (04 §6) stands for `main`'s rule that the rows are built once; there is no separate
cache of rows. A row (`SessionRow`) has a leading icon, a headline, a second line that wraps
(`wrap`), a small text at its end (`trailing`, a vault's mark; `accent` draws it as an action),
what a press does, whether it is the row whose details stand open (`selected`), and, for a kind
with one obvious next step, one button.

Three groups (`Group`) stand under small headings (Title Small), in this order, Keys first and
Waiting last as the band across the card's foot (`Group::band`: a hairline over it, outside the
part that scrolls, at most `SESSION_BAND_SHARE`, a third, of the pane where the pane does not
stand whole, never less than its label and one row, its rows in columns on a wide card,
scrolling within itself under its own anchor, `band_scroll`); a group with no rows is not drawn:

1. **Keys.** Every key the session holds, no cap: its fingerprint, then its name where it differs
   from the fingerprint, its passphrase mark, and the wallet that uses it ("Used by {wallet}",
   else "No wallet uses it"). A press opens the key: on Tools, Check, Wallets and the wide Home in
   the page's second pane (§2, row details). There is no All keys row and no Make a wallet button.
2. **Wallets.** Every loaded wallet, a wallet that needs something with the warning icon and
   colour (the organism draws a row whose icon is `Icon::Warning` in the warning role) and its
   need as the line; Backups last, while something is not backed up. A wallet that needs a key
   carries Add a key (§2); the Wallets page's tile rows carry none, the tile keeping its one at
   the foot (owner, 2026-11-25).
3. **Waiting** (the band). The jobs of `docs/HOME.md` §2 on `main`, each one row, always, with keys
   and wallets loaded too: the spend under way, a backup not finished, one row for each PSBT the
   session holds that waits to be signed (fewest signatures first), an import put off, the last
   write ("Written to {stick}"), one row for each locked vault file with Unlock, a vault changed
   since it was written, a stick waiting. Then each flow in progress not already one of them, with
   Resume, and the files to write. The session owner fills the rows of what the session holds
   (a held key's backup, the PSBTs, the files); the frame adds the rest (06 §4.4).

   Built: the frame asks each owner for its fact once (`faraday_device::State::jobs`: the spend
   under way, the import put off, the last write, the locked vault files, the vault changed
   since it was written, the stick waiting, the flows that can be resumed, each held file's first
   offer) and hands the whole to Home's lead and to the pane (`present_with`, `Jobs`). Home's lead
   is the first of them in `main`'s order, the last write and the locked vault file only while
   nothing is loaded, and a job whose flow has a row in the compact box gives way to the next. A
   job's press is a `SessionPress` (Carry on, Unlock, Open, Write, Resume), routed by the
   composite; Unlock waits while a stick is in, as Add a key does. The flows in progress are rows
   of the band after the jobs on Home, Wallets, Vaults and every page's own mode; on Tools and
   Check alone they are a group of their own, In progress, after the others (`SessionPaneModel::
   in_mode`). A flow is left out of the band where a job is that flow (a spend under way or a PSBT
   waiting is Spend's, a key's backup not finished is Make a new wallet's or a wallet's own); the
   compact box lists every flow. A vault is changed since it was written by `main`'s one rule
   (`faraday_kernel::vaults::currency`, from the hashes taken when the files came in, which the
   Backups list's `Currency` is too): a file the last write wrote is changed when its vault has
   changes or its bytes are not those written; one in the Outbox that no write took was never
   written, which is no job; any other is changed when its open vault has changes.

   Tools and Check carry a fourth group, Files (`Kind::Files`; `SessionPaneModel::with_files`),
   after Wallets on Tools and first on Check: the files held that a tool takes, in `main`'s
   `file_rows` order (a transaction first, then a wallet or setup file, then the rest; a PSBT is a
   Waiting row and a vault file is a vault's, so neither is listed), each with the first offer of
   the file's menu as its button (`faraday_files_area::row_button`, held in `Jobs::buttons`).

**Keys' mode** (Explore, a supporting role): the Keys group alone, the keys the page acts on, the key it works on marked; a press on a row is the page's own (`ExplorePress::Row`). On one column the same rows stand over the page's card, only where there is more than one.

**Files' mode** (F350, F290 amended): the session pane's form on Files, the page's left pane at the place and width every page has it: the content of F290's In Faraday card, which holds everything Faraday holds (the Inbox summary, a row per open vault that opens it in Vaults, the settings, the Outbox groups, the Inbox rows, the last write's receipt, and at its foot Write N files while a stick is in), in a supporting role: the session pane container draws it, not the page. Built: Files declares `Left::Session(Mode::Files)`, the container stands the pane (its surface, its heading In Faraday, This session while the boot import's list stands in On the stick's place, its scroll and its place reported as the session pane's, so it glides with the pane of every other page) and the menu page template draws the page's declared sections in it: the Found panel (F290's Inbox summary: `main`'s `inbox_panel`, which `main` folded to one row when long; the pane scrolls, so it is not folded), a row for each open vault (its name, "Open" and a Not sealed tag while it holds changes a seal would write; pressed, the vault's contents in Vaults, by the file it was opened from, in either list; no press where that file has left both lists), the settings row (the settings file's name, Settings, Public; only while a choice differs from what the boot stick holds, which the settings owner works out and the view lends, drawn here only with no stick in and with no press: with a stick in the visit's In Faraday card draws it, with its tick, and Write writes it, `docs/spec/09-manifest.md` `faraday-stick-visit`), the Outbox groups with Write N files and the Inbox rows with their ticks and ⋮ and the last write's receipt (the stick visit's In Faraday card) with a stick in, else the Outbox and Inbox lists; the session's groups are not in it, and Files holds no session-pane fill. The Found panel leads, in `main`'s order, except on the small panel with a stick in, where it follows the files (`main`'s fix that the summary sat ahead of the file rows). A row's press and where it lands are the row's as before (a file's ⋮ opens its menu). The stick's files are the menu pane's On {stick}. On one column the two stay primary tabs, In Faraday · On {stick}.

**Wallets' mode** (wide layout): two groups, Keys, then Waiting as the band (a waiting PSBT with
Sign, the wallet files held, the flows in progress); the wallets are the page's tile, so the pane
has no Wallets group, and a key in no wallet stands in its Keys group. On `next` the page declares its mode
(`Left::Session(Mode)`: Home, a page's, Wallets', Vaults' or Files'), the frame's fill keeps that mode's
groups and rows (`SessionPaneModel::in_mode`: a row only Home shows carries `home`, a group its
`kind`), and the organism draws every mode alike.

A row with a button stands so: the button under the row's lines at the text's start, as the
PSBT's Sign does, its own press (`list_rows` registers the button's press and, where the row has
`open`, the rest of the row's). Where the page has the pane's details (Tools, Check, Wallets on a
window that is not compact, Home on the wide layout; Files has none, a file's ⋮ there opening its menu,
`docs/WORKSPACE.md` §7 point 1 on `main`) a held file's row, a PSBT's included, opens its details
on a press anywhere else of the row and ends in the chevron too (`SessionRow::open`); a flow in
progress's row has none of its own press. On the phone and the Pi the button is the row's only
press. Every lead's button stands so (Carry on, Finish, Unlock, Write, Open, Sign), in the Waiting
group, one column, never across the card.

A button the gate refuses is drawn from the one gate (04 V11): its `Offered` says whether it is
dimmed and what a press on it answers; the organism takes no enabled flag of its own.

**Just scanned, Just added** (F356, F357 points 1 and 4). After anything comes into the session
and the person lands (a scan, Add a key, New key, a vault's keys loaded, a stick's import, Load from
Files, Restore, Create, a Transfer), the row of what came (a key, a wallet, a PSBT waiting, a file
Faraday holds) is marked: `SessionRow::scanned`, distinct from `selected`, filled by the session
owner's `present` from the rows the landing names (fingerprints or ids, never what was read) and
drawn by the organism alone: the row's container in tertiary container (`Role::TertiaryContainer`,
its text on-tertiary-container) where `selected` draws secondary container, and the trailing text
"Just scanned" after a scan, "Just added" after any other way (Label Medium). Checked against
Material 3's Lists (the selected list item) and Color roles (tertiary, for an element given
heightened attention). One landing's rows at a time (a vault's or a stick's several together); the
pane scrolls so the first stands whole; it shows in the pane wherever the landing page stands it
(Home in every layout it draws the session's rows, Tools, Check, Wallets, Vaults' list). After a finished flow or a scan that page is Home (F358). It goes
at a press on a marked row (whose details then stand open, `selected`), at any change of page, at
the next landing and at a lock, so the page shows it once. Where no pane is drawn, the landing's
toast says what came.

Built for Home's Scan (F356): `SessionRow::scanned` carries the number of the landing that named the
row; the session owner's `present_with` fills it, from the landing the frame hands it
(`faraday_kernel::session::Landing`, a key's fingerprint, a wallet's or a held file's handle), on
the Keys, Wallets and Waiting rows and on the compact box's wallet and key rows, with the trailing
text "Just scanned"; the organism draws it (`list_rows`: tertiary container and its content roles,
Label Medium for the text) and asks the runtime to bring the row into view of the pane once for
each landing number (`Ui::bring`, with no press focused). The landing is the device composite's
(`faraday_device::State::landed`): it stands once Home is shown, goes at any press of a session
row, a change of page, the next Home's Scan and a lock, and is never what was read.

**Built:** the session owner fills Keys, Wallets with the needs the session holds (a PSBT waiting
for the wallet, a key of it held for its backup) and the wallet's shape otherwise, a wallet's "Signatures {n} of {m}" while its spend is under way (the frame hands the owner the spend, `present_with`), Backups last
while a key is held for its backup (its press opens the backups list), Add a key on a wallet's
row while too few of its keys are here (a button of its own, dimmed from the one gate while keys
cannot be loaded, the rest of the row opening the wallet, and on the phone and the Pi the
button the row's only press), and Waiting with a held key's backup, one row for each PSBT the Inbox holds (fewest signatures first,
Sign opening it in Spend), one row for each file waiting for the stick (Home's band only) and a
count of the other files the Inbox holds; Vaults' list fills the vault marks and the Save of a key and of a wallet (§2).

**Open:** An import put off with a locked vault it brought has no row of its own on `next`: the passphrase sheet of the boot import stays over any page, so there is no put-off state of it, and the vault's own Unlock row stands once the sheet is left. A file waiting for the stick has no button (its first share entry, Show as QR, is not routed).

## 2. Home's card

On the wide layout the card is the session pane itself, in the place it has on every page (F350,
`docs/HUB-LAYOUT.md`): at the left, `SESSION_PANE` (400 dp) wide and from 1600 dp of window
`SESSION_PANE_XL` (480 dp), from under the top bar to `MARGIN_WIDE` above the window's foot, resting at
level 1 (`ELEVATION_SHEET`) on surface-container-low, with a thin outline at High contrast (F331 on
`main`, everything raised rests at one level). Its heading is "This session" (Title Medium on the wide layout, like every page's pane, at the same top line, F350; Title Large,
`HOME_CARD_HEAD`, on the one-column layouts). The groups stand in one column; each group stands whole, its rows at one top
line and one padding, as on every page. On the one-column layouts the card is as wide as the page
and the groups stand in as many columns as fit of at least `SESSION_COL_MIN` (336 dp), `SPACER`
(24 dp) apart, the next group into the shortest column, `HOME_CARD_GAP` under the top bar's row (none where the search stands in the bar, `in_bar`),
as tall as its groups (`height` reads it without drawing). Where the window is too short, or the content
longer than the pane, the card's own box scrolls (`SessionPaneModel::scroll`; the heading and the top
bar stay, the pane's edges stay still) and no row is dropped.

Nothing loaded: the card stands at its place with what is real of Waiting, and with none of it
the one line "Nothing loaded" (`SessionPaneModel::none`), centred in the pane, the one thing in it that is. It has no Make or Restore row (F323 on
`main`, Home's card shows everything in the session).

On the wide layout Home is this pane and a menu pane at its right (F350 point 10), which holds the four first actions
(New wallet, Restore, Spend and Tips, `docs/HOME.md` §5) and, while one is open, a row's details (§2, below); the top bar keeps the search and drops the three first actions.

**Built:** Home declares a pair (`Left::Session(Mode::Home)` with `Tile::Fill`): the pane holds Home's
rows and the menu pane beside it the four first actions (`MenuPageModel::with_first_actions`), with no lead,
wallet tiles or first-run tiles; `draw_in` has no caller.

### The pane on Tools and Check

On the wide layout Tools and Check are placed by the pane container (`docs/HUB-LAYOUT.md`).
The pane is the page's own mode
(`session_pane::draw_page`), at the one place every page has it (F350): "This session" in Title Medium, then each group's small heading and
its rows in one column, in `docs/WORKSPACE.md` §2's order on `main` for Tools and Check, Waiting the
band at the foot (the lead with its button, the waiting PSBTs, an import put off and the locked
vault files; not backups, files to write, the last write or open vaults) and In progress (each
flow in progress that is not the band's lead) a group of its own after the others, Files (the files
held that a tool takes, §1) after Wallets on Tools and first on Check, scrolling
within (`SessionPaneModel::scroll`) where the page's height cuts it. `page_content_h` gives the
height the pane needs, which is never the pane's height: the pane is the window's.

Vaults' mode is Keys, then Wallets, with Waiting at the foot (a waiting PSBT with Sign, flows in
progress); its rows keep the pane's presses (a key's opens its details, a wallet's its page, as on Home) and carry the vault's
marks while exactly one vault is open: "In a vault", "Words in a vault" (a key whose words the
vault holds without its passphrase, or with one it does not have) or "Not saved" at the row's end
(`trailing`), and Save under a row not saved (the row's own press then moves to the row's
chevron, `open`) when that vault can be written and can hold the key: one with words or seed
bytes, so a key of a master xprv alone has no Save. What the vault holds is read in the vaults owner's update
whenever the vault or the session changed (`faraday_vault_list::Marks`, through `faraday-keys`'
`key_record_holds`) and never while drawing; the list gives the marks by each row's press and the
pane sets them (`SessionPaneModel::marking`). Save is the list's `SaveKey`, which the vaults owner
answers with the session key's record put through every check of a put (`put_staged`); a wallet's
is the list's `SaveWallet`, answered with a wallet record of the session wallet's descriptor
(a silent payments wallet's record) and name, written once (a vault that holds the wallet in any
key order is not written again) and without the person's key ticks, which stay the wallet page's;
a silent payments record a loaded key contradicts (`faraday_kernel::shared::silent::record_check`) is not written.
A put refused (no room, memory short, the vault sealing at a lock or not writable) or a record
refused writes nothing and is said in the frame's note (`Effects::note`): the owner's answer to
work the gate let through is a note, not a refused press (04 §10). Open vaults, files to write and Backups are
not in it, and no row of it is also in the tile.

A file row of the page's own mode carries the row button of `docs/WORKSPACE.md` §2's table on
`main`: the first entry of the file's shared list, the button being the row's press as above.
`present` works the buttons out for every file held from the Inbox's and the spend's kept answers;
the memo of a `present` (04 §6) takes the place of `main`'s drawing memo (`View::inbox_buttons`),
so a lock, a load or a change of the files shows in the next frame. A file whose kind has no
button keeps its row, which opens Files. A split sheet's button says Restore (the list's entry
says how many sheets), and a PSBT keeps the rows of Waiting.

A wallet's row on Home, Tools and Check carries Add a key while too few of its keys are here to
sign, but for a silent payments wallet's. With one key slot empty the button is Add a key for that
slot: its page names the slot's key by its fingerprint, takes that key alone, the whole of it at
its path, and refuses any other, another of the same wallet's included; with several, Add a key, which takes any of them. The slot is worked out at
the press, from the session as it is then. The key that loads, or Back, brings the person back to
the page the button was pressed on, and what was asked for is forgotten then, when the person leaves Add a key for any other page (coming back to it, it takes any key), at a lock, and once the wallet is put away or the key has come another way. It is dimmed
while keys cannot be loaded (its `Offered`, 04 V11). A press on the rest of the row opens the
wallet. Vaults' wallet rows have Save instead, and the cards of the phone and the Pi keep one press
a row.

A key's, a held file's or a PSBT's row opens its details in the page's second pane, which offer
everything Faraday can do with that thing, the one list of it (F357 point 5): for a key, Explore,
Child seeds and passwords, Convert a seed, Vanity address, Krux code, Silent payments, Lightning
node key, Sign a message, Make a wallet with it, Back up this key (`docs/WALLETS.md` §13), Add to a
vault, Scan my copy, its xpub as a QR and as a file, and an Electrum key's Load its Electrum wallet; for a PSBT, Sign and Decode; for a
held file, what `docs/SCANNING.md` §4.2's way over gives its kind (Decode it, Make a wallet with
it, Restore from its paperkey, Restore the wallet, Check the signature, Save as a note, Show as QR,
Write to a stick). Laid out as Tools (F358 point 5): the Tools and Check catalog's own sections,
rows and order, holding only the tools that take this kind of thing and apply to this one, nothing
dimmed for not applying; above them one filled button, the one next step for the thing as it
stands (Make a wallet with this key, Back up, Sign), or none; its facts at the foot. The list is
worked out from each tool's own statement of what it takes, the statement that also fills that
tool's pick when the flow is begun from the other side, and one component draws it. Backing out
of a flow begun from the details returns to them with the thing still picked; finishing it goes
Home (F358). Tools, Check and a flow's Key card offer a thing's tools from the same list. The row
details
organism (`kit/faraday-organisms/src/row_details.rs`, offers first, then facts), which the session
pane draws from the session's own state and the pane container places in the tile's place; the page
gives nothing for them (spec 04 §12.6), the open row
`selected` in the secondary container. On Home, Tools, Check and Wallets a key's row opens its
details: the tools it offers, then its fingerprint (mono) and its row's line. Each offer opens its
tool with the key picked, as a press on the key's row in that tool would pick it. A press on
another key's row swaps the details in place, a second press on the open row closes them, and
Back closes them before it leaves the page. Which row is open is the frame's, kept with the page
it was opened on (`DeviceApp::open_row`): the details stand only while that page is shown, and a
lock drops them with the rest. A wallet's row opens the wallet's page. Settings shows the pane
(its mode is the page's, F350 point 2) and opens no details.

**Open:** the details still reach the pane container through the page's model, not the session
pane's: `MenuPageModel::with_details` and `fill_details`
(`kit/faraday-templates/src/menu_page.rs:290`, `:321`) and `Parts::details`, filled by the frame
through a `fill_details` on Home's (wide), Tools', Check's, Wallets' and Vaults' list's models.

**Built:** a key's details (`faraday_session::details`) offer, in `main`'s order (`key_offers`, `screens/row_details.rs:59`): Explore, Child seeds, Convert a seed, Krux code (a key whose words can make one), Vanity address, Silent payments (not while the key waits for its backup), Lightning node key (a key with words), Sign a message (a key a loaded single-key wallet uses), Make a wallet from this key, Start a multisig with it (2 of 2, the key in the first slot), Restore with it, Add to vault (one vault open and writable, the key one a vault keeps and its words not in it: the vault list's own Save, with every check Save makes, asked through `Top::VaultSave`), Scan my copy (a key with words: the camera reads a SeedQR, compared with the key's words by `faraday_copy_check::scanned`, the one comparison Back up's copy item answers by, and the device tells that it matches or which word differs; the scan closes after the read, where `main` kept the camera open on a word that differs), Show xpub QR and Xpub file (the account key of the first wallet that is no silent payments wallet and has the key, none where the wallets write different ones, `faraday_kernel::session::account_key`; Public files makes the code or the file with no sheet, a wallet of one key included), then Back up this key (or Continue the backup) and an Electrum key's Load its Electrum wallet, which are `next`'s. Each opens its tool with the key picked (the keys area's `OpenOn`, the wallets area's `silent_key`, `make_from_key`, `multisig_with_key`, `restore_with_key`, the tools area's `lightning_key`, the signing area's `SignOfKey`). A held file's or PSBT's row, and a locked vault file's, opens its details (`main`'s `file_offers`, `vault_offers`): the offers are `faraday_files_area::menu`'s, the one list of Files' menu, each pressed by its place (`SessionPress::FileOffer`), the file's name and kind as facts; the frame hands the menus in `Jobs::menus`. Faraday Demo opens the same details, its frame keeping the open row as the device's.

**Open:** A vault file's facts are its name and whether its vault stands open, not `main`'s `vault_facts` line (state, where, size, what it holds), and a vault's row in the list of vaults (Vaults' own page) opens no details, as that page draws the vault's own actions. F357 point 5 asks for the one list worked out from each tool's own statement of what it takes, in Tools' sections and order with one next-step button; it is not built (the key's offers are a list in `key_details`), and backing out of a flow begun from the details does not return to them.

### The scan in the pane

While the sidebar's Scan runs on a page whose last frame stood the pane, on a wide layout with no
camera to choose between, the pane's place shows the scan (`SessionPaneModel::scan`,
`ScanModel`): "Scan a QR code", the camera's picture (the viewfinder organism) with Paste, the
samples and Cancel (`ScanBody::Camera`), or after a read the card with its ways
(`ScanBody::Read`). Paste is offered only where the scan can paste. The picture is at least
`SCAN_PANE_MIN_H` tall. It is the pane's own mode on Tools, Check, Wallets and Vaults
(`draw_page`), and a card in the place of Home's (`scan_block`). A card taller than the pane is
cut and scrolls within it. The page beside it stays live: a change of page, or any sheet the page
opens, ends the scan and wipes what was read. The idle warning is the one sheet that does not end it: the scan, a read card included, stands under the warning and after its Stay (main's). Scan again
with a stick in is refused by a line (`faraday-scan`'s `refuses`), so no sheet of its own comes
over the card on next. Where the pane is not drawn (a compact window, a page without it, two
cameras) the scan stands in the scan sheet, and it moves there if the window changes so while it
runs.

Whether the pane stood is a laid fact: `main`'s `Camera.pane_seen`, set while drawing, is
`Laid::Room`, a message to the scan feature (04 §7.2), so the scan feature, not the drawing,
decides between the pane and the sheet.

A button on the viewfinder's corner enlarges it over the page, centred, with Put back; Escape puts
it back and a second Escape ends the scan; a read ends it. While it grows and while it stands only
Put back takes a press. It grows from its place and goes back in one movement, at once with Motion
Off (owner, 2026-11-26; written into `docs/WORKSPACE.md` §4 and §6 after `main`'s frozen commit).

**Built:** the frame lays whether the page stood the pane (`FrameModel::room`, `Laid::Room`, the
scan feature's `Press::Room`); the sidebar's Scan (`ScanFor::Home`) begun where it did, with no
more than one camera, stands in the pane's place (`Model::in_pane`, drawn as `draw_scan` under
`PANE_SCAN`, without a sheet's scrim or layer), Escape, Back and Cancel end it, and a change of
the page shown ends it. A sheet or menu that comes over the page ends it too: the scan is drawn after the frame's sheets, finds one drawn (`Ui::sheets_drawn`, which a lifted `Ui` carries from its parent) and lays `Press::Covered` instead of drawing; the menu that raised it stays, since the fact reaches the update as a laid fact (`Press::is_laid`), which puts no menu away. Where only the idle warning stands (`FrameModel::warning`, set by the device's frame to the power feature's `Which::IdleWarn`) the scan is drawn before it, so the warning frosts it and takes its presses, and lays `Room(true)`: the camera goes on, a read card stays, and a lock the warning runs out into wipes it like any lock.

**Open:** Where a page stacks This session's strip above its tile (`main`'s narrow Tools and Check: `stacked_card` and `stacked_scan`, `screens/session_pane/mod.rs:38`, `:54`, the strip giving its place to the Scan box), `next` draws no strip, so the scan stands in the sheet there. The button on the pane's picture takes the picture over the window as the scan sheet's full-screen dialog (`docs/QR.md` §8 item 4, `Press::Enlarge`), which draws as the sheet and ends the scan's stand in the pane; the pane's own popout, which grows from the pane's place, is not built, and no motion that grows a frame to the centre exists yet (`main` has no enlarged viewfinder; the spec asks for it).

### Where it stands, for the change of page

The pane's place is one rectangle, the same on every page and in a flow (F350, `docs/HUB-LAYOUT.md`
§3): the pane container reports it with `Ui::session_pane_at` under the one anchor no page owns
(`motion::PANE_MENU`, 04 §8.1), and the step-flow template's Your choices stands in it. A
change of page, into a flow or out of one, and a lock do not move the pane: what it holds fades
(`docs/MOTION.md` §3.5) and nothing glides, where `main` glided it between any two places and
`next`'s first form between a flow's place and a page's (`motion::pane_glide`,
`Canvas::blend_shifted`, which the build removes). A page without the pane (one column), a flow
with no pair and a measuring draw have none. A frame drawn while a secret was typed or shown is
kept as the fade's source like any other (F350 point 13, 04 V19), and emptied when the fade ends.
Where Guide's pane comes beside the menu pane the session pane stands still; only the menu pane's
edge moves (`Ui::glide_rect`, keyed under the page).

## 3. The phone and the Pi

On the small panel and the phone-size window the pane is one tinted box of rows, `docs/HOME.md`
§4 on `main` (`main`'s `compact_rows`): the organism's compact mode (`SessionPaneModel::compact`,
`draw_compact`), not a template's and not Home's. The organism draws it: what needs the person
(the files line while the Outbox holds files, each wallet that needs something with its need as
its line, Backups with "{n} not backed up" while a key waits for its backup), the keys no wallet
uses each with a Make a wallet button that opens Make a new wallet with that key, and All keys
with the count at its end (up to `HOME_BOX_KEYS` key rows and as many as the room holds),
scrolling within itself where it takes the room. Rows are one line and one press each. The box
holds no lead: the lead is Home's, one row the menu-page template places under the box (04 §12.6).
The session owner fills it, on a compact window, from the same state as the card; All keys opens
Wallets, where the keys are listed (no Explore page is a destination on this build). The
menu-page template places it where the page's panes say `Left::Session(Mode::Home)`: under the
head on the Pi and above the search row on the phone; Home declares nothing else about it.

**Built:** the box's first rows are the flows in progress, each with its name, "in progress" and Resume as its one press (§1), a backup left on its own named by whose it is ("Backup of Savings", "GPG key"); the jobs are Home's lead (§1).

**Open:** a flow in progress's second line is not `main`'s open step: `next` has no names for the steps.

## 4. The pick

A flow's pick (`docs/WORKSPACE.md` §2 on `main`, "The pick") is the list of loaded items inside the flow's Your choices (F351), drawn by
`session_pane::draw_pick` from `PickGroup`s of `PickRow`s. A flow declares what a step takes and
never builds a row: the question, which kinds it takes (keys, wallets, files), for each item the
fill hands it what it takes or nothing (nothing: the item is not listed), the words a group with
nothing in it shows in its rows' place (`PickDecl::none`, else the group is left out), and its ways in
(`main`'s `Decl` and `Take`, carried with its rule `pick-own-rows`). The declaration is
`ShowFlow::pick`, a `PickDecl` of `PickTake`s; the presentation kernel's fill builds the pick's
groups from it and `View::session` and gives them to the step-flow template
(`FlowModel::with_pick`), so Your choices lists the items, never the flow. The types and what holds
each rule are 04 §12.6.10 (Rule V32).

The groups are Keys, Wallets, Files, then the ways in ("Other ways in" while anything is listed,
"Ways in" when nothing is); in a pick of a flow begun from Check the order is Check's: Files,
Keys, Wallets, then the ways in. The declaration has no order field, so no flow sets or changes
it. A key row's head is its fingerprint, a wallet's its name, a file's its name, and a key row's
line is the one the pane gives a key (name, passphrase mark, codex32 mark, the wallet that uses
it), unless the take gives the flow's own line; an empty group is left out. A key with several
rows is several takes for one item, each with its own head naming the row and the key and the
pane's key line as its line: Lightning's two nodes of one key ("LDK node · {key}", "Core
Lightning node · {key}"), where the pick refuses both rows of a key with no BIP-39 words
and Core Lightning's row of words not in English. A key of a kind the session holds outside its
keys (the aezeed Convert reads) stands last among the keys. The ways in are the ways-in part's
model for the opener the step names, drawn by the ways-in organism under the group's heading; no
way-in row is built by hand.

The row is the Material single-choice list row (`PickKind::Pick`), a radio in the icon's place,
the chosen one in the secondary container. A pick that takes several has a checkbox
(`PickKind::Tick`; Restore's share files); one that opens an item has the chevron and chooses
nothing (`PickKind::Opens`; Spend from a backup's wallets); a take both opens and several is drawn
as opens. Every row wraps its head and line. A row the pick refuses is `Offered::No`: dimmed, its
reason as its line, no press by pointer or keyboard. A press the gate refuses (03 A10) is
`Refused` and is answered with its note (04 V11).

Where the flow's pair stands, the pick is part of Your choices at the left (F351): its groups stand
below the rows of the choices already made, the pane scrolling within itself where the list is long,
and the step on the right asks the same question's other answers and keeps the step's way on. Your
choices is never replaced by the pick; once the choice is made the list goes and the answer is a
row like any other. On a window too narrow for the pair the step-flow template draws the same groups in the
step's card, from the same model. In neither case does the flow draw them: no flow keeps buttons
or rows of its own for what the pick lists (on `main` Make a new wallet, Sign a message, KEF, My
seed, Explore and Lightning did on narrow cards). Restore and Spend from a backup drew these rows
in their own pages on `main`; on `next` they declare a pick as every flow does.

**Open:** the pick standing inside Your choices under the choices made (F351) is built, and so are the declarations of Lightning, Child keys, Convert (the aezeed and the set it reads through `PickDecl::apart`), Vanity, Silent payments, Krux codes, Sign a message, Make a new wallet, Restore, Spend from a backup, Decode, Spend and Check a multisig setup. Not built: the flows `lint-layers` K8 rule d still counts (`tools/lint-layers-k8.json`, 8 hits) build rows of held files in their own `present`: Spend from a backup's file steps (`faraday-spend-backup`, `present.rs:457`, `:641`, `:891`), Calculators' codes (`faraday-calculators`, `present.rs:322`), Read a Bitcoin Core wallet (`faraday-core-import`, `present.rs:79`) and Check an OpenTimestamps proof (`faraday-ots-check`, `present.rs:142`; `main`'s `docs/WORKSPACE.md` §2 lists held files of the kind as these flows' pick); Explore lists the session's keys in the pane as its Keys' mode (§1) and not as a pick. A pick of a flow begun from Check stands in the pane's order, not Check's (Files first, `main`'s `page_mode.rs:186-188`): the declaration has no order and the fill learns nothing of where a flow was begun. The ways-in part has openers for key forms and, for Check a multisig setup, a Scan of a wallet's setup (`MULTISIG_SETUP`); it has none for the other file steps. `lint-layers` K8 rule d counts a call followed at once by `.iter()`, `.all()` or `.into_iter()` (or after `in`) of `keys()` or `wallets()` alone, so a local binding, `key_ids()` and `inbox()` go uncounted (01 K8).
ask for a key, a wallet or a file still build their own rows from the session in their `present`:
Make a new wallet (`faraday-create`), Convert (`faraday-convert`), Spend from a backup
(`faraday-spend-backup`), BIP-85 (`faraday-bip85`), Vanity (`faraday-vanity`), Silent payments
(`faraday-silent`) and Sign a message (`faraday-messages`). The declaration has no `apart` (the aezeed Convert reads), and a pick of a flow
begun from Check stands in the pane's order, not Check's: the fill learns nothing of where a flow
was begun. The ways-in part has openers for key forms only, none for a pick's wallets or files.
`lint-layers` K8 rule d counts a call followed at once by `.iter()`, `.all()` or `.into_iter()`
(or after `in`) of `keys()` or `wallets()` alone, so a local binding, `key_ids()` and `inbox()`
go uncounted (01 K8).
