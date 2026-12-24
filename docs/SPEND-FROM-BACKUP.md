# The Spend tab

**Kind:** Spec
**Open:** the one Your choices and one question a page of F351 (page 3 stacks its ways, `docs/FLOW-CONTAINER.md` §8.1); but for what the tab keeps over a lock (§2), what is loaded leading it (§2), the start from the stick (§4, page 2), the vault on page 3 with what follows its load (§3, §6), an export of two accounts (§4, page 3), the keys not checked over the addresses (§4, page 5), who signs (§3, page 8, and §6) and Spend from this wallet (§7), main's text, not yet checked against next's features: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.

Built in `faraday-core/src/spend_backup/mod.rs` (state and logic),
`spend_backup/screen.rs` and `spend_backup/text.rs`, tested in `tests/all/spend_backup.rs`;
to look at it, `just tour 480x640 spend`. The code names it
`spend_backup`; the tab is labelled **Spend**.

**The owner's answers (2026-10-06):** the tab is called **Spend**; page 6
keeps the short Sparrow lines; the desktop app is for testing and keeps
every function, so page 2 states that it is the desktop copy and stops
nothing; the words route offers every single-key kind. Added the same
day: **a vault may hold only part of a wallet**, its descriptor and one
key say, and the other keys come from their own places (§4, pages 4
and 9).

The Spend tab is for someone spending from a wallet for the first time,
usually one they inherited: a Faraday stick, a passphrase, maybe paper. It
is one column of pages that goes from "what is in the envelope" to "the
transaction is sent and the stick is back in the envelope", with every
control the job needs on the page that needs it. Creating wallets and
backing up are out of scope.

Faraday's own parts: the vault, the stick rule and the lock cycle
(`docs/SECURITY-MODEL.md`, `docs/FLOWS.md`).

## 1. Rules

1. **A wording layer, not a second implementation.** Every control on the
   tab is one that already exists (Unlock, Restore, word entry, the spend
   steps, the QR sheet, the stick visit). The same paper gives the same
   addresses and byte-identical signatures in Spend and in Wallets.
2. **One state.** The tab drives `app.spend`, `app.session` and
   `app.vaults` like every other screen. A spend started in Spend shows in
   Wallets › Sign, and the reverse.
3. **Warnings are not simplified.** The review's warnings come from the
   function Wallets uses, word for word.
4. **Public first, secrets last, where the route allows.** On the paper
   route the wallet is opened from its description, checked and its
   transaction read before any words are typed. On the vault route the
   vault holds the wallet and its key together, so both arrive at unlock;
   nothing is signed before the transaction has been read.
5. **Data, not a classification** (`docs/history/SCAN-TO-SIGN.md` §4,
   2026-10-11). *What do you have?* takes whatever is in the envelope,
   scanned or typed, and asks only the next question; the wallet is
   worked out from what came in. (It was *What are you holding?*, whose
   answer chose a route.)
6. **The landing page is the map.** Short working text on each page; the
   longer explanation is behind **More about this** on the same page.

## 2. Where it sits

- `Screen::SpendBackup`. Not in the sidebar or the small Home grid
  (`docs/history/SIMPLIFY.md` §6.2, 2026-10-10): reached from the Wallets empty
  state's fourth way in, **Spend from a backup, step by step** ("A
  stick, words, or paper"); Home's lead when a spend started in it is
  under way; and a wallet card's **Spend from this wallet**, which opens
  it on that wallet past pages 1 to 3 (§7). Learn, opened on the tab,
  offers **Spending, step by step** above its tabs, which closes Learn
  over the steps; no other screen's Learn offers it (owner, 2026-10-29).
- Each page is one step's card, drawn alone by the flow container; the
  others are rows in Your choices saying what was done. A page that does
  not apply to the route is not a step at all, so numbering closes over it.
- Whether a page is done is worked out from the app's state (a vault open,
  a wallet loaded, a spend loaded, signed, finished, written), not stored.
  So it is right after a lock, after work done on another tab, and after a
  stick visit.
- Opened with a key or a wallet loaded and no way in taken, the tab leads with what is loaded in
  place of page 1: the spend open and **Continue signing**; in Your choices each wallet, one whose
  keys here can sign spent from by its row (§7) and another opened on its page, each key no loaded
  wallet uses, whose row is **Spend as a single-key wallet**, and beside such a key the wallet files
  of Files, which open; **Unlock {vault}** where a wallet lacks a key no open vault holds and a
  locked vault, which its row names, may; **Restore its wallet** for such a key; and **Walk through from the start**,
  which opens page 1.
- What the tab stores is the route what came in set, the page open
  (a page or the spend), the pages closed, the wallet chosen (by its
  id, a hash of the whole descriptor, as names and checksums repeat), whether the walk began from a
  card and the names of the files that came in on page 3. That is not
  secret; it is kept across a lock (`spend_backup.kept`,
  `docs/spec/05-runtime.md` §7.4), so a lock for a stick visit or for idleness returns the
  person to the same page, with those files still listed; where they hold the description of one
  wallet and the session holds none, it opens again by itself.
  Seeds come back by a
  vault or not at all. A page 4 kept from before maps to page 3.

## 3. The pages

| # | Page | Routes | Controls on the page |
|---|---|---|---|
| 1 | How to spend bitcoin | all | the map; **Start** |
| 2 | Start from the stick | all | no page of its own since F103: its lead and More head page 3 until something comes in |
| 3 | What do you have? | all | a vault in Files: its Unlock and list; **Scan the QR codes you have**, **Type the words you have**; **Not sure what you have?**; what came in; the next question; the wallet once it is worked out |
| 4 | Check the money is really there (guessed: Check the money is there, on the online computer) | all | the wallet as a QR; addresses, receive and change, more on request; **Yes, my money shows**; guessed: **No money shows** |
| 5 | Write the payment | all | none |
| 6 | Bring the transaction here | all | Scan its QR · Copy it from a stick (the lock cycle) · PSBTs already in Files |
| 7 | Read the transaction | all | Wallets' Transaction and Txid steps |
| 8 | Add the seeds that can sign | paper route, multisig | word entry per seed, Scan a SeedQR, the count |
| 9 | Sign it | all | Wallets' Signers, Sign and Collect steps, as the wallet needs |
| 10 | Send it | all | Wallets' Finish step: the finished transaction as a QR, or to the Outbox |
| 11 | Put everything away | all | Lock; the stick visit for the Outbox; Power off |

**One question at a time (F351).** On the flow container each page asks one thing and its answer is a row
of the one Your choices: page 3, *What do you have?*, asks for the wallet (the loaded wallets stand in
Your choices under the choices made, with their readiness as the line; a vault in Files, the QR codes
and the typed words are the question's other answers on the right), page 4 asks whether the money
shows, page 6 how the transaction comes, and a paper multisig's page 8 asks each signing seed as
Restore's Seeds does (`docs/FLOW-CONTAINER.md` §8.1). *Not built on next:* page 3 stacks its ways in
one card (the wallets stand in Your choices).

Page 8 is no card of its own: the Signers step of Spend's own page does its work (§6, partial
vaults), where each key of the wallet says whether it is here and a missing one comes in by its words
or a scan. It is titled Signers on every route.

Pages 3 and 4 of the first build (*What are you holding?* and *Open the
wallet*) are one page since `docs/history/SCAN-TO-SIGN.md` §4; the sections
below keep their numbers. The route is not chosen: it is set from what
came in. **Vault** when a vault was unlocked here, **Paper** when a
wallet description came in (whole or rebuilt from split sheets),
**Words** when only seeds did, or when the wallet was made here and its
keys are here.

## 4. The prose, page by page

"This page" is Faraday, the system stick is the
Faraday stick, and Faraday's vault and lock cycle are added. **Lead** is
always shown; **More** is behind *More about this*.

### 1 · How to spend bitcoin

The map, six stops, offline and online marked apart:

| Where | Stop | Line |
|---|---|---|
| Paper | What you have | The Faraday stick and its passphrase, or words written down, and often a sheet describing the wallet. |
| Offline | Open the wallet here | Start a computer from the Faraday stick and open the wallet. |
| Online | Check the balance | Put the wallet's description into Sparrow on an online computer. |
| Online | Write the payment | Make the transaction in Sparrow. It gives you a PSBT. |
| Offline | Sign it here | Bring the PSBT to Faraday, read what it does, and sign it. |
| Online | Send it | Take the signed transaction back to Sparrow and broadcast it. |

**Lead:** The words are the money. Never photograph them, and never type
them into a phone, a website or a password manager. The same goes for the
vault's passphrase.

**More:**
- Anyone who reads the words can spend the money from anywhere in the
  world, and it cannot be reversed. Where a wallet needs several lists,
  anyone with enough of them can. Treat every list as if it were the only
  one. No legitimate bitcoin company will ever ask for them: not a support
  line, not someone helping you, not an AI.
- Nothing you do here is irreversible until the last step, and that step
  does not happen in Faraday. Opening the vault, typing words, looking at
  addresses and reading a transaction move nothing and notify no one. You
  can stop and come back.
- There is no deadline; bitcoin does not expire. Rushing is how people get
  robbed, by scammers and by helpers acting in their own interest. Take
  your time, and find someone you trust.
- If any of this stops making sense, stop. Put the stick and the paper
  somewhere safe and get help from someone you would trust with the money
  itself. Waiting costs nothing.

### 2 · Start from the stick

Not a page of its own (F103): **Start** opens page 3, whose lead and
More begin with these until something comes in.

**Lead, on the stick:** This computer runs Faraday from the stick, with no network.

**Lead, on the desktop app (`app.online`):** The desktop copy of Faraday
is for testing. For real money, start a computer from the Faraday stick.
(The owner's answer 3: nothing is stopped.)

**More (how to start a computer from the stick):**
- Shut the computer down completely, not sleep or restart.
- Unplug any network cable.
- Plug the Faraday stick in, switch the computer on and press the boot
  menu key straight away, repeatedly. It is usually F12, F9, Esc or F2.
  The first screen often names the key for a second or two.
- Pick the USB stick from the list that appears. If no list appears, the
  key was wrong or came too late: shut down and try another one.
- If the stick is missing, or someone else has opened the envelope, do not
  use it. Do not use a stick you are unsure about: the words are the money,
  and taking longer costs nothing.

### 3 · What do you have? (`docs/history/SCAN-TO-SIGN.md` §4, 2026-10-11)

**Lead:** Scan or type everything in the envelope, in any order.

The card, top to bottom:

1. **A vault, when one is found** in Files (the stick this computer
   started from brings its own in): **Unlock {vault}** for each locked
   one, which opens the vault's own Unlock and comes back here once it is
   open, or on Back; the vault's Load sheet then comes over this page.
   **Load from {vault}** for each open one that keeps a key or a wallet
   not loaded, which brings that sheet up again. Then **Or bring in what
   is on paper**. With no vault in Files, nothing of the vault shows.
2. **Scan the QR codes you have** (the intake scanner) and **Type the
   words you have** (Add a key, returning here).
   Under them, while no wallet is chosen: **Open {file}** for each
   wallet description in Files, and **Copy files in from a stick** (the
   stick visit, with its notes when a stick is not in or a key is open,
   coming back to this card). Split sheets in Files are listed under What
   came in, and **Rebuild the wallet** shows once they add up. A
   description that arrives by camera while the card is open opens by
   itself. A Coldcard file that holds a single-sig and a silent payments
   account asks first which one opens, with a spend open too
   (`docs/INTEROP.md` §5); Cancel opens neither. The choice is kept on this
   tab until a lock, so one made in Files or Restore is asked again here.
3. **Not sure what you have?** shows and hides the list below.
4. **What came in**, a row each, newest last: `Seed · {fp}` (and its
   label), `Wallet description · {name} · {shape}`, `Part {k} · {have}
   of {n} keys in hand` for split sheets, `Key · {fp} · xpub` for a
   cosigner's public key, `Transaction · kept for later`.
5. A seed that is none of the described wallet's keys: `Seed {fp} is not
   one of {wallet}'s keys` and **Add its passphrase**.
6. **The next question**, worked out each frame from what came in:
   - one seed, nothing else: **Anything else in the envelope?** ("Another
     list of words, another QR code, a line starting wsh( or tr(, or a
     word kept apart from the list."), **Scan more**, **Type more
     words**, **That's everything**, which opens the single-key wallet
     as native SegWit, a guess (page 5);
   - two seeds or more and no description: **These seeds are one wallet
     with several keys.** (what a description looks like), **Scan the
     description**, **I can't find one**;
   - after I can't find one: the seeds' shape (M of N on two sliders, a
     box per missing key filled by scan, a key file or typing, the kind,
     the path, the first address) and **Make the wallet**, also a guess.
     While N exceeds the seeds here: "Without the description Faraday
     needs all {n} keys: their seeds or xpubs".
   - a description in (whole, rebuilt, or a vault's): none. The wallet
     opens and the flow goes on to page 5; seeds already in fill its
     slots.
7. Once there is a wallet (the page's row in Your choices says it once: its
   name and shape, or the shape alone when the name says it): the
   flow moves on to page 4, which shows receive address 0 (F103).
   Back on this page, **Spend from** asks in Your choices over each
   wallet, its shape and how many of its keys are here as its line;
   pressing one, the one chosen among them, moves on again. The card is done once a wallet is
   chosen.
8. The last refusal, and **Start over**.

**The intake scanner**, titled **Scan what you have**, with the
question's hint under the camera line, **Type the words instead** while
keys may load, and **Done**. It reads one code after another until Done:

| Read | Result |
|---|---|
| A SeedQR, CompactSeedQR or a code of BIP-39 words | The passphrase sheet; once it loads the seed, the camera comes back with `Seed {fp} read`. With a description in, a seed whose key with no passphrase is a missing key loads at once; `Key {n} · already here` for one here. |
| A seed that is none of a description's keys | The passphrase sheet with `{fp} is not one of {wallet}'s keys`; a passphrase that gives a missing key loads it, the plain choice is refused, and **Not this one** drops the words and returns to the camera. |
| A wallet description, whole or in UR/BBQr parts | Into Files; the wallet opens. `Wallet description read`. |
| A split sheet | Into Files; `Part {k} read · {have} of {n} keys in hand`, or the wallet rebuilds once they add up. |
| An xpub or similar | Into Files; it fills a box of the seeds' shape when one is open. `A public key: it shows the wallet but cannot sign`. |
| A SLIP-39 share or a codex32 string | Add a key's form for it, with the share in, returning here once the key is put together. |
| A PSBT | Into Files: `A transaction to sign · kept for later`. Bring the transaction here offers it; the spend does not start before. With one seed and nothing else, the single-key wallet of the kind it spends from opens: the transaction shows the kind, so it is not a guess. |
| Anything else | Named, as the Files scanner names it. |

**More:** a vault unlocks slowly on purpose; words are checked against
the 2048 words and the checksum; a description opens the wallet
read-only, and the words that sign come after the transaction is read;
split sheets go in one at a time, in any order.

**The list (Not sure what you have?), with Faraday's items added:**
- *A USB stick labelled Faraday, and a passphrase on a separate card or
  sheet:* the stick starts the computer and carries the vault, a locked
  file named like `vault.kdbx`; the passphrase opens it. The vault holds
  the wallet and the keys that sign for it.
- *A square black-and-white pattern (a QR code):* the same information in
  a form a camera can read. Several numbered 1 of 5 and so on are one thing
  in parts: scan them one after another. Never scan a QR code that sits
  beside seed words into anything but Faraday.
- *Words numbered 1 to 12, 18 or 24:* the seed phrase. Often headed
  recovery phrase, seed words or backup, or stamped into steel.
- *One long line starting `wpkh(`, `wsh(`, `xpub`, `zpub` or `tpub`:* a
  descriptor or a public key. It shows the addresses and the balance but
  cannot spend. Do not post it publicly: it shows the wallet's whole
  history.
- *Several sheets each holding a few lines,* like `73C5DA0A: xpub…`, often
  under a heading such as "this sheet carries 2 of 3 wallet descriptor
  parts": one description split up on purpose. Nothing is missing: enough
  of the sheets, in any order, add up to the whole. A line such as
  `Policy: 2 of 3` says how many signatures the wallet needs.
- *A separate word or sentence kept apart from the list, called a
  passphrase or a 25th word:* if one exists, the words alone open a wallet
  that is real but empty, and the money is in the wallet the words plus
  the passphrase open. **This is not the vault's passphrase.** The vault's
  passphrase opens the vault file; this one changes which wallet the words
  open.
- *A short line starting `bc1`, `3` or `1`:* one address, not a backup.
- *A small device with a screen and buttons:* a hardware wallet. It is a
  way of using the words, not a replacement for them.

### 4 · Open the wallet

One card with page 3 since `docs/history/SCAN-TO-SIGN.md` §4: the vault's
Unlock and list, word entry, the seeds' shape and the description by
camera all happen on *What do you have?*.

### 5 · Check the money is really there

**Lead:** Load this wallet in Sparrow, then compare its first address
with receive address 0 below. **More about this** says the code is the
wallet's description, enough for Sparrow to find every address and add up
what is on them, and that it cannot spend; that a matching first address
means two separate programs read the same backup; and that a mismatch
means stop, something was typed or scanned wrongly.

*(Controls: Show the wallet as a QR; the first three receive and three
change addresses; Show more; **Yes, my money shows**, which marks the
wallet checked this power-on.)*

Over the receive addresses, and over the change addresses, a line says how
many of the wallet's keys are not checked: those that are neither loaded
here nor ticked by the person. A wallet of one key has no such line, and it
goes once every key is checked.

**When Faraday guessed** (`docs/history/SCAN-TO-SIGN.md` §5): a wallet worked
out from seeds alone (one seed and That's everything, the Loaded view's
Spend as a single-key wallet, or seeds shaped without a description).
The title is **Check the money is there, on the online computer**; the
lead says to open it in Sparrow, look at its balance and press **No money
shows** if none does; **More about this** says words alone do not say which
kind of wallet they made and that Faraday makes the next kind. Under it: the ways
tried, each `{kind} · no money`, struck; the line `Trying: {kind}, {no
passphrase | with a passphrase} · {k} of {total}`; the wallet QR with
"Open this in the wallet on the online computer" ("Open this one on the
online computer too" after the first); the addresses; **Yes, my money
shows**, the only way on, and **No money shows**, which makes the next
way in place of the wallet:

1. One key only, after native SegWit: **Is there a word or sentence
   kept apart from the list?** **Yes, type it** opens the passphrase
   sheet on the seed and tries native SegWit with it; **No** skips on.
2. Taproot (one key) or Taproot multisig (several keys; native SegWit
   multisig first).
3. Nested SegWit.
4. Legacy.

With one key, each way is made from the key the guess began with (with a
passphrase typed, that key with it), whatever key is loaded later; with
that key removed, the guess ends.

With several keys the kind the seeds were shaped as comes first, then
the others in the order native SegWit, Taproot, nested SegWit, legacy;
each is tried once.

After the last: **None of these show money.** "The words may belong to a
wallet with several keys, or need a different passphrase." **Scan more**
and **Type a passphrase** drop the guessed wallet and go back to page 3,
with the camera or the seed's passphrase sheet. A wallet from a
description or a vault was not guessed: its page is as above.

A guess made only of the seeds typed here has every key a loaded key's own
at its path, and no sheet asks for it (F254). A guess that also holds a
cosigner's key no loaded key gives is held for the wallet confirmation
sheet at the first way and again at each next way; the way before stays
until the hold, and Cancel keeps it.

**More:**
- In Sparrow: File → New Wallet, give it a name, then the way in that
  scans a QR code or imports a descriptor; hold this screen up to the
  webcam. Menu names change between versions. (Checked 2026-10-06
  against sparrowwallet.com/docs/airgapped-wallet-qr.html, which names
  File → New Wallet and Scan…; it does not name an Output Descriptor
  import, so the text no longer does.)
- If the code is animated, let it loop once.
- Only load it into wallet software you chose and trust.
- Faraday can work out every address the wallet owns, but not which were
  used. Money is often spread over several addresses, including change
  addresses from old payments, so the first few can be empty while the
  money is further down. Sparrow adds them all up.
- On a phone you can also look an address up on a block explorer such as
  mempool.space. That moves nothing; it does tell the website you looked.

### 6 · Write the payment

**Lead:** On the online computer, in Sparrow's Send tab: the address, the
amount and a fee. Then Create Transaction, Finalize Transaction for Signing
and Show QR. **More about this** adds that Sparrow can also save the
transaction as a `.psbt` file.

**More:**
- Paying into an exchange: the exchange gives you a deposit address for
  bitcoin in your account. Copy it exactly; compare the first and last few
  characters after pasting.
- Faraday may lock while you are away; it locks after 30 minutes without
  input. That is expected. Unlock again with the same passphrase and this
  tab opens where you left it.

### 7 · Bring the transaction here

No lead: the page opens on its controls. **More about this** holds the two
ways in.

- **Scan it.** Press Scan and hold Sparrow's QR up to this computer's
  camera. An animation is read as it loops; the count shows the parts.
- **On a stick.** Save the `.psbt` from Sparrow onto a stick (the Faraday
  stick will do). Faraday never reads a stick while a vault is open, so it
  locks first: it seals the vault, forgets the keys and restarts. Then copy
  the PSBT in, remove the stick, and unlock with the same passphrase. This
  tab comes back on this page with the PSBT ready.

*(Controls: Scan; Copy it from a stick, which explains the lock in one
line and then locks; any PSBTs already in Files, each with Use this one.
The page closes when a spend is loaded.)*

### 8 · Read the transaction

**Lead:** What leaves, what comes back and the fee. Under it, a way to
Learn's **Verifying**, which says why they are read before signing.

Then the transaction id, whose lead is: write down its first and last few
characters; Sparrow shows the same id. **More about this** says that after
sending, the id is how to follow the transaction.

*(Controls: Wallets' Transaction and Txid steps, as they are.)*

### 9 · Add the seeds that can sign (Paper route, multisig)

No lead; **More about this** says: one seed at a time: put its words in, add
it, and the count goes up. Order does not matter and the same seed twice
does no harm. Each list is checked against the wallet's own keys, so one
belonging to a different wallet is refused. A seed kept as a QR code beside
the words does not have to be typed: scan it. Neither the words nor the
code carry a BIP-39 passphrase; if that backup has one, type it in the
passphrase box before adding.

**More:** Never photograph this screen. Never scan a seed QR into an
online device.

### 10 · Sign it

**Lead:** Signing adds the signature of every key loaded here. **More
about this** says that for a wallet that needs signatures from elsewhere
the next card lists who still has to sign and takes their signed copies,
each checked against its key and this transaction before it counts.

**More:** If the envelope held a
hardware wallet that came with the papers and looks untouched, you can
sign the same PSBT on it too and compare. Follow the device's own guide to
restore from the same words. Compare what both screens say before
approving anything: the amount, the fee and the address. They must match.
Faraday on its own is enough to do the whole job.

### 11 · Send it

**Lead:** Show the signed PSBT as a QR code; in Sparrow, on the same
transaction, press Scan QR, then Broadcast Transaction. Or carry the
finished transaction, in Files, on the stick. **More about this** says the
finished transaction is what the network accepts and is safe to hand to
anyone: nobody can change where the money goes without breaking the
signatures, and a broken transaction is rejected, not redirected.

**More:**
- Any of these sends it: Sparrow (open the transaction from the QR, the
  file or pasted text, then Broadcast); a block explorer's broadcast page
  (mempool.space, blockstream.info); someone you trust.
- Then check the id. Whatever sends it should report the id Faraday
  showed. If the id you see anywhere differs, what was sent is not what you
  signed here: stop and find out why.
- And then wait. The first confirmation usually takes about ten minutes
  but can take hours if the fee was low. Exchanges usually want one to six
  confirmations before the money shows in the account.

### 12 · Put everything away

No lead: the page holds Done (the spend ends where it was opened from; one
whose transaction is not finished is kept, and the tab with it),
Lock, Power off and Start over (which asks first once a step of
the spend is done, on a sheet titled Start over, and then clears the spend
and opens What do you have?; the tab's Cancel asks the same way, and ends
both). **More about this**
says: Lock Faraday. The vault is sealed again with the keys inside
it, and none is left in memory. If the Outbox holds anything you still need (the finished
transaction, or a vault that changed), plug a stick in and the visit
writes it. Then switch off, take the stick out, and put it back with the
papers.

*(The vault changes when Faraday records the amounts it signed (the
signed-amount memory, `docs/WALLETS.md` §3.3). The page's More about this
says that signing with a vault open makes locking seal a changed copy of
it, and that writing it back is safe and optional. It does not compare
the sealed copy with the stick's: the page is drawn before the lock seals
it, and `main` drew no more than that paragraph.)*

## 6. As built, beyond the proposal

- **Loading after the unlock.** The vault's Load sheet comes over page 3:
  everything in it ticked, whatever each record's Load at unlock says, as a
  spend needs the wallet and its seeds both, and a Load button that counts
  what it loads. It asks for a vault of one wallet too. Nothing loads before
  Load, and once it is done the page goes on to what it needs next.
- **Partial vaults.** Page 3 lists every wallet the vault loaded with how
  many of its keys are here. The signing card (*Signers*) lists every key of the wallet: **Signs
  here** or **Not here**, and while short of signers **Scan a key**
  (any missing key, its words typed instead from its sheet) and
  **Unlock** for each other locked vault in Files
  (`docs/history/SCAN-TO-SIGN.md` §3). A key from another wallet is refused.
  A key held by someone else need not come at all: their signed copy is
  collected on *The other signatures*. A key an open vault keeps says
  **Load from vault**. A key made here whose backup is not done says it
  waits for its backup; **Finish the backup** on its row opens the
  wallet's backup as it was left, or begins one.
- **A vault holding keys but no wallet**: its seeds come in on page 3
  as seeds, and the next question asks for the rest; a description in
  Files opens by itself.
- **The wallet chooses itself** when there is only one, or when a PSBT
  in Files spends from one of those loaded.
- **Seeds alone** open nothing until the next question is answered
  (`docs/history/SCAN-TO-SIGN.md` §4.3); the single-key wallet is native SegWit,
  and Check the money walks through the other kinds (§5). A transaction
  that spends from another kind opens that kind on its own.
- **A description** opens the wallet as it comes in, by camera on
  page 3; after a lock, a description that came in opens again from
  Files.
- **A seed already loaded** typed or scanned again on page 3 comes in as
  it is.
- **The next page** after one is done is the first not done *after* it;
  a page skipped earlier stays where it is.
- **Send it** adds **Show the finished transaction as QR** to Wallets'
  Finish step.

## 7. From a wallet already open (2026-10-10, `docs/history/NEW-WALLET.md` §11)

A wallet card's **Spend from this wallet** (and **Sign the PSBT from
the stick**, **Carry on the spend**; the Loaded view's wallet row, a
press on it, too) opens the tab on that wallet, titled "Spend from {wallet}"
with **Wallets** as its way back and no note. Pages 1 to 3 are not in
the column; page 5 is **Load the wallet in Sparrow** and pages 6 and 7
are one page, **Write the payment in Sparrow**:

| Page | Lead | Controls |
|---|---|---|
| Load the wallet in Sparrow | In Sparrow: File, New Wallet, then scan the wallet QR. | **I have the PSBT from Sparrow ready: Scan it** (the camera; once the PSBT reads, its review); **Show the wallet QR** (the descriptor, full text under it); receive address 0; **It is loaded**. Done already for a wallet checked this power-on. |
| Write the payment in Sparrow | On the online computer, in Sparrow's Send tab: the address, the amount and a fee. Then Create Transaction, Finalize Transaction for Signing and Show QR. | **Scan the PSBT**; **On a stick** (the stick round trip); this wallet's PSBTs in Files. Done once a spend is loaded. |

Then the spend's steps as they are. **Who signs**, with fewer keys here
than sign, offers **Scan a key**, its Unlock buttons and **Collect a
signature**, which opens *The other signatures*; with enough, **Can
spend** (`docs/history/SCAN-TO-SIGN.md` §3). A PSBT
for this wallet in Files starts the spend at once, on the transaction's
review. While a spend is under way a PSBT read by the camera, or picked from Files on
Bring the transaction here, is
checked by its unsigned transaction's txid, on this tab and from Home's
Scan alike: the spend's own is collected into it (its signatures
merged) and the spend moves on, the same file twice changes nothing,
and another transaction is refused on this tab with a toast naming
Cancel, and only filed by Home's Scan: the file stays in Files and the
spend is kept. With no spend under way
Home's Scan only puts the file in Files. Another wallet's spend gives
way to this one, its PSBT staying in Files, once the question Start over asks is answered where a
step of it is done. **It is loaded** does not mark the wallet checked: it says
Sparrow has the wallet, not that the addresses were compared. On a
small panel the shortcut is its line and **Scan it**. What the tab
keeps across a lock includes that it was entered from the card.

## 8. Wallets that are not registered, and MuSig2

**Registering a wallet from a spend** (F135). A spend from a wallet of
several keys that is not registered here is blocked: the Transaction
card's warnings say "input 0 spends from a wallet of several keys that
is not registered here; register the wallet to sign". Where the PSBT
carries the cosigners' extended keys, **Register this wallet** under it
opens the wallet confirmation sheet (F254) as a dialog over the
Transaction card, as on `main`: the shape
("2 of 3, P2WSH, sorted"), **Name** (the PSBT's file name, "Savings
Unsigned" for `savings-unsigned.psbt`), then each cosigner's
fingerprint · path, its whole extended key in groups of four and "Yours"
for a key loaded here, the descriptor's checksum of the reading chosen,
the line to compare them by, **Hold to register** and **Cancel**. The
hold is the one confirmation: it runs its checks and adds the wallet,
with no second sheet, and the
spend goes on from the same card, now signable; a wallet whose keys do
not give the spend's addresses, or none of whose keys is a loaded key's
own, stays unregistered and the sheet says which ("These keys do not
give input 0's address", "None of these keys is yours"). The keys read as on any sheet: "Yours, can sign" or "Not checked", a press ticking one (`docs/WALLETS.md` §3.5). Where the spend
cannot tell sorted keys from keys in the order listed, the sheet adds
"Most coordinators sort the keys" over **Sorted** (chosen) and **In
this order**. Where the PSBT does
not carry the keys, the card says "Load this wallet's descriptor to
sign": Files, a code or Restore load it, and the spend goes on. An
input of the person's key in a miniscript or a taproot tree of one key
whose wallet is not registered stops nothing (F141): the warnings say
"Input 1 is left unsigned: no registered wallet covers this taproot
tree. Register its wallet to sign it.", and signing signs the rest.

**A MuSig2 wallet two of whose keys come from one seed** (the same master
fingerprint, two accounts) is refused wherever a wallet is added (a
descriptor or file, a code, a vault's kept wallet): "Two keys of this
wallet come from one seed. This device cannot sign for both." The MuSig2
check matches one participant to each master fingerprint, so a second
account of one seed would never sign. The line shows where one wallet is
added and in the toast that ends a vault load: the Unlock Load sheet's
Load ticked (after "Summer loaded from cellar.kdbx"), Files' Load chosen,
opening the wallet from Vault contents or its chart, and the wallet's own
backup flow landing on its vault. The Inbox's batch load and Load with
keys leave such a wallet out without it. A vault holding such a wallet
still opens, with that wallet left out: it has no card on the Load sheet
and no row in the Files vault panel, though Vault contents still lists it.

**The signed count of a MuSig2 wallet's spend** (F220) counts a participant
only on proof. A partial signature in the file is the file's word: the
online side writes every nonce, so one that passes BIP-327's
`PartialSigVerify` can be built without the key. The aggregate signature
verifying under the output key counts every participant; a partial this
device wrote in this session and that verifies counts its own (the very
entry, by input, key and bytes: one a file brings in its place is the file's
word); a secret
nonce this session holds for a participant proves any entry in the file for
it false, and it signs with that nonce. Any other partial that verifies
reads "In file, unconfirmed": not counted, not in the "still to sign", and
never "Verified", so a transaction opened again after a lock or power-off
shows this device's earlier partial the same way and does not offer **Sign**
(it would discard the cosigners' partials). One that does not verify, or
whose nonces are not all on the input, reads "Does not verify" and its
master is offered **Sign** again with a new nonce. The count reads "{k} of {n}
in the file · {m} more needed" until the aggregate verifies, and the line and
button that ask for signatures ask only for those not in the file; Collect,
opening a spend and registering its wallet add every participant's partial,
with no key held, and keep the signature only if it verifies (a key-path
signature there that does not verify is replaced). Collect never draws a
nonce or signs: only a press of **Sign** does, so a device that shared its
nonce and then collects the cosigners' nonces is offered **Sign** and
finishes after the press. Where the file carries another public nonce for
this device's key than the one the session holds (an older copy won a
merge) and nothing fails under the held one, the file's nonce is replaced
and **Sign** signs. Where a partial signature fails under the held nonce,
**Sign** does not sign and does not refuse: it writes the held nonce,
removes the partials that cannot verify under it and the public nonces of
the participants who made them (those nonces are spent), and the part file
goes out; the round then lacks those nonces, those devices are offered a
new share, and the cosigners share and sign again; their rows read
"Waiting". A master counts per participant key: one
master holding two accounts is still to sign until both are in. Over several
inputs a master is as far along as its worst open input, and a final input
is skipped; with every input final nobody is still to sign.
