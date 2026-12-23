# The composition roots: the device app, Faraday Demo and the Starter

**Kind:** Spec
**Open:** in the Starter's product, the navigation rail and bar, the ⋮ menu and the close button of its top app bar, its Demo held under its bar, and its own sheets (Uninstall; Restart, Let through, the guide's reading sheet and the Cryptography sheet are built); and what this section's own **Open:** lines name. The three products' roots are built; the Starter's product is built for its state, its frame's keys, facts and close, its mode and its Demo opened and closed as its lock scope.

This section fixes the three products and the tour root: for each, the root binary, the product
crate that holds its model, the features and composites it holds (every inventory feature is
placed in §3), its adapters, its pages and navigation, how each port fact that is not in `Facts`
becomes a feature's message, and what it carries that the others do not. Faraday Demo and the
Starter are their own composition roots, and the Starter does not depend on Faraday Demo: the
Starter's model holds a Faraday Demo of its own as its lock scope, beside the Starter's own
composite. The section ends with what a root may and may not do, each rule with what holds it. It
answers the questions sections 02 and 03 left for it and three of section 07's. It is written for
whoever writes a root, a product crate or the device composite, and for whoever writes the
runtime or the manifest. Rules continue section 01's numbering for adapters and roots: S5 onward.

## 1. A product is a root binary and a product crate

**Decision: each product's model is a library, its product crate, which implements the runtime's
`Root` (section 05, §1); its root is a binary that holds only the command line, the adapters and
the loop of section 02, §1.**

| Product | Root binary (`layer = "root"`) | Product crate (`layer = "app"`, `role = "product"`) | On `main` |
|---|---|---|---|
| The device app | the stick root | the device product: the owners, the device app (its frame and the device composite) | `shells/stick`, `faraday-core` built with no feature |
| Faraday Demo | the Demo root | the Demo product: the owners, the online app (its frame and the online composite) | `shells/demo`, `faraday-host`, `faraday-core` with `demo` |
| The Starter | the Starter root | the Starter product: the settings owner and the Starter's composite outside the lock scope; the session, the vaults and the online app inside it | `shells/starter`, `faraday-starter` |
| Tour root (`ships = false`) | the tour root | none of its own: it builds the three product crates' models | `shells/snapshot`, `faraday-starter`'s `snap` example |

A product crate may depend on the runtime; only roots and tools depend on a product crate.
Reason: the tour root, the leak crate and each product's journey tests build the same models as
the products do without an edge from one root to another (S3), and the binary is left with
nothing but I/O. Turned down: the model written inside each root binary, which the tour root
could only copy.

Two library composites sit below the product crates:

- **The device composite** holds every feature of the device app that is not a shared owner
  (§3.1). It is the same crate in all three products. It has no build options: what differs by
  product reaches it only through `View` (`mode`, `facts.abilities`).
- **The online composite** holds the device composite, the Demo's strip (with the samples
  loader) and Transfer. With the frame it is the online app, which Faraday Demo's product and the
  Starter's product both hold as their `Root::App`. It routes between its three children once: a
  roll on the strip to New key or a vault's dice, the codex32 sample to the key form, a sample
  loaded to the session, a scan of Transfer's Receive.

**Decision: the Starter's Faraday Demo is the online app, a library Faraday Demo's and the
Starter's products both hold.** Reason: the routing between the strip, Transfer and the device's
features is written and tested once. Turned down: the Starter's composite holding the device
composite and the strip as two children of its own, which writes that routing twice. The Starter
depends on no crate of Faraday Demo's product or root, and nothing depends on a root (S7).

## 2. What a root gives the runtime

Each product crate implements `Root`, the one trait of the runtime crate (section 05, §1). The
runtime holds the three owners and the app as top states, and in the Starter the Starter's
composite as a fifth; every top state's `Out` is the kernel's `Top`. A message reaches the top
state its `Addr` variant names (`Settings`, `Session`, `Vaults`, `App`, `Outside`). The product
crate's part is its associated types and the functions that map presses, input, facts and the
window's close to an `Addr`, and its frame (`Root::frame`, present then draw over `Tops`).

| | The device app | Faraday Demo | The Starter |
|---|---|---|---|
| `Settings` | the settings owner | the settings owner | the settings owner, outside the lock scope |
| `Session` | the session owner | the session owner | the session owner, inside the scope |
| `Vaults` | the vault composite | the vault composite | the vault composite, inside the scope |
| `App` | the device app: the frame over the device composite | the online app: the frame over the online composite | the online app, inside the scope |
| `Outside` | `Nothing` | `Nothing` | the Starter's composite, with its own frame |
| `Press` | §4.2 | §4.2 | §4.2 |
| `Options` | none (`NoOptions`, 09 §4.6) | `--text`, `--transfer` | `--uninstall`, `--image` |

The product value carries its `Options`; the root binary builds it from the command line and
gives it to `Runtime::new`. `Root::mode` gives the mode a scope starts in (S9).

### 2.1 How a root ends

A feature never orders an exit. It sends its ending up as its `Out` (the power feature's Lock,
Quit, Power off and Restart), and each composite on the way lifts it into the top state's
`Top`, which the runtime handles (section 05, §1.1):

| `Top` | The device app | Faraday Demo | The Starter (from inside the scope) |
|---|---|---|---|
| `Lock(Lock { seal, idle })` | the lock order (05 §7.2), `Ask::Keep`, `Order::Exit(Exit::Lock)`: the process ends | the lock order; the carry stays in the runtime's hand; `Order::Exit(Exit::Reset(generation))`; the scope built again | the same as Faraday Demo, over the scope |
| `End(PowerOff)` | the end order (05 §7.7), no seal; power off | never | never |
| `End(RestartComputer)` | the end order, no seal; the computer restarts | never | never |
| `End(Quit)` | never | the end order, no seal; the window closes | the scope closed: the end order over the scope, no seal, then `Order::Exit(Exit::Reset(generation))` in place of the end's exit |
| `Open` | never | never | sent by the Starter's composite after `SystemAsk::PrepareDemoSticks` answered `Ok`: the scope built |

The window's close (`CloseAsked`) in the Starter is the Starter's own end (`End(Quit)` from the
Starter's composite, outside the scope), which ends the process; while Faraday Demo is shown it
is the Demo's Power sheet, whose Quit closes the scope and shows the Starter's Home (F126).

The device root learns the end from the stick adapter: once it has carried an `Order::Exit` (or
the panic chord was held), `Stick::ended()` is `Some(status)` and the root's process exits with
it. The status is the one init reads: 0 for `Exit::End` and the panic chord (power off), 75 for
`Exit::Lock` (a fresh process), 76 for `Exit::RestartComputer`. `Exit::Reset` does not end the
process. A frame handed to `Stick::present` after the end is not drawn.

**Decision: only the runtime orders `Exit`, on a top state's `Top`.** Reason: a lock and an end
must pass through the runtime's order (the hide, the seal at a lock, `at_lock`), and a `Top`
from inside the scope is told apart from one from the Starter's composite by the `Addr` it came
from. Turned down: an adapter deciding whether an end closes the Demo or the Starter (section 02,
§4.9 and §10), which puts an app decision in an adapter. A close of the Starter's Demo seals
nothing, as an end seals nothing: the person is asked first where something would be lost.

### 2.2 The lock scope

The lock scope is the part of the model a lock drops and builds again.

- The device app and Faraday Demo: the whole model (the three owners and the app).
- The Starter: the session, the vaults and the online app. The settings owner and the Starter's
  composite are outside it: the Starter has no lock (inventory `features/starter-app.md`).

At every lock, `carry` is called on the scope's top states and, always, on the settings owner, so
the mode a person picks inside the Starter's Demo is carried into the scope built next. Only the
scope's states are wiped, dropped and built again.

`Start` is the first event of every process, exactly once. A scope built in the same process
(Faraday Demo's lock, the Starter's Demo opened or locked, a failed keep on the device) is started
by the runtime from the facts it keeps and the carry in its hand (section 05, §7.6); `Ask::Keep`
is asked only when the lock ends the process (`Abilities::lock_ends_process`). The generation of
`AskId`, `ChangeId` and `JobId` counts builds of the scope. Whatever the part outside the scope
asks for, changes or starts carries generation 0: it is never stale at a lock and never dropped
by `Exit::Reset`, so a lock in the Starter's Demo leaves a stick being written by the Starter
alone (section 05, R26).

## 3. The features each product holds

### 3.1 The device composite

The device composite is one crate. It holds these children (each a composite or a feature crate;
which features share a crate is section 09's). Its children reach one another only through it
(A6), and the shared owners only through `View` and changes (03 §7).

| Child | Kind | Features (inventory file) | Pages (main's `Screen`) |
|---|---|---|---|
| home | feature | Home and the bar search (`menu-pages.md`) | Home |
| keys | composite | New key and the key-making part (`keygen-flow.md`); Add randomness and the rollers (`randomness.md`); codex32 shares (`codex-shares.md`); Add a key and the ways in (`add-key.md`); Krux codes (`krux-codes.md`); BIP-85 (`child-keys.md`); Convert (`convert.md`); Vanity (`vanity.md`); Secure Boot keys (`secure-boot.md`) | KeyGen, Randomness, Entry, KefTool, Bip85, Convert, Vanity |
| wallets | composite | the Wallets tab and cards (`wallets.md`); Make a new wallet (`create-wallet.md`); Restore (`restore-wallet.md`); seeds to a wallet and Sweep (`seeds.md`); public files (`public-files.md`); a Core wallet (`core-wallet.md`); addresses (`address-check-explore.md`); silent payments (`silent-payments.md`); Back up (`wallet-backup.md`); the backup flow (`backup-flow.md`); Backups (`backups-list.md`); the codex32 item (`codex-backup.md`); the backup board (`backup-board.md`); Spend from a backup (`spend-backup.md`) | WalletsStart, Wallets, Create, Restore, CoreWallet, Explore, CheckAddress, Silent, Backup, BackupFlow, Backups, SpendBackup |
| signing | composite | Spend and its review (`spend-signing.md`); Decode, the nonce and signer checks (`decode.md`); messages (`messages.md`) | Spend, Decode, NonceCheck, SignerCheck, Message, CheckMessage |
| checks | composite | the Check page (`check-page.md`); the seed checks (`seed-checks.md`) | Check, SeedCheck, MultisigCheck |
| tools | composite | the Tools catalog, calculators, Lightning, invoices, OTS (`tools.md`) | Catalog, Tools, Lightning, Invoice, OtsCheck |
| files | composite | Files, the file menu (`files-inbox.md`); the boot import (`boot-import.md`); sticks coming and going (`stick-visit.md`); delete and zeroing (`delete-and-zero.md`) | Files |
| power | feature | Lock, Power, the idle lock and warning, held for backup (`lock.md`) | the Lock, LockAsk, Locked, Power, IdleWarn sheets |
| devices | feature | the device check and held-back inputs (`devices-inputs.md`) | the Devices and NewInput sheets |
| scan | feature | the scan sheet, its read card and the QR view (`scanner-qr.md`), over the scanner part | the Scan and Qr sheets |
| guide | feature | the Guide button and its side pane (`guide.md`) | the Guide sheet |

The guide's routing: the Guide button, a glossary word and a change of page reach the guide as
`Msg::Open(Place)`, `Msg::OpenWord(Place, word)` and `Msg::Follow(Place)`. A `Place` is the page's
section key, its screen name among the How blocks (none where it has none), the build's release
and the window's room (extra-large, compact, held, place free); the parent maps its own page to it,
since a feature never names another feature's pages (A5), and sends a follow only while no other
sheet is over the page. The window's class is the drawing runtime's, so the composite opens the
guide from Home with a room that is not extra-large and the root's follow gives it the real one.
Built: `faraday-guide-sheet` (the state, the messages, the tabs, the contents and Find, the pane's
rules, the sheet and pane models) and the device composite's `Msg::Guide` and Guide sheet; the
pane and the strip drawn through the screen template (`GuideSheet::draw_pane`, `draw_strip`), the ? on the bar (`Press::Open`, which names the window's room and the page's key from `guide_key`, which Home reads as First start while nothing is loaded; the rail's and the sidebar's Guide press the same) and the page's room beside the pane. The root's follows (both products and `faraday-online`: one `guide_place` in the device composite builds the place for the ? and for the follow; `Root::follows` runs in the update path after a change of page, step or window and sends `Msg::Follow` while no other sheet is over the page) and the guide's keys (`guide_keys`: Find's typing, Backspace, Escape and Back, after a sheet's own keys and never over a focused field) are built; the steps' sections come from `guide_part` of a feature's state, which the areas hand up to the composite (Make a new wallet, New key, Spend, the seed and multisig checks, Decode, Check a signer, the nonce check, Sign and Check a message, Check an address, Core wallet, Silent payments, Restore, Child keys, Convert, Vanity, Krux, OTS check, Lightning, Invoice, Spend from a backup, and the backup flow by its kind: wallets, the GPG restore, Secure Boot), `lint-guide`'s `check_part_keys` failing a key no guide page holds; a step with no section of its own (Add a key's Entry, Randomness, Files, the vault pages, Check, Settings, the backup plan, checklist and item pages, the wallets list, the session's present and the code sheet, which has no bar) opens at its page's lead section. The help key (F1, `Key::Help`) opens the guide as the ? does and puts it away again (`GuideHelp`, `faraday_device::frame::help_key`, asked by both products' `input` after `guide_keys` and never over a frame sheet); the runtime's key routing does not see it. A glossary word found in the bar's search opens in the window's real room (the pane, the strip or the sheet that fits it, `word_place`; on no page of its own, so the pane stands at the word until the page on show changes); Home's Guide row opens as the sheet and the root's follow gives it the window's room. The heights of the How blocks are kept in the
motion store (04 V15), so a block out of view is not measured on the next frame at the same width
and text size. Renders stay open until the tours exist.

The shared owners, top states beside the app in each model (03 §7.1):

| Owner | Features (inventory file) | Pages |
|---|---|---|
| session | the keys, wallets and what waits (`wallets.md`, its session part); the Inbox and Outbox (`files-inbox.md`); the session's randomness (`randomness.md`); keys held for their backup (`lock.md`) | none: the session pane draws it |
| vaults | the list and Create (`vault-list-create.md`); Unlock (`vault-unlock.md`); inside (`vault-contents.md`); the seal (`vault-seal.md`); one-time codes (`totp-codes.md`); GPG keys (`gpg-keys.md`) | Vaults, CreateVault, Unlock, VaultContents, Codes |
| settings | Settings, Set the time, the settings file (`settings-time.md`) | Settings, SetTime |

### 3.2 The other features and where the rest of the inventory goes

| Inventory file | Where it goes |
|---|---|
| `transfer.md` | the transfer feature: in the online composite (Faraday Demo and the Starter's Demo) and, a second instance, in the Starter's composite |
| `practice-demo.md` | Practice's refusals: each feature's `refuses` and the key boundary (A32, A33); the strip and the Samples sheet: the strip feature of the online composite, over `faraday-samples` |
| `starter-app.md` | the Starter's composite: home (This computer, the checks, the Demo card), install, appearance (Appearance and About, as changes to the settings owner), templates, the Starter's guide; its frame |
| `starter-make-stick.md` | the make-stick flow of the Starter's composite |
| `starter-start.md` | the start feature of the Starter's composite |
| `secrets.md`, `typing.md` | parts: the passphrase field (A3), the secret checks, the text field and caret |
| `flow-container.md` | the kernel's step-flow runner (A29) and the kit's step-flow template |
| `app-shell.md` | the runtime (the event loop, section 05) and the product crates (the gates, §7) |
| `screen-frame.md`, `small-panel.md` | the app's frame (§4) over the kit's templates |
| `menu-pages.md`, `pane-container.md`, `session-pane.md`, `sheets-parts.md` | the kit's templates and organisms; the session pane is filled by the frame from `View::session` |
| `motion.md`, `drawing-compute.md` | the runtime and the kit (sections 04, 05) |
| `dev-diagnostics.md` | the self-test: `Facts::selftest` and the frame's page switch (§7); the dev reports: the stick adapter and the root's dev flags |
| `stick-shell.md` | the stick root and the stick adapter |
| `storage.md` | the storage adapter, the disk process and the grant helper (section 02, §8) |
| `pointer-touch.md` | the stick adapter (the cursor, touch decoding) and the kit (tooltips, focus) |
| `desktop-shells.md` | the window adapter, the desktop adapter (sticks as folders, the host) and the camera adapters |
| `tours.md`, `tour-runner.md` | the tour root and its fixture adapters (§8) |
| `ui-press.md`, `ui-controls.md`, `ui-text.md`, `ui-sheets.md`, `ui-navigation.md`, `ui-regions.md`, `ui-theme.md`, `ui-guide-text.md`, `keyboard.md`, `draw-base.md`, `tokens.md`, `layout-rules.md` | the kit (section 01, §6) |
| `test-kit.md`, `tooling.md` | tools (section 01, §7.3) |

With §3.1 this places all 82 files of the inventory.

### 3.3 The tools a menu page opens

This answers section 07's question (§5.4 there). The tools Check and Tools both open are one
enum, `Tool`, a handle in the kernel (`handle` module), since two features name it (A1). The
checks and tools composites each send `Out::Go(Tool)` up; the device composite routes each `Tool`
to the feature that holds it with one exhaustive `match`. The Tools catalog's tile list is an
exhaustive `match` over `Tool` in the tools composite's `present`, so a Check row whose `Tool` has
no tile does not compile.

## 4. Models, pages and navigation

### 4.1 The models

The runtime holds the top states (section 05, §1); the product crate writes the app's state and,
in the Starter, the Starter's composite's:

```rust
/// The frame's own state, in each app (and in the Starter's composite): what no child holds and
/// the frame needs to route.
pub struct Frame<P> {
    nav: Nav<P>,                      // kernel (§4.3)
    sheets: Vec<FrameSheet>,          // the frame sheets on show, kept in the order of §4.4
    camera: Option<Holder>,           // the camera's holder, from its feature's Out (§6.2)
}

/// The device app's `App`.
pub struct DeviceApp { device: device::State, frame: Frame<device_app::Page> }
/// Faraday Demo's `App`, and the Starter's inside its lock scope.
pub struct OnlineApp { online: online::State, frame: Frame<online::Page> }
/// The Starter's `Outside`.
pub struct StarterApp { starter: starter::State, frame: Frame<starter::Page> }
```

The Starter's Demo is its lock scope: its session, vaults and `OnlineApp` are top states of the
Starter's model that exist only while the scope is built. Its frame records (its `Nav`, its sheet
stack, its camera holder) are in its `OnlineApp`, so they are dropped and built again with it.

The runtime lends `View` (section 05, §4.1): an owner's own slot is the copy or empty reader of
R13 there. The Starter's composite, outside the scope, is always lent the empty session and
vaults (A19), whether the scope is built or not (section 05, R26): no Starter feature reads the
Demo's keys or Inbox, and none can send them a change.

**Decision: in the Starter, the settings owner sits outside the lock scope, beside the Starter's
composite.** The Starter's Appearance and About pages and the Demo's Settings page change the same
owner. Reason: `View` lends one `settings`, and the Demo takes the Starter's theme and text size
(inventory `features/starter-app.md`); one owner gives one appearance with no copying between
two. Turned down: a settings owner in the scope as well, which the Starter would have to keep in
step by changes at every build of the scope. It follows that in the Starter the settings are kept
by the Starter (`Ask::Settings`, its text size, only while a Starter is installed) and not read
from the Demo's folder boot stick.

**Decision: the Starter's Faraday Demo is the lock scope of the Starter's one model, beside the
Starter's composite.** Reason: the runtime holds the owners, so the Demo's session and vaults can
only be its top states; as a scope beside the Starter's composite, the part outside it is lent the
empty session and vaults by construction, the Demo's frame records are rebuilt with it, and the
Starter names only `Page::Demo`. Turned down: the Demo as a child state inside the Starter's
composite, which would hold owners the runtime must hold and the lock's whole order inside a
composite; and a second model hosted by the runtime, which would give the Demo a settings owner
of its own.

### 4.2 Pages, bodies, sheets and presses

```rust
// The device composite's pages: each a child's own page type.
pub enum device::Page {
    Home, Keys(keys::Page), Wallets(wallets::Page), Signing(signing::Page),
    Checks(checks::Page), Tools(tools::Page), Files(files::Page),
}

// The device app.
pub enum device_app::Page { Device(device::Page), Vaults(vaults::Page), Settings(settings::Page), SelfTestFailed }

// Faraday Demo, and the Starter's Demo (the online composite's crate).
pub enum online::Page { Device(device::Page), Transfer, Vaults(vaults::Page), Settings(settings::Page), SelfTestFailed }

// The Starter's composite.
pub enum starter::Page {
    Home, MakeCards, Make(make_stick::Page), Start, Tools, Templates(templates::Page), Guide,
    Install(install::Page), Appearance, About, Transfer,
    Demo,                             // the lock scope's own page, shown by its own Nav
}
```

A page value names a feature and which of its screens; a step flow's steps are the flow's state,
not pages. A feature with one screen has no `Page` of its own (09 §4.4); the variants of those
named here (`make_stick::Page`, `templates::Page`, `install::Page`, `backup::Page`) are the
porting's, from the feature's inventory file; each holds the variant of its first screen. The
Starter's `Tools` and `MakeCards` (the Make destination's two cards, a Faraday stick and a Pi card) are the Starter's own pages (inventory `features/starter-app.md`), held by its composite, with no feature of their
own and their model the composite's own `Model` (`Body::Tools(Model<'s>)`, `Body::Cards`); `Make` is the make-stick flow's task page, begun from a card or from Home; `About` is the appearance feature's second page. Sheets are the features' own state (inventory `features/sheets-parts.md`), but for the
frame sheets in §4.4. The Starter names only `Page::Demo`: which Demo page shows is the online
app's `Nav`, so no Starter crate names `online::Page`.

**Decision: an owner's page is presented and drawn by the product crate, in every product; its
page value is the kernel's.** `vaults::Page` and `settings::Page` are types of the kernel's
`shared` module, as the owners' `Change` types are (03 §7.3), and the two owners re-export them.
The online composite's `Nav` therefore names an owner's page with no edge to an owner (09 §4.5),
and the app's press that begins an owner's page (§4.3) is a value the app can build. The online
composite presents what it holds and nothing of an owner: its `Body` has no owner variant, and it
gives the two products that hold it the shown page, the frame's model, its body and its sheets
(09 §4.7). The product crate, which may depend on the owners, presents the owner's page from
`Tops` when the shown page is one, and builds the screen model. Reason: presenting an owner's page
calls the owner's `present` over its state, which only a crate with an edge to the owner can
name, and the owners' presses are the product's `Press` (below). Turned down: an edge from the
online composite to the owners, which would let a composite shared by two products hold an
owner's state; and an index of the owner's page that the product maps, which no type holds.

Each product crate gives the `ScreenModel<'s, B, O, R>` of section 04 (§4 there) a `Body` and an
`Over` enum, one variant per page or sheet model, and a `Press`, one variant per top state's
press (`Root::Press`):

```rust
// The device app's product crate.
pub enum Body<'s> {
    Device(device::Body<'s>), Vaults(vaults::Model<'s>), Settings(settings::Model<'s>),
    SelfTestFailed(device::FailedModel<'s>),
}
pub enum Over<'s> { Device(device::Over<'s>), Vaults(vaults::SheetModel<'s>), Frame(FrameSheetModel<'s>) }
#[derive(Pressed)]
pub enum Press { Settings(settings::Press), Session(session::Press), Vaults(vaults::Press), App(AppPress) }
/// `device_app::Press`: what a press on the app's frame or the device composite's page sends.
#[derive(Pressed)]
pub enum AppPress { Device(device::Press), Open(device_app::Page), More, Back }  // a destination; the ⋮ (§4.5); the top bar's Back

// Faraday Demo's: the online app's page or an owner's, presented by the product.
pub enum Body<'s> { Online(online::Body<'s>), Vaults(vaults::Model<'s>), Settings(settings::Model<'s>) }
pub enum Over<'s> { Online(online::Over<'s>), Vaults(vaults::SheetModel<'s>) }
// `Press` as the device app's, with `App(online::Press)`.

// The Starter's: the Starter's own pages, and the Demo's whole screen under the Starter's bar,
// presented by the Starter's product as Faraday Demo's product presents its own.
pub enum Body<'s> { Starter(starter::Body<'s>), Demo(DemoScreen<'s>) }
pub enum Over<'s> { Starter(starter::Over<'s>), Frame(FrameSheetModel<'s>) }
pub type DemoScreen<'s> = ScreenModel<'s, DemoBody<'s>, DemoOver<'s>, Press>;
pub enum DemoBody<'s> { Online(online::Body<'s>), Vaults(vaults::Model<'s>), Settings(settings::Model<'s>) }
pub enum DemoOver<'s> { Online(online::Over<'s>), Vaults(vaults::SheetModel<'s>) }
#[derive(Pressed)]
pub enum Press {
    Settings(settings::Press), Session(session::Press), Vaults(vaults::Press),
    App(online::Press), Outside(starter::Press),
}
```

`Root::press` maps each variant to the `Addr` of the same name. `ScreenModel::over` is a
`Vec<(Anchor, O)>`, the lowest first. The vault composite exports `SheetModel` and
`sheets(state, view, show) -> Vec<(Anchor, SheetModel)>` beside its `Model`, for the sheets of the
vault area over any page. The device composite's `FailedModel` is the power feature's
(`power::FailedModel`, whose fields come with the port), re-exported by the device composite's
`frame` module for the products,
which do not depend on power. The Demo's and the Starter's products each write the three-variant
Demo body; neither depends on the other (§1).

- **Anchors.** Each page and each sheet has an `Anchor` (port `values`), a constant of the crate
  that holds it: `scope` is the crate and page or sheet name, `n` the variant's index. The screen
  template sets `FrameOut::page` and `FrameOut::sheets` from them.
- **Laid facts.** `Laid::Placed` (whether the page stood apart) goes to the frame's `Nav`, a
  message of the app (`Addr::App`; in the Starter, `Addr::Outside` for its own pages). `Laid::Room`
  (whether the viewfinder has a place beside the page) goes to the scan feature.

### 4.3 Navigation

The kernel holds one `Nav<P>`, used by every frame. Reason: Back, Forward, the page a flow was
begun from and the resume on a tab are then written and tested once. Turned down: each product
writing its own, three copies of the same rules.

- **Opening a page.** A feature sends `Out::Open(its page)`; each composite lifts it into its own
  page type; the frame's `Nav` shows it and sends `Notice::Left` to the feature whose page was
  left, through its composites (A13): it hides what the page showed and keeps what it holds until
  a lock.
- **Reaching another feature.** A feature never opens another's page: it sends what it wants
  (`home::Out::CreateWallet`, a variant without fields; `Out::Go(Tool)`) and the composite that holds both routes it (A6).
- Built: Home's lead (the first job whose flow is not shown above it; Make a new wallet last on the small panel), the small panel's places (the Pi's Home, chosen by the physical size of `view.facts.display`, with no bottom bar) and the wide Home's first actions beside the search, which are the top bar's alone (`app/features/faraday-home`; the wide Home's page pane is blank: its jobs and wallets are the session pane's); its presses reach Wallets, Check, Files, Tools, the Guide, Vaults and Settings through `Out::Place` and `Out::Guide`. The search is one for the five menu pages (Home, Tools, Check, Wallets start and Settings): its words are held by the device composite (`faraday-device`, `find.rs`), typed in the bar's field by the key route (and by the root's fallback before the field is pressed) and shown in the page's row on the small panel; its results (the tools whose names match, Settings' cards, the glossary words) are the menu page template's `Results`, and a press on one opens it (the tool's page, Settings, the guide at the word). Built: the Pi's head (the mark, the name with its word and, off mainnet, the mode pill, which opens the mode sheet), Lock and Power off at its foot, the places one full-width row each, the floating Scan (a press of Home, `Out::Scan`, which asks the camera as the navigation's Scan does, drawn while the adapter lists a camera; the phone-size window's Home has it too), the phone's stacked first actions and the lead as one row. The lead reads the jobs the frame hands in (`faraday_device::State::jobs`, `faraday_kernel::session::Jobs`: a spend under way, an import put off, the last write, a locked vault file, a vault changed since it was written, a stick waiting) and gives way to a job whose flow has a row in the compact box; Home keeps no state of its own. An import put off with a locked vault it brought is no job on `next`: the passphrase sheet of the boot import stays over any page, and the vault's own Unlock stands once the sheet is left (`docs/SESSION-PANE.md` §1).
- **An owner's page.** A press that begins an owner's page (Unlock this file, a Settings section)
  is the app's: its `Nav` shows the owner's page and, where the page begins with something given
  (the file to unlock), the app sends the owner a change (03 §7.3). Presses on an owner's page are
  the owner's (`Press::Vaults`, `Addr::Vaults`), and what the owner did reaches the app as
  `Notice::Shared`.
- **Destinations.** The device app: Home, Check, Wallets, Files, Vaults, Tools, Settings. Faraday
  Demo and the Starter's Demo: the same and Transfer (shown when `mode.online`, which is always).
  The Starter: Home, Make, Tools, Guide. A destination pressed while a flow of it is begun resumes
  the flow (inventory `features/screen-frame.md`), except the Starter's Make, which shows its two
  cards as main's does (a write under way is reached by the card's button).
  Built (the device product and Faraday Demo's frame): a press on Wallets goes to the flow in progress
  under it, the one last left (`faraday_device::State::flow_of`, Make a new wallet, Restore, a
  wallet's Back up, Spend from a backup, Spend and Sign a message); pressed while that flow is on
  screen it opens the tab's menu, the flow kept, and pressed once more returns to the flow
  (WORKSPACE §16). A flow ended by its own Back or Cancel is no longer returned to. The tab lit is
  the page's own destination; a tool opened from Tools or Check lights that tab whichever area
  holds the tool (`lit`, over `Nav::begun_of`), and a flow with no destination of its own (New key,
  Add a key, Spend, Sign a message) lights the one of the page it was begun from. Not built: the
  Tools tab's flows (the GPG and Secure Boot backup flows stand on the wallets area's Back up page,
  so their press goes to the Wallets tab's), and a tool or check left before its end kept as a flow
  in progress.
- **Back.** Back goes first to the top layer's close, whatever sheet, dialog, menu or view it is
  (a frame sheet, a feature's sheet, a flow's Cancel dialog: section 04 §12.6.5, V29), then to the
  shown page's feature (a step flow's `FlowMsg::Back`); a flow that ends (its first step's Back,
  its Cancel, a Done that goes back: the feature's `Out::Leave`) returns to the page it was first
  begun from, kept by `Nav` (`Nav::leave`, F77 as amended). A flow's page opened again while it is
  still behind keeps the page it was first begun from; the pages opened between them and the
  flow's own page leave the way back. The first step's Back is named after the page it returns
  to (`TopBarModel::leave`). Otherwise `Nav` goes back one page. Home opened, by any way,
  empties the way back and Forward (F77); a flow then in progress keeps the page it was first
  begun from, so one begun from Home and resumed from another page ends on Home, and one begun
  from a page Home took off the way back ends on the page behind it. In the Starter, Back over `Page::Demo` goes to the Demo's own frame (`Addr::App`); at the
  Demo's Home it is the power feature's Quit, which asks first where the Lock sheet would
  (`asks_first`) and then sends `Top::End(End::Quit)`, which closes the scope (§2.1). Back while a
  stick is written is refused by make-stick.
- **Forward.** Reopens the page Back left; in the Starter not from a confirmation and not under a
  sheet (inventory `features/starter-app.md`).
- **A lock scope built again.** The scope's `Nav` is built with it and shows the scope's Home,
  `Device(Home)`. In the Starter, the Starter's own `Nav` keeps `Page::Demo` across a lock in the
  scope; when the scope is closed, the runtime gives the Starter's composite `Notice::Left`, and its
  `Nav` drops every `Page::Demo` entry and shows Home.

### 4.4 The frame

The frame is the app's `present` and `page`: the navigation rail or bar and the top app bar by
size class, the page area, the notices (busy line, remove the stick, the snackbar), the session
pane filled from `View::session`, and the sheets over the page. `Root::frame` presents the page
the shown `Nav` names from the top state that holds it (an owner's page from `Tops`, §4.2) and
draws the screen template (section 04, §12.4). A frame model shared by two products (the online
app's) is built in the product's press by a `lift: fn(online::Press) -> R` the product gives, as
`Ui::within` lifts a body's presses. What differs by product:

| | The device app | Faraday Demo and the Starter's Demo | The Starter |
|---|---|---|---|
| App name | FARADAY OFFLINE | FARADAY DEMO | the Starter's top bar; the Demo's frame under it |
| Power control | Power off | Quit | the window's close (Linux) |
| Strip at the foot | none | the strip (not with `--panel`) | the Demo's strip while it shows |
| Frame sheets | IdleWarn, NewInput, Devices, Lock and Power, Guide, the ⋮ menu | the same, NewInput never shown | the Starter's Restart, Uninstall, LetThrough, How, Guide sheets, its ⋮ menu |
| ⋮ menu (§4.5) | Settings on the bar's windows; Lock and Power off on the small panel; Cancel and the tools that do not fit | the same, Quit for Power off | Uninstall, Remove the boot entry |

The frame sheets are those of the features held directly by the device composite (power, devices,
guide) and of the Starter's own. Their feature says it shows or puts away a sheet by
`Out::Front(Some(sheet))` and `Out::Front(None)`; the frame keeps the stack, never reads it from
the feature (A7). The stack's order, top first: the sheet that asks before a lock (LockAsk), then
IdleWarn, then NewInput, then the Locked sheet the process after a lock opens on (a held device used
while it shows is answered over it, and it comes back), then Devices, Power (whose place the power feature's Remove every key sheet takes too) and Guide, then a feature's own sheet, then the ⋮ menu (§4.5). The idle
warning covers every sheet but a lock's own; the sheets under it come back when it is put away.

### 4.5 The ⋮ menu

`main`'s top app bar has a ⋮ at its end (`docs/LAYOUT.md` §3 and §8, DESIGN §4.1; inventory
`features/small-panel.md`, `screen-frame.md`). It is the
navigation bar's way to Settings: Material 3 gives the bar three to five destinations, the bar
keeps Home, Wallets, Files, Vaults and Tools (Transfer in place of Tools in Faraday Demo), and
Check is Home's tile there (`main`'s decision on Check's place, F255). On the other windows it
holds what the bar has no room for, and on the small panel Lock and Power off.

The kernel's `FrameSheet` gains `Menu`, last in its order, so the menu is the lowest frame sheet.
It opens only over the bare page, since the bar is under the scrim of any sheet; a sheet that
comes up by itself while it is open (the Lock sheet, IdleWarn, NewInput, Devices) stands over it.

- **Rule S17.** The ⋮'s press (`AppPress::More`) brings `FrameSheet::Menu` up. While the stack
  holds the menu, every press the app routes puts it away first: Back (the menu's Close, a press
  beside it, Escape, the app's Back) puts it away and does nothing more (§4.3), and a row's press
  puts it away and then does what the row says, as `main`'s `nav_menu` closes its sheet before it
  acts. A press that goes to an owner and past the app (a vault page's Cancel, a row of the menu
  there) puts it away first too: the root's `before_press` sends the menu's `Away` ahead of it. A
  change of the shown page puts it away too. A lock builds the frame again without it.
  Held by update tests of the product crate (a row reaches its page or sheet with the menu gone;
  Back puts away the menu and does not leave the page) and, for an owner's press, by a test of each
  product (Cancel in the menu on Make a new vault asks in the menu's place).
- **Rule S18.** The device app's menu has these rows, in this order, each only where its case
  holds; the frame presents them into `More::first` and `More::last` (section 04 §12.5) and the
  tools into `TopBarModel::tools`. Held by update tests of the product crate over the frame's
  model, one per row's case.

| Row | Where | A press |
|---|---|---|
| **Cancel** | the small panel and a window under 600 dp wide, on a page that can be cancelled (first row; the bar then has no Cancel) | does what Cancel on the bar does |
| **Add randomness** | the small panel, on a step whose press draws the system's randomness; the ⋮ is drawn there even where the tools fit, and the ? goes in with it | opens Add randomness as the Randomness row does |
| the bar's tools that went in | where they do not fit (04 K17): **Your choices**, **Guide**, **Show keyboard** or **Hide keyboard**, **Show sheets** or **Hide sheets** | does what the tool's button does |
| **Settings** | the navigation bar's windows (compact and not short), on every page with the top app bar (not a step flow's own bar) | shows Settings (`AppPress::Open(Settings)`) |
| **Lock** | the small panel, on every page but Home, while something is held | the Lock sheet (LockAsk), as Home's foot's Lock |
| **Power off** | the small panel, on every page but Home | the Power sheet, as Home's foot's Power off |

- Which pages show the ⋮: on the navigation bar's windows every page with the top app bar, Home
  included, for Settings, and a step flow's bar where it holds Cancel or a tool that did not fit;
  on the small panel every page but Home (the Pi's Home lists Settings among its places and has
  Lock and Power off at its foot); on the rail's windows a bar whose tools do not fit, Settings
  being the rail's destination under a divider; never with the expanded rail, where Settings is a
  destination of the sidebar. Not on a step that must not be left (a stick being written, a key
  being made), where nothing on the bar leads away (`TopBarModel::more` is `None`).
- On the small panel the bar has no power button: Lock and Power off are the ⋮'s last rows
  (`main`'s `power_in_menu`); every other window has the power button and no Lock or Power off row
  on the ⋮. The power button opens its menu (F304; `AppPress::PowerMenu`, `FrameSheet::PowerMenu`):
  **Lock** (only while something is held; the Lock sheet, which asks first), **Restart** (where the
  computer offers it) and **Power off**, each with its icon, the last two the Power sheet
  (`AppPress::Restart`, `AppPress::Power`); a popup under the button where the window is not
  compact, the sheet form on a phone. The rail and the sidebar have no foot of Lock and Power off.
- The mode pill stands at the end of the bar's first line off mainnet (`TopBarModel::pill`); its
  press brings the mode sheet up (`AppPress::ModeMenu`, `FrameSheet::ModeMenu`): a row for each mode
  the app offers, the one in use ticked, a press on another the settings owner's `ModeAsk` (which
  brings the Lock sheet up), Not now at its foot (`docs/MODES.md` §3).
- Faraday Demo and the Starter's Demo have the same menu (the online app's frame), Power off read
  as Quit; the Starter's own bar has its own ⋮ (Uninstall while installed, Remove the boot entry
  while offered, not drawn when it holds nothing; `docs/STARTER.md` §3.1d on `main`).
- The Settings row's press is the destination's own, `AppPress::Open`: the tour root and a person
  meet it alone, since only the menu's layer takes presses while it is open (04 §7.1).

Built (the device product): `AppPress::More` and `AppPress::Lock`, `FrameSheet::Menu` lowest in the stack, a press putting the menu away first, Back only putting it away, a page change putting it away and a menu hidden under another sheet not coming back; the ⋮ with Settings on the navigation bar's windows (`screen::bar_window`: compact and not short) and Lock (while something is held) and Power off on the small panel off Home; no power button on the small panel's bar. A step that must not be left is the flow's own running step (`StepFlow::running`, which the runner already refuses Back, Open and Cancel on): `faraday_device::State::must_stay` answers for the page shown, New key's while its generator is asked or its key is being added; the frame then draws no ⋮ (`TopBarModel::more` is `None`) and refuses every press that opens another page, Back with no sheet to put away, Forward and the ⋮ (`faraday_device::Refusal::Stays`, "Wait until this step is done" at the foot), in the device product and Faraday Demo alike. Not built: the other flows' steps declare nothing yet (a stick being written is the backup flow's Write step, in the wallets area). The navigation, the top app bar, the power button's menu, the mode pill and the mode sheet are filled once, by the device composite's `nav` module (`faraday_device::nav::frame`), which the device product and Faraday Demo (through the online composite) call, each declaring its pages (`Places`) and how a press of the frame reaches its app (`Declares`): the rail's Scan, Guide and Settings destinations, the sidebar's Scan and its lock tag (`lock_held_pill` while `Holds::holds_idle_off`), the way back and its name, the ⋮'s Settings row and the small panel's Lock and Power off rows.

**Built:** a step flow's Cancel is the ⋮'s first row on the compact layouts, so the bar has one way out (`faraday_templates::screen::flow_bar`, `more.first`), and the bar's tools that do not fit go into the ⋮ as rows (`BarTool::row` and `goes`): Your choices (where no pane holds it, an icon tool on the small panel), Guide and the wireless receiver's mark.

**Built:** on the small panel the keyboard's button is a bar tool while typing goes somewhere and a ⋮ row, Show keyboard or Hide keyboard, where the bar has no room (`keyboard_tool`). `main`'s Show sheets and Hide sheets rows have no place on `next`: Make codex32 shares is a sheet, whose eye stands in its own head row and which has no ⋮.

## 5. Each product

### 5.1 The device app

- **Modes:** Mainnet (the default), Testnet, Signet, Regtest; `practice` and `online` false.
- **Adapters:** the stick adapter (framebuffer, input devices each grabbed, held-back input, the
  arrow, turns, attached sticks, the clean marker, the read-only root, the dev reports), the
  storage adapter over the disk process (the carry in the RAM directory, the memory figures), the
  V4L2 capture adapter and the scanning adapter with `ReadMode::Reduced`. The disk process and the
  grant helper are their own processes (S2). The root joins the stick and storage adapters as
  `DeviceAdapters::new(stick, storage, waker)`, which routes `Storage`, `Keep`, `Forget` and
  `Memory` to the storage adapter and every other effect to the stick, gives the storage
  adapter's thread the root's waker, and sends the stick's `Start` first, with `Start::carried`
  from the storage adapter's carry; `DeviceAdapters::stick()` gives the root the stick for
  `present` and `ended`.
- **Carries alone:** held-back inputs and the device check's facts (`DevicesFact`), the clean
  marker, `Turn` and rotation offered, `RestartComputer`, the boot medium and the SD card medium,
  the read-only root, a lock that ends the process (`lock_ends_process`).
- **Never holds:** Transfer, the strip, the samples, a host, a window, a clipboard or a print
  (S8).
- **Settings:** read from the boot stick's settings file at the first look, kept across a lock in
  the carry.
- **A failed keep:** as section 05, §7.6: the runtime builds the scope again in process from the
  carry handed back when it holds an only copy, and ends the process otherwise.
- **Options:** none reach the model. The command line (`--fb`, `--size`, `--depth`, `--dpi`,
  `--native portrait|landscape` (detected when absent), `--mount`, `--pointer-speed`,
  `--touch-grid WxH`, `--touch-name`, `--touch-swap`, `--touch-invert-x`, `--touch-invert-y`,
  `--input [KIND:]PATH`, `--frames`, `--camera`, `--no-camera`, `--files`, `--verbose`,
  `--timings`, `--boot-report`) configures the adapters and the dev reports. The disk process's two FIFO paths
  and its RAM directory are fixed paths that the startup script makes, not flags; the root's
  `Options` holds them as strings.

### 5.2 Faraday Demo

- **Modes:** Practice (the default; Testnet), Testnet, Signet, Regtest; `online` true. Never
  Mainnet.
- **The session** is built in Practice taking only the published samples (A33); the strip's
  Samples sheet loads them by `AddKey` changes.
- **Adapters:** the window adapter (window, mouse, touch, keys, clipboard, `MovesWindow`
  regions, randomness from the operating system), the desktop adapter (sticks as folders, the
  pills' `ToggleStick`, Downloads, opening, the print folder, the memory figures), the capture
  adapter (V4L2 or Media Foundation) and the scanning adapter with `ReadMode::Full`.
- **Carries alone:** the strip, `PreviewSize`, sticks as folders made at start.
- **The wait:** the window's (section 02, §1). The root opens the window first and gives its
  waker to the desktop adapter and the runtime; a pass that did nothing calls `Window::wait`, and
  each frame goes to `Window::paint` with what its handling and drawing took. The Starter's root
  waits the same way once its loop is written.
- **Settings:** as the device app, over the folder boot stick and the carry.
- **Options:** `--text` (the starting text size) and `--transfer` (Transfer shown first) are
  `Options`. Until a destination shows Transfer, `--transfer` is refused as an unknown argument
  (the owner's answer to the gap hunt); the online app routes Transfer's messages already.
  `--sticks`, `--downloads`, `--size`, `--panel`, `--aspect`, `--ppi`, `--timings`,
  `--no-camera` configure the adapters.
- **A lock** builds the scope again in process: the carry stays in the runtime's hand, the
  adapters reset on `Exit::Reset`, and the scope starts in the carried mode (section 05, §7.8).

### 5.3 The Starter

- **Its own features:** home, install, appearance, templates, its guide, make-stick, start,
  transfer and a scan feature for Transfer's Receive (§3.2). No session and no vault of its own.
- **Adapters:** the window adapter, the desktop adapter (for its Demo's folder sticks, and its
  own Downloads, saving, and the sheets opened in the system's viewer to print), the Starter's operating-system
  adapter (`SystemAsk`, `SystemFact`, `settings.txt`, the colour scheme at start), the capture and
  scanning adapters as Faraday Demo.
- **Built:** make-stick is hosted: its state is the composite's, Home's Make a Faraday stick and Make's cards send `Msg::Begin` (a write under way is shown, not begun again), Back (the key and the bar's arrow) is the flow's `FlowMsg::Back` over its page (refused while a write runs; at Done the flow ends), `SystemFact::WriteProgress` reaches it through `Root::fact` whichever page is shown, `Out::Start` opens the Start page, and a window close asked during a write is held (the Writing step says so) and ends the Starter when the write ends. Not built: the stick writer (the adapter's).
- **Built:** Faraday Demo's `Start` (P17) is sent by the window adapter as the first event its `poll` returns, once: the display, the Demo's abilities, `Medium::Desktop`, and no carry, settings or scheme.
- **Built:** the root gives the operating-system adapter `--image` and `--downloads` as `Setup` (`System::with`); a `--image` file that cannot be opened ends the process with status 2 before a window opens, and one that opens is hashed by the adapter at its start and told as `SystemFact::DevImage`.
- **Carries alone:** `Ask::System` and `SystemFact`, `Ask::Settings`, the templates' printing, the
  lock scope beside its composite.
- **Options:** `--uninstall` (the Installed page with Uninstall asked) and `--image` (an image
  for make-stick, as if dropped) are `Options`; `--downloads`, `--size`, `--timings`, `--no-camera` configure
  the adapters. Its Demo's sticks folder is a fixed one in the home directory, not a flag; the root's
  `Options` holds its path as a string.
- **The elevated copy (S6's one exception):** on Windows the Starter's binary also runs as its own
  elevated copy, which writes a stick, reads a stick's version, hashes a boot file and works the
  BitLocker steps for the window's process (`docs/STARTER.md` §2, §4 and §6.2: `--write`,
  `--read-version`, `--boot-file-sha256`, `--bitlocker`, `--record-bitlocker`). The root reads
  these verbs first and hands them to the os adapter's elevated entry, which answers over the pipe
  and gives the process's exit status, before it builds any other adapter, the product value or
  the runtime: nothing else in the binary is initialised in that process. The window's process
  asks for it through 02 §4.10's `SystemAsk`s. Once the runtime has ended the root calls the
  adapter's `exiting`, which on Windows starts what an uninstall run from the installed copy left
  for then.

The Starter's Demo, in order (answering section 02's question):

1. Open Faraday Demo on the Starter's Home: home sends `Out::OpenDemo`. With the scope built, the
   Starter's `Nav` shows `Page::Demo`. Otherwise the Starter's composite asks
   `SystemAsk::PrepareDemoSticks`.
2. The desktop adapter makes the sticks folder, `BOOTSTICK` once (its marker) and `STICK-2`, and
   answers `Ok`, or a `Failure` naming the folder, which home shows on the Demo card.
3. On `Ok` the Starter's composite sends `Top::Open`. The runtime builds the scope from the facts
   it keeps (the session in Practice, empty vaults, the online app) in the mode `Root::mode` gives,
   and the Starter's `Nav` shows `Page::Demo`, whose own `Nav` shows `Device(Home)`. The folder
   sticks come as `SticksFact::Listed`.
4. A lock in the Demo: its power feature's Lock reaches the runtime as `Top::Lock`; the runtime
   runs the lock order over the scope, carries on the scope's top states and the settings owner,
   orders `Exit::Reset(generation)`, and builds the scope again in the carried mode.
5. Closing the Demo (the Starter's Back over it, or the Demo's Quit): `Top::End(End::Quit)` from
   inside the scope; the runtime runs the end order over the scope with no seal and orders
   `Exit::Reset(generation)`, so every adapter drops what the scope had (its picture copies, its
   camera buffers, its folder-stick writes not begun). The Starter's `Nav` shows Home (§4.3).
6. While the Demo shows, the Starter's bar takes only Back; presses on the Demo's frame are the
   Demo's (V3); ticks and facts reach both.

## 6. From port facts to messages

### 6.1 Facts, streams and input

A port fact that is a state of the world is kept by the runtime in `Facts` and read through
`View` (03 §5). Every other fact is a `Stream` and goes through `Root::fact` to one feature. This
answers section 03's question.

```rust
/// The runtime's: the port facts that are not states of the world.
pub enum Stream { Devices(DevicesFact), Camera(CameraFact), Host(HostFact), System(SystemFact) }
```

| Fact | Reaches | The device app | Faraday Demo | The Starter |
|---|---|---|---|---|
| `CameraFact::Listed`, `HostFact::Downloads`, `SticksFact::*`, `Display`, `Time` | `Facts` | `Facts` | `Facts` | `Facts` |
| `SystemFact`, but `WriteProgress` | `Facts::system` | never sent | never sent | `Facts::system` |
| `DevicesFact::*` | `Root::fact` | devices | devices (only `Trust`, at start) | the Demo's devices; dropped while the scope is not built |
| `CameraFact::Frame`, `Code`, `Seen`, `Ended` | `Root::fact` | the camera's holder (§6.2) | the same | the same: the Starter's scan, or one in the Demo |
| `HostFact::Hovered`, `Dropped` | `Root::fact` | never sent | transfer, make-stick; `Dropped` also opens Transfer | `Dropped`: the Starter's own transfer while its page is shown, else (the Demo not shown) make-stick's finder, which looks at it with the images in Downloads and keeps it for the flows after, and, on What to write? with One I signed ticked, checks it as a boot file tapped. `Hovered`: the Demo's frame while it shows. Either is dropped elsewhere |
| `SystemFact::WriteProgress` | `Root::fact` | never sent | never sent | make-stick, the only feature that writes a stick |

Input does not pass through `Root::fact`:

| Input | Reaches |
|---|---|
| `Input::Touch`, `Hover` | the message of the frame's hit target (V3); a move with no button down sends one only over the area a page declares takes them (Pointer and keys' on Add randomness: `Ui::takes_moves`, `FrameOut::move_over`), and one as it leaves it |
| `Input::Scroll`, `Wheel`, `ScrollEnd` | the runtime's motion; no message (section 04) |
| `Input::Key` | section 04's reach order (the focused hit, then the frame's keys), then `Root::input` |
| `Input::Back`, `Forward` | `Root::input`, to the shown frame's `Nav` (§4.3) |
| `CloseAsked` | `Root::close_asked`: Faraday Demo's power feature (Quit); the Starter's: while its Demo is shown the Demo's Power sheet (F126), else make-stick first (refused while a stick is written), then the Starter's end |

### 6.2 The camera's holder

A feature that turns the camera on (`camera::On`) also sends `Out::Camera(true)`, and
`Out::Camera(false)` when it turns it off, or when its camera went off by itself (it did not
start, its stream ended, or it was taken). Each composite on the way records which child holds it
in its own state, as a typed record: the device composite `camera: Option<CameraChild>` (the scan
feature, or the keys area), the keys area `camera: bool` (Add randomness). One child holds the
camera at a time: a child's `Camera(true)` while another holds it first tells the old holder its
camera was taken (the scan `Msg::Unstarted(InUse)`, the keys area `Msg::CameraTaken`), with no
order, since the new holder's stream runs; a `Camera(false)` clears the record only from the
recorded holder, so a late or stray off changes nothing. The device composite tells the stick
visit whether any child holds the camera, which holds a stick back while one does, and sends
`Out::Camera` up only when that changes. The frame records the top of the path
(`Frame::hold_camera`, the device product's and the online composite's own `Holder`).
`Root::fact` routes every `CameraFact` of a stream down that path while the frame records a
holder (the device composite's `Msg::CameraFact`, withheld), so a frame (`Bytes`, not `Clone`)
reaches exactly one feature, and drops it, wiping, where none holds the camera. The holder takes
only facts of the stream its `Started` answer named; the runtime has already dropped those of a
stream turned off (P21). In the device app and Faraday Demo the holders are the scan feature and
Add randomness's camera; New key's camera noise holds none yet. In the Starter the holder is its own scan, which Transfer's
Receive asks for (`ScanFor::Transfer`), recorded in the Starter's frame; while the Demo is shown
the facts are its frame's holder's.

**Decision: stream facts are routed by records the composites keep from their children's outs.**
Reason: it holds inside section 03's routing (A6, A7) with no new kernel type. Turned down: a
kernel stream ask whose reply the runtime keeps for every fact of the stream, which would be a
second kind of reply for one family of facts.

## 7. The gates main's dispatch held

`main` checked these before its press dispatch (inventory `features/app-shell.md`, "Dispatch
order"). Each has one place:

| Gate | Where | Held by |
|---|---|---|
| A failed self-test: only Power off, and no key or secret comes in | the frame shows the `SelfTestFailed` page alone while `facts.selftest` is `Failed`; its one control is the power feature's Power off (Faraday Demo: Quit); under it, the key store refuses every way a key or secret comes in until the app says the self-test passed (`Keys::set_self_test_passed`, from the session owner and the sweep sheet): a load, a sweep, an aezeed read as a node or held for Convert, a SLIP-39 share held, a share made and a set rotated all pass the one gate, `Keys::gate`, which also holds the stick | the frame's `present`: no other page is drawn, so no other hit target exists (V3); a routing test of each product crate; `faraday-keys`' `Keys::gate` and its `self_test_gate` tests |
| Practice | each feature's `refuses` (A32); the key boundary (A33) | update tests; `faraday-keys` |
| The idle warning takes the next input | the IdleWarn sheet, in front of every sheet but a lock's own, takes every key and press and puts itself away | the frame's stack (§4.4); an update test of power |
| A stick in the way of a key load, and of any secret | with `Facts::stick_in` set: New key (the device composite's `NewKey`, which every way in reaches) and a making begun on Make a new wallet's Keys card (`faraday_create::begins_a_making`) wait under the stick visit's Pull sheet and are sent again at its `Resume`; the key-making part's `update` takes no entry, typed key or generator answer and opens nothing that shows the key; the making's working, words made and listed word are lent to a screen only for a `NoStick`, which only `Facts::no_stick` mints; the runtime hides every top state at a stick's arrival; devices answers no reveal ask and drops the one it holds when a stick arrives, and a feature's `reveal::Reveal` forgets its ask then (the codex32 cards' and Explore's eyes ask through it); every typed field's `KeyFn` declares its `Typing` (`Private`, or `Public` with what it takes; no constructor without it) and the runtime's frame drops a key, an editing key or an on-screen keyboard tap meant for a `Private` one (`FrameOut::secret_typed`), and `faraday_device::Page::typing` (an exhaustive match) declares the same for the keys the root routes, and the vault composite's `Up::typing` for a vault page, which the two composites' `Msg::Key` send no `Private` page, and under which the frame's one notice, "Remove the stick to keep working", stands on a `Private` page whenever a stick is in (`faraday_device::notices`); BIP-85's Load as a key (`faraday_keys_area::Msg::waits_for_the_stick`), Back up's copy scans and its Krux code's Make and Check (`faraday_backup::waits_for_the_stick`) and the backup flow's **Make {vault}** (`faraday_backup_flow::waits_for_the_stick`) wait under the Pull sheet as New key does; so does a vault page's press that loads a key, opens a vault or a form of secrets, makes a vault or a key, or scans a paperkey or a setup code, held by the vault composite's one gate (`faraday-vaults`' `stick`, which asks each vault owner's `waits_for_the_stick`; `Top::PullAsked` raises the sheet, `Top::StickOut` makes the press again); the passphrase field takes no key and draws no typing (`pass_field::State::read` folds the stick in, whatever its owner offers), a secret text field (`Rules::secret`) and the word grid take no key; the session refuses `AddKey` while a stick is attached; every `app/` crate's own `stick_in()`, `may_load_keys()` or `no_stick()` (a shared piece's gate, a feature's refusal line it words, a job's answer it drops, what it lets go at a stick's arrival) is counted by `lint-layers`' GATE against a ceiling per crate, so a new gate anywhere in the app is refused until it is named; the counts only fall | the compiler (`NoStick`, `PadAt::on`, `KeyFn`'s `Typing`, `Page::typing`'s match); the runtime's arrival step and its frame tests; the parts' update tests; the device and Demo products' `stick_secrets` journeys and the device's `vault_stick`; the vault composite's `stick_gate` tests; the session's update test; `lint-layers` GATE |
| The device check | a press that would show a secret is the feature's `Out::Reveal(r)`; the device composite routes it to devices, which answers `Cleared(r)` back; the composite that asked hands the feature `reveal::Answer::cleared(r)`, which only the feature's reveal part reads (04 §12.6.6), at once or after the Devices sheet | the device composite's routing test; update tests of devices |

Built: the stick adapter acts on `Order::WatchDevices`: while it is on it looks every 700 ms at `/sys/bus/usb/devices` and at the connected connector's EDID under `/sys/class/drm` (the sources `main` read), the screen only where that class is there at start (the Pi; the PC's image has no DRM driver, its screen is the EDID the firmware passed at start, and it is never said to be unreadable), tells the USB list at the first look after each `WatchDevices(true)` and then when it changes, and the screen when its EDID differs from the one last seen, which after each `WatchDevices(true)` is the one read at start; every `WatchDevices(true)` is a check told nothing, so its first look tells the list again (`main`'s `start_again`). A look that fails (a directory or connector that cannot be listed or whose status cannot be read, a device's identity, an interface's class, subclass or protocol, a connected screen's EDID, an EDID shorter than a block) tells `DevicesFact::Unread(Watched::Usb)` or `Unread(Watched::Screen)` for its source, once per run of failed looks, and is made again at the next look; the first good look after it tells the list or the screen (whatever it is, the one last told included), which ends the run. A `WatchDevices(true)` forgets the run, so a check built again is told `Unread` again. The device check holds an `Unread` as an item, "could not be checked", on the Devices sheet, so a press that would show a secret asks the sheet; the good look of that source clears it, from the sheet too, and Continue anyway lets it through as it does a device the sheet sees (a failure after that is held again). The fixture adapters keep the watch in the same form: `WatchDevices(true)` tells the USB list the script last gave, and while it is on a scripted USB list, screen or failed look (`Scripted::Usb`, `Screen`, `Unread`) is told as it comes, so a journey plugs a capture device in through them. Faraday Demo watches nothing: its device check orders no watch, as it holds back no input, so an eye there clears at once.

Built: the device check in `faraday-devices` (the Devices and NewInput sheets, the held-back inputs' code and targets as state, the door's counts carried across a lock), the keyboards held named by a notice the frame shows until a key is typed or its × is pressed (in the state and the frame's model), and the device composite's routes for its sheets, its hide of every secret on show when something that can capture the screen arrives (as every frame sheet over the page but the menu and the guide, and the idle warning, hide it; the Secret out sheet a feature opens from its own secret hides nothing), its hide of every secret on show before a code comes on the screen (the QR sheet's `Show` sends the hide and comes up after it; a reveal ask under a code's gate, `Gate::coded`, is answered after the hide it sends, and so is any reveal while a code it let through may be on the screen, F349), and its power off. The composite and the product forward every notice to devices, which drops what waited under the Devices sheet when it goes; a frame sheet the feature puts away goes by name. A vault owner's press that would show a secret (an eye, Show as QR, the codes screen's Show) is the owner's `Out::Reveal`, which the vault composite asks with a gate of its own, in the vault owner's own space of gates (`Gate::of_vaults`, the high bit; `Gate` has no public field, a feature inside the app makes its gates with `Gate::app`, which clears the high bit, and the root gives only a gate of that space to the vault owner), since the contents page, the codes screen and the GPG page each mint their own through the kernel's reveal part (each answered as `reveal::Answer`, which opens only the part whose ask it answers) and sends up as `Top::Reveal`; the root gives it to devices (`Root::reveal_asked`), `Top::Cleared` comes back (`Root::cleared`) and the composite answers the one child that asked, once. A gate it does not hold, or the answer after a lock built the state again, shows nothing; a root that gives no `reveal_asked` message (the Starter today) is answered by nothing, so no secret of a vault shows there.

The target's room (F202): a new USB touchscreen's New input sheet, and a new pointer's while nothing trusted can point, is the whole window (the kit's `full_screen_dialog`, Material's full-screen dialog; every other New input sheet is a dialog). The count of targets assumes the room `faraday_devices::assumed_room` gives: the least the full-screen dialog leaves under its title (the kit's `full_screen_room_least`) in the window as the frame lays it out (its pixels at the density and Display scale it is drawn at, `faraday_templates::screen::laid_window`), less four touches for the lines above the target and the target's size. Whatever draws the target compares its whole block, width and height, with it and with what is on show; where the room is smaller or the block is not wholly on show (scrolled out of view, or pushed below the window by a long name or a large text size) it draws no target, sends `Msg::Aimed(false)` and says, in that frame, that no target fits, never which target to press; where no count holds in the window at all the sheet says no target fits in place of the block. No press beside counts until `Msg::Aimed(true)`.

The target is the kit's `target` organism (`faraday_organisms::target`, `Organism::Target`), which the sheet's body ends with for a device let in by targets wherever the assumed room holds a count, whatever the room fits: its lines, then the assumed room's height and a touch's tall; it draws over its room the lines that say what to press (**Tap the target** or **Press the target**, and under it **Target 1 of N** with **Tries left** at the row's end once a press missed) where it draws the target, and that no target fits where it does not, in rows as tall either way so its answer never moves it, and it reports every frame `Laid::Fits` (it drew the target: the whole block is on show and its width less a touch holds the assumed width), which reaches devices as `Msg::Aimed`; with room and a place for the target to press next it draws it there, an `ICON_BUTTON` round button in a `TOUCH` square whose press is `Press::Target { id, step, of }`, a pointer's or a touch's press alone (`Ui::press_pointer_only`): it has no place in the Tab order and no focus ring, so no key presses it, and a trusted keyboard's only way to let a device in stays Enter after a quiet keyboard. The device app's root places a held device's press (`DevicesFact::Tapped`) on the frame's drawn controls (`Tops::pressed_at`, by the control as drawn, never its grown target): over any top sheet but the New input sheet it is `Msg::Tapped` (the device is marked used, nothing counts); on that sheet its own target is `Msg::Hit` on it, its own Ignore this device is that press, and anything else, another device's control, Use this pointer, the list of what was plugged in at start, or no control, is `Msg::Hit` beside. Nothing a held device presses is passed on as the press it landed on. A `Hit` from a device not yet used only marks it used. A trusted pointer's or touch's press of `Press::Target` lets in the device whose sheet shows and whose target it is at once (F202).

The quiet Enter (F202): while a lone pointer's sheet shows (a pointer, not a touchscreen, let in by targets) and a trusted keyboard exists, the sheet says above its target block, whether or not a target fits, that Enter on the keyboard also lets the pointer in, and Enter does, as **Use this pointer** does, once that line has shown and the keyboard been quiet for `faraday_devices::ENTER_QUIET_MS` (1000 ms). The wait starts with the update after which the line is first drawn for that device with the New input sheet on top; it ends while another sheet covers it (the idle warning, a Lock sheet) or the line is not drawn, and starts afresh when the sheet is on top again. The device app tells devices each time the New input sheet becomes or stops being the top sheet (`Msg::OnTop`). Every key the runtime receives starts the wait again, whoever takes it: Tab, Back-tab, a scroll or pan key, Escape and the key that puts the idle warning away included. The runtime keeps the time of the key before the one being handled (`Clock::prev_key_ms`), and Enter lets in only when both the wait's start and that key are `ENTER_QUIET_MS` before it. While the New input sheet is the top one the device app's root sends every key that reaches it, but Tab and Back-tab (the frame's, which move the focus), to devices as `Msg::SheetKey { enter }`; an Enter that comes too early does nothing. A control the keyboard is on keeps its Enter and Escape is the held sheet's, both taken by the frame before the root.

Faraday Demo sends no `Usb`, `Screen` or `Unread`, so no capture device is seen there: Demo holds test data on an online computer, and the owner (2026-12-05) keeps it so, with no watch in the desktop adapter.

**Open:** the stick adapter tells no held device's facts and acts on neither `AimInput` nor `DecideInput` (it fails closed: a device not part of the machine and not plugged in at start sends nothing), so on the device no pointer or touchscreen is let in yet; Faraday Demo's adapter sends no held device.

**Built:** the device app and Faraday Demo draw the note a feature sends (04 §10): the product fills the frame's note with `faraday_present::note_on`, the screen template draws it timed, and it goes at the end of its time. The list of what was plugged in at start is a notice that stays (04 §12.4): `faraday-devices` keeps it from `BootUsb` only at a power-on (`Started::Power`; the adapter tells it again at every reset, and after a lock or a move it shows nothing), drops it at its ×, at Back or Escape before any sheet under it, or once `BOOT_LIST_MS` (10 s) has passed since it was told, and the device composite's `notices` returns it lowest, over the page and any sheet, the New input sheet included. "Remove the stick to keep working" (`faraday_stick_visit::in_the_way`) is a notice that stays in the warning tone, with no ×, while a stick is in, no sheet is up, and either the session is not clean or the device page shown may take a secret (`faraday_device::Page::typing` is `Private`; `Facts::asks_stick_out_of`), the one refusal of the stick such a page shows (a page that takes no key words nothing of its own for it; a vault page has no such declaration yet, so its notice stands only on what the session holds): it shows once the Lock sheet the stick brought up is cancelled and goes when the stick is pulled, or at the lock where the lock starts a new process (the device); in Demo, and after a scope rebuilt because a keep failed, it stays after the lock while the stick is in, as the stick visit refuses the stick for the same reason; Demo shows it through the same composite, the strip along its foot not counting as a sheet, and is never sent `BootUsb`.

Built: the device frame presents the navigation by the window's size (`faraday_templates::screen::nav_of`, `main`'s `Nav::of`): the rail on a medium or expanded window and on a low one that is not compact and short, with Settings under its divider; the sidebar on a large window that is not low, Settings its last tab; the bar on a compact window that is not short or low; on a compact short window Home is the Pi's menu of places (Settings among them, `faraday_home::small_panel`). Every one of them opens Settings by `AppPress::Open`.

**Built:** the sidebar's Scan and the rail's Scan button are offered while the adapter lists a camera (`CameraFact::Listed` is not empty, the stick's and Faraday Demo's on Linux sent right after their `Start`) and press `faraday_device::Press::OpenScan`, which opens the scan sheet on anything the camera reads (`ScanFor::Any`) with the camera's stream; with no camera listed, or `--no-camera`, the sidebar draws it dimmed taking no press and the rail draws none.

**Built:** Scan floats over the foot of Home on the Pi's menu and the phone-size window (`faraday_home`'s `with_floating`), and over the foot of Check, Wallets, Files, Vaults and Tools on a top page of the phone-size window, where no rail holds it (`faraday_device::nav`, `FrameModel::floating`, drawn by the screen template, `docs/LAYOUT.md` §15); it is offered while the adapter lists a camera and dimmed taking no press otherwise.

## 8. The tour root

The tour root builds any of the three product crates' models over the tour root's fixture
adapters, which answer storage, randomness, camera, host and system asks from fixtures and send
scripted `Input` and, while the device check watches, scripted device facts. It reads the runtime's frame (R4) and writes a picture at each named step.

- The fixture adapters are a library crate (`layer = "tool"`), which the leak crate and each
  product's journey tests use too (section 07, §6.2). This answers section 07's question.
- A root binary's loop (section 02, §1) and a journey test drive the same `Runtime<R>` over the
  same product value: the binary over its real adapters, the journey over the fixture adapters
  (section 07, §2.5). This answers section 07's question.

## 9. What a root may and may not do

- **Rule S5.** A product that ships is one root binary and one product crate. The root binary
  holds no library target and depends on its product crate, the runtime, the port and the
  adapters it builds, and on nothing else: no feature, part or kit crate. Held by `lint-layers`
  (a shipping `root` crate's edges; `role = "product"` on exactly one dependency). The tour root
  (`ships = false`) is exempt from the one-product rule.
- **Rule S6.** A root makes no event. It parses its command line, builds its adapters and its
  product value, and runs the loop of section 02, §1; every event the model sees came from an
  adapter's `poll`, and the command line reaches the model only as the product value's `Options`.
  Held by `lint-layers`' module rule (a root crate builds no `port::Event` value). The
  Starter's elevated copy (§5.3) is the one exception: it runs no loop and builds no model.
- **Rule S7.** The Starter depends on no crate of Faraday Demo's product or root; it holds the
  online app, a library, as its lock scope. Held by `lint-layers` (S3, and its edge rule refusing
  an edge from the Starter's crates to any crate of Faraday Demo's product).
- **Rule S8.** No crate marked `online = true` (transfer, the strip, `faraday-samples`, the window
  and desktop adapters) is in the device root's resolved graph. Held by `lint-layers` over each
  root's resolved graph (as T1), refusing an `online` crate in a root marked `offline = true`.
- **Rule S9.** Each product crate fixes the modes its product offers (§5). An online product
  never offers Mainnet; the device never offers Practice or `online`. A carried mode outside the
  list starts the product's default. Held by `Root::mode`'s list, `Mode` being built only by a
  product crate, the session's refusals (A33), and routing and update tests of the product crate.
- **Rule S10.** The device composite names no product: it holds no Transfer, no strip and no
  Starter feature, and has no build options; what differs by product reaches it through `View`.
  Held by `lint-layers` (its dependencies) and the compiler.
- **Rule S11.** Only the runtime orders `Exit`, on a top state's `Top` (§2.1). No application
  crate names `port::Order::Exit`. Held by `lint-layers`' module rule.
- **Rule S12.** A lock drops and builds again only the lock scope (§2.2); whatever the part
  outside the scope asks, changes or starts carries generation 0 and is never stale at a lock, and
  that part is lent the empty session and vaults. Held by `Addr`'s variant (the runtime knows the
  part a message is for) and a runtime test over a test root with one scope and one outside part.
- **Rule S13.** A product crate routes from its children's outs and its own records (`Nav`, the
  frame's sheet stack, the camera's holder) and reads nothing in a child's state. Held by A7 (the
  compiler).
- **Rule S14.** Each fact of §6.1 reaches the one feature its row names, and none reaches a part
  of the model that is not built. Held by `Root::fact`'s exhaustive `match` (clippy's
  `wildcard_enum_match_arm`, denied in product crates) over `Tops`, whose scope's states are
  `None` while the scope is not built, and routing tests of the product crate.
- **Rule S15.** Each root's adapters carry its row of section 02's §10 and its `Start::abilities`
  says so. Held by A17 and the adapters' own tests.
- **Rule S16.** The tour root and the journey tests build the product crates' models, never a
  root binary. Held by S5 and `lint-layers` (the tour root `ships = false`, T1).

## 10. What holds each rule

| Rule | What it says, short | Held by |
|---|---|---|
| S5 | a product that ships is a root binary and a product crate | `lint-layers` |
| S6 | events only from adapters; options only in the product value | `lint-layers`' module rule |
| S7 | the Starter depends on no crate of Faraday Demo's product or root | `lint-layers` |
| S8 | no online crate in the device's graph | `lint-layers` over each root's resolved graph |
| S9 | each product's modes; no Mainnet online, no Practice offline | `Root::mode`; A33; routing and update tests of the product crate |
| S10 | the device composite names no product and has no build options | `lint-layers`; the compiler |
| S11 | only the runtime orders `Exit` | `lint-layers`' module rule |
| S12 | a lock is the scope's; the outside part's asks never go stale and it is lent no keys | `Addr`; a runtime test over a test root |
| S13 | a product crate reads no child's state | A7 |
| S14 | each stream fact to one feature | an exhaustive `match`; routing tests of the product crate |
| S15 | each root carries its abilities | A17; the adapters' tests |
| S16 | tours and journeys build product crates' models | S5; `lint-layers` |
| S17 | the ⋮ menu is the lowest frame sheet; a press puts it away first | update tests of the product crate; `Root::before_press` and a test of each product |
| S18 | the device app's menu rows, by case | update tests of the product crate over the frame's model |

## Questions for later sections

- Section 09: the crate names of the product crates, the online composite and the device
  composite's children, and which features of §3.1 share a crate.
