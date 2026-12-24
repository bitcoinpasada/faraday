# One flow container: the step-flow template

**Kind:** Spec
**Open:** the flows other than Vanity still write their own Back and Open (below, Which steps are done; `lint-layers` counts them per crate, so a new flow cannot choose it); what a flow gives the pane (the take-away's refusal reasons); the sheet's fade; the list of loaded wallets the Back up chip's press opens; the flows still drawn as pages; the one Your choices that F351 sets is built in the container (the pick and the take-away stand inside it under the choices made, a key taken is a row under its slot that a press reopens, a Back or a row that would clear work asks first, the pair stands at the session pane's and the menu pane's places with the divider centred and `FLOW_DIVIDER_CLEAR` clear on each side) and used by Make a new wallet's Keys step alone: every other flow still stacks several questions in a card, the scanner does not yet stand inside Your choices, a nested flow's questions are not yet rows under their slot, defaults are not yet rows, and no flow but Make a new wallet declares what going back would clear (`StepFlow::loses`).

Every step flow (Make a new vault, Make a new wallet, Restore an existing wallet, Spend from a
backup, Make a new key, Back up's flows, the tools drawn as step flows, and any new flow) is drawn
by one template. Only the current step's card shows, at one fixed place; moving between steps fades
through; Your choices stands beside the card with each answer, and a press on one goes back to its
step. A step asks one thing, and Your choices is one list from the flow's first step to its end (F351,
§4). The decision is F296; on `next` the rules are split by layer:

- **The flow** implements `StepFlow` (`app/kernel/faraday-kernel/src/flow.rs`, spec 03 §9.1): its
  steps, the current one, each answer, where Back stops, whether a step runs, Cancel's offer and
  each step's width. Its state holds no geometry (03 §9.2).
- **The runner** is the kernel's one blanket `Feature` impl over `StepFlow` (03 §9.2, rule A29):
  Back, Forward, a row's Open, Cancel, the refusals while a step runs, and the hide on every step
  change. No flow writes its own.
- **The words** are the flow's `ShowFlow` (`app/kernel/faraday-present/src/flow.rs`, 04 §5): each
  step's title, each answer's line, the card's blocks and what stands under Your choices.
- **The fill** is the presentation kernel's one `fill` (04 §5, rule V12), the only caller of
  `FlowModel::new` and its `with_*` methods: a flow cannot build its own model.
- **The template** is `faraday_templates::flow` (`kit/faraday-templates/src/flow.rs`,
  `flow/compact.rs`; 04 §12.4): it alone places the card, Your choices, the foot and the asking
  dialog (rule K8), using the pane container's measures (`kit/faraday-templates/src/panes.rs`,
  `docs/HUB-LAYOUT.md`).
- **The fade** is the runtime's (`runtime/faraday-runtime/src/frame.rs`, 04 §8.3): the template
  only names the step (`Ui::set_step`).

## 1. What a flow declares

A flow gives, through `StepFlow` and `ShowFlow`, what only it knows:

- **Its questions** (F351): one a step, a choice or an entry, listed for every flow in §8.1. A step never
  holds a second question, a made choice, a default's control or a switch; a default is a row of Your
  choices from the start (`StepFlow::answer` gives it), and a question inside a nested way in is a step of
  its own, its answer a row under the slot it fills.
- **Its steps**, in order (`StepFlow::steps`, a `Steps` of the flow's `Step` enum), and whether the
  count is known before the first (`Steps::known`) or grows as answers are given (Restore, Sign a
  transaction, Spend from a backup, the backup flow); Your choices then lists the steps reached so
  far and those the flow already knows will come, each "Not chosen yet". A step's title is
  `ShowFlow::title`, built by the flow where it needs to be. Make a new key's steps include
  codex32's (its Scheme, Identifier, Entropy, entry, Worksheets, Strings and made cards), with step
  numbers of their own in Make a new key's order. Steps before step 1 are read by their title alone
  in Your choices (`ShowFlow::heads`, `FlowModel::with_heads`, drawn after the lead and before the
  first step's row, no press); no flow on `next` has any (a GPG key's restore has none, its public
  key heading the plan card, which is Step 1, GPG-PAPERKEY §4.2). *Not built on next:* codex32's
  cards are not among `faraday-keygen`'s steps (§5).
- **Which step is current** (`StepFlow::at`) and **which are answered** (`StepFlow::answer`).
- **Each step's card** (`ShowFlow::card`): the content organism's blocks (04 §12.3), which the
  template draws in the width it gives.
- **Each answer's line in Your choices** (`ShowFlow::choice`): a label and its value, in the mono
  face where it is data; a step not yet answered reads "Not chosen yet" (the fill's). A line never
  shows a secret (no word, no passphrase, no share): `StepFlow::Answer` is `Public` (03 §9.1), so
  the type holds it. The face is `ChoiceLine::mono` (Sign a transaction's transaction id) or
  `ChoiceLine::address`, whole in the narrow form (§4).
- **Which step a row opens**: its own (`FlowMsg::Open`). One row standing for several steps
  (Make a new vault's size row stands for Opens on and Unlock cost until Customise, and opens the
  size) is `ShowFlow::row_of`: the step whose row stands for a step, itself by default; the rows
  of the others are not drawn and the row is the open one while any of them is.
- **Which steps are done, Back and Open** (spec 03 A48): the runner keeps the record for a flow that
  names `StepFlow::NAVIGATION` as `Navigation::Runner(go)`, and the flow writes neither `back` nor
  `open`. A step is done once the flow went on from it (its place in `steps()` moved later: a
  Continue, a press that moves on by itself, a flow that begins past its first steps) and stays done
  while the answer it had in Your choices stands; a step whose answer the flow clears is not done.
  Back goes to the step before (from the first step it leaves); a row opens a step done or the first
  step not done, never one further on (refused, drawn not live); a page left and come back to opens
  at the first step not done; the record is kept over a page left, and is gone at a Cancel, a Back
  that leaves and a lock. A flow overrides only where its spec says it differs: `row_refusal` for a
  row the runner would open that cannot be (Vanity's Search with no find), and `Navigation::Own`
  with its own `back` and `open` where the whole rule differs. **Open:** every flow but Vanity is
  still on `Navigation::Own` with its own `back` and `open`; `lint-layers`' NAV ratchet
  (`tools/lint-layers-nav.json`, counts only fall) counts them per crate, so a new flow cannot choose
  `Own`, and `Own` goes when the count is zero.
- **What still fits.** When an earlier answer changes, the flow keeps each later answer that still
  holds and clears the rest. On `next` the answers are the flow's own state, so its `update` is
  where it keeps and clears them; the runner adds no clearing. A row after the current one opens
  only if the flow's `open` (on `Navigation::Own`; the runner's rule above otherwise) says it can be reached, and one it refuses is remembered (`shut`) and
  drawn not live until the step changes (A29).
- **Which steps are wide or full width** (`StepFlow::REACH`, `Reach::{Column, Wide(fn(Step) -> Width)}` and the open step's `Width::{Column, Wide, Full}`; §5, §6). A flow that names no wide step takes the default `Column`.
- **Where Back stops** (`StepFlow::back_stop`): the step after a point that made something the flow
  cannot take back, and whether the current step is running (`StepFlow::running`, F104,
  Back and Forward within a flow).
- **What the pane holds under the rows** (`ShowFlow::under`), where a flow has more to show there:
  Make a new vault's summary of what will be made stays in the pane, and its Create vault button
  ends the last card, not the pane. Back up's map stands under its rows; Sign a transaction's review
  goes under the rows too, its facts plain lines with no press (Your choices' rows are the one way
  back to a step). The backup board's list is the exception: it stays in its own supporting pane
  at the right of the full-width step (§5), not under the rows. Sign a transaction gives its six
  facts (Wallet, Sends, To, Fee, Change, Transaction ID) from the Transaction step on, and its
  signatures box after them while a key here is to sign; Back up gives its map from the checklist on (`ShowFlow::under`,
  drawn in the pane under the rows, and after the card where no pane stands). Make a new vault gives
  its summary at every step: the file the vault will be and what its cost means on the machines
  chosen.
- **A held onward act** (`ShowFlow::onward_held`, `FlowModel::with_forward_hold`): where the step's
  act is a hold (DESIGN §2 principle 7), the container draws the hold control in the Continue's
  place, worded by `onward_label`, on the card's end and in the small panel's pin bar. It moves on
  only when the hold completes; a tap or a key sends nothing, and Tab passes over it.
- **A step read to its end** (`ShowFlow::read_to_end`, `FlowModel::with_read_to_end`): Spend's
  Review. On the small panel, while the card's end is out of view, the pin bar holds **Scroll to
  the end** in the place of Continue or the hold; a press scrolls the card a view down
  (`ViewOrder::Down`), and the forward action stands there while the end is in view. It is read from
  where the card is drawn, so a card that grows, or is scrolled back up, holds it back again. The wide
  layout draws the forward action at the card's end.
- **A second act beside Continue** (`ShowFlow::onward_beside`): a step may name one text button
  that stands in Continue's row, before it, in the card's end and in the small panel's pin bar
  alike, its press the flow's own (Back up's **Keep the words only** after three scans without a
  match). It stands alone where the step has no Continue, and there is none beside a held act.
- **A foot pinned in the pane** (`ShowFlow::foot`, `FlowModel::with_foot`): a flow may keep one
  thing at the foot of Your choices' pane, outside what scrolls, under a hairline, with the rows
  and what is under them scrolling above it. Sign a transaction's signatures box stands there
  on every step, but while a key here has a signature to give: the box then stands after the facts
  in the pane's scroll, so no way to sign is in view before them. Where the region above the foot
  would hold under three rows, the pane draws the foot in the scroll after what is under the rows;
  where no pane stands the foot follows the card's content. A refused press's reason and the busy
  line stand in the pinned part while it is pinned, so the reason is seen without scrolling. The
  small panel has no pane and its foot follows the card's content, the forward action keeping its
  pin bar; the refusal and busy lines stand in that bar over the forward action, so a reason is in
  view however far the card is scrolled.
- **A first card that is a checklist**: Back up's items are the rows, an item pressed fades to its
  card, Back from an item opens the checklist, and Back from the checklist leaves the flow. An item
  that waits on an earlier one takes no press and reads "After {the item it waits on}". Each item
  is a step of its own (`Step::Item`), so Your choices lists the checklist's row and one row for
  each item with its state (Done, After, To do); the row of a waiting item is drawn refused from
  `StepFlow::row_refusal`, which the runner's Open consults before the press; the bar's way back
  from an item is named after the checklist (`ShowFlow::before`); Change the plan stands under the
  checklist's rows and opens the plan's questions.
- **A note and a chip's press** (`FlowModel::with_note`, `with_chip`): Sign a transaction's
  sequence line, and Back up's wallet chip, which is a press. Where the pair stands the chip that
  names the wallet is not drawn: the wallet is Your choices' first row (`FlowModel::with_lead`,
  "Wallet: Savings"), with the chip's press and the place it opens its list from. The chip's press
  opens the list of loaded wallets (where the pair stands, inside Your choices under its rows, F351),
  and a pick in it starts that wallet's backup. Where no pane
  stands the chip stays, where more than one wallet is loaded; where no pane stands
  (one column) the chip stays above the card and the lead is not drawn. A flow gives
  them through `ShowFlow::chip`, `note` and `lead`, which the fill passes to the template (04 §5).
  A lead row never stands alone: with no step row Your choices is not drawn. Back up gives the chip
  and the lead; Sign a transaction gives its sequence line as the note, from the file it was
  opened from (`main` showed it only for a signing begun from a stick; `next` has no such fact),
  and no lead, since its Wallet step is already Your choices' first row. *Not built on next:* the
  list of loaded wallets, so the chip and the lead only say and take no press.

## 2. What the container owns

- **The card's place.** The card's head stands `PAGE_TOP_BAR` under the top app bar, after the
  flow's chip and note where it has them, in the reading column (`COLUMN_MAX`, in the pair the
  pane container places, `panes::pair`; or from the navigation's edge plus its margin, `panes::at_edge`, in a flow
  whose steps hold wide content, §6). The place is the same for every step of a flow, so nothing
  moves when a step changes. The head is no press, except the note and the chip; a press on the
  current step's card does nothing.
- **A tall card** scrolls within the page area under the top app bar, its head with it, in its own
  region keyed by the step and the face it shows (`flow::card_scroll`; `ShowFlow::face`, where
  one step shows several screens in turn, as Back up's quick paper backup and then its board); a
  step or face opened starts at its top, since the motion store drops the region of a step no
  frame drew (04 §8.1, K11). The pane does not scroll
  with it.
- **The step's heading**: "Step N of M", or "Step N" while the count is not known (the fill's
  `step_heading`), with the title (`FlowModel` `heading` and `title`). A flow with a page title of
  its own (Check a multisig setup, `ShowFlow::page_title`) has it before the step count, "Check a
  multisig setup: Step 1 of 2".
- **The fade** (§3) and Reduce motion.
- **Your choices** (§4): the pane on the wide layout, the bar's button and the sheet on every other.
- **Going back and forth.** The top app bar's way back, Escape and the mouse's back button open the
  step before the current one in step order, with its choices as they were, named after it (a flow
  may name another: `ShowFlow::before`, Back up's items name the checklist); from
  the first step they leave the flow (`Ending::Left`; F77 as amended, Back lands on the screen seen before,
  here the page the flow was first begun from, after which the bar's way back is named; F104). The mouse's forward button opens again the step Back left
  (`FlowMsg::ForwardAgain`, the runner's `again`). A row of Your choices opens its step; a row
  after the current one opens it when the flow can reach it, so the person goes straight forward to
  where they were. Where changing an answer would clear later work the person did (rolls, typed words), the row's press and Back ask first, naming what is lost (F351 point 8; the flow's own question, `ShowFlow::question`); where nothing is lost they go back at once. A running step takes no press on a row and no Back, and after a point the flow
  cannot take back the rows before it take no press: the runner refuses them (A29) and the fill
  draws them refused from the one gate (V11). The frame follows the running step: the top app bar has no ⋮ and no press that opens another page, Back with no sheet to put away or Forward is taken, and the refusal at the foot says to wait (`faraday_device::State::must_stay`, 06 §4.5). A secret shown on a step is hidden when the step is
  left, by any way out (Back, Next, a row, the sheet, a choice that moves on by itself): the runner
  calls the flow's `hide` whenever `at()` changed and at `Notice::Left` and `Notice::Hide` (A29),
  and a step reopens with its eye off and what was typed kept. Cancel still leaves the flow
  (`CancelOffer`; F51, a flow is left by Cancel inside it), asking first where something would be lost.
  The template records Back, the step before's name and Cancel for the frame (`Ui::flow_way`,
  `faraday_atoms::FlowWay`), and the screen template puts them on the top app bar: the chevron
  presses the flow's Back, "Back to" the step before (on the first step, the page's own way back);
  Cancel is a text button at the bar's right end, and on the compact layouts the ⋮'s first row
  (`screen::flow_bar`). Escape and the mouse's back button press the bar's way back, and the
  mouse's forward button the step Back left (`FrameOut::forward`, the runtime's `root_input`).
  Where the first step's Back is refused or not offered, the page's own way back stays; at a later
  step a refused Back still presses, and its reason shows at the step's foot. *Not built on next:*
  on the compact layouts Cancel is the ⋮'s first row only where the product draws a ⋮; otherwise it
  stays on the bar. Over Cancel's asking dialog, Back and Escape are its **Keep going**
  (`FlowPress::CancelNot`): the dialog goes and the step stays (04 §12.6.5, V29). The flow's
  dialog is otherwise the one the flow declares, placed by the fill where Cancel does not ask:
  the wallet confirmation sheet (`ShowFlow::confirm_line`, DESIGN §4, F254), whose Back and Escape are
  its Cancel; else **Save without encryption?** for a secret file the flow is about to save plain
  (`ShowFlow::plain_line`, DESIGN's Secret out row, F129), whose Escape is its Cancel; else a question
  the flow itself waits on (`ShowFlow::question`: Child keys' "Record
  it as a child seed?", the backup flow's "Check {stick} later?", Make a new wallet's "Discard this
  key?" over another slot opened while the making holds rolls or words), a basic dialog over the step, its
  head filled with what it asks about where it names it and its lines one paragraph each, whose
  answers stand alike as text buttons, a
  press beside it sends the flow's own close, and Back and Escape reach the flow's `back`, which
  puts the question away and keeps the step; or else a notice with its one action
  (`ShowFlow::notice_line`), whose Back and Escape are that action.
- **F103** (a choice that decides a step moves on by itself) stands: the flow's own
  message moves `at()`; the move is the fade.

## 3. The fade through

When the current step changes (a choice, Continue, Back, a row of Your choices), the old card fades
out and the new one fades in, at the same place; where the card is raised (F331), the
card stays and its content fades out to the card's own fill and in from it. As in Material's own
fade through, the whole fade runs on Material's full emphasized curve
(`faraday_tokens::motion::EASE_EMPHASIZED`), the outgoing part taking the first 35% of the eased
progress (about 105 ms at 300 ms, `STEP_FADE_OUT_MS`) and the incoming the rest; its length, 300 ms (F350 point 9),
is `STEP_FADE_MS` (`kit/faraday-atoms/src/motion.rs`) and `panes::STEP_MS`, stated with how it was
timed on the Pi (F238, a stated cost says how it was measured). Outside the card's place (the bar's back label, a new row in Your
choices) the frame is drawn live: it changes at once. The incoming card does not scale up from 92% as
Material's does; the 300 ms is shorter than Material's 450 ms (F296 point 2 on `main`).

On `next` the runtime does it (04 §8.3): a change of `FrameOut::step` between two frames of one
page keeps one picture of the card's place in the frame before (the step's anchor, which the
wide template clips to the card; the compact one names the page area), shows it fading out to
the surface for the fade out, then fades the live card in from the surface. Reduce motion shows the new card at once.

- **A secret on screen.** A card that shows or takes a secret fades like any other (F350 point 13, 04 §8.3 rule V19,
  replacing F337's 48 ms fade out): what the card shows of a
  secret leaves the step's state at the press, by the runner's `hide` (what was typed stays, §2), and the fade reads the one kept
  copy of the last frame, in a wiping buffer, emptied when the fade ends or is cut short
  (another change, a lock, a hide, the page left); a step's fade takes its whole time. The incoming card towards a secret card is drawn
  live and no copy of it is kept. `main`'s live drawing of the outgoing card from state is not carried. A press that closes a sheet and moves the
  step together (the hold on a wallet's confirmation sheet, which makes the wallet and opens Check)
  fades the same way.
- No step card grows open and nothing glides to the open card: only the current step is drawn, at
  one place.
- *Not built on next:* the fade runs linearly in time rather than on the emphasized curve, and it
  covers the whole display, fading to the page's surface, rather than the card's place (or its
  content to the raised card's fill) with the frame cross-fading round it (04 §8.3, its Open line).

## 4. Your choices

**Wide layout** (the pair stands: the window holds the session pane and a menu pane of at least `FLOW_CARD_MIN`, `docs/LAYOUT.md` §2). A step whose
card is a column stands as a pair, one card: Your choices at the LEFT at exactly the session pane's place and
width (`SESSION_PANE` 400 dp, `SESSION_PANE_XL` 480 dp from 1600 dp of window), and the step at exactly the menu pane's place,
both from the first line under the top bar to `MARGIN_WIDE` above the window's foot (F350, `docs/HUB-LAYOUT.md`). The step's column is the
`COLUMN_MAX` column, centred in the menu pane, so a step stands where the menu's content stood. The page is the surface; the pair is
one card (F331, everything raised rests at one level and in a flow the flow's card alone
is raised): `SHAPE_L`, filled surface-container-low, at level 3 (`ELEVATION_FAB`), with a thin
outline (`OutlineVariant`) at High contrast only, a padding outside the pair's left and right edges
and foot and a padding above the content, which starts half a padding lower than a flat page's,
so the pane and the step scroll inside it (`panes::card`, `panes::pair_card`, `panes::limits`).
Entering a flow, in the fade in which the two panes become one card (the panes stand still), that card rises and everything else that
had a height (the sidebar, the search, This session) drops to none; leaving puts it
back; with Motion Off both are at once (F331 point 2). A flow with one column and no pair, on a
window with a rail, raises its one column the same way. The step scrolls in the card's flat part, a
corner's radius inside its top and foot. The card is drawn to the foot measured in the same frame:
here `next` decided differently from `main`'s card drawn to where it ended last and drawn again
(04 §12.4, `pair_card`). In the pair a divider centred in the gap the two panes had, inset at top and bottom by
the card's padding, is the only line between the two, and runs the card's height
(`panes::divider`); content stands `FLOW_DIVIDER_CLEAR` (24 dp) clear of it on each side, so the step's content starts at least 24 dp to its right. A pane
never narrows in a flow. Where the pair does not fit, the pane stands at the right as Make a new vault's does
(`panes::pane_at_right`, and for the wide content that stands at the navigation's edge,
`panes::at_edge`, which gives the card the work width between;
`panes::side_panel_w`: 31% of the page area, 240 to 320 dp), with the same divider at the middle of
the gap before it. Guide's pane is its own card and draws none; a full-width step and every
one-column layout draw neither. The heading **Your choices** is in Label L, then one row per step:
the label, and under it the answer or "Not chosen yet", each row a press in its 48 dp target
(`CHOICES_ROW`). The current step's row is marked as current (tinted secondary container).

**One Your choices, one question at a time (F351).** Your choices is one list for the whole flow, from
its first step to its end, and nothing replaces it: not a pick, not the take-away, not a scan (except F350 point 11's two full-width steps, §5, where Your choices fades into the bar's sheet). Each
step asks one thing, a choice or an entry, at the step area's top line; the answer becomes a row
(a label and a value, "Words: 12", "Source: dice"), a press on it goes back to the question, and the
next question fades in on the right. A flow inside a flow (New key inside Make a new wallet's Keys
step, any way in run inside another flow) is more steps of the same flow: its questions are asked one
at a time on the right and their answers are rows in the same Your choices, under the slot they
fill; a made key's rows fold to one line ("Key 1 · 12 words from dice · the fingerprint"), a press
opening them again. A default (Account 0, a path's standard form, a passphrase's "none") is a row
from the start, a press opening its question; "a vault you already have on a stick" is Make a new wallet's first question (an existing vault must be in Faraday before the keys are loaded, or at the same time, and before a new key is created, §8.1), not a switch in a card. The step count, "Step 3 of 4", counts only
the flow's main steps. Going back to change an answer that would clear later work the person did
(12 to 24 words after dice were rolled) asks first and names what is lost ("This clears the 23 rolls
you made"); otherwise it goes back. A flow names what going to a step would clear (`StepFlow::loses`,
the words of a `Loss`) and puts it away on a yes (`drop_work`); the runner then holds the Back or the
row (`FlowMsg::ClearSure`, `ClearNot`) and the fill draws the dialog, Keep going and Go back, naming the
loss. Built for Make a new wallet's Keys step (the key being made on its card). Each flow's questions, in order, are in §8.1.

**The pick.** A step that asks for a loaded key, wallet or held file is a pick (`FlowModel::with_pick`,
`flow::Pick`: the question, then groups of the session pane's pick rows, `session_pane::draw_pick`,
`docs/SESSION-PANE.md` §4). Where the pair stands, Your choices lists those rows **below the choices
already made**, headed by the question and each group by its own heading; the pane scrolls within
itself like Your choices (the pair grows to the window before the list scrolls). The step area on the
right asks the same question's other answers (make a new key, a vault on a stick, the other ways in),
with the step's title, its Continue (off until a pick, where the step has one) and the way back. A
press on a row takes it: the list goes and the answer is a row like any other. Your choices is never
replaced by the pick; the pick is a part of it. On every other size the step's card draws the rows,
before the other answers, and Your choices is the bar's sheet. The rows are labels and fingerprints
only. Its users on `main`: Child seeds and passwords; Convert a seed's From step (the loaded keys, the
aezeed held and the ways in; the open vaults' keys, the set's entry and Next stay in the step area);
the Krux code tool's Contents step (keys, then wallets, then typing; the typed text and Next stay in
the step area); Sign a message's wallet step (every wallet, one that is not single-key or whose key is
not loaded dimmed with its reason; the address and its number are the next question); My seed makes my
wallet's Seed card (the loaded keys, then the ways in: Type the words, Scan a SeedQR, codex32 and Other
forms, which opens the rest); Make a new wallet's multisig Keys step (§8); the Lightning node key page
(below). Restore's held share files (checkbox rows, ticked as the restore has them, Rebuild below) and
Spend from a backup's wallets (a row that opens, the chevron at its end, the keys' readiness and the
shape as its line, the places a missing key may be under a wallet that cannot sign yet) are the same
pick, taking several or opening a row. On next the flow declares the pick (`ShowFlow::pick`, 04
§12.6.10) and the fill builds it; the template draws it with `session_pane::draw_pick`. Declared on
next: Lightning's source step, Child keys', Convert's, Vanity's, Silent payments' and Make a new
wallet's key steps, Krux codes' file and key steps, Sign a message's wallets and Decode's
transaction step (a flow's own aezeed or set Convert is handed, and Convert's keys of the open vaults that the session
does not hold, stand at the end of Keys, `PickDecl::apart`). The template draws the pick inside Your choices, under the rows made
(`FlowModel::with_pick`), and the take-away there too (`with_take`); where no pane stands the pick
is the card's first block. Make a new wallet's slot is the pick until answered (`MakeWallet::pick_slot`):
a key pressed fills it, the list goes, and the key is a row under Keys that a press reopens with the key
ticked. *Not built on next:* a step's card still holds several questions (Make a new wallet's Keys
card stacks the account, the length and the dice entry), Explore (its keys still stand in the
pane, since it is not a step flow), codex32's cards (a page, not on the container, which takes no
key of the session), Restore's pick offering an open vault's keys and the held share files, a flow begun from Check
keeping Check's order (06 §4.3), and the wallets and files openers.

Explore and Derive is not a step flow. Where the pair fits, its Path page stands as the pair with the
key as its first question: Your choices holds the key and the path as rows, and the loaded keys stand
below them as the pick (one choice, checked against Material's single-choice list row), the result in
the card; a press on another key changes the key's row and hides what its eyes show. Addresses and
Find, the one-column layouts and a room too narrow for the pair keep the row of keys. (The owner's
list names Explore's keys; that it has a Your choices of its own is the nearest reading, for the owner
to confirm.) The Lightning node key page (`faraday-lightning`'s `LightningFlow`) stands as the same
pair on the wide layout with a key loaded: its Source question is the pick, each loaded key's two
sources (ldk-node and Core Lightning) the rows below the choices made, and the aezeed and
`hsm_secret` sources are the question's other answers on the right; the words, then the node, are
the next questions, Core Lightning's words step taking a file of Files as its pick (Use and the
file's name, "No hsm_secret in Files" with none); on a one-column layout or in a room too narrow
for the pair the same rows stand in the card before those sources. A key with no BIP-39 words has both rows refused and words
not in English Core Lightning's, each dimmed with its reason. The private key is hidden whenever
the node it shows changes or goes: another source, a file, an edit of the words or the passphrase,
a read, a stick. *Not built on next:* Explore's Path page is a page of `faraday-addresses`, not a
pair.

A flow may list rows under a step's own (Sign a transaction lists its wallet's keys under Signers
once it is reached, or, where there is no Signers step (one key, or no wallet known and one key
here), under Sign once it is reached, each marked "Signs here" or "Signed" where it is one of
these; and under Transaction once it is reached, each output verified as change, its path over its
address, none where there is no verified change); they open that step, and take no press while it
is the open one. A key row draws its fingerprint in the mono face, whole,
then the name in the body face, which is what is cut to fit, then the mark whole in the `Primary`
role; a key row leaves out a name that could read as a mark. A row whose answer is an address draws
it whole in the small mono face under the label, in groups of four wrapped only between groups,
the first two and last two in the full ink and the middle in the quieter one; the row grows in
height and is never cut to fit. On `next` these are `ShowFlow::rows_under` (`KeyLine`: fingerprint,
name, mark; the row's press opens the step and the key rows take none while it is open),
`ShowFlow::addresses_under` (`AddressLine`: what the address is, then the address, drawn as an
address answer is, before the step's keys), `ChoiceLine::address` and `flow::SubRow` (its
`address` set for an address row); Sign a transaction gives its keys under Signers, or under Sign
where there is no Signers step, and its verified change ("Change 1/0") under Transaction, each once
that step is reached. The narrow address form is the address
molecule's `draw_narrow` (DESIGN §4.5). A step's title too long for its row wraps onto more lines and the row grows. Any other answer is cut to fit its row, except where the
flow asks for it whole (`ChoiceLine::wrapped`, the row's `wrap`): it wraps at word breaks and the
row grows. Check a signer asks it for its files, whose answer ends by saying the file changed or
left Files.

A pane taller than the window scrolls within itself (its own region), so a low window does not drop
the pane. The scroll is one offset for every step of a flow, set back to the top when a flow is
opened and by Back. The runner keeps a count and the pane's region is keyed by it
(`FlowModel::with_pane`, `Flow::pane`). The count moves only at a Back that steps back, at an
ending (a Back that leaves, Cancel now, Cancel confirmed) and at a message that begins the flow
afresh (`StepFlow::begins`: the `Begin` of Back up, Seed checks, Sign a message and Spend from a backup,
and Seed checks' `OpenFile`); a forward step keeps the count and so the offset. When the page is
left (`Notice::Left`), a flow resumed later keeps its step and its pane; a flow that starts over
when left (its step or its begun state put back by `left`) moves the count, so it opens next time
from the top. Its strings are the common ones
(`flow_your_choices`, `flow_not_chosen_yet`, given to the template as `FlowWords`).

**Every one-column layout** (the menu, the navigation bar, the rail): the top app bar carries a
**Your choices** button among its trailing actions, before the ?. It opens the list as a sheet
(the sheet organism: the window's width less a margin on compact, at most 560 dp centred
otherwise), the same rows, a press on one closing the sheet and fading to its step; Escape, the
scrim and the way back close it. On the small panel the button is an icon with the tooltip "Your
choices"; elsewhere it is labelled **Your choices**. Your choices stays at a flow's end; rows
before a point the flow cannot take back take no press. On a window too low for the pane, the pane
scrolls within itself. On `next` the small panel (`flow::compact`) has the button, an icon with the
tooltip "Your choices" among the bar's tools before the others (`FlowWay::choices`), and the sheet
(`FlowMsg::ChoicesOpen` and `ChoicesClose`, the sheet organism, its rows the list items of the
rows with the keys under them, and one string for its close); a press on a row opens the step and
shuts the sheet, as do Back, Escape, Cancel and the close. A full-width step on the wide layout
has the same button and sheet (`flow::choices_sheet`) and no pane. Every window that is not the wide layout (the rail's medium and expanded
windows, a low large one, the compact navigation bar's) has the card in the column, no pane, and
the button labelled by its name, a text button in Cancel's style after Cancel (`TopBarModel::choices`,
folded into the ⋮ as a row where the bar has no room); only the small panel keeps the icon.
*Not built on next:* the sheet's fade in.

On the wide layout Guide's ? opens its supporting pane at the right instead of the sheet whenever
the menu pane keeps at least `FLOW_CARD_MIN` with it (`panes::holds_guide`; with the sidebar and the 480 dp session pane, 1776 dp of window). Your choices
and the session pane's place then stay, the menu pane's right edge ends a `SPACER` left of the pane's room and the step's column, centred in what is left, moves half as far as the edge
(`panes::place_by` with the guide). The pane has the pair card's
top and foot. The edge moves as the pane comes or goes, over the pane's slide time, 600 ms under
On (`motion::SLIDE_MS`, `docs/MOTION.md` §3.5), and at once under Off. Where the menu pane would keep less, the ? opens Guide as the side sheet over its right. The rectangle the fade treats as the card is the step card alone, not the pair. The
full-width steps and the steps whose card stands at the navigation's edge (wide content) have their
own pane or none, and Guide is the side sheet there. `flow::wide` places the pair as the menu does
(`panes::fixed`, with Guide's room taken off the right where it stands) and glides it as Guide's pane
comes or goes (`panes::glided_pair`); the step's column is centred in the menu pane's place
(`panes::column`), and where the pair does not fit the pane stands at the card's right
(`panes::pane_at_right`).

**The two sizes named:**

- **480 × 640, the Pi's panel**: 359 × 479 dp (F342), compact and short, the menu's layout. One card under
  the bar, its controls below its heading, the forward action pinned at the foot (`FLOW_PIN_H`,
  `flow::compact`); the bar's back, the flow's name, Your choices, the ? and Cancel.
- **1366 × 768, a laptop**: a large window, not low: the expanded rail, the card in its column, Your
  choices at its left (about 1126 dp of page area, the pane 360 of it). The same laptop's
  half-screen window (683 dp) is medium: the rail, the card, the bar's button.

**The scanner in the pane.** On the wide layout, Check an address' **Scan an address** puts the
scanner's frame in the pair's pane, under the choices made in Your choices and not in place of it (F351; the session pane organism's scan in
the pane, 04 §12.4), the card holding the title and **Cancel**; it is Explore's pair at the same
place. The scan is the scanner sheet's own state, so a code read, Cancel, Escape, Back, Lock and any
press that leaves the page end it as the sheet does. A read card shows in the sheet. *Not built on
next:* the scanner in the pane; Check an address's Scan opens the scanner sheet.

## 5. The two full-width steps

- **Make codex32 shares**, while its dice rolls, tracks and tree are on screen (the input panel, the
  sheets, and the dice sheet's column, LAYOUT §16 on `main`); where the column stands the step's
  left side holds the window without scrolling, the worksheet's view taking the height left.
- **The backup board** (Back up's plan, a wallet's backup flow).

On these the step answers `Width::Full`: the card is the joined card of every flow, spanning the session pane's and the menu pane's area, so its outer edges never move at any desktop size (F350 point 11); Your choices fades out into the bar's Your choices button, which stands as on a narrow window and opens
the sheet, and the step takes the card's whole width. The navigation does not change for these steps (the sidebar does not fold to the rail). The card's head keeps its place. Leaving the step brings the pane back with the fade.
The backup board's list stays in its own supporting pane at the right of the step (the template
gives the step's content the pane's width, `pane_beside_work`, and the board's list stands in it on
the wide layout; where none is given it stands under the places); Your choices
opens as a sheet there. A flow with a full-width step keeps its card at the navigation's edge on
every step, so its card does not move when the step comes and goes (§6). Every other dice worksheet
(a seed's rolls in Make a new key, Make a new vault's passphrase dice, the dice entry's foot panel)
stays in the main column beside Your choices. The Dice words, Dice flips and Coins step of New key and of Make a new wallet's Keys card holds,
in its card under the count, the strip of the word being made (six slots of a roll's face and its
bits, eleven of an entry's one bit for the flips, the 11-bit number, the word), then the pad, then
Words so far, on the Pi's panel behind a "Words so far · n" button that opens a page. After the last
roll the strip clears and the pad is greyed. The rule lines are in the Guide ("How dice make your
words"), which the step's ? and the strip's info button open (the same section on both). Words so far is a row a word (each
entry's face over its bits, the checksum's bits, the word and its place in the list), with no eye
(the rolls are on the screen), and a word pressed opens the BIP-39 list at it at once as a sheet over
the step (the flow's `sheet`); closing it leaves everything as it was. While a hide of real risk stands (a capture device held by the device check, the idle warning's mask) the card draws none of the working, the entries or the words made, and draws them again with no press once it ends. *Not built on next:* no flow answers `Width::Full`: Make codex32 shares is a
page of `faraday-codex-shares`, and Back up's plan and the backup flow are column steps with the
board organism (`kit/faraday-organisms/src/board.rs`) not on them; the word made glides within its
row of Words so far, not from the strip across the pad (the template carries no place from one
block to another).

## 6. Worksheets inside a flow (LAYOUT §14 on `main`)

Wide content in a flow's card (a worksheet, a table, Spend's transaction; `Width::Wide`) takes the
work width from the card's start to `SPACER` before the Your choices pane, which stands at the right
(§4), not to the window's edge; only §5's two steps run to the area's edge less `MARGIN_WIDE`. No
rule of a step's rows runs the work width, since no card is stacked. A flow whose steps can hold
wide content keeps its card at the navigation's edge plus its margin on every step, so the place
does not move. The flow declares it once (`StepFlow::REACH`: `Reach::Wide` with each step's
`Width`) and the template places the card (`panes::at_edge`) and gives a step its width: the work
width, `COLUMN_MAX` at the card's start, or, for `Full`, from margin to margin with no pane and Your
choices as the sheet. *Not built on next:* no flow but Back up (whose plan is `Full`) declares
`Wide`; codex32's steps (Make a new key) and the backup flow's board remain to build; reading blocks
keeping `COLUMN_MAX` inside a wide card are the content organism's.

## 7. The end of a flow

The last step is the flow's result (a key made, a vault made, a wallet restored, a transaction
signed), drawn as a card like the others: what happened and the next thing a person would do
(`docs/FLOWS.md` on `main`: no flow ends on a dead end). Another and Done stay where the flows have
them. The end card counts in "Step N of M" and the back stop applies to it (Make a new key's made
card included). A flow's forward action (`FlowModel::with_forward`) ends its last card on the wide
layout and stands in the pin bar on the small panel.

**The container draws Continue** (F338). A feature's card holds no Continue button; each step
declares its kind and the container draws the button from it, pressable where the flow's `forward`
would accept and otherwise drawn refused with its reason. A step that asks one thing (a kind, Yes
or No, a format, a size) has none: the choice moves on and pressing the option chosen already moves
on too (F103). A step of several values (steppers, ticks, typing), or one whose press is itself the
act (the words quiz's answer), has Continue. A deliberate act (Sign with, writing a stick, making a
key, making a wallet, wiping) is a named button; where it is the step's forward press the container
words it with the step's own word ("Make the wallet", "It matches", Spend's "Continue" under the
signers count).

`StepFlow::onward` is required of every flow (no default), computed from the check `forward`
makes. A Continue the step refuses is drawn refused; pressing it reaches `forward`, and the reason
it returns fills the foot, drawn by the container; the reason of any other press of the step
that `route` refuses stands in the same place until the next press (spec 04 §12.6.2).
`FlowPress::Forward` holds a `Seal` only the
container makes, so a card cannot place one. Krux code and Silent payments declare their steps
(Read and Contents Continue, Make the code, Done on the code; a key, Continue, Continue, Done), and
a one-choice step (Child keys' Key, Convert's From) draws none.

A flow whose last step makes something names its take-away (`FlowModel::with_take`, `flow::Take`:
the files made, by name in the outbox with the SHA-256 of their bytes, and the codes to scan). Where
the pair stands Your choices draws it under its rows, not in their place (F351; the owner to confirm): the heading "Take with you", each file a
tick row of Files' (the ticks are the visit's chosen set; a file no longer in the outbox is a row
with Make the file or Make again), each code a row with a Show as QR button, and at the pane's foot
one filled button, "Write to stick": off with nothing ticked, "Waiting for a stick" with no stick in.
The step's card keeps the outcome and holds no file or code. Back to the step before takes the take-away away; Your choices stays. No sheet opens by itself. Every other size keeps the card as it was. Sign a message
uses it; the other flows' ends are not built on `main` either. For Sign a message the button asks to
lock first (signing leaves keys in memory) and the flow ends with the lock, so "Written and checked"
(a file of the same name and bytes read back) is not reached in the flow; that state reached in a
flow, the pane settling back after a write, the ticks kept through the
lock and the button writing only the files of its own rows are not built on `main`. On next the
template draws the take-away a flow gives through `ShowFlow::take` (04 §12.3): Sign a message
(`faraday-messages`) fills its own, and Sign a transaction's Finish, the Krux code tool and Silent
payments fill it through `faraday-present`'s `take_away::files`, which words the rows and the Write
in its four states; the next steps (`TakeNext`) stand under Write, and the flow's own Another and
Done stay the flow's.

## 8. The flows and how each maps

The crates are under `app/features/` unless named; "page" means the screen is drawn as a page of
its crate, not on the step-flow template.

| Flow | On `next` | Its steps in the template | Full-width step | Under Your choices' rows, or beside |
|---|---|---|---|---|
| Make a new vault | `NewVault` of `app/owners/faraday-vault-list`, run inside the vault list; an item that waits for the vault gives its "Then:" chip, back to the item | Size, Opens on, Unlock cost, Name and passphrases; the size row stands for the two after it until Customise | none | its summary and Create vault |
| Make a new wallet | `faraday-create` | **Vault** (always asked, first), Kind, Quorum for a multisig, Keys, It matches; the count known once the kind is chosen (03 §9.3); each question one step, §8.1; the backup plan follows, `docs/BACKUP-FLOW.md` §10.2 | none | at a slot's question, the loaded keys (and the open vaults' keys) under the choices made, one standing in another slot dimmed with its slot (F351); the slot's other answers on the right (Make a new key or New words, Scan its xpub, Type or paste an xpub, a key in a vault on a stick, Someone else adds it later); the Inbox's files are answers of the same question; the key made here is more steps of the flow, its rows under the slot (§8.1) |
| Restore an existing wallet | `faraday-restore` | Vault (first, as Make a new wallet), then its steps, count not known; a typed word is never in a row; Keys' Custom path row and Its xpub typed open one text field (`faraday-text-field`) on the card, Back or Escape closing it on Keys | none | none |
| Sign a transaction | `faraday-spend` | its steps, count not known | none | the six review facts (Wallet, Sends, To, Fee, Change, Transaction ID), plain lines with no press; the sequence line as the card head's note; the keys under Signers and the verified change under Transaction; the pinned foot; the take-away at Finish (§7) |
| Spend from a backup | `faraday-spend-backup` | its steps, count not known; a card's own line at the top of its body | none | none |
| Make a new key, Make codex32 shares | `faraday-keygen`; codex32 a page of `faraday-codex-shares` | its steps, codex32's cards among them with numbers of their own in its order; the made card is the end and counts | codex32's entry while it is current | none; the dice sheet's column is the step's own |
| Back up (a wallet's checklist and plan) | `faraday-backup` | the checklist as the first card, an item pressed fades to its card; Your choices lists the items with their state (Done, "After {item}", To do) | the board | the map under the rows, except on the plan card, which is the map; the wallet chip is a press |
| The backup flow (GPG keys, Secure Boot keys, a wallet's backup) | `faraday-backup-flow` | its steps, count not known; a GPG key's restore opens on the plan card (its public key at the top), Step 1 | the board | the board's list, in its own pane at the right |
| Sign a message | the code's steps are Address, Text, Format and Signature: **Address** holds the wallet pick and the receive index, so split: **Wallet** ("Wallet: Savings") then **Address** ("Address: m/84h/0h/0h/0/0", its number one entry); **Text**; **Format**; **Signature** (a result, the take-away) | Wallet: the loaded wallets, a multisig dimmed |
| Derive with BIP-85 | `faraday-bip85` | its steps | none | none |
| Convert a seed | `faraday-convert` | From, To, Settings where asked, Result | none | none |
| Silent payments | **Key** ("Key: 1a2b3c4d"); **Address** (the code's step shows the address and a label, one entry; its DNS record's name and domain are held in the same card, so split here: **Name** and **Domain**, each a question, "Name: ...", "Domain: ..."); **Scan key** (a result: the scan key); **Check a payment** (the held transactions, Scan: "Transaction: scanned") | Key: the loaded keys; Check: the held transactions |
| Vanity address | `faraday-vanity` | its steps | none | none |
| Check a signer | `faraday-decode` (`SignerFlow`) | Sent, Returned (each the held PSBTs and transactions as rows, Scan, Open Files with none held), Result; no Cancel | none | none |
| Check a multisig setup | `faraday-seed-checks` (`multisig_check`) | its steps | none | none |
| My seed makes my wallet | `faraday-seed-checks` | its steps, a foot ending the last card | none | none |
| Read a Bitcoin Core wallet | `faraday-core-import` | its steps, a foot ending the last card | none | none |
| Check a timestamp | `faraday-ots-check` | its steps | none | none |
| Krux code | `faraday-krux` | its steps | none | the take-away at its Code step |
| Lightning node key | `faraday-lightning` (`LightningFlow`) | its steps | none | none; the sources as the pick on the pair (§4) |
| Hashes, Encodings (Tools), on a window that is not compact | `faraday-calculators` | Input, Result | none | none |
| Descriptor, Miniscript, Convert an xpub (Tools), on a window that is not compact | `faraday-calculators` | Input (on the pair, a pick at the left: the held files it takes, Type it, Scan), Result | none | none; on the pair the held files and Scan are not yet the pick at the left, but rows and a button in the Input card |
| Decode a Lightning invoice, on a window that is not compact | `faraday-lightning` (`InvoiceFlow`) | Input, Result | none | none |
| Decode a transaction | `faraday-decode` (`DecodeFlow`) | Transaction (the held transactions as the pick, "No transaction waits in Files" with none held; Scan, Open Files and Type it in the card, its field there), Result | none | none |
| Check a signed message, on a window wide enough for the pair | `faraday-messages` (`CheckFlow`) | Message (the pick at the left, then Result in the card) | none | none |
| Check an address, on a window that is not compact, but not while its scanner stands in the pane | `faraday-addresses` (`Check`) | Address (on the pair, the pick at the left; the field in the card), then Result in the card | none | none; on the pair Scan, Paste and the held files are not yet the pick at the left, but buttons and rows in the Address card |
| Nonce check, on a window wide enough for the pair | not ported (`faraday-decode`'s Open line) | Nonce check (the file and one row per input at the left, the check in the card; with nothing to check, the ways in at the left) | none | none |
| Units (Tools), on a window that is not compact | `faraday-calculators` | one card (its title alone, no step count) | none | none; the pane lists no rows and its foot holds the Add an amount button |

### 8.1 The questions of each flow, in the order a person meets them (F351)

One question a step; each answer is a row in the one Your choices, a label and its value, and a press
on it goes back to the question. A default is a row from the start. **The pick** is the question's
loaded items, standing in Your choices below the choices made, the other answers on the right. A
step that shows what happened (a key made, a code, a result) asks nothing and is named a result. The
order is the one the present code draws, except where this says otherwise. Make a new wallet asks
its Vault question first, through the part `faraday_present::vault_first` that Restore calls
too: each vault open in Faraday, **No**, **Open a vault on a stick**, which with nothing loaded shows
Vaults, where the stick comes in and its vault is unlocked, Back there coming back to the question
with that vault an answer, and with keys loaded the warning with **Continue without
it**. Restore's Seeds asks each key "Where does Key N come from?" over the loaded keys, and Spend
from a backup's What do you have? asks for the wallet over the loaded wallets. *Not built on next:*
**Lock and start again** (drawn refused, "Not yet"), the lock's carry and the flow resumed after it; an open
vault's keys and the held share files in Restore's pick, and its Account and Path as default rows;
Spend from a backup's Add the seeds that can sign; the backup plan saving into the vault chosen; the
splits themselves: Make a new wallet's Backup form still a main step before Keys, its Quorum and Keys cards, Restore's Seeds, Krux codes' Make,
Silent payments' Address, Make a new vault's Name and passphrases and the other cards that hold two
questions are still one card each, and Explore, Save to a vault and Add a key are not on the container.

| Flow | Its questions, one a step, and the row each makes | The pick |
|---|---|---|
| Make a new wallet | **Vault**, always asked and first, loaded keys or not: "Use a vault you already have on a stick?" ("Vault: Family" once one is open; "Vault: none" for no; a new vault is set up later by the backup plan). The rule: an existing vault used in the backup must be in Faraday before the keys are loaded, or loaded at the same time as them, and before a new key is created, because a stick's vault cannot be opened while keys are loaded. With nothing loaded a yes opens it here (stick, passphrase) and it stays open for the flow; while keys are loaded a yes on a stick shows a warning that a vault you already have on a stick cannot be opened now, because keys are loaded, so it cannot back the wallet up (its words in `faraday-strings`). Its actions: each existing vault already open in Faraday as an answer; **Continue without it** ("Vault: none"); **Lock and start again**, which confirms first ("This clears the loaded keys and ends this flow"), locks, and opens Files with the stick pane waiting ("Waiting for {stick}", its line saying to insert the stick or card with the vault), and once the stick is in and its vault unlocked Faraday resumes the flow by itself, its first row "Vault: <name>", going on from Kind with nothing else loaded (it resumes by itself after the lock: a stick's vault opens only with nothing loaded; `docs/spec/05-runtime.md` §7.4); Back returns to the question. **Kind** ("Kind: Single key", or a multisig kind); **Quorum**, a multisig only, how many keys sign of how many, one entry ("Quorum: 2 of 3"); **Keys**, one main step, in it for each slot in order, "Where does Key N come from?" ("Key 1: 1a2b3c4d Savings", "Key 2: xpub", "Key 3: someone else later"), "Account: 0" a row at the head of Keys, a press changing it; where the answer is "make a new key here", the loaded keys go for that slot and its questions follow as more steps of the flow, rows under the slot: **Words or Shares** ("Backup: Words" or "Shares", New key's first question; it is no main step), **Length** ("Words: 12"), **Source** ("Source: dice"), **Entry** (the rolls or typed words, "Rolls: 50 of 99", never the words), the words made (a result), **Lock in** (the act, the passphrase a default row "Passphrase: none"); once locked in the slot's rows fold to "Key 1 · 12 words from dice · 1a2b3c4d"; a multisig's next slot lists the loaded keys again, less those used; **It matches** (a result, "It matches"); then the backup plan, which saves into the vault opened first or sets a new one up. Main steps counted: Vault, Kind (Quorum for a multisig), Keys, It matches. Defaults, rows from the start: "Account: 0", and for a kind with BIP-87 "Path: BIP-48" | at a slot's question: the loaded keys (and the open vaults' keys), one in another slot dimmed with that slot; once Make a new key is chosen the list goes for that slot |
| Make a new key | **Start** ("Start: Make a new key · Codex32"); **Length** ("Words: 12"); **Source** ("Source: dice", the Randomness card); **Entry** (the rolls, flips, cards or characters; "Rolls: 99"); **Key** (the words, and the act Lock in; "Passphrase: none" a default row, a press asking the pair); **Words** (a result); **Quiz** (a result of its own; one entry per question); **Made** (the end: the key's fingerprint and name, **Make a wallet with this key**, **Another**, **Done**, built on next) | none: it makes |
| Restore an existing wallet | **Vault**, first and always asked, exactly as Make a new wallet's (same rule, same warning, same actions); **Kind**; **Quorum**, a multisig only ("Quorum: 2 of 3"); **Description** (the wallet's description, scanned or typed, or none: one entry, "Description: scanned"); **Seeds**, one main step, for each key in order "where does Key N come from?" (a loaded key or an open vault's key, Type the words, a codex32 or other form, its xpub; "Key 1: 1a2b3c4d"; no vault answer, the vault was asked first), each typed key's entry a question of its own under the slot, never its words in a row; **Check** ("It matches"); **Done** (a result). Defaults: "Account: 0", "Path: standard" | at a key's question: the loaded keys and held share files (several tick at once), the ticked ones one answer |
| Spend from a backup | the document's pages in order (`docs/SPEND-FROM-BACKUP.md` §3): **How to spend bitcoin** (the map, no question, Start); **What do you have?** (the wallet, "Wallet: Savings"; a vault in Files, the QR codes, typed words are the question's other answers on the right; page 2 is no page of its own); **Check the money is really there** ("Money: shows"); **Write the payment** (written online; no question); **Bring the transaction here** (Scan, a stick, Files in Files; "Transaction: scanned"); **Read the transaction** (Wallets' Transaction and Txid steps, a result); for a paper multisig **Add the seeds that can sign**, a key a question each ("Where does Key N come from?", as Restore's Seeds); **Sign it** (Wallets' Signers, Sign and Collect, as the wallet needs); **Send it** (Wallets' Finish, a result); **Put everything away** (the act) | at What do you have?: the loaded wallets, their readiness as the line |
| Make codex32 shares | **Which key** (where a key is loaded: its seed, or a new one; "Key: 1a2b3c4d"); **Length** ("Length: 48 characters"); **Split** ("Split: 2 of 3"; Other asks its two numbers as one entry); **Identifier** ("Identifier: L0VE"); **Entropy** ("Entropy: dice"); **Entry** (the rolls, the full-width step); **Worksheets**, **Strings**, the made cards (results) | the loaded keys |
| Explore | **Key** ("Key: 1a2b3c4d"), then the path ("Path: m/84h/0h/0h", a default row) and the result in the card; Find and Addresses ask their text | the loaded keys |
| Convert a seed | **From** ("From: 1a2b3c4d"; an aezeed or a SLIP-39 set typed are the other answers); **To** ("To: SeedQR"); **Settings**, only where the form asks (a split's counts, one entry; a set action's choice); **Result** | From: the loaded keys, the open vaults' keys |
| Krux codes | **Read** (a code from Files, where asked: "File: ..."); **Contents** (what the code holds: a loaded key, a wallet or typed text; "Contents: wallet Savings"); **Make**: its options one question each as `docs/KEF.md` lists them, "Passphrase: none" a default row, the act Make the code; **Code** (a result) | Contents: the keys, then the wallets; Read: the files |
| Silent payments | **Key** ("Key: 1a2b3c4d"); **Address** (a result: the address and its labels); the DNS record's **Name** and **Domain**, each a question ("Name: ...", "Domain: ..."); **Check a payment** (the held transactions, Scan: "Transaction: scanned") | Key: the loaded keys; Check: the held transactions |
| Vanity address | **Key**; **Dial** ("Turns: ..."); **Kind of address** ("Kind: Taproot"); **Characters** ("Characters: ..."); **Search** (the act, then the find) | Key: the loaded keys |
| Lightning node key | **Source** ("Source: Savings · ldk-node"; the aezeed, `hsm_secret` and typed words are the other answers on the right); **Words**, only where the source takes them; **Node** (a result) | Source: each loaded key's two nodes; Core Lightning's Words: the files of Files an `hsm_secret` may be |
| Decode a transaction | **Transaction** ("Transaction: 3f9c..."; Scan, Open Files and Type it the other answers); **Result** | the held transactions and PSBTs |
| Check a signer | **Sent** (the PSBT sent); **Returned** (the PSBT returned); **Result** | the held PSBTs each time |
| Derive with BIP-85 | **Key**; **Application** ("Application: Words"); **Index** ("Index: 0"); **Value** (a result) | Key: the loaded keys |
| Back up | **Wallet** (the wallet's row, "Wallet: Savings", a pick where more than one is loaded); the checklist and its items, one a step, as rows with their state (Done, After, To do); "Change the plan" opens the plan's questions, one a step | Wallet: the loaded wallets |
| The backup flow (a GPG key, Secure Boot keys, a wallet's backup) | **Where**; **Sticks**; **Vaults**; the key made (a result); **Lock**; **Write**; **Done**, each one question or act | the vaults, sticks |
| Sign a transaction | **Wallet**; **Check**; **Transaction**; **Txid**; **Signers**; **Sign**; **Collect**; **Finish** (a result, the take-away; its button is **Lock and write to the stick** while a result waits for the stick, else **Sign another**, which opens Files; the spend is kept); **Path** and **Nonces** where the wallet needs them; each key a row under Signers or Sign | Wallet: the held PSBTs, wallets |
| Sign a message | **Wallet** ("Wallet: Savings"); **Address** ("Address: m/84h/0h/0h/0/0", its number one entry); **Text**; **Format**; **Signature** (a result, the take-away) | Wallet: the loaded wallets, a multisig dimmed |
| Save to a vault | **What to save** (keys and wallets, several ticked: "Saving: 2 keys, 1 wallet"); **Which vault** ("Vault: Home") | What to save: the loaded keys and wallets, checkbox rows |
| Make a new vault | **Size** (a preset named by the machines it opens on, "Size: PCs and every Raspberry Pi" for Light, the default; Customise asks the two after it, `docs/VAULT.md` presets and sizes); **Opens on** ("Opens on: PCs and a Raspberry Pi") and **Unlock cost** ("Unlock cost: ..."), default rows from the start that Size's preset fills, a press asking the question; **Name** ("Name: Home"); **Passphrases** (the vault's passphrase and again, one entry, "Passphrases: 1 set", never the text) | none |
| Add a key | **Form** ("Form: Words"); **Entry** (the words, a SeedQR scan, codex32 strings); **Key** (the act Lock in; "Passphrase: none" a default row) | the keys it adds are not loaded: none |
| Check a multisig setup | **Setup** ("Setup: Scanned · 2 of 3 · native SegWit multisig"); **Result** (a result: the setup's source and shape as its first fact, the sheet's rows with each key's mark and tick, Quorum and Ways where the script states no plain quorum, the first address, which opens its QR sheet; its row the checksum, "Result: … · holds"); Check a seed against it's questions after it, not counted (F351 point 7): **Seed** ("Seed: 12 words") and **Passphrase** ("Passphrase: Fingerprint 73c5da0a"), the answer drawn on the Result | the Setup step's: the wallets of several keys loaded here and the files Files reads as a wallet, a file of one key refused with its line |

Every flow not named here has the rule as its own steps stand: its questions are its steps, and a step
that holds two answers is split in the order the code draws.

## 9. What changes when it is built

Two rules hold for any change that touches a flow:

- `docs/SECRET-LEAKS.md` §5 (F337, 04 §8.3 V19): a step change drops
  what the card shows of a secret at the press (the runner's `hide`); the one kept picture of a frame that
  showed a secret is read only during the fade out and emptied when it ends or is cut short. No
  other copy of such a frame is kept.
- Tests, of what a person notices (spec 07): a pressed row opens its step; a later answer that still
  fits is kept after an earlier one changes and one that does not is cleared; Back and the rows keep
  the back stop and the running step's refusals; the bar's button opens the sheet on a one-column
  window and on a full-width step. The runner's are the kernel's update tests over a test flow
  (A29); each flow's are its own crate's.

## 10. Questions for the owner

The owner answered them on 2026-11-19; sections 1 to 9 hold the answers. None is open.
