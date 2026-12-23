# Flows

**Kind:** Spec
**Open:** F358's endings: Done still goes to where the flow was opened from or to what it made, and no flow called by another is told apart; F357's endings: no row is marked where a key, wallet, PSBT or file arriving lands (but Home's Scan's: a seed, a wallet description or a PSBT it reads lands on Home with its row marked Just scanned, F356), the stick is asked out by the Pull sheet only for New key, a wallet's making, a vault page's presses (Unlock, Create, Load, an entry's form, a GPG key's), BIP-85's Load and Check a seed's Type the words and Scan a SeedQR (Home's Unlock, Add a key, the other scans and a read card's way over still dim or say a line), a refusal of work under way comes as a toast, and a key typed or scanned in from Tools (Add a key, Home's Scan) or made as codex32 shares (its own Made card) ends with no Make a wallet or Another, and the result card of a key made here shows no name (`main` called it "Key {n}"; next's key add gives it none); the one Your choices and the one question a step of F351 (the Keys card of Make a new wallet and the other cards below that stack choices already made, defaults and several questions are still as `main` draws them: `docs/FLOW-CONTAINER.md` §8.1 lists each flow's questions, one a step); main's text, not yet checked against next's features (except New key's result card, Check a multisig setup, the stick visit's settings row and Restore's vault question asked first, a description begun from Files, Home's scan or a move included, and the ways a spend brings a key not here): the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.

Every flow, where it starts, and where it leaves the person.

The rule this file checks: **no flow ends on a dead end.** Each one
finishes on a screen that shows what happened and offers the next thing a
person would do. Where a flow cannot go on (no vault open, no file in
Files, a stick still attached), it says what is missing and offers the way
to get it.

`docs/DECISIONS.md` holds the decisions; `docs/VAULT.md` the vault format;
`docs/QR.md` the scanner.

## Decisions this pass made

Each decision still in force is
stated below where it applies, tagged with its number ("decision 61").

## Words

**Keys, seeds, xpubs** (decisions 7 and 53). What is loaded and signs is
a **key**, named by its fingerprint; a **seed** is the words that make it
(words, a SeedQR, a share of one). An account's public key with its
origin, `[fingerprint/path]xpub`, is an **xpub**, and a wallet's
description is a **descriptor** (or its split sheets). No file name,
label or sentence calls an xpub or a descriptor a key; the test stick's
files are named `seed-…` and `xpub-…`. The lists of what is loaded say
Keys: Home's **Keys**, Files' **Keys with no wallet**, the Spend
tab's **Keys with no wallet loaded**, Restore's **Keys** card, counts
such as "2 of 3 keys here" and **Load 2 keys**. The words stay seeds:
Scan a SeedQR, I have the seed, "Key 1 seed", the seed sheet. A key
loaded with a passphrase is marked **passphrase** on its
tile on Home. A key's xpub is its own: **Its xpub**, "waiting for its
xpub file", **Scan its xpub** (decision 58).

**From the stick, For the stick** (decision 1). Files' two halves are
named by direction, **From the stick** and **For the stick** ("From the
card or stick", "For the card or stick" on the Pi), on Files, the On the stick card, the
sheets and every button; no screen says "Inbox" or "Outbox", which
remain the code's names only.

## Rules every flow keeps

**What loads a key asks for the stick to be pulled** (decision 8). Keys
load only with no stick attached, but nothing that loads one is shown
disabled for it: Add a key, Make a new key, Load this key, a Tools tile
that adds or makes a key, opening a seed from Files or a backup. Pressed
with a stick in, each opens a sheet, "Pull the stick to add a key" (or
to make a key, …), the stick's label, and **Cancel**. The sheet closes
the moment the last stick goes, and what was pressed carries on; Cancel
closes it with nothing done. It is the one ask for a stick in the way (F357 point 2):
Unlock, a scan and a read card's way over to a key or a share ask by it too, and
nothing is drawn dimmed, or given a line, in its place.

**Every scan waits for the stick to be out** (decision 9). A camera
frame may picture a seed, so the scanner opens only with no stick
attached: Scan, Scan a SeedQR, Scan a key, Scan your copy and a vault
entry's Scan, pressed with a stick in, open the same sheet, "Pull the
stick to scan", and the camera turns on once the stick is out. A stick
plugged in while the camera is on is held back, nothing read from it,
and arrives as any stick does once the camera is off (storage the kernel
shows before the disk process lists it is held the same way). Signing by QR
alone needs no stick.

**Whatever needs a vault leads into making or unlocking one, and back**
(decision 10). Where a flow needs an open vault and none is, its button
is **Make a vault** when no vault file is in Files, **Unlock {name}**
when one is, and **Unlock a vault** (the Vaults list) when several are;
never a disabled button or a line to go to Vaults. Create a vault,
opened this way, carries a chip at its head, "Then: {flow}", and its way
back returns to the flow. Making the vault leaves it locked: its Unlock
opens with the vault chosen, and the passphrase typed twice is typed once
more there, as the proof that it opens (F301). Unlocking needs the stick out: with one in, the Pull sheet asks first
("Pull the stick to go on"). Once unlocked, the flow is back on the step
it was on, with the vault's button live. The places: Tools' **GPG key**,
**Secure Boot keys** and **KeePass export**
("Make a vault first" / "Unlock a vault first" on the tile, pressable;
back to that category of the vault unlocked, or to Tools when the way
back is taken); BIP-85, the Lightning node key and the Silent payments
scan key (**Save into {vault}**); the secret sheet (a seed from the
backup's files item), which closes on the way, keeps its
secret, and opens again on return; the backup's vault items; Files (an
entries file, a file added to a vault); Vault contents with
none open; and Restore's seeds route, which offers Unlock only, as a new
vault holds no seed. Going back anywhere on the way, or leaving for
another page, ends it: a secret held for it is dropped, wiped, as Cancel
on the sheet does.

The one exception (F30, `docs/DEMO.md` §7.1): in Practice, an action
listed in DEMO §4 is drawn dimmed, with no reason, and
does nothing. It is the only action in Faraday dimmed for a condition the
person cannot change on the device. A Tools tile that leads to one of
these screens is not dimmed: "Make a vault first" and "Unlock a vault
first" still lead into the vault and back, and the screen reached shows
its Make action dimmed.

**A SeedQR asks for its passphrase after it is read** (decision 52).
Wherever a SeedQR (or a seed's words in a code) is scanned (Add a key,
Home's Scan, a slot of Create or Restore, the Spend tab's words) the
camera closes and the sheet, titled for what was read (**SeedQR read**,
**CompactSeedQR read**, **Words read**), shows the key it makes
**Without a passphrase**, "Key 2 of Savings" where a loaded wallet has
it, with **Use without a passphrase**, **Add a passphrase** and Cancel,
and for 12, 18 or 24 words **It is a Seed XOR part**, which opens Add a
key's Seed XOR form with them in (`docs/SCANNING.md` §6). A codex32
secret, which holds no passphrase, read at a slot of Create or Restore
loads on Add a key's codex32 form with no sheet and goes into the slot,
the flow on screen after. Add a passphrase shows **Passphrase** and
**Passphrase again**, the key they make once they match (**With this
passphrase**), and **Use with this passphrase**; two that differ load
nothing. With Restore's description known, a key that is not one of its
keys is said on the sheet, which stays for the passphrase to be typed
again. The words wait in memory, never shown, and Cancel or a press
beside the sheet wipes them. A key already loaded, or a vault's seed,
taken into a slot of Restore or the Spend tab with words and no
passphrase opens the same sheet: a vault may keep a seed apart from its
passphrase.

**Step cards** (decisions 16 and 34; `docs/FLOW-CONTAINER.md`). Every step flow is drawn by the flow container and shows only its current step's card, at one fixed place: no step past it, no finished step above it, no closed line and no **Change**. A finished step is a row in Your choices (the pane on a wide layout, the top app bar's button and its sheet elsewhere), a press on it opens the step, and a later answer is kept while it still fits an earlier one changed (and asks first where clearing the rest would lose work the person did, F351). Your choices is one list from the first step to the end and nothing replaces it, a pick of a loaded key included, which stands in it under the choices made; each card asks one thing and each answer is a row (F351). The card's head reads "Step n of m", or "Step n" while the count is not known (Sign a transaction, Back up, Restore, Spend from a backup). Back up's checklist, a list of independent items, is its first card: each item is a row of Your choices and opens its own card; an item that waits on an earlier one takes no press and reads "After {the item}"; an item that can be done now reads "To do", never "Not chosen yet". A card that asks one thing moves on at the choice (F103). Make a new wallet opens on its Vault question, "Use a vault you already have on a stick?", always asked, with nothing ticked and no way on until a row is pressed, and only that card shows until then (Kind, and for a single key New key's first question, Words or Shares, start the same way on `main`'s order: neither ticked, no way on until one is pressed); **It matches** on Check
opens Back up in the same press, except for a wallet made to move
another's money, which stays on Check, whose foot has the spend of the
old wallet's coins; a Tools tile that ticks a
kind opens the card after it. New key opens on its first step, whatever
opened it.
A card that asks one thing (a kind, Yes
or No, a format, a size) takes the choice and opens the next, and a
press on the option already chosen does too (F103); **Continue** stays
under a card whose one entry is several values (a pair of steppers, ticks, typing) and where the
press is the act.

**Back within a flow** (F104). In Restore, Sign a transaction, the Spend
tab, Sign a message, Create a vault, BIP-85, Convert a seed, Silent payments, Vanity,
Make a new wallet, Back up a wallet, the backup flow and Check a signer,
Back opens the step before the open one with its choices as they were,
and the way back is named after it; Back from the first step leaves the
flow as F77 says. A running step (a vault being made, a search under
way, a stick being written) takes no Back. Once a wallet is made from its seeds or
from Make a new wallet's keys, or a key here
has signed, or a MuSig2 round is open here, Back goes back no further
than the step after it. Leaving is one act: the arrow, Escape and the
mouse's back button do the same on every page (a sheet's Cancel, the
guide pane's close, else the page's way back); Escape in a field that
has focus drops the focus first.

**Krux code** (planned; `docs/KEF.md` §15.2): a Tools tile, not a calculator, that
seals a typed text, a loaded wallet's descriptor or a loaded key's words (12 or 24
English; the only such key is chosen at once, several by name and fingerprint, the key's
BIP-39 passphrase not in the code) as a Krux code.

**Convert a seed** (`docs/SEED-CONVERSION.md` §6). Tools' tile opens From, the
loaded keys, the open vaults' keys not loaded and **Add a key**, which returns
here; a vault's key, pressed, loads and stays loaded, as under Make a new
wallet's Keys; with one key loaded, To opens on it. A key shown on its chart
sheet or on Explore has **Write it in another form**, which opens the flow on
that key, To open; a Result ends with its next step (Save), **Another**, which starts To again on the same key, and Done, which returns to the screen it came from. To lists the
master seed in hex and the xprv, and for a key of words the words, SeedQR,
CompactSeedQR, hex entropy, word numbers (`1 (0)` a line), 4-letter starts and
Seed XOR parts (English words only); for a key of seed bytes the SLIP-39 1 of 1 and k of n (16 or 32 bytes; 64
bytes dimmed) and codex32. Seed XOR, SLIP-39 k of n and codex32 open a Settings card between To
and Result (Parts; k and n, or SLIP-39's groups, groups needed and each group's shares needed and made, a plus that would need more randomness than one press can be given disabled and doing nothing; Make; with no randomness ready a toast says so), a codex32 set of 2 or more taking a new identifier on each Make,
and their Result is a set: one eye, the parts numbered, Check my copy against
every part (a SLIP-39 set of groups says which group), Save all shares, one file each, with one warning for the set and every part its own file named for its number and the count (`-1-of-3`), never into a vault; Practice dims Seed XOR
and SLIP-39 k of n and goes from codex32's secret straight to Result;
SeedQR and CompactSeedQR for 12 or 24 words only; a key on another list is
offered the words, entropy and numbers, with a **Word list** fact on the last
two, and a key with no words none of them. A press under To works out
the value, on the tick after a frame (a code is scanned back before it shows), and Result opens with it masked, its
Facts, **Check my copy**, **Save as a file…** and **Done**; a code's Result
has the code in place of the text, no Check my copy, and Save writes its
picture, labelled as the backup's SeedQR is. Check my copy takes
the copy typed back, as dots, and on **Compare** or Enter says whether it
matches (word numbers on the 1 to 2048 numbers alone, or every pair as shown, its two numbers agreeing); a difference wipes what was typed. **Save as a file…** opens the Secret
out sheet (`docs/DESIGN.md` §4.10) with the value alone, and nothing is written
until the sheet is answered. Both work in Practice, whose keys are public seeds.
A dimmed row under To takes no press. Cancel drops the value and what was
typed; a page left keeps them, off the screen, until a lock (A13).

From also has **A SLIP-39 set** (`docs/SEED-CONVERSION.md` §8): an entry for one
share at a time, held with Enter or **Use this share** (a refusal names its
reason and adds nothing), under it the set's identifier, the groups needed and
per group the shares needed and the numbers typed; **Start again** forgets
them, and **Continue** opens To. Practice and an attached stick refuse it.
To then offers **Add a share**, **Replace a lost share** and **Rotate the set**,
each dimmed with the shares or groups it still needs until the set allows it.
Add and Replace open a Settings card of the group (where several have a quorum)
and the share number, 1 to 16; Rotate's has per group a count of shares lost or
exposed, then a press for each typed share destroyed and one for all the
others held, then the shape of the new set. At the count's limit the card says
the set may be in other hands and offers nothing to make. The Result is the
share or set, with no Fingerprint. The held set and the shares made drop on
leaving the flow, on choosing a key as the source and on lock.

**Mouse and typing** (decision 47). On the desktop the mouse's back
button does what Back does (F77, F104: within a flow the step before,
else the screen seen before, as it was seen; a sheet's Cancel over a
sheet; Escape does the same), and its forward button opens
again the step or screen back left, as it was left, until anything else
is opened. In a line of typing (typed text, a masked
passphrase, New key's box of rolls or flips) a press puts the caret
where it lands, a drag selects what it goes over, Shift with a press or
Left and Right extends the selection, and a second press selects all;
Backspace and Delete take the selection, a character replaces it. In
dots a selection is by position; nothing is copied out of a masked
field. Rolls or flips deleted in the box leave the key's entropy with
them. An empty BIP-39 passphrase field (New key's Key card, Create's Add
a passphrase, Add a key) shows a **No passphrase** pill at its start,
with the caret after it while focused; a vault's passphrase field has
none.

**The time first** (decision 58). GPG and Secure Boot ask
for the time first where TOTP codes does (`docs/TOTP.md` §1.3).

**Results end with Done.** A flow or tool that gives a result ends it with
**Done**, which lands on Home with what the flow made marked (F358; a result that made nothing,
with nothing marked), with **Another** beside it where the tool can be used
again: Nonce check (**Another** reads a file by the camera), Decode a
Lightning invoice (**Another** empties the field) and the Spend tab's last
page, which has **Done** (Home, the signed PSBT's row marked), **Lock**, **Power off** and **Start over**.
**Start over** asks as Cancel does once a step of the spend is done.

**Finishing goes Home; backing out goes back** (F358). Done (`Ending::Finished`) lands on Home,
what the flow made marked there; Cancel and Back from a flow's first step return to the screen
the flow was opened from. The kernel's navigation decides both, never a flow. A flow called by
another for something it needs (Add a key from a slot, Make a vault or Unlock with "Then: {flow}",
New key from Make a new wallet) ends back in the flow that called it, on its step, with what it
made in place; only the outermost flow's Done goes Home. Add a key records its opener every time
it opens, from Tools, Silent payments, Decode, Home's Scan or a wallet's page as from Restore or
the Spend tab: a key left returns there; a key added returns to a calling flow, else Home with
the key marked. New key
opened on its own has **Cancel** once something is entered and the key is
not locked in, with the question a slot's has. New key pressed again over
one that holds entries asks the same question before they go. A stick in
the way of New key opens the Pull sheet, not a toast, and New key opens
once the stick is out. A making's entries and its working count as
secrets: with a stick in, a making open already takes no entry and draws
neither the entry just made, the strip, Words so far, the word list nor
the words made, and they come back once the stick is out.

**What arrives is marked where the person lands** (F357 point 1, F356). A key, a wallet, a PSBT
or a file that comes into the session, by any way (New key, Add a key, a vault unlocked, a stick's
import, Load from Files, Restore, Create, a scan, a Transfer), ends on Home (F358), or in the flow
that called the one it came by, after any result card the flow gives, with its row marked in the
session pane there: "Just
scanned" after a scan, "Just added" after any other way (`docs/SESSION-PANE.md` §1).

**A refusal shows where it was pressed** (F357 point 3). A press that does not happen, refused
before the work or failing after it began, says so on the screen or sheet where it was pressed,
which stays open; a toast says only that something happened or came while the person was
elsewhere. No refusal goes to a screen that is not on.

**A tool with nothing to work on opens.** Explore, BIP-85, Vanity and
Silent payments, pressed with no key loaded, open on their Key card (Explore on
its page) with **Add a key**, as Convert a seed does, never a toast
("Load a key first"). Add a key returns to the tool, which keeps what it
held; a key loaded there is chosen on Explore, and chosen by a press on the
others. BIP-85's **Load as a key**, pressed with a stick in, opens the Pull
sheet, not a toast, and ends on the result with **Make a wallet with this key** and
**Explore**. BIP-85's value stands in its field with the eye at its end,
not a Show button.

## Sidebar

**Check** stands right under Home, on the rails and first on the small
panel's Home menu (F255; `docs/DESIGN.md` §5, Check). **Learn** follows Tools (decision 13); the small panel's Home grid
carries it. The sidebar's status block carries the session, Files and
the sticks, which open Files on the stick; its **Files** entry opens Files
and says in plain words what the files are: **n files from the stick**
(brought in), **n files to write to the stick** (waiting to be written)
or **0 files**. There is no strip of stages.
The mode shows only as an off-mainnet pill that opens the
mode sheet (decisions 14 and 33; F81): no coloured bar along the top on
a test network; the sheet is also Settings' Mode row, the only door on
mainnet.

## Files

**One Files screen holds what came from the stick, what goes to it and
the stick itself** (decision 1, F235). Every file copied in carries the action that uses it: a
PSBT **Sign in Wallets** (a signed PSBT no key here is left to sign,
and a finished transaction, **Nonce check**: see Nonce check below), an
entries file **Import into a vault**, a vault file **Unlock**, a received
file **Show as QR**. Both halves are emptied at power-off. Each half
scrolls on its own, with its own scrollbar, under the pointer (decision
55). A `BOOTX64.EFI` carries no action there: it is signed from its
key's page in the vault (**Secure Boot** → **Owner keys** → **Sign or
check an image**).

**For the stick fills itself** (decision 24). A public file a flow makes
goes For the stick the moment it is made: the signed PSBT and the
finished transaction at Finish (once Review is gone through for that
PSBT, also when it was signed elsewhere), the PSBT with this pass's signatures
while more are needed, the backup checklist's template, sheet or shares
and public files when the checklist is made (made again when the word
count or the shares change), a GPG public key or signature (a revocation
certificate is a secret and goes through the secret sheet, F32), a
signed message, a sealed vault at lock. No button puts a file out: the
row reads "For the stick" with **Remove** in its ⋮, and after a Remove
the flow's button makes it again. Finish's button is **Lock and write to the stick** while a file waits: the lock keeps the files, the stick that was in (or, with none in, the one **Import and sign** brought the PSBT from; with neither nothing is written by itself) is written with those files only and read back with no trip through Files, any other stick has the ordinary visit, and a lock that is not this one writes nothing, and the page ends on **Sign another**, **Lock** and **Power off**. A stick holding one PSBT offers **Import and sign** it, which lands on the review. The secret sheet stays the one way a
secret goes For the stick.

**A write leaves a receipt** (decision 25). When a write to the stick is
answered, what it sent leaves For the stick and becomes the receipt,
shown under For the stick as "Written to {label} at {time}" with a row
per file, "verified" or why not. It is kept across a lock until
power-off and replaced by the next write; nothing on it is written
again. A vault written stays in Files as the stick now holds it. With
nothing loaded, Home leads with "Written to {label}" and the file names,
opening Files; a backup checklist item counts a file on the receipt as
done.

### A ⋮ on every file; Rename (decision 61, F54)

Every file row, in Files, keeps the one action it
is for as a visible button and puts the rest behind a ⋮ at its right
end, as the backup board's chips do (`docs/BACKUP-FLOW.md` §17.20: a
popup under the ⋮, the sheet on the small panel, keyboard reachable, a
press outside closes it).

1. **Files, both columns.** The visible button is the row's main
   action: Sign, Unlock or Contents, Load the wallet, Load this key,
   Import into the vault, Decode, Check the signature, Add to
   signatures, the shares' restore, Make PDF for a
   sheet From the stick, Add to vault where it is the only action. The
   ⋮ holds, in this order and only where the row has them: **Add to
   vault** (where it is not the visible one), **Show as QR**, **Make
   PDF** (For the stick), **Check a signer** (a PSBT's row and a
   finished transaction's row, after **Show as QR** where it has one;
   `docs/SIGNER-CHECK.md` §11.2) and **Decode** (the same rows, in both
   halves: the transaction the file holds), **Sign this message** (a text
   file, while a single-key wallet is loaded) and **Check an address** (a
   text file), **Check this setup** (a wallet
   file of more than one key, after **Show as QR** where it has one;
   `Screen::MultisigCheck`, Check a multisig setup), and for a wallet file
   the flow takes **Back up** (only while its wallet is loaded: the wallet
   decides, not the file's name) and **Spend from backup**; a wallet file
   whose wallet is loaded has no **Load the wallet** and no **Add to
   vault**. **Unlock** is the menu of a locked vault file, not while a
   stick is attached. **Rename** (For the stick only),
   **Details**, **Remove**. There is no visible **Remove** button. A row with no main
   action shows only the ⋮. A vault action (Add to vault, Import, Sign
   with key) is not shown, as a button or in the ⋮, while no vault is
   open; the vault's own row keeps its Unlock (F60).
   A PSBT that is refused when **Sign** reads it (not a PSBT, silent
   payments, another network) is not a toast: the row's Details sheet
   opens and names the refusal under **Not opened**.
2. **Rename, For the stick.** A popup, "Rename {name}": a field holding
   the name before its extension, the extension shown fixed after it
   (`.kdbx` for a vault; every file keeps its own), and **Rename** and
   **Cancel**. Refused, with a line in the popup and Rename disabled: an
   empty name, one starting with a dot, `/`, `\`, `:`, `*`, `?`, `"`,
   `<`, `>`, `|` or a control character, a name over 255 characters with
   its extension, and a name another file For the stick has, ignoring
   case. Spaces at the ends are dropped; the name unchanged leaves Rename
   disabled with no line. The new name is the one the next visit writes
   it under; the stick's **Already on the stick** sheet then works as
   usual. A vault For the stick whose same vault (by identity,
   `docs/VAULT.md` §6) is on the stick under another name is written over
   that file and the file takes the new name (or `name-2.kdbx` where
   another file has it); otherwise a vault written over its same vault
   keeps the name the stick has for it. Renaming a vault's file also
   renames the file the open vault seals back into. Renaming a vault's
   file never changes the vault's own name (the open vault's
   **Rename**), nor the reverse.
3. **From the stick has no Rename**: its files are Faraday's copies of
   files on a stick, renamed on the stick itself (item 4).
4. **On the stick (its card in Files).** Every file row Faraday lists has a
   ⋮ with **Rename**, **Delete from the stick** and **Details**; the
   computer's own files (decision 54) and the settings file have none.
   **Rename** is the same popup, renaming the file on the stick in place:
   the disk process renames its directory entry, lists the stick again,
   and Files shows "{old} renamed {new}", or why not. Refused, nothing
   written, where the name is on the stick already, ignoring case:
   "{name} is already on this {stick}"; where that file is the same vault
   by identity, "{name} on this {stick} is this same vault" (one copy is
   deleted first). The popup checks only the name's form; whether the
   name is taken is the disk process's answer. **Delete from the stick**
   opens the Delete files sheet (decision 54) with this file alone
   chosen; a vault file there needs the hold of decision 4. The **Delete
   files** button stays, for many files, the free space and the whole
   partition.
5. **Details**, a sheet: the name, what it is (the row's kind line), its
   size in bytes, and its SHA-256 in groups of eight, two lines of four;
   nothing to press but Close. For a file on the stick the disk process
   hashes it and only the hash reaches the app ("Reading…" until then,
   "Not read: …" over 18 MiB).
6. **Names elsewhere.** Backups and the backup flow name a copy by the
   file it was written as; a copy renamed on the stick is named anew from
   the next read of that stick, which the rename itself is.

## Public and secret

**Public and secret leave by different doors** (decision 6). Every file
on its way out is public (anyone may read it: descriptors, wallet files,
account keys, PSBTs, certificates), sealed (a vault or an encrypted
backup) or secret (anyone holding it can use what is in it). Public
files go For the stick as they are. A secret goes into the open vault by
default and leaves only inside the vault file; the one way For the stick
unprotected is the secret sheet, which names the file, what it is and
who can use it; its **Put it for the stick unprotected** opens **Save
without encryption?**, and only its **Hold to save without encryption**,
held to the end, lets the file out (F129). For the
stick lists the three apart, Public, Sealed and Unprotected secrets, a
stick visit tags each row, and an unprotected secret is not ticked for
writing until the person ticks it in Files. A secret let out this
way is marked as one whatever its text reads as (a node key, a child
seed's words), and the mark is kept across a lock. A seed's words file
is a secret by its kind. The code refuses a secret on the plain path For
the stick, so a new flow cannot skip the sheet.

A wallet's seed goes into a vault as a key record (`kind::KEY`, as
Vaults saves it), never a note; as a file it is the words or the SeedQR
picture, one picked on the sheet, behind its own acknowledgement
("anyone who copies the stick or sees this file can spend these coins"),
and never holds the BIP-39 passphrase. A seed's SeedQR never goes
through the QR sheet's **PNG for the stick**, which is for public
content. Seeds are copied by hand, each copy checked by its form (F29): a
words copy by typing the whole seed back as words with the seed not on
screen, a SeedQR copy by scanning the drawn grid (by typed words where
there is no camera); **Keep the words only** turns a SeedQR copy into
words by hand.

## New key and Add a key

Codex32's flows are `docs/CODEX32.md`: making shares (§6) is built,
below. **Type codex32 strings** (the codex32 form, on Start's Words card
and on the Add a key screen) takes one string at a time, typed on the
codex32 keyboard or scanned; each is checked at once, and one whose
checksum fails is named by its index ("Share C · checksum fails",
§8.1). The same string again is "Already in"; another at an index
already in shows both, their differing boxes marked, with **Keep the
one held** · **Replace it** (§8.5). A string is read as given: mixed
case is refused. **Check a string** on the form (§8.3) checks one
string typed or scanned: "Checksum holds" or "Checksum fails", what it
is, and whether it is of the set typed in; nothing is loaded or kept.
The form carries the error correction (§8.4,
`faraday/faraday-core/src/codex32_correct/`): the tick **Suggest
corrections**, off whenever the form opens, which puts `?` on the
keyboard; a failing string's one proposal, box by box, four to a page,
in place of the field; **I mistyped**, **The paper is damaged** and
**Unreadable on the paper**; the changed boxes typed again from the
paper, taken only on an exact match; "Repaired, not checked" under a
repaired string; and the key's mark ("Share entry corrected", "Share
repairs unchecked") kept by fingerprint for the session. **Scan a
SeedQR** takes a Codex32QR code and opens the codex32 form with it in
(§10.1). The Add a key screen's last form, **Krux code**, reads an encrypted code with
**Scan a Krux code** or **From Files** and asks its passphrase (`docs/KEF.md` §15.2); Check's
**Krux code** row opens it. What the code holds that is no seed goes where its kind goes (a
share or a codex32 string to its form, a master xprv to its form, a description to Home), and
what has no place here is named on the sheet (`docs/KEF.md` §6). Once a string of a split set is in, the form offers **Make the
rest** and **Add a share** (§8.1 step 2, §8.2); **Check a string** shows
its checksum worksheet's final row; and the mark's line stands beside the
fingerprint on Wallets and on New key's Key card.

**Make a new key is New key, opening on Start** (decision 60, F44); its top
bar reads **Make a new key** whichever screen opened it; the **Add a
key** tile opens the Add a key page instead, which takes a key held (words, a
SeedQR, codex32), in Tools and on Wallets start. New key's
first card is **Start**, open with no choice ticked (owner, 2026-10-29):
under **Make a new key**, **BIP-39 words** and **Codex32**, the same;
and under **Other forms** (closed) **Make SLIP-39 shares**. Opened on its
own (from Wallets or Tools) it lists only these ways of making a key:
a key already held comes in through **Add a key** (Wallets' and Tools'
Add a key, Home's Scan), never here. A Create slot, and a flow opened
on a form of a key held by a Tools tile, also list **Add a key you
have**, **Type the words**, **Scan a SeedQR** and **Type codex32
strings**, and under Other forms **Type SLIP-39 shares** and **Type
Seed XOR parts**; Your choices shows the choice ("Make a
new key · Codex32") until the key is locked in. Opened
for a single key's slot (F240) Make a new key offers only the Backup
card's form, **BIP-39 words** for Words and **Codex32** for Shares (not
**Make SLIP-39 shares** either), and the Start row of Your choices reopens the same list; opened for a multisig cosigner's slot
it offers **BIP-39 words** only (no Codex32, and **Make SLIP-39 shares**
is not offered there); in both, every way to add a key you have is
offered. On its own (Tools, Wallets) every way of making is offered
(`docs/CODEX32.md` §6.9). A key typed is Start · **Words** · Key, one scanned
Start · Key: Words is Add a key's form drawn by its own code (count,
boxes or keyboard, lists; the other forms' fields with **Add this one**
and **Scan a QR code**), whose Continue opens Key once the words are
whole with a checksum that holds or the parts are enough; Key shows the
words behind **Show words**, **Passphrase** and **Passphrase again**
(none for codex32), and **Lock in**, which loads the key as Add a key
does (not marked made here) and fills a Create slot, and leaves the
flow by itself, with no Words or Quiz. Make a new key on Wallets and
its Tools tile open with Start open and nothing ticked; New key from a Create
slot of a single key has Start answered by the Backup card, its answer a
row of Your choices, and opens on the next card (F103): a press on a choice takes it and opens the
next card, and nothing moves on before one is pressed. The Start row
reopens it with its choice ticked, where a press on a choice, the
ticked one included, moves on by itself. The SLIP-39, codex32 and Seed XOR tiles open with their
choice made, on the step after Start. The page is titled **Add a key**, and
**Make a new key** for a Create slot and from the Add a key screen's Make a new
key, which opens on the step after Start. The Add a key screen (Home,
below) stays for a key asked for by name: a slot's fingerprint, a
wallet's missing key, Restore's seed slots, a seed scanned from Home
or the Spend tab, and the Add a key buttons of Convert, Explore, BIP-85
and Check a signer, which return to the tool. New key keeps nothing when its screen is left, so it
has no sidebar row (Flows in progress). Opened from Tools, a key made, typed
or scanned in ends on a result card, not a toast: the key's name and
fingerprint, **Make a wallet with this key** (filled), **Another** (New key
again, from Start) and **Done** (Home, the key's row marked, F358); none of the key's secret is on
it. Opened from Make a new wallet or Add a key it returns there as before. *Built on next:* the
card is New key's last step, after the Quiz (Step 8 of 8, Back returns to the Quiz): a key made
here (BIP-39 words) shows its fingerprint and, where the key has a name, the name (a key made
here has none yet); **Make a wallet with this key** opens Make a new wallet with the key picked,
**Another** begins New key again on Start with nothing of the last held, and **Done** ends the flow (`Ending::Finished`, so it goes where
the kernel's navigation sends a finished flow, today where the flow was opened from) and drops
what New key held, as Make a wallet with this key does. *Not built on next:* New key from Tools
offers no key typed or scanned (Add a key and Home's Scan take those, and end without a card),
Make codex32 shares ends on its own Made card, and no New key is called by Make a new wallet (it
makes its key on its own Keys card), so the card has no called case yet.

**A key made on the Keys card** (F282): on a single key with Backup set
to Words, and on Key 1 of a multisig while no slot holds a key made here,
the empty slot holds the making in place of New key, opened with Keys.
Length offers 12 words · 24 words, neither chosen until one is pressed;
dice are the source, by the rolls that name the words, shown once a count is
chosen: the count still needed under Length with its bar, Typed or Buttons (the rolls start on Typed on a window of 600 dp or more, where a field press leaves the on-screen keyboard down, and on Buttons on a small panel; no other entry's start changes), the words so far with their bits and the checksum
row as New key's Entries card draws them, Undo and Clear;
**Make the words** shows the words masked, **Show words**, **Make again**
and **Add a passphrase**; then **Make the wallet** on a single key or
**Lock in** on a multisig, which fills Key 1 and leaves the card on Keys.
**Other ways** opens New key as above (This device, typed words, a SeedQR,
codex32, SLIP-39, the other procedures), asking first when rolls or words
are in. The making is New key's own state, so its gates are the same.
Rolls and words not locked in are dropped when Make a new wallet is ended
(Lock, Start over, Cancel, which asks first; a page left keeps them until a lock, A13) or its Kind or Backup
changes. An empty multisig slot with no making (Key 2 on, or Key 1 once
a key made here holds another slot) offers **Scan its xpub** first and
**New words** beside it, which opens the same making in that slot; one
making stands at a time, so opening it on another slot drops the first,
asking when rolls or words are in. An empty or waiting multisig slot also
offers **Type or paste an xpub**: a field under the slot takes the key,
read as Restore's cosigner box reads one and then as a scanned xpub is
(its origin, the wallet's path and its network); **Use this key** or Enter
fills the slot, and a bare xpub, a malformed one or one of the other
network is refused with its reason under the field.

**One question at a time in Make a new wallet (F351; the worked order is the owner's).** The two paragraphs above describe `main`'s Keys card, which stacks the account and its Change, the vault switch, every slot, the length and the dice entry in one card, and in which the loaded keys replace Your choices. On `next` the flow's main steps are **Vault**, **Kind** (with its Quorum for a multisig), **Keys** and **It matches**, then the backup plan, and each asks one thing.

- **Vault comes first and is always asked**, loaded keys or not: "Use a vault you already have on a stick?". The rule: if the person intends to use an existing vault as part of their backup, it must be loaded before any keys are loaded (or at the same time as them) and before a new key is created, because a stick's vault cannot be opened while keys are loaded. The keys can come from anywhere (a plain-text file, a QR code, typed, a vault, any way in); only the vault is bound. With nothing loaded a yes opens the vault there (stick, passphrase) and it stays open for the flow, its row naming it ("Vault: Family"). With keys loaded a yes shows a warning that a vault you already have on a stick cannot be opened now, because keys are loaded, so it cannot back the new wallet up. Its actions: each existing vault already open in Faraday as an answer; **Continue without it** ("Vault: none"); **Lock and start again**, which confirms first ("This clears the loaded keys and ends this flow"), locks, and opens Files with the stick pane waiting ("Waiting for {stick}", its line saying to insert the stick or card with the vault); once the stick is in and its vault unlocked Faraday resumes Make a new wallet by itself, its first row "Vault: <name>", going on from Kind with nothing else loaded. Back returns to the question. Restore asks Vault first in the same way. A new vault is not bound by this: the backup plan sets one up, `docs/BACKUP-FLOW.md` §4.8, and nothing about new vaults moves.
- **Kind** is the next question ("Kind: Single key", a multisig kind with its Quorum, "Quorum: 2 of 3").
- **Keys** is one main step in which each slot asks "Where does Key N come from?", the answer a row of the one Your choices ("Key 1: 1a2b3c4d"). The loaded keys (with the open vaults' keys) stand in Your choices under the rows made; the question's other answers are on the right: **Make a new key**, **Scan its xpub**, **Type or paste an xpub**, **Someone else adds it later**, and the other ways in. "Use a vault you already have on a stick" is no answer here: it was asked first. **Account** is a row at the head of Keys ("Account: 0"), a press changing it, and a path's standard form is one too. Once **Make a new key** is chosen the loaded-key list goes for that slot and does not come back for it; a multisig's next slot lists the loaded keys again, less those used.
- **A key made here** asks its questions one at a time on the right, the next fading in as each is answered: **Words or Shares** (New key's first question; it is no main step, and for a multisig slot Words alone), **Length** (12 or 24 words), **Source** (dice, coins, cards, this device, other ways), **Entry** (the rolls or the typed words), then the words made and **Lock in** (the passphrase "none" a default row); their answers are rows under the slot ("Words: 12", "Source: dice"), and once the key is locked in the slot's rows fold to "Key 1 · 12 words from dice · 1a2b3c4d", a press opening them. Changing Length after rolls were made asks first ("This clears the 23 rolls you made"). The step count counts Keys once.

*Not built on next:* all of it; the Keys card is the stack above and the order is Kind, Backup, Keys.

**A wallet's key stays in Make a new wallet** (owner, 2026-11-18). While a wallet is being made, no press and no event
leaves Make a new wallet for the separate New key flow. Every way of
putting a key in a slot that New key offers there (This device, the other
dice procedures, coins, cards, the camera, a mix, typed words, a SeedQR,
codex32 strings, SLIP-39 shares, Seed XOR parts, and Make codex32 shares
for a single key backed up as shares) is a step of Make a new wallet: the
same questions New key asks, one at a time, opened in Make a new wallet's own flow; their answers
are rows under the slot in its one Your choices, and they add nothing to its step count (F351).

- **Where it opens.** **Other ways** under a slot's making on the Keys
  card, **New key** on a slot (a single key backed up as shares, a
  multisig slot marked for later), the foot's **New key for Key N**, the
  Pull sheet's resume once the stick is out, the Discard sheet's reopen,
  and **Make the rest** or **Add a share** on the codex32 form typed for
  a slot. Each opens the key's cards for that slot inside Make a new
  wallet, never the separate flow. The Pull sheet resumes the press as it
  was made: Other ways opens the key's cards, not the card's dice again.
- **What it shows.** The top app bar reads **Make a new wallet**, as on
  the Keys card, and its way back is named after the step before. The
  column's first line names the slot: "Key 1", or "Key 2 of 3" on a
  multisig. While a share's codex32 characters are entered the bar reads
  where the entry stands, as New key's does (F146). The sidebar's Make a
  new wallet row stays lit, reading "Make a new wallet · Keys"; no New
  key title, row or navigation entry appears. On the phone-size window
  and the small panel the open card is the page, as for every step
  column: the bar's name is Make a new wallet, the strip holds the key's
  cards, and the rolls start on Typed or Buttons as on the Keys card.
  This is Material 3's full-screen step within a flow, under the flow's
  own top app bar; no step list is nested in another.
- **Nothing asked twice.** Kind answers what New key's
  Start would (on `next` New key's first question is Words or Shares, "Backup: Words or Shares" being no main step of Make a new wallet, F351): Start stands answered, its row in Your choices opening
  the list, which offers only the forms the slot may take (BIP-39 words on a multisig
  slot or a single key backed up as words; codex32 shares on a single key
  backed up as shares) beside every way to add a key already held. A
  length chosen on the Keys card is carried into Length, answered, its
  row in Your choices reopening it; Randomness opens with no way chosen, since Other ways was
  pressed for another.
- **Back, Cancel, leaving.** Back walks the key's cards back, then from
  the first one opened returns to the Keys card with every answer of the
  wallet as it was and the slot empty; the card's own making opens again
  there, as it does whenever Keys opens. **Cancel** in the bar is the
  key's, as F115 has it: it returns to the Keys card, asking first ("Discard
  this key?") only when rolls, characters, words or a passphrase would be
  lost. Rolls and words on the card are dropped when Other ways opens,
  asking first as now. Leaving for another screen (the sidebar, Home, a
  tab) drops the key's cards and keeps Make a new wallet as in progress;
  its row opens it on Keys, the slot empty. **Add randomness**, opened
  from This device, is a detour that returns to the key's cards, as it
  returns to New key.
- **Lock and the stick.** The person's Lock asks first and ends Make a
  new wallet as its Cancel does, the key's cards with it. A stick plugged
  in while something has been entered meets the lock sheet, as it does
  anywhere a secret has been typed; one plugged in before then opens the
  stick in Files and, once pulled, returns to Make a new wallet on Keys.
  A stick put in while a key is being locked in holds Lock in until it is
  out, as on the card.
- **An error** (words that do not load, the self-test gate, Practice's
  refusal, a frame refused) is said on the card it belongs to, and the
  person stays on it.
- **The key made.** Lock in loads the key as New key's Lock in does,
  marked made here, and fills the slot; on a single key it makes the
  wallet and opens Check, on a multisig it returns to the Keys card with
  the slot filled. The words, rolls and passphrase are New key's own
  state until then, and leave it only by Lock in into the session's keys
  (`docs/KEYS.md`): there is no other copy and no reveal of its own.

**Make a new key** (decisions 34 and 38, F103). Once Start has a
choice, Length opens, no count chosen; pressing a count takes it and opens
Randomness, and pressing a way opens the entry card, with no Continue
(a mix keeps its Continue: its sources are ticked first; SLIP-39's
Length keeps its Continue: its steppers are values). Length offers no
choice of SLIP-39: shares are chosen on Start, under Other forms, **Make
SLIP-39 shares**, which opens Length with the share counts. New key's BIP-39 cards are Length · Randomness ·
*entry* · **Key** for a Create slot, and Length · Randomness · *entry* ·
Key · Words · Quiz on its own (Tools, Seeds); SLIP-39 shares keep Length
· Randomness · *entry* · Check · Words · Quiz. For BIP-39 there is no
Check card: once the last entry is in, the entry card shows the counts
and the verdict ("Fair: no cautions", or each caution in `WARN` with
**Roll again**, or the source's word, beside the foot button; a caution
is not a refusal); this device's generator, the camera and a mix as a
whole show none. The foot button appears with the last entry and reads
**Continue** where the words showed as they came in, else **Make the
words**; for a Create slot a line under the words so far says Back up
shows them again. **Key** shows the words, for a Create slot
**Passphrase** and **Passphrase again** (masked, empty is none; unequal
ones lock nothing in), and **Lock in**, which adds the key under the
self-test gate, fills the slot, and on a single-key Create makes the
wallet and marks Keys and Check done. Lock in moves on by itself (F103): it returns to Create (on Back
up for a single key, on Keys otherwise) or, on its own, opens Words,
whose head shows the fingerprint, the source and the key text; the Key
card, reopened, shows **Locked in** and the fingerprint to read, with no
Continue. Length, Randomness and the entry card then open to be read
only. The Quiz's last button reads **Done**; on `next` it reads **Continue** and opens the result card, whose last button reads **Done**. On `next` (F351) New key's cards are the flow's questions, one a step, each answer a row of Your choices (Start, Length, Randomness, the entry), and the Key card asks one thing: **Lock in**, the passphrase "none" being a default row whose press asks the pair of fields; the words made stand on a card that asks nothing. *Not built on next:* the passphrase as a default row (the Key card holds the pair). A key added with a
passphrase is a seed with a passphrase to Back up's plan, which asks
where it goes.

**The roller** (F96, `docs/CODEX32.md` §5.6; Faraday Demo only, never
the stick, the Pi or the website). Beside the dice entry of every dice
way of the randomness step stands one die, drawn as the dice pad's row
(DESIGN §4.3, Dice roller): **Rolled by this computer** over it, **Roll**
beside it, and **Rolls per click**: **1** (the default) · **5** · **10** ·
**To the end** · a number typed. The pad and its entries stay for real
dice, and the person uses either or both. A click's values land on the
entries as presses would, from this computer's randomness (`fresh`), all
at once in the frame that shows the click; the die then tumbles a moment
(200 ms), not at all under Reduce motion (MOTION). The entropy line reads "simulated dice", or
"simulated dice and your dice" where both made the entries; the roller
makes no value a real die did not, and the flow is otherwise unchanged.

**Add randomness's dice** (and New key's Generator card's) offer **Typed**
(the default: a box showing the rolls, faces 1 to 6) and **Buttons**, as
New key's dice do, and the batch line reads the rolls and the bits they
hold if fair (log2(6) each, one decimal): "In this batch: 10 dice rolls ·
25.8 bits".

**Make codex32 shares** (`docs/CODEX32.md` §6, §7). Start's Codex32
opens the flow's own cards: **Scheme** (Length 48 · 74 characters; Split
2 of 3 · 3 of 5 · Other, with a threshold stepper 2 to 9 and a strings
stepper k to 31 · None, the secret alone, not offered for a wallet's key (F240); for k of 4 or more a line that
the booklet publishes no translation sheet for it), **Identifier** (four
characters typed on the codex32 keyboard, or **Suggest**; one used by
the strings typed in Add a key is refused), **Entropy** (Roll dice ·
Type the characters, the latter with the line "Characters from dice or
a worksheet, not chosen"), the entry, **Characters**, the top app bar
titled "Share A · character 7 of 26" while it is open (F146), **Worksheets**, **Strings** and **Strings made**. The entry shows
the booklet's sheets filling as each value is pressed: the share's
string in numbered boxes, the dice de-biasing sheet (five tracks, the
pairs, an equal pair struck and rolled again, the bits and the tree's
path to the character), and the checksum worksheet's rows that hold the
column being entered, or a translation worksheet chosen from the strip
(Share D, Secret); expanded windows side by side, medium stacked,
compact one panel at a time (Dice · Checksum · String) under the pad. A
press on a cell opens its working. Backspace takes back the last roll,
then the last character. Worksheets reads each sheet back whole, a tab
each, ticked once shown (on a compact window **Previous** and **Next**).
Strings shows each string in groups of four, or its Codex32QR code at 48
characters, to be typed back ("Box 17 differs") or skipped with a second
press. Strings made shows the split, length, identifier, fingerprint and
entropy, **Check on another device** (the fingerprint, the identifier,
the split and the sets to try), and **Lock in**, which loads the key as
a key made here and fills a Create slot; **Done** then leaves the flow.
A masked value's eye asks the device check, as every reveal does, and
opens nothing while a stick is in; a stick's arrival masks the values
again.

**Words typed** (decision 58). Add a key's words take a count first,
**12 · 15 · 18 · 21 · 24** above the boxes, 12 chosen; typing past the
boxes still grows them to 24; Clear starts the count over.

## Home

A search bar stands under Home's buttons on every window but the small
panel's menu: typing on Home lands in it, and the tools that match show
under it, each a button that opens as its Tools tile does and clears the
search; Escape clears it too. Nothing above the bar changes or moves
while a search is typed; only the results scroll, or the whole page
where the window is too short to leave room for them.

**Start** (decisions 11 and 50). Home carries no status cards: the
sidebar's status block carries them. On the wide layout the lead is a
card with one filled button, shown while something is under way or
waiting, the first job that applies: a spend under way ("Carry on"), a
backup not finished ("Finish"), a PSBT in Files ("Sign", after a lock
cycle too, decision 3), an import waiting (a card pressed whole, no button), what the last visit
wrote with nothing loaded ("Open"), a locked vault ("Unlock"), a vault
changed since it was written ("Write"), a stick attached and not yet
visited ("Files on {stick}", "Open"), a key no wallet uses ("Make a
wallet"). Under the lead each wallet loaded has a card with its name, one
line and **Sign**, which does what the wallet card's first button does;
the card opens the wallet on Wallets. While nothing is loaded, three like buttons with
their heading only stand in one row (one under the other where the
headings do not fit, and on the phone-size window): **Make a new
wallet**, **Restore an existing wallet** and **Spend from a backup**,
each pressed as a whole; once anything is loaded they are gone. **Backups** follows
once a wallet is known. Check is no tile on the wide layout: the sidebar
lists it (F255, F275). `docs/HOME.md` describes Home at each layout. Vaults has no tile: it is in the sidebar, the rail, the
bar and the Pi's Home menu, and Create a vault is on Vaults. A stick
attached and not yet visited leads Home as "Files on {stick}", opening
Files; Home has no Stick visit tile. Create,
Restore and the Spend tab opened from Home have **Home**
as their way back, and from Wallets, **Wallets**.

**Add a key** (type or scan a seed) is on Wallets and in Tools → Add a
key; Wallets' Make a new key and Tools' New key only make one (decision
60). The Add a key screen, for a key
asked for by name and a seed scanned from Home: **Scan a SeedQR** first, full width over the words (primary until a word is
typed, when **Add a key** is), a form (BIP-39 words, with the count
**12 · 15 · 18 · 21 · 24** above as many boxes, 12 first; SLIP-39
shares, codex32, Seed XOR parts), **Make a new key**, and "From a stick ·
plug it in" (with a stick attached, **Copy files in** → Files on the stick; a key
file copied in loads when the stick is pulled). **Scan** floats in the
bottom-right corner of Home on every panel → the scanner (with a stick
in, the sheet asks for it to be pulled first). Home's Scan takes
everything a scanner takes and sends it to its flow (F167; `docs/QR.md`
§2): a SeedQR, a CompactSeedQR or a seed's words go to Add a key and are
added as **Scan a SeedQR** adds them; a codex32 string (a Codex32QR
code's) or a SLIP-39 share opens Add a key on its form with the part in;
a TOTP setup code opens a new entry, filled in, in the open vault, or,
with none open, the read card offers **Unlock {vault}** (the code
carried through the unlock) or **Make a vault** (the code not kept); none of these goes into Files, from Home's Scan or any
other scanner (Files', Restore's, Create's, the Spend tab's). Transactions, wallet
files, account keys, signed messages and GPG keys go to Files and the
flow waiting for them, as before; from Home's Scan each ends on Home with its row marked, an answer
(a transaction decoded, a message checked) shown first (F356, `docs/SCANNING.md` §5.4); from
another scanner, where the next step is a press away (a transaction to decode, a wallet to load,
split sheets to restore, a message to check, text to save as a note or, with a single-key
wallet loaded, to sign as a message), the read card shows that press; a PSBT to sign read there
goes straight to its review, and an account key or a GPG public key filed gets **Make a wallet with it** or
**Restore from its paperkey** on the card from any scanner. A private key (an xprv, a WIF or a Nostr
secret key) and words that fail a BIP-39 checksum are named and never
filed, since Add a key does not take them; 24 words that are an LND
aezeed by its own CRC-32C show the read card with **Use in Lightning**
(Lightning node key, the words typed in). On Faraday Demo what Home's
Scan takes pasted is what it takes scanned (F75). Add a key's **Scan a
SeedQR** takes a seed, a codex32 string and a SLIP-39 share (each to its
form), and a form's **Scan** its own part, the other share form's (onto
that form) and a whole seed (to the seed sheet); either names anything
else by what it is on the read card, with the way over to the flow that
takes it ("A transaction to sign", **Sign it**; `docs/SCANNING.md` §4,
§5). The
Wallets tab carries **Add a key** last among its ways in, "Keys first,
wallets later".
A key added from Wallets with no wallet loaded lands on Wallets (from any
other screen it returns to that screen), whose card says
"Key 73c5da0a is loaded. No wallet uses it." with **Make a wallet from
this key** (Restore's Seeds card with the key in its slot: single key,
native SegWit, account 0 → **Make the wallet**),
**Start a multisig wallet with this key** (the
same card on a 2-of-2 multisig) and **Restore an existing wallet**.
Several such keys: one line each, the buttons on the one picked. Back
from the seeds card returns to Wallets with the key still loaded.

## Session

**Boot.** Firmware loads the system → the boot medium's data partition
listed, nothing of it read but each file's name and size (F130), nothing
of it in Files yet → Files, open on the import's list in the card where
On the stick stands (F328; a small panel: the On the stick tab; In Faraday
is headed "This session" while it is up; before F328 a sheet over Home,
decision 27, F60): "Read from {label}", the files counted by their names in one line ("1
vault · 2 PSBTs · 4 other files, by their names"), every vault and file
with a checkbox and what it is by its name ("PSBT, by its name ·
1.2 KB"), all ticked (a seed's file too), **Unselect all** / **Select
all** above them →
- the stick in, two lines say "Remove the stick when the files are in" and
  "A key from it loads as the stick is pulled"; the stick's own
  Import 3 files and Import and load are not drawn while the list is up
  and nothing is read before Import;
- **Import** (reads **Import and load any keys** while a ticked file's extension may hold a key (a vault is told by the listing's twelve bytes, VAULT.md 1.1, not by its name) and unchanged once pressed; disabled while nothing is ticked, and while the stick is
  out: "Put the stick back in to import") → the ticked files, and no
  other, read from the stick, a file over 18 MiB failing its read, a PNG as what its QR codes hold; the list shows them, "3 of 5
  files read", its ticks fixed → once all are answered, what they held
  comes in, with "Imported 1 wallet · 2 keys · 5 files" (and "· 1 not
  read" when the stick went first): the files From the stick, their
  wallets and keys through Files' loader (a seed of any kind, with the
  stick in, loads as it is pulled), the vaults into
  Files, locked → with no vault, Home, leading with **Sign {psbt}** when
  one came; with vaults, each in turn on the sheet: its name, "Pull the
  stick to continue" (Pi: "Pull the SD card to continue") while it is
  in (this step stays a sheet over Home, F328), then its passphrase field with **Unlock** and **Cancel** →
  **Unlock** → **Load from {vault}** (F62; none when it holds no wallet
  or key, or all are loaded): a card per wallet with its seeds there,
  the Keys card, each ticked from its Load at unlock (a vault of one
  wallet set to load at unlock and nothing else loads it without an answer,
  the sheet up until its seeds are loaded, and lands on it) →
  **Load {n} wallets and {m} keys**
  loads what is ticked (keys alone land on Wallets start; anything loaded already, a key from a file
  among them, shows Loaded and is not loaded twice), **Not now** loads
  nothing → the next vault, or, after the last,
  Wallets, on the first wallet loaded that can sign here, with "Savings
  loaded from vault.kdbx" (decision 43; Home when no wallet loaded); a
  wrong passphrase → stays, says so; **Cancel** → the vault stays in
  Files, locked → the next vault, or Home;
- **Later** → Home, nothing read, nothing
  brought in; Home leads with **Import from {label}** (after Import,
  **Unlock {name}**), which opens the list on Files again (the
  passphrase step, the sheet); with the stick still
  in, Files on the stick brings in what it ticks; a different stick ends
  the import until Import is pressed, and Files then opens;
- the stick pulled before a choice → the list stays as it is, Import
  waiting for the stick, the list staying on Files; put back, the list
  is as it was, ticks kept; another stick, or this one with other files
  (names or sizes) than it last held while in, takes the list down and the stick is visited as it is;
- nothing on the medium but the settings file → no list; Home, with no Files on the stick tile (the first look was the visit);
- while the list is up, Delete files, Write, In Faraday's ticks and the stick's menu are allowed; a listed file that is deleted or no longer on the stick leaves the list, a file written to the stick does not join it, and with none left the import ends (F328). The list draws Delete files, Rename stick and each file's menu as the stick's own card does; a file's Rename onto another file's name, the two listed at one length a vault can have, is refused while the list stands; after Import, a file still being read is not deleted or renamed, nor the whole stick zeroed (F328).

**Unlock.** Choose a vault (its memory need shown first) → passphrase →
- opens → Home, whose lead is the next step of what is in Files (a PSBT
  in Files: "Sign {psbt}"; decision 3);
- wrong passphrase → stays, says so; no lockout (an offline copy can be
  attacked without the device anyway);
- needs more memory than is free → said before the passphrase field;
  choose another vault;
- a stick is attached → Unlock opens the Pull sheet, "Pull the stick to go on",
  and goes on once the stick is out (F357 point 2).

**Lock** (the top app bar's power button, a vault's page, or 30 minutes idle at first, set in
Settings, F58; a warning comes up to 5 minutes before an idle lock) →
the lock sheet (decision 28, below) → vaults sealed For the stick → the
Wallets session wiped → app restarts → Unlock. The idle lock comes while
anything a lock wipes is held (`docs/AT-LOCK.md`): a key, an open vault,
a wallet's spend, or a secret typed, scanned or shown in a tool, in
Faraday Demo too. The idle power-off comes
60 minutes after the last input at first (F58), counted across the lock,
so 30 minutes after an idle lock; it comes only with nothing For the
stick: with anything there, or a backup flow not finished (decision 59),
it stays on Unlock and lists what is waiting. While the backup flow is
on screen waiting for a stick, there is no idle power-off. From Make a
new wallet begun until its keys are sealed into their vaults (or its
backup is done when no stick is written) there is no idle lock, and the
sidebar says "Auto-lock off until backed up" (F58); the person's
own Lock asks first and ends Make a new wallet as its Cancel does. The
idle power-off is not withheld when Secure Boot is off; it shows no
sheet, so its reminder to turn Secure Boot back on is the guides' last
step (`docs/STARTER.md` §7.5, F33).

**The lock, write-out and power-off sheets lead with what is kept**
(decision 28): the stick's Lock sheet, the Lock button's sheet with a
vault open (owner, 2026-10-24; its Then reads "Faraday restarts on
Unlock", its buttons **Back to the vault** (**Cancel** with no vault
open) and **Lock**, or **Lock
without sealing** under the line saying the system has given no
randomness, and a **Save** beside each key or wallet in no vault, which
puts it in the vault open now), the write-out sheet and the power sheet. Each lists **Kept** first: one line per vault with its
currency, and one for the files For the stick; then **Wiped from
memory**: one line per seed (a key with no name of its own as "Seed
{fingerprint}") and wallet, with where else it is ("in {vault}", "copy
checked", "in Files" for a wallet whose file is there) or "nowhere
else", that line alone in the danger tone and listed first; then
**Then**. At power-off a vault never written or changed since, and the
files For the stick, are under Wiped from memory, in the danger tone. The
write-out sheet adds **Dropped from Files** before Then: each Inbox
file a lock drops (`docs/SECURITY-MODEL.md` "Stateless"); its Then reads "Lock,
and the visit writes them" with the stick already in.

**Power off** → the sheet listing what is kept and what is wiped
(decision 28); when files wait For the stick or a vault has unsaved
changes, it lists them and needs a hold (decision 5): **Hold to power
off** (**Hold to quit** in the desktop app) and **Hold to restart**, each
filling while held; with nothing to lose they are plain presses → off. On a PC stick that started with Secure Boot
off, or with its state not read, the sheet leads, under its title and
before Kept, with "Turn Secure Boot back on in the BIOS before starting
Windows." in the warning tone, the computer's usual BIOS key where its
maker has a guide page, and the QR code of this computer's guide under it (`docs/DECISIONS.md` F33, `docs/STARTER.md` §7.5). It asks for
no press of its own: Power off is the press. Not on the Pi, not on
Faraday Demo; a Mac follows the `mac-intel` guide. The sheet also offers
**Restart** (below, Restart; F42).

## The stick in Files

On the Pi every screen says "card or stick" for "stick" (it reads its SD
card and USB sticks alike): **Card or stick**, and **Lock and use card or stick**, "Remove the card or stick"
(`docs/DECISIONS.md` F216; its "Visit" in the top bar and Home's button are gone with the stick visit's own screen, F235). The card the Pi started from stays "SD card". The flows
below use the PC's words.

**A stick or card inserted while unlocked** → **Lock to use this stick**
(what is kept, then what is wiped from memory and where else it is,
then what happens; decision 28) →
- **Lock and use stick**, naming the keys that leave memory → lock → Files on the stick;
- **Scan it as a QR code instead**, when a camera is present and a spend is open → the same as **Not now**, then the scanner;
- **Not now** → nothing is handed out; a banner says "Remove the stick to
  keep working" until it goes.

**A stick or card inserted while locked, or with no vault open** → Files
on the stick directly.

**A flow waiting for its vault** (F351). Make a new wallet and Restore ask first about an existing vault; "Lock and start again" there locks and opens Files with the stick pane waiting ("Waiting for {stick}", its line saying to insert the stick or card with the vault). When the stick is in and its vault unlocked, Faraday resumes the flow by itself at "Vault: <name>", going on from Kind with nothing else loaded. It is a flow that resumes by itself after a lock: a stick's vault opens only with nothing loaded, so the lock is the only way to the question the flow asked, and what it carries is the flow's kind alone (`docs/spec/05-runtime.md` §7.4). *Not built on next.*

**The stick in Files** (F235, F290). Files is one page whether a stick is
in or not: two cards, **In Faraday** and **On the stick**, side by side
from expanded windows up and as primary tabs below that, both always
present. A stick open to Faraday, attached with nothing held, fills the On
the stick card with its files, Rename stick and the stick chooser in its
heading and Delete files, Import and Import and load at its foot. With
no stick it is an empty state, "Waiting for {stick}", with no buttons.
Files' rows take a checkbox for writing while a stick is open, and Write
stands at the foot of In Faraday; with none, that foot says files stay in
memory until power-off. Rail, bar and status strip keep their destinations (the rails six with Check, the bar five; F255); the
stick has no page of its own, and "a stick visit" is the act of having a
stick open. With something held the stick is not open: the On the stick
card shows "Lock to use {stick}" and a Lock button.
- **In Faraday** (the lists):
- **In Faraday** (left): chosen files written, read back, compared:
  those For the stick, then those from it under **From the stick** (below).
  What is written and matched leaves For the stick for the receipt
  (decision 25). When a file to write has a name the stick already
  holds (ignoring case), the sheet **Already on the stick** comes first,
  a row each, with **Replace** (written over the old file: the new bytes
  under a hidden name, read back, then the old file removed and the new
  one renamed to its name), **Keep both** (written beside it as
  `name-2.ext`; the row says "{name} · Keep both: {name-2}") and
  **Cancel** (nothing written, Files stays as it was). The sheet decides nothing for a vault, which brings none, nor does the
  settings file. A sealed vault replaces a file proved a copy of it, or is
  written under its own name where no file has it; a file nothing proves
  under that name is the question **Overwrite** (a hold) or **Save beside**
  as `name-2.kdbx`, one file in turn, and Cancel leaves it For the stick
  (F203, `docs/VAULT.md` §6). A failed comparison
  leaves the file For the stick and says which. A row for the
  settings, `faraday-settings.txt`, which is not a file For the stick, comes
  first once a setting differs from what the boot stick holds (the defaults
  when it has no settings file), on any stick, and is gone again when the
  setting is changed back; until then it is not drawn and not written. It
  is ticked on the boot stick, unticked on any other stick, and written
  over the settings file already there.
- **The same file in both** (F306): a file in Faraday and on the stick, the
  same name (as FAT compares names) and the same bytes, has its row in both
  cards drawn in the green container with a check at the row box's end,
  over which hover and press still show. It is known when the bytes were
  seen alike, never worked out while drawing: a file copied in (Import,
  Import and load), a file written and read back and compared (the file in
  the receipt and the stick's row), and, for a file already on both when the
  stick is opened or Faraday gains the file, by the shell hashing the stick's
  file once and Faraday comparing it with its own copy (a file with the
  same name and size only). Not the settings row, not a file whose bytes
  differ (a name clash stays the Already on the stick sheet), and a Keep both
  file is not the same file under its other name. A row that has a tag
  ("On this stick", "In Faraday", "Public") keeps it, left of the check; on the
  compact layout (the tabs) a file on both sides shows no tag, only the green
  and the check, so its name shows.
- **Write** while the process is no longer clean (a key loaded, a
  secret typed or the camera on since the stick came in) writes nothing
  and opens the write-out sheet, as Write it to a stick does from Files:
  **Lock** or **Not now**. The disk process refuses a stick to such a
  process; that refusal reads "not open to Faraday until it locks" on
  Files.
- **From the stick**: every file copied in, unticked, written from Files,
  where it stays for the next stick: a copy from one stick to another,
  one after the other or both in at once. A file the stick shown holds
  already (by name and size) is listed greyed, tagged **On this stick**
  (**On this card or stick**), with a disabled checkbox that cannot be ticked,
  and green with a check where the bytes are the same too (below):
  a file just copied in shows here at once, and no "Copied" line says
  it. A public or sealed file (a GPG public key or signature
  included, F22; a revocation `.rev` file is not one, F32) is ticked like a file For the stick, and
  Select all ticks it. A secret kind (words, seed
  parts, entries), text and a file Faraday does not read
  open the secret sheet instead, never ticked by Select all: text, words,
  seed parts and entries may go into the open vault as a note ("This
  may be a secret" heads the sheet for text and other files); its
  unprotected button opens **Save without encryption?**, whose hold
  ticks the row (F129). Nothing goes For the stick. A picture is what its codes hold.
- **On the stick** (right): every file it reads ticked but a seed's (by
  its name: words, SeedQR, BIP-85), one over 18 MiB and one already From
  the stick by name and size (decision 29); **Unselect all** clears
  them. A file whose name and size match a file From the stick is
  tagged **In Faraday**. Chosen files, any of them; a file Faraday
  reads as nothing it knows comes in as a File, for **Sign a file** or
  QR **Send**, and is dropped at a lock. A vault file copied in appears
  on Vaults, locked. A
  PNG is ticked like any other file: the disk
  process decodes it, and each code it finds is routed as a scan would be
  (`docs/QR.md` §2), with a multi-part transfer showing its progress
  across images; the picture itself comes in too, as it came, to be
  written to another stick. A JPEG's codes are not read; it comes in as
  a File. A file over 18 MiB is listed and cannot be ticked.
  A
  long read shows its progress and **Stop**. A pending signed file (§7
  there) is a row For the stick, ticked when this stick holds its
  source, else "Needs {source name} on this stick"; it is written with
  progress and **Stop**, and "{source name} changed since it was read.
  Nothing written." where a part differs.
- **Rename stick** (`docs/STICK-IDENTITY.md` §6), a quiet button left of
  the sticks' chips (beside Delete files on a small panel): the Rename popup for the stick's own name, its FAT label
  of at most 11 characters, written in capitals, the line under the
  field saying how it is written, empty for no name; a boot partition's
  name (EFI, bootfs, FARADAYBOOT) is refused. The visit's line says
  what was written.
- **Delete files** (decisions 4, 54 and 55), a quiet button on the
  stick card over its Import buttons, and each row's ⋮ **Delete from the
  stick**. Its sheet, "Delete files from {stick}", has the band **Danger
  zone: what is deleted here cannot be undone**, then three choices:
  **Chosen files** (the stick's files, ticked on a list, each zeroed,
  read back and removed with its name), **The free space** and **The
  whole partition**, each saying how much it writes and about how long on
  a typical stick, the whole partition with **One pass** or **Two
  passes**; then that only the files partition is written and why, that
  Faraday only ever writes there so zeroing it reaches everything Faraday
  wrote, and what zeros do not reach (a stick's or SD card's controller
  can keep old copies of blocks; a secret ever saved to the stick
  unencrypted is surely removed only by destroying the stick); and one
  button naming the action ("Delete 2 files with zeros"), or the hold
  below, and Cancel. Where a vault file is
  among those chosen the button is a hold, "Hold to delete 1 file with
  zeros": changing a passphrase makes a new vault, and the old file,
  still openable with the old passphrase, stays on the stick until
  deleted. Zeroing the free space or the whole partition is a hold too,
  "Hold to zero the free space", "Hold to zero the whole partition"
  (F131): what it writes over cannot be read back, and a press alone
  starts nothing. The disk process does the work; a file's answer is a line on
  the visit ("{file} deleted, zeros over it first", "{file} removed by name,
  its bytes left" where the file's clusters are in use or the
  stick's folders could not all be read, or why not). The free
  space is zeroed in steps of about 8 MB, each asked for on the tick
  after the last one's answer, read back, the first step also clearing
  deleted directory entries and kept files' last clusters past their
  ends. The whole partition is first made an empty volume with its
  layout and label, then zeroed the same way, once per pass. A sheet
  shows the share done and the time left, with **Stop**; Stop, a failure
  or a pull ends it with a line in Files. A whole-device wipe is not
  offered: it would need the whole device, outside the stick process's
  boundary. A computer's own files (dot-files and Windows' own,
  `docs/STARTER.md` §4.4) are never offered or deleted one by one, and
  the boot partition is never touched.
- Pulling the stick (decision 30, F290): once it is gone the person goes to
  **Unlock**, with the vault sealed for the stick (For the stick, or on the
  last write's receipt), or back to the flow the stick came in during; with
  neither, the person stays on Files and only the On the stick card goes
  back to its empty state. No chip or banner on Files announces any of it.

**A stick pulled during a write** → the write is reported failed, the file
stays For the stick, and Files says to put the stick back.

## Vaults

**Vaults overview**: each vault in memory with its state (open, locked)
and its currency and source; an open one with its size and cost, a
locked one with what it held when last seen open; **Create a vault** at
the top.

A vault's currency (decision 26), computed from the receipt, leads its
row: "Never written" (sealed For the stick, on no receipt), "On {label} ·
current" (the receipt wrote the bytes it has now), "Changed since
written" (open with unsaved changes, or sealed bytes that differ). A
vault copied in from a stick and not changed reads "On {label} ·
current" for the stick it came from, remembered across a lock, or
"Unchanged" when that stick is not known. A changed vault makes Home
lead with "Write {name} to a stick".

A locked vault says what it held (decision 23, `docs/VAULT.md` §11): what
it held when last seen open is kept across a lock until power-off; its
row goes by its name and Home's lead is "Unlock {name}", both with the
line "Savings 2 of 3 · key 9a6a2580 · 12 entries · seen 14:02"; with
nothing remembered, no line.

- open vault → **View contents** → Vault contents;
- locked vault → **Unlock** → passphrase sheet → Vault contents of that
  vault (F280), with **Load from {vault}** over it (F62): **Load
  ticked** and **Not now** leave it there, a toast saying what loaded.
  No sheet when the vault holds no wallet or key, or all are loaded
  already.
- opened from a flow that needs a vault (decision 10): **Unlock** →
  the flow, on the step it was on; **Cancel** beside it, like the way
  back, returns to it and drops the secret it held.

**Create a vault** (step cards: Size, then Name and passphrase;
**Customize** puts where it opens, unlock cost and space per passphrase
in Size's place) → **Create vault** → sealed copy For the stick, left
locked → Unlock, the passphrase typed once more → Vault contents, "Nothing in
it yet", a button per add action (decision 22). Every open vault's page
has **Write it to a stick**, which asks to lock first (the lock seals
the vault into For the stick) and then waits for a stick. Opened from a flow that needs a vault (decision 10), it shows
"Then: {flow}" by its title, and the unlock goes back to the flow.

**Generate with dice** (a passphrase's card on Name and passphrase): the
list (long, short, short 2), the rolls typed with the words they make,
and the strength so far. On Faraday Demo the roller of New key (above;
F96, CODEX32 §5.6) stands under the rolls with the same **Rolls per
click**; **To the end** rolls as far as a passphrase of 77 bits (six
words of the long list), and at most 20 words' worth of rolls in a
click. The roller's values are marked as this computer's: once **Use
these words** has filled the passphrase, its strength line reads "{} bits
from simulated dice + …", or "from simulated dice and your dice". Changing
the list starts the rolls over, the roller's marks with them.

Size (decisions 21 and 51, F309) is **PCs and every Raspberry Pi** (64 MiB,
the default), **PCs and a Pi Zero 2 W** (128 MiB), **PCs and a Raspberry
Pi 3** (256 MiB) or **PCs only** (512 MiB), all 3 passes, so the flow opens on
Name and passphrase; a size pressed moves on to it, as a preset cost
and a space per passphrase do on Customise's cards (F103), Custom's
memory and passes keeping their Continue. The Name field's caption says the name is what it
holds, for anyone who sees the stick. The size rows, the cost card and
the summary panel state one memory figure, the vault's unlock memory
(the Argon2id memory); the panel's row is **Unlock memory**. What this
computer has free is shown only where it falls short. Customise's Where
card has **This computer** ticked by default and untickable, for a vault
that asks less than this computer can give; its row reads the most
unlock memory it gives a vault (the largest custom memory that fits in
its free memory beside the app's 100 MiB, at most 1 GiB) with its free
memory in parentheses: "1 GiB (1.2 GiB free)". Another machine gives
half its memory. No cost is tagged as suggested:
each row says whether it fits the weakest chosen machine.

**Vault contents**: the kinds it holds (only those a slot holds
something of), then a row per add action, the Add icon in the accent
colour (decision 58): Save a key, Save a wallet, Add an entry, Add a
note, Make a key, Make keys (the only add actions: the category's header carries none of its own); Save a key lists every key loaded and not
in the vault, of words or of the master seed a codex32 or SLIP-39 key
came from, and saves it as a key record (`docs/VAULT.md` §7, type 2:
the seed payload and, for a codex32 key, its set's facts in field 5);
a key record's words, an entry's password, TOTP secret and notes, a note and a
paperkey each show behind their eye (DESIGN §4.10);
an empty vault shows them as buttons under "Nothing in it yet", then
**Write it to a stick** → items → details. Unlocked, it opens on Wallets
where it holds one (decision 42): a wallet's item shows the plan's three
check lines, then the wallet's chart (DESIGN §4.16) drawn as Wallets'
is, the wallet at the top: its keys under it, a seed the vault keeps
reading "In this vault", then the places, vaults, files and software of
the plan this vault keeps for it, each with what it holds and what it
gives whoever finds it alone; the wallet's shape once, in its heading. Then its descriptor and **Open in
Wallets**. Each node opens its sheet (Wallets tab, the chart's sheets);
an action there loads the wallet, and its seeds the vault keeps where
keys may load, first. While a wallet's item is shown the kinds and items
columns narrow, so the chart has room for five nodes on a line at the
desktop window's size. A wallet with no plan in this vault: its wallet
and key nodes, and "No backup plan in this vault". On a small panel the
item's page stacks the same nodes in that order, with no lines.
- **Add an entry** → form (title, username, password, URL, notes, TOTP
  secret typed or **Scan**; **Generate with dice** is Create a vault's,
  for its passphrases, not an entry's) → saved → the entry
  selected in the list; vault marked unsaved.
- Entries list → **TOTP codes** → the codes screen (below); so does an
  entry's page when it holds a TOTP secret.
- An entry with a TOTP secret → **Show as QR** under **TOTP
  secret** → the QR sheet with the stored `otpauth://` URI, marked
  Secret, no PNG, nothing For the stick; **Done** closes it, and so does
  a lock (F28, `docs/QR.md` §7). An HOTP or unreadable secret has none.
- **Import entries** (from a file in Files) → preview: entries found, lines
  skipped with the reason → choose the vault → import → Entries list.
- **Edit** → the same form → back to the item, a toast saying "Entry
  saved", "Entry added", "Note saved" or "Note added". A refusal (a
  title missing, a secret that is not a TOTP key, a vault too full or
  too short of memory to take it) is a red line on the form, above Save,
  and the form stays; **Rename** says "Renamed to {name}" or "Name
  removed".
- **Hold to delete from vault** → gone; the next item selected.
- **Copy to another vault…** or **Move to another vault…** → the sheet of
  open vaults, locked ones (**Unlock {vault}**) and **New vault with this
  item**, one that cannot take it dimmed with why → Move's dialog that it
  will be gone from this vault → a toast naming the vault (`docs/VAULT.md`
  §7.2). **New vault with this item** opens Create a vault from the
  item's page, "Then: {page}" by its title and Back returning to the
  item. Where the vault changed under the sheet, a toast says "Nothing
  was copied to {vault}. The original changed."
- A key loaded in this session leads on from its page: **Open the key**
  (Explore on it), **Back it up** (the backup of a loaded wallet that
  holds it, shown only then) and **Write it in another form**
  (Convert). A wallet's page has **Backup checklist** beside **Open in
  Wallets**. **Remove codex32 set** and **Remove BIP-85 origin** say
  "Codex32 set removed" or "BIP-85 origin removed"; where the vault
  changed under the dialog, "Nothing was removed. The vault changed."
- A Bitcoin key or wallet → **Open in Wallets** or **Don't load at unlock** / **Load at unlock** (F62: a wallet's, and a key's in no wallet of the vault; a key in one reads "Loads with {wallet}").
- A GPG key → **Show as QR** under its masked paperkey (F215: the
  QR sheet marked Secret, no PNG, no file); **Export public key** with
  **Show as QR** and **PNG** on its row; **Export the kept revocation** and **Make a revocation** (the
  secret sheet, no code or picture); **Sign a file**, whose list shows
  each file's SHA-256 and a small text file's text, with **Show as QR** and
  **PNG** on each file's row, and **Sign**, whose sheet shows the files
  and the signature time and holds to sign (F63); **Renew** with a term
  chosen; **Hold to mark the key revoked** (F32).
- Secure Boot keys → their page in the vault: **Owner keys**, the
  policy, **Hold for enrolment files** and **Sign or check an image** (below).
- A recovery sheet → its descriptor, with **Show as QR** and **PNG** in
  its actions (F28, `docs/QR.md` §7): `{name}-descriptor.png` For the
  stick, labelled with the wallet's shape and checksum.

A vault's passphrases, unlock cost and space are fixed when it is made:
the app has no action that changes them or makes a new vault from an
open one, and none that removes a vault from the session short of
power-off. A vault file is deleted from a stick by the stick visit's
Delete files (its hold).

**TOTP codes** (`docs/TOTP.md` §5): from a Tools tile or
the Entries list's own button. No vault open → Make or unlock one, same
as a vault category; the clock not checked this power-on → **Set the
time**, which returns to the codes. **Now** (local time with seconds and
the zone) and **Set the time** at the top, then one row per entry with a
TOTP secret in every open vault: its code, grouped, with a progress bar
for the time left in its period; an HOTP secret shows an **HOTP** badge
and no code, one that does not read shows **Unreadable**. A row opens
the entry in its vault, where the **Code** row above **TOTP secret**
shows the same code live, or **Set the time** while the clock is not
checked. **Scan a setup code** and **Add an entry** at the foot.

## Backups

**Backups** is reached from Home's second tile (with no stick attached,
once any wallet is known; on the small panel, a tile after Wallets) and
from the wallet card's backup line. It lists every wallet known, once
each by descriptor checksum: the loaded wallets, then those in an open
vault, then those a locked vault was seen to hold (`docs/VAULT.md` §11).
Under each, its backup map a row per place, as the plan draws it (each
place, the vault, a stick of files, the watch-only software, the seeds
on their own devices), each with what it holds, its tag (secret, sealed,
public) and its state:

- a paper place: **Checked** once a copy of each seed it keeps matched
  here, typed back or scanned; the first check of a seed counts for the
  first place that keeps it, the second for the second, and so on; else
  **Not checked**; where a date is kept for it, "Checked 14 months ago"
  (with **To check** in `WARN` when a copy there is due, `docs/BACKUP-FLOW.md`
  §18.3) in place of both. A place that keeps only a sheet reads its file.
- the vault: the vault file holding the wallet and where it stands,
  "vault.kdbx · for the stick", "vault.kdbx · on STICK, 14:02",
  "vault.kdbx · changed since written"; "Not in a vault" when none holds
  it; "A vault is locked" when a locked vault not seen open this
  power-on might.
- public files: "On {label}, {time}" once the last visit wrote and read
  them back, **For the stick** while they wait, "Not made"; seed files
  For the stick read "For the stick, unprotected".
- the software: its files' state, else **Shown** once the descriptor
  was shown in the backup.
- the seeds on their own devices: "Not here".

A loaded wallet's card offers **Open the wallet** and **Back up**
(**Continue the backup** for one left part way, on the wallet's chart too); a place row opens its item of
the wallet's checklist (the chart's lines do the same); a wallet seen in a
locked vault offers **Unlock {vault}**. With no wallet known, Backups
offers **Make a new wallet** and **Restore an existing wallet**.
A wallet with no plan reads **No backup plan** with **Back up** (on a
loaded wallet). A locked vault's wallet with a plan in that vault and no
record here reads "Plan · In {vault} · locked". What a plan holds is
recorded when its checklist is made, and each check as it matches; the
records are kept across a lock and gone at power-off. A place's name
shows only from the plan an open vault keeps, else "Place 1". On the
small panel one wallet a page, with **Previous** and **Next**.

The wallet card's line, under its shape: "Backup: paper ×2 checked ·
vault.kdbx · for the stick" (paper "1 of 2 checked" while one is not), or
"Not backed up"; a press opens Backups on that wallet.

## Backup flow

The flow's cards, steps and rules are in `docs/BACKUP-FLOW.md` (§4, the steps; §15, the plan by place).

## Wallets tab

Every flow, entry point and step, and the rules this file's rules rest on, are in `docs/WALLETS.md` (§11, the rules).

A wallet of several keys that has a key not checked (F286) shows a second line on its chart node, "2 keys not checked" in the caution tone; its own sheet shows the key block, tickable, under the Descriptor row and the first addresses, and a tick there leaves the sheet open; its receive addresses carry the caution line "2 keys of this wallet are not checked" (`docs/WALLETS.md` §3.5).

## Spend tab

The Spend tab's pages and rules are in `docs/SPEND-FROM-BACKUP.md` (§4, the pages; §8, registering a wallet and MuSig2 spends). The review of a spend from a wallet with a key not checked (F286) shows the key block while any key is grey and one green line "Every key checked" once none is.

A spend of a single-key wallet whose key is not loaded has no Signers
and no Signatures step: its Sign card says no key of this session signs
and offers every way to type the key, **Scan a key**, and **Unlock** by
each locked vault's name (**Open a vault** where none is held). The
Signers card of a wallet of several keys offers **Type the words**, **Scan
a key** and the locked vaults too, and on the row of a key not here
**Load from vault** where an open vault keeps it, else **Load with a
passphrase** while an open vault keeps a seed with no passphrase (F62):
its sheet opens over the spend, and Cancel or Escape leaves the spend as
it was. Each way comes back to the same step. A key that is not the
wallet's own, its public key and chain code at the wallet's path, is
refused. With a stick in, the ways are refused until it is out.

The review's Continue is never passed: nothing is signed before it. After
a Continue the spend goes on past a step with nothing to decide: Check
where no wallet is known (no addresses to compare), Signers where the keys
held here already make up the signatures needed and no path is still to be
chosen. A wallet already checked this power-on has its Check done at the
start. A step with a warning, a choice or a key still to bring stops
and shows its card. With no transaction open, the Spend page offers
**Scan** and **Open Files**; a PSBT scanned there opens its review.

## GPG

The tile asks for no vault first (`docs/BACKUP-FLOW.md` §3). Tools' **GPG
key** opens a dialog with **Make a key** (the backup flow, decision 59,
whose steps decide and open the vaults first) and **Restore from a
paperkey** (dimmed in Practice), and **Cancel**; a key being made and not
finished resumes in place of the dialog, its tile reading "Continue".
Every other GPG action, signing, checking a signature, Renew,
the key's page, needs an open vault (the secret key lives there): from a
vault's GPG keys, or Tools' vault tiles, which lead into Create a vault
or Unlock with none open and come back (decision 10).

**Make a key** (the backup flow's steps 1 to 3 (F31): two places or
more, their sticks, their vaults; then name and email, expiry with 3 years chosen, as `gpg
--quick-generate-key` makes a key with none given) → created in every vault the plan keeps it in → after the flow's lock
and writes by place, the key's page: fingerprint, signing subkey, user IDs, validity, **Revocation
certificate** ("Kept with the key · made {date}"), **Paperkey** (behind its eye
as every secret on the page; made only while it shows). The public key goes For the stick as the
key is made (decision 24). The revocation certificate does not: it is kept
in the key's record, as GnuPG keeps `openpgp-revocs.d/<FPR>.rev` beside the
keyring (F32). A key made earlier, with none kept, makes one when its page
is first opened with the clock known.

**Signing waits for the backup** (F31). A GPG key made in this session
cannot be made again from seed words, and its revocation is kept in the
same vault, so until the backup flow has written every place its plan
gives it (two or more), **Export public key** (the file again, **Show as QR**, **PNG**:
`{name}-{fp8}.png` with the user ID and fingerprint under the code).

**Export the kept revocation** and **Make a revocation** → the secret
sheet, a file `{name}-{FPR}.rev` in GnuPG's layout (its explanation, the
key, then the armour with a colon before its dashes, so that `gpg
--import` refuses it until the colon is taken out). **Make a revocation**
first asks the reason as `gpg --generate-revocation` does, 0 no reason, 1
compromised, 2 superseded, 3 no longer used, and an optional description.
**Hold to mark the key revoked** marks the key revoked here: it signs and
renews nothing after.

**Sign a file** → the page names the key as gpg-agent's pinentry does
(user ID, signing subkey ID and main key ID, creation date) and lists the
files copied in, each with its name, size, SHA-256 and, when small, its
text → tick → **Sign** → the sheet **Sign with {user ID}**: the files
ticked (name, size, start of the SHA-256), **Signature time** (the
clock's, with **Set the time**, which returns to the sheet), **Hold to
sign** and **Cancel**; only that hold signs, and with the clock not
known it is disabled (F63) → a detached signature `{file}.asc` For the
stick. A file replaced by a stick visit after it was ticked is unticked.
A signature is not written over a file of that name. An expired or
revoked key, or a clock before the key was made, signs nothing and says
why in GnuPG's words. Each file's row also shows the signature as a code
(**Show as QR**) or writes it as `{file}.asc.png` (**PNG**). No file
copied in: "Copy the file in on a stick visit first." Changing the key,
the category or the vault closes the page and clears its ticks.

**Renew** → the current term is shown, a new term is chosen (1, 2, 3, 5
years or never) → the updated public key For the stick, and the key's
record changes with it. Refused when the clock is more than 4 seconds
before the key's last signature.

**Restore from a paperkey** (`docs/GPG-PAPERKEY.md`) → the sheet
**Restore a GPG key**: a row per public key in Files, its user ID and
fingerprint, one not restored here dimmed with why, and **Scan the
public key**, whose code is filed in Files as `{name}-{fp8}.asc`; a
public key's ⋮ in Files offers **Restore from its paperkey**. A row
pressed → the backup flow, titled Restore a GPG key, opening on its plan
card, which starts with the public key and the bytes line 1 of its
paperkey must read, then Make's steps 1 to 3,
then **Type the paperkey**, each line checked by its CRC-24 as it ends,
or **Scan the paperkey** (paperkey's lines or its raw form) while no
line is checked → **Restore the key**, which makes every signature of
the key again and saves the record into every vault of the plan; it
signs at once, and the Lock card opens by itself with the key and its
vault and **Lock and write**. Then Make's writes and Done.

**Move a key to a vault on another machine** (F215;
`docs/GPG-PAPERKEY.md` §12) is this restore, with only a camera between
the machines: the old vault's **Show as QR** on **Export public key**
for **Scan the public key**, then at step 4 the **Show as QR** under the
masked paperkey, one code on the QR sheet marked Secret, for **Scan the
paperkey**. The old vault keeps its copy until the person deletes it. For
two vaults open on one machine, the vault's copy of an item is the way.

## Secure Boot

Tools' **Secure Boot keys** tile asks for no vault first: it starts the
backup flow, or resumes one, as GPG's **Make a key** does. The keys' page,
**Hold for enrolment files** and **Sign or check an image** need an open
vault for the keys, reached from the vault; **KeePass export** with none
open leads into Create a vault or Unlock and back, to the vault's entries.

**Make keys** → the backup flow (decision 59): two places or more,
their sticks, their vaults → PK, KEK, db generated into every vault the
plan keeps them in → the Lock card, which opens by itself, the sticks written by place → Secure Boot
screen, with the **Backup** row until every place is written. **Signing
waits for the backup** (F31): keys made in the flow cannot be made again
from seed words, so until every place is written, **Enrolment
files** (its updates are signed by PK and KEK) reads **Back up first**,
and picking an image to sign or holding **Hold to sign** opens the flow;
**Check** does not wait. Keys in a vault unlocked from a stick sign at
once.

**Hold for enrolment files** → policy (Windows-compatible or own keys only; the
warning line says what may not start and that Restore Factory Keys in the BIOS undoes it) → hold → the
files For the stick. Enrolling them is done in the firmware's setup
screen; Learn has no page on it yet (per-maker guides are planned,
`docs/STARTER.md` §7.7).

**Sign or check an image** → the `.efi` files copied in, a row each
with **Sign** and **Check**. **Sign** → needs the file copied in (none: "Copy
BOOTX64.EFI in from a stick first", with what a stick visit is) → the
release check (F134): the release's `SHA256SUMS` and `SHA256SUMS.asc`
copied in beside it, the signature verified with the release key built
in, the file listed; a refusal named in place of the hold → **Hold to
sign** → signed file For the stick, under the same name. The Starter
writes it onto a stick as **One I signed** (Learn's **Replacing Faraday
on a stick**).

**Check** → under the list, what the image's signature is against the
vault's db certificate.

## APK signing key

Removed (F99).

## Explore

(F28, F76; `docs/QR.md` §7.) From a key's **Explore
this key** or the Tools tile → the path and the script type → the
**Address**, **Public key** and **Extended key** at that path, each a
row that opens its code when pressed (the value as printed, whole under
the code, no PNG) → **Wallets**. With no key loaded the Tools tile opens
Explore on **Add a key** alone, which returns here with the key chosen.
Its eyes (the words, the extended private key, an address's private key)
ask the device check first, and open nothing while a stick is in.

### Make a wallet at the path

Finding a person's address at a path of their key means a
wallet is there, so Faraday makes that wallet from where the person
found it, without Create's or Restore's cards. Two ways in, one
action:

- **Explore**, at a loaded key's path in a single-key account: wherever
  Explore offers **Addresses** and **Find an address** (the path ends
  `…/0/i` or `…/1/i`, or every level of it is hardened, and the key is
  loaded) and the path is of BIP-44, BIP-49, BIP-84 or BIP-86 on the
  network's coin type, the same row carries **Make a wallet**; on Find
  an address it stands under a search's matches as well, once the search
  has ended with one. The account is the one the Addresses page names
  (the path without its chain and index), at any account number, and
  its script always the one the purpose names (BIP-44 legacy, BIP-49
  wrapped segwit, BIP-84 native segwit, BIP-86 Taproot), whatever the
  path page's script shows. An account is a standard one when its path is
  three hardened levels: the purpose, the network's coin type and the
  account number.
- **Check an address**, when its answer is a find in a loaded key's
  standard account that no loaded wallet is (`docs/QR.md` §2: BIP-84,
  BIP-86, BIP-49 or BIP-44, account 0): the read card's way over, and
  the answer card on Check an address's page, is **Make a wallet**,
  whether the first hundred found it or **Look further** did. A file of
  several addresses lists its finds and offers it on none of them; the
  address checked alone offers it.
- **Check an address**, when its answer is an address of a single-key
  wallet whose key is loaded here, or of a loaded key's standard account:
  the answer's way over is **Sign a message with this address**. A
  receive address of a wallet opens Sign a message on that wallet and
  index; any other opens it on the key's path, the Address card showing
  the address and its path. Its Address card is done and the message
  next. Nothing else offers it: a multisig or watch-only wallet, a
  wallet whose key is not loaded.

The steps:

1. **Make a wallet** pressed. Faraday writes the descriptor Create's
   Make the wallet writes for that key, account path and script, the
   single key with its origin `[fingerprint/path]` and `/<0;1>/*`
   (`create::NewKind::descriptor`; from the address check, the account
   the search held, which is that descriptor already), and adds it as
   Create adds its wallet, its source "Made here".
2. **The first address is checked** before the wallet is kept: the
   wallet's receive address 0 is worked out from its descriptor, and
   the key's own address at `<account>/0/0` from the key itself, as
   Explore's path page works it out; they are the same address or
   nothing is added and the press's place reads "Its first address is
   not the one this key gives at m/84h/0h/3h: not added", in the error
   colour.
3. **Wallet made**: a dialog over the page it was pressed on, headed
   with the wallet's name, holding the descriptor row and the wallet's
   first addresses, the same parts as Create's Check, Restore's Check
   and the chart's Check addresses (`descriptor_row`, `first_addresses`:
   the first two receive addresses and the first change address), the
   first receive address opening its QR sheet; its actions **Done**
   (back to the page, with the wallet loaded) and **Open the wallet**
   (the wallet's card in Wallets, its way back the page it came from,
   F146). A key recorded as a BIP-85 child seed shows **A BIP-85 child
   seed** after it, once for that wallet, as Create does (F166).

The default name is the key's name as Explore's key row and Home's key tile
give it (`bip85::key_name`) and the account's path: "Main · m/84h/0h/3h",
"73c5da0a · m/84h/0h/0h". The card's **Rename** changes it as for any
wallet.

**A wallet already made** for that key, path and script is opened, not
made twice: a loaded single-key wallet whose one key has the key's
fingerprint and the account's path as its origin, and whose script is
the script, whatever its name and wherever it came from (made here, a
file, a vault). The action then reads **Open the wallet** in place of
**Make a wallet** and opens that wallet's card, no dialog; which wallet
it is is found by comparing each loaded wallet's key origin and script,
with no key derived.

A wallet made here is one more wallet added in the session: its card
offers **Save to vault** and **Back up**, and a lock lists it if it was
not saved. It passes no confirmation sheet: it has one key, loaded
here, with no other key path (a single-key `tr()` has no script tree,
F132), and every part of it Faraday worked out from that key, so
nothing in it came in from outside (the planted-wallet sheet's gate is
a wallet of several keys or a `tr()` key path of a key not its own).
That holds at any account number (account 3).

What is refused, the action not drawn:

- Any purpose but BIP-44, BIP-49, BIP-84 and BIP-86, the standard
  single-key purposes: a multisig purpose (BIP-45, BIP-48, BIP-87)
  needs its cosigners and goes through Create; BIP-352's wallet goes
  through Silent payments; a path under any other purpose, or none
  (`m/0h/0h`), is not a standard account.
- A coin type that is not the network's: `m/84h/1h/…` on mainnet,
  `m/84h/0h/…` on testnet or signet.
- A path in no account (it ends neither `…/0/i`, `…/1/i` nor all
  hardened), and a key not loaded.

Explore's Addresses page is unchanged: it still lists the addresses of
BIP-87 and the other paths it lists today; only the button is withheld.

Nothing of the key's secret is in the wallet, the dialog or the name:
the descriptor holds the account's extended public key. The press leaves
Explore's eyes as they are while the dialog is over it; **Open the
wallet** leaves Explore, which hides them all as leaving does (F125).

Guide (`docs/guide/explore.md`, Explore): "**Make a wallet** makes the
wallet of this account and shows its first addresses; where it is
already loaded it reads **Open the wallet**."

## Lightning node key

From the Tools tile → ldk-node from a loaded key, or LND with its
aezeed typed (or read by a scanner: its read card's **Use in
Lightning** opens the page with the words in) → **Node id**, with **Show as QR** and **PNG** (F28,
`docs/QR.md` §7;
`lightning-{8 hex}.png` For the stick, "{name} waits for the stick"),
**Made**, the private key masked until **Show** and never a code →
**Save into {vault}** (decision 10's way when none is open), **Out
unprotected…** (the secret sheet).

## QR transfer tab

On the device this is Files and Scan, already: Files' **Show as QR**
sends a file in Files as codes (format, frame rate, part size,
progress, **Done**), and **Scan** receives into Files, routed by
`docs/QR.md` §2.

**Transfer**, in the desktop app only (the online Faraday; never on the
stick or the Pi), is the other end, the computer beside the device:

**Send** → a file from the list of `~/Downloads`, newest first, or one
dropped on the window (X11 only) → animated code, chosen by kind as Files
chooses it (a PSBT as itself; a wallet, key, message or share as text;
anything else in the file envelope) → format, frame rate and part size →
**Done**. Over 262.1 KB: "Larger than 262.1 KB: carry it on a stick".

**Send text** → text typed into the field or put there by **Paste**
(Ctrl+V) → the line under it gives the characters and size, or says why
it is not shown ("Not shown: this is a seed's words", "Not shown: it
holds a private key", "Over 16.4 KB: send it as a file") → **Show as QR**
(on while the text may be sent) → one code, or animated when it does not
fit one, with format, frame rate and part size as Send has them →
**Done**; **Clear** empties the field. A secret is refused by the
device's own reading of it, whole or in any part of the text (F236); bare
hex (a hash, a transaction id) is shown. Leaving Transfer puts its code
away and keeps the text until a lock (A13); nothing is saved.

**Receive** → the webcam reads anything, routes nothing → each whole
file saved into `~/Downloads` under its own name (envelope) or
`received-N.psbt` / `.txt`, never over a file ("name (2).ext") → "Saved
{path}"; a file that holds a secret (words, a SeedQR, seed parts or
entries) is saved only past **Save without
encryption?**'s hold (F129), **Cancel** saving nothing, and then "Saved
{path}: this file holds a secret" → the camera stays on for
the next → **Cancel**. Nothing goes into the desktop app's Files; a file
to use in the desktop Faraday is copied in from a stick folder.

## New devices and settings

**A keyboard or pointer arrives** → it does nothing until it types the
code shown, or a person lets the pointer in with input already trusted
→ **Ignore this device** lists it in Settings until unplugged. A
keyboard that types three codes' worth of letters without the code is
ignored the same way, with a toast saying to unplug it to try again.

**A USB touchscreen arrives** (F153) → it does nothing until it taps
the target drawn at a random place on the screen → a tap beside it
shows the tries left, and the third keeps it out until unplugged, with
a toast saying so. Its tap on **Ignore this device** keeps it out. A
touchscreen that is part of the machine (the Pi's panel, a laptop's
own) needs nothing. After three keyboards or touchscreens are kept out
for wrong tries, new ones are ignored until Faraday starts again.

**No camera, or the camera is refused** → the scanner says which, and
offers Type and Read a file.

**Settings**: keyboard layout (US first), display scale, text size
(Standard, Large, Larger, `docs/TEXT-SIZE.md`), idle lock and
power-off times (30 and 60 minutes at first, F58), reduce motion, light
or dark (light on a device with no settings saved, decision 32), the
network (decision 14), ignored devices, **Time** and About (version, build hash). They are kept across a
lock in RAM, and across a power-off in `faraday-settings.txt` on the
boot stick, read at boot before the passphrase (`docs/FLOWS.md` "Files"). Never
for an idle time, the signed-amount memory's seal and the network are
not read from the file.

**Time** (decision 56, `docs/TOTP.md` §1–§3): **Now**, the local date
and time, or **Not known** (a reading before 2020 is not known: the Pi
has no real-time clock and starts at 1970, and a PC running Windows keeps
its hardware clock in local time); **Time zone**, a fixed offset from
UTC stepped by 15 minutes, kept in `faraday-settings.txt`; **Set the
time**, which opens **Set the time** (a Date and a 24-hour Time field,
**Set**, and **Keep this time** once the clock is already known) and
returns to Settings. Setting it stores an offset against the shell's own
clock, kept across a lock, lost at power-off; Faraday never calls
`settimeofday` or `hwclock`. Every date or time shown to a person is
local; what goes into a format (a GPG signature's time, Secure Boot's)
stays UTC.

## Flows in progress (owner, 2026-10-16; F41)

**Why.** The owner was on Places in Create a wallet, opened Settings to
change the theme, and found no way back. The flow was kept (pressing
**Create a wallet** again resumes it), but nothing on screen said so.
The code: `faraday-core/src/in_progress.rs`; the wide sidebar's flow number (`screens/sidebar.rs`),
the small Home's tiles; `Action::Resume`.

**On the phone layout** (the navigation bar at the foot) a step of the flow
container, a tool or check drawn on it and the backup board included, has
no bar: the page takes its room and a step is left by its Back (a flow in
progress is kept; a tool or check ends). Cancel, Lock and Power stay in the
top app bar. The flow's chip and its row on Home's box are reached from the
other pages, which keep the bar. No swipe brings the bar back.

1. **A flow in progress is a number on its tab in the wide sidebar** (owner,
   2026-11-24; this replaces the row under the tab F41 asked for). A flow is
   in progress from its first step done until it is finished, started over or
   let go, or its state is wiped (a lock wipes what it wipes today). The tab
   it is opened from carries the number of flows in progress there as a
   badge in the destination badge's orange (DESIGN §4.8), beside the tab's
   own badge (under it when it has one), and none when there is none: Make a
   new wallet, Restore an existing wallet, Back up a wallet, Spend, Sign a
   message and a wallet's backup flow left on its own under **Wallets**;
   Create a vault under **Vaults**; the GPG and Secure Boot flows under
   **Tools**. No row under a tab names a flow or its step; the session pane's
   row does, and a press on the tab is the tab's. New key (with Add a key)
   has none: it keeps nothing when its screen is left (survey below). Make a
   new wallet, the vaults it sets up before its keys and the Back up it ends
   in are one flow, named Make a new wallet (the name on its own screen and
   on Home: "Create a wallet" is the old name); Restore and its vault setup
   are one flow too. A wallet's backup flow left on its own is named by the
   wallet ("Backup of Savings"), or "Bitcoin wallet" where it has no name; a
   key's by its kind ("GPG key"). The rail and the phone's bar keep the chips.
2. **A tab is lit while its flow is on screen**: a flow lights the tab it
   belongs to (a backup flow the Wallets or Tools tab it is in progress
   under); on any other screen the tab is lit as today.
3. **What a row never shows**: a key's words, a passphrase, or any value
   the flow holds. A wallet's or key's name, already on Home, may be its name.
4. **Room.** The number takes no room of its own. A flow that keeps nothing
   when left (a calculator, Explore, Check a signer) is not counted.
5. **The narrow window and the small panel** (the compact layout): the
   small Home leads with the box of what is loaded, a line per flow in
   progress, its name and "in progress", opening it, before the keys and
   wallets.
6. The survey of every screen whose state is kept when it is left:
   below.
7. **Speed.** Which flows are in progress is worked out once a frame
   through the drawing memo (`docs/SPEED.md` §3.3) when it costs more
   than lookups; a press decides from the state as it is.
8. Tests.

Considered and not chosen: a "back to the flow" line at the top of
every page (it remembers one flow only, and is a line on every working
screen); Settings as a sheet over the screen (mends this case only).

### Survey (item 6, 2026-10-19)

Every screen whose state is kept when it is left, read from the code:

| Flow | Tab | State | First step done | Finished | Started over, let go | A lock |
|---|---|---|---|---|---|---|
| Make a new wallet, its vault brought in, its Back up | Wallets | `create`, the wallet flow of its `owner`, `backup` of the wallet made | a card closed as done | its Back up's checklist all done | **Start over**; **Make a new wallet** once the wallet is made (it resumes only while keys are chosen and none made, or the vault is being brought in) | wiped; the setup's flow is kept as the wallet's |
| Restore an existing wallet, its vault brought in | Wallets | `restore`, the wallet flow of its `owner` | a card done (from a key on Wallets, Kind to Description are done for the person) | Check done: on Done | **Restore** pressed again, unless the vault is being brought in | wiped |
| Back up a wallet, on its own | Wallets | `backup` | a preset, a plan saved before, something placed, or the checklist made | every checklist item done | **Back up** on any wallet's card (the plan comes back from a vault) | wiped; its writes go on in the wallet's flow |
| Spend: the Spend tab, a transaction's steps | Wallets | `spend`, `spend_backup` | a transaction read, or something in on What do you have? | signed and put out | **Start over**; another wallet's spend | the spend is wiped; the tab's own state is kept |
| Sign a message | Wallets | `message` | a card done | the signature made | **Sign a message** pressed again | wiped |
| Create a vault, on its own | Vaults | `vaults.create` | a card of Customise done (the size is done for the person) | the vault made | **Create a vault** pressed again; a flow's detour dropped on Back | wiped |
| GPG, Secure Boot keys | Tools | `backup_flows` | past Where it will be kept | Done | the kind's tile resumes one not made; nothing lets one go | kept |
| A wallet's backup flow, on its own | Wallets | `backup_flows` | past The plan, or the keys made | Done | Back up's plan | kept |
| New key, Add a key | — | `keygen` | | | kept off the screen when its screen is left, until a lock (A13) | |
| BIP-85, Convert a seed, Silent payments, Lightning, Explore, the calculators, Vanity, the word list | — | kept off the screen when left, until a lock (A13) | | | | |
| A transaction taken apart, Check a message, a stick visit, Set the time | — | one page, or set afresh each time | | | | |

What the spec did not foresee:

- **New key keeps nothing when left** (`press`: "Leaving the new-key
  screen drops what it held"), so it has no row. Those drops, and
  BIP-85's, Explore's, the calculators', Vanity's and the others', run
  in `Faraday::press`, the scripted way in; a tap goes through `touch`
  and `act` and skipped them, so on a device these screens kept their
  state when left by a tap. Since 2026-10-19 they run
  after every press however it comes (a tap, a key, the mouse's back
  button, a stick that opens another screen, a scripted press:
  `after_input`), so a screen left by any of them keeps nothing, and
  the mouse's forward button has nothing to reopen.
- **Sign a message** keeps its cards when left: it has a row.
- **Create a vault** opens with its size done for the person, and
  making the vault finishes it: a vault made in one sitting never has a
  row; one with a Customise card done has.
- **Make a new wallet** is finished only when its Back up is: a wallet
  made and not yet backed up keeps the row on Back up until a lock or
  Start over.
- **The Spend tab is kept across a lock**: a route it was given brings
  its row back after a lock, on its open page.
- A row opens the flow's own screen (Make a new wallet, its Back up or
  its vault setup, whichever it was last on), not a detour it opened:
  Add a key from Restore, a vault made for a flow, a key made for a
  slot.
- Rows are ordered by when the flow was begun, noted after each press;
  a flow kept across a lock comes after those noted.
- The wide layout's Home has no tiles for them: the sidebar is there.

### Restart (owner, 2026-10-16; F42)

**Why.** The power sheet offered only Power off. Turning Secure Boot back
on means opening the BIOS at the next start, and a restart is the moment
for it: the maker guides already say to use Restart rather than Shut
down (Dell's: "Shut down can skip the key").

1. **The power sheet offers Restart beside Power off**: **Cancel**,
   **Restart**, **Power off**, Power off still the primary. Restart is
   Power off in everything but its end: the same sheet of what is kept
   and wiped, the same holds (files waiting asks first, decision 5; a
   backup not written holds it, decision 59), the vaults sealed and
   memory wiped as the app ends; then the computer restarts instead of
   powering off. The sheet's title is "Power"; its line on the computer
   reads "The computer powers off, or restarts".
   A restart keeps the memory powered, so before either ends, every file
   waiting in the RAM directory is removed (a seed file copied in from a
   stick, a secret put for the stick), the screen is blanked after the
   goodbye, and init ends the disk process and drops the block cache.
2. **Where.** The PC stick and the Pi. Not Faraday Demo, an app on
   someone's own system, whose sheet stays as it is. The idle power-off
   is unchanged: it never restarts.
3. **The BIOS key.** Where the sheet shows the Secure Boot reminder
   today (a PC stick started with Secure Boot off or unread, not a Mac:
   `secure_boot_reminder`, STARTER §7.5), it shows under the reminder
   line a row **Usual BIOS key** with this computer's key, from its
   maker page (owner, 2026-10-19: "usual", since a maker's models can
   differ and fast startup can skip the key; the guide's code covers
   both), and the guide's QR code as today. The row is a label and its
   value; no other line is added. A computer no maker page matches has
   no row: the reminder and the guide's code, as today.
4. **The keys**, each as the maker's own guide says it
   (`docs/guide/start/maker-*.md`), a field of `Maker` in
   `faraday-guide`, its text in `faraday-strings`:

   | Maker page | BIOS key |
   |---|---|
   | Dell | F2 |
   | HP | Esc, then F10 |
   | Lenovo ThinkPad | F1 |
   | Lenovo IdeaPad, Yoga, Legion | F2 (or Fn+F2) |
   | ASUS | F2, held |
   | Acer | F2 |
   | MSI | Delete |
   | Framework | F2 |
   | Surface | Volume Up, held |

   A maker page that changes its key changes this table in the same
   commit; a test reads both and fails when they differ. The maker is
   matched on the firmware's maker, family and model (SMBIOS); a desktop
   chassis changes no key here (2026-10-19: ASUS's page opens the BIOS
   with F2 on desktops too, and MSI's key is Delete on both), so the
   chassis is not read for it. A maker whose desktops take another key
   adds a desktop key to its row then.
5. **How the machine restarts.** The app ends with an exit status of
   its own for Restart (75 stays the lock's), passed through the shell
   API as a command beside Exit. The image's inittab loop (and the dev
   variant's) keeps the status it ends on and runs `reboot -f` for
   Restart's, `poweroff -f` for any other. The app, not root, still
   does neither itself. The last screen stays up as long as Power off's.
   A restart keeps the memory powered where a power-off lets it fade,
   so Restart never does less wiping than Power off: the app's secrets
   are wiped as it ends (its zeroizing types run as it drops) and the
   kernel zeroes every page freed (`init_on_free=1`), the same path as
   Power off's. Nothing is written to the computer.
6. **Strings** (`core/faraday-strings/src/en/`): "Restart",
   "Power", "The computer powers off, or restarts", "Usual BIOS key", and one
   per key in item 4.
7. Tests.

Ruled out (owner, 2026-10-16): **Restart into the BIOS**, the computer
restarting straight into its firmware screen by the UEFI variable
`OsIndications`, as Faraday Starter does on Windows from the person's
own system. The stick writes no firmware variable: README (Stateless,
"no access to its firmware variables"), `EFIVAR_FS` in the x86_64-uefi
board's `kernel.forbidden`, and the Learn pages that cite it. It would
also need a privileged helper for the write. The BIOS key row does the
same job and writes nothing.

### Cancel: leaving a flow for good (owner, 2026-10-19; F51)

A flow in progress has a way out where the person is, not on its
tab's number (a press on the tab only goes to the flow's tab).

1. **Cancel** at the top of every flow that counts on a sidebar tab: it ends the flow, its number drops, and the
   screen it was opened from is shown as it was seen (F77); the screen
   in the table's last column only when that one is not known.
   A flow opened from a result of Home's search lands on the results, with
   the words still typed, by Cancel and by Back from its first step; a
   page a result opened does the same by Back while nothing else was
   opened after it. Done, a lock and a flow ended or started over drop
   that place, and every other way in lands as above.
2. **Asked first only when something would be lost** that the person
   would notice: a sheet naming it ("Cancel making this wallet? The plan
   and its places are lost."), **Cancel the flow** and **Keep going**.
   A flow with nothing done past its first card ends at once.
3. **Nothing secret is lost silently.** Keys made or loaded stay in the
   session; a vault with unsealed changes asks as a lock does; files in
   For the stick stay. What ends is the flow's own state: its answers, its
   plan, its board.
4. Create's **Start over** stays: it begins the same flow again; Cancel
   leaves it.
5. Tests.
6. **A key flow opened from Make a new wallet has Cancel too** (owner,
   2026-10-24; F115): New key or Make codex32 shares opened for a slot
   (`Action::KeyGen(Some(slot))`), until its key is locked in. It has no
   row of its own and ends no flow: it returns to Make a new wallet on
   its Keys card, the slot as it was (the card always shows). It asks first only
   when rolls, characters, words or a passphrase are entered: the
   dialog "Discard this key?", "What is entered for this key so far is
   discarded, and you return to Make a new wallet.", **Keep going** and
   **Discard**. New key opened on its own (Home, Wallets, Tools, Add a
   key) has Cancel once something is entered and the key is not locked
   in, asking the same question ("What is entered for this key so far is
   discarded.") and returning to where it was opened; with nothing
   entered it has none, and its back link is as it was.

The code: `faraday-core/src/in_progress.rs` (`flow_cancel`,
`cancel_loses`, `flow_end`, `cancel_sheet`; `Action::CancelFlow`,
`Sheet::CancelFlow`; for a key flow `key_cancel_offered`,
`key_cancel_loses`, `key_cancel_end`, `cancel_key_sheet`,
`Sheet::CancelKey`). What each Cancel ends, and what its sheet says:

| Flow | Asks when | The line | Shown after, when where it was opened is not known |
|---|---|---|---|
| Make a new wallet | its Back up's plan begun; or its vault's setup begun; or the wallet made, or a card done past the first | "The plan and its places are lost."; "Its answers and the vault brought in are lost."; "Its answers are lost." | Wallets, or Home when opened there |
| Restore an existing wallet | its vault's setup begun, or a card done past the first | as Make a new wallet's | Wallets, or Home |
| Back up a wallet | always (its row is its plan begun) | "The plan and its places are lost." | the wallet, or the vault's contents it was opened from |
| Spend | a step of the transaction done | "Its steps and any signatures made are lost." | the wallet it was opened on, Home or Wallets |
| Sign a message | a card done past the first | "Its answers are lost." | Wallets |
| Create a vault | a card done past the first other than the size | "Its answers are lost." | Vaults, or Home |
| A key's or a wallet's backup flow, its key not made | past Where it will be kept | "The plan and its places are lost." | Tools, or Wallets for a wallet's |
| A backup flow whose key is made | no Cancel, on its screen or as the flow on screen: it ends only by finishing (owner, 2026-10-19) | | |

The titles: "Cancel making this wallet?", "Cancel restoring this
wallet?", "Cancel this backup?", "Cancel this spend?", "Cancel signing
this message?", "Cancel making this vault?", "Cancel making this key?"
(GPG), "Cancel making these keys?" (Secure Boot). The setup of a
wallet's vaults and a Back up's own flow go with Make a new wallet,
Restore or Back up while their key is not made; one whose key is made
stays, its writes waiting under a row of its own: no Cancel lets go
of F6's and F31's hold. Cancel closes no vault and seals none: an open vault
keeps its changes, and a lock asks about them as it does today.

## Nonce check

**On a window wide enough for the container's pair the check is one card** (owner, 2026-11-24): at the left the file or scan it opened from (a press chooses All inputs), All inputs and a row per input (its number, how many signatures, its verdict, or the warning that names it: a nonce reused, its nonce used before, an input that does not match, in the error role); a row chosen shows only that input's signatures, every warning stays above them, and the buttons act on the whole transaction. It is that card however it was opened: with nothing to check yet, the left holds the ways in (the files in Files to check, **Scan** and **Open Files**) and the card waits for one (owner, 2026-11-26). A small panel draws the page below.

**A signed transaction brought in is checked, not signed** (owner,
2026-10-29). A PSBT that carries a signature and that no key loaded here
is left to sign (each key a key origin names on an input not yet final
has signed it, or is not here), and a finished transaction, open the
nonce check (`Screen::NonceCheck`) from every way in, with no choice in
between:

| From | What opens it |
|---|---|
| The camera | the file read: it lands in Files and its check opens; the way back is to where the scan started. The open spend's own PSBT come back stays with the spend |
| Files | the row's one button, **Nonce check**, in place of **Sign** or **Decode** |
| Tools and Check | **Nonce check**: the finished spend's Send it card, as before; else the first such file in Files; else, on a window wide enough for the pair, the card with its ways in at the left, and on a small panel the camera |

A PSBT that a key here is still to sign goes to signing as before. The
spend's own nonce check on its Send it card is compared with the history
and remembered the same way, and the spend cannot be finished while it
refuses.

The screen is a page (Material 3's top app bar with its way back, the
page under it): the file's name; the nonce check as Send it draws it
(each signature against its key and the transaction, every one wrong
refusing it, a nonce used twice refusing it, each signature under a key
loaded here signed again under both nonce rules and the rule named,
"signed elsewhere" for another device's key, "no key origin" for a
signature whose key no origin names, as in a final raw transaction, and
"finalized" for one under a key here read from a final witness); then,
where nothing is wrong, what a person does with a signed transaction:
**Save to a stick** (the finished transaction as `{name}-final.txn`, or
the file as it came; **Remove** while it waits For the stick), **Decode
it**, **Show the raw hex** and **Show as QR** for a finished one, and at
the end **Another** (the camera) and **Done** (back to where it was
opened from), the
PSBT's code for one still wanting signatures ("Not finished: more
signatures are wanted"). A PSBT with every signature it needs is
finished here as Spend finishes one. A wrong signature offers nothing
to carry on ("Not finished: a signature is wrong"), and nor does a final
`scriptSig` or witness that does not match the output it spends, with or without a
signature row ("Not finished: signing data does not match its output", or
"Not finished: final fields do not satisfy the script they spend" where its
shape matches and the script's interpreter refuses it (a final taproot
key-path signature that fails, signed over the annex when the witness has
one, and a script-path signature of a Tap miniscript leaf that fails are
refused so; a leaf that is no miniscript, or of another leaf version, or
is exactly `DUP HASH160 <h> EQUALVERIFY CHECKSIG` spent with a key of an
unknown type (neither empty nor 32 bytes, no element over 520 bytes) and a
non-empty signature, is not run, so Finish does not refuse it, and a
64-byte element on it is data there. A Schnorr signature row of such a
leaf that would read Invalid is rewritten as not checked and counts no
key: a final one as an ECDSA final row of a script not run does, and one
in `tap_script_sigs`
under a leaf the input files with a control block that commits to the
output and states the leaf version of the block, so Collect takes the
file (an ECDSA partial row on a script not run is not so: forged or
unverifiable it stays wrong and Collect refuses it). Under
`OP_CODESEPARATOR` a signature that verifies reads as not run too, the
message worked out being no true one. An element of 65 bytes ending in a
sighash byte other than 00 and 01, and a true signature with 00 appended,
are data to Finish on such a leaf but still refused by Collect, which
cannot tell them from a signature. A true partial row reads Valid and
counts no key; its headline is the count signed and sound ("valid") on a
leaf that drops, and "not checked" (the unchecked count) on a leaf with
`OP_CODESEPARATOR`; a forged one reads "not checked", a key loaded here or
not, and never "a signature is wrong". A row's own text says its key is not
counted because its script was not run, never that it has no origin. A
partial row alone leaves the headline at "not checked", not "a script was
not run". Collect takes no final witness that reads as not run for an input whose
rows finish without it, whichever file brought the witness or the rows
and in whatever order, each input judged alone; keeps an own row over a
file's for the same key and leaf where the file's reads not checked and
the own does not read wrong, an output being read (a separator leaf's
included; on a run leaf a forged row is refused); and keeps an own script
entry that commits to the output over a file's entry of the same control
block that does not. A final witness the output judges true (a run leaf, the
key path) stands over one for a leaf not run, in either order. Where the spend
and a file differ and the device cannot judge between them, Collect refuses
the file in either order and says so without calling the file wrong: two
different final witnesses for leaves not run (or with no output stated to
read them), two different rows for one key and leaf with no output stated on
either side, and two different scripts for one control block with no output
stated. A file that brings a row for a key and leaf the spend lacks, or
holds differently, is refused too when neither the spend nor the file states
the input's output (an honest signer needed the output to sign, so an honest
file states it); a row equal to the spend's is no new row. Where a spend's own
statement of the output is false (a previous transaction of another txid),
that is the reason given, not that no output is stated. A file's wrong
script at a control block the spend lacks is taken with no
output stated, and a later true file repairs it. Two different final
witnesses for leaves not run are refused unless rows that finish the input
beat both, and the same refusal covers a `final_script_sig` on a non-taproot
script not run. The filed leaves and the leaves holding `OP_CODESEPARATOR` of an
input are worked out once per input, a control block check per entry and a
script read per entry; a row then costs a signature check and a read of its
leaf's script, so under a large leaf it costs a pass over that leaf for
each row. A key of an unknown type inside a larger Tap miniscript leaf is
refused, though consensus takes it), one
error line per input; the headline says so when no signature that stands
is wrong and no nonce repeats, an unread input or an unchecked row on
another input notwithstanding), nor a PSBT with an input, final or not,
whose previous transaction is of another txid or lacks the output it
spends, or a final input that states no output ("Not finished: an
input's output cannot be read", no Save to a stick, no Show as QR), nor
one with an input, final or not, whose `witness_utxo` states another
output than its previous transaction of the right txid (the transaction
is the one a node reads: the headline says how many inputs "state an
output their previous transaction does not", the line below says "Not
finished: an input states an output its previous transaction does not",
and a signature made over the stated amount reads wrong against it).
The disagreement is what is said when no signature is wrong and no
nonce repeats, beside another unread input or a failing witness too (the
failing witness's own rows read Invalid and do not count); a wrong
signature on any other row (a signature over the stated amount on the
disagreeing input itself included), or a repeated nonce, is what is
said otherwise. An input not yet final that
merely states no output, and a partly signed PSBT whose inputs are
honest, are offered as they are. A raw transaction
whose inputs state no output they spend is checked against the PSBT in
Files of the same transaction, as Decode reads its amounts; with none,
its headline says how many inputs could not be checked.

A cosigner's file brought into a spend (Collect) is refused, by name,
whatever the spend's own copy holds, when it states something false on
its own (a `witness_utxo` against its previous transaction, a previous
transaction of another txid or without the output) or when its
`witness_utxo` differs from the output of a previous transaction of the
right txid the spend holds, or from the `witness_utxo` the spend states
where neither holds such a previous transaction (a bare one proves nothing:
the spend keeps its value, and the refusal says the two state different
outputs and neither is proven); final or not, and the spend's PSBT stays as
it was, a later clean file still collecting. Of two previous transactions
the one of the right txid is kept, its hash proving it; a `witness_utxo`
alone proves nothing and repairs nothing. Where the spend itself holds a
false statement no file fixes, the reason is the spend's, naming no file.
A repair is all or nothing across inputs: a file repairing one input
while another stays false is refused, blaming no file, and a single file
repairing every false input is the way out.

The check is made when the file opens and again whenever the keys,
wallets or network loaded change, a key already found to have used its
nonce before staying found; a change of the history alone compares it
again.

### Nonce history

**The nonce check remembers, in an open vault, the
signatures it has checked**, and refuses a signature whose key used the
same nonce before on another message, in this session or any before it.
A key that signs two messages with one nonce is given away to anyone who
sees both, so the second is never finished here.

**What is remembered.** One entry per signature that verifies: the x
coordinate of its key, its nonce point (ECDSA's `r`, or BIP-340's `R.x`,
on the key path, the script path, partial fields and final witnesses
alike) and the sighash it verified against. This device's own signatures,
a cosigner's brought in by Collect, and every signature of a file the
Nonce check page opens are remembered alike, but only under a key proved
here, derived at the place the file states for it by a key of a wallet
registered here or by a loaded master; any other key, a fingerprint filed
beside it or not, is neither remembered nor compared. A row not checked (no output
stated, a leaf not run, a preimage) has no message, and is neither
remembered nor compared. The entries of one transaction are kept
together, as `docs/VAULT.md` §7 writes them.

**What reuse is.** The same key and the same `r` over a different
message. The same signature again (another file, a copy of the
transaction) is no fault. Each key is compared with itself only: anyone
can make a valid ECDSA signature over any public `r` under a key worked
out from it, so a file could otherwise claim a key was given away.

**MuSig2.** On the spend, a cosigner's partial signature that verifies
(F220) is remembered under the participant's key, its first public nonce
point as `r`, and SHA-256 of the sighash and the aggregate nonce as the
message: the same round collected twice is the same entry, and that
nonce in any other round is reuse. A public nonce with no partial is not
remembered. The Nonce check page remembers the final signature only.

**When a nonce was used before.** The nonce check's headline is as for a
nonce used twice, and under it one line per key, "{key}: nonce used
before, on another transaction, on inputs {i}"; nothing finishes, and
neither the spend nor the Nonce check page offers **Save to a stick** or
**Show as QR** ("Not finished: a nonce was used before"). A nonce used
twice inside the transaction is refused the same way on the spend, and a
spend refused gives no part file for the next signer either. A refusal,
once found, stays until that spend is closed (or the Nonce check page
leaves that file), even if the vault is closed or the history turned Off.
There is no way past it (F136, F227).

**The line under the headline**, the same on Send it and on the Nonce
check page:

- "Not seen before in this vault", or "Not seen before in {n} open
  vaults";
- "Not checked against this vault: {n} nonce records do not read",
  amber, not a refusal: a record that does not read is kept as written
  (F194), and a read-only vault (a newer format) is compared against
  nothing;
- nothing with no vault open or the setting off. What the history is
  and what it cannot show is Learn's.

**Vaults.** The history is read when a vault is unlocked and written
into every open vault when the vaults are sealed, as signed amounts are
(`docs/WALLETS.md` §3.3); a record read from one vault is never copied
into another. With two vaults open a signature is compared against both.
A vault opened during a spend compares the spend's signatures, and the
Nonce check page's, again, and they are written at the lock. A vault
locked alone writes what is waiting and leaves; the others keep it.
Nothing is kept across a lock outside a vault: **Lock without sealing**
loses what was not yet written, as any change. A vault keeps up to
10,000 entries, the oldest transaction dropped first, and at its ceiling
nonce records are dropped before signed amounts (`docs/VAULT.md` §5).

**The setting.** Settings' **What is remembered** card has a row **Signatures made, for
the nonce check**, with **In an open vault** · **Off**, the status line
"{n} signatures remembered" under it over the open vaults. Off, nothing is remembered, compared or
drawn, and a vault's records are neither read nor added to; at the
vault's ceiling they still go first, as above.
The default is **In an open vault**.

**What it does not show.** It sees only signatures brought in or made
here, while the setting is on and a vault is open, per vault, up to its
cap. A dishonest signer can leak a key without reusing a nonce, so a
clean history does not show a signer is honest. Sibling keys of one xpub
that share a nonce are caught only inside one transaction, by the rule
above. Whoever opens a vault reads each checked input on chain by its
`r`, transactions of wallets not held here included, and a file vault
grows about 200 bytes a signature.

## Decode a transaction, Check a signed message, Check an address and Read a Bitcoin Core wallet

Tools' tiles open each tool on what waits in Files: on the file itself
when exactly one waits, on a list of the waiting files to choose from when
several do, and, with none, on the shared empty part (`nothing_to_work_on`
in `screens/parts.rs`): the line that says so and, on the same card,
**Scan**, **Open Files** and, while a stick is attached and no key is
open, **Bring in from** that stick, which comes back to the tool when the
stick is pulled. Practice's sample message stands in for Check a signed
message's file. Check an address counts only text files, reads one at
once and ends its result with the same **Another** and **Done**. Each result ends with **Another** (the list, or the empty
part again) and **Done** (back to where the tool was opened from: Tools,
Check or Wallets); a next step is the filled button where one exists:
**Open the wallet** on a signed message or an address found in a loaded
wallet. Sign a message's result offers **Check it**, which opens Check a
signed message on the signature just made, with Done back to the result.
Read a Bitcoin Core wallet opens the same way on its wallet files and ends
with **Another** and **Done**; its Take to Wallets stays on the result.

## Check a signer

The flow, its screen and its findings are in `docs/SIGNER-CHECK.md` (§3, the flow; §4, the screen).

## My seed makes my wallet

**Faraday shows what a seed makes, and the person checks it.** A person
who set up a hardware wallet types its words (or scans its SeedQR) and
its passphrase, picks the account their wallet app uses, and Faraday
shows the fingerprints, the account's xpub and its first receive and
change addresses, each whole. The person holds them against what the
wallet app and the hardware wallet show. Nothing has to be typed or
scanned from the wallet app to get a result. At the end the person drops
the seed or keeps it loaded. Its screen
is `docs/DESIGN.md` §5, My seed makes my wallet.

| From | What opens it |
|---|---|
| Check | its first row, **My seed makes my wallet**: the Seed card open |
| Tools | the tile **My seed makes my wallet** in Keys and seeds, after **Explore a key**, its line "Seed words to its xpub and addresses", found by BIP-32, BIP-39, BIP-84 in Find: the same. Tools stays the list of every flow; Check is a second way in |

It opens with nothing needed first, no key and no wallet. The screen is a
step flow (`Screen::SeedCheck`) of four cards: **Seed**, **Passphrase**,
**Account** and **Result**.

1. **Seed.** **Type the words** (Add a key's BIP-39 form: the count
   **12 · 15 · 18 · 21 · 24** over its boxes, every word list it reads),
   **Scan a SeedQR** (Standard and Compact; the scanner titled "Scan the
   SeedQR") and, where keys are loaded, **A key loaded here**, a row per
   key by its fingerprint with its "passphrase" mark. Decisions 8 and 9
   hold: with a stick in, Type the words and Scan a SeedQR open the sheet
   that asks for it to be pulled. **SLIP-39 shares**, **codex32** strings
   and **Seed XOR parts** are rows too (Add a key's forms, typed or
   scanned here: a codex32 string or SLIP-39 share scanned in this
   scanner fills this card, not Add a key). Seed XOR's parts make words
   and go on as typed words; SLIP-39's shares wait for Passphrase, which
   is their own encryption passphrase; a codex32 backup is a master seed
   with no words: it skips Passphrase and the card closes on its
   fingerprint alone.
   **Krux code**, the last of the forms (a loaded key's row comes after them), has Add a key's two ways to read a code,
   **Scan a Krux code** and **From Files**: the code's passphrase sheet
   asks as everywhere, and the words it holds go on as typed words, to
   Passphrase. Cancel on the sheet leaves this card with nothing taken.
   The words are whole once their checksum holds, and the card closes on
   "{n} words". A key loaded here skips Passphrase: it is the key as
   loaded.
2. **Passphrase.** **No passphrase**, or **Passphrase** and **Passphrase
   again**, each behind its eye, as New key's Key card asks them, with
   **Use this passphrase** once they match. A SeedQR read on the Seed
   card asks it here, as typed words do. The card closes
   on "Fingerprint 73c5da0a", with " · with a passphrase" where one was
   given. **Change** on Seed or Passphrase takes the key again, and
   works out the Result again if an account is picked.
3. **Account.** The accounts a wallet app makes from one seed, a list
   row each, at account 0 and the network in use (coin type 0 on
   mainnet, 1 on the test networks), each with its path and the start
   its addresses have:
   - **Native SegWit**, BIP-84, `m/84h/0h/0h`, "Addresses start bc1q";
   - **Taproot**, BIP-86, `m/86h/0h/0h`, "Addresses start bc1p";
   - **Nested SegWit**, BIP-49, `m/49h/0h/0h`, "Addresses start 3";
   - **Legacy**, BIP-44, `m/44h/0h/0h`, "Addresses start 1";
   - **Multisig**, BIP-48, `m/48h/0h/0h/2h`, "A cosigner's key";
   - **Another account or path**: Explore's path field and script
     buttons (an account path such as `m/84h/0h/3h`, or `m/48h/0h/0h/1h`
     for a Nested SegWit multisig), with **Use this path**.

   (On the test networks the paths read `1h` for coin type and the
   starts tb1q, tb1p, 2, m or n.) A press on a row picks it and opens
   the Result; the card closes on the row, "Native SegWit ·
   m/84h/0h/0h", and **Change**.
4. **Result.** What the seed makes at that account, worked out on the
   press that picked it (and again on a seed or passphrase taken again).

**How the account is picked** (decided here). Nothing is assumed: the
person picks the account their wallet app uses, and every result names
its path and script. A list rather than all four at once: the result is
then one account's few strings, each whole, to be read against the
wallet app's one screen; four accounts side by side would be four xpubs
and eight addresses to tell apart. Each row's address start lets a person
who does not know the BIP number find the account from the addresses
their wallet app shows. A wrong pick is seen at once (the addresses do
not match), and **Change** on Account, or **Another account** on the
Result, picks again with the key kept.

**The Result** shows, as fact rows:

- **Fingerprint**: the key's, with " · with a passphrase" where one was
  given; and **Without the passphrase**, the same words' fingerprint with
  no passphrase, where one was given. Both are there to be held against
  what the hardware wallet shows with its passphrase and without it, so
  that a passphrase typed wrong (or a wallet set up without one) shows
  as a fingerprint that differs. A key loaded here with a passphrase
  has the row where its words are kept (a BIP-39 key).
- **Path**: the account's, `m/84h/0h/0h` (DESIGN.md §4.6).
- **Script**: in DESIGN.md §4.6's words (Native SegWit, Taproot, Nested
  SegWit, Legacy), "Multisig · Native SegWit" for BIP-48's `2h` and
  "Multisig · Nested SegWit" for its `1h`.
- **Xpub**: the seed's at that path, whole, its origin
  `[73c5da0a/84h/0h/0h]` before it. Where SLIP-132 names a spelling for
  the script (a zpub for BIP-84, a ypub for BIP-49, a Zpub and a Ypub for
  BIP-48), a segmented button over the row shows it or the plain xpub,
  SLIP-132's first, since wallet apps show one or the other; BIP-86 and
  BIP-44 have the xpub alone. It opens its QR sheet.
- **First receive address** and **First change address**: address 0 of
  the account's receive chain and of its change chain; whole, in groups
  of four; the receive address opens its QR sheet, the change address
  nothing. A multisig account has none: its addresses are the whole
  wallet's, made from every cosigner's key, and are checked on the
  wallet's own page once it is loaded.

Every string is shown whole (DESIGN.md §4.5), since a check by eye of
the first and last characters is the check an attacker's address is made
to pass.

**Compare with the wallet app's** (decided here: kept, small). A text
button on the Result, for a person who has a file or a QR code at hand.
It opens one outlined text field (typing and a paste) and under it one
row of **Compare**, **Scan** and **From Files**; Enter in the field
compares as **Compare** does and Escape closes it. It checks what is
given against the account picked:

- an extended public key in any spelling, with its origin: its public key
  and chain code against the Xpub row's, at the Xpub row's path. A key
  whose origin is at another path is not this account's: "Does not match",
  with the key's path named. A bare key, with no origin, is refused
  ("its key has no fingerprint and derivation path"), as everywhere;
- an address of the network in use: among the first 100 addresses of
  the account's receive and change chains, found where it is ("Receive
  address 7 · m/84h/0h/0h/0/7"); deeper is Explore's Find an address;
- a descriptor, a BIP-388 policy or a wallet file, read by Files' reader
  (`core/faraday-intake/src/wallet.rs`, `read_wallet`): matched at
  its own origin paths, as Restore matches a seed to a described wallet
  (`faraday/faraday-core/src/restore.rs`, `restore_refusal`), public key
  and chain code compared, and the key's path named where it is not the one
  picked ("This seed's key is at m/84h/0h/1h"). For a multisig this is the whole wallet's answer, which the
  Result alone cannot give.

It answers with one result line: "Matches" in `OK` ("This seed is key 2
of this wallet · 2 of 3" for a multisig's), or "Does not match" in
`ERR`, with one line under it where one says more: "It matches without
the passphrase" (the same seed with no passphrase makes it; a passphrase
not given is never searched for), or "The fingerprint is this seed's;
the xpub at {path} is not" with the warning glyph (an origin naming this
seed whose key is not, so the file is wrong or was changed). An
extended private key, a seed, or a file holding a seed or a private key, is
refused ("A private key: not taken here") when Compare or Enter is
pressed, or as it is scanned or taken from Files, and the field is
emptied; a value over 16 KiB is refused the same way with its size ("Over
16.4 KB: not taken here"); a value of
another network, or one none of the readers takes, is refused with the
reader's own line. Why kept: a person with the wallet app's file or QR
code gets a match without reading 111 characters, and a multisig's
wallet is checked whole; why small: it is never needed for a result, so
it is one text button, one field and one line, with no search across
accounts.

The Result's actions: **Another account** and **Another seed** (text
buttons; Another seed drops the key and opens Seed), **Compare with the
wallet app's** (a text button), **Keep this key** (outlined) and
**Done** (filled).

**Drop the seed or keep it** (decided here; the owner's call,
2026-11-14). A seed typed or scanned here is held in `faraday-keys` for
the check alone, as the Sweep sheet holds its private key: not among the
session's keys, not in the sidebar, used only for the derivations above
through public reads. At the end the person chooses:

- **Done** drops it, wiped as any key is (`docs/KEYS.md`), and goes back
  where the flow was opened (Check or Tools). So do Another seed,
  Cancel, leaving the screen, the idle lock and a lock: only Keep this
  key keeps it.
- **Keep this key** loads it into the session's keys as Add a key loads
  a typed key (`Keys::add_words_with`, its words and passphrase, the
  label Add a key gives it): it is then the same as a key loaded by Add a
  key (`docs/KEYS.md`), on Home by its fingerprint with its
  "passphrase" mark, a signer for the session's wallets, its words
  behind their reveals, and dropped at a lock or power-off as every
  loaded key is. It leaves with Add a key's toast "Key {fingerprint}
  added" and goes back where the flow was opened. Add a key's refusals
  hold: with a stick in, its press opens the Pull sheet (F357 point 2); a key
  already loaded is not loaded twice; Practice keeps only a sample key.

Why the choice is the person's: the seed is often the hardware wallet's
own, which the person came to check and not to keep, and a key kept
without being asked for is a secret left on the device and a signer in
the session; yet a person setting up a wallet on Faraday often wants the
key next, and typing the words a second time in Add a key is a second
chance to get one wrong. Done is the filled action, so the default ends
with nothing kept. A key picked under **A key loaded here** was loaded
before: the Result has no Keep this key, and Done leaves it as it was.
Practice takes only a sample key here, as Add a key does
(`Keys::is_public`), and refuses any other with Add a key's line.

What the flow keeps is public (the fingerprints, the xpub and addresses
worked out, a value given to compare) until it is left or a lock. It
keeps nothing once its screen is left, so it has no row in Flows in
progress. The derivations take `c: &Compute` and run on the press that
picks the account (or completes a card), and a compared address's search
ticks as Explore's Find an address does
(`faraday/faraday-core/src/explore/addresses.rs`), so drawing only reads.

**What it is built from**, so that nothing is written twice:

- the Seed card's words: Add a key's BIP-39 form
  (`faraday/faraday-core/src/screens/entry.rs`,
  `faraday/faraday-core/src/forms.rs`,
  `faraday/faraday-core/src/word_entry.rs`), and its Scan a SeedQR with
  decision 52's sheet (`faraday/faraday-core/src/qr_view.rs`,
  `ScanPurpose::Seed`);
- the passphrase: New key's Key card's two fields;
- the holding of the key for the check alone: the Sweep sheet's way in
  `faraday-keys` (its own slot beside the session's keys, wiped on Done
  and on a lock); Keep this key: Add a key's load
  (`Keys::add_words_with`, `Faraday::typed_load`);
- the account's xpub and addresses: `faraday-keys`' extended public key
  at a path (`core/faraday-keys/src/operations.rs`, `xpub_at`) and
  Explore's addresses at a path;
- the account rows, the path field and the script buttons: Explore's
  (`faraday/faraday-core/src/explore/mod.rs`, `PRESETS`);
- an xpub's spellings: Convert an xpub's (`core/faraday-bip/src/slip132.rs`:
  `decode_xpub`, `key_facts`, `encode_xpub`);
- Compare with the wallet app's: Files' reader (`read_wallet`) and the
  wallet's addresses (`faraday_bip::policy::WalletPolicy`, `address_at`),
  Restore's origin match (`restore_refusal`), Explore's address search
  (`explore/addresses.rs`), and the reader Check an address's scan goes
  through (`faraday/faraday-core/src/scan_read.rs`, `Kind::Address`).

**Tested against** published vectors and an implementation Faraday did
not write (`docs/STANDARDS.md` §0): BIP-84's, BIP-86's and BIP-49's test
accounts (`tools/vectors/addresses/`), whose published account xpub
(and SLIP-132 spelling) and first receive and change addresses are the
Result's rows; BIP-44, which publishes no vectors, against Bitcoin
Core's xpub and addresses for the same account; BIP-48's cosigner xpub
against btclib and btcd; BIP-39's English vectors under `TREZOR` and the
Japanese case (`tools/vectors/bip39/`) for the fingerprint with a
passphrase and without it; BIP-32's test vectors 1 to 5
(`tools/vectors/bip32/`) for a path named by hand; and every derivation
against btclib and btcd, as the cross-check's `bip32` and `addr` areas
run them (`tools/crosscheck/area_bip32.py`,
`tools/crosscheck/area_addr.py`), and a SeedQR against its area
(`tools/crosscheck/area_seedqr.py`). Built: a test for each account row, for
Keep this key (the key loaded as Add a key loads it, refused with a
stick in) and for Done, Cancel and a lock (the key gone).
**Practice** (`docs/MODES.md` §6). Built: the passphrase fields offer
`faraday` (MODES §6.2), and a SeedQR is read through the read sheet. Not
built: the Seed card's word sample and its scanner's sample, and the
compare samples. The design: the Seed card hands Use a sample the
next word sample, as Add a key does, and its scanner that sample's
SeedQR; the passphrase fields offer `faraday` (MODES §6.2). With test
key 1 and **Native SegWit** picked, the Result shows sample Spending's
account xpub (a vpub, or the tpub) and its first receive and change
addresses (MODES §5.3), the same strings sample Spending's wallet shows
in Practice, so the check can be tried as it is meant, by holding two
screens side by side; Taproot shows sample Taproot's. Compare with the
wallet app's hands, in turn, Spending's descriptor, its xpub with its
origin, the same xpub bare, Spending's receive address 0, and a value of
another sample, so that a miss is seen too. Keep this key keeps the
sample key as Add a key does. Its ? opens Learn at Verifying and Tools.

## Check a multisig setup

**Faraday shows what a wallet of several keys is, and the person checks
it.** A person who has a multisig wallet's descriptor, a multisig setup
file or a BIP 129 record (from a coordinator, a hardware wallet's
export, a backup sheet's code) brings it in, and Faraday shows its
quorum, its descriptor checksum and whether the checksum holds, and
each cosigner's fingerprint, path and whole extended public key, the
same rows, in the same order, as the confirmation sheet every wallet of
more than one key comes in through (F254). Each key carries a mark
(F286): "Yours, can sign", "Checked by you", "Not checked" (a press ticks
it, another unticks it) or a red cross for a key that claims a loaded key's
fingerprint and is not that key; one line under them says how many are not
checked or "Every key checked", and the descriptor checksum is the last
row, a typing check and not proof. The sheet's hold adds the wallet
whatever is ticked, and the confirmation reads "{name} added" or "{name}
added · 2 keys not checked". With a key loaded here, or a
seed given to the check, it says which cosigner that key is. The person
holds the rows against every other signer's device and the coordinator.
Nothing is added to the session unless the person asks, and then only
through that sheet. The sheet is skipped for a wallet whose every key is
a key loaded here at its path, for a wallet of the person's own vault
and for Load samples (`docs/WALLETS.md` §3.5); several held at once get
one sheet each, "{i} of {n}", and Cancel drops only the wallet shown. Built, checked
against next, but for what section 09 of `docs/spec/` lists open for it: Files' **Check this
setup**; the code
paths under "What it is built from" are main's. Its screen is `docs/DESIGN.md` §5, A multisig setup.

| From | What opens it |
|---|---|
| Check | its row 7, **Check a multisig setup**: the Setup card open |
| Tools | the tile **Check a multisig setup** in Wallets, after **Restore an existing wallet**, its line "Its quorum, checksum and cosigners", found by BIP-380, BIP-388, BIP-129 in Find: the same. Tools stays the list of every flow; Check is a second way in |
| Files | a wallet file's row's ⋮, **Check this setup**, on a file of From the stick or For the stick that Files reads as a wallet of more than one key (the Setup card's own pick lists From the stick's files); not offered on a file of one key or one that does not read as a wallet. That file is the setup, and the Result (or the refusal line, where the file is refused) shows at once. Back from the Result goes to the Setup card, and Back from that lands on Files |

It opens with nothing needed first, no key and no wallet. The screen is
a step flow (`Screen::MultisigCheck`) of two cards, **Setup** and
**Result**. Restore an existing wallet and the Descriptor checksum tool
stay as they are: Restore still makes a wallet from seeds, and the tool
still takes any descriptor typed; this check is where a setup of several
keys is read and shown whole without making anything.

1. **Setup.** The ways in, a row each:
   - **Scan**: the scanner titled "Scan the wallet's setup", taking a
     descriptor, a BIP-388 policy or a setup file as a static or
     animated code, `ur:crypto-output` included (`docs/QR.md`); a
     code read here goes to this card, named "Scanned", and is not put
     in Files;
   - **From Files**: the files Files reads as a wallet (Files' reader,
     `read_wallet`), a row each by name with the shape it reads as,
     newest first; files of one key are listed dimmed with "One key",
     and files that do not read are not listed;
   - **A wallet loaded here**, where a wallet of several keys is
     loaded: its wallets by name and shape, to be checked again against
     a device (a loaded wallet was confirmed when it came in);
   - **Paste**, on Faraday Demo only: the Scan's scanner's own Paste;
     the text goes through the pasted-text classifier (`docs/SCANNING.md`
     §4.6) and, where it is a wallet description, to the same reader.

   From Files and A wallet loaded here are the step's pick (`ShowFlow::pick`),
   under "Choose a setup", with "No multisig setup to check" where neither
   has a row; a file's setup is named by the file, a loaded wallet's by the
   wallet.

   A setup read has its name and shape as the Setup row of Your choices,
   and works out the Result on that press.
2. **Result.** The confirmation sheet's rows, then the page's own rows
   and actions (below).

**What each kind of input does.** Every way in reaches one reader,
Files' `read_wallet` (`core/faraday-intake/src/wallet.rs`), so the
check reads exactly what loading would read:

- **A descriptor** (`wsh(sortedmulti(…))`, `sh(wsh(…))`, `sh(…)`,
  `tr(…)` with `sortedmulti_a`, `multi_a` or a tree, `musig(…)`, a
  miniscript) with its checksum or without: read whole and kept as it
  arrived, never written out again from its keys (`docs/WALLETS.md`
  §3.2).
- **A BIP-388 policy**: its template and keys, read as a descriptor.
- **A multisig setup file** (Coldcard's, Sparrow's, Nunchuk's,
  Specter's, Caravan's, a Sparrow or Specter wallet `.json`): read as
  Files reads it; such a file carries no descriptor checksum, so the
  checksum row is worked out here and says so.
- **A BIP 129 record** (its descriptor record, `faraday_bip::bsms`):
  read whole, its first address checked against the wallet it states,
  as Files checks it; a record whose address is not the wallet's is
  refused. A BIP 129 signer's record (one key) is not a setup.
- **A loaded wallet**: its own descriptor, as kept on it.

**What it refuses**, each as one result line in `ERR` on the Setup
card, which stays open, with no Result drawn (nothing of a refused setup is shown
as if it held), the line coming from the reader where it has one:

- **A file or text that does not read as a wallet**: the reader's own
  line ("Not a wallet: {why}", `wallet_not_a_wallet`, naming a JSON file too
  deep or too long, an encrypted Electrum wallet, a SLIP-132 key of
  another script than the file's).
- **A checksum that does not hold**: "The descriptor checksum does not
  hold: given {given}, the descriptor gives {worked out}". A checksum
  that fails says the text was mistyped or changed, so the keys it
  carries are not shown.
- **A key without its origin** (a bare xpub, or one with no fingerprint
  and derivation path): "A key of this wallet has no fingerprint and
  derivation path", Files' line. It stays refused: without its origin
  no key here or seed can be matched to it, and a guessed path is never
  taken.
- **A private key or a seed** (a descriptor holding an xprv or a WIF, a
  file with words): "A private key: not taken here", nothing of it kept
  or drawn, as My seed makes my wallet refuses it; a paste of one is
  refused as the scanner's Paste refuses it (`pasted_secret`) and
  cleared.
- **A wallet of one key**: "One key: not a multisig setup". My seed
  makes my wallet checks a single-key account.
- **A wallet of another network** than the one in use: "That is of
  another network", as Compare gives it.
- **A wallet whose keys repeat** is not refused, as Restore does not
  refuse it: each repeat has the warning line the Descriptor checksum
  tool gives ("Key 2 is the same as key 1", `docs/WALLETS.md` §7), above
  the cosigner rows.

**The Result.** First the rows of the confirmation sheet (F254), drawn
by the same code as the sheet's body, so that the person learns one
layout, with the key marks and ticks of F286 (a wallet loaded here shows
that wallet's marks):

- the **shape** in the wallet's own words (`Session::shape`): "2 of 3 ·
  native SegWit multisig", "2 of 3 · Taproot multisig", "3 of 3 ·
  MuSig2", "4 keys · Taproot key and leaves", "3 keys · miniscript with
  conditions"; and the name, where the setup gives one;
- per cosigner, in the descriptor's order: **Key 1**, **Key 2** and on,
  its fingerprint, its path from its origin (`m/48h/0h/0h/2h`), and its
  extended public key whole, mono, in groups of four, wrapped and never
  cut, in the spelling the setup gives (an xpub, or the Zpub a setup
  file carries); "Yours" after the path where a key loaded here gives
  that same extended key (public key and chain code) at that path, and
  "Yours · your single-key account" where that path is a single-key
  account's (BIP 44, 49, 84, 86), as the sheet marks it;
- the **Descriptor checksum**, its eight characters, then "holds" in
  `OK` where the setup gave one and it held, or "worked out here, none
  given" for a setup file that carries none;
- for a `tr()` wallet with a script tree, the key path line
  (`docs/WALLETS.md` §3.4): "Key path: none (unspendable)", "Key path:
  {key} alone", or the danger line for a key not of the wallet, in the
  error colour.

Then the page's own rows:

- **Quorum**, where the shape does not state one, as the wallet's
  quorum is worked out everywhere (`Session::quorum`, from
  `Session::spend_ways`): a script that states m of n is that; a MuSig2
  wallet is n of n, every key; a script tree or a miniscript reads "{m}
  of {n} seeds", m the fewest seeds of any way to spend and n the
  distinct seeds, and every seed where the ways cannot be worked out.
  Such a wallet is never read as 1 of n.
- **Ways to spend**, for a script tree or a miniscript: one line per way
  the script can be satisfied (`WalletPolicy::spend_paths`), the keys it
  needs by number and its wait, as the wallet card's Spend paths read
  ("Key 1 and key 2 · any time", "Key 3 · 52,560 blocks after each coin
  arrives · about 365 days"), the key path first for a `tr()` wallet. A
  script with more ways than the list holds reads "More ways to spend
  than are listed here" and lists none. A wallet that states its quorum
  in its script has no such row.
- **First receive address**: address 0 of the wallet's receive chain,
  whole, opening its QR sheet; for a BIP 129 record, with " · as the
  record states". It is the one address every coordinator shows when a
  wallet is set up.

**Which cosigner a key is** (its origin matching). For every key loaded
here, its extended key is worked out at each cosigner's own origin path
whose fingerprint is the key's, and public key and chain code compared,
as Restore matches a seed to a described wallet (`restore_refusal`) and
as the register sheet marks "Yours". A match marks that cosigner's row
"Yours". A fingerprint that is a loaded key's whose extended key at that
path is not marks the row with the warning glyph and "The fingerprint
is {fp}'s; the key at {path} is not": the setup is wrong or was
changed. A key matching no cosigner is not named.

**Check a seed against it** (a text button on the Result), for a seed
not loaded here, such as a hardware wallet's own: the Seed and
Passphrase questions of My seed makes my wallet follow the Result as
steps of the same flow (F351 point 3; they do not add to its step
count), their answers rows of Your choices (**Type the words**, **Scan
a SeedQR**; **No passphrase** or the passphrase typed twice), and the
seed is matched as a loaded key is and the Result shown again. Its answer is
one result line: "This seed is key 2 of this wallet" in `OK`, that row
marked "This seed" (a seed that is several cosigners reads "This seed is
keys 1, 3 of this wallet", each row marked); "Not a key of this wallet: check the words or the
passphrase" in `ERR`, with "It matches without the passphrase" under it
where the same words with no passphrase make a cosigner (a passphrase
not given is never searched for), or the warning line above where the
fingerprint is a cosigner's and its key is not (under the key line, where
the seed is another cosigner's key). The seed is held in
`faraday-keys` for the check alone, as My seed makes my wallet holds
it, and dropped, wiped as any key is (`docs/KEYS.md`), as soon as its
answer is worked out (only its word count and fingerprint stay, as the
rows of its questions), and before that on Back to the Result, the
Setup card opened, Cancel, the idle lock and a lock; it is never loaded from here, so
the Result has no Keep this key (Add a key loads a seed). Decisions 8 and
9 hold: with a stick in, Type the words and Scan a SeedQR open the sheet
that asks for it to be pulled.

**Add this wallet** (decided here: offered, through the sheet). A person
checking a setup they are about to use often wants it loaded next, so
the Result offers **Add this wallet** (filled) while the wallet is not
loaded. It never adds the wallet itself: it opens the confirmation sheet
(F254) over the page, with its rows, its compare line and **Hold to add
this wallet**, and only the hold adds it, as every wallet of more than
one key comes in; Cancel on the sheet leaves the page as it was. Once
added, the page says "Loaded here as {name}" and the filled button is
**Open the wallet**, which opens it in Wallets; a wallet already loaded
(the same descriptor, or the same keys in the same template; never the
8-character checksum alone, which another setup can share) reads so
from the start.
The page leaves out the sheet's compare line: comparing is what the page
is for.

The Result's actions: **Another setup** (a text button, opening Setup),
**Check a seed against it** (a text button), the next step, filled
(**Add this wallet**, then **Open the wallet**), and **Done** (a text
button), which goes back where the flow was opened (Check or Tools).

What the flow keeps is public (the setup read, the rows worked out)
until it is left or a lock, but for a seed given to Check a seed against
it, which is a secret held as above. It keeps nothing once its screen is
left, so it has no row in Flows in progress. The reading, the
derivations for "Yours" and the seed's match take `c: &Compute` and run
on the press that completes a card or gives the seed, so drawing only
reads.

**What it is built from**, so that nothing is written twice:

- the reader: Files' `read_wallet` and the pasted-text classifier
  (`core/faraday-intake/src/wallet.rs`,
  `core/faraday-codec/src/classify.rs`), BIP 129's
  `faraday_bip::bsms::DescriptorRecord`;
- the checksum: `faraday_bip::descriptor`'s `verify_checksum` and
  `checksum_facts`, as the Descriptor checksum tool reads it, and its
  repeated-key lines;
- the top rows: the confirmation sheet's body (F254), one piece of code
  for the sheet and the page;
- the quorum and the ways to spend: `Session::shape`, `Session::quorum`
  and `Session::spend_ways` (`faraday/faraday-core/src/wallet.rs`),
  `WalletPolicy::spend_paths`, the key path line of `docs/WALLETS.md`
  §3.4, read from the wallet as read, without adding it to the session;
- "Yours" and the seed's match: Compare's judgement of a wallet's keys
  (`faraday/faraday-core/src/seed_check/compare.rs`, `judge_all` for every
  cosigner and `held_in` for the seed the check holds) and `faraday-keys`'
  `xpub_at`; the seed's steps and its holding: My seed makes my wallet's;
- the first receive address: `WalletPolicy::address_at`.

**Tested against** published vectors and an implementation Faraday did
not write (`docs/STANDARDS.md` §0): BIP 380's checksum vectors, each
valid one read as holding and each changed one refused, and every
checksum shown against Bitcoin Core's `descriptors.py` (the
cross-check's `addr` area); BIP 129's test vectors
(`tools/vectors/bip129/`), its descriptor record read with its first
address; BIP 388's policies; the first receive address of each kind
against Bitcoin Core's `deriveaddresses`; the other wallets' setup
files Files' tests already read (`docs/WALLETS.md` §8). A test for each
refusal (a text that does not read, a checksum that fails, a key without
its origin, a private key, one key), for the quorum of a sorted
multisig, a Taproot multisig, a MuSig2 wallet (n of n), a script tree
and a miniscript (never 1 of n), for "Yours" and for the warning line
of a fingerprint whose key is not, for Check a seed against it (a match,
a miss, "It matches without the passphrase", the seed gone after Done
and a lock), and for Add this wallet reaching the session only after
the sheet's hold.

**Practice** (`docs/MODES.md` §6; when built, its §5.3 and §6.1 list
these). The Setup card's scanner and host strip hand, in turn, as a
scan of each: sample Savings' descriptor (2 of 3 · native SegWit
multisig over test keys 1, 2 and 3, its checksum holding); Savings as
a BIP 129 descriptor record, so the record's first address line shows;
sample MuSig2's descriptor (3 of 3 · MuSig2); sample Taproot tree's
descriptor, so the Quorum, Ways to spend and key path rows show; and
Savings' descriptor with one character of its second key changed and
its checksum kept, so the refusal "The descriptor checksum does not
hold" is seen. With test key 1 loaded (Load samples), Savings' key 1
row reads "Yours". Check a seed against it hands test key 2's words
(bacon's, zebra's and summer's are test keys 1, 2 and 3), so the answer
reads "This seed is key 2 of this wallet", and next a word sample of no
sample wallet, so the miss is seen; the passphrase fields offer
`faraday` (MODES §6.2), which no sample cosigner uses, so the line "It
matches without the passphrase" is seen too. Add this wallet adds the
sample through the sheet's hold, as a real one is added. The samples
are literal text in `faraday-samples` (MODES §5.4: it parses nothing),
and its test checks that each equals what the testkit makes
(`testkit::kits`, `testkit::musig_policy`), that the BIP 129 record
reads to Savings, and that the changed one's checksum fails. Its ?
opens Learn at Verifying and Tools.

**Its strings** (`core/faraday-strings/src/en/`, when built; the
confirmation sheet's own are `wallet_confirm_*`, F254, and the reader's,
Restore's and My seed makes my wallet's are reused):

- `check_row_multisig`: "A multisig setup" (now `mscheck_title`); `check_row_multisig_line`:
  "The wallet's descriptor or setup file" (Check's row 7, F255);
- `catalog_check_multisig`: "Check a multisig setup";
  `catalog_check_multisig_line`: "Its quorum, checksum and cosigners";
- `mscheck_title`: "Check a multisig setup";
- `files_check_setup`: "Check this setup" (the file row's ⋮ entry);
- `mscheck_setup`: "Setup"; `mscheck_result`: "Result";
- `mscheck_scan`: "Scan"; `mscheck_scan_title`: "Scan the wallet's
  setup"; `mscheck_choose_setup`: "Choose a setup";
  `mscheck_nothing_waits`: "No multisig setup to check"; `mscheck_scanned`:
  "Scanned";
- `mscheck_refused_one_key`: "One key:
  not a multisig setup";
- `mscheck_checksum_fails`: "The descriptor checksum does not hold:
  given {}, the descriptor gives {}";
- `mscheck_checksum`: "Descriptor checksum"; `mscheck_checksum_holds`:
  "{} · holds"; `mscheck_checksum_worked_out`: "{} · worked out here, none
  given";
- `mscheck_quorum`: "Quorum"; `mscheck_quorum_seeds`: "{} of {} seeds";
- `mscheck_ways`: "Ways to spend"; `mscheck_ways_too_many`: "More ways
  to spend than are listed here"; `mscheck_keys_and`: "{} and {}";
  `mscheck_way_any_time`: "{} · any time"; `mscheck_way_wait`: "{} · {}";
  `mscheck_wait_blocks`: "{} blocks after each coin arrives · about {}
  days"; `mscheck_wait_seconds`, `mscheck_wait_height`,
  `mscheck_wait_time`, `mscheck_wait_preimage`;
- `mscheck_first_receive`: "First receive address";
  `mscheck_as_record_states`: "{} · as the record states";
- `mscheck_key`: "Key {}";
- `mscheck_wrong_key`: "The fingerprint is {}'s; the key at {} is not";
- `mscheck_check_seed`: "Check a seed against it";
  `mscheck_seed_is_key`: "This seed is key {} of this wallet";
  `mscheck_seed_is_keys`: "This seed is keys {} of this wallet";
  `mscheck_this_seed`: "This seed"; `app_not_wallet_key` and
  `seed_check_without_pass` for a seed that is not a key;
- `mscheck_another`: "Another setup"; `mscheck_add`: "Add this wallet";
  `mscheck_loaded_as`: "Loaded here as {}"; `made_wallet_open`: "Open
  the wallet"; `mscheck_done`: "Done".
