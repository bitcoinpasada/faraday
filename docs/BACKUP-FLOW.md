# The backup flow

**Kind:** Spec
**Open:** Make a new wallet and Restore ask the vault question first, always, with the warning (Restore also when begun from a description), but Lock and start again and the resume after a lock are not built (§10.2, §11, F351); the backup flow's cards each ask one thing already; the loaded wallets and sticks a card lists stand inside Your choices under the choices made once F351 is built (`docs/FLOW-CONTAINER.md` §8.1); §18.4's sheets and small-panel page (its Open line); §15.8's key loaded out of the very vault the copy takes it from still counts as held; main's text, not yet checked against next's features except §10.2 (the plan, the checklist, the sticks and the public files), §15.8, §18.4, §18.5, §4.4 and §8 for Secure Boot keys, and §9's rows 4 and 5: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.

Decided by the owner (`docs/DECISIONS.md` F31; the plan by place F35,
the backup board F37).

One guided flow makes and backs up every kind of secret Faraday keeps
in a vault: a GPG key, a set
of Secure Boot keys, and the keys of a
Bitcoin wallet with its backup plan (`docs/history/NEW-WALLET.md`). The person
first says where the key will be kept; Faraday reads every stick that
plan uses while nothing secret is open; the vaults are unlocked or made;
the key is made straight into them; one lock seals them; and each stick
is written in turn, by its place. The person stays in the flow from the
first step to the last, and it never shows the stick visit page.

**Why a document of its own.** Four of the five kinds are not wallets,
and the Bitcoin wallet's plan uses the same steps around its own
checklist. The flow is written here once; `docs/history/NEW-WALLET.md` §14.8 and
`docs/FLOWS.md` decision 59 say where each kind enters it.

## 0. Rules the flow keeps

Rules still in force:

- A stick is handed only to a clean process (`docs/SECURITY-MODEL.md` "Stateless" and `docs/FLOWS.md` "Rules every flow keeps").
  Nothing in this flow opens a secret in a process that holds a stick,
  or hands a stick to a process that holds a secret. A change that would
  need either stops and asks the owner.
- The flow is driven by the plan and narrows nothing the plan can say
  (§2). A change that would make the flow refuse a plan the plan screens
  accept stops and asks the owner.
- Every string has the prefix `backup_flow_` (§12), in
  `core/faraday-strings/src/en/`.

## 1. What is decided

(owner, 2026-10-14; F31.)

- **One flow for every kind**, in this order:
  1. **Where it will be kept**: the plan, its places, which of them keep
     a stick, and which vault each stick holds.
  2. **Bring in the sticks**: each stick the plan already names is
     inserted, one at a time, with nothing secret open; Faraday checks
     it can be used, reads what it holds, and the person confirms its
     place.
  3. **Unlock and make the vaults**: existing vaults unlocked with their
     passphrases, new ones made with their own.
  4. **Make the key** straight into every vault the plan keeps it in.
  5. **Lock once**: every vault sealed, everything secret wiped; the
     flow's state survives in `/run/faraday`.
  6. **Write each stick by place**: "Insert the stick for Vault 1 (Place
     1)", what will be written, writing, pull it.
  7. **Done**: unlock to use the key.

  A Bitcoin wallet runs the same steps in another order (owner,
  2026-10-15; §10.2): the vaults first, steps 2 and 3 for the vaults the
  person says there will be; then step 4, the keys made into memory; then
  the plan of step 1, in Back up, with those vaults as its vaults; then
  steps 5 to 7.
- **Why this order.** A stick is read only with nothing secret open. A
  key made first would have to be locked into some vault before a stick
  holding the vault it belongs in could be read; a new Bitcoin seed held
  only in memory would be wiped by that lock. So every stick the key
  will be kept on is read before the key exists. For a wallet the stick
  read before the keys is that of the one vault the person brings in.
  Restore, which makes nothing new, asks the same question first (§11).
- **The plan decides what each stick holds**, before any stick is
  inserted. An empty stick holds what the plan puts there and nothing
  else; a vault has one copy per place the plan keeps it at, as many as
  the person adds, and more than one only where the plan says so.
- **Places, by kind.** A key that cannot be made again from seed words
  (GPG, Secure Boot) is planned at **two places or more**: the
  count cannot go below two, and a plan with fewer is not offered. A
  **Bitcoin wallet** may have as many or as few places as the person
  likes, one included; when every secret of the wallet would sit at one
  place, the plan says so in `WARN` and strongly recommends keeping
  them apart (§10.3). Places are added or removed at any time, part way
  included (NEW-WALLET §14.4). The plan's check lines report what the
  places give; they do not block.
- **Every form the plan allows**: a vault on a stick, paper (words,
  SeedQR, steel), shares, the wallet sheet, a stick of files, the
  watch-only software, or a mix. The stick steps cover only the places
  whose plan includes a stick. A plan with no stick has nothing to bring
  in and no lock for writing.
- **A vault's second copy** is refused on a stick that holds the first
  copy, so the first is never written over and counted twice, and needs
  the hold "This is a second stick". Faraday cannot prove two sticks are
  different; that is the extent of the check.
- **What waits.** Signing waits for the writes for every key that cannot
  be made again from seed words: GPG keys, the
  Secure Boot keys. A Bitcoin key keeps NEW-WALLET §14.3's rule. A key in a
  vault unlocked from a stick signs at once, so existing keys, the
  release's GPG key among them, are not held. A waiting key signs once
  every place its plan gives it is written, which is two or more.

## 2. The plan drives the flow

For a Bitcoin wallet the plan is Back up's (NEW-WALLET §5, §9 and §14),
read from its answers or, once edited on the chart, from its map, and
kept as the type 11 record's lines (`docs/VAULT.md` §7): `seeds`,
`places`, `split`, `wallet`, `software`, `form`, `omit`, `vault v` (the
seeds vault *v* holds), `sticks v` (the places that keep its stick),
`pass i`, and `spot …`. The flow reads `plan::map`'s spots and nothing
else:

| Spot (map) | What the flow does with it |
|---|---|
| `At::Place(p)` holding `VaultStick(v)` | a stick, "the stick for Vault v (Place p)": brought in at step 2, written at step 6 |
| `At::Place(p)` holding words, SeedQR, a passphrase, the sheet, shares, codex32 strings | the checklist's paper items (Templates, printed from Faraday Starter; Copy with F29's check; Codex32 strings, §17.23; Passphrase, typed back, NEW-WALLET §14.7 item 5; Sheets) |
| `At::Vault(v)` | a vault: existing or new (step 1), unlocked or made (step 3), its seeds made into it (step 4) |
| `At::Files` | "the stick of files" (seed files, public files): written at step 6 |
| `At::Software` | the descriptor shown, or its files on a stick: written at step 6 |
| `At::Away` | nothing: the seeds on their own devices |

So the flow allows every map the plan screens and the chart can draw:
places with only paper, places with only a stick, places with both,
vaults at one place or several, a key in one vault or two, a plan with
no vault. Which spots exist is the plan's; the flow only orders the
work.

**The other kinds' plan** is the same model with one key and no paper:
places, each keeping a stick that holds one of the key's vaults. The
default is one new vault, "Vault 1", at Place 1 and Place 2, so two
copies of it. The person may add places, give a place an existing
vault, or give it a vault of its own; a key planned in two vaults is
made into both. For GPG and Secure Boot keys a place can be
removed only while more than two remain: the place count's control
stops at two, and removing a place's stick leaves the place to be given
another. The plan lives in the flow's state (§7), not in a
record: once the flow is done, the vaults themselves hold the key.
GPG's **Paperkey backup** stays on the key's page, outside the plan.

## 3. The kinds

| Kind | Known by (public) | The flow starts at | Step 4 makes | Its page | Signing waits |
|---|---|---|---|---|---|
| GPG key | the primary key's fingerprint | Tools' **GPG key**, Vault contents' **Make a key** | name and email, expiry | the key's page | Sign a file, Renew |
| Secure Boot keys | the owner GUID | Tools' **Secure Boot keys**, **Make keys** | PK, KEK, db | the Secure Boot screen | Enrolment files, Sign or check an image's Sign |
| A Bitcoin wallet's keys | the descriptor checksum and the fingerprints of keys made here | Make a new wallet, Restore, Back up (§10) | New key's seeds, or the restored seed | the wallet card and the checklist | spending, NEW-WALLET §14.3 |

These tiles no longer ask for an open vault first (decision 10's "Make a
vault first"): step 1 is where the vault is decided. A key, or a public
value of it, is never on a stick before step 6.

**What does not wait**: everything that is not a new signature by the
key: a GPG key's public key and revocation
certificate (made For the stick with the key, decision 24), Secure
Boot's **Check** under **Sign or check an image**. Enrolment files carry signatures by PK and
KEK, so they wait.

## 4. The steps

### 4.1 Where it will be kept

One step's card of rows, a place's options as buttons under its row
(DESIGN §4.2, Option buttons):

- one row per place, "Place 1", "Place 2", with what it keeps; **Add a
  place**; a place's buttons choose **A stick with** a vault (Vault 1,
  Vault 2, **A new vault**) or nothing; for a wallet, the paper forms
  stay in Back up's plan (NEW-WALLET §4 and §5);
- one row per vault: "Vault 1 · new" or "Vault 1 · an existing vault",
  with the places that keep its stick; for a wallet, the seeds it holds
  (`vault v`);
- the check lines under them, as the plan's map panel draws them, for
  information.

**Continue** is live whatever the count the kind allows (§1): two or
more places for GPG and Secure Boot, one or more for a wallet. A wallet's
plan shows its check lines and, where they apply, §10.3's two lines.

### 4.2 Bring in the sticks

Only the sticks the plan already names: each `VaultStick(v)` at a place.
Sticks the plan names later (the stick of files, the stick of public
files, a place added after the key is made) and a stick put off with
**Check it later** are checked at step 6 instead (§4.6), since they hold
no vault the key goes into.

- **A clean process first.** With anything secret open when step 2
  begins, its card's foot is **Lock and bring in the sticks**: the lock
  described in `docs/SECURITY-MODEL.md` "Stateless", the flow's state kept.
- **Each stick drawn, in any order** (`docs/STICK-SETUP.md` §3): a figure
  per stick with its name, the vaults it will hold and its state
  (Waiting, Reading, Checked with a tick, or its problem in one line).
  A stick put in goes to the waiting figure pressed last, else the first
  waiting; one at a time ("One stick at a time"); pull it, then the
  next. "Insert the stick for Vault 1 (Place 1)" names the one wanted.
  **Continue** on the card is live once every stick is Checked or
  Checked when written; nothing goes on by itself.
- **A checked figure's sheet.** A press on a Checked figure opens the
  stick's sheet (`docs/STICK-SETUP.md` §5): its name, maker and model,
  size, volume serial, free room, files with their sizes and vaults,
  where known; **Close** is its only press.
- **Check it later.** A waiting figure whose vaults are all new offers
  **Check it later**, on the figure and in its ⋮ (`docs/STICK-SETUP.md`
  §4); a dialog states what it means first. A stick put off reads
  **Checked when written** and is not read at step 2: at step 6 it is
  checked as a stick named after step 2 is (§4.6), and one that fails
  there takes another stick that passes. Putting a stick off keeps
  what it holds: a stick that holds vaults gets the new vault beside
  them. A figure with a vault already on a stick does not offer it:
  that vault is read only before the keys. Make a new wallet's setup offers
  it on no figure.
- **Already read this session.** The boot stick, in the machine already,
  is offered by every waiting figure and in its ⋮: **Use the boot
  stick**, with no insertion, for one stick of the plan at most; it then
  reads **Boot stick**, the other sticks are numbered again from 2, and
  only its data partition is read (F128). A visit's stick, whose listing
  and free space Faraday kept, is offered at step 6 as **Use {label},
  read at {time}**, as long as its room is known to be enough. That press names the stick:
  once read it is bound to its place with no second tap, unless it reads
  like a stick bound to another place, which asks for the hold below
  (owner, 2026-10-25).
- **Usable**, else why and what to do, before anything is made:
  - not FAT32 as Faraday reads sticks: "Not a FAT32 stick. Format it as
    FAT32, or use another stick";
  - a boot partition, labelled `EFI`, `bootfs` or `FARADAYBOOT`
    (`docs/STICK-IDENTITY.md` §5.2): "This is a boot partition. Use another
    stick";
  - read-only: "Cannot be written. Use another stick";
  - too little room: "Not enough room: {needed} needed, {free} free".
    The room is the vault's length, twice where a file of the same vault
    is there to be replaced (VAULT §6 writes beside, then removes), and
    the plan's other files at that place where already known.
- **Which vault.** The stick's `.kdbx` files that pass the header check
  are listed by name (`vault.kdbx`, `vault-2.kdbx`, …), each with its size
  and, when seen open this session, its summary ("Main · seen 14:02").
  A file is named by its size and name, never by a vault id, which is
  inside the encryption and is known only once a vault has opened; a plan
  vault with no file chosen is **nothing chosen**, one with a file the
  person pressed is **chosen**, and one that has opened is **known**:
  - a place the plan gives an **existing vault**: "Which vault is Vault
    1?", a row per file; the one chosen is copied in, as Files holds a
    vault from a stick today; the others stay on the stick untouched;
    one file at an existing place is taken with no question (the unlock
    proves it, and the write replaces only a file whose SHA-256 is a copy
    the vault was sealed from);
  - a place the plan gives a **new vault**, on a stick holding vaults:
    **A new vault beside them** first and chosen, then a row per file
    (choosing one makes the plan's vault that existing one); the new
    vault is written beside them under a free name;
  - an empty stick at a place the plan gives a new vault: bound to it
    with no question; an empty stick is never offered a copy the plan
    does not put there;
  - a vault the plan keeps at several places: each further place's
    stick takes another copy, beside or over the copy it holds of that
    vault;
  - two files of one vault on one stick: "{label} has two copies of
    {vault}: {name} and {name}", and that stick cannot serve that vault;
    another vault, a new one, or another stick. This is found only by
    identical bytes or by ids this session knows; different bytes never
    opened cannot be told apart before an unlock, so the person picks one,
    it is replaced, and the other stays;
  - a copy of a vault whose id the session knows, differing from one
    already read this session (other bytes): "{label}'s copy of {vault}
    differs from {label}'s"; the person picks the copy to unlock, and the
    other is written over at step 6 only after a hold, and only where its
    SHA-256 is a copy the vault was sealed from (decided, §14 item 3);
    any other copy is asked about;
  - a vault found, and files on the stick nobody has opened: no question
    and no extra unlock. The card says "{vault} goes beside these", lists
    the files, and the vault is written beside them, every file byte for
    byte, under its own name when no file has it; a file under its name is
    the question at step 6 (§4.6, F203). A person who knows one of those files is the
    copy to use presses **Use {file} for {vault}**: the file is unlocked,
    and if it is another vault the unlock says "{file} is not {vault}",
    closes that vault (only when it was opened from that file and holds no
    change not saved) and leaves the file as it was, and only the stick the
    file was pressed from gives up its pick of the vault; if it is an older copy of the same vault,
    **Open this copy?** asks first, and **Keep locked** gives the file up:
    the vault's row goes back to the copy proved (it offers **Open** again)
    and the stick the file was pressed from goes back to a new vault beside
    its files, as **I do not have its passphrase** does. A file the session knows as another vault is not
    listed and has no press: it stays as it was and the vault goes beside
    it. A stick named by its own press at step 2 is bound at once only
    where no such line is to be shown.
- **Which place.** Each stick is named by the plan. The person confirms
  it: a tap, **This is the stick for Vault 1 (Place 1)**, when the stick
  reads differently from every stick already bound; a hold, **Hold: this
  is the stick for Vault 2 (Place 2)**, when it reads the same as a
  stick bound to another place (two empty sticks from one image, of the
  same label and serial), since only the person can tell them apart. A
  stick that reads as one already bound to another place, and holds
  something to tell it by, is refused: "This is the stick for Vault 1
  (Place 1)". Two vaults kept at one place may share a stick: asked for
  Vault 2 (Place 1), the stick bound to Vault 1 (Place 1) is accepted
  with a tap, **One stick for both**.
- **What is kept of each stick**: its label, FAT volume serial, listing
  (names and sizes), the SHA-256 of each vault file, its free
  space, and its binding (place, vault, existing file or new).
- **Pull it**, then the next place.

### 4.3 Unlock and make the vaults

With no stick in (a stick inserted opens decision 8's Pull sheet,
"Pull the stick to unlock"). No vault is unlocked until every stick of
step 2 has been read; then the step offers what fits, each vault on its
own row, in the order the person chooses, and unlocks nothing by itself
(owner, 2026-10-26; F121):

- each existing vault found: **Open {vault}**, then its passphrase and
  **Unlock {vault}**, with Unlock's memory check; a vault kept at several
  places is unlocked once; one vault unlocks at a time, and while it
  does the other rows' presses are dimmed; a file found to be an older
  copy stays locked while **Open this copy?** asks over the card, and
  after **Keep locked** its row offers **Open** again (§4.2);
- each new vault: **Make {vault}**, Make a new vault (decision 21's
  Size, Name and passphrase), its own passphrase, once per vault of the
  plan. Where only Create applies (no vault found on the sticks, none
  open in memory), Make a new vault opens for the first new vault by
  itself once the last stick is bound; while a stick is in, the Pull
  sheet comes first, "Pull the stick to create the vault, then your
  key", and Make a new vault opens when the stick is out (owner,
  2026-10-25);
- the vault's id is bound when it has opened, from what the unlock
  recorded: a plan vault whose file was a person's pick or taken from the
  stick is known by it. A vault opened from a file that is another plan
  vault, or whose id differs from the one the plan knows, is closed with
  "{file} is not {vault}", nothing is written, and the flow stays on the
  step;
- **I do not have its passphrase**, under an existing vault, gives up a
  file tried for a known vault (the row offers **Open** again, for the copy
  proved, and the stick the file was pressed from goes back to a new vault
  beside its files) and offers **A new vault beside it** (the plan's vault becomes new, written beside that
  file at step 6) or **Use another stick** (back to step 2 for that
  place, which locks first when a vault is already open);
  in the round after the lock (§15.8) it offers neither, since the plan would
  forget a vault that is sealed and on its sticks: a vault the round adds comes
  off the plan again on the board.

### 4.4 Make the key

The kind's own form (§3), then **Make the key**: made once, and saved
into every vault the plan keeps it in, in one action, all or none; the
Lock card then opens by itself, naming the key. Secure Boot keys' files
for the computer (the enrolment files) go into the Outbox with it. For a
wallet, New key makes each seed into memory and no vault is written to
until Back up's plan says which seeds go into which vault (§10.2); a key
kept only on paper is made and shown for copying, as today. Restore
takes the seed typed or scanned, into memory the same way.

For a wallet, the rest of Make a new wallet, the rest of Back up's plan
(paper, SeedQR, the sheet and shares, the descriptor's form and
software) and the checklist's items follow, unchanged, with the keys in
memory (§10).

### 4.5 Lock once

Only when the plan writes any stick. The **Lock** card: the lock
sheet's sections, **Kept** then **Wiped from memory** (decision 28), and
**Lock and write**. Every open vault is sealed For the stick and
everything secret wiped; the app starts again clean, on step 6. A plan
with no stick skips steps 5 and 6. For a wallet of Make a new wallet,
the idle lock waits until this step (`docs/history/NEW-WALLET.md` §18, F58).

### 4.6 Write each stick by place

One card per stick, in place order, then the stick of files, then the
stick of public files:

- **Insert** "Insert the stick for Vault 1 (Place 1)", with a row per
  file it will hold: "{vault file} · {size}", the public files.
- **Checks** on arrival, and again of a stick that stays in when a vault
  is locked by itself and its card asks for that stick (the vault was put
  right, or its new file is to go there):
  - a stick bound at step 2 must read as it did then (label, serial,
    listing, the vault files' SHA-256, with what this flow wrote to it
    since): else "Not the stick read for
    Vault 2 (Place 2)", and **Use another stick**, which checks a new
    stick as step 2 does and writes the vault beside what it holds (a file
    under its name is the question, F203);
  - a vault's second or later copy: refused on a stick that holds an
    earlier copy ("This stick has the first copy"), then **Hold: this is
    a second stick**, or for a third and later copy **Hold: this is
    another stick** (the place named in the record);
  - a stick that holds a file this flow wrote for another stick (by
    SHA-256): "This stick has Place 1's files";
  - a stick the plan named after step 2 (the stick of files, the
    stick of public files, a place added later) or one put off with
    **Check it later**: step 2's usability checks and room now, then
    the tap **This is {stick}**; a put-off stick that holds vaults gets
    the vault beside them, with no question, the vault being made;
  - two sticks in: "One stick at a time".
- **Writing**: "Writing {file}", with DESIGN §4.14's Progress, still,
  under it: the write has no count.
- **Written**: "Written and checked on {label}" in `OK`, the files and
  the stick's row ticked, and each checklist item whose file it was
  ticked "Written to {stick}"; **Pull the stick**.

The bytes are For the stick's sealed copy. Each file is
`StorageCommand::Write`, read back and compared, as a visit writes it;
a vault replaces a file whose SHA-256 is a copy the vault was sealed from
(VAULT §6) or, where no file has its name, is written under it. A file
nothing proves under its name stops the write for the question
**Overwrite** (a hold) or **Save beside** (a tap), one file in turn (F203);
going back writes no more of this stick's files and the stick does not
count. The vaults are sent first and the plain files only once no vault is
unanswered, so a going back leaves none of them written, and a vault
already written is a proved copy on the next try. A vault the plan
makes new goes beside under a free name with no question. Other files follow **Already on the stick**'s rules
(decision 58) with Keep both for a file of another content under the
same name. Each answer adds to the receipt (decision 25), one block per
stick.

### 4.7 Done

A Result: "Written" in `OK`, then one list row per stick: the stick and
its vault and place ("Stick 2 · Vault 1 (Place 1)") as the headline, the
stick's label and the files written as the supporting line, the time at
the right. **Unlock {vault}** opens Unlock with the vault picked and
lands on the key's page, where it signs; for a wallet, the checklist's
done card (NEW-WALLET §14.6), with nothing For the stick. For Secure
Boot keys it reads **Unlock {vault} for the enrolment files**. It is
tonal, under the list; **Done**, the card's filled button, leaves the
flow as the back arrow does.
**Open:** a wallet's Done card has no **Unlock {vault}** yet.

### 4.8 Changing the plan

(owner, 2026-10-14.) **Change the plan** is under every card, at every
step (NEW-WALLET §14.4). Sticks are asked for only once the plan says
how many places there are and which keep a vault's stick; nothing is
inserted before step 2.

**Adding a place after the key is made:**

- **A new vault on an empty stick**: no extra round. The vault is made
  in memory (Make a new vault, its own passphrase) and the key saved into
  it. Its stick is checked (format, room, empty) when it is inserted at
  step 6; one that fails offers **Use another stick**.
- **A copy of a vault already in the plan**: no extra round; one more
  stick at step 6, with the second-copy rules.
- **A stick holding an existing vault the key should go into**: not
  offered. An existing vault is brought in only before the keys (§10.2,
  §17.21 item 5; owner, 2026-10-20). The extra round
  **Add {vault}** that was specified here, and its offer for a key kept
  only on paper, are not built.

**Removing a place:**

- **Before its write**: the key is taken out of that place's vault in
  memory; a vault that was new and held only this flow's keys is
  dropped, its file with it; the stick leaves step 6. So with a vault
  the Vaults count takes away. The key stays where no other open vault
  of the plan holds it, and a locked vault is left as it is.
- **After its write**: the copy stays on the map as what it is until
  **I destroyed this copy** (NEW-WALLET §14.4 item 1, §9.4).
- **The minimums hold**: a GPG or Secure Boot plan keeps two
  places; the control to remove a place is not drawn at two. A wallet
  may go to one place, with §10.3's warning.

## 5. Screens, progress, leaving

- **One step's card at a time** on the flow container (FLOW-CONTAINER;
  DESIGN §4.14), the head reading the kind ("Secure Boot keys", "GPG
  key") or a wallet's name ("Backup of Savings"; "Bitcoin wallet" for one
  with no name) then "Step 2" (no total: the cards a plan
  skips change it); the earlier cards are rows in Your choices, "{card}"
  and its value, a press on one opening it. Steps 2 and 6 hold one
  sub-card per stick, each closing with its place and label when done.
  The cards a plan skips (2, 3, 5, 6 with no stick) are not drawn and
  not counted.
- **Inside a card**: Insert is the medium's icon and the line centred;
  the vault choice is a Choice; the hold is the Hold layout (the record
  centred, the hold at the bottom with **Use another stick** beside it);
  Writing is the Progress bar; Done is a Result.
- **On the Pi** "stick" is "card or stick" by `app.medium` (F216). **A developer
  build of Faraday Demo** (F30) uses its stick folders as sticks. In Practice
  the flow opens and its Make is dimmed (`docs/DEMO.md` §4): the demo makes none of these keys
  (F30).
- **Never the stick visit**, at any step, 2 and 6 included. While the
  flow is on screen and not left, a stick arriving is the flow's:
  `stick_arrived` neither moves to `Screen::Visit` nor sets the visit's
  defaults; at steps 3 and 4 it brings the Pull sheet; on the Lock card,
  no Lock sheet, since **Lock and write** takes it.
- **Leaving.** Back, Escape or a sidebar item leaves on any card but
  while writing, where pulling the stick is the way to stop. Leaving
  keeps the state. Before step 4 the tile, or Make a new wallet, reads
  **Continue** and resumes; after it, **Continue the backup** on the
  key's page (the **Backup** row, §8), on Home as its lead ("Continue
  the backup of {key}"), and in place of a waiting action. After
  leaving, a stick goes to the stick visit as any stick does, and the
  flow's files For the stick are listed there tagged **In the backup**,
  not tickable.
- **Coming back with a vault open again** (the person unlocked after
  leaving step 6): the flow comes back on **Lock**; written sticks stay
  written.
- **After a lock**, a process with a flow not left opens on its step. A
  GPG key's or Secure Boot keys' flow brought back so has Tools behind
  it, not the Home the restart starts on, so its Back leaves to Tools.
  While a flow waits for a stick there is no idle power-off; a flow left
  is listed with what is waiting.

## 6. Worked examples

**A. A GPG key, one vault at two places** (the default).
Where: Vault 1 new, its stick at Place 1 and Place 2 → Insert the stick
for Vault 1 (Place 1): empty, bound, tap → pull → Place 2: empty, reads
as Place 1's did, so **Hold: this is the stick for Vault 1 (Place 2)** →
pull → Create Vault 1, its passphrase → name and email, **Make the key**
→ Lock and write → Insert the stick for Vault 1 (Place 1), writing, pull
→ Place 2: the first stick refused; the other, hold "This is a second
stick", writing, pull → Done → Unlock Vault 1 → the key's page; it
signs.

**B. A single key**: the seed in Vault 1 with its stick at Place 1 and
Place 2, the descriptor on the stick of files. Create: kind → Use
vaults: Yes → Sticks and vaults: 1 vault, 1 stick, New → insert Stick 2 (empty,
bound, tap) → Create Vault 1 → New key, made into memory → Check →
Back up's plan: the seed in Vault 1, its stick at Place 1 and Place 2,
the description as files → checklist: Vault 1 (**Save into** Vault 1),
Public files (**Make them**), Envelopes → **Write to sticks**: Lock and
write → Vault 1 (Place 1), the stick read for Vault 1 → Vault 1 (Place
2), a new stick checked when it is inserted, with the second-copy rules
→ the stick of files: checked, tap, `savings-descriptor.txt` written →
Done → Unlock → the done card.

**C. A 2-of-3, each key in its own vault.** Vault 1 an existing vault
on one stick; Vault 2 and Vault 3 new, on empty sticks. Use vaults: Yes
→ Sticks and vaults: 3 vaults, 3 sticks, Vault 1 Already on a stick → insert
Stick 2: it holds `main.kdbx`
and `main-2.kdbx`; "Which vault is Vault 1?" → `main.kdbx`, copied in;
tap → the stick for Vault 2: empty, checked, bound; tap → the stick for
Vault 3: empty, reads as the second did, so the hold → every stick is
read → the step offers Open Vault 1, Create Vault 2 and Create Vault
3: Open Vault 1 and Unlock; Create Vault 2 and Vault 3, each its own
passphrase → New key three times, into memory → Back up's plan: Key 1
into Vault 1, Key 2 into Vault 2, Key 3 into Vault 3, a place each → the
rest of the plan and the checklist, each vault's **Save into** → Lock
and write → the stick for Vault 1 (Place 1): `main.kdbx` replaced,
`main-2.kdbx` untouched → Vault 2 (Place 2) → Vault 3 (Place 3) → Done.

**D. A 2-of-3 mix.** Two vaults set up, Vault 1 and Vault 2, on a stick
each; Key 3 on paper. The setup asks for two sticks only → Unlock or
create Vault 1 and Vault 2 → New key three times, into memory → Back
up's plan: Key 1 into Vault 1 and Key 2 into Vault 2, their sticks at
Place 1 and Place 2, Key 3's words at Place 3 → checklist: Templates
(printed from Faraday Starter), Copy of Key 3 (F29's typed check), Vault 1
and Vault 2 (**Save into**), Sheets, Envelopes → Write to sticks: Vault 1
(Place 1), Vault 2 (Place 2), the stick of public files (the sheets as
PDFs) → Done. Key 3 is held until its copy is checked; Keys 1 and 2
until their sticks are written.

**E. Paper only.** No vault, no stick: steps 2, 3, 5 and 6 are not
drawn; the keys are made and copied, the checklist as today. A single
key backed up as words takes Paper only by a shorter way (§19).

## 7. The state

`faraday-core/src/backup_flow/mod.rs`, `BackupFlow`;
`BackupFlowArea` (`faraday-core/src/backup_flow/area.rs`) on `Faraday`,
read through `Faraday::backup_flows()`, at most one on screen.

| Field | Holds |
|---|---|
| `kind`, `subjects` | the kind, and each subject by §3's public value once made |
| `plan` | for a key, its places and vaults (§2); for a wallet, the wallet's checksum, the plan's answers being in Back up's state and, once written, the type 11 record |
| `vaults` | each vault: existing (file name, id once unlocked, length) or new (its name), its places, and the file being tried (`trying`) |
| `sticks` | each stick: its name (vault and place, or the stick of files, the stick of public files), what step 2 read (label, serial, listing, each vault file's SHA-256, free space), its binding, the files it will hold, and how it is confirmed |
| `sealing` | per vault, the SHA-256 of the sealed bytes the flow writes |
| `written` | per stick written: each file's name and SHA-256, the label, the time |
| `step`, `left`, `back` | where the flow is, whether the person left it, and where the last unlock lands |

**Kept** under the key `backup-flow` in `/run/faraday`, a line per
field, split by tabs, written at every lock and read back by
`restore_kept` (`memory.rs`), as the receipt and the vault summaries
are. **Gone at power-off.** Nothing in it is secret: names, sizes,
ids, hashes, labels, fingerprints, the npub. It says which keys were
made this session and where they are kept, in RAM until power-off, as
the summaries do (VAULT §11). Nothing of it is written to a stick or a
file For the stick.

**What counts as written**: only the flow's own step 6 write, read back
and matched. A write made on the stick visit page does not count
(decided, §14 item 4).

## 8. What waits, and the key's page

- **The key's page** gains the row **Backup**: "Not written", "Written
  to {n} of {m} places", "Written to every place", with **Continue the
  backup** until done. A key unlocked from a stick has no row.
- **A Bitcoin key's details** open the backup of a wallet that uses it, by
  **Back up this key** (`WALLETS.md` §13).
- **While a waiting kind's writes are not done**, its waiting actions
  (§3) read **Back up first** and open the flow that made that key, on its
  step.
- **Once every place the plan gives the key is written**, they are
  themselves again, from the unlock **Done** leads to.
- The gate reads the flow's state only; the vault carries no mark of
  the flow (§14 item 2).

## 9. What each event does at each step

| Step | A lock | Power-off | Stick pulled | Wrong stick | A copy of the vault not seen |
|---|---|---|---|---|---|
| 1 Where | locks as any lock; the flow resumes on Where | gone; nothing was made | — | — | — |
| 2 Bring in | nothing open to lock | gone; nothing made, nothing written | before the place is confirmed: nothing bound | bound to another place: refused; unusable: why and what to do | differs from a copy read: the person picks; the other replaced only after a hold |
| 3 Vaults | the vaults lock; resumes on Vaults, unlocking again | gone; new vaults never sealed are lost | a stick in brings the Pull sheet | — | — |
| 4 Make | the vaults seal with the key in them, For the stick; resumes on Write, the key made; a lock while the key is being made makes none and resumes on Vaults | gone, the key with it; the Power sheet says "nowhere else" | a stick in: Make is refused, by its button and by Enter, until it is pulled | — | — |
| 5 Lock | is the step; resumes on step 6 | gone, the sealed vaults with it | — | — | — |
| 6 Insert | nothing open | gone; sticks written hold the key | — | "Not the stick read for …", the first copy, another stick's files: refused | — |
| 6 Hold | — | gone | back to insert, nothing written | — | — |
| 6 Writing | — | gone; a part file VAULT §6 step 4 settles | "Pulled before the copy was checked. Nothing counted", back to insert | — | — |
| 7 Done | — | the copies are on the sticks | — | — | — |

- **After a power-off** nothing of the flow is left, and a key unlocked
  later from a stick signs at once. A power-off between writes leaves
  the copies written so far: the person chose the places, and can write
  the rest or stop there (decided, §14 item 2). The Power
  sheet lists it first, in the danger tone: "Backup of {key}: written to
  {n} of {m} places".
- **The plan while a key is being made** (Secure Boot keys take a
  while): it does not change; a press that would change it is refused
  with "Making the key". A vault taken out of the plan before is never
  written to: an open vault is known by its identifier, not its number.
- **A vault changed after a stick was written** (left, unlocked,
  changed, locked): `sealing` takes the new bytes; written sticks stay
  written for every key their sealing held, and show "Changed since
  written" as any copy does.
- **A stick's first copy deleted** (decision 54, a wipe): that stick's
  card opens again, "The stick for Vault 1 (Place 1) no longer has the
  vault".
- **Changing the plan part way**: §4.8 before the lock, §15.8 after it.
  A lock during the round that fills a vault again (§15.8) resumes on
  its Vaults card; a power-off ends it, the key's vaults sealed For the
  stick lost with the rest of `/run/faraday`.

## 10. The Bitcoin wallet

### 10.2 The change

(Every bullet below keeps what the plan can say: §2.)

- **Make a new wallet** asks first about the one kind of vault that must come before the keys, an existing one (F351): its main steps are **Vault**, Kind (Quorum for a multisig), Keys and It matches, and its plan is made in Back up after the keys (owner, 2026-10-15; the order, 2026-12-09). In order:
  1. **A vault you already have on a stick**, always asked, first, loaded keys or not: "Use a vault you already have on a stick?". The rule is the owner's: if the person intends to use an existing vault as part of their backup, it must be in Faraday before the keys are loaded, or loaded at the same time as them, and before a new key is created; the keys themselves can come from anywhere (a plain-text file, a QR code, typed, a vault, any way in), only the vault is bound (§17.21 item 5: a stick not read this power-on cannot be read after the keys without the lock, which wipes them). With nothing loaded, a yes brings in that one stick and unlocks its vault in this flow, never on the stick visit page, as §4.2 and §4.3 describe, and it stays open for the flow, its row of Your choices naming it ("Vault: Family"); a stick that holds vaults offers which existing vault this is; a stick with no vault is not made into one. With keys loaded, a yes on a stick shows a warning on screen: a vault you already have on a stick cannot be opened now, because keys are loaded, so it cannot back the new wallet up. The warning's actions: each existing vault already open in Faraday is an answer; **Continue without it** ("Vault: none"); and **Lock and start again**, which first confirms ("This clears the loaded keys and ends this flow"), then locks, then opens Files with the stick pane waiting ("Waiting for {stick}", its line saying to insert the stick or card with the vault). Once the stick is in and its vault unlocked, Faraday resumes Make a new wallet by itself, its first row reading "Vault: <name>", the flow going on from Kind with nothing else loaded; this is a flow that resumes by itself after a lock, because the lock is the only way to open a stick's vault and the flow carries its kind alone, no key and no draft (`docs/spec/05-runtime.md` §7.4, `docs/AT-LOCK.md` §5). Back returns to the question. The warning names existing vaults only, never vaults in general. A new vault is not bound by any of this and nothing about new vaults moves: it is not made here, it is added on the plan (step 5, §4.8's round).
  2. **Keys**, made into memory, as before. No key or wallet description
     is written to any vault by the setup.
  3. **Back up's plan**, after the keys, as it was before F31: which
     seeds go into which vault, how many places, the paper forms, SeedQR,
     files, the passphrase, the wallet description, the software. The
     vault brought in at step 1, if any, is the plan's Vault 1; the plan
     adds new vaults on its board, and shows each by its name. The checklist's
     vault item saves into the vault set up for it.
  4. **The checklist and Write to sticks**, as built: one
     lock, each stick by place. A plan that keeps a vault at more places
     than the one stick it was set up on writes the extra copies at the
     write step, to new sticks checked when they are inserted, as an
     added copy is (§4.8). A vault the plan adds is a new
     one, made in the checklist (§17.21 item 4) with its own passphrase,
     and written at the write step to a new stick checked when it is
     inserted.
  The stick read for a vault goes to the first place the plan gives that
  vault's stick; a stick the plan then gives no vault is not written.
- **Restore** asks the vault question first, exactly as Make a new wallet does (F351): the same rule, the same warning, the same actions and the same resume after a lock (§11). Its plan is in Back up after (§11).
- **New key** makes each seed into memory, with F6's flag set;
  **Restore** takes its seed into memory. Neither writes to a vault.
  `Item::Vault(v)` is done when the open vault set up for plan vault `v`
  holds what the plan puts in it, and its **Save into {vault}** puts
  there each seed, its passphrase with it or alone as the plan puts it,
  each codex32 string, each share of the description or the whole of
  it, and a copy of the plan, in one press (the vault owner's
  `BackupSave`); a refusal names the vault. One rule says what the plan
  puts in a vault and what is missing (the kernel's `vault_needs` and
  `first_missing`), asked of the records the vault holds at that moment:
  for the item, whenever a vault changes; at Lock and write
  (`BackupLock`), which is refused while a vault is not open or lacks
  something, and has the lock write every vault of the plan, changed
  since it was opened or not; and of each file a lock writes (§15.8). An
  open vault that already is one vault of the plan is refused for
  another ("The open vault is Vault 1 of the plan: open or make another").
  A wallet is the same one whatever order the keys of a `sortedmulti` or
  a `sortedmulti_a` are written in, and the plan is held only where the record says the plan as
  it is now (`plan_digest`: every answer, not the `seals` and `held`
  lines, nor a row with nothing ticked): **Lock and write** saves
  it first into each vault that keeps one. A save of the plan that
  changed a vault is told as an edit of it, and Back up reads the copies
  again. A record is told by its name (`Name`) and by what is known of its
  secret (`Known`): that it is the plan's, another, or not known. A
  codex32 string and a passphrase kept alone are compared with the
  session's own, or a string proved with the others its key holds
  (`docs/CODEX32.md` §9.5): another one under the same name is not the
  plan's, and Save into asks before it replaces a string; one not known is
  not held, and the refusal says why and what to do.
- **The plan is asked whether it keeps every secret** (`kept_nowhere`) of
  each key that was here in this backup, loaded now or not: at Make the
  checklist, at Lock and write and before a checklist ends, with the same
  words, as a key may come or go in between.
- **A file on a stick is written there, or the plan stops before the
  lock.** The sheets, the public files and the seeds' files of an older
  plan's stick of files are handed over by name, as the plan asks for
  them at that moment (`files_out`: made for these answers, this wallet's
  name and the keys loaded, and in the Outbox unchanged), and each goes to
  the one stick the plan names for it and to no other. The description,
  a share and the software's own file kept on a stick at a place are made
  by **Lock and write** itself, once the vaults are sealed, and handed
  over once every one is in the Outbox; one that does not come to be
  stops the lock, naming the file, and takes the others out again
  (`stick_files.rs`). A seed's words, SeedQR and passphrase kept there are
  made with them, each let out by the hold held for that one file
  (`plain_files.rs`): asked at the drop on the board, else at **Lock and
  write**, one file at a time before the vaults are asked. The hold is kept
  while the file is on a stick of the plan and its key is loaded, and goes
  with the backup and at a lock; a file whose key is not loaded stops the
  plan by name, and so does the SeedQR of words that are not English. A
  codex32 string's file is let out the same way, from the string the key
  holds in this session; one that is not here stops **Lock and write**, by
  its share and its set, before any hold is asked. A Krux code is no
  secret and asks nothing: its stick takes the two files its item made,
  found in the Outbox by their SHA-256, or put there again where it has
  neither, and handed over by the names they have there: beside another
  file of the name in Files they are given the next free one. Another file
  under one of the names in the Outbox stops the lock and is not replaced. On an older plan's stick of files nothing makes either, and
  Make the checklist refuses it by name. Past the lock the flow
  asks again: a stick owed a file, one whose file is gone, one whose seed's
  file is no longer marked a secret and one with nothing to write are
  refused with the reason and never read written, in a line kept over a
  lock either, and no key is let go while the plan is owed a file. A public
  file or sheet goes over with its SHA-256, kept over a lock, and other
  bytes under its name are refused too; made again on the wallet's own
  Public files, which past the lock makes with the plan's answers (as many
  keys left off each split sheet), it is the plan's from then on. A
  picture kept on a stick at a place is read back off it decoded, as
  §17.13 item 7 has it: what each must read as (`ReadBack`: a public one's
  SHA-256 of what its code holds, a SeedQR's key by its fingerprint) goes
  over with the files and is kept over a lock. One that does not read is
  written once more over itself, under the name it was written as. A
  picture on the stick of files or of the public files is compared by its
  bytes alone, as on main. At Done
  every file written moves from the Outbox to Files, the vaults with them,
  each in place of older copies of the same vault there:
  the next lock drops a seed's file there, and a copy deleted off its stick
  is written again from there. A seed's file is taken from Files only where
  the backup itself moved it there: another of its name, come in from a
  stick, is not it.
- **What a vault may not hold** (`vault_bars`). Save into is refused, and
  the item and Lock and write with it, for an open vault that holds a seed
  or a passphrase only another vault of the plan is to hold ("Home holds
  another vault's seed"), but for one this backup itself put there. Once
  a save lacks nothing, it takes out what this backup put there and the
  plan no longer does, and the codex32 strings another vault is to hold
  (`docs/CODEX32.md` §9.5), each only while the session or another open
  vault holds the same secret; a key stays while the vault keeps another
  wallet's record, and a string while another wallet's plan there keeps
  it. A string of a set rotated away goes once its key is loaded, whatever
  holds it, and stays, named, while it is not (F361). What stays is
  named on the item ("Also in this vault, not in the plan for it"), as is
  a passphrase stored with words the plan wants alone (an Electrum seed's
  extension too, whether or not the key here was loaded with it), and a string that
  has the name of one another vault is to hold while its key is not
  loaded, so that nothing says whether it is that one.
- **A seed whose key was removed** keeps, in Back up, the passphrase and
  the kind it had, or those the stored plan gives it: the plan does not
  change because a key is gone. Nor because one came: a row the stored
  plan has not, of a vault or of a passphrase, has nothing ticked.
- **A key made here is held** until the last stick while the plan keeps
  any piece of it in a vault or on a stick, a passphrase kept alone and a
  codex32 string too (`seed_on_stick`); one kept only on paper is let go
  with the last item before the sticks.
  The vault saved into is the current open vault: no plan vault is set
  up outside a wallet's flow, so none is chosen per item. A seed to be saved that has a codex32 set or a BIP-85
  origin first opens the Keep sheet (`docs/VAULT.md` §7), no step of its
  own: Save carries on with the press, Cancel saves nothing.
- **The sticks** of the plan, from its map, one per spot that is a
  stick, holding what the map puts there:
  - a stick per `VaultStick(v)` spot at a place (brought in at step 2),
    with no upper bound: a vault, or any one key's vault, may be kept at
    as many places as the person adds, one copy per place;
  - **the stick of files**, the `At::Files` spot: each seed's file where
    the plan keeps seeds as files;
  - **the stick of public files**: the public files where the plan keeps
    the wallet as files or gives the software its text form, and the
    sheet or shares as PDFs, to print. It goes to an online computer,
    so it never keeps a secret file (a seed's words, SeedQR or
    passphrase, or a codex32 string, as a file). Where a place that
    keeps a vault's stick holds the wallet, it is that place's first
    stick, in the flow's order, that keeps no secret file; else, where
    the plan's `At::Files` spot holds the wallet and no seed's file,
    that spot's stick; otherwise a stick of its own.
  The last two are named after step 2 and checked at step 6.
- **The public files** are those of faraday-public-files' `names`, with the
  account keys added (owner, 2026-10-14; FLOWS decision 6 lists them):
  the descriptor, the multisig config, Sparrow's wallet file, the BSMS
  record, Bitcoin Core's import, as the software and form chosen make
  them, their pictures where the form is QR, and for each key loaded
  here its account key, `xpub-{fp}.txt`, and on a `wsh` or `sh(wsh)`
  multisig at Create's own account its BIP 129 key record,
  `xpub-{fp}-bsms.txt` (as faraday-public-files' `key_file` and `record_file` make
  them; the record is signed by the key, so it is made before the
  lock). A cosigner's key not loaded here has neither; its account key
  is in the descriptor.
  A 2-of-3 `wsh` with its three keys made here, Sparrow chosen, the text
  form and the whole sheet at each place writes to the stick of public
  files: `savings-wallet.json`, `xpub-{fp}.txt` and `xpub-{fp}-bsms.txt`
  for each of the three keys, and `savings-backup.pdf`.
- **Which stick the public files share is the person's choice**
  (owner, 2026-10-14), short of a secret file. Where the plan's map puts
  them on a stick that also keeps a vault copy (a board edit), the flow writes them there, with no warning and
  nothing blocked. A secret file never shares their stick, so a plan
  accepted at the lock can be written: where the stick chosen as above
  keeps a secret file, the public files get a stick of their own
  (`plan_of`). A stick that would still take both is refused at the write,
  naming the file and the stick (`backup_flow_public_secret`). The backup's Learn page
  states, as a fact, that a stick of public files is read on the online
  computer that runs the software or prints the sheets, and that
  whatever else is on that stick goes there with it (§14 item 6).
- **A new last item, `Item::Sticks`, Write to sticks**, after Envelopes,
  in any plan with a stick to write: its body a row per stick, "Vault 1
  (Place 1)", "Stick of files · 1 file", each ticked as written, its
  files under it; its foot **Lock and write** (step 5), then step 6 on
  the Back up screen. The items that end in For the stick are done when
  their file is made, as now, and read "Written to {stick}" once it is.
- **F6's hold at the lock**: every other item is done when **Lock and
  write** is offered; the lock clears the held flag (VAULT §7, type 2
  bit 1) in the vaults it seals, so the copies on the sticks say the
  backup is done, and the hold moves to the flow's state. A held key is released when every stick of the plan is written and each of the seed's own planned sticks is among them, non-empty, whether it is in the session then or typed in later; a key the plan keeps only on paper is released when the other items are done.
- **The done card** loses **Write to {a stick}**: nothing the plan made
  is left For the stick. A written file has left For the stick, so the
  Outbox never holds it twice; one taken by two sticks leaves once both
  are written. The chart's stick node keeps `WriteAsk`, outside the
  checklist.
- **The blank template** is printed from Faraday Starter (owner,
  2026-10-14; `docs/STARTER.md` §3.8), on the online computer, before
  the copies by hand. The checklist's **Templates** item no longer makes
  a file: its body reads "Print {n} from Faraday Starter: Blank
  templates, {words} words, {copy}", with one clause more per codex32
  length the plan places ("3 from Blank templates, codex32, 48
  characters", `docs/CODEX32.md` §9.3, §17.23) and, planned, one for a
  Krux code on Paper ("1 from Blank templates, Krux code, 33 × 33",
  `docs/KEF.md` §15.5), and its foot is **Done**, a press,
  as Envelopes' is. An Electrum seed's words have no clause, since the
  Starter has no Electrum form (`docs/KEY-FORMS.md` §8.4): a plan whose
  only copy by hand is Electrum's words has no Templates item. Both
  presses are kept with the wallet's backup record, as are the descriptor shown as a code and a passphrase typed
  back, so Write to sticks' lock and the unlock after it leave them
  done. No template is written to a stick, and
  `blank-template-{words}-words.pdf` is no longer made here.

### 10.3 One place, and the passphrase

(owner, 2026-10-14.) One backup place is allowed for a wallet, and
nothing here forces a choice; two lines of fact say what the plan
gives.

**What NEW-WALLET's plan does today.** `Answers::defaults` gives a
single key two places and puts a seed's passphrase (`pass i`) at the
first place that keeps none of its words; `set_places` never lets a
passphrase share a place with its words on paper. A vault's stick is
not counted: with the Paper and vault preset on a single key, the words
are at Place 1, Vault 1's stick at Place 2, and the passphrase on paper
also at Place 2, beside the vault that holds the seed. "One place found:
can spend" reports a place that alone gives a spend; nothing names the
case of every secret at one place, and a single key with no passphrase
gets no word about it. §3.6 offers **Add a passphrase** on Create's
Keys card, for a key loaded from words without one.

**The one-place warning.** A new test, `plan::all_at_one_place(shape,
answers) -> Option<usize>`, gives the place, if any, that holds every
secret of the wallet: every seed of the wallet, loaded here or not, in
any form (words, SeedQR, a vault whose stick is there; a seed file, on
the stick of files, is at no place and does not count, nor is a seed
kept on its own device), and every passphrase of those seeds (on
paper there, or in a vault whose stick is there). It fires on a
one-place plan, on every seed and passphrase at Place 1 beside other
places, and whenever a seed and its passphrase are at the same place.
A single key with no passphrase fires it at every place that keeps the
seed. When it fires, a fourth line, in `WARN`, under the three check
lines:

- `plan_all_at_one_place`: "Every secret of this wallet is at {}.
  Separate places are strongly recommended."

It is drawn by `glance::check_lines`, so it shows wherever the three
lines do: the plan's map panel, the done card's strip, the wallet card's and the open vault's strips
(NEW-WALLET §14.6), stacked as a fourth row on `small`.

**The passphrase line.** For a single-key wallet whose key has no
passphrase, a fifth line, in the body tone, under the warning, with its
action:

- `plan_passphrase_apart`: "A passphrase kept at another place than the
  seed is recommended."
- `plan_add_passphrase`: **Add a passphrase**.

**Add a passphrase** opens Create on the Keys card with the key in its
slot and §3.6's fields open; the key with a passphrase is another key
and the wallet another wallet, which the Keys card shows by its
fingerprint. The line never blocks Continue, the checklist or a spend.

**The default with a passphrase.** `Answers::defaults` and every preset
put a seed's passphrase at the first place that keeps no copy of that
seed in any form, its vault's stick included; with none, a place is
added. So Paper and vault on a single key
with a passphrase gives: words at Place 1, Vault 1's stick at Place 2,
the passphrase at Place 3. The form at each place stays the person's:
vault, paper, steel or other.

**No cap on places** (owner, 2026-10-14). `Shape::max_places` (today
the larger of the seed count and three) goes, and `set_places` keeps
only its lower bound of one: a wallet, or any one key of it, may be
kept at as many places as the person adds, a second place for one key
of a 2-of-3 included. One copy per place, with no upper bound.

**Nothing narrows the plan.** The person can still choose one place and
no passphrase, or a passphrase beside its seed, and sees the lines; and
public files on any stick, with no line.

## 11. Restore

Restore asks first about an existing vault, exactly as Make a new wallet does (§10.2, F351): "Use a vault you already have on a stick?", always asked, with the same rule, warning and actions. Its steps are then Kind, Seeds, Check, Done; a yes with nothing loaded brings in that one stick and unlocks its vault, under the flow's own title, so a seed
in it can fill a row. The seeds go into memory. Back up's plan, which says
which seed goes into which vault and adds any new vault, comes after, as it
does for Make a new wallet. A restored key signs at once (F6); the flow is
offered and nothing waits for it.

## 12. Strings

In `core/faraday-strings/src/en/`, prefix `backup_flow_`. `{m}` is
the medium (`app.medium`), as `write_out_*` take it; a stick's name is
`{stick}`. The strings are the ones in that file under the prefix; none
is kept here.

The plan's lines of §10.3 are the plan's own strings: `plan_all_at_one_place`
"Every secret of this wallet is at {}. Separate places are strongly
recommended.", `plan_passphrase_apart` "A passphrase kept at another
place than the seed is recommended.", `plan_add_passphrase` "Add a
passphrase", and `item_templates_starter` "Print {} from Faraday
Starter: Blank templates, {} words, {}" for the Templates item.

**Unlock {vault}** and Make a new vault's strings are reused.

## 13. Tests

User-facing behaviour, through `Action`s and the test kit's sticks, in
a new `faraday-core/tests/all/backup_flow.rs`; the wallet's in
`tests/all/backup_checklist.rs` and `tests/all/backup_first.rs`.

- **The order.** A GPG and Secure Boot Make starts on **Where it
  will be kept**; Make the key is not offered before its sticks are
  read and its vaults open; with a vault open, step 2 locks first.
- **Step 2.** An empty stick is bound to the plan's new vault with no
  question and offered no copy; a stick holding `vault.kdbx` and
  `vault-2.kdbx` at a place the plan gives an existing vault asks which,
  copies in only that one, and step 6 leaves the other byte for byte; one
  `vault.kdbx` alone at an existing place is taken with no question; at
  a place given a new vault, **A new vault beside them** is chosen; a
  stick bound to Place 1 inserted for Place 2 is refused; a second
  empty stick of the same label and serial needs the hold; a non-FAT,
  read-only, full or boot partition's stick says why and binds nothing.
- **A second process.** Tests that model a session that never saw the
  stick start from `Shell::power_off` (boxes and summaries empty, the
  disks kept); `plug_known` is for a story where the session opened the
  file. A stick read with no vault opened never offers a vault's id.
- **Steps 3 and 4.** New vaults are made with their own passphrases; the
  key is in every vault the plan keeps it in after one **Make the key**;
  **I do not have its passphrase** offers a new vault beside it.
- **Two writes end it.** Example A completes: both sticks hold the same
  sealed bytes; the key's page reads "Written to every place".
- **The second copy.** The first stick put back for Place 2 is refused,
  nothing written; a stick unlike the one read for Place 2 is refused,
  "Not the stick read for …"; nothing is written before the hold.
- **Never the stick visit.** At every step of examples A to D, sticks
  inserted and pulled, the screen is never `Screen::Visit`, and no Lock
  or Write out sheet comes up.
- **A lock resumes at the right step.** An idle lock on Where, on
  Vaults, on Make with the key made, and the kept state read back after
  the first stick of step 6, each reopen on the right card; the last on
  the next stick not written.
- **What waits.** A key made in the flow: GPG's Sign a file
  and Renew, Secure Boot's Enrolment files read **Back up first**, and its
  Sign opens the flow, until every place is written, then work after the unlock;
  the same keys unlocked from a stick work at once.
- **Every form.** Example C writes three sticks, `main-2.kdbx` untouched;
  example D asks for two sticks only, checks Key 3's copy by typed
  words, and writes Vault 1, Vault 2 and the stick of public files;
  example E draws no stick step and no lock.
- **Owner's answers.** A vault kept at four places asks for four sticks,
  the third and fourth with **Hold: this is another stick**; a 2-of-3
  with a second place for Key 1's vault writes that copy too; the plan
  accepts a fifth place on a single key. The 2-of-3 `wsh` of §10.2
  writes `savings-wallet.json`, three `xpub-{fp}.txt`, three
  `xpub-{fp}-bsms.txt` and `savings-backup.pdf` to the stick of public
  files, and no vault copy goes on it. A map with public files on a
  vault's stick writes them there, with no warning line. The Templates item writes no file
  and is done by its press. A power-off after Place 1's write, then an
  unlock from Place 1's stick: the key signs at once and no flow is
  offered.
- **Places.** A GPG or Secure Boot plan cannot go below two
  places; a wallet plan of one place is accepted, with the warning
  "Every secret of this wallet is at Place 1" under its check lines in
  the map panel and on the done card; a two-place single key with seed
  and passphrase at Place 1 shows it, and with them apart does not; a
  single key with no passphrase shows the passphrase line, whose **Add a
  passphrase** opens Create on Keys with the passphrase fields open;
  Paper and vault with a passphrase puts the passphrase at a third
  place by default; none of the lines blocks Continue or the checklist.
- **The checklist writes inside the flow.** In example B the plan's
  last item is **Write to sticks**; each stick's row, each file and the
  Public files item tick only when their stick's write is checked; after
  Done nothing is For the stick; a stick visit while the flow is left
  lists its files **In the backup**, not tickable; a plan with seed files
  and Sparrow writes the software's files on a stick of their own.
- **Changing the plan** (§4.8). After the key is made: adding a place
  with a new vault on an empty stick asks for no lock before step 6, and
  the stick is checked there; adding a copy of a vault in the plan adds
  one stick to step 6. Removing a place before its
  write drops a new vault holding only this flow's keys; removing one
  after its write keeps it on the map until **I destroyed this copy**.
  A GPG or Secure Boot plan cannot drop below two places.
- **Events.** A stick pulled while writing counts nothing; with no flow
  in the kept state (a power-off) no flow is offered.

## 14. Decided

The owner's answers (2026-10-14).

1. **Places by kind**: two or more for GPG and Secure Boot keys,
   with no single-copy hold; one or more for a wallet, with §10.3's
   warning.
2. **A power-off between writes**: no mark in the vault and no refresh.
   The flow's state is in `/run/faraday` only and is gone at power-off;
   a key in a vault unlocked from a stick signs at once. A power-off
   between writes leaves the copies already written: the person chose
   the places, and can write the rest or stop there.
3. **A copy of the same vault not seen this session, and different**:
   replaced after a hold when its SHA-256 proves it is a copy the session
   has seen. Otherwise, under the vault's name, it is the question
   **Overwrite** or **Save beside** (F203, the owner's call, 2026-11-04):
   an encrypted id cannot prove two files are one vault, so the question
   says overwriting destroys the file even if it is another vault. Under
   another name it stays; the person removes it.
4. **Writes made on the stick visit page** do not count toward the flow.
5. **Places and copies have no cap**: any number of places, a vault or
   any one key kept at as many as the person adds, one copy per place.
   The only lower bound is two places for a key that cannot be made
   again from seed words.
6. **Account keys** are among the public files (§10.2). **The blank
   template** is printed from Faraday Starter (`docs/STARTER.md` §3.8);
   no template is written to a stick. Public files may share a stick
   with a vault copy, as the person chooses, with no warning. The
   backup's Learn page says, as a fact, that a stick of public files is
   read on an online computer with whatever else it holds: recommended,
   as the one place the person learns what that choice means, since no
   working screen explains it.
7. **A key kept only on paper** when a vault is filled again after the
   lock (§15.8): it is typed back in from its copy, **Add the key from
   its copy**. (The choice that stood here belonged to the extra round
   for an existing vault, which is not built.)
8. **A stick holding vaults, at a place the plan gives a new vault**:
   **A new vault beside them** first and chosen.

## 15. The plan by place (F35)

(owner, 2026-10-15.) Back up's plan for a Bitcoin wallet is asked place
by place. The questions "The seeds go" and "The wallet description goes",
which asked where each kind of thing goes, are gone. The person says how
many places there are, then fills one card per place with what that
place keeps, then decides the wallet description and where it goes,
then sees the whole map and approves it. The other kinds' plan (§2) is
already by place and does not change. Restore's vault brought in before the seeds (§11), like Make a new wallet's
(§10.2), does not change: it is the vault the place cards offer.

### 15.1 The cards

In this order, one card at a time (FLOW-CONTAINER; NEW-WALLET §14):

1. *(Replaced by §17.21 item 1: no Start from; the presets only build
   plans.)* **Start from**: removed.
2. *(Replaced by §17: the board.)* **Places**: removed.
3. *(Replaced by §17: the board.)* **Place 1**, **Place 2** …: removed. The place's line of fact is `plan::alone`, as §17.1 draws it.
4. *(Replaced by §17.19: shares are added by one button and Faraday
   picks the keys left off.)* **The wallet description**: removed. The shares table, with its slider,
   is drawn on the checklist's Shares card (`shares_card`).
5. *(Replaced by §17: the board.)* **Where the description goes**: removed. In {vault} with shares keeps the shares there (§15.6);
   the old `At::Files` stick stays read-only (§17.3).
6. **Software**: as today (the software and the form), asked when the
   description goes into watch-only software or as a file at any place.
7. **The plan**: the map, every spot, with the check lines and §10.3's
   lines under it (`map_rows` and `glance::check_lines`, as the map panel
   draws them), then **Make the checklist**. This card is the approval:
   the checklist is made only from here. On `wide` the map panel beside
   the cards stays.

The holds that stand in place of the way on (a vault's stick at no
place, a key made here kept nowhere, NEW-WALLET §14.2 and §14.4) are
drawn on The plan card, where Make the checklist would be.

### 15.2 The model

- **The map is the plan from the first answer.** The presets and
  `Answers::defaults` still give their answers; the first answer on any
  card from Places on makes `plan::map(shape, answers)` the plan
  (`Answers::set_map`), and every answer after it is a map edit
  (`plan::edited`, `with_added`, `without`). The rule fields (`seeds`,
  `wallet`, `vaults`, `sticks`, `pass`) are read only for a preset and
  for a plan saved before this change. `split` and `omit` stay: they
  decide the shares.
- **Places count.** Raising the count adds an empty place; lowering it
  removes the last place and what it held (`Edit::RemovePlace` with no
  destination). A seed left kept nowhere holds The plan card, as today.
- **Files at a place.** A file is kept at a place, on a stick there:
  seed *i*'s file copies (`What::Written` on the File medium) may be held
  by `At::Place(p)` (tag Secret), and two
  new things, `What::WalletFile` (the description's public files) and
  `What::ShareFile(j)` (share *j* as files), are held by a place (tag
  Public). `At::Files` stays for a plan saved before this change and for
  the stick of public files that goes to the online computer
  (§10.2), which the software's files use.
- **Shares in a vault.** `At::Vault(v)` may hold `What::Share(j)` (tag
  Sealed) as it holds `What::Wallet`.
- **The check** (`check`, `alone`, `all_at_one_place`, `lost_why`,
  `kept_nowhere`) counts a seed file at a place as that seed at that
  place, and a file or a share in a vault as that part of the
  description, read as the vault is. `seed_on_stick` counts a seed file
  at a place, so F6's hold lasts until that place's stick is written.
- **The plan's text.** `spot` lines write the new things (`what_code`,
  `what_read`); a plan saved before this change, with no `spot` lines,
  reads as it did and is shown on the cards as its map.
- **The checklist** comes from the map as today. A place that keeps any
  file has **the stick of files for {place}**, written at step 6 in its
  place's turn (§4.6), named "Files ({place})"; its files are the seed
  files and the public files that place keeps. A stick of files at a
  place may hold both; nothing warns (§10.2's rule for public files).
  A seed's words, SeedQR or passphrase file, or a codex32 string's
  file, put on a stick at a place asks **Save without encryption?**'s
  hold at the drop, once for that file (F129): **Cancel** leaves the
  plan as it was before the drop, and a file held for asks nothing at
  **Lock and write**.

### 15.3 Strings

New, in `core/faraday-strings/src/en/`: the place card's rows
("Seed words by hand", "SeedQR by hand", "Seed as a file, unprotected",
"Passphrase"), the sheet's title "{} · {}", "{} with its passphrase",
"Also at {}", the description card's title "The wallet description" and
rows "Whole", "In shares"; "Where the description goes", "On paper", "As
a file", "In {}", "Shares here", "Not a place", "Into watch-only
software"; "The plan"; "Files ({})". Strings left unused ("The seeds go",
the old seed and description rows, "Each place keeps") are removed.

### 15.4 Tests

`faraday-core/tests/all/backup_plan.rs` (the wallet's plan, through the
app's actions as a person presses them):

- A 2-of-3 with its three keys made here, three places: three place
  cards. At Place 1, ticking Vault 1 opens its sheet; ticking the first
  and second seeds and Done puts both in Vault 1, its stick at Place 1.
  At Place 2, Vault 2 with the third seed. The map holds exactly that.
- At Place 3, Seed words by hand with the first seed: the map's Place 3
  holds its words; the line under the card says what finding Place 3
  alone gives.
- Done with no seed ticked leaves the row unticked and the map
  unchanged.
- Vault 1 ticked at Place 1 and Place 3: one vault, two sticks; its
  sheet at Place 3 reads "Also at Place 1", and a seed ticked there is
  in the vault at both.
- A seed with a passphrase: its row is dimmed in Place 1's Passphrase
  sheet while Place 1 keeps its words.
- In shares with one key left off: Where the description goes offers
  Shares here; Share 1 on paper at Place 1 is on the map there.
- Seed as a file at Place 2: the write step has the stick of files for
  Place 2, and the seed is held (F6) until it is written.
- Lowering the places from three to two removes Place 3 and what it
  held; a seed kept only there holds The plan card.
- Make the checklist is only on The plan card; the checklist matches
  the map.
- Each preset still fills the place cards (Paper and vault on a single
  key: words at Place 1, Vault 1's stick at Place 2).
- A plan text saved before this change (no `spot` lines) loads and shows
  on the place cards as its map.

The tests that pressed the old questions are changed to press the place
cards, keeping what each checked; none is deleted.

### 15.5 Docs

`docs/WALLETS.md` §5 (the questions), `docs/history/NEW-WALLET.md` §5.2 (marked
"Changed by BACKUP-FLOW §17", now §15), `docs/DESIGN.md` §4.2's "Used for".
Learn's Backups page (since removed) is not covered here.

### 15.6 A share in a vault

(owner, 2026-10-15: "people should be able to store things in vaults or
not in vaults; up to them".) **In {vault}** with shares keeps the shares
ticked at that place in that vault, as §15.1 item 5 says; nothing turns
it into the whole description.

- **The record.** A new vault record, type 13, **Wallet share**
  (`docs/VAULT.md` §7): 1 the share, as the share's `.txt` file holds it
  (`backup::split_share`), required; 2 the wallet's name, as type 3's
  field 2; 3 which share, `u8`, from 1; 4 how many shares, `u8`; 5 the
  wallet, as type 11's field 1 holds it. Several per slot, one per share
  and wallet; a share is matched by field 5 and field 3, never by name. `faraday-vault` reads and writes it;
  `tools/vault/open.py` names it and its fields. A build before this one
  refuses a slot holding it (§7: an unknown type refuses the slot);
  VAULT.md says so, as F32 did for type 7's new fields.
- **Saving.** The checklist's vault item (**Save into {vault}**) saves
  each share the map puts in that vault as a type 13 record, beside the
  seeds and the whole description, and is done only when the open vault
  holds every one, each with its text: a share of another split is
  another text. Saved twice, a share is kept once (same
  wallet, same share number).
- **Reading.** The open vault's contents list a share as "{wallet} ·
  Share 2 of 3". Restore's shares (`restore_pool`, kept by what it is worked out from) take the
  shares in every open vault beside the ones in the Inbox, so shares
  from vaults and from sticks or paper merge as today
  (`restore::merge`).
- **The checks** already count a share in a vault (§15.2).

**Tests.** `faraday-vault`: a slot with two type 13 records seals and
opens with every field; a type 13 record without field 1 refuses the
slot. `faraday-core/tests/all/backup_flow_wallet.rs` (or the vault item's
own test file): a 2-of-3 with In shares and Share 2 in Vault 1 at Place
1: Save into Vault 1 puts that share there, the item is done only then,
and the sealed vault holds it after the lock. Restore with that vault
open and Share 1 in the Inbox rebuilds the wallet.

### 15.7 The cards in the guided flow

(owner, 2026-10-15.) The flow's plan card is the same place cards, drawn
by the same code (`plan/cards.rs`), on the flow's own copy of the plan.
Since F2b the place cards are the board (§17, §17.12 item 1), drawn by
`board/screen.rs` on the flow's plan; the keys left off each share are
the board list's stepper.

- **Keys left off each share** is drawn in the flow too, with its table
  and audit lines, from the flow's shape: `split_plan(n, m, omit)` and
  the keys named by fingerprint. It sets the flow's own `omit`. The
  shares' files are made at the write step, as today.
- **Place names** are typed on the Places card while a vault of the flow
  is open (before the lock), and kept in the plan record each vault
  holds (VAULT §7 type 11 field 3). After the lock no vault is open:
  the name fields are not drawn and places read "Place n". A name is
  never kept in the flow's state.
- **Which vaults keep a copy of the plan** (owner, 2026-11-17; F283).
  Every vault of the plan keeps a copy of the plan unless the person
  leaves it out with its checkbox on the board's list; the plan records
  only the vaults left out, one optional `unkept` line of its answers
  (VAULT §7), and a build that does not know it reads the plan as none.
  **Lock and write** writes the keys into every vault and the plan only
  into those that keep it; a plan a left-out vault kept for the wallet
  is taken out of it. Any vault may be left out, all of them included:
  the plan then lasts until power-off, Back up starts again from the
  standard way, Restore does not read it, and Backups and the wallet
  card read "Backed up · no plan kept" for a wallet an open or known
  vault holds. The checklist's vault item reads "Backup plan: not kept
  here" for a vault left out.
- **A plan that does not fit** (VAULT §7's ceiling). Every vault that is
  to keep the plan takes its record, or no vault is changed: no record is
  replaced or taken out, the board's note edits are kept, and the toast
  names that vault and says why it does not take it. A vault whose plan
  for the wallet is for the other key order and does not read in this one
  (one that splits into shares) refuses the same way, and is named.
  **Lock and write** then goes no further, with the answers as they were
  and nothing written to a stick. The question counts, with the record,
  the longest seal count line (VAULT §11) of each other vault of that
  save and of each vault left out, whatever it holds, and of each other
  vault, open or known from when it was, that keeps or holds the wallet
  and is open or has a seal count seen. What a vault keeps and holds is
  read from its summary, written anew at its unlock, at each press on a
  vault, after the checklist or Lock and write saves a plan, after a
  checklist vault item is saved and as the session seals. A read-only
  vault's own record is asked for no seal count line: it is closed as it
  is; the other vaults' records still count it. A save before the lock
  (**Make the checklist**) reaches only the vault that keeps the wallet's
  plan, or the current one, and the vaults the flow already has open as its
  own: the rule holds of those. The round for an added vault asks the same of each
  open vault of the plan, of its record as the round rewrites it, before
  anything is copied: where one does not take it, the round stops, names
  it and copies nothing. A vault left out loses its plan only at a save
  that reaches another vault that keeps the plan, or at one whose answers
  keep it in no vault; until then it keeps the plan it had. A vault the
  flow has open as its own that the board takes off the plan counts as
  left out.
- **One way on.** In the flow, a card's Continue opens the next card,
  and The plan card's is the flow's Continue; nothing else draws one.

### 15.8 Changes after the lock

(owner, 2026-10-15.) After **Lock and write** no wallet and no key is
loaded, so the plan changes there only in **what goes into a vault and
where a vault's sticks are kept.** That is a seed, its passphrase, the
description, a share or a codex32 string in a vault; a vault's stick added to or taken
from a place; a place added, or the last place taken away while it
keeps only vaults' sticks (a place before another is not taken away:
the later places would be renumbered, sticks already named by place
among them). Each such change sends the vaults it touches back to be
filled, sealed and written (§10.2), in a round of the flow
(`made_plan_changed`, the flow's `adding`):

- A vault whose contents changed (`sealed_marks` differ from what it
  was sealed with) loses its sealing, and its sticks already written
  count as not written. A vault the plan adds is made in the round,
  with Make a new vault's form.
- The flow goes back to its Vaults card. The person unlocks that vault
  and, of the vaults that hold the keys, those holding the seeds it
  takes (`flow_needed_vaults`). **Copy the key** ("The new vault takes
  the key from one that holds it") puts into it each seed, passphrase,
  the description, each share and each codex32 string the plan now
  gives it, and takes out what the plan no longer does; every vault of
  the round takes its
  part, or none does. A seed no open vault holds (kept only on paper,
  wiped at the lock) is named, "{seed} is kept only on paper", with
  **Add the key from its copy** to type it back in. A codex32 string a
  vault takes that this power-on does not hold is named, "Share D of
  name is not here", with **Type share D from its copy**: the codex32
  form of Add a key takes that string, checked against the share the
  plan keeps there, and the copy goes on (`docs/CODEX32.md` §9.5).
- A vault's file counts as sealed for the backup only where it holds
  everything the plan puts in the vault, read from its records as they
  were sealed (`vaults::SealedCopy`, the flow's `sealings.rs`). One
  sealed without something, a key deleted from the vault after Lock and
  write, is written to no stick, its sticks count as not written, so no
  held key is released, and the flow goes back to its Vaults card, which
  says "Vault 1 was locked without this: Seed b2e35a7d. Unlock it, put
  that back in and lock it again": the round's **Copy the key** puts it
  back, and a vault filled by hand and locked again counts the same.
- Then the flow goes on to its lock and writes those vaults' sticks
  again. The holds move to the flow before that lock too (§10.2), so a
  vault added with an old mark says the backup is done where its key is
  loaded. A lock during the round resumes on its Vaults card (§9).
- The public files go to the stick the changed plan names for them, and
  what each stick is owed is worked out of that plan again: a stick given
  other files than it had is written again.
- The checklist's items done by their files (the sheets or shares, the
  public files, the seeds' files) at Lock and write are kept with the
  person's marks. Not what was checked or skipped of a seed's codex32 strings, which stands
  for the strings of the key it was typed beside and goes with it
  (`docs/CODEX32.md` §9.4): they are typed again, as on `main`. Nor is
  any vault, as on `main` (`backup_vault_fits`): its item is done by what
  it holds and never by a mark. One locked by itself before the lock
  counts by what it was last seen to hold, but where the plan puts a
  string, a share or a passphrase alone there it is done only while it
  is open.
- The plan such a change is read against is the one the flow keeps
  across the lock: the shape Lock and write handed over (each seed with
  whether it is here, has a passphrase, is kept as shares, and is
  Electrum's, `faraday-backup-flow`'s `SeedKept`) and its answers, so an
  Electrum seed's copy stays its words on paper (`docs/KEY-FORMS.md`
  §8.4). Beside them it keeps each seed's fingerprint without its
  passphrase and, of each vault of the plan, its identifier, what it held
  before the backup first saved into it and the keys another wallet's
  record in it names: all read before the lock wipes them. Lock and write
  is refused while a vault of the plan is not open ("Unlock every vault
  first") or lacks something the plan puts in it (§10.2). The flow keeps
  a digest of each share of the description a vault keeps, and nothing
  of its text: a plan that splits it another way after the lock drops
  them, and a vault that takes such a share is not sealed for the backup
  until the copy tells them again. The change is made on the flow's plan
  card, or on Back up's board where the wallet is loaded again
  (`faraday-backup-flow`'s `wallet_edit.rs`, with the refusals below).
  Back up shows the plan the flow keeps and no other: it is told it when
  begun on the wallet and at each change (`Out::PlanNow`), sends its own
  changes there (`Own::Plan`), and shows one once the flow has taken it.
  With the wallet's keys in another order the plan's seeds are numbered
  otherwise, and Back up's board refuses every change. **Copy the key** is built for a
  GPG key's and Secure Boot keys' round (their record is copied from any
  open vault of the plan that holds it into the open ones that do not,
  every one or none: `vaults::PutEvery` with `EveryKey::From`; with it in
  each already the flow goes on to its lock) and for a wallet's
  (`vaults::WalletCopy`: seeds, the description and the plan, shares,
  passphrases kept alone and codex32 strings, `round_copy.rs`). Where it
  stops for what no open vault holds, the card names it with **Add the
  key from its copy** or **Type share D from its copy**, each of which
  opens Add a key; the string is taken alone where its key is loaded
  (`docs/CODEX32.md` §9.5), and otherwise comes with the key its set
  makes. The description comes from an open vault, a wallet file in Files
  or the wallet loaded, and the plan from an open vault or, where none has
  it any more, from what the flow keeps.
- What the plan took out of a vault goes from it only where the copy
  sees it held elsewhere: in another open vault, with a key loaded, in
  what the copy puts into another vault, or, for a passphrase, on the
  paper it was typed back from before the lock: that paper's item was done
  when the checklist last listed it, and nothing but the removal of its
  key happened since (one the plan moves while its key is here stays
  done). One not done, never listed, or moved by the plan
  once its key was gone is no place. A key loaded out of that same vault,
  as an unlock from Files loads it, still counts as held (**open**: it is
  no place that lasts). `main` asks none of this and takes the thing out:
  the difference is on purpose. A seed's words and its
  passphrase may be held in two places. So a passphrase moved to another
  vault, or taken off a vault while it is on paper too, leaves its seed's
  vault with the words alone. What nothing else is seen to hold stops the
  copy, which names it and the vault and changes nothing: "Passphrase of
  b2e35a7d stays in Home: nothing else here holds it"; the vault that has
  it is unlocked, or the key added from its copy. The Vaults card asks for
  that vault where the plan has one. What the vault held before the backup,
  and what the person moved into it since from another vault, is never
  taken out. A codex32 string is never replaced: a vault that
  holds another under the name of the plan's stops the copy, which names
  both the string and the vault (`docs/CODEX32.md` §9.5). All of this is
  looked for before anything is asked to be typed.
- A vault that is to keep the plan while no open vault has it, and no
  description is here to write it from, stops the copy with that: the
  vault that has the plan is unlocked, the wallet loaded, or the plan
  taken off that vault.
- A vault locked with something the plan took out of it since is no copy
  of the plan's vault, whoever locked it: the card says what it was locked
  with, and it is filled again. What a vault was sealed with is worked out
  from the plan at each seal, so a change back is a change too; and one
  that **Copy the key** filled counts as sealed only once a lock sealed it.
- What the copy of a wallet does (`faraday-vaults` `wallet_copy.rs`): a
  passphrase seed kept apart, loaded here with its passphrase and held by
  no vault, has its words alone saved to the vault added. A vault that
  keeps the wallet's plan for the other key order has it replaced by the
  holder's record in whole (extras and notes kept), whether or not a
  wallet is loaded; one the plan leaves out of keeping it ends with no
  plan of the wallet, in either order; the copy is refused only where that record holds
  shares the holder's description does not read. That refusal and an
  added vault still locked are looked for over every vault added before
  any vault asks for a codex32 share or typed words, so nothing is asked
  and nothing written. The refusal's words say what is so (the vault keeps
  the plan in another order or with damaged or missing answers) and offer
  copying into another vault, never telling the person to load the wallet,
  which the round after the lock cannot do.

A vault already on a stick and not set up before the keys is never
brought in here (§4.8, §17.21 item 5).

**Files and paper stay as they were made.** After the lock, a change to
words or a SeedQR by hand, a passphrase on paper, a seed's file, the
sheet or a share on paper, the description's or a share's files, the
software or the form, or Whole / In shares and the keys left off each
share while any of the description is on paper or in a file, is refused
with "Files and paper stay as made after the lock; finish the writes,
then Back up again to change them", by every route: the flow's cards,
Back up's cards, presets and the board, with a vault open or
not. To change them the person finishes this backup's writes and runs
**Back up** again on the wallet, a backup of its own (owner,
2026-10-15). While a backup of the wallet is past its lock and not done,
Back up's checklist and its Lock and write never replace that backup's
plan: **Make the checklist** and **Lock and write** are refused with "This
backup is past its lock; finish the writes, then Back up again", and
nothing is saved into an open vault. Back up begun on the wallet then is told so by the wallet's flow,
with what its checklist had marked done at Lock and write, which stays
done (built: Back up's `Out::Begun`, the flow's `Out::MarksKept`, Back
up's `Own::MarksKept`).

**Taking something out of a vault** is allowed only for what this backup
itself put into that vault. Refused, with the plan left as it was:

- taking out what the vault held before this backup opened it ("Vault
  {n} held this before; take it out from the vault's contents");
- taking a key, or its passphrase, out of a vault that holds any record
  of another wallet ("Another wallet in Vault {n} uses this key; take it
  out from the vault's contents"): a hidden wallet on the same words with
  a passphrase kept apart cannot be told from the records;
- taking a seed, or its passphrase, off the last place of the plan that
  keeps it, whether or not its key is still held ("This is the last place
  that keeps this seed or passphrase; move it to another vault instead"),
  as Make the checklist refuses such a plan before the lock;
- any change while a stick is being written.

A key made here is released only when the sticks actually written hold
it: a vault sealed with it, or a stick of files whose written files
include its file. No wallet is loaded after the lock other than by
unlocking a vault.


## 16. Stick pills on every device

(owner, 2026-10-15.) The numbered stick pills that Faraday Demo and
the website demo draw across the top (`stick/pills.rs`, commit bbcfd1e)
are drawn on the PC stick and the Pi too, so a person who brings a stick
back can see it is the one the flow wants.

- **When.** On Faraday Demo and Practice, always, as today. On a
  device (`shell_sticks` false), only while a backup flow on screen uses
  sticks (`sticks_wanted()` is some): the boot stick's pill, then a pill
  per stick of the flow in the flow's slot order.
- **Numbering** (owner, 2026-10-15): the boot stick is Stick 1 and is
  still called **Boot stick**; the backup's sticks are numbered from 2,
  "Stick 2", "Stick 3" … ("Card" on the Pi, by `app.medium`, the boot
  card being Card 1). Everywhere: Faraday Demo, Practice, the device,
  the flow's lines and its "Mark it as" line, and the backup board
  (§17.4, F146). Where only numbers fit,
  the boot stick's pill reads "1". Faraday Demo's backup stick folders follow
  the numbers (`STICK-2` for Stick 2); `BOOTSTICK` stays. A Faraday Demo
  install with a `STICK-1` folder from before renumbers its folders once
  at start, each `STICK-n` to `STICK-(n+1)`, highest first.
- **No press on a device.** A real stick is put in by hand: the pills
  carry no action there. On Faraday Demo and the website's demo a press still plugs or
  pulls, as today.
- **States.** Out: dim, as today. Wanted now: the flow's `now`, edged in
  its colour, as today's `asked`. In: lit, and on a device only when the
  stick in is recognised as that slot's: it reads as its `Bound` (label,
  serial, listing, the vault files' SHA-256, §4.6's check). A stick in
  that matches no slot lights no pill.
- **The boot stick in a place.** A slot the boot stick holds is Stick 1
  (Boot stick); the other slots are numbered from 2 in slot order,
  skipping it. The boot stick gets no "Mark it as" line.
- **One stick wanted.** Which stick is wanted now is decided once, and
  the edged pill, the card's Insert line and the flow use that one.
- **Mark it.** When a stick is first bound to its slot (§4.2, and a stick
  first checked at step 6, §4.6), its card says "Mark it as Stick {n}"
  ("Mark it as Card {n}" on the Pi), the number of its pill, under the
  stick's row, until it is pulled.
- **A stick from elsewhere.** A stick in that is not the one wanted and
  matches another slot reads "This is Stick {m}", and one not yet settled
that reads as another slot's stick (a blank stick read alike) reads
"This reads as Stick {m}" above the hold; one that matches none,
  "Not one of this backup's sticks". §4.6's own refusal stays as it is.
- **Size.** The pills grow: height 28, text 13, the dot radius 4, and the
  padding to match; on the Pi's small panel (`small`) height 24 and text
  12. Where the row does not fit, the short form ("Stick 2"), then the
  number alone ("1"), before wrapping to a second row.

**Strings** (`faraday-strings`, `backup_flow_` prefix): "Mark it as {}
{}", "This is {} {}", "Not one of this backup's sticks".

**Tests** (`tests/all/stick_pills.rs`): on a device shell no pills without a
flow, the boot pill and a pill per slot with one; no action on a device;
a bound stick lights its own pill only; a stick matching no slot lights
none and reads its line; the mark line shows after binding and goes on
pull; at 480x640 a five-stick flow fits on one row in numbers alone;
the first backup stick is Stick 2 on every shell.
Render the flow's Bring in the sticks at 480x640 and 1280x800 with the
pills.


## 17. The backup board (F37)

(owner, 2026-10-15.) The plan's place cards and Where the description
goes (§15.1 items 2, 3 and 5) were a set of tick lists the owner found
confusing. They become one board: a card for each place, each card
divided into where a thing can be at that place (on a stick, inside a
vault on a stick, on paper), and beside the cards a list of everything
the backup can keep. The person drags a thing from the list into a
place, or from one place to another. The plan underneath is the map of
§15.2, unchanged in kind: each drop is a map edit (`plan::Edit`). The board is
the one editor of the plan's map: the wallet's chart edits nothing itself,
and each of its key, place, line and mark sheets, and a SeedQR drawn in
part, has one **Change in the plan** row that opens the board with that
place or thing selected. A place that holds something asks on its ×,
listing what it holds, and goes on **Take off**. A SeedQR drawn in part
has its toggle on the paper chip: it reads on, and pressing it destroys
the grid, the plan's map as it was. After a save, a plan already made
opens only the item for what was added.

Scope: Faraday Demo and the PC stick, at any window width (§17.12
item 3 for a narrow window). The Pi is not considered here.

### 17.1 The board

The plan card's body, from Places to Where the description goes, is
replaced by the board, and so is The wallet description's Whole or In
shares (item 4): the shares are in the board's list. Start from (§15.1
item 1), Software's choice of software (item 6) and The plan with Make
the checklist (item 7) stay as cards.

**The places.** A row of place cards, wrapping to more rows when they
do not fit. Each card is a rounded rectangle (DESIGN §4.17) with the
place's name at the top (typed while a vault is open, as §15.7 says;
"Place n" otherwise), an × at its top right that removes it (with what
it holds, `Edit::RemovePlace` with no destination), and under the name
its zones, top to bottom:

- **Stick 2, Stick 3 …**: one zone per stick the place keeps, named by
  its pill's number (§17.4, F146; drawn as a
  box in the place box, with the vault box inside it: see §17.14). A stick
  zone has two parts: the vault on it, when one is ("Vault 1", and what
  the vault holds, §17.3), and its files. A stick with no vault is a
  stick of files. A place starts with no sticks; dropping a file or a
  vault on the card's **+ stick** row, or on the stick part of an
  empty card, makes one, and a press on **+ stick** adds an empty one
  (§17.16).
- **Paper**: what the place keeps on paper.
- Under the zones, the place's line of fact: what someone who finds this
  place alone gets (`plan::alone` for that place, as §15.1 words it).

After the last card, a **+** card adds an empty place. There is no
count to set first: the board starts with one empty place.

**The software place.** The list's **Watch-only software** entry is a
place too, kind software, at most one: its card is titled with the
software chosen (or "Watch-only software"), has stick zones like any
place, and in place of Paper a zone **Scanned in**: the description
shown as a QR code for the software to scan, nothing kept. It counts in
the checks as a place that keeps what it holds (the description, never
a seed).

**The list.** On the right of the board (in the right-hand column where
Back up's Map was: see §17.14),
the things the backup can keep,
grouped, each a chip (DESIGN §4.17):

- **Seeds**: one chip per seed of the wallet, named as today (its label
  or fingerprint). A seed whose key is not here (a cosigner's) is drawn
  dim, reads "Not here" and cannot be dragged.
- **Passphrases**: one chip per seed with a passphrase.
- **Wallet description**: **Whole**, and for a wallet whose
  description splits (`Shape::splits`, a multisig) the partial
  descriptions, **Share 1 … Share n**, always, with no Whole or In
  shares to choose first. Above the shares, **Keys left off each share**
  as a stepper (0 to `min(m−1, n−1)`, the slider of §15.1 item 4), and
  under each share chip the keys it carries, by fingerprint. A share is
  made from the wallet when it is shown or written (`backup::split_plan`,
  `split_share`); nothing is made before. Changing the keys left off
  changes what each share carries and leaves every placed share where it
  is; the checks follow at once. Whole and shares may both be placed;
  the checks count the description kept where the whole is, or where
  enough shares are to rebuild it, as `check` does today.
- **Vaults**: one chip per vault of the plan, and **+ vault**, which
  adds one (the vault rows of §10.2: a vault the plan makes), drawn
  disabled, and taking no press, once the plan's last vault is the
  128th (removing a vault does not renumber the others). Under each
  vault a **Keeps a copy of the plan** checkbox (Material 3's Checkbox),
  ticked unless the person leaves the vault out; it changes only while
  the board is open for changes (§17.6) (F283, §15.7).
- **Watch-only software**, while the board has no software place.
- Under Seeds, **a seed kept as codex32 strings** (a key whose secret is
  a codex32 set) is a group of its own, one chip per string by its share
  index (§17.23).

A chip in the list never runs out: dragging it places a copy. Each list
chip shows how many places keep it ("2 places"), and nothing when none
does.

### 17.2 Moving things

- **Drag** a chip from the list onto a zone: the thing is kept there
  (`Edit::Add`). From one zone to another: moved (`Edit::Move`). From a
  zone back onto the list, or by the × on a placed chip: taken off
  (`Edit::Drop`). A vault chip dragged onto a place card puts the
  vault's stick there: on the card's first stick with no vault, or on a
  new stick when every stick there carries one.
- **Tap to place**, for a trackpad, a touchscreen or anyone who does not
  drag: a press on a list chip selects it (edged); the zones that take
  it are edged too; a press on one places it; a press anywhere else, or
  on the chip again, lets it go. The same for a placed chip: selected,
  then a press on another zone moves it.
- While a chip is dragged it follows the pointer, and the zone under it
  that takes it is edged; a zone that does not take it (§17.3) is not.
  A press that moves past the slop (as scrolling's) is a drag; a press
  that does not is a tap.
- Each drop is one map edit, so the checks (§17.5) and every card's line
  of fact are current on the next frame.

### 17.3 What each zone keeps, and in what form

A thing placed in a zone is one chip there. A drop places the first form
of the zone's row below. While the board takes changes (Customize
backup, §17.6) a placed chip shows its forms as small toggles on the
chip itself ("◉ 9a6a2580 [✓ Words] [✓ SeedQR] ×"; the description's
Text, QR or File, whichever its zone allows): one tap turns a form on or
off, and the last form on stays on. The toggles stand under the name and
wrap at the chip's width, never past its box, each row a press target
tall. There is no forms popup (owner, 2026-10-19). On the read-only board the chip reads its forms as text
("9a6a2580 · Words · SeedQR"), with no toggles. Where a lock wrote the
description's text file in the picture's place (the key waited for its
backup), the board that takes changes says so on each of the
description's chips so marked, with a line reading "Written as: Text
file": under the toggles, which keep the chosen form, or under the name
on the software's chips, which have none. A chip already reading "Text
file" has no second line. Each form is its
own `What` on the map, so turning a form on or off is `Edit::Add` or
`Edit::Drop` of that `What`, and the plan's text, the checks and the
checklist read forms as they read everything else.

| Zone | A seed *i* | Its passphrase | The description, or share *j* |
|---|---|---|---|
| Paper | `Words(i)`, `SeedQr(i)` | `Passphrase(i)` | `Sheet`, or `Share(j)`, as today |
| Stick (files) | `Written` copies of seed *i* on the File medium (words `.txt`, SeedQR `.png`) | `PassphraseFile(i)` (`.txt`) | `WalletFile(form)`, `ShareFile(j, form)`: `form::TEXT` (`.txt`), `form::QR` (`.png`); and `SoftwareFile`, the chosen software's own file |
| Vault | `Seed(i)` | `SeedPassphrase(i)`, with its seed | `Wallet`, or `Share(j)` |
| Scanned in (software) | | | `Wallet` at `At::Software`, as today |

A codex32 string's forms per zone are §17.23's. A seed's forms are its
kind's, read in one place (the board's `forms_in`, which every drop,
move, toggle and Copy to… reads): an Electrum seed's are its words on
paper (`ew`) alone, with no toggle to choose, no form on a stick of files
or the stick of public files, and `Seed(i)` in a vault
(`docs/KEY-FORMS.md` §8.4).

- New `What`s: `SeedQrFile(i)` and `PassphraseFile(i)` (tag Secret),
  `SoftwareFile` (Public). `WalletFile` and `ShareFile(j)` gain the form
  they are (today the plan's global `form` answers decide it); a plan
  saved before this change reads its `WalletFile` as every form its
  `form` answers had on.
- **A vault keeps records only**: the seed as its key record, its
  passphrase stored with it, the description as its wallet record, a
  share as its share record (§15.6). No file goes into a vault. A
  passphrase dropped into a vault becomes `SeedPassphrase(i)` there when
  the vault holds its seed, and is kept alone, in a record of its own
  (§17.12 item 6), where it does not. The passphrase is in the vaults it was
  dropped into and in no other: a second vault that keeps the same seed
  is saved, and copied after the lock, with its words alone. An Electrum
  seed's extension is its passphrase here.
- **A vault at several places** is one vault: what it holds is drawn in
  its zone at every place that keeps its stick, with a link mark (DESIGN
  §4.17), and a drop into it at one place is in it at all of them.

### 17.4 Sticks in the model

- New `At::Stick(p, s)`: stick *s* (from 0) at place *p*. It holds any
  number of `VaultStick(v)` (`docs/STICK-SETUP.md` §6.3) and any of the
  stick forms of §17.3. Paper forms stay at `At::Place(p)`. The board
  draws a vault box for each vault on a stick, and a vault dropped on a
  stick, by drag, tap or the ⋮ menu, joins the vaults already there;
  dropped on a place, it still goes on the place's first stick with no
  vault, or a new one. The saved plan's `stick{p}.{s}` line already
  holds a list and is unchanged. The write step writes every vault on a
  stick, and its files, in one visit.
- A plan saved before this change reads as it did: at each place, each
  `VaultStick(v)` becomes a stick of its own, in vault order, and the
  place's files, when it has any, a stick of files after them (the "stick
  of files for {place}" of §15.2). The old `At::Files` stick stays
  read-only as §15.1 item 5 left it.
- **The checklist's write step** (§4.6) writes each stick in its place's
  turn: the vault on it, when one is, and its files, in one visit. The
  stick's binding (§4.6's label, serial, listing and the vault files'
  SHA-256) is taken after both are written, so the listing includes the
  files. Survey §4.6's binding before building: it must accept files
  beside a vault on one stick.
- The stick pills (§16) number every stick of every place, and the
  board, its ⋮ menu and its add sheets name each stick by its pill's
  number (F146): the number the backup flow gives its stick where the
  flow has one for every stick of the board, else from 2 in the order
  the flow asks for them (each place's vaults' sticks in vault order,
  then its sticks of files, place by place, then the software's stick
  of files), one numbering across every place. The board's empty sticks
  (§17.16) take the numbers after them. No stick on the board reads
  Stick 1, the boot stick's number.

### 17.5 Checks are warnings

Nothing is refused for being unwise. Every check of the plan (`check`,
`alone`, `all_at_one_place`, `lost_why`, `kept_nowhere`, and the rule
that a passphrase is not kept where its words are) is a line under the
board, current on every drop, and a placed chip that a check names
carries a warning mark (in `WARN`, as a held address is drawn). Examples:
"Seed B is kept nowhere", "Losing Home loses the wallet", "Home keeps
Seed A's words with its passphrase". One is held: a wallet of several keys whose
description is kept nowhere (no copy and not every share) does not offer Make the
checklist, and the plan's way on shows the board's line saying so.

**A drop that lets a place see the balance** (owner, 2026-10-19). When a
drop, or a tap-place, makes a place able to see the balance that could
not before (the place header's tag turns from "Cannot see balance" to
"Sees the balance"), a sheet asks: its title "<Place> can see the
wallet's balance", one line naming what completes the description
there ("Share 1 makes the whole description.",
"Shares 1 and 2 together make the whole description.", or "The whole
description is kept there."), and **Keep it** (the drop stands) and
**Take it off** (the drop undone). It is shown only on the drop that
changes the place from cannot-see to can-see, and only where the place
cannot spend (which has its own warning); never on a preset's own
placement. It is decided from the plan as it is after the drop; drawing
reads what the drop worked out. A seed kept beside a share is not
counted: Restore does not put the two together, so only whole shares
(or the whole description) make a place see the balance.

A seed kept as codex32 strings adds its own checks (§17.23).

**Make the checklist** is offered with any warning standing, except
a seed kept nowhere, which holds The plan card as today (§15.1): with
it the checklist would release the hold on a key that has no backup
(F31).

### 17.6 Presets

*Narrowed (owner, 2026-10-20): The standard way is the only preset,
with no Start from card; §17.21. What follows on Customize backup
stands.*

The one way a backup starts (owner, 2026-10-19; narrowed 2026-10-20,
§17.21):

1. **The standard way**. A single key: one place, Paper
   holding the seed's words and the whole description; for a key whose
   seed alone gives the wallet back and has no passphrase, the words
   alone (§19.6). An m-of-n
   multisig: n places, each Paper holding one seed's words and the
   whole description. No SeedQR (§17.21 item 12). No vaults, no sticks. A seed with a
   passphrase has the passphrase at a place of its own, as every preset
   puts it (§10.3).
2. **Paper only**, 3. **Paper and vault**, 4. **Paper, vault and
   watch-only software**: offered nowhere since §17.21. Paper only is
   now the same plan as The standard way; vaults are added with
   **+ new vault** and the software with **Add watch-only software**. A
   plan saved from one of them reopens as it was, customisable.

**A new plan opens on the board with The standard way placed**, on Back
up and on Create's Back up alike: the person makes no selection. There
is no Start from card (§17.21). A plan already saved opens as it was.

**Customize backup.** Until it is pressed the board shows the placement
as it will be kept, read-only: no × on places, sticks or chips, no
**+ place** or **+ stick**, no drag, and form toggles read as text. The
right-hand column, where the list is, shows two secondary buttons,
**Add watch-only software** and **Customize backup**, instead of the
list; in the narrow column they stand where **Add** does (§17.21 item
3). Continue goes on to The plan as usual. Pressing Customize backup
shows the list (Seeds, Passphrases, Wallet description and shares,
Vaults with **+ new vault**, Watch-only software) and makes the board
editable as §17.1 to §17.5 say. It stays so for that plan: the plan
keeps it (a `custom 1` line in the plan's text; a `preset k` line, no
longer written, is still read, §17.21 item 7), so a plan saved after
customising reopens customisable and one never customised reopens
read-only with the buttons. The plan, the checklist and the
checks under the board are the same in both states. A wallet flow's own
plan (vaults set up before the keys) opens on The standard way with the
setup's sticks placed, read-only until Customize backup like any new
plan (`docs/STICK-SETUP.md` §6.1): each stick goes to the place of its
first vault's key, or to a place added after the others when that vault
holds a copy; vault n holds key n, a vault past the last key holds a copy
of the key before it, and keys with no vault stay on paper alone; vaults
laid on one stick stay on it; a vault already on a stick keeps what it
holds and the key is added beside that. Continue is live with nothing
moved when §17.5's checks pass; where the placement puts two keys of a
multisig at one place, the board's check says so.

### 17.7 A vault's key and wallet, shown and saved

The vault's contents screen (`vault/screen.rs` `detail`) gains, so the
PNG and text forms need not be kept in a vault:

- On a key record: **Show SeedQR**, behind the same hold-to-reveal as
  its words, the code made from the record at that moment; and **Save to
  a stick**, a popup with Words (`.txt`) and SeedQR (`.png`), one or
  both, then the stick, as Files' save does. The popup says "Anyone who
  finds this stick has this seed", as a seed file on the board does.
- On a wallet record: **Show as QR**, the QR view the Wallets page uses
  (several codes for a long descriptor); and **Save to a stick**:
  Descriptor (`.txt`), QR (`.png`), and the software files Back up
  makes.

Nothing new is stored in the vault.

### 17.8 Strings

New, in `core/faraday-strings/src/en/`: "+ stick", "Stick {}",
"Paper", "Scanned in", "Watch-only software", "Seeds", "Passphrases",
"Wallet description", "Whole", "Share {}", "Vaults", "+ vault", "Not
here", "{} places" and "1 place", the form names ("Words", "SeedQR",
"Words file", "SeedQR file", "Passphrase file", "Text file", "QR
picture", "{} file" for the software's), the check lines of §17.5,
"Show SeedQR", "Save to a stick", "Anyone who finds this stick has this
seed". §15's strings the board no longer draws are removed.

### 17.9 Tests

`faraday-core/tests/all/backup_board.rs`, through the app's events as a
person makes them (a press, moves past the slop, a lift), on a 2-of-3
with three keys made here unless said:

- The board starts with one empty place and nothing kept; **+** adds a
  place; × removes it and what it kept.
- Dragging Seed A onto Place 1's Paper keeps its words there; its
  popup's SeedQR adds the SeedQR; the chip reads both forms; the map
  holds `Words(0)` and `SeedQr(0)` at Place 1.
- Tap to place gives the same map as the drag.
- Dragging Vault 1 onto Place 1 and onto Place 3 makes a stick at each;
  Seed A dropped into Vault 1 at Place 1 is drawn in Vault 1 at Place 3
  too, and the map holds it once, in the vault.
- A second vault dropped on Place 1 goes on a second stick there.
- Seed B's words `.txt` dropped on Place 1's Stick 2 beside Vault 1:
  the write step writes the vault and the file on that one stick, and
  the stick is recognised afterwards.
- A passphrase dropped on paper that keeps its words is kept, with the
  warning line and mark; Make the checklist is still offered.
- A seed kept nowhere holds The plan card.
- A cosigner's seed is dim and does not move.
- Shares: with no choice made, the list offers Share 1 to Share 3 of
  the 2-of-3; Share 1 on Home's Paper and Share 2 in Vault 1 are on the
  map there; changing the keys left off from 1 to 0 changes the keys
  each share chip lists and leaves both where they are; the checks say
  the description is kept when two shares together rebuild it.
- The software place: its card, the description Scanned in, and a
  stick there with the software's file; losing every other place, the
  checks count the description as kept.
- A plan text saved before this change loads, its vault sticks and its
  stick of files on sticks of their own, and the checklist it makes is
  the one it made before.
- Vault contents: Show SeedQR reveals only while held; Save to a stick
  writes the chosen files and says the seed line first; a wallet's Save
  writes its descriptor files.

The tests that pressed §15's place cards are changed to make the same
plans on the board, keeping what each checked; none is deleted.

### 17.10 Docs and design

- `docs/DESIGN.md` gains §4.17 **Board**: the place card, its zones,
  the chip (in the list, placed, selected, dragged, with a link mark,
  with a warning mark), the edged drop target. Sizes are tokens in
  `core/faraday-draw/src/tokens.rs` (CLAUDE.md).
- `docs/DECISIONS.md` F37. §15.1 items 2, 3 and 5 are marked "Replaced
  by §17 on `wide`".
- The board redraws on every pointer move while a chip is dragged: it
  draws through the drawing memo of `docs/SPEED.md` §3.3, and its drawing
  is timed by SPEED §7. The drawing memo is built first.

### 17.12 Further rules (owner, 2026-10-15)

1. **Both plan cards.** The board replaces the place cards in Back up
   and in the wallet's guided backup flow (§15.7), drawn by the same
   code (`plan/cards.rs`) on each one's own plan.
2. **Place names** are typed by a press on the card's name, while a
   vault is open, as §15.7 says; otherwise the name is not a field.
3. **A narrow window.** Where the cards and the list do not fit side by
   side (the `compact` layout of a narrow Faraday Demo window or a small
   screen), the place cards stack in one column that scrolls (the
   column's scroll and overlay scrollbar, as every page has), and the
   list is a sheet opened by **Add**, at the column's top. Placing is
   by tap only there: a press on a list chip in the sheet closes the
   sheet with the chip selected, and a press on a zone places it. A
   placed chip's forms open as on `wide`. §15's cards are not drawn on
   Faraday Demo or the PC stick any more.
4. **A passphrase in a vault on its own.** A new vault record, type 14
   **Passphrase** (`docs/VAULT.md` §7): the passphrase of the key whose
   fingerprint it names, without the key's words. A passphrase dropped
   into a vault that does not hold its seed is kept there as this
   record (new `What::PassphraseSealed(i)`, tag Sealed); a vault that
   holds its seed keeps it in the key record as today. Loading a key
   whose passphrase is in another open vault offers it, as a stored
   passphrase is offered today.
5. **Read back.** Every form the board can keep is read back by Restore
   (the Inbox and Restore by kind): a words file, a SeedQR picture, a
   passphrase file, the description's text and QR picture, a share's
   text and QR picture, the software's file. Tests: for each form, a
   wallet backed up with that form at one place is restored from that
   place's contents alone (with the passphrase and the other shares from
   where the plan put them).
6. **File names**, as Back up names files today: `{wallet}-descriptor.txt`
   and `.png`, `{wallet}-share-{j}.txt` and `.png`, the software's own
   name for its file; for a seed, `seed-{fingerprint}.txt`,
   `seedqr-{fingerprint}.png` and `passphrase-{fingerprint}.txt`. Each
   stick's files are one checklist item with the stick's write (§17.4);
   paper forms are the copy items they are today. A seed's file put on a
   stick asks **Save without encryption?**'s hold when it is placed,
   once for that file (§15.2, F129). A secret's file a plan keeps on a
   stick at a place and no drop held for (from a preset or a plan saved
   before: a seed's words, SeedQR or passphrase, a codex32 string) is
   asked at **Lock and write**, by the same sheet, one file at a time,
   before anything is made; its **Cancel** stops the lock and leaves the
   plan as it is.
7. **Vaults.** The same vault may have two sticks at one place: dropping
   it on a place that has it adds a stick. A vault leaves the plan by the
   × on its list chip, its sticks with it, with a warning line when it
   holds anything. A vault that already exists (made before this backup,
   with contents) shows what it held before in its zones, read-only and
   dimmed; §15.8 says what may be taken out of it.
8. **After the lock** (§15.8): Paper and every stick's file part take no
   drops and no form changes, and a press on them says §15.8's line;
   vault zones and vault sticks change as §15.8 allows. This is not one
   of §17.5's warnings: after the lock no key is loaded, so nothing can
   be written to paper or a file.
9. **Keyboard.** Placing by keyboard alone is not specified here and not
   built.
10. **Read back after the write** (owner, 2026-10-15). At the write step,
   each file written to a stick is read back from the stick at once and
   checked against what was meant: a text file's bytes; a SeedQR or QR
   picture decoded (`faraday-scanner`) to the seed's words or the
   description's text. A file that does not read back is written again
   once; if it still does not, the stick's item is not done and the card
   says "{file} did not read back from {stick}; try another stick". This
   is beside §4.6's binding, which checks the vault files and the
   listing.

### 17.13 Decided while building F1 (2026-10-16)

1. **Old plans** (owner): an old plan whose places kept files gets the
   new checklist, its files written with each stick, one item per stick
   (item 6); an old plan with no files at a place makes exactly the
   checklist it made before. §17.9's old-plan test reads this way.
2. **Stick files** are made into the Outbox at Lock and write, while
   the keys are loaded. A seed's words file, SeedQR picture or
   passphrase file is made only past the seed-file warning (the secret
   sheet, one per seed), on the board's plan as on the place cards
   still drawn where the board is not.
3. **Every stick is its own write.** The flow's targets are keyed by
   stick: a vault's second stick at a place, and a place's second stick
   of files, are each one write, one checklist item and one pill
   (`Target::Another`). Sticks of files at one place share their label
   and are told apart by the pill's number. A stick of files put back
   is recognised by its written files, as a vault stick is by its vault
   files.
4. **File names**: a share's files keep Back up's names,
   `{wallet}-share-{j}-of-{n}.txt` and `.png` (item 6's "as Back up
   names files today"). The old `At::Files` stick keeps its old names
   and its own item.
5. **Plan text codes**: a stick is `stick{p}.{s}`; `qrfile{i}`,
   `passfile{i}`, `vpass{i}`, `wallettxt`, `walletqr`, `sharetxt{j}`,
   `shareqr{j}`, `softwarefile`. An old `walletfile` or `sharefile{j}`
   reads as every form the plan's form answers had on; read alone, as
   the QR form.
6. **The passphrase record** (type 14, `docs/VAULT.md` §7) names the
   key's fingerprint with its passphrase, the one wallets and file
   names use. A key loaded from a vault's key record without a stored
   passphrase takes one from a type 14 record in any open vault whose
   fingerprint matches, as a stored passphrase is taken; nothing is
   asked. This supersedes §17.3's "there is no record for a passphrase
   alone".
7. **Read back** (item 10): the storage channel's write already reads a
   text file back; a picture is read back by the disk process's QR
   reading (`faraday-files`, faraday-codec's decoder), not `faraday-scanner`.
   A public picture is checked against the SHA-256 of what its code
   must hold. A SeedQR is checked byte for byte against the Outbox's
   picture and, while its key is loaded, against the key's words; no
   value derived from a seed or a passphrase is kept. A text file
   written again goes beside the failed one, never over it.
8. **Nothing secret is kept outside a vault.** The flow's kept state and
   the visit's receipt record a written file's SHA-256 only when the
   file is not a secret; a secret's is all zeros.
9. **Restore** pairs a words file with `passphrase-{fp}.txt` when the
   two give `fp`, and lists them as one seed.

### 17.14 The board's layout and boxes (owner, 2026-10-16)

Decided after seeing F2a's board; built in F2b. Where this differs from
§17.1, this holds.

1. **Box in a box.** Three nested boxes, so what is on paper, what is on
   a stick and what is sealed in a vault are told apart at a glance:
   - the **place box**, the place card: its name, its stick boxes,
     **Paper** under them (outside every stick box), the line of fact;
   - a **stick box** per stick, inside the place box, headed by its
     pill's number, "Stick 2", "Stick 3" … (§17.4, F146), with its ×;
     everything on that stick is inside it. A
     file kept on the stick (a seed's words file or SeedQR picture, the
     description's files, a passphrase file) sits directly in the stick
     box, outside any vault box;
   - a **vault box**, inside the stick box when the stick carries a
     vault, headed "Vault n" with its ×; only what is sealed in the vault
     is inside it, and each chip there carries a lock mark.
   A drop on the stick box outside the vault box keeps the thing on the
   stick as a file; a drop on the vault box seals it in the vault.
2. **Contrast and colour.** Each level has its own fill and edge, a
   clear step from the box around it: the place box on the card
   surface; the stick box a soft neutral or cool tint one step off it,
   with a stronger edge than the card's; the vault box a gentle tint of
   the accent, edged in the accent. The colours are Faraday's own
   palette (named colours, light and dark), each step visible in both
   appearances, text contrast as DESIGN asks. DESIGN §4.17 names them.
3. **The list where the Map was.** While the board is shown (Back up's
   plan, and the guided flow's plan card, on `wide`), the side panel's
   Map is not drawn: the list of things to place fills that right-hand
   column, full height, scrolling on its own, and the place cards take
   the whole main column. The Map's per-place lists go, since the cards
   show the same.
4. **The summary checks at the bottom.** The Map's three checks ("Any
   one place lost: the rest rebuild the wallet", "One place found: can
   spend", "One place found: sees the balance", each with its yes or no)
   are under the board, with the warning lines (§17.5). The top of the
   board is kept free.
5. Not changed: the checklist stage, after **Make the checklist**, keeps
   its side panel and Map (a choice: the owner has not ruled on it);
   a narrow window keeps the list as a sheet opened by **Add**.

### 17.15 The board in rows, and its colours (owner, 2026-10-16)

Decided from mockups after F2, replacing §17.1's rows of place cards
and §17.14 item 2's colours. Built in F2c.

1. **One place per row.** The places stand one under another, each the
   whole width of the main column, `BOARD_PLACE_GAP` (20 dp at scale 1)
   apart. A place's row: its header band (the place glyph, its name,
   its line of fact as an outlined tag, its ×), then left to right its
   stick boxes, a **+ stick** box, and Paper (or Scanned in at the
   software place). The stick boxes share the width; when they do not
   fit at a chip's width each, they wrap onto a second line inside the
   place. A row is as tall as its tallest box. **+ place** is a row of
   its own after the last place; the software place is last. In the
   narrow column the parts of a place stack instead.
2. **One family of roles per kind of box**, colour carried by edges and
   header bands, never by colour alone (owner, 2026-12-07: a place is
   neutral, as `docs/THEMES.md` §6 has it; green is for what is done):

   | Box | Fill | Edge | Header | Glyph |
   |---|---|---|---|---|
   | Place | `surface-container-low` | `outline`, with a thick left stripe | a `surface-container-high` band, the name in `on-surface` | ⌂ |
   | Stick | `surface-container-highest` | `outline` | "Stick n" in `on-surface-variant` | ▭ |
   | **+ stick** | the stick's fill | the stick's edge, dashed | "+ stick" | |
   | Files | `secondary-container` | `secondary` | "Files · not sealed" | ▯ |
   | Vault | `surface-container-lowest` | `primary`, 2 dp | a solid `primary` band, "Vault n · sealed" in `on-primary` | ▣ |
   | Paper | `surface-container-lowest` | `tertiary` | "Paper" in `tertiary` | ✎ |
   | Chip | `surface`, a faint shadow | `outline` | | |

   Every box's edge is at least 3:1 against the fill around it and all
   text at least 4.5:1 on its fill, in every theme, mode and contrast
   level: the roles are the scheme's, with no colour values of the
   board's own (DESIGN §4.17).

### 17.16 + stick, and a vault kept at no place (owner, 2026-10-16)

Decided from the owner's test of F2c: **+ stick** did nothing when
pressed, which read as broken until a drop on it was tried; and a vault
whose sticks had all been taken off (its places removed) still stood in
The plan with what it held, until its chip was taken off the list.
F40. Built in F2d.

1. **A press on + stick adds a stick.** With nothing held, a press on a
   place's **+ stick** adds an empty stick box there, after its sticks:
   "Stick n", numbered after the plan's sticks (§17.4), with its ×, and
   **+ stick** after it again, so a place can
   be given several empty sticks in a row. A drop on **+ stick** is as
   before (a new stick for what is dropped).
   - An empty stick is the board's, not the plan's: it is kept in the
     board's state (`BoardState`), never on the map, so The plan, the
     checklist, the checks and the plan's text never see it (the map's
     rule that a stick holding nothing goes, §17.4, stands).
   - A drop on an empty stick (a file, or a vault's chip on its stick
     part) makes it the place's next stick of the plan, the same edit as
     a drop on **+ stick**; the empty sticks after it keep their order.
     Empty sticks are drawn after the place's sticks of the plan, so
     their numbers follow on.
   - Its × removes it. Removing its place removes it; the places after
     move down with theirs.
   - The board's empty sticks go when the board is left (its card closed
     or another screen opened): nothing is lost, since they hold nothing.
   - After the lock (§15.8) a press adds one as before; it takes what a
     stick takes after the lock, a vault's stick.
   - In the narrow column the same: a press on **+ stick** adds one.
2. **+ stick shows it takes what is held.** While a chip that **+ stick**
   takes is held, by a tap or a drag, its dashed edge is drawn solid in
   the stick's edge colour, at every place, so the person sees where a
   new stick can be made before the pointer reaches one. The accent edge
   round the zone that a drop or tap would place on is as before. No
   line of explanation is added (a working screen carries none).
3. **A vault kept at no place is not in the plan.** A vault no place
   keeps a stick of stays on the board's list, its chip drawn dim (and
   still picked up, unlike a seed that is not here), with what it holds,
   and a drag of its chip onto a place puts it back with all of it.
   Everything but the board reads the plan without it:
   - The plan step (`map_rows`) does not list it; the checklist makes
     no item for it; the flows do not set it up or write it.
   - The checks do not count what it holds: a seed kept only there is
     "Seed X is kept nowhere", and holds Make the checklist as §17.5
     says.
   - "Vault n holds nothing" counts only a vault kept at a place, so a
     vault just added by **+ vault** holds nothing back.
   - The map as saved (`Answers::map`, the plan's text) keeps it, so the
     board reads back as it was left.
   - Model: `plan::map` is the plan, the stored map without a vault no
     place keeps a stick of; the board reads and edits the stored map in
     full (a function of its own), and a new vault's number and the
     list's vaults count every vault in it.
   - **A vault that exists already** (set up before the keys, §15.7)
     at no place is dim and out of the plan as any other, and "Vault n's
     stick needs a place" stands under the board, a warning only: it no
     longer holds Make the checklist (§17.5, warnings never refusals).
     Its × takes it out of this plan (asked first when something is
     planned into it, as today): the warning goes, the chip stays on the
     list dim, since the vault exists, and the vault's file is not
     touched; dragged onto a place it is back in the plan, holding
     nothing planned. A vault the board made (**+ vault**, a preset) has
     no warning at no place, and its × removes it from the list as today.
   - After the lock, a vault's stick and the vault change as §15.8
     already allows; nothing here widens it.
4. **Tests** (user-facing behaviour, `tests/all/backup_board.rs`): a press
   on **+ stick** with nothing held shows a new empty stick and a
   further **+ stick**, and The plan and the checklist are unchanged;
   a file dropped on the empty stick is kept on a stick of the plan at
   that place; the empty stick's × removes it; a place removed takes
   its empty sticks; with places 2 and 3 removed, their vaults are not
   in The plan or the checklist, are still on the list with what they
   hold, drawn dim, and a seed kept only in one of them is kept
   nowhere; a vault dragged back onto a place returns with what it held;
   a vault set up before the keys, at no place, reads "needs a place"
   and Make the checklist is still offered; its × takes the warning
   away and leaves its chip dim on the list, and dragged onto a place
   it is in The plan again.

### 17.17 The files box, and the stick and vault glyphs (owner, 2026-10-16)

Decided from the owner's look at F2c: a stick carrying a
vault was nearly all vault box, its own area a thin margin, so where to
drop a thing to keep it on the stick but not in the vault could not be
seen. Built in F2d with §17.16.

1. **A files box in every stick box.** Inside the stick box, under its
   head and above the vault box, a box of its own for the files kept on
   the stick outside any vault: header "Files · not sealed", in the
   files colours (DESIGN §4.17, a pale blue, light and dark per theme).
   Under its header the stick's files, chips laid as a zone's; empty, it
   keeps one chip row's height. Every stick box has it, with a vault or
   without, so the target is the same on every stick. It has no ×:
   taking the stick off removes it with all it carries.
2. **Drops.** A press or a drop on the files box keeps the thing on the
   stick as a file; on the vault box, it seals it in the vault, as
   before. The rest of the stick box (its head and margins) still takes
   a drop as a file, as today, so nothing that worked stops working;
   while a chip a file can be is held, the files box is the edged
   target, not the whole stick box. After the lock (§15.8), the files
   box takes what a stick takes then.
3. **The software place's stick** (public files) is the same: its files
   in a files box, no vault box.
4. **The stick glyph.** A new USB-stick glyph (a body with its connector
   at one end), Faraday's own drawing, replaces `Icon::Drive` everywhere
   a stick is meant across Faraday and the Starter: the stick box's head,
   the medium's glyph (`medium.rs`), the Starter's drive rows. Where the
   medium is an SD card (the Pi, F216) the same places draw `Icon::SdCard`
   and say "Card or stick n" where they say "Stick n" (`Medium` already words
   it). A drive that is not a stick (the Starter's internal disk, if it
   has one) keeps `Icon::Drive`.
5. **The vault glyph on the board.** The vault box's header draws the
   closed lock (`Icon::Lock`) in `VAULT_ON`, as the chips sealed in it
   carry, in place of `Icon::Vault`; the vault's chip in the list
   (`Thing::Vault`) takes the closed lock too.
6. **Tests** (`tests/all/backup_board.rs`): a drop on the files box of a
   stick that carries a vault keeps the thing on the stick as a file,
   not in the vault; a stick with no vault takes a drop on its files box
   the same; the files box is there, empty, on a new stick. Snapshots of
   a stick with a vault, with and without files beside it, in the narrow
   column and the wide layout.

### 17.18 A place's name, pressed, is selected (owner, 2026-10-16)

A press on "Place 1" to rename it showed a blinking caret
after the name, which says typing adds to it, though typing replaces it.

1. **The press selects the whole name.** A press on a place's name (while
   a vault is open, §17.12 item 2) focuses the field with the whole name
   selected, drawn with the text field's selection highlight, and no
   caret.
2. **The first key replaces it**: a character replaces the name with
   itself, Backspace or Delete empties it; from then on the field is an
   ordinary text field, the caret at the end of what is typed. An arrow
   key or Home or End lets the selection go and puts the caret there,
   as any text field does.
3. **Tests** (`tests/all/backup_board.rs`): after the press, one key typed
   gives a name of that one character; a snapshot of the name just
   pressed, and after one key.


### 17.19 At most N places; partial descriptions by one button (owner, 2026-10-19)

**At most one place per key.** A plan has at most N places, N the
wallet's number of keys: + place is not offered once there are N, and a
preset never makes more. A single key has one place, except that a
single key whose seed has a BIP-39 passphrase may have a second place,
just for the passphrase (owner, 2026-10-19): its cap is 2, every preset
(the standard way too) makes Place 1 with the seed and Place 2 with the
passphrase alone, and + place is offered until 2. With only one place the
passphrase sits there (in its vault when the preset has one, else beside
the words) and the board warns as before. A multisig's cap stays N: no
extra place for passphrases. An extra backup
somewhere else is a copy made outside the plan (Faraday's copy between
sticks for files, by hand for paper), which the plan does not track.
Fewer places than N are allowed (a place may then hold more than one
seed). With one place, "Any one place lost" is No by the nature of a
single place, and reads so: "No: a single place" in the muted tone, not
as a warning.

The description's shares are not dragged one by one. In Customize
backup, one button adds them to the whole backup, and Faraday chooses
which share goes where.

1. **Add partial descriptions to this backup** (Customize backup, under
   the list's Wallet description): every place gets one share of the
   description; while they are on, a place added later gets its own, and
   the button reads **Remove partial descriptions**, which takes every
   share off. Shares are no longer offered one by one in the list, and
   the "Keys left off each share" stepper goes.
2. **How many keys each share leaves off:** as many as possible, and
   never so many that a group of M places (M the wallet's quorum) cannot
   rebuild the whole description and spend. With one seed per place the
   most is M − 1: 1 for a 2 of 3, 2 for a 3 of 5.
3. **Which share goes where:** Faraday tries every way of handing the
   shares out to the places (which keys each place's share leaves off),
   once, on the press, and keeps one where:
   - every group of places that holds enough seeds to spend can also
     rebuild the description from its shares and the keys of its seeds;
   - where possible, no single place can see the balance from its own
     share and seeds (a share at the same place as the seed of a key it
     leaves off would let that place fill the gap).
   It starts at M − 1 keys left off. With N places and one seed at
   each, M − 1 always works: one share per place, any M places rebuild
   the description, and no place sees the balance alone. With fewer
   places than N (a place holding two seeds), the search may need fewer
   keys left off, down to 1; if even 1 fails, the whole description is
   kept where it is needed and the warnings say so.
4. **The sheet after adding them:** "Each place now holds a part of the
   description. The whole description is still kept at <places>, so the
   balance can be seen there. Take it off any place where the balance
   should stay hidden." with **Take it off every place** and **Keep it**.
   Taking it off every place leaves any M places able to rebuild it.
5. **Warnings** (never refusals, §17.5), under the board, on every
   change:
   - the description cannot be put back together from everything kept
     (naming what is kept and what is missing: "the places hold Share 1
     twice and Share 2; add Share 3 or the whole description");
   - "Any one place lost" names the description when that is what fails;
   - a place that can see the balance from its share and seeds, when the
     search could not avoid it, naming the place and why;
   - a place that holds no seed: "Place 2 holds no seed".
   The sheet when a drop makes a place able to see the balance (Customize
   backup, owner 2026-10-19) stays, for seeds dragged by hand.
6. **Tests:** + place is not offered at N places, and no preset makes
   more; a single key's one place reads "Any one place lost: No: a
   single place" not as a warning; a 2 of 3 with three places: one share
   at each, each leaving off 1 key, no place can see the balance, any 2
   places rebuild the description; a 3 of 5 with five places: each
   share leaves off 2 keys, any 3 places rebuild it, no place sees the
   balance; a 2 of 3 with two places (one holding two seeds): the rules
   hold with fewer keys left off; Take it off every place leaves the
   description only in shares and any M places still rebuild it; Remove
   partial descriptions takes every share off; the result is the same
   on every run.
7. **Extra copies, after the wallet is made** (owner, 2026-10-19). The
   backup's last card (the wallet flow's Done, and Back up's checklist
   once done) carried, in the walk-through Guided mode had (since
   removed), one line: "More copies can be made once the
   wallet is made: a vault copied to another stick, words copied by hand.
   They are not part of the plan." and a Learn link **Extra copies**: a
   new Faraday Learn page (since removed) saying
   how: a vault's file copied to another stick with Copy between sticks
   (the visit), the words written again by hand from the paper, the
   description saved again; that these copies are not checked by the
   plan; and that each is as sensitive as what it copies.

**As built** (2026-10-19):

- At most N places: the board's **+ place** stops at N (`plan::max_places`)
  and every preset makes one place for a single key and one per seed for a
  multisig. A plan saved with more places keeps them and is not cut down.
  A single key's passphrase, with no second place, goes into the vault
  where the preset has one, else beside its words, which the board warns
  of (§17.5).
- The search (`plan::hand_out`) tries, in a fixed order, each place's
  share from the place's own number on, from `M − 1` keys left off down
  to 1, under a budget of 20 000 hand-outs; it keeps the first where
  every group of places holding `M` seeds, and every group of `M`
  places, rebuilds the description, and no place that cannot spend sees
  the balance. A place that can spend sees the balance anyway and is not
  held to the second rule. Failing the second rule it keeps the first
  hand-out that rebuilds; failing both, one share per place in order
  with a key left off, and the warnings say what is missing. A seed in a
  vault whose stick the place keeps counts as there.
- Take it off every place takes the whole description off each place's
  paper and sticks; a vault and the software keep theirs. It is offered
  only where the hand-out rebuilds.
- The checklist's Shares card still sets the keys left off.

### 17.20 The ⋮ menu: placing without dragging (owner, 2026-10-19)

Dragging stays, and so does tap to select then tap a box; the ⋮ menu is
the visible way to place, move, copy and take off without dragging.

1. **The ⋮ on every chip** in Customize backup: the chip reads its name,
   a thin vertical rule, then ⋮ at its right end (`[ ◉ 9a6a2580 │ ⋮ ]`);
   a placed chip keeps its form toggles before the rule. The ⋮ is its
   own press target; the rest of the chip drags or selects as today.
   A chip is a row as tall as the touch-target floor (48 dp; 44 dp on
   the 2.8-inch's compact and short layout, F188), so its ⋮ and × take a
   full press with the chips stacked. A vault's ⋮ and × are as wide as
   they are tall.
   Not shown on the read-only board (before Customize backup).
2. **A list chip's ⋮: Add to…**, one menu listing every box that can
   take the item, grouped under each place's name (as the place is
   named): Paper, each stick's files ("Stick 2 · files"), each stick's
   vault ("Stick 2 · Vault 1"), and **New stick** where + stick would
   take it. Only boxes that take the item in some form are listed
   (§17.3). One press places it there with its usual forms, as a drop
   does, and closes the menu; everything a drop does follows (the
   checks, the can-see-the-balance sheet).
3. **A placed chip's ⋮:** **Move to…** (the same list, the item leaving
   its box), **Copy to…** (the same list, the item also kept there, where
   the item allows a copy), and **Take off** (as its ×).
4. **Everywhere.** The narrow column and the Pi's panel use the same ⋮:
   the Add sheet lists the items, each with its ⋮ and Add to…, in place
   of tap a chip then tap a box.
5. **The menu** is a popup under the ⋮ (a sheet on the small panel),
   keyboard reachable: the ⋮ is in the Tab order, Enter or Space opens
   it, arrows move, Enter chooses, Escape closes and returns to the ⋮.
   A press outside closes it.
6. **Tests:** Add to… on a seed lists only boxes that take it, grouped
   by place, and a press places it as a drop would; Move to… moves it;
   Copy to… keeps it in both; Take off takes it off; on the narrow
   column the Add sheet's ⋮ places an item; Escape closes the menu; the
   read-only board shows no ⋮.

**As built** (2026-10-19):

- The menu is a sheet of its own (`Sheet::BoardMenu`), drawn on `wide`
  as a popup under the ⋮ with no backdrop, and on the small panel as
  the full-width sheet with **Cancel** at its foot. What it lists is
  worked out on the press that opens it (`board_menu_boxes`), with the
  board's own `takes`; a box that keeps the item already is not listed
  (a drop there changes nothing), nor, for Move to… and Copy to…, the
  box it is in.
- A vault's chip lists, at each place, the place's first stick with no
  vault (where a drop on the place puts it), its empty sticks, and New
  stick; a place that keeps the vault's stick already offers only its
  empty sticks and New stick (a second stick of it there).
- A chosen box goes through `board_put`: Add to… and Copy to… as a drop
  from the list, Move to… as a drop of the placed chip. Copy to… is on
  every placed chip but a share (Faraday hands shares out, §17.19).
- The watch-only software's chip has a ⋮ too: Add to… lists Scanned in,
  under the software's name.
- In the Add sheet a press on a chip opens its menu, as its ⋮ does; on
  the board itself a tap on a chip still selects it for a tap on a box.
  Escape or Cancel from a menu opened in the Add sheet returns to the
  sheet; a box chosen closes both.
- The ⋮s on screen are the Tab order, in the order drawn (the places,
  then the list); Faraday has no Tab order of its own elsewhere. The
  keyboard's ⋮ stays edged until another is chosen or the board is
  left.
- On a placed chip the × stays, before the rule; the ⋮ is at the
  chip's right end.

### 17.21 One way to start; Customize for the rest (owner, 2026-10-20)

The standard way is the one preset, and it keeps each seed as its
words on paper, without a SeedQR (owner, 2026-10-20): it is now what
Paper only was. The vault presets chose for the person how many vaults
there are and where their sticks go; that, and a SeedQR, are done on
the board in Customize backup.

1. **No Start from.** Back up's plan has no Start from card, no preset
   list and no **Change**: a new plan opens on the board with The
   standard way placed (§17.6), read-only until **Customize backup**.
   *(Narrowed by §17.25, F279: the read-only board offers three ready
   plans as buttons; there is still no Start from card.)* Paper, vault
   and watch-only software is not offered anywhere.
2. **Back up now**, at the foot of Make a new wallet's Check once
   the wallet is checked (Make a new wallet has no Back up card since
   the owner's call of 2026-10-26), and Restore's **Back up this
   wallet**, open Back up on the wallet just made: on the quick paper
   backup (§19) where the wallet takes it, else on the board as item 1
   says.
3. **The read-only board** shows two secondary buttons where Customize
   backup is today (the right-hand column; in the narrow column where
   **Add** stands), in this order, with no text above them:
   - **Add watch-only software**: adds the software place (§17.1) with
     the description Scanned in, as Paper, vault and watch-only
     software did. With the software place on the board the button
     reads **Take off watch-only software** and takes it off again. The
     board stays read-only either way. The software place holds no key
     and is not counted in §17.19's places.
   - **Customize backup**, as §17.6 says.
4. **+ vault reads + new vault** in Customize's list: a vault added on
   the board is always a new one, made in the checklist (Make a vault,
   on an empty stick, checked at the write step, §4.8). A vault already
   on a stick is brought in only before the keys (item 5).
5. **A vault already on a stick is brought in before the keys.** Restore
   and Make a new wallet ask nothing about vaults; each Keys card has
   one row for it (§10.2, §11). Reason, not shown: a vault on a stick not
   read this power-on cannot be read after the keys without a lock, and
   the lock wipes the keys and Create's state (the extra round of §4.8
   is not built).
6. **A planned vault not made yet says so.** A vault box's header band
   reads "Vault 2 · sealed · made in the checklist" while the plan's
   vault has no vault set up for it and none open to save into
   (`backup_vault_target(v)` is `None`); where that does not fit the
   band, "Vault 2 · new". A vault set up before the keys, or the open
   vault the plan saves into, reads "Vault 2 · sealed" as today. The
   header is worked out in the board's memo (`board_view`), which must
   be recomputed when a vault is opened, made or locked (`docs/SPEED.md`
   §3.3).
7. **Plans saved before.** A saved plan whose `preset` line names Paper
   only, Paper and vault, or Paper, vault and watch-only software reopens
   as it was saved and customisable (as if `custom 1`). A plan from The
   standard way keeps its `custom` state. The `preset` line is still
   read, never refused, and is no longer written.
8. **Strings.** Removed when nothing else uses them: the three preset
   names, Start from, Change on it, and Create's preset labels. Added:
   Back up this wallet, Add watch-only software, Take off watch-only
   software, + new vault (replacing + vault),
   "{} · sealed · made in the checklist" and "{} · new".
9. **Tests** (user-facing behaviour): Create's Back up step offers one
   button and it opens the board read-only with The standard way
   placed; Add watch-only software adds the software place with the
   description Scanned in and the board stays read-only, and its Take
   off removes it; a vault added with + new vault reads "made in the
   checklist" and, once the checklist has made it, "sealed"; a vault set
   up before the keys reads "sealed"; a plan text saved from Paper and
   vault reopens unchanged and customisable. Tests that chose a preset
   to reach a plan build the same plan as a person now would: Customize
   backup, + new vault, and the ⋮ menu's Add to… (§17.20), through a
   shared helper; none is deleted.
10. **Docs:** applied.
11. **Change the plan opens the board** (owner, 2026-10-20). From the
    checklist, from its done state, and from a wallet flow's cards,
    **Change the plan** goes back to the plan with the board card open
    and scrolled to, as a new plan opens: in Back up (`Action::BPlan`,
    today every card closed) and in a wallet flow (`F::ChangePlan`,
    today The plan card). The board is as it was left: read-only until
    Customize backup, or customisable if it was customised; §15.8's
    limits after the lock stand. Test: from the checklist, Change the
    plan shows the board; Customize backup, then a seed's words toggled
    off and SeedQR on, then Continue and Make the checklist, gives a
    checklist with the SeedQR's item and no words; the same from a
    wallet flow.
12. **Words, not SeedQR, by default** (owner, 2026-10-20). The standard
    way puts each seed's words on paper and no SeedQR, single key and
    multisig alike (`Answers::preset`, today it ticks SeedQR for The
    standard way); everything else it places is unchanged. A SeedQR is
    added in Customize backup, by the seed chip's form toggle. A plan
    saved with a SeedQR keeps it. §17.6 item 1 reads accordingly. Test:
    a new plan's checklist has the words' item and no SeedQR, for a
    single key and a 2-of-3; Customize backup and the SeedQR toggled on
    adds it. A single key whose words alone give the wallet back starts
    as Paper only, its words and no wallet sheet (§19.3); a multisig
    wallet's seeds keep the sheet.
13. **A key with a codex32 set** opens on its own standard way:
    one string per place, on paper, with the description (§17.23).
14. **A Krux code of a seed** (planned): a form on the seed, one level down in
    the seed list chip's ⋮, kept in a stick's files or copied by hand on a
    place's Paper, adding no answer to the question on vaults: `docs/KEF.md`
    §15.1 (the chip, a `What::Written` Krux code on a stick or on Paper, its checklist
    item, what checked means).

**As built** (2026-10-20):

- `plan::Preset`'s four variants are plan builders only
  (`Answers::preset`): nothing in the UI offers them. Since item 12
  Paper only builds the same plan as The standard way. A saved plan's
  `preset k` line sets `custom` for any `k` but 0 and is not kept.
- The tests reach a preset's plan by presses through
  `testkit::backup_as(app, preset)`, which the snapshot tool's tours use
  too (`Tour::backup_as`); tests of a plan over two places for a single
  key set the answers directly, since no press reaches them.
- **Add watch-only software** is `BoardPress::Software`, taken while the
  board is read-only; it toggles the software place as the software
  chip does (`Answers::toggle_software`), refused after the lock as that
  chip is.
- Create's Back up card reads "Opens on the standard way" while closed,
  in place of the presets' list. Back up this wallet is the card's
  primary; **Move the money**, where a wallet is made to move money to,
  stays as it was.
- The vault box's band is chosen by the drawing: "{} · sealed · made in
  the checklist" where it fits the band's room, "{} · new" where not.
  Made or not is `backup_vault_target(v)` on Back up's board, and on a
  wallet flow's own board a vault set up before the keys
  (`v < shape.vaults`). `board_view` is worked out once a frame, so a
  vault opened, made or locked shows at the next frame.
- Change the plan sets Back up's open card to the board with the column
  at its top (the board is the first card); a wallet flow's opens its
  board card with the column following it.

### 17.22 How near a place brings a spend (owner, 2026-10-20)

**Why.** A place keeping two seeds of a 2-of-3 read "Cannot see
balance" and gave no warning, because a spend was counted only where
the place could also rebuild the description. The description is
public: every watch-only wallet and every share holds the xpub that is
missing. Whoever holds such a place is one public file away from
spending.

**Rules.**

1. **Seeds alone spend.** A place spends when it keeps the seeds the
   quorum needs, each with its passphrase where it has one; the
   description is not needed. This is the "One place found: can spend"
   line of the check, the "{place} alone can spend the wallet" warning
   and the chart's lines. Rebuilding the wallet when a place is lost
   still needs the description.
2. **How near.** For each place that keeps at least one seed, Faraday
   works out the fewest other places that, with it, keep enough seeds
   to sign. The other places count with their vaults read, so the
   number errs on the side of the warning. Whether this place needs its
   own vaults' passphrases to get there is worked out too, by counting
   it without them.
3. **The spend tag.** The place's header carries a second tag after
   the balance tag:

   | Reach | Tag | Tone |
   |---|---|---|
   | Spends alone | Can spend alone | `WARN` |
   | Spends alone with the vault | Can spend alone with the vault's passphrase | the vault's accent |
   | n more places | Spends with 1 more place / Spends with n more places | `MUTED` |
   | n more, with the vault | Spends with the vault's passphrase and 1 more place / … n more places | the vault's accent |

   A place keeping no seed has no spend tag. The balance tag says only
   the balance: "Cannot see balance", "Sees the balance", "Sees the
   balance with the vault's passphrase". Where the header has no room,
   a tag that cannot show its first letters is left off, with every tag
   after it.
4. **The sheet.** For a wallet of more than one seed, a drop (or a
   tap-place) that brings a place keeping two seeds or more nearer a
   spend opens a sheet with the warning mark. Nearer is fewer places, or
   as many places without the vault's passphrase where it was needed
   before. The title:

   - "Anyone with access to {place} can spend"
   - "Anyone with access to {place} and the vault's passphrase can spend"
   - "Anyone with access to {place} needs only 1 more place to spend"
     (n more places)
   - "Anyone with access to {place} and the vault's passphrase needs
     only 1 more place to spend" (n more places)

   Its line: "{place} keeps k of the m seeds a spend needs." (", counting
   its vaults." when the vault's passphrase is needed). **Keep it** and
   **Take it off** as the balance sheet's. It is asked before the
   balance sheet, which is not shown on the same drop. Never on a
   preset's own placement.
5. A single key's seed shows the spend tag and never the sheet.

**Where.** `plan::reach` and `plan::Reach` (the count, a search over
the places at most the quorum deep), `Alone::balance_tag`; `board.rs`
(`CardView::facts`, `board_sees_ask`, `Sees::spend`); `board/screen.rs`
(`place_head` takes a list of tags, `sees_sheet`'s warning mark).
Strings `board_spend_*` in `faraday-strings`. The tags are worked out
in `board_view`, once a frame through the drawing memo; the sheet's
decision works out each place's reach before and after the drop.

**Tests** (`tests/all/backup_spend_reach.rs`): a 2-of-3 with a second seed
dropped at a place reads "Can spend alone" without the description and
asks with the sheet, Take it off undoing the drop; a 3-of-5 with one
seed per place reads "Spends with 2 more places", and a second seed
dropped reads "Spends with 1 more place" and asks; a second seed put in
the place's vault reads "Spends with the vault's passphrase and 1 more
place"; a first seed at a place asks nothing; a single key asks
nothing.

### 17.23 Codex32 strings (`docs/CODEX32.md` §9; built 2026-10-23)

A seed is kept as codex32 strings (BIP 93) only when its key's secret is
a codex32 set already: the key was made by Make codex32 shares or loaded
from strings, its set's plain facts kept with the key and in its vault
record (`docs/VAULT.md` §7 type 2 field 5). The plan never makes a set
from a seed, and a key of words is never offered codex32 strings: they
would hold its 64-byte seed with the passphrase merged in and give back
neither the words nor the passphrase (owner, 2026-10-26). A plan saved
before, with a split the plan was to make, reads without that form and
its strings. The plan keeps each seed's form (`plan::codex32::C32`, a `codex32` line in the plan's
text: seed, k, length, indices, identifier; a `rotated` line per set
rotated away: seed, k, identifier, never a string; a plan whose `rotated` line
is not a bech32 identifier or names the plan's own set for that seed is not
read) and each string is a thing
of the map, named by its share index.

**The list.** Under Seeds, each seed here is a group: its head
"9a6a2580 · codex32 w0za · 2 of 3", one chip per string ("A", "C", "D"),
each reading how many places keep it. A set is fixed: its k and
indices are the set's. A seed with no set has no group and no choice in
Customize backup. Not in a wallet flow's own plan, whose keys are made
after it.

**Each zone, each form.**

| Zone | Forms of string j of seed i | `What` |
|---|---|---|
| Paper | the string written · its Codex32QR drawn | `What::Written` codex32 string and Codex32QR copies on the Paper medium |
| Stick (files) | `.txt` · Codex32QR `.png` | `What::Written` codex32 string and Codex32QR copies on the File medium |
| Vault | a codex32 share record (`docs/VAULT.md` §7 type 15) | the string's Paper copy, held in the vault |

Plan codes `x{i}.{j}`, `xq{i}.{j}`, `xt{i}.{j}`, `xp{i}.{j}`, the index as
its bech32 value. All are tagged Secret (Sealed in a vault).

**What the checks count.** A place, a vault read with its passphrase, or
everything left after a place is lost has a seed once it keeps k distinct
strings of it (or the secret): every check of §17.5 reads strings so. The
board's lines add "Share C of 9a6a2580 is kept nowhere", "Home keeps 2
shares of w0za: the seed", "Losing Home leaves fewer than 2 shares of
w0za", "Vault 1 holds 9a6a2580 and a share of it", "Vault 1 holds
9a6a2580 whole: one place with its passphrase is enough" (a set that
exists, its seed in a vault) and, for a string in a stick's files, "A
share of w0za is a file that is not encrypted; enough such files are the
seed". A place keeping only strings is a place with a seed.

**The standard way** for a key with a set: The standard way's placement
with the seed's words replaced by its strings, one per place, on paper,
the description at each place as the standard way puts it, so three
places for 2 of 3 (`plan::codex32::standard`, from Back up and Create's
Back up alike). A plan saved before the key had a set reads with it
(`plan::codex32::sync`), its strings not placed yet.

**The checklist's item, Codex32 strings of seed i** (after the seed's
copy item). Its body lists each string on paper and its places,
**Checked** or **Not checked**. Its foot is **Check my copy**, which
opens each string to type from its paper; it holds when its
checksum does and its header is the set's ("A · checksum holds, a string
of name", or "Box 4 is not this set's: not a string of name"), and once k
are typed, "These strings rebuild this key" or "These strings rebuild
another key: look at each again". Done when every string on paper is
checked or skipped. The strings go to no file and no stick from here.

**The vault's item** lists, after its seeds, a row for each set whose
strings the plan keeps in that vault, worded as the board's place lines
count them ("1 of 2 shares of 9a6a2580"), marked once the open vault holds
each of them (`board::codex32::vault_lines`, from the plan's kept map).
**A vault holds the plan's strings of the plan's set**: a share
record counts only where its header's threshold and identifier are the
set's; the item is not done while the vault lacks one, nor while it holds
a string the plan keeps in another vault and not there. Its save, and the
flow's round after the lock (§15.8), take such a record out and put the
plan's string in. They also take out every share of a set the plan
records as rotated away (**Rotate the set**), whatever the vault; a share
the plan lists in no vault stays (owner, 2026-11-05), a second set of the
seed the plan never made included.

**The set's actions** (`docs/CODEX32.md` §9.7), under the item's list for
a split set that exists, and from the chart's sheet on a string (its rows
open the item): **Add a share** and **Replace C** (k strings of the set
typed in, the secret counting as one; the share at the next unused index,
or the lost one's own, opened to write and type back; the set's facts
gain it); **Rotate the set** (each string marked Held, Lost or Exposed;
with k or more out of reach "2 strings of name may be in other hands:
rotating is not enough; move the coins to a new key", else "Destroy A,
D. …", a press per held string destroyed, then the new set's threshold
and strings and a new identifier typed, the old one refused, made from
this device's randomness; the new strings take the old ones' places and
are to be checked again).

**Fewer presses** (owner, 2026-10-23):
an item that becomes done moves on to the next by itself, as its
**Continue** did: a copy matched, a passphrase compared, a vault saved
into, files or sheets made, the descriptor shown, codex32 strings checked
(after the last string's own Continue). The blank templates, the
envelopes and Write to sticks stay a deliberate press, and an item opened
when already done stays open. The narrow column's Add sheet closes with
**Close**.

**Kept beyond paper** (`docs/CODEX32.md` §2): a string on a stick is
written at **Lock and write** as `codex32-{fp}-{index}.txt` and, at 48
characters, `codex32qr-{fp}-{index}.png`, read back like a SeedQR; a
string in a vault is a share record written by the vault item's save and
the flow's round. Both need the string in this session (made here, or
typed back in the item); one not here is named and stops them. At
unlock the share records of the open vaults are gathered, and `k`
strings of one set load its key. A place's line counts its shares: "1
of 2 shares of 9a6a2580 · alone: nothing", "2 of 2 shares of 9a6a2580:
the seed".

### 17.24 A QR copied by hand: blocks or rows (owner, 2026-10-24; built 2026-10-24)

The SeedQR on a seed's copy item and a codex32 string's Codex32QR on its
item (§17.23) are copied square by square from one grid
(`screens/parts.rs`, `copy_grid`):

- **Blocks** (ticked) · **Rows**. Blocks are counted from the top left
  in fives, as the blank sheets' heavier lines are, so the last block
  of a row or column is narrower where the side is not a multiple of
  five: a 29 × 29 code has five blocks of five and one of four each
  way, a 25 × 25 code five of five, a 21 × 21 (Compact SeedQR) four and
  one of one. Each block is a press of its own, so the pointer over a
  square lights its block, not its row; in Rows each row is one, as
  before. The Codex32QR's blocks are named as its sheet names them,
  rows A to F and columns 1 to 6 ("Block C4"); the SeedQR's by the
  index of their first row and column, as its sheet numbers its lines
  ("Block 5 · 10").
- The block marked is tinted and edged in the accent, and drawn large
  beside the grid (under it on a narrow column) with one square of its
  neighbours faded round it. Its name and **Previous** · **Next** are
  under the key; the arrow keys move the mark a block at a time (Up and
  Down a row at a time in Rows), never past the code's last.
- Grey squares are the ones the blank sheet prints ("Grey · printed on
  the sheet"); black ones are drawn ("Black · draw"). For a SeedQR that
  is the finders, separators, timing and alignment the sheet prints
  (`structural_fixed`); the format areas, which the sheet leaves blank,
  are black. For a Codex32QR it is the finders, timing, alignment square
  and dark module the Codex32QR sheet prints black
  (`codex32_backup::printed`).

**A string's Codex32QR drawn by hand** (`Codex32QrPaper`, §17.23,
`docs/CODEX32.md` §9.5). Where the plan draws a string's Codex32QR at a
place, its item names the sheet ("Sheet · Faraday Starter, Blank
templates, codex32, 48 characters, Codex32QR") and opens on the grid
above; the Templates item counts that sheet ("1 from Blank templates,
codex32, 48 characters, Codex32QR", or "Both" where the string is also
written there). A string made here opens on its grid at once, and one
only drawn is not typed back. A string of a set that exists is typed
from its paper first; once it holds, its grid is shown (owner,
2026-10-24: no reveal of a kept string is added for it). **Scan my
copy** opens the camera on the drawn copy (`ScanPurpose::CheckCodex32`):
read as that string, a box that differs is named on the scanner ("Box 9
differs"), anything else is "Not a codex32 string", and the copy that
holds checks the string and closes the camera. Nothing scanned there is
loaded or filed. Every blank sheet says so in its line (owner,
2026-10-24): "Written by hand. Never photographed or scanned by any
other device once filled in."

**A Krux code drawn by hand** (planned) takes the same grid at 25 × 25,
29 × 29, 33 × 33 or 37 × 37, on its own sheet, and is scanned back and
opened with its passphrase: `docs/KEF.md` §15.1, §15.5.

Tests: `tests/all/codex32qr_copy.rs` (the sheet named, the grid's
blocks and rows, a copy drawn on the sheet's grid read back and
checked), `check_copy.rs` (the SeedQR's blocks, keys and rows).

## 18. Backups age (F87)

A backup is only as good as its last check: paper fades, a box is
moved, a stick stops reading, a share goes missing. And a wallet with a
timelocked recovery path has a second clock, one Faraday cannot see:
each coin's wait runs from the block it arrived in. Faraday shows both
on top of what the plan already holds: each copy's last check
as an age and a due mark (the Wallet chart, a place's sheet, the chart's
fourth line, Backups), a stick read from an older copy of its vault, a
recovery wallet's spend paths and margin, and the **I moved every coin**
action with its **Coins last moved** row. `docs/WALLETS.md` §11 (the
chart's sheets) points here.

### 18.1 What is built

- **Dates already kept.** The plan's notes in the vault
  (`plan::Note`, `core/faraday-plan/src/lib.rs`) hold
  `checked <at> <what> <date>` per thing at a spot and
  `keychecked <fp> <date>` per key a holder keeps. Three presses write
  them (`faraday/faraday-core/src/chart_edit.rs`): a place's **Mark
  checked** (every thing in the node), a key's **Mark checked** (its
  holder confirmed it), and a passphrase's **Check it** that matched.
  The date is `Faraday::today`, the clock's local date, written only
  once the clock is checked (§18.3); a check with the clock not checked
  writes an empty date.
  A check in the checklist is dated too: at once where the seed has
  copies at one place, and through **Which copy was this?** where it has
  copies at more than one. It is held in RAM with the power-on's backup
  record and written into the plan's notes at the next unlock of a vault
  that keeps the plan.
- **Dates already shown.** The chart's sheets show "Last checked" and
  "Last checked here" with the date ("Checked 2026-10-10", or "Checked"
  for an empty date; `faraday/faraday-core/src/glance/sheet.rs`); a
  place's sheet shows the oldest of its things' dates. Each date is also
  told as an age ("14 months ago") and a copy is marked due, as §18.3
  says, for places and sticks, from the checked clock; nothing dates a
  vault or files node.
- **Checks counted by power-on.** A match of the checklist's **Check my copy** (words
  typed back, a SeedQR scanned; and the chart's **Type my copy** and
  **Scan my copy**, which open it) counts a match in the power-on's
  backup record (`Record::checks`, `faraday/faraday-core/src/backups/mod.rs`),
  which Backups reads as **Checked** or **Not checked** per paper place
  where nothing there is dated, and which power-off loses. The date is
  written as above; a seed with copies at more than one place is dated
  only once **Which copy was this?** names the place.
- **Spend paths.** A wallet with a relative wait shows its paths, their
  waits and the margin on its card (`faraday_plan::waits`, read once as
  the wallet comes into the session; `faraday-wallets`' `card.rs`), with
  **I moved every coin** and **Coins last moved** under them (§18.4), and
  the spend review's **Path** shows the wait.
- **Recovery wallets.** Make a new wallet does not offer the kind yet;
  such a wallet arrives by its descriptor, from Liana or the Miniscript
  compiler (a delay counts 144 blocks a day, at most 455 days). Its
  create step, **After how long?** (30, 90, 180 or 365
  days, or a number typed from 1 to 455), is `docs/WALLETS.md` §5's
  Recovery row and not in the tree; where it is built it shows each
  choice in days and blocks ("365 days · 52 560 blocks").

### 18.2 Words

- **A copy**: one thing at one place of the plan: a seed's words or
  SeedQR, a codex32 string, a share sheet, the wallet sheet, a vault's
  stick, a passphrase, a key a holder keeps.
- **Checked**: a copy matched here (typed back, scanned, read and
  unlocked) or marked checked by the person, on a date.
- **Age**: today's date less the copy's last checked date.
- **Due**: a copy whose age is the check interval or more, or that was
  never checked with a date.
- **Wait**: a spend path's relative timelock, `older(n)`, in blocks (or
  in 512-second units) from the block each coin arrived in.

### 18.3 Part 1: when each copy was last checked

**What records a check.** Every way a copy is checked writes the same
vault note, `checked <at> <what> <date>`, for that copy alone. The copies
and their checks are to be worked out from the registry of key forms,
with every spelling written today kept (`docs/KEY-FORMS.md` §5):

| Check | Copy dated |
|---|---|
| Check my copy, words typed back and matched (the checklist, or the chart's **Type my copy**) | that seed's words at the place checked |
| Check my copy, SeedQR scanned and matched (the checklist, or **Scan my copy**) | that seed's SeedQR at the place checked |
| A codex32 string's Check my copy (`docs/CODEX32.md` §9.4) | that string at its place |
| A passphrase's **Check it** (built) | that passphrase line |
| A place's **Mark checked** (built) | every thing at the place |
| A key's **Mark checked** for its holder (built, `keychecked`) | the key |
| A vault's stick read on a stick visit, and the vault unlocked from it, where the plan keeps one stick of that vault, and the unlock does not name it an older copy (`docs/VAULT.md` §11) | that stick at its place |

A vault's stick read whose unlock names an older copy (its seal count is
lower than one seen since power-on or among the copies in Files) is not
dated, and its place's line reads "Older copy" in place of a date, until
a date is written for that place (a match or a stick read in the current
copy). **Mark checked** in a copy that is not the current one writes
nothing and toasts "This is not the current copy. Open the current copy
to mark it checked." A copy sealed as many times as another with other
bytes is dated and marked by nothing: its line keeps its earlier date or
none.

**Which place.** A check opened from the chart knows its place: the line
pressed. A check opened from the checklist knows its seed and form, not
its place; where the plan keeps that form of the seed at more than one
place, the match result asks **Which copy was this?**, one option button
per place by its name (from the vault) or number, and dates the one
pressed, if the backup's plan, changed meanwhile, still keeps the thing at
that place (a changed plan drops the question and the place a chart
named). One place: no question. The power-on count Backups shows
(`Record::checks`) keeps working as it does.

**Where it is kept.** In the plan's notes in the vault, as today. With
no vault open, a check matched in the checklist is held in RAM only,
with the power-on's backup record (place by number, the thing by kind,
the date; no names) and the place's own line in the plan it was checked
under (its name, where it is and what it keeps there). The line is read
the same whatever keys are in memory: from the plan's answers as the plan
record keeps them, with every seed the plan names counted as loaded (with a
passphrase where the record gives the seed passphrase places) and every
vault it names counted as made, and no codex32 set of a loaded key put into
them and no Krux code dropped for a loaded key. The checklist's own side
reads the flow's answers; when a codex32 set is made in the checklist the
plan record is saved with the set into the vaults that keep the plan, so
the two agree, and where no vault keeps the plan nothing is dated. A stick
check dates the copy the stick held and the copies this device sealed from
it; a vault that is not a copy of that vault takes it where its own plan has
the place's line. The check is held until the next unlock of a vault that keeps
that plan, which writes it into the plan's notes; a vault opened as an
older copy, or as a copy sealed as many times with other bytes, takes
none, and a vault whose plan has no place of that number with that line
that keeps the thing takes none (a plan whose places moved dates
nothing; a change elsewhere in the plan does not stop a place being
dated). A lock or a power-off before then loses it. It is never in the kept state and never on disk outside the
vault (`docs/WALLETS.md` §11, the chart's rule). The chart's
**Mark checked** with no vault open reads "Open a vault to keep this",
as today.

**The age, shown.** A date becomes an age by one function in
`faraday-core`, `glance::age_text(date, today)`: "today", "yesterday",
"{n} days ago" under 60 days, "{n} months ago" under 24 months (whole
months, rounded down), "{n} years ago" after. Where it shows:

- **The chart's place nodes** (the wallet card's At a glance, an open
  vault's wallet item; DESIGN §4.16): a line under the place's name,
  "Last checked 14 months ago" from the oldest of its copies' dates,
  in `WARN` with **To check** at the node's right when any copy there
  is due; "Never checked" in `WARN` when a copy there has no date.
  Places and sticks only: nothing dates a vault or files node.
- **The place's sheet**: per line, "Last checked 2025-08-14 · 14 months
  ago", the line's due mark, and **Mark checked** as today.
- **The wallet card's strip** (the plan's three checks above the
  chart): a fourth line, "Every place checked in the last 12 months" in
  `OK`, or "To check: Bank box, Home" in `WARN`, its press opening the
  first due place's sheet. The small panel's At a glance page carries
  the same line, and each place row its age.
- **Backups**: a paper place reads as the chart's node does. "Checked
  14 months ago" (in `WARN` when due) where every copy there has a date;
  "Not checked" in `WARN` where a copy there was never checked; once the
  clock is checked, **To check** in `WARN` where the only date is an
  empty one and the place is due; "Older copy" in `WARN` where a stick
  there was read from an older copy of its vault, dated or not (the
  chart's rule: a vault stick the place holds). A place holding only
  the vault stick, no paper copy, reads "Older copy" in `WARN` too when
  that stick came from an older copy, as on the chart. With no date kept
  at all, what was checked this power-on, **Checked** or **Not checked**.
- **Home's lead tile** does not change; the card and Backups carry it.

**The interval.** **12 months** for every copy, one constant in
`faraday-core`: a copy is due when its age is 12 months or
more. For a wallet with a relative wait, the interval for its copies is
the shorter of 12 months and its margin (§18.5), so each move of the
coins and each check of the copies fall due together. The interval is
never under 1 day (a margin of 0 reads as 1 day, and a copy checked
today is never due); a margin of 1 reads "1 day". The 12 months are
counted as the days in the 12 months ending today (366 when they hold
29 February), so a margin of 365 days is then the shorter.

**With no trusted clock.** A check's date is a kept time, so it follows
`docs/TOTP.md` §1.3: a date is written only from a checked clock
(`clock_checked`: Set the time or Keep this time pressed this
power-on, or the desktop app with its clock known).

1. A check that matches with the clock not checked shows its result as
   today ("Matches"), with **Set the time** beside it, which opens Set
   the time over the page and returns to it; once set, the check is
   dated with that day. Without it, the note is written with an empty
   date, shown "Checked · no date". A vault's stick read
   with no checked clock writes the same empty-date note and keeps the
   check, with its place's line and the copy the stick held, in RAM
   until Set the time or the next unlock dates it, in that copy only or
   in the copy this device's own lock sealed from it in this power-on (a
   newer copy from elsewhere takes nothing); a check no such vault takes
   stays kept.
2. With the clock not checked, no age is shown and nothing is marked
   due: each place shows its date ("Last checked 2025-08-14"), and the
   strip's fourth line reads "Set the time to see what is due" with
   **Set the time**.
3. A date later than today (a clock set wrong before, or now) shows as
   the date, with no age, and is due: the date cannot be trusted, and a
   clock once set forward must not hide the reminder.
4. A copy whose last check has an empty date is due once the clock is
   checked: Faraday cannot say how old it is. With the clock not
   checked, rule 2 holds: nothing is marked due.

`Faraday::today` reads the checked clock only; every press follows
rule 1.

**Drawing reads.** The ages and due marks are drawing's, from the dates
kept on the chart's state and the clock: `glance::of` (through the
drawing memo, `docs/SPEED.md` §3.3) carries each node's oldest date and
due flag; the date strings are parsed once, where the notes are read.
Today's date is read once per frame. A decision (the strip's press)
computes from the state as it is (`*_now`).

### 18.4 Part 2: a recovery path's wait

**What is stated.** For a wallet with at least one spend path that
carries a relative timelock (`Lock::Blocks` or `Lock::Intervals`,
`core/faraday-bip/src/spend.rs`), whatever made it (Liana, the
Miniscript compiler, Make a new wallet's Recovery kind once built):

- **The wallet card**, under the shape, a **Spend paths** group (one
  fact row per path, DESIGN §4.11): the keys ("Key 1", "Keys 2 and 3, 2
  of 2") and when: "Any time"; "52 560 blocks after each coin arrives ·
  about 365 days"; "After block 900 000" or "After 2027-01-01" for an
  absolute lock. Under the group, for the shortest relative wait, one
  row: **Move each coin within** "about 328 days of arriving" (§18.5's
  margin). On the small panel, a **Spend paths** row opens the group as
  its own page, as At a glance does.
- **Coins last moved.** The card of a wallet with a relative wait, and
  the chart's wallet sheet, offer **I moved every coin**, a dated vault
  note (`moved <date>`, kept with the wallet's plan notes, one per
  wallet, a later press replacing it, written from a checked clock as a
  check is, §18.3; it toasts "Coins moved today"). The **Coins last
  moved** row reads "300 days ago · the wait ends at about 365 days"
  (without "about" for a wait in 512-second units), in `WARN` once the
  age in days reaches the margin. The button and the row are offered
  only for a wallet whose plan an open vault keeps (none with no vault
  open); with the clock not checked **Set the time** is offered in its
  place and the row shows the date alone; a wallet with no relative
  wait offers neither. The date is the person's
  word: Faraday does not see the chain.
- **The chart's wallet node sheet**: the same rows.
- **The wallet sheet** (PDF; and the blank template's wallet sheet, the
  Starter's, `docs/STARTER.md` §3.8): a **Spend paths** block after the
  xpubs: per path its keys and its wait in blocks and days; then, when
  any path has a relative wait, the line "Coins left unmoved for {days}
  days ({blocks} blocks) can be spent by {keys} alone. Move every coin
  to a new address of this wallet before then." and a table to fill by
  hand per deposit: **Received on** · **Amount** · **Move before**,
  eight empty rows, with "Move before = received on + {margin days}
  days" over it. The sheet file gains `path` and `wait` fields
  (`faraday-sheet 1` stays readable; a sheet without them prints as
  today). The Starter's blank wallet sheet carries the block empty:
  three path rows with their keys and wait to fill, the line with its
  numbers left blank, and the eight-row table.
- **The split sheets** (shares of the description): one line, "This
  wallet has a recovery path: see its wallet sheet", where it has one.
- **The spend review's Path step** keeps its text and adds the margin
  row nowhere: it states the transaction, not the wallet.

**What Faraday cannot do, and says nowhere on a working screen.**
Faraday is offline: it does not know when a coin arrived or whether it
moved. It shows the wait and the margin; the dates are the person's to
keep, on the sheet. Learn says why (below).

**Learn.** Edited as the Learn pages, since removed:

- Learn's Spend paths page had **Moving coins before the wait
  ends**: each coin's wait starts at its own block; a spend that moves
  every coin to the wallet starts them all again; blocks come about
  every ten minutes on average and faster while mining grows, so a
  wait in blocks can end days early; the wallet card's **Move each coin
  within** keeps a margin; the wallet sheet's table is where deposits
  and their dates go, since this device cannot see them; **I moved every coin** dates it and
  sets the copies' interval with the margin.
- Learn's Inheritance page had **A wallet that opens to an heir
  after a wait**: what the heir does (waits, then spends with the
  recovery keys alone), what the owner must do meanwhile (move coins
  before each wait ends), and that a wait which ends while the owner is
  alive lets the recovery keys spend; and **Checking the copies stays
  dated**: the ages, the 12 months and **Older copy**.

**Open:** of §18.4, the card's group and **I moved every coin** are
built (the note written by the vault owner, `faraday-vault-seal`'s
`plan.rs`, and read back as the vaults or the session change, the vault
owner's `vaults::Read::kept_plan`); not yet built: the small panel's
**Spend paths** row opening the group as its own page (the card shows the
group in place on every size), the chart's wallet node sheet (not drawn
on next), the wallet sheet PDF's block and the split sheets' line (the
text sheet file has its lines, `Waits::sheet_lines`), and the Starter's
blank block.

### 18.5 Days, blocks and the margin

- Blocks to days: `policy::days_of_blocks` (144 a day, rounded down),
  shown as "about {days} days".
- 512-second units to days: `n × 512 / 86 400`, rounded down, shown
  without "about": the network counts them by median time past.
- **The margin**: **Move each coin within** is 90 % of
  the shortest relative wait, rounded down to whole days ("about 328
  days" for 52 560 blocks). The wallet sheet's table uses the same
  number.
- An absolute lock (`after`) gets no margin row: moving coins does not
  change it.

### 17.25 Ready plans on the read-only board (owner, 2026-11-16, F279)

Customizing had no starting point between paper only and an empty
board. The read-only board offers ready plans, each a whole placement,
as buttons in the right-hand column (in the narrow column where **Add**
stands), above **Add watch-only software** and **Customize backup**
(§17.21 item 3):

- **Paper only**: The standard way (§17.6), the plan the board opens on.
- **Paper and a vault**: paper, and one vault on a stick holding the
  seeds and the description (a multisig: a vault for each seed, as
  `Preset::PaperVault` makes them).
- **Two vaults**: paper, and two vaults each holding the key and the
  description, on sticks at two places. Offered for a single key only.

The plan the board is now reads as selected. Pressing another replaces
the placement with that plan's (`BoardPress::Plan`) and the board stays
read-only; **Customize backup** then opens that plan for changes. None
is offered once Customize backup is pressed, after the lock, or when a
vault was brought in from a stick before the keys (it is already the
plan's Vault 1; its placement is not replaced). A vault a ready plan adds
is new: made in the checklist and written at the write step (§17.21
item 4). `Ready` in `faraday-core/src/plan/ready.rs` builds each plan
from the wallet's shape.

**Open:** the buttons are not yet drawn; the board takes the press
(`board/plans.rs` holds the list the screen draws).

### 17.26 Seed XOR parts and SLIP-39 shares on the board (F276, F285, F293)

A key's Seed XOR set and SLIP-39 set (their public facts, kept with the
key: `docs/VAULT.md` §7) are read by the wallet's plan when Back up
opens, as a codex32 set is (§17.23): a set the plan has none of that
kind for becomes the key's form, and a set the plan has that is not the
key's gives way to it, its placed parts or shares kept as old ones, as
below, unless the plan cannot keep them. A plan that starts here (the board's standard way) also places
the parts, one to a place and further parts at places of their own; a
saved plan reads with the set's parts not placed yet.

Under **Seeds**, each such set is a group: its head ("Seed XOR · 3
parts", "SLIP-39 · 1 of 2 groups") and a chip per part (per share made,
never one not made). A part goes on a place's paper only: not a stick's
files, not a vault. Its line reads where it is kept and "Not checked".
A Seed XOR set Back up makes on its paper section becomes the key's form
the same way, as Convert's does, with its parts placed as the plan's
places have them. A key has one Seed XOR set in use: a second split is **Make new parts**,
which replaces it (F285), and the old parts the plan placed stay as kept
old parts.

Back up's Seed XOR section reads "On the plan: Place 1, Place 2, Place 3"
(the places the parts are placed at) where it read "Not on the plan".
The checklist has a parts item, one per set, done when every part has
been checked. A part's copy is checked by typing its words back: the
words' master fingerprint is compared with the part's recorded one, and
the chip then reads "Checked". The check is Check my copy on the part's
chart sheet or on Back up's section, and it needs no part kept here. A
chip's check is a copy's check only: **Mark checked** on a node never
dates a part or a share.

**Make new parts** (F285). On Back up's Seed XOR section, a key that
has a set offers Make new parts in place of the split buttons: the key
is split again (2 or 3 parts), and the new set replaces the old one at
once, on the key's facts and on the plan, its parts placed one to a
place. Each old part the plan placed stays at its place as a kept old
part until the person says otherwise: the section lists each by number
and place ("Old part 2 · Place 2") with **I destroyed it**, which takes
it off the plan, and **Still kept**, which leaves it there, marked; a
kept part's chart sheet offers I destroyed it later: it leaves the
plan in every open vault that keeps it (a vault that does not keep the
plan gets none, and the device's own record changes only once a vault
holds the change), and while Back up is open on the wallet it leaves the
flow's plan too, with the flow's other edits kept; at the checklist the
flow's save writes it. A part the plan
never placed is not asked about. A kept part's chip reads "Old part 2 ·
still kept", the chart's line and sheet title "Seed 1: Old part 2 · still
kept", all with the number the section gives, in a group of its own under
the set ("Seed XOR · old set");
it has no checklist item and no Check my copy, and the parts item counts
the new set only. Back up's section adds "Old parts still kept: Place 1,
Place 3", and "Every old part is still kept: together they rebuild this
key." while that is so.

A kept part is named by its seed and its own master fingerprint, never
its number: on a spot line `xork{seed}.{fingerprint}`, beside the old
set kept whole as `xorold {seed} {fingerprints}`, as a codex32 set
rotated away is kept. An old set rebuilds the key only while every one of
its parts is on the plan, and then counts for a place lost and for what
a finder holds; one destroyed and it rebuilds nothing, and old and new
parts never combine. A plan holds at most four old sets of a seed, a
fingerprint in at most one; Make new parts that would break either is
refused until older kept parts are destroyed, and an old set's line goes
once none of its parts is on the map. A plan without a kept part is the
same bytes as before; an older Faraday reads one with them as a plan it
cannot read. The key's own record keeps the new set only (`docs/VAULT.md`
§7). A plan whose set differs from its key's (another wallet's plan of the
same key) reads its placed parts as kept old parts and takes the key's
set, not placed yet, unless it cannot keep them (four old sets of the
seed already, or a part's fingerprint already in one): then the plan keeps
its own set until older kept parts are destroyed, and the section reads
"This plan keeps another set than the key's. Destroy old parts to take
the key's set." (F293). Convert a seed still records a set only on a key
that has none. A kept part records a fingerprint and a place, never a
word.

**Kept old SLIP-39 shares** (F293). Two SLIP-39 sets are the same set
when their identifier, iteration exponent, group threshold, group count
and each group's member threshold agree; which members were made is not
compared, so a share the plan placed of the key's own set that the key's
facts do not list stays placed, a share of the set, and the plan's set
lists it as made. A plan whose SLIP-39 set is not the same set as its
key's (another wallet's plan, a set rotated in Convert, a second split)
keeps its placed shares at their places as kept old shares and takes the
key's set, not placed yet. Rotate the set in Convert, saved, records the
new set on the loaded key whose recorded set it rotated. A kept share is
named by its seed, its old set's identifier, its group and its member, on
a spot line `slipk{seed}.{identifier}.{group}.{member}`, beside the old
set kept whole as `slip39old` with the `slip39` line's value. A seed's
old SLIP-39 sets have distinct identifiers and are at most four; a plan
that cannot keep one more keeps its own set, and the section reads "This
plan keeps another set than the key's. Destroy old shares to take the
key's set." A key's set that is one of the plan's old sets leaves the plan
as it is. An old set's line goes once none of its shares is on the map.

An old set rebuilds the key while its group threshold of groups each has
its member threshold of kept shares on the plan, and then counts for a
place lost and for what a finder holds; a kept share counts for its own
old set only, and old and new shares never combine. A kept share has no
checklist item and no Check my copy. Back up's other paper forms section
has a SLIP-39 part while the plan has a SLIP-39 set or kept shares: each
kept share as "Old share: group 1 share 2 · Place 2" with **I destroyed
it** and **Still kept**, then "Old shares still kept: Place 1, Place 3",
and "The old shares still kept rebuild this key." while an old set does.
A kept share's chart sheet offers I destroyed it later, as a kept part's
does. On the board the old set is its own group, "SLIP-39 · old set",
its chips "Old group 1 share 2 · still kept", the chart's line and sheet
title "Seed 1: Old group 1 share 2 · still kept". A plan without a kept
share is the same bytes as before; an older Faraday reads one with them
as a plan it cannot read. A kept share records public facts and a place,
never a word.

**A SLIP-39 share's fingerprint** (owner, 2026-12-02: "Keep a
fingerprint (a hash) of each share"). A share carries no master
fingerprint of its own, so its copy is checked against a fingerprint
kept with its set's public facts, as a Seed XOR part's is. A share's
fingerprint is the first four bytes of BIP-340's tagged hash,
SHA-256(SHA-256(tag) ‖ SHA-256(tag) ‖ data), with the tag
`Faraday/SLIP-39 share` and as data the share's words as their indices
in SLIP-39's word list (0 to 1023), each two bytes big-endian, every word
in order, the three checksum words included: the share as it is written,
never the master secret. Its own tag keeps it apart from every other hash
Faraday works out (a codex32 string keeps none: it is checked by its own
checksum and the set's header, §17.23). It is public, as a part's master
fingerprint is: four bytes of a hash of a share of at least 128 bits. It
is shown as eight lower-case hex digits, never as words. Its
specification is Faraday's own (F177), its hash SHA-256.

The fingerprints are worked out where every share is in hand, when a
whole set is recorded on its key (Convert's Save, and its Rotate the set
saved: `docs/SEED-CONVERSION.md` §1 rule 7, F293), one for each share
made, and are kept with the set's facts: on the key (its `faraday.slip39`,
`docs/VAULT.md` §7, which gains each group's fingerprints in member order
when this is built) and on the plan's `slip39` line, which gains a field
after the groups, each group's fingerprints in member order joined by
`,`, the groups joined by `;` (`slip39 0 4021 1 1 2/3:0,1,2
1a2b3c4d,5e6f7a8b,9c0d1e2f`); a `slip39old` line keeps its old set's the
same way. Whether two sets are the same set (F293) does not compare them;
a plan whose set is the key's takes the key's fingerprints when Back up
opens, so a plan saved before them gains them. A line without the field
reads as it always did, and a set without fingerprints (recorded before
this) has no check: its shares read "Not checked" and have no Check my
copy. An older Faraday reads a line with the field as a plan it cannot
read. A share's copy keeps its own spelling (`slip0.1.2`,
`docs/KEY-FORMS.md` §5); no fingerprint is a copy.

A share's copy is checked by typing its words back, with **Check my
copy** on the share's chart sheet or on Back up's SLIP-39 section, and
needs no share kept here. The words hold when they parse as the core
reads a share, checksum included; the share's header must be the set's
(identifier, iteration exponent, group threshold, group count and the
group's member threshold) and its group and member the chip's ("Group 1
share 2 · checksum holds", "Not a share of this set", or "This is group 2
share 1"); then its fingerprint is worked out and compared with the kept
one, and the chip reads "Checked" where they match, or "These words are
not the share made: look at each word again". The typed words are held
as any typed secret is and dropped when the check closes; nothing of them
is kept. The checklist has a shares item for a set with fingerprints, one
per set, done when every share placed has been checked, as the parts item
is. A kept old share has no check (above).

**As built** (2026-12-15, `faraday-backup` `old.rs`, `old_card.rs`): the
checklist's card has the other paper forms section's old parts and
shares: under "Other paper forms", for each seed, the old set's head
(the seed's name, then "· Seed XOR · old set"), each kept part or share the plan's map
keeps at a place as its row with **I destroyed it** and **Still kept**,
the line of where they are kept, "Every old part is still kept…" while
every part of one old set is kept (a part counts for its own old set
only), "The old shares still kept rebuild this key." while an old set
does, and the line for a plan that keeps another set than the key's.
I destroyed it takes the part or share off the plan wherever it is kept
and records its drop at each place, so the save takes its notes off with
it; a change made while the checklist's first save waits for its answer
is held and sent once the answer comes, as every later change is. Still
kept leaves the plan as it was and marks the row for this visit only
(it is not saved, as on `main`). A press names the part or share by its
seed and fingerprint, or its set's identifier, group and member, so a
press from a frame drawn before changes nothing.

**Built** (`faraday-backup` `split.rs`, `split_card.rs`): the split
into 2 or 3 parts, under the words on show on the seed's copy card, and
**Make new parts** there for a key with a set. The set is recorded on
the key first, and the parts are shown and the plan takes them only once
the session has kept it. A key on another word list than the English, or
with a set the plan has neither as its own nor as an old one, is offered none, as is a press that reaches it anyway, and past the lock
none is made. The parts stay until **Put them away** (a second press
where one is not checked), an item of another seed, the removal of the
seed's key or a lock; idle Hide
and a check hide their words. **Check my copy** of a part, there or on
the Seed XOR item, compares the words with the part while it is here,
naming the word that differs, and else its fingerprint with the plan's
current set's, never the key's own record, which can still be the old
set. The quick paper backup (§19) makes no parts. On
the wallet's chart a kept part's or share's line reads with the number
and words given here.

**Open:** a SLIP-39 share's fingerprint, its kept field and its Check my
copy are not built. A kept part's or share's chart sheet's **I destroyed
it** (with the open vaults written, and an open Back up's plan dropping
it) is not built.

## 19. The quick paper backup (owner, 2026-11-17)

A person making a single key wallet who wants it quick gets a short
backup and loses no choice the board has. The short path is the ready
plan Paper only (§17.25), taken without the board, for a single key
backed up as words; the plan it records is the one the board would have
made, so everything that reads a plan reads it as it reads Paper only.
It is built as the sections below say.

**Built** (`faraday-backup` `quick.rs`, `quick_card.rs`): the short path is
taken from Make a new wallet and Restore's Back up this wallet for a
wallet of §19.1 with no plan saved (from a wallet's own page it opens on
the board); Make a copy (Show the SeedQR, Krux code, Blank template and
its sheet, Make a backup plan, **I wrote them down** refused until the
seed was shown), Check my copy (Show the seed goes back to Make a copy),
the Krux code card (no **Not on Paper** on the short path), the end card
(the plan's three checks, the passphrase recommendation, the wallet's
chart with no press on it, the first
receive address and its code, Show wallet QR, Lock, Power off or Quit
online, Change the plan, Open the wallet); Templates and Envelopes recorded at the match;
Paper only keeps the words alone; the backup tells `Out::Complete` once
at the match, and the wallets area hands Make a new wallet its
`BackedUp` there, so the idle lock returns; leaving keeps the state and
Begin again reopens the screen left (Check my copy once the copy was
shown); **Make a backup plan** opens the board from then on, as it was
left; **Continue the backup** on Home, in the session pane, on the key's
details and on the wallet's card opens the backup that keeps the key.
**Open:** a Krux code made here is not read back after a lock.

### 19.1 Which wallets take it

The short path is taken by default when every one of these holds; any
other wallet opens on the board as today:

- one key, made here or restored, its seed here;
- backed up as words (Create's backup form Words, not codex32 shares);
- its seed alone gives the wallet back (`Shape::needs_description` is
  false: account 0, one plain key);
- no BIP-39 passphrase (with one, the plan has a second place and a
  passphrase item, §10.3 and §17.19);
- no vault brought in before the keys, and no saved plan for the wallet
  (a saved plan opens as it was saved).

A multisig never takes it: its plan needs a place per key and the
description at each, which is the board's work. A key backed up as
codex32 shares never takes it: its standard way is a string per place
(§17.21 item 13), which is not one copy of words. A person who wants the
board from the start presses **Make a backup plan** on the first
screen of the short path: one press.

### 19.2 Screen by screen

The way in is unchanged: Make the wallet, then Check, whose **It
matches** opens the backup in the same press (and Restore's **Back up
this wallet**). Where §17.21 item 2 opens the board, a wallet of §19.1
opens on the checklist instead, with the plan already made as Paper only
(as **Make the checklist** makes it from the board). Back up's step
cards (wide) or pages (small) are the checklist's, as today.

1. **Make a copy.** The copy item of §10.2 (`Item::Copy`), first half:
   its body **Show the seed** and the words' grid as today. Beside
   **Show the seed**, **Show the SeedQR** and a text button **Blank
   template**, which opens the templates item's line ("Print 1 from
   Faraday Starter: Blank templates, 12 words, words") as a sheet with
   **Close**; nothing is pressed to pass it; where the column is narrow
   they wrap as a button row does. A fourth action, **Krux code**
   (where the seed is one a code can be made of, `docs/KEF.md` §6),
   adds the board's paper Krux code to the plan at the one place (step
   3). **Show the SeedQR** is the
   board's SeedQR answer made from here: the plan keeps the seed's
   SeedQR beside its words at its one place (Paper only with the SeedQR
   added, so `Ready::is` no longer reads it as Paper only; saved when
   pressed), the seed is shown, and above the words the copy item's own
   SeedQR block is drawn (`seedqr_block`, one block for both screens):
   Standard or Compact SeedQR, the ruled grid to copy by hand, and for a
   seed in another word list than English the board's line that SeedQR
   is for English words only. No item is new: the check is the board's
   (§17.24), the words typed back and, where a camera is listed, the
   drawn grid scanned; the foot's **Done** and the match's completion of
   the plan read the copy item's own done, so with a SeedQR they wait
   for both; while the SeedQR shows, its button reads **Hide the
   SeedQR**, as **Show the seed** reads **Hide the seed**. Under the
   item, one row, **Make a backup plan**.
   The foot is **I wrote them down**, filled, offered once the seed has
   been shown; it hides the seed and moves on.
2. **Check my copy.** The same item's second half: the typed check of
   `docs/WALLETS.md` §13 (whole seed typed back, words or four-letter
   prefixes, compared when the last word is in, "Word 5 differs from the
   seed"). **Show the seed** goes back to step 1. A match completes the
   copy item, as it does today, and dates the copy where a vault keeps
   the plan (§18.3; with no vault, held in memory and nothing dated, as
   today). The foot reads **Done** once matched, or **Next** where the
   plan holds a Krux code.
3. **Krux code** (only after **Krux code** was pressed on step 1). The
   board's paper Krux code (`Item::KefCode`, a `What::Written` Krux code on Paper,
   `docs/KEF.md` §15.1) kept at the same one place as the words, no
   stick and no stick lock. The card is the board's own form
   (`kef_code_block`, one block for the item and the card): its
   passphrase asked as the board asks it, the code made, drawn to copy
   onto paper by hand and checked by scanning the drawn copy back where
   a camera is listed, by the board's rule where none is. The card has
   no **Not on Paper**; Change the plan has it. The foot's **Done** and
   the match's completion wait for every item the short path holds, this
   check included (`Item::Copy` and `Item::KefCode`, each by its own
   done). The card is drawn once reached.
4. **The end card.** `wallet_done` with Back up's variant: "Backup done
   · {wallet}", the plan's three checks as a strip, the wallet's chart,
   **Show wallet QR** as the filled button, **Open the wallet**, **Change
   the plan**, Lock and Power off. One row is added on the short path:
   the wallet's first receive address ("First receive address · 0/0",
   pressable for its code, as on the wallet card): the key is released
   at step 2, so this is the first screen that may show it. Where a key
   of the wallet is still held for its backup (no copy of its passphrase
   in the plan, another backup not yet written), the row is not drawn and
   no code of the address opens (F31). Today's end
   card draws no address; this row is an addition. The one copy is read
   from the checks strip as it is today (§19.4).

The two items are one checklist item split over two screens; no new item
is made, and the full checklist shows it as one item, done. Leaving the
short path between its two screens and coming back opens on the screen
left: on step 2 if the seed was hidden by **I wrote them down**.

### 19.3 Make a backup plan

**Make a backup plan** opens the board exactly as a new plan opens it
today (§17.21 item 1, §17.25): read-only with Paper only selected, the
ready plans, **Add watch-only software** and **Customize backup**. It is
the board's Change the plan (§17.21 item 11), so everything it offers is
there: a vault, Two vaults' second place, SeedQR, Seed XOR, files,
envelopes, the public files and watch-only software. From it, Continue
and **Make the checklist** make the full checklist of whatever plan
stands, with what the short path did already done; nothing is asked
twice. Kept as Paper only after step 2's match, the full checklist reads
Templates, Copy seed by hand and One envelope per place, all three done;
pressed before the match, the copy and the two presses are still to do,
each as today.

The row is offered on both short-path screens and, as **Change the
plan**, on the end card. Pressed after **Show the SeedQR**, the board
opens on the plan with the SeedQR kept. Once pressed, the wallet's backup is the board's
for good: coming back to it opens the board or the checklist as left,
never the short path again.

### 19.4 The one copy

Paper only for a single key is one place. The plan's own check reads it
("Any one place lost: No: a single place", §17.19), today in the muted
tone as a fact, not a warning. The short path's end card shows that
line in its checks strip, in the same muted tone, and adds no line or
action of its own for it. A second place is the board's: **Change the
plan** opens it, and it offers one for a single key only by a ready
plan (Two vaults) or a vault's stick, since + place stops at one place
for a single key with no passphrase (§17.19). Neither the tone nor the
cap changes.

### 19.5 Paper only's items on the short path

Today's checklist of Paper only for a single key (`plan::checklist`):
Templates, Copy seed by hand, The wallet sheet, One envelope per place,
and Write to sticks (the sheet's PDF to a stick of public files, which
takes the lock). On the short path:

- **Copy seed by hand**: kept, as the two screens of §19.2.
- **Templates**: moved to a text button beside the words. People write
  the seed as they wish; the template is printed on the online computer
  and the device makes nothing for it (§10.2), so its press only says it
  was done. Step 2's match records its press, kept with the wallet's
  backup record as §10.2 keeps it, so the item reads done on the full
  checklist.
- **One envelope per place**: not asked. One place is one envelope, and
  the item is a press that checks nothing. Step 2's match records its
  press the same way. On a full checklist of more places both stay
  presses, as today.
- **The wallet sheet and Write to sticks**: not on the short path. For a
  wallet of §19.1 the seed alone gives the wallet back and sees its
  balance (`sees` for one key), so the sheet changes none of the three
  checks; and it is the only thing that brings a stick and a lock into
  Paper only. The plan records Paper only for this wallet without the
  sheet at its place (§19.6). The sheet is one press away: the end
  card's chart, the wallet's sheet, **Print the wallet sheet again**
  (`docs/WALLETS.md` §11), or the board's Wallet description chip.
- **Show the descriptor to the software**: not in Paper only (it comes
  only with **Add watch-only software**); on the end card **Show wallet
  QR** is the same code, a press away.

### 19.6 What the plan records

The short path makes the plan Paper only builds for the wallet
(`Ready::PaperOnly`, `Answers::preset(shape, Preset::Standard)`), with
one change for a wallet of §19.1: Paper only keeps the seed's words alone
at its one place, without the whole description. This narrows §17.6 item
1 for these wallets on the board too, so the board's Paper only and the
short path's are one plan, and `Ready::is` reads the short path's plan as
Paper only. The plan record is saved when the checklist is made, as
today (`docs/WALLETS.md`, The Backups screen). So the Backups page lists
the wallet with its one place, Checked once the typed check matched, and
Change the plan opens the board on that plan, both as for a Paper only
plan today, and neither changes.

### 19.7 Holds, the idle lock and leaving

- **Back up before you receive.** The hold of `docs/WALLETS.md` §13
  ends when every item but Write to sticks is done. Step 2's match
  completes the copy and records the templates' and envelopes' presses
  (§19.5), so the checklist is complete at that match: the key is
  released there, as today, the release toast names it, and the end
  card, the address and the idle lock follow from the checklist as they
  do now. The check that releases it is unchanged: the whole seed typed
  back and matched.
- **The idle lock.** From Make a new wallet begun until the backup is
  done there is no idle lock (`docs/FLOWS.md`, Lock; F58), and the
  sidebar says "Auto-lock off until backed up". On the short path
  the backup is done at step 2's match; the idle lock comes back then,
  with no change to the rule.
  A plan changed by More ways keeps today's rule (the lock step, where a
  stick is written).
- **Leaving half way.** Back, Escape or the sidebar leaves as from any
  checklist (§5): the state is kept, the key stays held, the idle lock
  stays off, and Make a new wallet, the key's page and Home read
  **Continue the backup**, which reopens the short-path screen left. A
  lock or power-off before step 2's match wipes the key with Create's
  state, as today.

### 19.8 Decided (owner, 2026-11-17)

- **The wallet sheet.** Paper only keeps the words alone for a wallet
  whose seed alone gives it back, on the board too (§19.5, §19.6). Not
  taken: the sheet kept with its PDF For the stick and Write to sticks
  behind More ways; the sheet and the lock kept on the short path.
- **The one copy.** §17.19's muted fact, nothing added (§19.4). Not
  taken: a warning line with an action to add a place; lifting the
  single key's cap of one place.
- **A KEF encrypted backup from the first screen.** Built, on paper
  (owner, 2026-11-18): the board's paper Krux code at the one place,
  offered from step 1 as **Krux code** and made, shown and checked on a
  third card as the board does (§19.2 item 3). Not taken: a file on a
  stick (it would bring back Write to sticks and the lock of §19.5), a
  route to Tools' KEF tool.
- **The check.** Step 2 is the typed check, the one §18.3 dates, and the
  SeedQR's scan once **Show the SeedQR** was pressed.
  Make a new key's quiz (four words to pick from per position) is not
  offered beside it.
- **Which wallets.** A key with a passphrase opens on the board (§19.1).
  Restore's Back up this wallet takes the short path as Make a new
  wallet does.

### 19.9 Material and the flow rules

The two screens follow the checklist's item cards (DESIGN §4.13, the
foot's one filled action, Continue or Done); **Blank template** is a
text button and its sheet a Material bottom sheet (DESIGN §4.16). The
flow keeps `docs/FLOWS.md`'s rules: one action per foot, leaving keeps
the state, nothing explains on a working screen. **I wrote them down** is a press that checks
nothing, as Make a new key's of the same name; it only hides the seed,
and the item passes only on step 2's match. No check is done for the
person: the two presses recorded at the match (§19.5) check nothing on
the full checklist either, and the typed check is the one check (with a SeedQR, its scan too).

### 19.10 Security

- The words are still checked: the copy item passes only on the whole
  seed typed back and matched, as on the full checklist.
- Nothing the device refuses is accepted: the plan is a plan the board
  makes, and what it holds back (a key made here, until its copy is
  checked) is held back the same.
- The seed is shown no more often than today: once, on step 1, by **Show
  the seed**, hidden by **I wrote them down**, **Hide the seed**, the
  typed check opening, leaving and a lock, as the copy item hides it now.
- The one place reads on the end card as the plan's check reads it
  everywhere (§19.4).
