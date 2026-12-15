# Faraday's documents

**Kind:** Reference

Where to look for what. Open this first, then only the section you
need. Each document's header says what kind it is:
- **Reference** describes what is built and true now.
- **Spec** is a feature's design, not built or partly built; its
  `**Open:**` line says in plain words what is not built. It carries no
  work list (F214).
- **Record** is kept as written: the decisions.
- **Migration**, in `docs/plan/` and `docs/migration/`, holds the facts and plans about moving
  `main` to `next`; its folder gives the kind.
- **History**, in `docs/history/`, describes how things were built and
  the tree as it was. A section moved there leaves its heading and one
  line naming where it went, so a cited section number still resolves. Documents deleted from `docs/history/` are kept at the git tag `history/docs-2026-11`.

`next` is built to the spec, in the layers below. A
document not yet on `next` is cited here as "on `main`": read it at `main`'s frozen commit
`d89dde5de` (`git show d89dde5de:<path>`). The documents copied from `main` that describe features
not yet ported are Specs, and their `**Open:**` lines say what is not built on `next`.

## What the spec is

The spec is all of the documents below together, not one document; each layer answers its own
kind of question. It describes Faraday as it is and as it is to be, so a change to Faraday changes
the spec in the same commit:

| Layer | Where | What it decides |
|---|---|---|
| The architecture specification | `docs/spec/`, sections 01 to 10 (its `README.md` lists them) | How `next` is built, for every feature: the layers, the port, the application layer, presentation and the UI kit, the runtime, the products, the tests, the conventions, the crate manifest and the migration method |
| Feature and area documents | the documents under "Every document" whose kind is Spec or Reference (`docs/KEYS.md`, `docs/VAULT.md`, `docs/BACKUP-FLOW.md`, `docs/DESIGN.md` and the rest) | What each feature or area does: its screens, rules and refusals; each `**Open:**` line says what of it is not built on `next` |
| Decisions | `docs/decisions/`, indexed in `docs/DECISIONS.md` | Why, and the owner's calls; F336 onward are `next`'s own |
| The working rules | `CLAUDE.md` | How anyone changes the repository; where it and `docs/spec/08-conventions.md` differ, `CLAUDE.md` is the rule |
| Migration | `docs/plan/`, `docs/migration/` | Moving `main` to `next`: the plan, the mapping, the inventory and the parity list; they go to `docs/history/` at the cut-over (`docs/plan/CUT-OVER.md` §1.3) |

"Spec" is also a document's kind (a design not wholly built, with its `**Open:**` line); "the
architecture specification" names `docs/spec/` alone.

Where two layers of the spec disagree: on how something is built (the layers, the port, the kit, the runtime,
the tests), the architecture specification wins; on what a feature does (its screens, rules,
refusals and wording), the feature document wins; a newer decision wins over both until they are
brought into line with it. The change that finds a disagreement fixes the document that lost.

## By question

| Question | Look in |
|---|---|
| How is `next` built: its layers, port, application, presentation, runtime, roots, tests, conventions and manifest? | The architecture specification: `docs/spec/README.md`, then the one section; the plan behind it, `docs/plan/ARCHITECTURE-PLAN.md` |
| How does `main`'s code and each of its files become `next`'s, and what is done? | `docs/spec/10-migration.md`; `docs/migration/mapping.toml`; `python3 -I -B tools/migration.py done` |
| What runs on the device, as whom, and what can each part reach? | `docs/SECURITY-MODEL.md` |
| Which kernel patches does each image carry, why, and at what cost? | `docs/KERNEL-PATCHES.md` |
| Which standard does each wallet kind, key method, format and tool follow, how fully, and where did Faraday decide for itself? | `docs/STANDARDS.md` |
| Which code computes cryptography, and what checks it? | `docs/AUDIT.md`, then each crypto crate's README (`core/faraday-bip/README.md` and the others) |
| Why does Faraday write a piece of cryptography itself rather than take a library, and which libraries does it not establish? | `docs/ESTABLISHED.md` |
| Why is something the way it is? | `docs/DECISIONS.md`, the index; then the one decision, `docs/decisions/F<n>.md` |
| What does the in-app guide hold, how does it open at the step the person is on, and what replaces Learn and the website's walkthroughs? | `docs/GUIDE-IN-APP.md`; the decision, `docs/decisions/F247.md` |
| How does a person use Faraday, step by step, with the screens? | the guide's pages, `docs/guide/<place>.md` (`docs/GUIDE-IN-APP.md`) |
| What does a word Faraday uses in its own way (key, seed, plan, place, seal, vault, quorum) mean? | the guide's glossary, `docs/guide/glossary.md` (`docs/GUIDE-IN-APP.md` §3.1) |
| What does a screen look like, and what is it made of? | `docs/DESIGN.md`; the Starter's screens, `docs/STARTER.md` §3 |
| What happens, step by step, in a flow? | `docs/FLOWS.md`; backups, `docs/BACKUP-FLOW.md`; spending, `docs/SPEND-FROM-BACKUP.md` |
| How does a step flow show one step at a time, fade between steps and list Your choices? | `docs/FLOW-CONTAINER.md`; the decision, `docs/decisions/F296.md` |
| Where do a page's panes stand, and how long does a change of page take? | `docs/HUB-LAYOUT.md`; the decision, `docs/decisions/F322.md` |
| How are codex32 shares made, checked by hand and repaired? | `docs/CODEX32.md` |
| How is a lost GPG key restored from its paperkey? | `docs/GPG-PAPERKEY.md` |
| How is a vault stored? | `docs/VAULT.md`, the KDBX vault (F190); the passphrase in NFC and the seal count are in it (§3, §11) |
| What is the proposed small encrypted format (a 25 × 25, 29 × 29 or 33 × 33 QR code, or 36, 48 or 56 words), offered for outside review? | the ACE specification, in its own repository: `https://github.com/bitcoinpasada/acenv`, `ACE.md` (F264) |
| What is in the KeePass (KDBX 4) file Faraday writes? | `docs/VAULT.md` §8: an export is a vault of one entry |
| How does Faraday read and write Krux's encrypted codes, and what are their trade-offs? | `docs/KEF.md` |
| How does data move by QR code, and how is a code scanned? | `docs/QR.md` |
| What does each scanner do with each kind of code, and with one read in the wrong scanner? | `docs/SCANNING.md` |
| Which other wallets' files and codes does Faraday read and write? | `docs/INTEROP.md`, `docs/WALLETS.md` |
| How does the Starter write a stick and start a computer from it? | `docs/STARTER.md` |
| Did a signing device do only what it was asked? | `docs/SIGNER-CHECK.md` |
| What does Check a timestamp take and show, and what does a proof prove? | `docs/DESIGN.md` §5 (`OtsCheck`), `docs/decisions/F230.md`, `docs/guide/ots-check.md` |
| What does My seed makes my wallet take, show and keep? | `docs/FLOWS.md` (My seed makes my wallet), `docs/DESIGN.md` §5 (`SeedCheck`) |
| What does Read a Bitcoin Core wallet take and show, and what does it check? | `docs/DESIGN.md` §5 (`CoreWallet`), `docs/decisions/F229.md`, `docs/guide/core-wallet.md` |
| What does Decode a Lightning invoice show, and how does it open? | `docs/DESIGN.md` §5 (`Invoice`), `docs/SCANNING.md`, `docs/guide/invoice.md` |
| How do two PSBTs differ, and does a replacement only raise the fee? | `docs/COMPARE.md` (the rules); `docs/SIGNER-CHECK.md` §11, where they are shown |
| What does the Check place list, and where is it in the navigation? | `docs/DESIGN.md` §5 (`Check`), `docs/decisions/F255.md` |
| What does Check an address show for a found address and for a miss? | `docs/DESIGN.md` §5 (Check an address, The result), §4.5 (Whole string); the search, `docs/QR.md` §2 |
| What does Check a signer show, and how does it open? | `docs/SIGNER-CHECK.md` (§3, the flow), `docs/guide/signer-check.md` |
| How does a person check that a seed makes their wallet (My seed makes my wallet)? | `docs/FLOWS.md` (My seed makes my wallet), `docs/DESIGN.md` §5 |
| How does a person make a wallet at a path they found in Explore, or from an address the address check found in a key's account? | `docs/FLOWS.md` (Explore, Make a wallet at the path), `docs/DESIGN.md` §5 (Make a wallet) |
| How does a person check a multisig setup (its quorum, checksum and cosigners, and which cosigner a seed is)? | `docs/FLOWS.md` (Check a multisig setup), `docs/DESIGN.md` §5 (`MultisigCheck`) |
| How does text get larger for people who need it? | `docs/TEXT-SIZE.md` |
| Where does the caret go in a text field, and how is it moved? | `docs/TEXT-CURSOR.md` |
| How is a screen laid out at each window size, from the Pi to a monitor? | `docs/LAYOUT.md` |
| What does Home show at each size, and in which order do the destinations stand? | `docs/HOME.md`; the layouts' rules, `docs/LAYOUT.md` §3, §4 |
| How does Home's card list what is loaded, in which groups, and where does each row's button stand? | `docs/SESSION-PANE.md`; the decision, `docs/decisions/F323.md` |
| How is "This session" to become the one pane of what is loaded on every page and in every flow, with section cards, panes and slower motion (not built)? | `docs/WORKSPACE.md`; the decisions, `docs/decisions/F316.md`, `docs/decisions/F317.md`, `docs/decisions/F318.md`, `docs/decisions/F319.md`, `docs/decisions/F320.md`, `docs/decisions/F322.md`, `docs/decisions/F323.md`, `docs/decisions/F324.md` |
| Which way up is a 7-inch or 10-inch panel, and how are its screen and touch turned? | `docs/ORIENTATION.md` |
| How does Faraday Demo show its screens at another screen's size? | `docs/DESKTOP-HOST.md` §10 |
| What stands outside the app on Faraday Demo: the sticks, the size, Practice's aids? | `docs/DESKTOP-HOST.md` |
| How are the themes' colours made, and which colour role does each component take? | `docs/THEMES.md`; `docs/DESIGN.md` §3 |
| Can a person add their own randomness, and when is the stick's kernel ready? | `docs/OWN-RANDOMNESS.md` |
| How does a seed change form and stay the same wallet? | `docs/SEED-CONVERSION.md` |
| Which forms does a key come in, and where is each form's name, typing, scanning, passphrase, copies and check described? | `docs/KEY-FORMS.md`; the decisions, `docs/decisions/F299.md` and `docs/decisions/F300.md` |
| Which boards, platforms and screens does Faraday run on, with which layout, and which were considered? | `docs/HARDWARE.md` |
| Which image does each piece of hardware get, and how does a person choose and check it? | `docs/IMAGES.md` |
| What are TOTP codes and the clock? | `docs/TOTP.md` |
| How do I build Faraday, check it, reproduce a release, or try it on my own hardware? | `docs/DEVELOPING.md` |
| What are Practice and the developer builds? | `docs/DEMO.md` |
| Why is a flow fast or slow, and how is costly work kept out of drawing? | `docs/SPEED.md`, `docs/COMPUTE.md` |
| How does Faraday keep a secret from being left behind? | `docs/KEYS.md` (where secrets live and wipe), `docs/SECRET-LEAKS.md` (the tests that find a copy), `tools/README.md` (which lint holds it) |
| Which thread does costly work run on, and what does a screen do while it runs? | `docs/WORKERS.md` |
| How does a frame reach the panel at its refresh rate: a scroll step, the cores, the panel's conversion and write? | `docs/FRAMES.md` |
| What could still make drawing cheaper, how much, and what was looked at and left? | `docs/DRAW-COST.md` |
| How do the modes, Practice and its samples work? | `docs/MODES.md` |
| How do scrolling and motion work? | `docs/MOTION.md` |
| Why is a dependency there? | `docs/deps/<crate>.md`; how they are checked, `docs/deps/README.md`; the policy is DECISIONS F71 |
| Which tool or lint does what, and which lints do not pass on `next` yet? | `tools/README.md` |
| What must change with what? | `docs/IMPACT.md`; the registry itself, `tools/impact.toml`; which lint holds what, `tools/README.md` |
| What is run before a release, and which parsers are fuzzed? | `tools/README.md`, "Before a release"; the fuzz targets are not on `next` yet, so which parser each feeds is main's fuzz/README.md and faraday/fuzz/README.md (on `main`) |
| For each cryptographic action, which standard, code and checks, and how does a screen show it; what fails `just lint` when one is added or changed? | `docs/CRYPTO-LEARN.md` |
| Where are keys held, and how do they leave? | `docs/KEYS.md`, then `docs/AUDIT.md` §2 |
| What is planned and not built? | each Spec's `**Open:**` line (the Specs are listed below) |
| How do I submit an audit, or an outside review of one of Faraday's own specifications? | `docs/AUDIT-SUBMISSIONS.md`; the own specifications, §10 |
| How do I report a security problem? | `SECURITY.md` |
| What are the rules for changing this repository, and how do I send a change? | `CLAUDE.md`, `CONTRIBUTING.md` |
| What did an earlier plan say? | `docs/history/decisions/` for the retired decisions; deleted documents, build logs included, are at the git tag `history/docs-2026-11` |

## Every document

Generated from each document's header (`python3 -I -B tools/docs-index.py write`); change the header, not this list.

<!-- docs-index: begin -->

**Reference**

- `docs/CROSSCHECK.md`: A second implementation of each cryptographic step.
- `docs/HARDWARE.md`: Hardware: boards, platforms and screens.
- `docs/IMPACT.md`: Impact: what a change brings with it.
- `docs/KERNEL-PATCHES.md`: The kernel patches the images carry.
- `docs/README.md`: Faraday's documents.
- `docs/SECURITY-MODEL.md`: Security model.
- `docs/VAULT.md`: The Faraday vault.

**Spec**

- `docs/AT-LOCK.md`: What holds a secret: one rule for clean, the idle lock and Lock. Open: the carry entries spec 05 §7.4 names as not ported (the plan's seal lines the vault summaries feed, the checked wallets; the summaries carry each vault's highest seal count seen); the idle lock's guard that holds off the power-off while a flow screen is up; the Secure Boot reminder and the BIOS key row of the Power sheet.
- `docs/AUDIT-SUBMISSIONS.md`: Audits: the request, the submission and the record. Open: the Audits page showing §10's outside reviews of Faraday's own specifications.
- `docs/AUDIT.md`: What is cryptography, and where it lives. Open: the files it cites in main's `faraday-core` are not on next yet and resolve at main's frozen commit (DOC5); its sections about an app screen wait for that feature; the Starter's image writing and its BitLocker recovery key (§4) are not ported.
- `docs/BACKUP-FLOW.md`: The backup flow. Open: Restore's vault question; Make a new wallet asks its vault question first, always, with the warning, but opening a vault on a stick from it, Lock and start again and the resume after a lock are not built (§10.2, §11, F351); the backup flow's cards each ask one thing already; the loaded wallets and sticks a card lists stand inside Your choices under the choices made once F351 is built (`docs/FLOW-CONTAINER.md` §8.1); §18.4's sheets and small-panel page (its Open line); main's text, not yet checked against next's features except §18.4 and §18.5: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/CODEX32.md`: Codex32: making, checking and repairing shares. Built on `main`.
- `docs/COMPARE.md`: Comparing two transactions, and the fee bump. Built (F233, F270): the rules in `core/faraday-psbt` (`diff`, `bump`), the files that count and the judging in the nonce check part (`app/parts/faraday-nonce-check`, `compare.rs`), the words and blocks in `faraday_present::fee_bump`, on Check a signer's Result and on Sign a transaction's review.
- `docs/COMPUTE.md`: Compute: costly work takes a token. Open: the desktop adapter (its sticks listing) and the disk process (its pictures thread and serving loop) mint tokens of their own that no rule of this document licenses; `costs-lint` (which lists the runtime's two mint sites, `Runtime::new` and the pool's lane threads) holds them at a count for each crate in `tools/costs-lint.json`, which only falls.
- `docs/CRYPTO-LEARN.md`: How Faraday does it: one manifest for every cryptographic action. Open: the manifest names `next`'s paths, and the code not ported yet in each action's `[action.on_main]` table, checked at the tag (schema 6, MG10, `docs/spec/10-migration.md` §8); the prose that still describes `main`'s `faraday-core` (§4's counts, §9.1's test, §12) resolves at `main`'s frozen commit (DOC5); its sections about an app screen wait for that feature.
- `docs/DEMO.md`: Practice, and Faraday Demo for developers. Open: main's text, not yet checked against next's features: Faraday Demo is built on next by `just faraday-linux-bin`, its Windows recipe `just faraday-windows-bin` has not been run yet, it has no dev build yet, the Starter is not built, and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/DESIGN.md`: Design system. Open: the one Your choices and the one question a step of F351 (a pick, a take-away or a scan standing in Your choices; a card that stacks several questions; `docs/FLOW-CONTAINER.md` §8.1); the Guide's Cryptography tab and its row of the components (`docs/CRYPTO-LEARN.md` §8), not built; one sign for each kind of press (F332: §4.8's facts, §4.13's kinds, §4.16's boxes), not built; the one pane shape (F350: two full-height panes in fixed places, no layout setting, the guide beside the menu pane or as a side sheet, the fades) and Home's menu pane with its four first actions, not built.
- `docs/DESKTOP-HOST.md`: Faraday Demo as a simulator: the host. Open: built: the host scheme (`Theme::host`, the strip's and menus' colours), the strip's menus (280 dp, 48 dp rows, in over medium 1 and out over short 3, at once under Reduce motion, scrolling inside the room above the strip under the wheel and a finger, Escape and a press outside closing them), the strip's row panning under the wheel and a finger beside its two arrows, the focus border round the app's frame in This window (2 dp, over short 4, from the window's `Input::Focus` and the pointer on the strip or a menu) and the accent edge of a file dragged over the window (over the whole app frame above the strip), and the preview (§10: the size chosen from the Size menu lays the app out at that size in its own canvas, placed centred above the strip at its own pixels inside a 24 dp margin or scaled down by `Canvas::place_scaled` where the window is smaller, with the host's surface round it, the focus border just outside it and the strip at the window's width; the pointer is carried into the frame's pixels and a press begun inside follows it to the frame's edge; the size stands across a lock, and the Size menu's rows and the Size button name each size's resolution in pixels (§10.1: `PREVIEW_PIXELS`, This window's from `Preview::window`); `--panel` offers none: `Root::host`, `faraday-runtime`'s `host.rs`).
- `docs/DEVELOPING.md`: Developing Faraday. Open: the recipes of the Starter's build and Faraday Demo's dev build, which are added to `build/build.just` as they are ported; Faraday Demo's tours; the Pi image has its recipes, and nobody has built them from this tree yet.
- `docs/DRAW-COST.md`: Cheaper drawing: what is left. Open: all but these changes: the shadow worked out from kept columns and rows (§5), the bands shared out by what they paint (§6), the glyph cache searched once, the glyph blit a row at a time and the clear as a copy of memory (§7), a region's rows kept only where it scrolls (§3, §10), and a fade's later steps drawing nothing and blending only the rows that differ, in bands (§6), are built and counted by instructions; every other figure is a forecast reasoned from the code and from the measurements of `docs/FRAMES.md` §1 and §7, to be timed as `docs/SPEED.md` §7 says before a change is made.
- `docs/ESTABLISHED.md`: Established implementations first. Open: the files it cites in main's `faraday-core` are not on next yet and resolve at main's frozen commit (DOC5); its sections about an app screen wait for that feature.
- `docs/FLOW-CONTAINER.md`: One flow container: the step-flow template. Open: the flows other than Vanity still write their own Back and Open (below, Which steps are done; `lint-layers` counts them per crate, so a new flow cannot choose it); what a flow gives the pane (the take-away's refusal reasons); the sheet's fade; the list of loaded wallets the Back up chip's press opens; the flows still drawn as pages; the one Your choices that F351 sets is built in the container (the pick and the take-away stand inside it under the choices made, a key taken is a row under its slot that a press reopens, a Back or a row that would clear work asks first, the pair stands at the session pane's and the menu pane's places with the divider centred and `FLOW_DIVIDER_CLEAR` clear on each side) and used by Make a new wallet's Keys step alone: every other flow still stacks several questions in a card, the scanner does not yet stand inside Your choices, a nested flow's questions are not yet rows under their slot, defaults are not yet rows, and no flow but Make a new wallet declares what going back would clear (`StepFlow::loses`).
- `docs/FLOWS.md`: Flows. Open: F358's endings: Done still goes to where the flow was opened from or to what it made, and no flow called by another is told apart; F357's endings: no row is marked where a key, wallet, PSBT or file arriving lands (but Home's Scan's: a seed, a wallet description or a PSBT it reads lands on Home with its row marked Just scanned, F356), the stick is asked out by the Pull sheet only for New key, a wallet's making and BIP-85's Load (Unlock, Add a key, the scans and a read card's way over still dim or say a line), a refusal of work under way comes as a toast, and a key typed or scanned in from Tools (Add a key, Home's Scan) or made as codex32 shares (its own Made card) ends with no Make a wallet or Another, and the result card of a key made here shows no name (`main` called it "Key {n}"; next's key add gives it none); the one Your choices and the one question a step of F351 (the Keys card of Make a new wallet and the other cards below that stack choices already made, defaults and several questions are still as `main` draws them: `docs/FLOW-CONTAINER.md` §8.1 lists each flow's questions, one a step); main's text, not yet checked against next's features (except New key's result card and Check a multisig setup): the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/FRAMES.md`: Frames: what the runtime draws, keeps and hands out. Open: The runtime builds `View` and `Show`, calls the root's frame, keeps the hit targets, the Tab order, the pointer state and the laid facts and sends the laid facts once, and runs the blends of a change of page, of sheets or of theme in bands across the cores; the painting of the kit's call list into the buffer in bands (built on the Pi alone, §1 step 4), the motion store's moves (scrolling, `Fx::View` orders, page offsets), the frames kept for fades and sheets and the hold control's completion are the kit's and wait for it (spec 04 §7, §8).
- `docs/GPG-PAPERKEY.md`: Restore a GPG key from its paperkey. Built (F169, F215): reading a paperkey and a certificate, the restore and its tests against paperkey and GnuPG in `faraday-pgp`; the restore set in `faraday-keys`; the flow and its page in `app/owners/faraday-gpg`; on `main`, the public key and the paperkey scanned as codes, and the paperkey shown as a code.
- `docs/GUIDE-IN-APP.md`: The guide: one guide, in the app, opened where the person is. Open: Not built: the guide beside the menu pane where it keeps 560 dp (1776 dp with the sidebar) and as a side sheet over it below that, in place of the supporting pane from 1600 dp and the strip below it (F350, §4.2).
- `docs/HOME.md`: Home at each layout. Open: A locked vault's Unlock with a stick in is drawn dimmed, not opening the Pull sheet (F357).
- `docs/HUB-LAYOUT.md`: The pane container. Open: F350's pane shape stands on the menu pages (points 1 to 6).
- `docs/IMAGES.md`: Images for each piece of hardware. Specified (F185, F186); on `main`, the PC's one build, the Pi's one build, the one Pi image for an HDMI screen and the 2.8-inch (its screen directories, overlays, boot script and kernel options) and the release's files and image list built.
- `docs/INTEROP.md`: Interoperability with other wallets. Tested on `main`; §2 lists what works there; §5 is built; of Electrum seed words, Add a key takes them on `next`, **Load its Electrum wallet** is built, and Back up checks a copy of the words and the extension by typing them back (`docs/KEY-FORMS.md` §8.4).
- `docs/KEF.md`: KEF: Krux's encrypted code, read in full and written in two versions. Open: the Make card of the Krux codes tool stacks the passphrase, the options and the act (F351, `docs/FLOW-CONTAINER.md` §8.1); On `next` the Krux codes tool (`app/features/faraday-krux`) reads codes and seals them in Tools; not built are its Generate with dice, Check my code and saving the code to the Outbox, the Contents pick of a wallet, typed rounds and label (section 09's `faraday-krux` row lists the rest), the seed's Krux item of the backup checklist with its stick files and the code on Paper (§15.1, which waits for the backup flow's stick writes), and the Krux code forms of Add a key and of My seed makes my wallet.
- `docs/KEY-FORMS.md`: Key forms: one registry of the forms a key comes in. Open: the ways-in component on the other openers of §4.2, which wait on screens next does not have yet (Spend's multisig sign card; each opener's matching source and Restore's Its xpub, a way the table does not list; Restore's slot's Scan, which waits on a scan that fills a slot, and its Not here, a button the flow places beside the component, not one of its ways; and the word lists, holders and Files as ways); and the ways it does not yet draw where it is (the scan on Add a key; codex32 typed and Other forms on My seed makes my wallet's Seed card, whose Scan reads a codex32 secret already).
- `docs/KEYS.md`: The key boundary: faraday-keys. Open: its sections about an app screen wait for that feature.
- `docs/LAYOUT.md`: Layout at every window size. Open: main's text, not yet checked against next's kit but for §2's rule on text at the Pi's panel, §4's Pi menu and §15's floating Scan of Home, which are built and checked, and §3's navigation table and power button, checked against the frame's one fill (`faraday_device::nav`): the pages it describes are built on next only in part (the Starter's pages are not), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/M3-CHECKS.md`: Material 3 checks: touch targets and state layers. Open: main's text, not yet checked against next's kit, but for §3's first two exceptions, which are checked: the pages it describes are built on next only in part (the Starter's pages are not), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/MENU-PAGE.md`: One menu page template. Open: Check's way back, the Wallets and Vaults pairs with every way in, are not built; Settings' cards stand in at most two columns where F350 point 6 has as many as the pane holds (`draw_cards` is built for two); Files declares the session pane's content as data (`with_files(FilesPane)`), from which the template makes the closure the pane container draws, and an open row's details still come through the page's model (`with_details`, `fill_details`).
- `docs/MODES.md`: Modes, Practice and samples. Open: main's text, not yet checked against next's features, except §3 (the pill and the mode sheet, checked against the frame's one fill, `faraday_device::nav`): the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/MOTION.md`: Scrolling, motion and appearance. Open: the owner's check on real hardware (the stick's panels and the desktop app's compositor-paced frames).
- `docs/ORIENTATION.md`: Panel orientation. Open: main's text, not yet checked against next's kit, but for §2's and §2.1's reads of the EDID and the options of the stick's panel (checked against `faraday-storage`'s `sysfs`, `faraday-paper`'s `edid` and the stick root's options): the pages it describes are built on next only in part (the Starter's pages are not), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/OWN-RANDOMNESS.md`: Your own randomness, and the kernel's at boot. Open: main's text, not yet checked against next's features: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/QR.md`: QR transfer and scanning. Open: main's text, not yet checked against next's features, except §8 item 4's picture, its Enlarge and its camera list, checked against next's scan sheet: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/SCANNING.md`: Scanning: what each scanner takes, and the way over. Open: §1's table is next's own, and its last paragraphs name the scanners no feature asks yet (Files' and Tools' Scan a QR code, Restore's seeds card, Add a key's form scans, At a glance's Scan my copy, Restore a GPG key's Scan the public key, Transfer's camera), the three asked wider than this document gives them (Create's Scan its xpub, What do you have?, the codex32 copy check), and Home's Scan, which takes on next only the kinds `Home`'s row lists (a seed, a wallet description, a PSBT) and names every other on its line with the camera on, where §4.2 and §5.4 give each a destination: a master xprv, a Krux code, a share and the kinds that are files, answers or steps do not yet end on Home (F356, §5.4), and the seed sheet's It is a Seed XOR part closes the sheet and opens nothing (§6); a read card's Add this key with a stick in is dimmed rather than opening the Pull sheet (F357, §5.2).
- `docs/SECRET-LEAKS.md`: Secret leaks: tests that fail on a secret left in live memory or on screen. Open: no domain crate has its `tests/leak.rs` yet, so no secret type is tested to wipe on drop (§1 point 3); nor has the stick adapter, for its frame copies at exit; the leak crate's match over the device composite's features (§4) is not written, so a feature can hold a secret with no flow; ten reveals have no flow yet and are named in `lint-leak-reveals`' list of gaps; the screens check runs only over the tours written, and only the settings tour is; `lint-secrets` and `costs-lint` (§6) run in `lint-carried` and do not pass on next yet.
- `docs/SEED-CONVERSION.md`: Convert a seed. Built on `main`.
- `docs/SESSION-PANE.md`: The session pane. Open: Just scanned stands only on the row of what Home's Scan brings in (a key, a wallet, a PSBT waiting, §1, F356), and on Home alone: no row carries Just added (F357), no landing but Home's scan names a row, and a held file has no row to mark.
- `docs/SIGNER-CHECK.md`: Check a signer. Open: the held PSBTs of Check a signer's Sent and Returned steps are rows in each step's card, not a pick inside Your choices under the choices made (F351, `docs/FLOW-CONTAINER.md` §4, §8.1); **Show as QR** on the Result (no code sheet the signing area can open is built), Sign a transaction's **Compare** (§11.2; Spend's fee bump Compare is not built), Practice's proprietary second Returned (`docs/MODES.md` §5.3: the Returned scanner hands over the clean one only), the scanners' Load sample PSBT drawn (the scan feature offers Practice's pairs, but the device composite draws no scan sheet yet, 06 §6.2), the Stick's **Bring in from {stick}** on the cards (§3), and of §12: the row's trailing text button (the kit has no list row with one, so the whole row is **Load the seed**), the sheet (**Load the seed** opens Add a key's page headed "Seed of {fp}" with its own ways in, its Scan a SeedQR not drawn) and the Result scrolled to the fact on the way back; and the empty card's stick row (the card draws "No PSBT or transaction in Files" with **Scan** and **Open Files** as the kit's empty state).
- `docs/SPEED.md`: Speed: what a frame and an event may cost. Open: The rules of §1 to §3 hold in what is built (the runtime draws only after an event and reads, draws nothing at rest however long it rests, and draws input that only moves a region once a refresh, spec 05 §2.5; the memo is `Show`'s); what a message may cost and what is drawn at rest are held by tests (spec 07 §7.3); the instruction counts and the timed late-flow session of §4 come with the screens, and the memo's store with the workers (spec 05 §6).
- `docs/SPEND-FROM-BACKUP.md`: The Spend tab. Open: the one Your choices and one question a page of F351 (page 3 stacks its ways, `docs/FLOW-CONTAINER.md` §8.1); main's text, not yet checked against next's features: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/STANDARDS.md`: Standards: what Faraday follows, how fully, and where it decides. Open: the files it cites in main's `faraday-core` are not on next yet and resolve at main's frozen commit (DOC5); its sections about an app screen wait for that feature.
- `docs/STARTER.md`: The Starter. Open: the owner's look at Home and navigation on Linux and Windows (§3.1d); keeping Secure Boot on (§7.7, D9, not built yet); the boot-partition check of a Pi card (§10.4); panel profiles (§9.3); the flows, Make, Tools and Guide as panes (§3.1d); paused by the owner, with nothing built for them: the Pi 4 and Pi 5 (§9.4).
- `docs/STICK-IDENTITY.md`: A stick that does not say it is Faraday's. Built on `main` (F174, F182): the image, the device, the Starter, the Name field, Learn and the guide (§3 to §8), with a stick Windows leaves whole (§4, §5.1).
- `docs/STICK-SETUP.md`: Sticks and vaults, laid out together. Open: the Starter's and the print templates' crates still hold `todo!()` on next, so the Starter is not built (Make a stick's flow is built, its disk calls the adapter's); the text is main's, not yet checked against next, and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/TEXT-CURSOR.md`: The caret in every text field. Open: main's text, not yet checked against next's kit: the pages it describes are built on next only in part (the Starter's pages are not), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/TEXT-SIZE.md`: Text size. Open: §1, §2, §5 and §6 are main's text, not yet checked against next's kit (but for §6's settings file, whose write is checked against `keep_settings`), and what they cite of main's `faraday-core` resolves at main's frozen commit.
- `docs/THEMES.md`: Themes on Material 3's colour system. Open: main's text, not yet checked against next's kit: the pages it describes are built on next only in part (the Starter's pages are not), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/TOTP.md`: TOTP codes and the time. Open: main's text, not yet checked against next's features: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/WALLETS.md`: The Wallets tab. Open: the checksum row's rule (§3.5, "The checksum row is the setup's own checksum where it gave one") is built in the sheet every flow and Files place (`faraday-present`'s `confirm`: `given_checksum`, `WalletConfirm::with_given`), and Make a new wallet's and Read a Bitcoin Core wallet's sheets, which are given no checksum, follow it, and the Inbox's loader and Add this wallet on Check a multisig setup's Result pass the checksum of the text they read; Restore draws no sheet (a wallet it holds back is confirmed by its Continue, its keys not shown); Sign a transaction's register sheet draws its own rows, its checksum worked out as the rule has it for a transaction; the questions of Make a new wallet one a step and the Account a row of Your choices (F351, `docs/FLOW-CONTAINER.md` §8.1); the Spend paths page on a small panel and on the chart's wallet sheet (`docs/BACKUP-FLOW.md` §18.4), the vault question asked first but its stick and its lock not built; main's text, not yet checked against next's features (the Make a new wallet part on one question a step, Your choices and Back is checked): the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.
- `docs/WORKERS.md`: Costly work off the drawing thread. Open: pictures and PDFs of secret words as a job (§6); `main`'s vault cost measurement, its one Argon2id pass whose time the unlock screens show, has no job on next; the timings of `main`'s list (§2.1) are not taken again on next's jobs.
- `docs/WORKSPACE.md`: This session as Faraday's hub: one pane of what is loaded, everywhere. Open: To build: the one Your choices of F351 (this text's pick that turns the pane into a picker and back, and its take-away that turns it into the take-away, become lists inside Your choices under the choices made; each step asks one thing); the session pane's form in Restore and Spend from a backup (only their rows are the pane's; the pane itself is not drawn there), in Save to a vault, the backup board and Silent, and the checkbox row for loaded keys where a step takes several (built for Restore's share files and for the loaded keys of its open slot; Who signs fills one key at a time, §2; Home's card in groups and its menu pane of first actions, the modes of Tools, Check and Wallets and the pick of the other flows, which declare what they take and refuse into the pane, are built, `docs/SESSION-PANE.md`), the pick becoming Your choices at the left in a flow with wide content (the wallet chip as the first row is built where the pair stands) and the backup board, the flow pair's one card there (§4, §6), and details for the key and wallet rows of Vaults' pane (§2, §7; a vault's own are built), Tools' and Check's pane at the flow's place at 1920 wide and wider (§4; its drawing cost is not measured), "No seed held" on a watch-only key in the seed tools' picks (§2; no key loads watch-only yet), the rest of the heights (F331: a step's fade, which goes through the page's surface inside the raised card, §3, §6), the viewfinder in the pane of the flows other than Check an address and its popout (§4), the backup board's insides and codex32 from dice (§7), the flow's one card for the one-page checks (§2; the Tools calculators stand on it), the timings on the Pi that §6 and §8 name, the take-away in the flows other than Sign a message, the Krux code tool and Silent payments (§15; Seed sweep, GPG and Secure Boot are sheets and pages on next with no take-away template), the kept place of a tool or check left before its end, as a flow in progress (§16), starting with files on the boot stick (§17) addresses shown whole (§18), one sign for each kind of press (F332, §19) and the rest of the one pane shape (F350: the menu pages' two full-height panes fixed in place are built; Home's menu pane, the flow's pair as one card, the guide's side sheet, §4, §6, §7, §9); what of these is built is in the sections.

**Record**

- `docs/DECISIONS.md`: Decisions. Kept as written; indexed here.

<!-- docs-index: end -->

**Elsewhere:** `docs/decisions/` holds one file per decision, `docs/deps/` a page per dependency, `docs/screenshots/` the README's pictures.
