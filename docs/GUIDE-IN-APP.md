# The guide: one guide, in the app, opened where the person is

**Kind:** Spec
**Open:** Not built: the guide beside the menu pane where it keeps 560 dp (1776 dp with the sidebar) and as a side sheet over it below that, in place of the supporting pane from 1600 dp and the strip below it (F350, §4.2). On next also: main's text, not yet checked against next's features beyond §1.2, §1.3 and §4.1 (the step's section, the lint and the button with F1): the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.

The guide replaces Learn. Wherever the person is (a flow and its
step, a screen and its part), the guide button opens the guide at the
section for that place, and the section says what that place offers
and what each choice means. There is one guide, and it is in the app: the website's guide page
says so and keeps the guides to starting a computer from the stick.
The owner's choices are F247.

The name of this document: GUIDE.md was the website's index
of walkthroughs and is gone (§7). This document
keeps its name, so that what cites it still resolves.

## 1. Structure: by place, not by concept

The guide is one page per **place** and one section per **part** of
the place.

- A **place** is a screen (`Screen` in `faraday/faraday-core/src/lib.rs`)
  or, where one screen holds several flows, a flow: Make a new wallet,
  New key, Add a key, Restore, Back up, the backup flow, a spend, Spend
  from a backup, each tool, Vaults and a vault's contents, Files,
  Settings, Home. The Starter's places are its pages inside a task
  (`docs/STARTER.md` §3.2 to §3.4) and its destinations.
- A **part** is what the person is on inside the place: a flow's step
  (a card: Kind, Backup, Quorum, Sticks and vaults, Bring
  in the sticks, Vaults, Keys, Check), a tab (Settings' sections, a
  wallet's tabs), a vault's category, or the place as a whole.
- A page begins with a **lead section**, the place as a whole: what
  the place is for in one or two sentences. Its parts' sections follow
  in the order the place offers them (a flow's steps in its order).

Nothing in the guide is ordered by concept. A concept is told only in
the section of the choice that needs it, and only as far as the choice
needs it (§2).

### 1.1 Keys

Every section carries a **key**, written once in its source and never
changed after it is published (the website's addresses and the app's
lookups use it):

- `<place>` for a lead section, `<place>.<part>` for a part:
  `create`, `create.kind`, `create.backup`, `create.sticks`,
  `keygen.length`, `spend.transaction`, `settings.appearance`,
  `starter-stick.disks`. Lowercase ASCII, words joined by `-`.
- The place's name is the screen's in lowercase where the screen is the
  place (`create` for `Screen::Create`, `keygen` for `Screen::KeyGen`),
  and the flow's where a screen holds several (the GPG restore that
  `Screen::BackupFlow` shows is the place `gpg-restore`).
- The part's name is the step's constant's in lowercase (`cstep::STICKS`
  is `sticks`, `kstep::LENGTH` is `length`) or the tab's or category's
  name as the app names it.

### 1.2 From where the person is to the section

The app works out the key from what it shows, in one function per
product that matches on its `Page` and fails to build when a page is
added: `guide_key` in `app/products/faraday-device-product/src/guide_key.rs`
(the Demo's own match, in `faraday-online`, over its pages). The pages of
the device's areas, Vaults and Settings name their keys in
`faraday_device::frame` (`page_key`, `vaults_key`, `settings_key`), so the
two products share them; a flow's step is named by `StepFlow::guide_part`
of its feature (`create.kind`, `backup-flow.where`, `spend.transaction`, `seed-check.result`); the areas hand the open flow's step up, and the backup flow names the section of its kind (wallets, GPG restore, Secure Boot). It is a lookup, done when the guide is opened or the step
changes, never while drawing. The Guide opens at that section and scrolls to it, in the sheet and in the pane alike (`ViewOrder::Reveal`, carried out by the runtime).

- **The open step.** In a flow, the section is the open step's: card 1
  of Make a new wallet opens `create.kind`, card 5 opens that card's
  section. A step that is closed and reopened by Change opens its own
  section, not the flow's first.
- **Fallback.** A part with no section opens its place's lead section;
  a place with no page opens the guide's contents (§4.3). The guide
  never opens empty.
- **Kinds of the same step.** Where a step offers different choices by
  what was chosen before (Keys for a single key and for a multisig),
  the section says both, each under its own bold name; there is no key
  per kind.
- **Practice.** The guide is the same in Practice. The page `mode`
  says what Practice does and does not make; where Practice dims an
  action, the place's section for it says so in one line. 

### 1.3 What holds the keys true

- A test walks every page (`every_page_names_a_section_the_guide_holds`
  in the device product) and fails where the key the app works out has
  no section; the fallback is held by its own test. The steps' keys are
  held by the guide lint (`check_part_keys` fails a `guide_part` that
  names a key no page holds); a step a flow does not name falls back to
  its place (Add a key's Entry, Randomness, Files, the vault pages, Check,
  Settings, the backup plan and its items, the wallets list; Choose
  in the nonce check, Read in Krux, Words in Lightning, Result in
  Invoice).
- The guide lint (`tools/lint-guide.py`) fails a key written twice,
  a key no place reaches (read from `guide_key` in
  `core/faraday-guide/src/guide.rs`, a path next does not have, so that check
  does not run yet), and a `Screen` or Starter page that no page names and the
  guide's list of places still to write does not list. That list only
  shrinks. A Starter page is a variant of the Starter's `Page` or of a
  feature's `Page` it carries; one of `main`'s Starter not on `next` yet
  is a `starter-page:` line of `tools/lint-guide.allow`, which fails once
  the page is ported.

## 2. What a section holds

- **The choices on that place**, each under its name in bold as the app
  shows it (the lint holds every bold name to an `en/` string): what
  choosing it does, what it makes, what it needs and what it rules out.
- **Why a step asks for something**, in one sentence, where the person
  must act on it: the Bring in the sticks step says that the vaults are
  written to the sticks in this step, so each stick must be attached
  here, and that a stick brought in later is checked before the keys.
- **A concept only as far as a choice needs it**: Words (BIP-39) and
  Shares (codex32) say what each backup is on paper and how many pieces
  rebuild the key, not the history of either standard.
- **Nothing else**: no theory beyond the choice, no reassurance, no
  advice that is not a fact of the choice, no account of how Faraday
  was built. Where a fact belongs to no place, it is About's (§5.4) or
  it is left out.

**Length.** A lead section is at most two sentences. A part's section
is at most 150 words, and one choice at most 40; a place whose section
would need more splits it into parts. The lint holds the bound.

**The text rule.** Plain statement of fact, with no metaphor and no
flourish. A section speaks to the reader where that is the plain way to
say what to do ("Choose how many words the key has", "write each share
down before the next"), and states a fact as a fact everywhere else. It
says what the step is for before it lists the step's buttons. The guide
is the one place a working screen's explanation lives; a working screen
still carries labels, values and actions only (DESIGN §2; F112's tooltip
is the one short exception on a screen).

The rule line in CLAUDE.md:

> Every user-facing string is in `core/faraday-strings/src/en/`,
> except the guide (`docs/guide/`, read into the app as written) and
> the self-test's check names (`core/faraday-selftest`). Text in the
> product is plain statement of fact, never mannered prose; a working
> screen carries labels, values and actions, never an explanation: what
> a place's choices mean is its guide section, what Faraday is and its
> notices are About.

## 3. The source

The guide's text is Markdown, one file a place, edited where it is read:
`docs/guide/<place>.md`, and `docs/guide/starter-<place>.md` for the
Starter's. The guide's contents, in reading order, is the guide's own
index page in `docs/guide/`. A page:

```
# Make a new wallet

**Kind:** Reference
**Screen:** `Create`
**Key:** create

One card per step, from the kind to the first addresses. The wallet is
made at **Make the wallet**.

## Bring in the sticks

**Key:** create.sticks

**Bring in the sticks** ...
```

- The header lines are the lint's;
  the app reads the title, each section's heading, key and paragraphs,
  and the bold spans, which it draws in the medium face.
- The app reads the files when it is built, (`include_str!` in `core/faraday-guide/src/lib.rs`),
  parsed once at first use. Nothing is generated into Rust: there is no
  second copy to keep in step.
- The pages are English, as every string is.

### 3.1 The glossary and Words on this page

`docs/guide/glossary.md` is the glossary: one page, one section a word
(`## Seed`, key `glossary.seed`), each a plain definition of one or two
sentences of a word Faraday uses in its own way. Its keys are the
anchors the app opens the page at. It is in the contents under First
start, and Find in the guide finds a word by its heading.

A page whose screen uses some of these words names them in one header
line under its `**Key:**`, `**Words:** seed, key, vault`: the words'
names as they stand in the glossary's keys, in the order the page lists
them. The app draws the line under the lead as **Words on this page**,
one full list row a word (Material's list item, `Action::GuideWord`)
whose press shows the word's definition; Back returns to the page.
No definition is written twice, and a page whose screen uses none has
no line. The parser reads the line once, with the pages
(`GuidePage::words`, resolved to places in `faraday_guide::glossary`),
and `tools/lint-guide.py` fails a name the glossary does not define and
a Words line in the glossary. The Starter's pages carry none.

Find a tool, on Tools, and Home's search also offer the words whose
heading holds every word typed, under **Words** after the settings
(`tools::search::Hit::Word`); a press opens the guide at that
definition.

## 4. The button and the guide's screen

Checked against Material 3's pages on m3.material.io:

- Top app bar, Guidelines (trailing actions, the overflow menu):
  https://m3.material.io/components/top-app-bar/guidelines
- Icon buttons, standard, with a plain tooltip naming the action:
  https://m3.material.io/components/icon-buttons/guidelines
- Tooltips, plain: https://m3.material.io/components/tooltips/guidelines
- Bottom sheets: https://m3.material.io/components/bottom-sheets/guidelines
- Side sheets: https://m3.material.io/components/side-sheets/guidelines
- Supporting pane, canonical layout:
  https://m3.material.io/foundations/layout/canonical-layouts/supporting-pane
- Tabs, primary: https://m3.material.io/components/tabs/guidelines
- Lists: https://m3.material.io/components/lists/guidelines
- Navigation rail: https://m3.material.io/components/navigation-rail/guidelines
- Material Symbols, `help`: https://m3.material.io/styles/icons/overview

### 4.1 The button

**Guide** is the button's name: its tooltip and its ⋮
row read "Guide" (`tip_guide` and `bar_menu_guide`). It is Material's standard icon button with the `help` symbol
(`Icon::Help`, drawn as Font Awesome's circle-question, the icon face's form
of Material's `help`), in a 48 dp target (44 dp on the Pi's panel, F188), with no selected state.
It stands on every page that has a place in the guide (§1.2: every
page, once every place has its page; a place still to write opens the
contents), and on every step of a flow.

| Where | The button |
|---|---|
| The Pi's panel (compact, short, 359 × 479 dp) | On the bar right of the page's name, as the old ? was; where the tools and the mode pill would reach Back's target it goes into the ⋮ after **Cryptography** (LAYOUT §8, `docs/CRYPTO-LEARN.md` §8.3). Home's menu lists **Guide** where it lists Learn. |
| Compact (480 × 640, a narrow window, a 7-inch panel in portrait) | On the top app bar, by the same rule. |
| The stick at 1024 × 600 and other expanded windows; medium | On the top app bar; **Guide** in the rail under the divider, in Learn's place. |
| Large (Faraday Demo's 1280 × 800) | On the top app bar; **Guide** on the expanded rail, in Learn's place. |
| Where the menu pane keeps 560 dp beside the guide (1776 dp with the sidebar) | On the bar and the expanded rail; it opens the supporting pane (§4.2). |

The rail's and the menu's **Guide** opens the guide exactly as the bar's
button does, at the place's section: it is no destination of its
own (it has its place in the rail and Home's menu). Its icon is `Icon::Help`.

The button opens the section of the step that is open. Nothing here moves the step rows.

F1, the help key, does what the button does: where the guide is not up it opens it at the open step's section in the window's own room, and where it is up it puts it away (the sheet back to the strip it came from, the strip away, as Done and the button do). It works with a text field focused, over every page but under a frame sheet (a warning, the lock, a sheet of the frame), and in both products.

### 4.2 The guide's screen

The guide's sheet and pane (DESIGN §4.12, Explainer; LAYOUT §6):

- **Where the pair does not stand** (one column: a compact window and the Pi's
  panel, and a rail window under 1112 dp), a sheet over the page, as a sheet is
  (the window's width less its margins on a compact window and the Pi's
  panel; the reading column, about 70 characters, from medium up). Its
  tabs (where there are any) stand at its head, no heading; at its foot
  **Done**.
- **Where the pair stands and the menu pane keeps at least 560 dp beside the guide**
  (1776 dp of window with the sidebar and the 480 dp session pane, one rule in place of the
  thresholds of 1536, 1600 and 1920 dp), the supporting pane at the right, 400 dp,
  beside the menu pane, whose right edge and centred column move left by its width and the gap
  as it comes (the session pane stays; F350, LAYOUT §6); its header row holds
  the close button, no heading.
- **Where the pair stands and the menu pane would keep less**, a side sheet over
  the right of the menu pane, 400 dp, sliding in from the window's right edge as
  Material's side sheet does, the modal one: a scrim over the rest, closed by the scrim, Escape, its close button and the ? again, with the same header and close button.
- **What it shows.** The place's page, its title in Title L pinned under
  the tabs (it stays on screen wherever the page is scrolled, the text
  scrolling under it, and the page does not draw it again at its top), its
  sections' headings in Title S, their text in Body M, opened scrolled
  so the place's section is at its top (the page's other sections above
  and below it, reached by scrolling). The section opened is not
  marked: it is the one at the top. The scrollbar is always shown, at any
  position, so a reader partway down a page sees the page goes on above
  (F308); it does not fade as other pages' do.
- **Tabs only for Cryptography.** Where the place offers a cryptographic
  action, primary tabs stand under the head: **Guide** and
  **Cryptography** (`docs/CRYPTO-LEARN.md` §8.2, its How tab, otherwise
  unchanged). The guide's button opens the Guide tab, the bar's
  **Cryptography** the Cryptography tab. There are no tabs per page.
- **Following the step.** While it is open, a sheet's page and a pane's
  page follow the step and the screen: a new step
  scrolls to its section; a new place opens its page.
- **Moving between sections and places.** Scrolling moves between a
  place's sections. **Contents**, a text button at the foot of the page
  (beside **Done** in the sheet), opens the contents (§4.3).
- **Back.** On the place's page, Back (the chevron, Escape, the mouse's
  back button) closes the guide (F77: the screen under it keeps its state, and Back
  over the screen reopens the sheet). On a page opened from the
  contents, Back returns to the contents, then to the place's page.
- **Staying open.** The pane and the side sheet stay open across pages and flows until it
  is closed; it has no pin (LAYOUT §6).
- **Nothing on it is acted on** but scrolling, Contents, the pages it
  lists, the tabs and closing it. It never starts or changes
  anything in the app.

### 4.3 The contents

A list of every page, in the reading order of the guide's index (§3),
under the index's group headings (Get Faraday, First start, Keys,
Backups, Wallets, Spending, Vaults, Tools, Settings, the Starter):
Material's one-line list items, the page's title, a press opening that
page at its lead section. The place the guide was opened from is
listed first under **Here**. The contents is the only way from one
place's page to another's; the guide does not link between sections.

**Tips** is a page of the First start group, after Home. It is no screen's place: Home's fourth
first action opens the guide at it (`docs/guide/tips.md`, key `tips`; the composite's `GuideAt` with
`faraday_device::frame::TIPS_KEY`), where the guide opens for any place.

At its head is **Find in the guide**, Tools' search field: every word
typed must be in a page's title or one of its headings, and the list
narrows to the pages that match, the keys going into the field as they
do on Tools (Material 3 Search). With no match the list says so and a
**Clear** button empties the field. Opening the contents again starts
with the field empty.

Pressed on Home with nothing loaded (no key, wallet, vault or file) and
no flow under way, the guide opens the **First start** page, listed first
in the group of that name, in place of Home's page; with anything
loaded it opens Home's page.

### 4.4 Links into the guide from a working screen

A working screen opens the guide only through the button and the rail
entry, with one exception that names a section: the Starter's Keep data
opens its section.
The Starter's links to the guides for starting a computer (§6) are
the start guides' own.

## 5. Learn's place

### 5.2 The code

- **`core/faraday-guide`** is the guide's crate: the pages read from
  `docs/guide/`, the Cryptography blocks and the maker table.
- **`src/how.rs`** (generated by `docs/crypto/gen.py` from
  `docs/crypto/actions.toml`) is the Cryptography tab's blocks, by
  screen. It has no page per action and no page lookup: a block is
  reached from the screens that offer it (`screens`), never from a page.
  The manifest has no `learn` key; the website's `/cryptography` reader
  lists it as allowed only.
- **`src/block.rs`** is the type `how.rs` is generated into.
- **`src/construction.rs`** and `how.rs`'s `CONSTRUCTIONS` (the
  accounts of a format several actions share, F190) are drawn on the
  Cryptography tab after the blocks of the actions they belong to, and
  on `/cryptography`. A construction names its actions, not a page.
- **`MAKERS`, `guide_id`, `guide_address`, `GUIDES`** are the start
  guides' table and addresses, in **`faraday/faraday-starter/src/start_pages.rs`**.
- **`faraday/faraday-core/src/guide.rs`** is the guide's state: it
  works out the key of §1.2 (`guide_key`, in the products); it holds the sheet, the pane
  and the How tab. A page has no ticked steps and the Spend tab
  no step-by-step row (the guide acts on nothing, §4.2).

### 5.4 About

About (Settings' last section in Faraday, Home's About row in the Starter)
stays what it is: the version, the facts of the build, the self-test.
It holds the notices a Learn page carried: the codex32 booklet's MIT
notice (F93). What Faraday is, for a person who asks, is its first line,
as now.

## 6. The Starter

- Its destination **Guide** (`help`) lists the contents of the
  Starter's pages, then the start guides under their heading, then
  Faraday Demo's (the held app's guide).
- Its pages inside a task (What to write, Which stick, Confirm, Keep
  data, Start this computer from the stick) carry the Guide button on
  their top app bar, left of Cryptography's button, opening a sheet in
  the Starter's look (`faraday_ui::sheet::scroll_sheet`), as its Cryptography sheet
  is (`docs/CRYPTO-LEARN.md` §8.4), at the page's section, on the bar at every
  size (those pages carry no ⋮).
- Faraday Demo inside the Starter has the guide as Faraday has it.

## 7. One guide, in the app; the website points to it

The guide is the app's alone (F247). The website does not show it or
keep a second account of the screens: its `guide/` page says the guide
is in the app, opened with the Guide button at the screen and step the
person is on, and links the guides to starting a computer from the stick
(`start/`), which stay the website's. The walkthroughs, the screen
pages, GUIDE.md and the pictures are history (`docs/history/`), not
published.
